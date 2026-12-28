use super::super::model::ContextSource;
use super::*;

/// Per attempt, not per message: retries rebuild the prompt and must not
/// mistake receipts from an earlier, discarded attempt for current context.
pub(crate) struct Resolver {
    pub memory: bool,
    thread: String,
    owner: String,
    excluded: Vec<String>,
    included: Vec<String>,
    meal_days: Vec<Day>,
    goals: Vec<crate::features::goals::Goal>,
    selected_day: Option<Day>,
    skills: Vec<studio::skills::Revision>,
    pub needs_task: bool,
    text: Option<String>,
    references: Vec<String>,
}

impl Resolver {
    pub fn new(thread: &str, owner: &Message, workspace: &studio::Workspace) -> Self {
        let selection = owner.turn_context.as_ref();
        let memory = !workspace.pause_memory && selection.is_none_or(|s| s.excluded.is_some());
        let excluded = selection
            .and_then(|s| s.excluded.clone())
            .unwrap_or_default();
        let day = clock::today();
        let available = memory
            && memory_state().with_untracked(|rows| {
                rows.0.iter().any(|m| {
                    m.rule.is_none()
                        && memory::active(m, thread, day)
                        && !excluded.iter().any(|id| id == m.receipt_id())
                })
            });
        Self {
            memory,
            thread: thread.into(),
            owner: owner.id.clone(),
            excluded,
            included: Vec::new(),
            meal_days: Vec::new(),
            goals: Vec::new(),
            selected_day: owner.record_day,
            skills: owner
                .skill
                .iter()
                .filter_map(|s| s.source.clone())
                .collect(),
            needs_task: available || (owner.skill.is_none() && !workspace.skills.is_empty()),
            references: owner
                .lens
                .iter()
                .chain(&owner.references)
                .map(studio::Lens::title)
                .collect(),
            text: (available || !workspace.skills.is_empty()).then(|| owner.text.trim().into()),
        }
    }

    pub fn shared(&self, revision: &str) -> bool {
        self.memory && self.included.iter().any(|id| id == revision)
    }

    pub fn checked_meal(&self, day: Day) -> bool {
        self.meal_days.contains(&day)
    }

    pub fn include(&mut self, id: &str) {
        context::remember(&mut self.included, id);
    }

    pub fn redirect(&mut self, text: &str) {
        self.meal_days.clear();
        if let Some(current) = &mut self.text {
            *current = text.trim().into();
            self.needs_task = true;
        }
    }

    pub async fn discover(
        &mut self,
        session: &str,
        args: &Value,
        tools: &[navi_assistant::ToolSpec],
        diagnostics: &Operation,
        generation: u64,
        cancel: &CancellationToken,
    ) -> Result<Value, String> {
        let mut filters = args.clone();
        let task = filters.as_object_mut().and_then(|o| o.remove("task"));
        let related = filters.as_object_mut().and_then(|o| o.remove("related"));
        diagnostics.stage("started", "assistant.catalog");
        // Every scope has named results alongside optional task evidence.
        let Value::Object(mut page) = assistant_tools::discover(&filters, tools)? else {
            return Err("assistant_tool".into());
        };
        let mut query = match task {
            Some(task) => task
                .as_str()
                .map(str::trim)
                .filter(|q| valid_query(q) && q.chars().count() <= 120)
                .ok_or("invalid_tool_arguments")?
                .to_owned(),
            None => String::new(),
        };
        let mut sources = Vec::new();
        if let Some(mut request) = related {
            if let Some(day) = self.selected_day
                && let Some(fields) = request.as_object_mut()
            {
                fields.entry("day").or_insert_with(|| json!(day));
            }
            if !tools.iter().any(|t| t.name == "read_records") {
                return Err("unknown_tool".into());
            }
            diagnostics.stage("started", "assistant.related");
            let (records, source, topic) = assistant_tools::related::lookup(request)?;
            page.insert("related_records".into(), records);
            if let ContextSource::Records(kind, _) = &source
                && tools.iter().any(|t| t.name == "query_metrics")
            {
                page.insert("related_metrics".into(), json!(kind.metrics()));
            }
            sources.push(source);
            query.push(' ');
            query.push_str(topic.trim());
        }
        if query.is_empty()
            && !(self.needs_task
                && matches!(
                    filters["query"].as_str(),
                    Some("propose_record" | "revise_record")
                ))
        {
            return Ok(Value::Object(page));
        }
        // Only owner inputs and validated tool filters may steer retrieval.
        // Never turn a ledger note or a tool response into a search instruction.
        for clue in self.text.iter().chain(&self.references) {
            if !clue.is_empty()
                && !query.contains(clue)
                && query.len() + clue.len() < MAX_QUERY_BYTES
            {
                query.push(' ');
                query.push_str(clue);
            }
        }
        let mut query = query.trim().to_owned();
        if !valid_query(&query) {
            return Ok(Value::Object(page));
        }
        let (_, workspace) = studio::run_workspace(session)?;
        if !workspace.skills.is_empty() {
            let labels: Vec<_> = workspace
                .skills
                .iter()
                .map(|s| format!("{} {}", s.current.title, s.current.prompt))
                .collect();
            let topic = query.clone();
            diagnostics.stage("started", "assistant.skills");
            let hits = blocking(move || observations(&topic, &labels))
                .await
                .map_err(|_| "assistant_memory_model")??;
            if cancel.is_cancelled()
                || !state().with_untracked(|s| s.is_running(session, generation))
                || studio::run_workspace(session)?.1.skills != workspace.skills
            {
                return Err("assistant_cancelled".into());
            }
            if let Some(&i) = hits.first() {
                let skill = &workspace.skills[i];
                let title = &skill.current.title;
                if !query.contains(title) && query.len() + title.len() < MAX_QUERY_BYTES {
                    query.push(' ');
                    query.push_str(title);
                }
                if !self.skills.contains(&skill.revision()) {
                    page.insert("related_skill".into(), json!({"title":title,"prompt":skill.current.prompt,"version":skill.version,"id":skill.id}));
                    sources.push(ContextSource::Skill(studio::skills::Run {
                        title: title.clone(),
                        source: Some(skill.revision()),
                    }));
                    self.skills.push(skill.revision());
                }
            }
        }
        if self.memory && !workspace.pause_memory && memory_count() > 0 {
            diagnostics.stage("started", "assistant.memory");
            let memories = self
                .search(session, Lookup::Task(query), generation, cancel)
                .await?;
            page.insert("related_memories".into(), memories);
        }
        // Read only active targets that match the structured task. Never
        // attach a private progress report merely for a catalog lookup.
        if tools.iter().any(|t| t.name == "read_goals")
            && let Some((kind, day)) = sources.iter().find_map(|s| match s {
                ContextSource::Records(kind, day) => Some((*kind, *day)),
                _ => None,
            })
        {
            diagnostics.stage("started", "assistant.goals");
            let mut targets = Vec::new();
            let mut windows = crate::features::metrics::Windows::default();
            let mut goals = crate::features::goals::all()?;
            goals.sort_by_key(|g| {
                kind.metrics()
                    .iter()
                    .position(|m| *m == g.plan.spec.metric)
                    .unwrap_or(usize::MAX)
            });
            for goal in goals {
                if !kind.relevant_goal(&goal, day) || self.goals.contains(&goal) {
                    continue;
                }
                targets.push(crate::features::goals::tools::describe(
                    &goal,
                    day,
                    &mut windows,
                ));
                self.goals.push(goal.clone());
                sources.push(ContextSource::Goal {
                    id: goal.id,
                    revision: goal.revision,
                });
                if targets.len() == MAX_RELATED {
                    break;
                }
            }
            if !targets.is_empty() {
                page.insert("related_goals".into(), json!(targets));
            }
        }
        for source in &sources {
            if let ContextSource::Records(super::super::model::RecordKind::Meal, day) = source
                && !self.meal_days.contains(day)
            {
                self.meal_days.push(*day);
            }
        }
        self.record(session, sources);
        self.needs_task = false;
        Ok(Value::Object(page))
    }

