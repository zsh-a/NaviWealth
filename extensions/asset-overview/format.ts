import { formatNativeAmount } from "../sdk/format";

/** Exact native-currency changes, including a positive sign and no float conversion. */
export function signedNativeAmount(minor: string, currency: string): string {
  const amount = formatNativeAmount(minor, currency);
  return BigInt(minor) > 0n ? `${currency} +${amount.slice(currency.length + 1)}` : amount;
}
