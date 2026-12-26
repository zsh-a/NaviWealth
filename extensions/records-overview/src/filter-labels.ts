import { shiftDay } from "naviwealth-sdk/dates";
import { civilRange, kindNames } from "naviwealth-sdk/format";
import { calendarColumn } from "naviwealth-sdk/i18n";
import { minorParts } from "naviwealth-sdk/money";
import {
  type Comparison,
  fieldName,
  HISTORY_DAYS,
  inputs,
  type Money,
  type Period,
  type Preset,
} from "./filter-model";
import { tr } from "./i18n";

export function dates(today: string, period: Period) {
  if (!today) {
    return { from: "", to: "" };
  }
  const first = `${today.slice(0, 7)}-01`;
  if (period === "last-month") {
    const to = shiftDay(first, -1);
    return { from: `${to.slice(0, 7)}-01`, to };
  }
  return {
    from:
      period === "month"
        ? first
        : shiftDay(today, period === "week" ? -calendarColumn(today) : 1 - period),
    to: today,
  };
}
export function periodName(period: Period) {
  if (period === "week") {
    return tr("本周");
  }
  if (period === "month") {
    return tr("本月");
  }
  if (period === "last-month") {
    return tr("上月");
  }
  return period === HISTORY_DAYS ? tr("全部") : tr("近 %{v} 天", { v: period });
}
export function amountLabel(money: Money, comparison?: Comparison) {
  const { currency, min_minor: min, max_minor: max } = money;
  if (comparison === "above" || comparison === "below") {
    const { low } = inputs({ money, comparison, period: HISTORY_DAYS });
    return `${currency} ${comparison === "above" ? ">" : "<"} ${low}`;
  }
  const low = min && minorParts(min).decimal;
  const high = max && minorParts(max).decimal;
  const range =
    low && high
      ? low === high
        ? low
        : `${low} – ${high}`
      : low
        ? `≥ ${low}`
        : high
          ? `≤ ${high}`
          : "";
  return [currency, range].filter(Boolean).join(" ");
}
export function presetName(p: Preset) {
  const m = p.money;
  return [
    p.kind === "body"
      ? p.weightsOnly
        ? tr("只看有称重的日子")
        : tr("身体")
      : p.kind === "all" || m
        ? null
        : kindNames[p.kind],
    p.search,
    p.start && p.end
      ? civilRange({ from: p.start, to: p.end }, true)
      : p.period === HISTORY_DAYS
        ? null
        : periodName(p.period),
    m?.account_id
      ? fieldName(m.account_id)
      : m?.account && `${tr("账户")} · ${tr("包含“%{v}”", { v: m.account })}`,
    m?.category_id
      ? fieldName(m.category_id)
      : m?.category && `${tr("分类")} · ${tr("包含“%{v}”", { v: m.category })}`,
    m?.currency && amountLabel(m, p.comparison),
  ]
    .filter(Boolean)
    .join(" · ");
}
