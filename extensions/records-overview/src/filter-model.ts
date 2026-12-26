import type { NaviExtension } from "naviwealth-sdk/types";
import type { Kind } from "./queries";

export const HISTORY_DAYS = 3660;
export const rolling = [7, 30, 90, 365] as const;
export type Period = number | "week" | "month" | "last-month";
export type Comparison = "range" | "exact" | "above" | "below";
export type Money = NaviExtension.RecordMoneyFilter;
export type Selection = {
  period: Period;
  start?: string;
  end?: string;
  money?: Money;
  comparison?: Comparison;
};
export type Preset = Selection & { kind: Kind; search: string; weightsOnly: boolean };
export type Field = "account" | "category";
const MAX = 9223372036854775808n;

export function decimal(value?: string, adjust = 0n) {
  if (!value) {
    return "";
  }
  const n = String(BigInt(value) + adjust).padStart(3, "0");
  return `${n.slice(0, -2)}.${n.slice(-2)}`;
}
function minor(raw: string) {
  const text = raw.trim();
  if (!text) {
    return undefined;
  }
  if (!/^\d{1,17}(?:\.\d{1,2})?$/.test(text)) {
    return null;
  }
  const [whole, fraction = ""] = text.split(".");
  const value = BigInt(whole + fraction.padEnd(2, "0"));
  return value > MAX ? null : value;
}

// The native record and calendar queries both take inclusive integer bounds.
export function bounds(mode: Comparison, low: string, high: string) {
  const a = minor(low);
  const b = mode === "range" ? minor(high) : undefined;
  if (a === null || b === null) {
    return null;
  }
  if (a === undefined && b === undefined) {
    return {};
  }
  if (mode === "range") {
    return a !== undefined && b !== undefined && a > b
      ? null
      : { min_minor: a?.toString(), max_minor: b?.toString() };
  }
  if (a === undefined) {
    return null;
  }
  if (mode === "above") {
    return a < MAX ? { min_minor: String(a + 1n) } : null;
  }
  if (mode === "below") {
    return a > 0n ? { max_minor: String(a - 1n) } : null;
  }
  return { min_minor: String(a), max_minor: String(a) };
}

export function inputs({ money, comparison }: Selection) {
  return {
    low:
      comparison === "below"
        ? decimal(money?.max_minor, 1n)
        : decimal(money?.min_minor, comparison === "above" ? -1n : 0n),
    high: !comparison || comparison === "range" ? decimal(money?.max_minor) : "",
  };
}

export function fieldName(id: string) {
  const [prefix, ...names] = id.split(":");
  const code = prefix.split("/")[1];
  return [names.join(":"), code].filter(Boolean).join(" · ");
}

function validMoney(value: Money, comparison: Comparison | undefined) {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    return false;
  }
  if (
    Object.keys(value).some(
      (key) =>
        ![
          "account",
          "category",
          "account_id",
          "category_id",
          "currency",
          "min_minor",
          "max_minor",
        ].includes(key),
    )
  ) {
    return false;
  }
  if ((value.account && value.account_id) || (value.category && value.category_id)) {
    return false;
  }
  for (const label of [value.account, value.category, value.account_id, value.category_id]) {
    if (label !== undefined && (typeof label !== "string" || !label.trim() || label.length > 160)) {
      return false;
    }
  }
  if (value.currency !== undefined && !["CNY", "USD", "HKD"].includes(value.currency)) {
    return false;
  }
  for (const n of [value.min_minor, value.max_minor]) {
    if (
      n !== undefined &&
      (!value.currency ||
        typeof n !== "string" ||
        !/^(0|[1-9]\d{0,18})$/.test(n) ||
        BigInt(n) > MAX)
    ) {
      return false;
    }
  }
  const { low, high } = inputs({ money: value, period: HISTORY_DAYS, comparison });
  const range = bounds(comparison ?? "range", low, high);
  return (
    range !== null && range.min_minor === value.min_minor && range.max_minor === value.max_minor
  );
}

export function readPresets(
  raw: NaviExtension.Json | undefined,
  earliest: string,
  today: string,
): Preset[] {
  if (!Array.isArray(raw)) {
    return [];
  }
  return (raw as Preset[])
    .filter((p) => {
      if (
        !p ||
        typeof p !== "object" ||
        !["all", "body", "transaction", "meal", "weight", "event", "garmin"].includes(p.kind) ||
        typeof p.search !== "string" ||
        p.search.length > 120 ||
        typeof p.weightsOnly !== "boolean" ||
        ![HISTORY_DAYS, ...rolling, "week", "month", "last-month"].includes(p.period) ||
        (p.comparison !== undefined && !["range", "above", "below", "exact"].includes(p.comparison))
      ) {
        return false;
      }
      const valid = (date?: string) =>
        typeof date === "string" &&
        /^\d{4}-\d{2}-\d{2}$/.test(date) &&
        date >= earliest &&
        date <= today &&
        Number.isFinite(Date.parse(date)) &&
        new Date(date).toISOString().startsWith(date);
      if (
        (p.start !== undefined || p.end !== undefined) &&
        !(valid(p.start) && valid(p.end) && String(p.start) <= String(p.end))
      ) {
        return false;
      }
      return (
        p.money === undefined || (p.kind === "transaction" && validMoney(p.money, p.comparison))
      );
    })
    .slice(0, 5);
}

/** Display labels may collide, for example an account and a merchant. */
export function presetKey(p: Preset) {
  const m = p.money;
  return JSON.stringify([
    p.kind,
    p.search,
    p.weightsOnly,
    p.start ?? p.period,
    p.end,
    m?.account_id,
    m?.account,
    m?.category_id,
    m?.category,
    m?.currency,
    m?.min_minor,
    m?.max_minor,
  ]);
}
