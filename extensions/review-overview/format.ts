import { formatNativeAmount } from "../sdk/format";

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
