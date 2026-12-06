//! One QuickJS runtime per extension, with memory, stack and time limits. The script defines
//! one handle(request) entry that takes a frozen request and returns plain data.
//! There is no host callback at all: the snapshot is the only way in.

use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

use rquickjs::{Context, Ctx, Runtime};

use crate::error::ExtError;

/// Resource limits for one extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub memory_bytes: usize,
    pub stack_bytes: usize,
    pub run_budget: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            memory_bytes: 8 * 1024 * 1024,
            stack_bytes: 256 * 1024,
            run_budget: Duration::from_millis(100),
        }
    }
}

// Builds the public request from the snapshot and calls the only package entry.
const PRELUDE: &str = r#"
Object.defineProperty(globalThis, "__invoke", { writable: false, configurable: false, value: (json) => {
  const request = JSON.parse(json);
  const deepFreeze = value => {
    if (value !== null && typeof value === "object" && !Object.isFrozen(value)) {
      Object.values(value).forEach(deepFreeze);
      Object.freeze(value);
    }
    return value;
  };
  const fn = globalThis.handle;
  if (typeof fn !== "function") throw new Error("missing entry: handle");
  const makeApi = (input, view) => Object.freeze({
    version: "2",
    event: deepFreeze(input.event || null),
    today: input.today,
    scope: deepFreeze(input.scope || {type:"today"}),
    ...(view ? {state: deepFreeze(input.state || {})} : {}),
    can: (permission) => (input.permissions || []).includes(permission),
    query: Object.freeze({
      sharedSource: provider => {
        const found=(input.shared||[]).find(s=>s.provider===provider);
        if (!found) throw new Error("shared provider not granted");
        return Object.freeze({provider:found.provider,version:found.version});
      },
      sharedFacts: provider => {
        const found=(input.shared||[]).find(s=>s.provider===provider);
        if (!found) throw new Error("shared provider not granted");
        return found.facts.map(f=>Object.freeze({...f}));
      },
      sharedEvents: (provider,kindId) => {
        const found=(input.shared||[]).find(s=>s.provider===provider);
        const kind=found && found.records.find(k=>k.kind.id===kindId);
        if (!kind) throw new Error("shared record kind not granted");
        return kind.events.map(e=>Object.freeze({...e}));
      },
      sharedKind: (provider,kindId) => {
        const found=(input.shared||[]).find(s=>s.provider===provider);
        const kind=found && found.records.find(k=>k.kind.id===kindId);
        if (!kind) throw new Error("shared record kind not granted");
        return Object.freeze({...kind.kind});
      },
      transactions: () => {
        if (!input.transactions) throw new Error("permission denied: read-finance");
        return input.transactions.map((t) => Object.freeze({ ...t }));
      },
      events: () => {
        if (!input.events) throw new Error("own events were not requested");
        return input.events.map((event) => Object.freeze({ ...event }));
      },
      holding: () => {
        if (!input.holding) throw new Error("permission denied or no selected holding");
        return Object.freeze({ ...input.holding });
      },
      health: () => {
        if (!input.health) throw new Error("health series not granted or requested in this scope");
        return deepFreeze(input.health);
      },
      record: () => {
        if (!input.record) throw new Error("selected record not granted or available");
        return deepFreeze(input.record);
      },
    }),
    storage: Object.freeze({ get: (key) => (key in input.storage ? input.storage[key] : null) }),
  });
  const prepared = request.type === "view"
    ? Object.freeze({type: "view", slot: request.slot, api: makeApi(request.api, true)})
    : request.type === "assistant-tool"
      ? Object.freeze({type: "assistant-tool", id: request.id, api: makeApi(request.api, false)})
      : deepFreeze(request);
  const out = fn(prepared);
  return JSON.stringify(out === undefined ? {} : out);
} });
"#;

pub(crate) struct Sandbox {
    _runtime: Runtime,
    context: Context,
    deadline: Rc<Cell<Option<Instant>>>,
}

impl Sandbox {
    /// Creates the runtime with `limits` and evaluates the extension `script` once.
    pub(crate) fn new(script: &str, limits: Limits) -> Result<Self, ExtError> {
        let runtime = Runtime::new().map_err(|e| ExtError::Script(e.to_string()))?;
        runtime.set_memory_limit(limits.memory_bytes);
        runtime.set_max_stack_size(limits.stack_bytes);
        let deadline: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
        let watch = deadline.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || {
            watch.get().is_some_and(|d| Instant::now() > d)
        })));
        let context = Context::full(&runtime).map_err(|e| ExtError::Script(e.to_string()))?;
        let sandbox = Sandbox {
            _runtime: runtime,
            context,
            deadline,
        };
        sandbox.eval(PRELUDE, limits.run_budget)?;
        sandbox.eval(script, limits.run_budget)?;
        Ok(sandbox)
    }

    fn eval(&self, source: &str, budget: Duration) -> Result<(), ExtError> {
        self.deadline.set(Some(Instant::now() + budget));
        let result = self.context.with(|ctx| {
            ctx.eval::<(), _>(source)
                .map_err(|_| ExtError::from_exception(caught(&ctx)))
        });
        self.deadline.set(None);
        result
    }

    /// Explicitly verifies the executable contract even when a sample's
    /// authorized input becomes empty before dispatch (e.g. an old import).
    pub(crate) fn require_handler(&self, budget: Duration) -> Result<(), ExtError> {
        self.eval(
            "if (typeof globalThis.handle !== 'function') throw new Error('missing entry: handle');",
            budget,
        )
    }

    /// Calls `handle(request)` on a typed host request; returns the result as JSON text.
    pub(crate) fn call(&self, request_json: &str, budget: Duration) -> Result<String, ExtError> {
        self.deadline.set(Some(Instant::now() + budget));
        let result = self.context.with(|ctx| {
            let invoke: rquickjs::Function = ctx
                .globals()
                .get("__invoke")
                .map_err(|e| ExtError::Script(e.to_string()))?;
            invoke
                .call::<_, String>((request_json,))
                .map_err(|_| ExtError::from_exception(caught(&ctx)))
        });
        self.deadline.set(None);
        result
    }
}

