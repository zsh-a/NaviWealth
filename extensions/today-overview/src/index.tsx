import { PAGE_SIZE, TODAY_KINDS } from "./timeline";
import { Denied, TodayPage } from "./view";

type State = Readonly<NaviExtension.State>;
const STAGE = "today-stage";
const ACTIONS: readonly NaviExtension.TodayAction[] = [
  "new-entry",
  "records",
  "spending",
  "calorie-goal",
  "body",
  "log-weight",
  "garmin",
  "sync-garmin",
  "garmin-settings",
  "review",
  "settings",
  "scale",
];
function offset(value: unknown): number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : 0;
}
function clean(state: State): NaviExtension.State {
  const next = { ...state };
  delete next[STAGE];
  return next;
}
function requestSummary(
  day: string,
  state: State,
  at = state.day === day ? offset(state.offset) : 0,
): NaviExtension.Output {
  return {
    effect: { type: "query", id: "today", query: { type: "today-summary" } },
    state: { ...clean(state), day, offset: at },
  };
}
function requestRecords(day: string, state: State, at: number): NaviExtension.Output {
  return {
    effect: {
      type: "query",
      id: "today-records",
      query: {
        type: "records",
        from: day,
        to: day,
        kinds: [...TODAY_KINDS],
        search: null,
        weights_only: false,
        page: { offset: at, limit: PAGE_SIZE },
      },
    },
    state: { ...state, day, offset: at },
  };
}
function stagedSummary(day: string, state: State): NaviExtension.TodaySummary {
  // Only the preceding validated today-summary reply writes this private
  // query-stage key; no control exposes it. The host carries it unchanged.
  const value = state[STAGE];
  if (typeof value !== "object" || value === null || Array.isArray(value) || value.day !== day) {
    throw new Error("Missing current Today summary");
  }
  return value as NaviExtension.TodaySummary;
}
function payload(
  event: Extract<NaviExtension.Interaction, { type: "action" }>,
): Record<string, NaviExtension.Json> {
  return typeof event.payload === "object" &&
    event.payload !== null &&
    !Array.isArray(event.payload)
    ? event.payload
    : {};
}
function recordCommand(
  day: string,
  event: Extract<NaviExtension.Interaction, { type: "action" }>,
): NaviExtension.Command | null {
  const data = payload(event);
  const ref = data.record;
  if (
    !/^record-\d+$/.test(event.id) ||
    typeof ref !== "object" ||
    ref === null ||
    Array.isArray(ref) ||
    ref.day !== day ||
    typeof ref.id !== "string" ||
    (ref.kind !== "transaction" && ref.kind !== "meal" && ref.kind !== "event") ||
    (data.action !== "open" && data.action !== "edit" && data.action !== "delete")
  ) {
    return null;
  }
  return {
    type: "record-action",
    record: { day, kind: ref.kind, id: ref.id },
    action: data.action,
  };
}
export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  const { api, slot } = request;
  if (!api.can("read-today")) {
    return { views: [{ slot, view: Denied() }], state: clean(api.state) };
  }
  const event = api.event;
  if (event?.type === "action") {
    const target =
      event.id === "setup-model" ? "settings" : ACTIONS.find((action) => action === event.id);
    if (target) {
      return { effect: { type: "command", command: { type: "today-action", target } } };
    }
    const record = api.can("read-records") ? recordCommand(api.today, event) : null;
    if (record) {
      return { effect: { type: "command", command: record } };
    }
    if (event.id === "records-prev" || event.id === "records-next") {
      return requestSummary(api.today, api.state, offset(payload(event).offset));
    }
  }
  if (event?.type === "query-result" && event.id === "today" && event.query === "today-summary") {
    const summary = event.value;
    if (summary.day !== api.today) {
      throw new Error("Unexpected Today summary date");
    }
    if (!api.can("read-records") || summary.first_use) {
      return {
        views: [
          {
            slot,
            view: TodayPage({
              summary,
              page: null,
              readable: api.can("read-records"),
              isTab: api.scope.type === "tab",
            }),
          },
        ],
        state: clean(api.state),
      };
    }
    const staged = {
      ...summary,
      garmin: {
        ...summary.garmin,
        summary: summary.garmin.summary === null ? null : { ...summary.garmin.summary },
      },
    };
    return requestRecords(api.today, { ...api.state, [STAGE]: staged }, offset(api.state.offset));
  }
  if (event?.type === "query-result" && event.id === "today-records" && event.query === "records") {
    const summary = stagedSummary(api.today, api.state);
    const { from, to, kinds, page } = event.value;
    if (
      from !== api.today ||
      to !== api.today ||
      kinds.length !== TODAY_KINDS.length ||
      !TODAY_KINDS.every((kind) => kinds.includes(kind)) ||
      page.offset !== offset(api.state.offset) ||
      page.limit !== PAGE_SIZE
    ) {
      throw new Error("Unexpected Today record page");
    }
    const lastPage = Math.max(0, Math.floor((page.total - 1) / PAGE_SIZE) * PAGE_SIZE);
    if (page.offset > lastPage) {
      return requestRecords(api.today, api.state, lastPage);
    }
    return {
      views: [
        {
          slot,
          view: TodayPage({ summary, page, readable: true, isTab: api.scope.type === "tab" }),
        },
      ],
      state: clean(api.state),
    };
  }
  return requestSummary(api.today, api.state);
}
