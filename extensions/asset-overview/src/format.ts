import { formatNativeAmount } from "../../sdk/format";

/** Exact native-currency changes, including a positive sign and no float conversion. */
export function signedNativeAmount(minor: string, currency: string): string {
  const amount = formatNativeAmount(minor, currency);
  return BigInt(minor) > 0n ? `${currency} +${amount.slice(currency.length + 1)}` : amount;
}

/** Preserve the native holding quantity/price scale (six decimal digits). */
export function scaledUnits(scaled: string, group = false): string {
  const negative = scaled.startsWith("-");
  const digits = (negative ? scaled.slice(1) : scaled).padStart(7, "0");
  const fraction = digits.slice(-6).replace(/0+$/, "");
  const major = digits.slice(0, -6);
  return `${negative ? "−" : ""}${group ? major.replace(/\B(?=(\d{3})+(?!\d))/g, ",") : major}${fraction ? `.${fraction}` : ""}`;
}
export function nativePrice(scaled: string, currency: string): string {
  return `${currency} ${scaledUnits(scaled, true)}`;
}
export function percentTenths(tenths: string): string {
  const amount = BigInt(tenths);
  const magnitude = amount < 0n ? -amount : amount;
  return `${amount < 0n ? "−" : amount > 0n ? "+" : ""}${magnitude / 10n}.${magnitude % 10n}%`;
}
