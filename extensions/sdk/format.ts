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
