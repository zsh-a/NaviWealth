export const MAX_BACK = 120;
export const PERIOD_KEY = "period-selection";
export const CURRENCY_KEY = "currency";
export type Selection = NaviExtension.ReviewSelection;

export function periodKey(selection: Selection): string {
  return `${selection.period}-${selection.back}`;
}

export function selected(state: Readonly<NaviExtension.State>): Selection {
  const stored = state[PERIOD_KEY];
  const match = typeof stored === "string" ? /^(week|month)-(0|[1-9]\d{0,2})$/.exec(stored) : null;
  const back = match ? Number(match[2]) : 1;
  const period = match?.[1] === "month" ? "month" : "week";
  const c = state[CURRENCY_KEY];
  const currency = c === "HKD" || c === "USD" ? c : "CNY";
  return back <= MAX_BACK ? { period, back, currency } : { period: "week", back: 1, currency };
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