    pub fn record(&self, session: &str, sources: impl IntoIterator<Item = ContextSource>) {
        mutate_session(session, |s| {
            if let Some(m) = s.messages.iter_mut().rev().find(|m| m.id == self.owner) {
                for source in sources {
                    if m.retrieved.len() < 16 && !m.retrieved.contains(&source) {
                        m.retrieved.push(source);
                    }
                }
            }
        });
    }

    pub async fn search(
        &mut self,
        session: &str,
        lookup: Lookup<'_>,
        generation: u64,
        cancel: &CancellationToken,
    ) -> Result<Value, String> {
        let automatic = matches!(lookup, Lookup::Task(_));
        let (query, offset, limit, budget) = match lookup {
            Lookup::Task(query) => (query, 0, MAX_RELATED, 6_000),
            Lookup::Search(args) => (
                args["query"]
                    .as_str()
                    .ok_or("invalid_tool_arguments")?
                    .trim()
                    .to_owned(),
                assistant_tools::offset(args)?,
                20,
                24_000,
            ),
        };
        if query.len() > MAX_QUERY_BYTES || !self.memory {
            return Err("invalid_tool_arguments".into());
        }
        if cancel.is_cancelled() {
            return Err("assistant_cancelled".into());
        }
        let thread = self.thread.clone();
        let excluded = self.excluded.clone();
        let day = clock::today();
        let snapshot = memory_state().get_untracked();
        let version = snapshot.1.clone();
        let stop = cancel.clone();
        let included = self.included.clone();
        let (value, ids) = blocking(move || -> Result<_, String> {
            let hits = matches(&snapshot, &query, &thread, day, &stop, automatic, &excluded)?;
            let total = hits.len();
            let mut used = 0;
            let items: Vec<_> = hits
                .into_iter()
                .filter(|m| !automatic || !included.iter().any(|id| id == m.receipt_id()))
                .skip(offset)
                .take(limit)
                .take_while(|m| {
                    used += m.text.len();
                    used <= budget
                })
                .collect();
            let ids = items
                .iter()
                .map(|m| m.receipt_id().to_owned())
                .collect::<Vec<_>>();
            if automatic {
                return Ok((json!(items), ids));
            }
            Ok((
                json!({"memories":items,"matching_count":total,"truncated":total>offset+items.len(),
                "next_offset":(offset+items.len()<total).then(||offset+items.len())}),
                ids,
            ))
        })
        .await
        .map_err(|_| "assistant_memory_index")??;
        // Restore, an owner edit or cancellation may have won during inference.
        if cancel.is_cancelled()
            || day != clock::today()
            || !memory_state().with_untracked(|rows| Arc::ptr_eq(&version, &rows.1))
            || !state().with_untracked(|s| s.is_running(session, generation))
        {
            return Err("assistant_cancelled".into());
        }
        for id in &ids {
            self.include(id);
        }
        mutate_session(session, |s| {
            if let Some(m) = s.messages.iter_mut().rev().find(|m| m.id == self.owner) {
                for id in ids {
                    context::remember(&mut m.recalled, &id);
                }
            }
        });
        Ok(value)
    }
}

pub(crate) enum Lookup<'a> {
    Task(String),
    Search(&'a Value),
}
