//! The owner thread rechecks a run after asynchronous work, before publishing results.
use super::*;

pub(super) struct Dispatch<'a> {
    pub task_loaded: bool,
    pub segment: &'a str,
    pub generation: u64,
    pub cancel: &'a CancellationToken,
    pub tools: Arc<[navi_assistant::ToolSpec]>,
    pub extensions: crate::extension_host::RegisteredTools,
    pub model: &'a str,
    pub target: &'a str,
}

impl Dispatch<'_> {
    fn check(&self) -> Result<(), String> {
        if self.cancel.is_cancelled()
            || !state().with_untracked(|s| s.is_running(self.segment, self.generation))
        {
            return Err("assistant_cancelled".into());
        }
        Ok(())
    }

    fn can_search(&self) -> bool {
        self.tools.iter().any(|t| t.name == "memory_search")
    }

    // Image-only requests have no composer query. Do not let a terminal
    // proposal skip discovery when the current topic has personal context.
    fn needs_photo_context(&self) -> Result<bool, String> {
        if self.task_loaded
            || !state().with_untracked(|s| s.active.as_ref().is_some_and(|a| !a.images.is_empty()))
        {
            return Ok(false);
        }
        let (thread, workspace) = studio::run_workspace(self.segment)?;
        let day = clock::today();
        Ok(!workspace.skills.is_empty()
            || (!workspace.pause_memory
                && self.can_search()
                && memory_state().with_untracked(|rows| {
                    rows.0
                        .iter()
                        .any(|m| m.rule.is_none() && memory::active(m, &thread, day))
                })))
    }

    async fn discover(&mut self, args: &Value) -> Result<Value, String> {
        let mut filters = args.clone();
        let task = filters.as_object_mut().and_then(|o| o.remove("task"));
        let mut page = assistant_tools::discover(&filters, &self.tools)?;
        // A fast Send may precede the composer debounce. For a record
        // lookup without model-supplied terms use the submitted text.
        let mut query = if let Some(task) = task {
            task.as_str()
                .map(str::trim)
                .filter(|s| (2..=120).contains(&s.chars().count()))
                .ok_or("invalid_tool_arguments")?
                .to_owned()
        } else if !self.task_loaded
            && matches!(
                filters["query"].as_str(),
                Some("propose_record" | "revise_record")
            )
        {
            let text = state().with_untracked(|s| {
                let run = &s.active.as_ref()?.start;
                let session = s.sessions.iter().find(|v| v.id == self.segment)?;
                let owner = session.messages.iter().find(|m| m.id == run.turn_id)?;
                let text = owner.text.trim();
                (owner.request_images.is_empty() && text.chars().count() >= 2 && text.len() <= 2000)
                    .then(|| text.to_owned())
            });
            let Some(text) = text else { return Ok(page) };
            text
        } else {
            return Ok(page);
        };
        let (_, workspace) = studio::run_workspace(self.segment)?;
        if !workspace.skills.is_empty() {
            let labels: Vec<_> = workspace
                .skills
                .iter()
                .map(|s| format!("{} {}", s.current.name.title, s.current.prompt))
                .collect();
            let topic = query.clone();
            let hits = blocking(move || recall::observations(&topic, &labels))
                .await
                .map_err(|_| "assistant_memory_model")??;
            self.check()?;
            if let Some(&i) = hits.first() {
                let skill = &workspace.skills[i];
                let title = &skill.current.name.title;
                if !query.contains(title) && query.len() + title.len() < 2000 {
                    query.push(' ');
                    query.push_str(title);
                }
                page["related_skill"] = json!({"title":skill.current.name.title,
                    "prompt":skill.current.prompt,"version":skill.version,"id":skill.id});
            }
        }
        if !workspace.pause_memory && self.can_search() && memory_count() > 0 {
            page["related_memories"] = recall::search(
                self.segment,
                recall::Lookup::Task(query),
                self.generation,
                self.cancel,
            )
            .await?;
        }
        self.task_loaded = true;
        Ok(page)
    }

    pub async fn execute(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        self.check()?;
        let result = match assistant_tools::handler(name) {
            Handler::MemorySearch => {
                recall::search(
                    self.segment,
                    recall::Lookup::Search(args),
                    self.generation,
                    self.cancel,
                )
                .await
            }
            Handler::ReadRecords => assistant_tools::read(args, self.cancel).await,
            Handler::History => search_thread_history(self.segment.into(), args).await,
            Handler::FindActions => self.discover(args).await,
            Handler::Local(_)
                if matches!(name, "propose_record" | "revise_record")
                    && self.needs_photo_context()? =>
            {
                Err("call_find_actions_with_task_before_photo_record".into())
            }
            Handler::Local(run) => run(self.segment, args),
            Handler::Extension => {
                let execution = self
                    .extensions
                    .execute(name, args, self.cancel, self.model)
                    .await
                    .ok_or("unknown_tool")??;
                self.check()?;
                if settings::ready_account().is_none_or(|a| access::target(&a) != self.target) {
                    return Err("assistant_cancelled".into());
                }
                if let Some(receipt) = execution.receipt {
                    append_active_model_receipt(self.segment, receipt)?;
                }
                Ok(execution.value)
            }
            Handler::ProposeExtension => {
                let target = extension_drafts::revision_target(self.segment, args)?;
                let proposal = extension_drafts::prepare(args).await?;
                self.check()?;
                if let Some((id, previous)) = target {
                    revise_extension(self.segment, &id, &previous, proposal)
                } else {
                    propose(
                        self.segment,
                        PendingKind::Extension {
                            proposal: Box::new(proposal),
                        },
                    )
                }
            }
            Handler::WebSearch | Handler::WebFetch | Handler::Plan => Err("unknown_tool".into()),
        };
        self.check()?;
        result
    }
}
