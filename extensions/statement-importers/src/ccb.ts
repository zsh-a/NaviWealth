import type { NaviExtension } from "naviwealth-sdk/types";

// Representative CCB savings-account CSV reader. Only reads the picked text.
function csv(line: string): string[] | null {
  const cells: string[] = [];
  let cell = "";
  let state: "start" | "quoted" | "after" | "plain" = "start";
  for (let i = 0; i < line.length; i++) {
    const ch = line[i];
    if (state === "quoted") {
      if (ch === '"') {
        if (line[i + 1] === '"') {
          cell += '"';
          i++;
        } else {
          state = "after";
        }
      } else {
        cell += ch;
      }
    } else if (ch === ",") {
      cells.push(cell);
      cell = "";
      state = "start";
    } else if (state === "after") {
      return null;
    } else if (ch === '"') {
      if (state !== "start") {
        return null;
      }
      state = "quoted";
    } else {
      cell += ch;
      state = "plain";
    }
  }
  if (state === "quoted") {
    return null;
  }
  cells.push(cell);
  return cells.map((s) => s.trim());
}
function cents(value: string): bigint | null {
  if (!value) {
    return 0n;
  }
  if (!/^(?:\d+|\d{1,3}(?:,\d{3})+)(?:\.\d{1,2})?$/.test(value)) {
    return null;
  }
  const [whole, fraction = ""] = value.replace(/,/g, "").split(".");
  if (whole.length > 17) {
    return null;
  }
  const exact = BigInt(whole) * 100n + BigInt(fraction.padEnd(2, "0"));
  return exact <= 9223372036854775807n ? exact : null;
}
function validDate(day: string, time: string): boolean {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(day)) {
    return false;
  }
  const [y, m, d] = day.split("-").map(Number);
  const leap = y % 4 === 0 && (y % 100 !== 0 || y % 400 === 0);
  const limits = [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
  return (
    m >= 1 &&
    m <= 12 &&
    d >= 1 &&
    d <= limits[m - 1] &&
    (!time || /^(?:[01]\d|2[0-3]):[0-5]\d:[0-5]\d$/.test(time))
  );
}
function classifyKind(payee: string, amount: bigint): NaviExtension.ImportKind {
  if (/冲正/.test(payee)) {
    return "needs-direction";
  }
  if (/转账|还款|提现|充值/.test(payee)) {
    return amount > 0n ? "transfer-in" : "transfer-out";
  }
  if (/退款/.test(payee)) {
    return amount > 0n ? "refund" : "needs-direction";
  }
  return amount > 0n ? "income" : "expense";
}

const header = [
  "交易日期",
  "交易时间",
  "摘要",
  "支出金额",
  "收入金额",
  "币种",
  "卡号后四位",
  "交易流水号",
  "交易状态",
];

export function isCcbStatement(text: string): boolean {
  const cells = csv(text.split(/\r?\n/, 1)[0]);
  return (
    cells !== null && cells.length === header.length && header.every((key, i) => cells[i] === key)
  );
}

export function parseCcb(text: string): NaviExtension.ImportReport {
  const lines = text.split(/\r?\n/);
  const rows: NaviExtension.ImportRow[] = [];
  const issues: NaviExtension.ImportReport["issues"] = [];
  for (let i = 1; i < lines.length; i++) {
    if (!lines[i].trim()) {
      continue;
    }
    const line = i + 1;
    const issue = (code: NaviExtension.IssueCode) => issues.push({ line, code });
    const fields = csv(lines[i]);
    if (!fields || fields.length !== header.length) {
      issue("malformed-row");
      continue;
    }
    const [day, time, payee, withdrawal, deposit, currency, last4, reference, status] = fields;
    if (!validDate(day, time)) {
      issue("invalid-date");
      continue;
    }
    if (["已撤销", "失败", "取消"].includes(status)) {
      issue("ignored-status");
      continue;
    }
    if (
      status !== "成功" ||
      !payee ||
      payee.length > 256 ||
      !/^\d{4}$/.test(last4) ||
      !["CNY", "HKD", "USD"].includes(currency) ||
      reference.length > 256
    ) {
      issue("malformed-row");
      continue;
    }
    const out = cents(withdrawal);
    const incoming = cents(deposit);
    if (out === null || incoming === null || (out && incoming)) {
      issue("invalid-amount");
      continue;
    }
    if (!out && !incoming) {
      issue("zero-amount");
      continue;
    }
    const amount = incoming - out;
    const kind = classifyKind(payee, amount);
    const row: NaviExtension.ImportRow = {
      line,
      date: time ? `${day}T${time}` : day,
      kind,
      amount_minor: amount.toString(),
      currency,
      payee,
      description: payee,
      payment_method: `建设银行储蓄卡(${last4})`,
    };
    if (reference) {
      row.reference = reference;
    }
    if (kind === "income" && /工资/.test(payee)) {
      row.category_hint = "salary";
    }
    if (kind === "expense" && /物业/.test(payee)) {
      row.category_hint = "housing";
    }
    if (kind === "expense" && /水电|燃气/.test(payee)) {
      row.category_hint = "utilities";
    }
    if (kind === "expense" && /加油|交通/.test(payee)) {
      row.category_hint = "transport";
    }
    rows.push(row);
  }
  return { source: "ccb", rows, issues, candidate_count: rows.length + issues.length };
}
