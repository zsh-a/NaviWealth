/** Keep signed integer minor units exact, including beyond JS safe integers. */
export function minorParts(minor: string): { sign: string; decimal: string } {
  const negative = minor.startsWith("-");
  const digits = (negative ? minor.slice(1) : minor).padStart(3, "0");
  const major = digits.slice(0, -2).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  return {
    sign: negative ? "−" : "",
    decimal: `${major}.${digits.slice(-2)}`,
  };
}

/** Render an exact amount in its native currency, with a currency code. */
export function formatNativeAmount(minor: string, currency: string): string {
  const { sign, decimal } = minorParts(minor);
  return `${currency} ${sign}${decimal}`;
}

/** Native prices and FX rates use one million integer units per major unit. */
export function formatMillionths(scaled: string, group = false): string {
  const negative = scaled.startsWith("-");
  const digits = (negative ? scaled.slice(1) : scaled).padStart(7, "0");
  const fraction = digits.slice(-6).replace(/0+$/, "");
  const major = digits.slice(0, -6);
  return `${negative ? "−" : ""}${group ? major.replace(/\B(?=(\d{3})+(?!\d))/g, ",") : major}${fraction ? `.${fraction}` : ""}`;
}

/** Convert only a safely round-trippable millionth value into chart geometry. */
export function chartMillionths(scaled: string): number | null {
  const exact = BigInt(scaled);
  if (exact <= 0n || exact > BigInt(Number.MAX_SAFE_INTEGER)) {
    return null;
  }
  const value = Number(exact) / 1_000_000;
  return value <= 1_000_000_000_000 && BigInt(Math.round(value * 1_000_000)) === exact
    ? value
    : null;
}
