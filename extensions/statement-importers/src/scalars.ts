// Statement cells use the original reader's civil dates and exact minor units.
// They are deliberately independent of the phone clock, time zone and locale.
export function trimWhitespace(value: string): string {
  return value.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, "");
}

export function clean(value: string): string {
  return trimWhitespace(
    trimWhitespace(value.replace(/[\ufeff\u200b"]/g, "")).replace(/^[`'\p{White_Space}]+/u, ""),
  );
}

export function headerKey(value: string): string {
  return clean(value)
    .toLowerCase()
    .replace(/[\p{White_Space}_\-：:]+/gu, "")
    .replace(/（/g, "(")
    .replace(/）/g, ")");
}

export function isPreamble(line: string): boolean {
  const text = trimWhitespace(line);
  return !text || text.startsWith("#") || text.startsWith("----------------");
}

export function delimiter(line: string): string {
  return line.includes("\t") ? "\t" : line.includes(";") && !line.includes(",") ? ";" : ",";
}

// Like the incumbent reader, account for each physical line and honor doubled
// quotes and delimiters within quoted cells. The original corpus uses physical
// lines, not multiline logical records, as its stable review row identity.
export function splitRow(line: string, separator: string): string[] {
  const cells: string[] = [];
  let cell = "";
  let quoted = false;
  for (let index = 0; index < line.length; index++) {
    const char = line[index];
    if (char === '"') {
      if (quoted && line[index + 1] === '"') {
        cell += '"';
        index++;
      } else {
        quoted = !quoted;
      }
    } else if (char === separator && !quoted) {
      cells.push(trimWhitespace(cell));
      cell = "";
    } else {
      cell += char;
    }
  }
  cells.push(trimWhitespace(cell));
  return cells;
}

export function* physicalLines(text: string): IterableIterator<{ line: number; text: string }> {
  let start = 0;
  let line = 1;
  while (start < text.length) {
    const end = text.indexOf("\n", start);
    yield { line, text: trimWhitespace(end === -1 ? text.slice(start) : text.slice(start, end)) };
    if (end === -1) {
      break;
    }
    line++;
    start = end + 1;
  }
}

export function compact(value?: string): string {
  return value?.replace(/\p{White_Space}+/gu, "") ?? "";
}

export function reference(raw?: string): string | undefined {
  const value = raw === undefined ? undefined : trimWhitespace(raw);
  return value && !["", "-", "--", "/", "—", "n/a", "null"].includes(value.toLowerCase())
    ? value
    : undefined;
}

function leapYear(year: number): boolean {
  return year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
}

export function civilDate(year: number, month: number, day: number): string | undefined {
  if (
    ![year, month, day].every(Number.isInteger) ||
    year < 0 ||
    year > 9999 ||
    month < 1 ||
    month > 12
  ) {
    return undefined;
  }
  const days = [31, leapYear(year) ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
  return day >= 1 && day <= days[month - 1]
    ? `${String(year).padStart(4, "0")}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`
    : undefined;
}

export function dateTime(value?: string): string | undefined {
  if (value === undefined) {
    return undefined;
  }
  const cleaned = clean(value);
  const chinese =
    /^(\p{Decimal_Number}{4})年(\p{Decimal_Number}{1,2})月(\p{Decimal_Number}{1,2})日?/u.exec(
      cleaned,
    );
  const numeric =
    /^(\p{Decimal_Number}{1,4})[-/.](\p{Decimal_Number}{1,2})[-/.](\p{Decimal_Number}{1,4})/u.exec(
      cleaned,
    );
  let date: string | undefined;
  if (chinese) {
    date = civilDate(Number(chinese[1]), Number(chinese[2]), Number(chinese[3]));
  } else if (numeric) {
    const a = Number(numeric[1]);
    const b = Number(numeric[2]);
    const c = Number(numeric[3]);
    date = a > 31 ? civilDate(a, b, c) : civilDate(c < 100 ? 2000 + c : c, a, b);
  }
  if (!date) {
    return undefined;
  }
  const time =
    /(\p{Decimal_Number}{1,2}):(\p{Decimal_Number}{2})(?::(\p{Decimal_Number}{2}))?/u.exec(cleaned);
  if (!time) {
    return date;
  }
  const hour = Number(time[1]);
  const minute = Number(time[2]);
  const second = Number(time[3] ?? "0");
  if (![hour, minute, second].every(Number.isInteger) || hour > 23 || minute > 59 || second > 59) {
    return undefined;
  }
  return `${date}T${String(hour).padStart(2, "0")}:${String(minute).padStart(2, "0")}:${String(second).padStart(2, "0")}`;
}

export const MAX_MINOR = 9223372036854775807n;
export const MIN_MINOR = -9223372036854775808n;

// Matches the ledger decimal grammar, including .5 and 5., not exponent form.
// Bound significant major digits before BigInt conversion.
export function parseMinor(value: string): bigint | undefined {
  const parsed = /^(-?)(\d*)(?:\.(\d{0,2}))?$/.exec(trimWhitespace(value));
  if (!parsed || !(parsed[2] || parsed[3])) {
    return undefined;
  }
  const major = parsed[2].replace(/^0+/, "");
  if (major.length > 17) {
    return undefined;
  }
  const cents = BigInt((parsed[3] ?? "").padEnd(2, "0"));
  const magnitude = BigInt(major || "0") * 100n + cents;
  const result = parsed[1] ? -magnitude : magnitude;
  return result >= MIN_MINOR && result <= MAX_MINOR ? result : undefined;
}

export function amount(raw?: string): bigint | undefined {
  if (raw === undefined) {
    return undefined;
  }
  const text = clean(raw);
  if (!text || ["/", "--", "-"].includes(text)) {
    return undefined;
  }
  const negative = text.startsWith("-") || (text.startsWith("(") && text.endsWith(")"));
  return parseMinor(`${negative ? "-" : ""}${text.replace(/[^0-9.]/g, "")}`);
}

export function absolute(value: bigint): bigint {
  return value < 0n ? -value : value;
}
