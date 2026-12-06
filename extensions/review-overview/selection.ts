export const MAX_BACK = 120;
export const PERIOD_KEY = "period-selection";
export const CURRENCY_KEY = "currency";
export type Selection = NaviExtension.ReviewSelection;

export function periodKey(selection: Selection): string {
  return `${selection.period}-${selection.back}`;
}

export const DEFAULT_SELECTION: Selection = { period: "week", back: 1, currency: "CNY" };
export type DetailRoute = "finance" | "body" | "events" | "notes" | "reading";
export type FinanceKind = NaviExtension.ReviewFinanceDetailKind;
export type Feature =
  | { route: DetailRoute; selection: Selection }
  | { route: "finance-breakdown"; selection: Selection; kind: FinanceKind }
  | { route: "body-trends"; selection: Selection }
  | {
      route: "event-records";
      selection: Selection;
      event: NaviExtension.ReviewEventRef;
      day: string | null;
    }
  | { route: "event-association"; selection: Selection; event: NaviExtension.ReviewEventRef };

export function financeKind(value: NaviExtension.Json | undefined): FinanceKind | null {
  switch (value) {
    case "spending-categories":
    case "income-categories":
    case "investment":
    case "openings":
    case "adjustments":
    case "income-records":
    case "spending-records":
      return value;
    default:
      return null;
  }
}

export function detail(scope: NaviExtension.Scope): Feature | null {
  if (scope.type !== "feature") {
    return null;
  }
  const { route, params } = scope;
  const { period, back, currency } = params;
  if (
    (route !== "finance" &&
      route !== "body" &&
      route !== "events" &&
      route !== "notes" &&
      route !== "reading" &&
      route !== "finance-breakdown" &&
      route !== "body-trends" &&
      route !== "event-records" &&
      route !== "event-association") ||
    (period !== "week" && period !== "month") ||
    typeof back !== "number" ||
    !Number.isInteger(back) ||
    back < 0 ||
    back > MAX_BACK ||
    (currency !== "CNY" && currency !== "USD" && currency !== "HKD")
  ) {
    throw new Error("Invalid Review feature selection");
  }
  const selection: Selection = { period, back, currency };
  if (route === "finance-breakdown") {
    const kind = financeKind(params.kind);
    if (!kind) {
      throw new Error("Unknown Finance breakdown");
    }
    return { route, kind, selection };
  }
  if (route === "event-records" || route === "event-association") {
    const { owner, kind } = params;
    if (typeof owner !== "string" || !owner || typeof kind !== "string" || !kind) {
      throw new Error("Invalid event identity");
    }
    const event = { owner, kind };
    if (route === "event-records") {
      if (typeof params.day !== "string") {
        throw new Error("Invalid event day");
      }
      return { route, selection, event, day: params.day || null };
    }
    return { route, selection, event };
  }
  return { route, selection };
}

export function selected(
  state: Readonly<NaviExtension.State>,
  fallback: Selection = DEFAULT_SELECTION,
): Selection {
  const stored = state[PERIOD_KEY];
  const match = typeof stored === "string" ? /^(week|month)-(0|[1-9]\d{0,2})$/.exec(stored) : null;
  const back = match ? Number(match[2]) : fallback.back;
  const period = !match ? fallback.period : match[1] === "month" ? "month" : "week";
  const c = state[CURRENCY_KEY];
  const currency = c === "CNY" || c === "HKD" || c === "USD" ? c : fallback.currency;
  return back <= MAX_BACK ? { period, back, currency } : { ...fallback, currency };
}

export function changed(
  selection: Selection,
  state: Readonly<NaviExtension.State>,
): NaviExtension.State {
  return { ...state, [PERIOD_KEY]: periodKey(selection), [CURRENCY_KEY]: selection.currency };
}

export function matches(a: Selection, b: Selection): boolean {
  return a.period === b.period && a.back === b.back && a.currency === b.currency;
}

export function periodLabel(selection: Selection): string {
  if (selection.period === "week") {
    return selection.back === 0
      ? "本周"
      : selection.back === 1
        ? "上周"
        : `前 ${selection.back} 周`;
  }
  return selection.back === 0 ? "本月" : selection.back === 1 ? "上月" : `前 ${selection.back} 月`;
}

export function periodOptions(selection: Selection): { value: string; label: string }[] {
  const options = [
    { value: "week-0", label: "本周" },
    { value: "week-1", label: "上周" },
    { value: "month-1", label: "上月" },
  ];
  if (!options.some((option) => option.value === periodKey(selection))) {
    options.push({ value: periodKey(selection), label: periodLabel(selection) });
  }
  return options;
}

/** Month containing the actual ending day of the selected week. */
export function monthBack(today: string, end: string): number {
  return (
    (Number(today.slice(0, 4)) - Number(end.slice(0, 4))) * 12 +
    Number(today.slice(5, 7)) -
    Number(end.slice(5, 7))
  );
}
