import { Progress } from "./views";

const PROVIDER = "daily-checklist";
const SERVICE = "daily-status";
const VERSION = "1.0.0";

function query(day: string, done: boolean): NaviExtension.Effect {
  return {
    type: "query",
    id: done ? "done" : "pending",
    query: {
      type: "service-call",
      provider: PROVIDER,
      service: SERVICE,
      version: VERSION,
      input: { day, done },
    },
  };
}

function count(value: NaviExtension.Json | undefined): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 0) {
    throw new Error("Invalid checklist service count");
  }
  return value;
}

function clearPending(state: Readonly<NaviExtension.State>): NaviExtension.State {
  const next = { ...state };
  delete next["pending-count"];
  delete next["pending-day"];
  return next;
}

function begin(day: string, state: Readonly<NaviExtension.State>): NaviExtension.Output {
  return { effect: query(day, false), state: { ...clearPending(state), day } };
}

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  const { api, slot } = request;
  const day = typeof api.state.day === "string" ? api.state.day : api.today;
  const event = api.event;
  if (event?.type === "action") {
    if (event.id === "day-today") {
      return begin(api.today, api.state);
    }
    if (event.id === "day-prev" || event.id === "day-next") {
      const payload = event.payload;
      if (
        typeof payload === "object" &&
        payload !== null &&
        !Array.isArray(payload) &&
        typeof payload.day === "string"
      ) {
        return begin(payload.day, api.state);
      }
    }
  }
  if (event?.type === "query-result" && event.query === "service-call") {
    const result = event.value;
    // The host binds each reply to this exact dependency and query. The day
    // check also keeps the two staged calls tied to one selected date.
    if (
      result.provider !== PROVIDER ||
      result.service !== SERVICE ||
      result.version !== VERSION ||
      result.input.day !== day
    ) {
      throw new Error("Unexpected checklist service reply");
    }
    if (event.id === "pending" && result.input.done === false) {
      const pending = count(result.value.count);
      return {
        effect: query(day, true),
        state: { ...api.state, "pending-count": pending, "pending-day": day },
      };
    }
    if (event.id === "done" && result.input.done === true && api.state["pending-day"] === day) {
      const pending = count(api.state["pending-count"]);
      const done = count(result.value.count);
      if (!Number.isSafeInteger(pending + done)) {
        throw new Error("Invalid checklist total");
      }
      return {
        views: [{ slot, view: Progress({ day, today: api.today, pending, done }) }],
        // Counts only bridge the current query chain. Keep the date, not
        // any service data, in the accepted page state.
        state: clearPending(api.state),
      };
    }
    throw new Error("Incomplete checklist service chain");
  }
  return begin(day, api.state);
}
