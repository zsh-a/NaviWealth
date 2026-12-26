import { shiftDay } from "naviwealth-sdk/dates";
import { calendarColumn } from "naviwealth-sdk/i18n";
import { useDay } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { batch, computed, signal } from "nsh";
import { tr } from "./i18n";
export const MAX_BACK = 120;
export type Selection = NaviExtension.ReviewSelection;

export const DEFAULT_SELECTION: Selection = { period: "week", back: 1, currency: "CNY" };
export type DetailRoute = "events" | "reading";
export type FinanceKind = NaviExtension.ReviewFinanceDetailKind;
export type Feature =
  | { route: DetailRoute; selection: Selection }
  /** `lead` puts the metric the owner came from first. */
  | { route: "finance"; selection: Selection; day: string; lead: "" | "net-worth" }
  | { route: "body"; selection: Selection; day: string; lead: "" | "weight" }
  | { route: "finance-breakdown"; selection: Selection; kind: FinanceKind; category: string | null }
  | {
      route: "event-records";
      selection: Selection;
      event: NaviExtension.ReviewEventRef;
      day: string | null;
    };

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
    (route !== "finance" &&
      route !== "body" &&
      route !== "events" &&
      route !== "reading" &&
      route !== "finance-breakdown" &&
      route !== "event-records") ||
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
  if (route === "event-records") {
    const { owner, kind } = params;
    if (typeof owner !== "string" || !owner || typeof kind !== "string" || !kind) {
      throw new Error("Invalid event identity");
    }
    const event = { owner, kind };
    if (typeof params.day !== "string") {
      throw new Error("Invalid event day");
    }
    return { route, selection, event, day: params.day || null };
  }
  if (route === "body" || route === "finance") {
    const { day, lead } = params;
    if (typeof day !== "string") {
      throw new Error("Invalid Review day");
    }
    return route === "body"
      ? { route, selection, day, lead: lead === "weight" ? lead : "" }
      : { route, selection, day, lead: lead === "net-worth" ? lead : "" };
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

function monthBack(today: string, day: string): number {
  return (
    (Number(today.slice(0, 4)) - Number(day.slice(0, 4))) * 12 +
    Number(today.slice(5, 7)) -
    Number(day.slice(5, 7))
  );
}

function monthStart(today: string, back: number) {
  const date = new Date(`${today.slice(0, 7)}-01T00:00:00Z`);
  date.setUTCMonth(date.getUTCMonth() - back);
  return date.toISOString().slice(0, 10);
}

// Week and month offsets are different coordinates. Preserve a civil date
// across switches, even when a week spans two months or a year boundary.
export function reviewCalendar(initial: Selection, seed = "") {
  const { day: today } = useDay();
  const selection = signal(initial);
  const inspected = signal(seed);
  const week = () => shiftDay(today(), -calendarColumn(today()));
  const offset = (period: Selection["period"], day: string) =>
    period === "month"
      ? monthBack(today(), day)
      : -Math.floor((Date.parse(day) - Date.parse(week())) / (7 * 86_400_000));
  const earliest = () =>
    selection().period === "month"
      ? monthStart(today(), MAX_BACK)
      : shiftDay(week(), -MAX_BACK * 7);
  const anchor = computed(() => {
    if (!today()) {
      return "";
    }
    const { period, back } = selection();
    if (inspected() && offset(period, inspected()) === back) {
      return inspected();
    }
    if (back === 0) {
      return today();
    }
    return period === "month"
      ? shiftDay(monthStart(today(), back - 1), -1)
      : shiftDay(week(), -7 * (back - 1) - 1);
  });
  function jump(back: number, day = "") {
    if (back < 0 || back > MAX_BACK) {
      return false;
    }
    const changed = back !== selection().back;
    batch(() => {
      if (changed || day) {
        inspected.set(day);
      }
      if (changed) {
        selection.set({ ...selection(), back });
      }
    });
    return changed;
  }
  const available = (period: Selection["period"]) =>
    !!anchor() && offset(period, anchor()) <= MAX_BACK;
  function changePeriod(period: Selection["period"]) {
    if (!available(period)) {
      return;
    }
    const day = anchor();
    batch(() => {
      inspected.set(day);
      selection.set({ ...selection(), period, back: offset(period, day) });
    });
  }
  return {
    selection,
    today,
    earliest,
    available,
    changePeriod,
    jump,
    inspected,
    pick: (day: string) => {
      const period = selection().period;
      jump(offset(period, day), period === "week" ? day : "");
    },
  };
}

export type ReviewCalendar = ReturnType<typeof reviewCalendar>;
