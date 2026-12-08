import type { NaviExtension } from "naviwealth-sdk/types";
import { civilDate, MIN_MINOR, parseMinor, physicalLines } from "./scalars";

const PERIOD = /(20\p{Decimal_Number}{2})年(\p{Decimal_Number}{2})月/u;
const CANDIDATE = /^\s*\p{Decimal_Number}{2}\/\p{Decimal_Number}{2}\s+/u;
const TRANSACTION =
  /^\s*(\p{Decimal_Number}{2})\/(\p{Decimal_Number}{2})\s+(?:(\p{Decimal_Number}{2})\/(\p{Decimal_Number}{2})\s+)?(.+?)\s+(-?[\p{Decimal_Number},]+\.\p{Decimal_Number}{2})\s+(\p{Decimal_Number}{4})\s+(-?[\p{Decimal_Number},]+\.\p{Decimal_Number}{2})(?:\(([A-Z]{2})\))?\s*$/u;

export function isCmbStatement(text: string): boolean {
  return text.includes("招商银行信用卡对账单") && text.includes("交易明细") && PERIOD.test(text);
}

/** CMB credit-card statements settle the final column in CNY. The other amount
 * may be foreign currency; only the settlement belongs in the ledger draft. */
export function parseCmb(
  text: string,
): Pick<NaviExtension.ImportReport, "rows" | "issues" | "candidate_count"> {
  const rows: NaviExtension.ImportRow[] = [];
  const issues: NaviExtension.ImportReport["issues"] = [];
  let candidate_count = 0;
  const period = PERIOD.exec(text);
  if (!period) {
    return { rows, issues, candidate_count };
  }
  const year = Number(period[1]);
  const month = Number(period[2]);
  if (!Number.isInteger(year) || !Number.isInteger(month)) {
    return { rows, issues, candidate_count };
  }
  for (const { line, text: raw } of physicalLines(text)) {
    if (!CANDIDATE.test(raw)) {
      continue;
    }
    candidate_count++;
    const issue = (code: NaviExtension.IssueCode) => issues.push({ line, code });
    const match = TRANSACTION.exec(raw);
    if (!match) {
      issue("malformed-row");
      continue;
    }
    const rowMonth = Number(match[1]);
    const rowDay = Number(match[2]);
    // A December transaction in the January statement belongs to last year.
    const rowYear = rowMonth > month ? year - 1 : year;
    const date = civilDate(rowYear, rowMonth, rowDay);
    if (!date) {
      issue("invalid-date");
      continue;
    }
    const settled = parseMinor(match[8].replaceAll(",", ""));
    // Inverting the most-negative signed i64 would overflow the valid range.
    if (settled === undefined || settled === MIN_MINOR) {
      issue("invalid-amount");
      continue;
    }
    if (settled === 0n) {
      issue("zero-amount");
      continue;
    }
    const description = match[5].trim();
    let kind: NaviExtension.ImportKind = "expense";
    if (settled < 0n) {
      if (description.includes("退款")) {
        kind = "refund";
      } else if (description.includes("还款")) {
        kind = "transfer-in";
      } else {
        kind = "needs-direction";
      }
    }
    rows.push({
      line,
      date,
      kind,
      amount_minor: (-settled).toString(),
      currency: "CNY",
      payee: description,
      description,
      payment_method: `招商银行信用卡(${match[7]})`,
    });
  }
  return { rows, issues, candidate_count };
}
