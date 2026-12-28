//! The owner thread rechecks a run after asynchronous work, before publishing results.
use super::*;

pub(super) struct Dispatch<'a> {
    pub diagnostics: &'a Operation,
    pub resolver: recall::Resolver,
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

    pub async fn execute(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        use crate::features::assistant::model::ContextSource;
        self.check()?;
        let mut sources = Vec::new();
        let result = match assistant_tools::handler(name) {
            Handler::MemorySearch => {
                self.resolver
                    .search(
                        self.segment,
                        recall::Lookup::Search(args),
                        self.generation,
                        self.cancel,
                    )
                    .await
            }
            Handler::ReadGoals => {
                let (page, rows) = crate::features::goals::tools::read(args)?;
                sources.extend(rows.into_iter().map(|g| ContextSource::Goal {
                    id: g.id,
                    revision: g.revision,
                }));
                Ok(page)
            }
            Handler::ReadMetrics => {
                let (page, span, metrics) = crate::features::metrics::query::execute(args)?;
                sources.push(ContextSource::Metrics { span, metrics });
                Ok(page)
            }
            Handler::ReadInsights => {
                let page = studio::insights::read(args).await?;
                if page.get("insights").is_some() {
                    sources.push(ContextSource::Insights(clock::today()))
                }
                Ok(page)
            }
            Handler::ReadRecords => {
                let (page, span) = assistant_tools::read(args, self.cancel).await?;
                sources.push(ContextSource::RecordRange(span));
                Ok(page)
            }
            Handler::History => search_thread_history(self.segment.into(), args).await,
            Handler::FindActions => {
                self.resolver
                    .discover(
                        self.segment,
                        args,
                        &self.tools,
                        self.diagnostics,
                        self.generation,
                        self.cancel,
                    )
                    .await
            }
            Handler::Record => {
                let (proposal, target) = if name == "revise_record" {
                    (
                        args.get("proposal").ok_or("invalid_tool_arguments")?,
                        Some(assistant_tools::string(args, "capture_id", 200)?),
                    )
                } else {
                    (args, None)
                };
                conversation::propose_records(
                    self.segment,
                    proposal,
                    target,
                    &self.resolver,
                    &self.tools,
                )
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
        if !sources.is_empty() {
            self.resolver.record(self.segment, sources);
        }
        result
    }
}
