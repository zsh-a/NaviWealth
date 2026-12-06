import { shiftDay } from "../../sdk/dates";
import { DayView, HealthDenied, Overview, OverviewDenied, type WeightForm } from "./views";

type Period = "week" | "month";
type FeatureScope = Extract<NaviExtension.Scope, { type: "feature" }>;

function weightForm(api: NaviExtension.API): WeightForm {
  const stored = api.state["weight-entry"];
  const input = typeof stored === "string" && stored.length <= 6 ? stored : "";
  const trimmed = input.trim();
  const value = /^\d{2,3}(?:\.\d{1,2})?$/.test(trimmed) ? Number(trimmed) : null;
  const kg = value !== null && value >= 20 && value <= 400 ? value : null;
  return { allowed: api.can("propose-records"), input, kg };
}

function query(id: string, from: string, to: string): NaviExtension.Effect {
  return { type: "query", id, query: { type: "health", from, to } };
}

function result(
  event: NaviExtension.Interaction | null,
  id: string,
): NaviExtension.HealthSummary | null {
  if (event?.type !== "query-result" || event.query !== "health" || event.id !== id) {
    return null;
  }
  return event.value;
}

// The nested feature route has its own state and data request. It never
// depends on an observation cached by the calling page.
function observation(
  api: NaviExtension.API,
  scope: FeatureScope,
  slot: NaviExtension.Slot,
): NaviExtension.Output {
  if (scope.route !== "observation" || typeof scope.params.day !== "string") {
    throw new Error("Unsupported feature route");
  }
  if (!api.can("read-health-series")) {
    return { views: [{ slot, view: HealthDenied() }] };
  }
  const summary = result(api.event, "observation");
  if (summary) {
    return { views: [{ slot, view: DayView({ summary }) }] };
  }
  const day = scope.params.day;
  return { effect: query("observation", day, day) };
}

function overview(api: NaviExtension.API, slot: NaviExtension.Slot): NaviExtension.Output {
  const event = api.event;
  const weight = weightForm(api);
  if (
    event?.type === "action" &&
    event.id === "propose-weight" &&
    weight.allowed &&
    weight.kg !== null
  ) {
    return {
      effect: {
        type: "command",
        command: {
          type: "propose-records",
          records: [{ kind: "weight", day: api.today, weight_kg: weight.kg }],
        },
      },
    };
  }
  if (!api.can("read-health-series")) {
    return { views: [{ slot, view: OverviewDenied({ weight }) }] };
  }
  if (
    event?.type === "action" &&
    (event.id === "observe-weight" || event.id === "observe-nutrition")
  ) {
    const payload = event.payload;
    if (
      payload !== null &&
      typeof payload === "object" &&
      !Array.isArray(payload) &&
      typeof payload.day === "string"
    ) {
      return {
        effect: {
          type: "command",
          command: { type: "open-page", route: "observation", params: { day: payload.day } },
        },
      };
    }
  }
  const summary = result(event, "week") ?? result(event, "month");
  if (summary) {
    return { views: [{ slot, view: Overview({ summary, weight }) }] };
  }
  const selected =
    event?.type === "action" && (event.id === "week" || event.id === "month") ? event.id : null;
  const period: Period = selected ?? (api.state.period === "month" ? "month" : "week");
  const from = shiftDay(api.today, period === "week" ? -6 : -29);
  const effect = query(period, from, api.today);
  if (selected === null) {
    return { effect };
  }
  // Stage the owner's transient selection with the query; no durable data is written.
  return { effect, state: { ...api.state, period } };
}

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  const { api, slot } = request;
  if (api.scope.type === "feature") {
    return observation(api, api.scope, slot);
  }
  return overview(api, slot);
}
