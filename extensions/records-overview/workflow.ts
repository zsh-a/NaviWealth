import { shiftDay } from "../sdk/dates";
import { RecordDetail } from "./detail";
import { RecordsDenied, TimelineView } from "./list";
import {
  type Filters,
  PAGE_SIZE,
  type Period,
  RECORD_KINDS,
  RECORD_WINDOW_DAYS,
  recordKind,
  recordRef,
} from "./records";

type FeatureScope = Extract<NaviExtension.Scope, { type: "feature" }>;

function period(value: unknown): Period {
  return value === 7 || value === 90 || value === 365 ? value : 30;
}

function offset(value: unknown): number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : 0;
}

function endDay(value: unknown, earliest: string, today: string): string {
  if (
    typeof value !== "string" ||
    value < earliest ||
    value > today ||
    !/^\d{4}-\d{2}-\d{2}$/.test(value)
  ) {
    return today;
  }
  if (!Number.isFinite(Date.parse(`${value}T00:00:00Z`)) || shiftDay(value, 0) !== value) {
    return today;
  }
  return value;
}

function filterSearch(value: unknown): string {
  return typeof value === "string" && Array.from(value).length <= 120 ? value : "";
}

function filterKey(filters: Filters): string {
  return JSON.stringify([filters.from, filters.to, filters.kind, filters.search.trim()]);
}

function readFilters(today: string, state: Readonly<NaviExtension.State>): Filters {
  const earliest = shiftDay(today, 1 - RECORD_WINDOW_DAYS);
  const days = period(state.period);
  const to = endDay(state["range-end"], earliest, today);
  let from = shiftDay(to, 1 - days);
  if (from < earliest) {
    from = earliest;
  }
  const filters: Filters = {
    period: days,
    earliest,
    today,
    from,
    to,
    kind: recordKind(state.kind) ?? "all",
    search: filterSearch(state.search),
    offset: 0,
  };
  if (state["query-key"] === filterKey(filters)) {
    filters.offset = offset(state.offset);
  }
  return filters;
}

function requestRecords(
  filters: Filters,
  state: Readonly<NaviExtension.State>,
  requestedOffset = filters.offset,
): NaviExtension.Output {
  const kinds = filters.kind === "all" ? [...RECORD_KINDS] : [filters.kind];
  return {
    effect: {
      type: "query",
      id: "records",
      query: {
        type: "records",
        from: filters.from,
        to: filters.to,
        kinds,
        search: filters.search.trim() || null,
        page: { offset: requestedOffset, limit: PAGE_SIZE },
      },
    },
    // Only filter controls and pagination are state; results stay in this invocation.
    state: {
      ...state,
      period: filters.period,
      "range-end": filters.to,
      kind: filters.kind,
      search: filters.search,
      "query-key": filterKey(filters),
      offset: requestedOffset,
    },
  };
}

function payload(
  event: NaviExtension.Interaction | null,
): Record<string, NaviExtension.Json> | null {
  if (
    event?.type !== "action" ||
    event.payload === null ||
    typeof event.payload !== "object" ||
    Array.isArray(event.payload)
  ) {
    return null;
  }
  return event.payload;
}

function recordCommand(event: NaviExtension.Interaction | null): NaviExtension.Command | null {
  if (event?.type !== "action") {
    return null;
  }
  const fields = payload(event);
  const record = recordRef(fields?.record);
  const action = fields?.action;
  if (
    !record ||
    (action !== "open" && action !== "edit" && action !== "delete" && action !== "review")
  ) {
    return null;
  }
  if (
    event.id !== `record-${action}` &&
    !(action === "review" && /^record-review-\d+$/.test(event.id))
  ) {
    return null;
  }
  return { type: "record-action", record, action };
}

function periodAction(id: string): Period | null {
  switch (id) {
    case "period-7":
      return 7;
    case "period-30":
      return 30;
    case "period-90":
      return 90;
    case "period-365":
      return 365;
    default:
      return null;
  }
}

export function timelineOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
): NaviExtension.Output {
  if (!api.can("read-records")) {
    return { views: [{ slot, view: RecordsDenied() }] };
  }
  const filters = readFilters(api.today, api.state);
  const event = api.event;
  const command = recordCommand(event);
  if (command) {
    return { effect: { type: "command", command } };
  }
  if (event?.type === "action") {
    const fields = payload(event);
    if (/^record-\d+$/.test(event.id)) {
      const record = recordRef(fields?.record);
      if (record) {
        return {
          effect: {
            type: "command",
            command: { type: "open-page", route: "record-detail", params: record },
          },
        };
      }
    }
    const days = periodAction(event.id);
    if (days !== null) {
      const state = { ...api.state, period: days, "range-end": api.today, offset: 0 };
      return requestRecords(readFilters(api.today, state), state, 0);
    }
    if (event.id === "range-older" || event.id === "range-newer" || event.id === "range-today") {
      const end =
        event.id === "range-today" ? api.today : endDay(fields?.end, filters.earliest, api.today);
      const state = { ...api.state, "range-end": end, offset: 0 };
      return requestRecords(readFilters(api.today, state), state, 0);
    }
    if (event.id === "records-prev" || event.id === "records-next") {
      return requestRecords(filters, api.state, offset(fields?.offset));
    }
  }
  if (event?.type === "query-result" && event.query === "records" && event.id === "records") {
    const data = event.value;
    const page = data.page;
    const validOffset = Math.max(0, Math.floor((page.total - 1) / page.limit) * page.limit);
    if (page.offset > validOffset) {
      return requestRecords(filters, api.state, validOffset);
    }
    return { views: [{ slot, view: TimelineView({ data, filters }) }] };
  }
  return requestRecords(filters, api.state);
}

export function detailOutput(
  api: NaviExtension.API,
  scope: FeatureScope,
  slot: NaviExtension.Slot,
): NaviExtension.Output {
  if (scope.route !== "record-detail") {
    throw new Error("Unsupported feature route");
  }
  const record = recordRef(scope.params);
  if (!record) {
    throw new Error("Invalid record route");
  }
  if (!api.can("read-records")) {
    return { views: [{ slot, view: RecordsDenied() }] };
  }
  const event = api.event;
  const command = recordCommand(event);
  if (command) {
    return { effect: { type: "command", command } };
  }
  if (event?.type === "query-result" && event.query === "record" && event.id === "record") {
    return { views: [{ slot, view: RecordDetail({ row: event.value }) }] };
  }
  return { effect: { type: "query", id: "record", query: { type: "record", record } } };
}
