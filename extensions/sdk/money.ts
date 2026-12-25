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
export function formatNativeAmount(minor: string, currency: string, signed = false): string {
  const { sign, decimal } = minorParts(minor);
  return `${currency} ${signed && BigInt(minor) > 0n ? "+" : sign}${decimal}`;
}

/** A compact, locale-independent symbol for visible financial figures. */
export function currencySymbol(currency: string): string {
  return currency === "CNY"
    ? "¥"
    : currency === "USD"
      ? "US$"
      : currency === "HKD"
        ? "HK$"
        : `${currency} `;
}

/** Display only: keep every exact digit; the wire/canonical amount still has its currency code. */
export function displayAmount(minor: string, currency: string, signed = false): string {
  const { sign, decimal } = minorParts(minor);
  return `${signed && BigInt(minor) > 0n ? "+" : sign}${currencySymbol(currency)}${decimal}`;
}

/** Compact an already formatted exact money label. Other labels (health, dates, text) pass through. */
export function displayMoneyLabel(label: string): string {
  const match = /^(CNY|USD|HKD) ([+−-]?)([0-9,]+(?:\.[0-9]+)?)$/.exec(label);
  return match ? `${match[2]}${currencySymbol(match[1])}${match[3]}` : label;
}

/** Native prices and FX rates use one million integer units per major unit. */
export function formatMillionths(scaled: string, group = false): string {
  const negative = scaled.startsWith("-");
  const digits = (negative ? scaled.slice(1) : scaled).padStart(7, "0");
  const fraction = digits.slice(-6).replace(/0+$/, "");
  const major = digits.slice(0, -6);
  return `${negative ? "−" : ""}${group ? major.replace(/\B(?=(\d{3})+(?!\d))/g, ",") : major}${fraction ? `.${fraction}` : ""}`;
}

/** A visible unit price in its native currency, with every stored digit. */
export function displayPrice(scaled: string, currency: string): string {
  return currencySymbol(currency) + formatMillionths(scaled, true);
}

/** A stored cost or price with its currency code. */
export function nativePrice(scaled: string, currency: string): string {
  return `${currency} ${formatMillionths(scaled, true)}`;
}

/** Tenths of a percent, always signed. */
export function percentTenths(tenths: string): string {
  const amount = BigInt(tenths);
  const magnitude = amount < 0n ? -amount : amount;
  return `${amount < 0n ? "−" : amount > 0n ? "+" : ""}${magnitude / 10n}${magnitude % 10n ? `.${magnitude % 10n}` : ""}%`;
}

/** The exact move between two observed prices; percentages keep two decimals. */
export function priceChange(start: string, end: string) {
  const base = BigInt(start);
  const delta = BigInt(end) - base;
  const magnitude = delta < 0n ? -delta : delta;
  const bp = (magnitude * 10000n + base / 2n) / base;
  const sign = delta < 0n ? "−" : delta > 0n ? "+" : "";
  return {
    tone: delta < 0n ? ("loss" as const) : delta > 0n ? ("gain" as const) : ("muted" as const),
    amount: (delta > 0n ? "+" : "") + formatMillionths(delta.toString(), true),
    percent: `${sign}${bp / 100n}.${(bp % 100n).toString().padStart(2, "0")}%`,
  };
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
