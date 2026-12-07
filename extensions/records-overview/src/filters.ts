import { shiftDay } from "../../sdk/dates";
import {
  CONFIRMED_KINDS,
  type Filters,
  type KindFilter,
  type Period,
  RECORD_WINDOW_DAYS,
} from "./records";

export type State = Readonly<NaviExtension.State>;
export function offset(value: unknown): number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : 0;
}
export function period(value: unknown): Period {
  return value === 7 || value === 90 || value === 365 ? value : 30;
}
export function validDay(value: unknown, earliest: string, today: string): string | null {
  if (
    typeof value !== "string" ||
    value < earliest ||
    value > today ||
    !/^\d{4}-\d{2}-\d{2}$/.test(value) ||
    !Number.isFinite(Date.parse(`${value}T00:00:00Z`)) ||
    shiftDay(value, 0) !== value
  ) {
    return null;
  }
  return value;
}
export function earliestDay(today: string): string {
  return shiftDay(today, 1 - RECORD_WINDOW_DAYS);
}
export function kindFilter(value: unknown): KindFilter | null {
  return value === "all" || value === "body"
    ? value
    : (CONFIRMED_KINDS.find((kind) => kind === value) ?? null);
}
export function kinds(kind: KindFilter): NaviExtension.RecordType[] {
  return kind === "all" ? [...CONFIRMED_KINDS] : kind === "body" ? ["weight", "garmin"] : [kind];
}
function filterSearch(value: unknown): string {
  return typeof value === "string" && Array.from(value).length <= 120 ? value : "";
}
function key(filters: Filters): string {
  return JSON.stringify([
    filters.from,
    filters.to,
    filters.kind,
    filters.search.trim(),
    filters.weightsOnly,
  ]);
}
export function readFilters(
  today: string,
  state: State,
  focus?: { day: string; filter: KindFilter },
): Filters {
  const earliest = earliestDay(today);
  const days = period(state.period);
  const to = focus
    ? (validDay(state["focus-day"], earliest, today) ?? focus.day)
    : (validDay(state["range-end"], earliest, today) ?? today);
  let from = focus ? to : shiftDay(to, 1 - days);
  if (from < earliest) {
    from = earliest;
  }
  const kind = kindFilter(state.kind) ?? focus?.filter ?? "all";
  const filters: Filters = {
    period: days,
    earliest,
    today,
    from,
    to,
    kind,
    search: filterSearch(state.search),
    offset: 0,
    weightsOnly: kind === "body" && state["weights-only"] === true,
    focus: focus !== undefined,
    filtersOpen: state["filters-open"] === true,
  };
  if (state["query-key"] === key(filters)) {
    filters.offset = offset(state.offset);
  }
  return filters;
}
export function filterState(
  filters: Filters,
  state: State,
  requestedOffset = filters.offset,
): NaviExtension.State {
  return {
    ...state,
    period: filters.period,
    [filters.focus ? "focus-day" : "range-end"]: filters.to,
    kind: filters.kind,
    search: filters.search,
    "weights-only": filters.weightsOnly,
    "query-key": key(filters),
    offset: requestedOffset,
  };
}
export function periodAction(id: string): Period | null {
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

export type CalendarRange = {
  day: string;
  from: string;
  to: string;
  earliest: string;
  today: string;
  previous: string | null;
  next: string | null;
};
export function calendarRange(today: string, state: State, initial: string): CalendarRange {
  const earliest = earliestDay(today);
  const day = validDay(state["calendar-day"], earliest, today) ?? initial;
  const start = `${day.slice(0, 7)}-01`;
  const nextMonth = `${shiftDay(start, 32).slice(0, 7)}-01`;
  const last = shiftDay(nextMonth, -1);
  return {
    day,
    from: start < earliest ? earliest : start,
    to: last > today ? today : last,
    earliest,
    today,
    previous: start > earliest ? shiftDay(start, -1) : null,
    next: nextMonth <= today ? nextMonth : null,
  };
}