fn caught(ctx: &Ctx) -> String {
    let value = ctx.catch();
    if let Some(ex) = value.as_exception() {
        return ex.message().unwrap_or_else(|| "exception".into());
    }
    value
        .as_string()
        .and_then(|s| s.to_string().ok())
        .unwrap_or_else(|| "exception".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox(script: &str) -> Sandbox {
        Sandbox::new(script, Limits::default()).unwrap()
    }
    const BUDGET: Duration = Duration::from_millis(100);

    fn request(slot: &str, api: &str) -> String {
        format!(r#"{{"type":"view","slot":"{slot}","api":{api}}}"#)
    }

    #[test]
    fn calls_an_entry_with_the_snapshot() {
        let s = sandbox(
            "function handle({api}) { return { n: api.query.transactions().length, today: api.today }; }",
        );
        let out = s.call(&request("today-cards", r#"{"today":"2026-12-05","transactions":[{"day":"2026-12-01","payee":"x","minor":-1}],"storage":{}}"#), BUDGET).unwrap();
        assert_eq!(out, r#"{"n":1,"today":"2026-12-05"}"#);
    }

    #[test]
    fn old_global_entry_is_never_called() {
        let s = sandbox("function today() { return {legacy:true}; }");
        let result = s.call(
            &request("today-cards", r#"{"today":"d","storage":{}}"#),
            BUDGET,
        );
        assert_eq!(
            result,
            Err(ExtError::Script("missing entry: handle".into()))
        );
        assert!(s.require_handler(BUDGET).is_err());
    }

    #[test]
    fn unified_non_view_request_preserves_only_its_typed_payload() {
        let s = sandbox(
            "function handle(request) { return { type:request.type, name:request.file.name, frozen:Object.isFrozen(request.file), api:'api' in request }; }",
        );
        let out = s
            .call(
                r#"{"type":"statement-import","file":{"name":"example.csv","text":"hello"}}"#,
                BUDGET,
            )
            .unwrap();
        assert_eq!(
            out,
            r#"{"type":"statement-import","name":"example.csv","frozen":true,"api":false}"#
        );
    }

    #[test]
    fn ungranted_data_is_absent_and_reading_it_throws() {
        let s = sandbox("function handle({api}) { return api.query.transactions(); }");
        let err = s
            .call(
                &request("today-cards", r#"{"today":"2026-12-05","storage":{}}"#),
                BUDGET,
            )
            .unwrap_err();
        assert_eq!(
            err,
            ExtError::Script("permission denied: read-finance".into())
        );
    }

    #[test]
    fn no_ambient_capabilities_and_the_api_is_frozen() {
        let s = sandbox(
            "function handle({api}) { const g = ['require','fetch','XMLHttpRequest','process','std','os','WebSocket','importScripts']
               .filter((k) => typeof globalThis[k] !== 'undefined');
             let frozen = false; try { api.query.transactions = null; } catch (e) { frozen = true; }
             return { g, frozen: frozen && Object.isFrozen(api) }; }",
        );
        assert_eq!(
            s.call(
                &request("today-cards", r#"{"today":"d","storage":{}}"#),
                BUDGET
            )
            .unwrap(),
            r#"{"g":[],"frozen":true}"#
        );
    }

    #[test]
    fn limits_stop_loops_memory_and_recursion_and_the_sandbox_survives() {
        let s = sandbox(
            "function handle({slot}) {
                if (slot === 'today-cards') while (true) {}
                if (slot === 'settings') { const a = []; while (true) a.push(new Array(100000).fill(1)); }
                if (slot === 'review-sections') { const f = () => f() + 1; return f(); }
                return { fine: true };
             }",
        );
        let input = r#"{"today":"d","storage":{}}"#;
        let t = Instant::now();
        assert_eq!(
            s.call(&request("today-cards", input), Duration::from_millis(30)),
            Err(ExtError::Timeout)
        );
        assert!(t.elapsed() < Duration::from_millis(500));
        assert_eq!(
            s.call(&request("settings", input), Duration::from_secs(5)),
            Err(ExtError::OutOfMemory)
        );
        assert_eq!(
            s.call(&request("review-sections", input), Duration::from_secs(1)),
            Err(ExtError::StackOverflow)
        );
        assert_eq!(
            s.call(&request("extension-page", input), BUDGET).unwrap(),
            r#"{"fine":true}"#
        );
    }

    #[test]
    fn extensions_do_not_share_globals() {
        let a = sandbox("globalThis.secret = 42; function handle() { return {}; }");
        let b = sandbox("function handle() { return { seen: typeof secret }; }");
        let _ = a.call(
            &request("today-cards", r#"{"today":"d","storage":{}}"#),
            BUDGET,
        );
        assert_eq!(
            b.call(
                &request("today-cards", r#"{"today":"d","storage":{}}"#),
                BUDGET
            )
            .unwrap(),
            r#"{"seen":"undefined"}"#
        );
    }
}
