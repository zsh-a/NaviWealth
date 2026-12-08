import { formatNativeAmount } from "naviwealth-sdk/assets/money";
import type { NaviExtension } from "naviwealth-sdk/types";

export function money(minor: string, currency: NaviExtension.CurrencyCode): string {
  return formatNativeAmount(minor, currency);
}

export function signedMoney(minor: string, currency: NaviExtension.CurrencyCode): string {
  const formatted = money(minor, currency);
  return minor !== "0" && !minor.startsWith("-")
    ? formatted.replace(`${currency} `, `${currency} +`)
    : formatted;
}

export function flowAmount(
  minor: string,
  records: number,
  currency: NaviExtension.CurrencyCode,
): string {
  return records > 0 ? money(minor, currency) : "—";
}

export function span(value: NaviExtension.ReviewSpan): string {
  return `${value.from} — ${value.to}`;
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
