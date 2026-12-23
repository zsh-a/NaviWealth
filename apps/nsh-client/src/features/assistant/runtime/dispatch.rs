//! The owner thread rechecks a run after asynchronous work, before publishing results.
use super::*;

pub(super) struct Dispatch<'a> {
    pub segment: &'a str,
    pub generation: u64,
    pub cancel: &'a CancellationToken,
    pub offer: assistant_tools::Offer,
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

    pub async fn execute(&self, name: &str, args: &Value) -> Result<Value, String> {
        self.check()?;
        let result = match assistant_tools::handler(name) {
            Handler::MemorySearch => {
                recall::search(self.segment, args, self.generation, self.cancel).await
            }
            Handler::ReadRecords => assistant_tools::read(args, self.cancel).await,
            Handler::History => search_thread_history(self.segment.into(), args).await,
            Handler::FindActions => assistant_tools::discover(args, self.offer, &self.extensions),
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
