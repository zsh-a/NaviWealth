//! A short, turn-local itinerary for dependent tool calls. Never a job queue:
//! the model must issue every call, and the host still owns every permission.
//! Only native tool results count towards progress after a restart.
use super::*;
use assistant_tools::Handler;
use navi_assistant::{ToolHandler, ToolOutput, ToolSpec};
use serde::Deserialize;
use std::collections::HashSet;

pub const NAME: &str = "plan_work";

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub tool: String,
    pub purpose: String,
}

pub fn parse(args: &Value) -> Result<Vec<Step>, String> {
    let steps: Vec<Step> =
        serde_json::from_value(args["steps"].clone()).map_err(|_| "invalid_tool_arguments")?;
    if !(1..=navi_assistant::MAX_TURNS).contains(&steps.len())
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
pub(super) struct Progress {
    pub pending: Vec<Step>,
    pub completed: usize,
}

impl Progress {
    // Extra calls are allowed; one successful result settles at most one step.
    pub fn settle(&mut self, name: &str, success: bool) -> Option<&Step> {
        let i = self.pending.iter().position(|s| s.tool == name)?;
        if !success {
            return Some(&self.pending[i]);
        }
        self.pending.remove(i);
        self.completed += 1;
        None
    }
}
#[derive(Default)]
struct Itinerary {
    progress: Progress,
    // Only a successful public fetch is reusable. Local snapshots, extension
    // grants and proposals must be rechecked by their owners on every call.
    last_web: Option<(String, Value, ToolOutput)>,
}

impl Itinerary {
    fn update(&mut self, args: &Value, allowed: &HashSet<String>) -> Result<Value, String> {
        let steps = parse(args)?;
        if steps.iter().any(|step| !allowed.contains(&step.tool)) {
            return Err("plan_unknown_tool".into());
        }
        self.progress.pending = steps;
        Ok(json!({"completed":self.progress.completed,"remaining":self.progress.pending.len()}))
    }
}

/// pi-rust executes host tools sequentially. The mutex only protects the
/// synchronous transitions; no lock is held while waiting for a host result.
pub fn bind(tools: &[ToolSpec], invoke: ToolHandler) -> ToolHandler {
    let allowed = Arc::new(
        tools
            .iter()
            .flat_map(|tool| match &tool.completion {
                navi_assistant::Completion::Dispatch(targets) => targets.iter(),
                _ => std::slice::from_ref(tool).iter(),
            })
            .map(|t| t.name.clone())
            .collect::<HashSet<_>>(),
    );
    let state = Arc::new(Mutex::new(Itinerary::default()));
    Arc::new(move |name, args| {
        let state = state.clone();
        let invoke = invoke.clone();
        let allowed = allowed.clone();
        Box::pin(async move {
            if !allowed.contains(&name) {
                return Err("unknown_tool".into());
            }
            let handler = assistant_tools::handler(&name);
            {
                let mut plan = state.lock().map_err(|_| "assistant_tool")?;
                if matches!(handler, Handler::Plan) {
                    return plan.update(&args, &allowed).and_then(ToolOutput::encode);
                }
                if let Some((tool, request, response)) = &plan.last_web
                    && *tool == name
                    && *request == args
                {
                    let value = response.clone();
                    plan.progress.settle(&name, true);
                    return Ok(value);
                }
            }
            let web = matches!(handler, Handler::WebFetch | Handler::WebSearch);
            let request = web.then(|| args.clone());
            let result = invoke(name.clone(), args).await;
            let mut plan = state.lock().map_err(|_| "assistant_tool")?;
            plan.progress.settle(&name, result.is_ok());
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
        plan.update(
            &args(&["read_records", "analyze_records", "read_records"]),
            &allowed,
        )
        .unwrap();
        plan.progress.settle("analyze_records", true);
        plan.progress.settle("ask_user", true);
        plan.progress.settle("read_records", false);
        plan.progress.settle("read_records", true);
        assert_eq!(plan.progress.pending.len(), 1);
        assert_eq!(plan.progress.completed, 2);
        let revised = plan.update(&args(&["ask_user"]), &allowed).unwrap();
        assert_eq!(revised["completed"], 2);
        assert_eq!(revised["remaining"], 1);
    }
}
