import { formatNativeAmount } from "naviwealth-sdk/assets/money";
import { civilDate } from "naviwealth-sdk/format";
import { chinese } from "naviwealth-sdk/i18n";
import type { NaviExtension } from "naviwealth-sdk/types";

export function money(minor: string, currency: NaviExtension.CurrencyCode): string {
  return formatNativeAmount(minor, currency);
}

export function signedMoney(minor: string, currency: NaviExtension.CurrencyCode): string {
  return formatNativeAmount(minor, currency, true);
}

export function flowAmount(
  minor: string,
  records: number,
  currency: NaviExtension.CurrencyCode,
): string {
  return records > 0 ? money(minor, currency) : "—";
}

export function dated(day?: string): string {
  return day ? civilDate(day, undefined, false, true) : "—";
}

/** Name the common year once, on the side it reads in this locale. */
export function span(
  { from, to }: NaviExtension.ReviewSpan,
  withYear = true,
  compact = false,
): string {
  if (from === to) {
    return withYear ? dated(from) : civilDate(from);
  }
  if (from.slice(0, 4) !== to.slice(0, 4)) {
    return `${dated(from)} – ${dated(to)}`;
  }
  const zh = chinese();
  const start = civilDate(from, undefined, false, withYear && zh);
  if (from.slice(5, 7) === to.slice(5, 7) && (!zh || withYear || compact)) {
    const last = Number(to.slice(-2));
    // i18n-ignore: the month applies to both dates.
    return zh ? `${start}–${last}日` : `${start} – ${last}${withYear ? `, ${to.slice(0, 4)}` : ""}`;
  }
  return `${start} – ${civilDate(to, undefined, false, withYear && !zh)}`;
}

export function weight(value: number | null): string {
  return value === null ? "—" : `${value < 0 ? "−" : "+"}${Math.abs(value).toFixed(1)} kg`;
}

export function measured(value: number | null, unit: string, decimals = 0): string {
  return value === null ? "—" : `${value.toFixed(decimals)} ${unit}`;
}

/** Charts may use JS numbers only for bounded exact integral minor values. */
export function chartMinor(minor: string): number | null {
  const value = BigInt(minor);
  const magnitude = value < 0n ? -value : value;
  return magnitude <= 1_000_000_000_000n ? Number(magnitude) : null;
}

export function short(text: string, limit: number): string {
  const chars = [...text];
  return chars.length <= limit ? text : `${chars.slice(0, limit - 1).join("")}…`;
}
