import { shiftDay } from "naviwealth-sdk/dates";
import type { NaviExtension } from "naviwealth-sdk/types";
import { tr } from "./i18n";
export const MAX_BACK = 120;
export type Selection = NaviExtension.ReviewSelection;

export const DEFAULT_SELECTION: Selection = { period: "week", back: 1, currency: "CNY" };
export type DetailRoute =
  | "net-worth"
  | "weight"
  | "finance"
  | "body"
  | "events"
  | "notes"
  | "reading";
export type FinanceKind = NaviExtension.ReviewFinanceDetailKind;
export type Feature =
  | { route: DetailRoute; selection: Selection; day?: string }
  | { route: "finance-breakdown"; selection: Selection; kind: FinanceKind; category: string | null }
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
    case "selected-spending-records":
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
    (route !== "net-worth" &&
      route !== "weight" &&
      route !== "finance" &&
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
    if (
      typeof params.category !== "string" ||
      (params.category && kind !== "selected-spending-records")
    ) {
      throw new Error("Invalid spending category");
    }
    return { route, kind, selection, category: params.category || null };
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
  if (route === "body" || route === "weight" || route === "finance") {
    if (typeof params.day !== "string") {
      throw new Error("Invalid Review day");
    }
    return { route, selection, day: params.day };
  }
  return { route, selection };
}

export function comparisonLabel(selection: Selection): string {
  return selection.back === 0
    ? selection.period === "week"
      ? tr("较上周同期")
      : tr("较上月同期")
    : selection.period === "week"
      ? tr("较前一周")
      : tr("较前一月");
}

export function periodLabel(selection: Selection): string {
  if (selection.period === "week") {
    return selection.back === 0
      ? tr("本周 · 进行中")
      : selection.back === 1
        ? tr("上周")
        : tr("前 %{back} 周", { back: selection.back });
  }
  return selection.back === 0
    ? tr("本月 · 进行中")
    : selection.back === 1
      ? tr("上月")
      : tr("前 %{back} 月", { back: selection.back });
}

/** Month containing the actual ending day of the selected week. */
export function monthBack(today: string, end: string): number {
  return (
    (Number(today.slice(0, 4)) - Number(end.slice(0, 4))) * 12 +
    Number(today.slice(5, 7)) -
    Number(end.slice(5, 7))
  );
}

// Anchor jumps to the host's actual period start (including its week start),
// not the device clock or a guessed Monday. Month starts are always day one.
export function periodJump(selection: Selection, first: string) {
  const { period, back } = selection;
  if (period === "week") {
    const start = shiftDay(first, back * 7);
    return {
      earliest: shiftDay(start, -MAX_BACK * 7),
      offset: (day: string) =>
        -Math.floor((Date.parse(day) - Date.parse(start)) / (7 * 86_400_000)),
    };
  }
  const earliest = new Date(first);
  earliest.setUTCMonth(earliest.getUTCMonth() + back - MAX_BACK);
  return {
    earliest: earliest.toISOString().slice(0, 10),
    offset: (day: string) => back + monthBack(first, day),
  };
}
