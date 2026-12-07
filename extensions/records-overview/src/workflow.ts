import { CalendarPage } from "./calendar";
import { RecordDetail } from "./detail";
import {
  DRAFT_PAGE_SIZE,
  draftOffset,
  requestDrafts,
  stageDrafts,
  stagedDrafts,
  withoutDrafts,
} from "./drafts";
import {
  calendarRange,
  earliestDay,
  filterState,
  kindFilter,
  kinds,
  offset,
  periodAction,
  readFilters,
  type State,
  validDay,
} from "./filters";
import { RecordsDenied, TimelineView } from "./list";
import { CONFIRMED_KINDS, type Filters, type KindFilter, PAGE_SIZE, recordRef } from "./records";

type FeatureScope = Extract<NaviExtension.Scope, { type: "feature" }>;
type Mode =
  | { type: "timeline" }
  | { type: "focus"; day: string; filter: KindFilter }
  | { type: "calendar"; day: string };

function command(command: NaviExtension.Command): NaviExtension.Output {
  return { effect: { type: "command", command } };
}
function utility(target: NaviExtension.RecordUtilityTarget): NaviExtension.Output {
  return command({ type: "record-utility", target });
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
function pageEnd(total: number, size: number): number {
  return Math.max(0, Math.floor((total - 1) / size) * size);
}
function requestTimeline(
  filters: Filters,
  state: State,
  at = filters.offset,
): NaviExtension.Output {
  return {
    effect: {
      type: "query",
      id: "records",
      query: {
        type: "records",
        from: filters.from,
        to: filters.to,
        kinds: kinds(filters.kind),
        search: filters.search.trim() || null,
        weights_only: filters.weightsOnly,
        page: { offset: at, limit: PAGE_SIZE },
      },
    },
    state: filterState(filters, state, at),
  };
}
function requestCalendar(
  today: string,
  state: State,
  mode: Extract<Mode, { type: "calendar" }>,
): NaviExtension.Output {
  const range = calendarRange(today, state, mode.day);
  return {
    effect: {
      type: "query",
      id: "calendar",
      query: {
        type: "record-days",
        from: range.from,
        to: range.to,
        kinds: [...CONFIRMED_KINDS],
        search: null,
        weights_only: false,
      },
    },
    state: { ...state, "calendar-day": range.day },
  };
}
function utilityAction(
  id: string,
  fields: Record<string, NaviExtension.Json> | null,
): NaviExtension.Output | null {
  switch (id) {
    case "new-entry":
    case "statement-import":
    case "all-days":
    case "garmin-settings":
      return utility({ type: id });
    case "sync-garmin":
    case "sync-garmin-earlier":
      if (typeof fields?.from === "string" && typeof fields.to === "string") {
        return utility({ type: "sync-garmin", from: fields.from, to: fields.to });
      }
      return null;
    default:
      return null;
  }
}
function validMode(api: NaviExtension.API, scope: FeatureScope): Mode {
  const day = validDay(scope.params.day, earliestDay(api.today), api.today);
  if (day === null) {
    throw new Error("Invalid Records date");
  }
  if (scope.route === "record-calendar") {
    return { type: "calendar", day };
  }
  const filter = kindFilter(scope.params.filter);
  if (scope.route === "record-day" && filter !== null) {
    return { type: "focus", day, filter };
  }
  throw new Error("Unsupported Records feature route");
}
function getMode(api: NaviExtension.API): Mode {
  return api.scope.type === "feature" ? validMode(api, api.scope) : { type: "timeline" };
}
function resultMatches(
  data: { from: string; to: string; kinds: NaviExtension.RecordType[] },
  from: string,
  to: string,
  expected: NaviExtension.RecordType[],
): boolean {
  return (
    data.from === from &&
    data.to === to &&
    data.kinds.length === expected.length &&
    expected.every((kind) => data.kinds.includes(kind))
  );
}

export function timelineOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
): NaviExtension.Output {
  if (!api.can("read-records")) {
    return { views: [{ slot, view: RecordsDenied({ standalone: api.scope.type === "feature" }) }] };
  }
  const mode = getMode(api);
  const event = api.event;
  const filters = readFilters(api.today, api.state, mode.type === "focus" ? mode : undefined);
  const currentState = () =>
    mode.type === "calendar"
      ? { ...api.state, "calendar-day": calendarRange(api.today, api.state, mode.day).day }
      : filterState(filters, api.state);
  const record = recordCommand(event);
  if (record) {
    return command(record);
  }
  if (event?.type === "action") {
    const fields = payload(event);
    const id = event.id;
    const util = utilityAction(id, fields);
    if (util) {
      return util;
    }
    if (/^record-\d+$/.test(id)) {
      const record = recordRef(fields?.record);
      if (record) {
        return command({ type: "open-page", route: "record-detail", params: record });
      }
    }
    if (id === "open-calendar" && typeof fields?.day === "string") {
      return command({ type: "open-page", route: "record-calendar", params: { day: fields.day } });
    }
    if (id === "drafts-next" || id === "drafts-prev") {
      return requestDrafts(currentState(), offset(fields?.offset));
    }
    if (mode.type === "calendar") {
      const day =
        id === "calendar-today" ? api.today : validDay(fields?.day, filters.earliest, api.today);
      if (day !== null) {
        if (id === "calendar-prev" || id === "calendar-next" || id === "calendar-today") {
          return requestDrafts({ ...api.state, "calendar-day": day });
        }
        if (id === "calendar-focus" || id.startsWith("day-")) {
          return command({
            type: "open-page",
            route: "record-day",
            params: { day, filter: "all" },
          });
        }
      }
    } else {
      if (mode.type === "focus" && (id === "focus-prev" || id === "focus-next")) {
        const day = validDay(fields?.day, filters.earliest, api.today);
        if (day !== null) {
          const state = { ...api.state, "focus-day": day, offset: 0 };
          return requestDrafts(filterState(readFilters(api.today, state, mode), state, 0));
        }
      }
      if (id === "toggle-filters") {
        return requestDrafts({ ...currentState(), "filters-open": !filters.filtersOpen });
      }
      const kind = id.startsWith("kind-")
        ? kindFilter(id.slice(5))
        : id.startsWith("body-")
          ? kindFilter(id.slice(5))
          : null;
      if (kind !== null) {
        const state = { ...api.state, kind };
        const next = readFilters(api.today, state, mode.type === "focus" ? mode : undefined);
        return requestDrafts(filterState(next, state));
      }
      const days = periodAction(id);
      if (mode.type === "timeline" && days !== null) {
        const state = { ...api.state, period: days, "range-end": api.today, offset: 0 };
        return requestDrafts(filterState(readFilters(api.today, state), state, 0));
      }
      if (
        mode.type === "timeline" &&
        (id === "range-older" || id === "range-newer" || id === "range-today")
      ) {
        const end =
          id === "range-today" ? api.today : validDay(fields?.end, filters.earliest, api.today);
        if (end !== null) {
          const state = { ...api.state, "range-end": end, offset: 0 };
          return requestDrafts(filterState(readFilters(api.today, state), state, 0));
        }
      }
      if (id === "records-prev" || id === "records-next") {
        return requestDrafts(filterState(filters, api.state, offset(fields?.offset)));
      }
    }
  }

  if (
    event?.type === "query-result" &&
    event.id === "pending" &&
    event.query === "pending-drafts"
  ) {
    const page = event.value.page;
    if (page.offset !== draftOffset(api.state) || page.limit !== DRAFT_PAGE_SIZE) {
      throw new Error("Unexpected pending draft page");
    }
    const validOffset = pageEnd(page.total, page.limit);
    if (page.offset > validOffset) {
      return requestDrafts(currentState(), validOffset);
    }
    const state = stageDrafts(currentState(), page);
    return mode.type === "calendar"
      ? requestCalendar(api.today, state, mode)
      : requestTimeline(filters, state);
  }
  if (
    event?.type === "query-result" &&
    event.id === "calendar" &&
    event.query === "record-days" &&
    mode.type === "calendar"
  ) {
    const data = event.value;
    const range = calendarRange(api.today, api.state, mode.day);
    if (!resultMatches(data, range.from, range.to, [...CONFIRMED_KINDS])) {
      throw new Error("Unexpected calendar range");
    }
    return {
      views: [
        { slot, view: CalendarPage({ range, index: data.index, drafts: stagedDrafts(api.state) }) },
      ],
      state: withoutDrafts(api.state),
    };
  }
  if (
    event?.type === "query-result" &&
    event.id === "records" &&
    event.query === "records" &&
    mode.type !== "calendar"
  ) {
    const data = event.value;
    const page = data.page;
    if (
      !data.index ||
      !resultMatches(data, filters.from, filters.to, kinds(filters.kind)) ||
      page.offset !== filters.offset ||
      page.limit !== PAGE_SIZE
    ) {
      throw new Error("Unexpected records page");
    }
    const validOffset = pageEnd(page.total, page.limit);
    if (page.offset > validOffset) {
      return requestTimeline(filters, api.state, validOffset);
    }
    return {
      views: [
        {
          slot,
          view: TimelineView({ data, index: data.index, filters, drafts: stagedDrafts(api.state) }),
        },
      ],
      state: withoutDrafts(api.state),
    };
  }
  return requestDrafts(currentState());
}

export function detailOutput(
  api: NaviExtension.API,
  scope: FeatureScope,
  slot: NaviExtension.Slot,
): NaviExtension.Output {
  if (scope.route !== "record-detail") {
    return timelineOutput(api, slot);
  }
  const record = recordRef(scope.params);
  if (!record) {
    throw new Error("Invalid record route");
  }
  if (!api.can("read-records")) {
    return { views: [{ slot, view: RecordsDenied({ standalone: api.scope.type === "feature" }) }] };
  }
  const event = api.event;
  const action = recordCommand(event);
  if (action) {
    return command(action);
  }
  if (event?.type === "query-result" && event.query === "record" && event.id === "record") {
    return { views: [{ slot, view: RecordDetail({ row: event.value }) }] };
  }
  return { effect: { type: "query", id: "record", query: { type: "record", record } } };
}
