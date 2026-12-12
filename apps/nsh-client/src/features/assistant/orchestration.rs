//! A short, turn-local itinerary for dependent tool calls. Never a job queue:
//! the model must issue every call, and the host still owns every permission.
//! Only native tool results count towards progress after a restart.
use super::*;
use navi_assistant::{ToolHandler, ToolSpec};
use serde::Deserialize;
use std::collections::{HashSet, VecDeque};

pub const NAME: &str = "plan_work";
const MAX_STEPS: usize = 4;
const MAX_REVISIONS: usize = 2;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub tool: String,
    pub purpose: String,
}

pub fn parse(args: &Value) -> Result<Vec<Step>, String> {
    let steps: Vec<Step> =
        serde_json::from_value(args["steps"].clone()).map_err(|_| "invalid_tool_arguments")?;
    if !(1..=MAX_STEPS).contains(&steps.len())
        || steps.iter().any(|s| {
            s.tool == NAME
                || !store::valid_id(&s.tool)
                || s.purpose.trim().is_empty()
                || s.purpose.chars().count() > 60
                || s.purpose.chars().any(char::is_control)
        })
    {
        return Err("invalid_tool_arguments".into());
    }
    Ok(steps)
}

#[derive(Default)]
struct Itinerary {
    pending: VecDeque<Step>,
    completed: usize,
    revisions: usize,
    failures: usize,
    // Only a successful public fetch is reusable. Local snapshots, extension
    // grants and proposals must be rechecked by their owners on every call.
    last_web: Option<(String, Value, Value)>,
}

impl Itinerary {
    fn update(&mut self, args: &Value, allowed: &HashSet<String>) -> Result<Value, String> {
        let steps = parse(args)?;
        if self.revisions == 0 && steps.len() < 2 {
            return Err("invalid_tool_arguments".into());
        }
        if self.revisions > MAX_REVISIONS || self.completed + steps.len() > MAX_STEPS {
            return Err("plan_limit".into());
        }
        for (i, step) in steps.iter().enumerate() {
            if !allowed.contains(&step.tool) {
                return Err("plan_unknown_tool".into());
            }
            if i + 1 < steps.len()
                && (step.tool.starts_with("propose_")
                    || matches!(step.tool.as_str(), "ask_user" | "revise_record"))
            {
                return Err("plan_review_must_be_last".into());
            }
        }
        self.pending = steps.into();
        self.revisions += 1;
        self.failures = 0;
        Ok(
            json!({"completed":self.completed,"remaining":self.pending.len(),"next":self.pending[0].tool}),
        )
    }
    fn check(&self, name: &str) -> Result<(), String> {
        if self.revisions == 0 || name == "ask_user" {
            return Ok(());
        }
        if self.failures >= 2 {
            return Err("plan_revise_or_stop".into());
        }
        if self.pending.front().is_none_or(|s| s.tool != name) {
            return Err("plan_follow_order_or_revise".into());
        }
        Ok(())
    }
    fn settle(&mut self, name: &str, success: bool) {
        if self.pending.front().is_some_and(|s| s.tool == name) {
            if success {
                self.pending.pop_front();
                self.completed += 1;
                self.failures = 0;
            } else {
                self.failures += 1;
            }
        }
    }
}

/// pi-rust executes host tools sequentially. The mutex only protects the
/// synchronous transitions; no lock is held while waiting for a host result.
pub fn bind(tools: &[ToolSpec], invoke: ToolHandler) -> ToolHandler {
    let allowed = Arc::new(tools.iter().map(|t| t.name.clone()).collect::<HashSet<_>>());
    let state = Arc::new(Mutex::new(Itinerary::default()));
    Arc::new(move |name, args| {
        let state = state.clone();
        let invoke = invoke.clone();
        let allowed = allowed.clone();
        Box::pin(async move {
            {
                let mut plan = state.lock().map_err(|_| "assistant_tool")?;
                if name == NAME {
                    return plan.update(&args, &allowed);
                }
                plan.check(&name)?;
                if let Some((tool, request, response)) = &plan.last_web
                    && *tool == name
                    && *request == args
                {
                    let value = response.clone();
                    plan.settle(&name, true);
                    return Ok(value);
                }
            }
            let web = matches!(name.as_str(), "web_fetch" | "web_search");
            let request = web.then(|| args.clone());
            let mut result = invoke(name.clone(), args).await;
            let mut plan = state.lock().map_err(|_| "assistant_tool")?;
            if (!plan.pending.is_empty() || web)
                && result
                    .as_ref()
                    .is_ok_and(|v| v.to_string().len() > navi_assistant::MAX_TOOL_RESULT_BYTES)
            {
                result = Err("assistant_tool_result_limit".into());
            }
            plan.settle(&name, result.is_ok());
            if let (Some(request), Ok(value)) = (request, &result) {
                plan.last_web = Some((name, request, value.clone()));
            }
            result
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replanning_preserves_the_completed_prefix_and_never_authorizes_a_tool() {
        let allowed = ["read_records", "analyze_records", "ask_user"]
            .into_iter()
            .map(str::to_string)
            .collect();
        let args = |tools: &[&str]| json!({"steps":tools.iter().map(|t|json!({"tool":t,"purpose":"Review"})).collect::<Vec<_>>()});
        let mut plan = Itinerary::default();
        assert!(
            plan.update(&args(&["read_records", "memory_search"]), &allowed)
                .is_err()
        );
        assert!(
            plan.update(&args(&["ask_user", "read_records"]), &allowed)
                .is_err()
        );
        plan.update(&args(&["read_records", "analyze_records"]), &allowed)
            .unwrap();
        assert!(plan.check("analyze_records").is_err());
        plan.settle("read_records", true);
        for _ in 0..2 {
            plan.check("analyze_records").unwrap();
            plan.settle("analyze_records", false);
        }
        assert!(plan.check("analyze_records").is_err());
        assert!(plan.check("ask_user").is_ok());
        let revised = plan.update(&args(&["read_records"]), &allowed).unwrap();
        assert_eq!(revised["completed"], 1);
        assert_eq!(revised["remaining"], 1);
        plan.settle("read_records", true);
        assert!(plan.check("read_records").is_err());
    }
}
