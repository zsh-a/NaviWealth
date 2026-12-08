import type { NaviExtension } from "naviwealth-sdk/types";
import {
  absolute,
  amount,
  clean,
  compact,
  dateTime,
  delimiter,
  headerKey,
  isPreamble,
  MAX_MINOR,
  physicalLines,
  reference,
  splitRow,
} from "./scalars";

type Column =
  | "date"
  | "description"
  | "payee"
  | "amount"
  | "expense"
  | "income"
  | "currency"
  | "direction"
  | "status"
  | "type"
  | "payment-method"
  | "transaction-id"
  | "merchant-order-id";

type Mapping = [number, Column][];
type Kind = NaviExtension.ImportKind;
type Issue = NaviExtension.IssueCode;
type Row = NaviExtension.ImportRow;
type Report = Pick<NaviExtension.ImportReport, "rows" | "issues" | "candidate_count">;

const columnAliases: Record<Column, readonly string[]> = {
  date: [
    "date",
    "日期",
    "交易日期",
    "交易时间",
    "交易创建时间",
    "付款时间",
    "支付时间",
    "入账日期",
    "记账日期",
    "账务日期",
    "time",
    "postdate",
    "transactiondate",
  ],
  description: [
    "description",
    "desc",
    "narration",
    "摘要",
    "备注",
    "描述",
    "商品",
    "商品名称",
    "商品说明",
    "交易摘要",
    "交易说明",
    "用途",
    "附言",
  ],
  payee: [
    "payee",
    "merchant",
    "商家",
    "交易对方",
    "对方",
    "对方户名",
    "商户名称",
    "收款方",
    "付款方",
  ],
  amount: [
    "amount",
    "金额",
    "金额(元)",
    "发生额",
    "交易金额",
    "交易金额(元)",
    "人民币金额",
    "本币金额",
  ],
  expense: [
    "支出",
    "支出金额",
    "借方金额",
    "借方发生额",
    "取出",
    "转出金额",
    "付款金额",
    "消费金额",
  ],
  income: ["收入", "收入金额", "贷方金额", "贷方发生额", "存入", "转入金额", "收款金额"],
  currency: ["currency", "货币", "币种", "币别"],
  direction: ["收/支", "收支", "收入/支出", "借贷方向", "交易方向"],
  status: ["状态", "交易状态", "当前状态"],
  type: ["类型", "交易类型", "交易分类", "业务类型"],
  "payment-method": ["支付方式", "付款方式", "收/付款方式", "交易渠道", "账户"],
  "transaction-id": ["交易单号", "交易订单号", "交易号", "流水号", "transactionid", "reference"],
  "merchant-order-id": ["商户单号", "商家订单号"],
};
const columns = new Map<string, Column>();
for (const [column, aliases] of Object.entries(columnAliases)) {
  for (const alias of aliases) {
    columns.set(alias, column as Column);
  }
}

function mapping(cells: string[]): Mapping | undefined {
  const found: Mapping = [];
  for (const [index, cell] of cells.entries()) {
    const column = columns.get(headerKey(cell));
    if (column) {
      found.push([index, column]);
    }
  }
  const has = (column: Column) => found.some(([, key]) => key === column);
  return has("date") && (has("amount") || has("expense") || has("income")) ? found : undefined;
}

function includesAny(text: string, terms: readonly string[]): boolean {
  return terms.some((term) => text.includes(term));
}

function unsupported(direction: string, description: string): boolean {
  const text = description.toLowerCase();
  const words = text.split(/[^\p{L}\p{N}]+/u);
  if (
    text.includes("退款") ||
    words.includes("refund") ||
    text.includes("转账") ||
    words.includes("transfer")
  ) {
    return true;
  }
  if (direction.includes("收入") || direction === "收") {
    return false;
  }
  return includesAny(direction, ["不计", "其他", "退款"]);
}

function resolve(
  single: bigint | undefined,
  expense: bigint | undefined,
  income: bigint | undefined,
  direction: string,
): [Kind, bigint] | undefined {
  if (direction) {
    if (direction.includes("收入") || direction === "收") {
      const selected = single ?? income;
      return selected === undefined ? undefined : ["income", absolute(selected)];
    }
    if (includesAny(direction, ["不计", "其他", "退款"])) {
      return undefined;
    }
    if (direction.includes("支出") || direction === "支") {
      const selected = single ?? expense;
      return selected === undefined ? undefined : ["expense", absolute(selected)];
    }
  }
  if (expense !== undefined && expense !== 0n) {
    return ["expense", absolute(expense)];
  }
  if ((single === undefined || single === 0n) && income !== undefined && income !== 0n) {
    return ["income", absolute(income)];
  }
  if (single === undefined) {
    return undefined;
  }
  if (single > 0n && income !== undefined && absolute(income) === single) {
    return ["income", single];
  }
  // An unsigned amount without direction is an expense, as in the native reader.
  return ["expense", absolute(single)];
}

function incomeHint(description: string): Row["category_hint"] {
  const text = description.toLowerCase();
  if (includesAny(text, ["工资", "salary"])) {
    return "salary";
  }
  if (includesAny(text, ["利息", "结息", "interest"])) {
    return "interest";
  }
  if (includesAny(text, ["股息", "分红", "dividend"])) {
    return "dividend";
  }
  return "other";
}

function parseRow(line: number, cells: string[], columns: Mapping): Row | Issue {
  function cell(column: Column): string | undefined {
    for (const [index, key] of columns) {
      if (key === column && cells[index] !== undefined) {
        const value = clean(cells[index]);
        if (value) {
          return value;
        }
      }
    }
    return undefined;
  }
  const date = dateTime(cell("date"));
  if (!date) {
    return "invalid-date";
  }
  const status = cell("status") ?? "";
  if (includesAny(status, ["失败", "关闭", "撤销", "取消"])) {
    return "ignored-status";
  }
  const refundedStatus = status.includes("退款");
  if (
    !refundedStatus &&
    includesAny(compact(status), ["失败", "关闭", "撤销", "取消", "全额退款", "已退款", "退款成功"])
  ) {
    return "ignored-status";
  }
  const direction = compact(cell("direction"));
  const expense = amount(cell("expense"));
  const income = amount(cell("income"));
  const single = amount(cell("amount"));
  const payee = cell("payee");
  const item = cell("description");
  const providerType = cell("type");
  const paymentMethod = cell("payment-method");
  const description = [...new Set([payee, item, providerType, paymentMethod].filter(Boolean))].join(
    " · ",
  );
  const explicitType = providerType ?? "";
  let kind: Kind;
  let minor: bigint | undefined;
  if (refundedStatus && !explicitType.includes("退款")) {
    // A purchase labelled refunded is not proof of a distinct refund movement.
    kind = "needs-direction";
    minor = single ?? income ?? expense;
  } else if (explicitType.includes("退款")) {
    kind = "refund";
    minor = single ?? income;
  } else if (includesAny(explicitType, ["信用卡还款", "还款", "充值", "提现", "转账"])) {
    kind =
      direction.includes("收入") || direction === "收"
        ? "transfer-in"
        : direction.includes("支出") || direction === "支"
          ? "transfer-out"
          : "needs-direction";
    minor = single ?? expense ?? income;
  } else if (unsupported(direction, description)) {
    kind = "needs-direction";
    minor = single ?? expense ?? income;
  } else {
    const resolved = resolve(single, expense, income, direction);
    if (!resolved) {
      return "invalid-amount";
    }
    [kind, minor] = resolved;
  }
  if (minor === undefined || absolute(minor) > MAX_MINOR) {
    return "invalid-amount";
  }
  if (minor === 0n) {
    return "zero-amount";
  }
  const magnitude = absolute(minor);
  const signed =
    kind === "income" || kind === "refund" || kind === "transfer-in" ? magnitude : -magnitude;
  const merchantReference = reference(cell("merchant-order-id"));
  return {
    line,
    date,
    kind,
    amount_minor: signed.toString(),
    currency: (cell("currency") ?? "CNY").trim().toUpperCase() || "CNY",
    description: description || "未命名交易",
    payee,
    item,
    provider_type: providerType,
    payment_method: paymentMethod,
    reference:
      reference(cell("transaction-id")) ??
      (merchantReference ? `merchant:${merchantReference}` : undefined),
    category_hint: kind === "income" ? incomeHint(description) : undefined,
  };
}

// The first non-preamble line fixes the delimiter for the whole statement.
// Find its header, then prepare candidates without a full row matrix.
export function parseDelimited(text: string): Report {
  let separator = ",";
  for (const current of physicalLines(text)) {
    if (!isPreamble(current.text)) {
      separator = delimiter(current.text);
      break;
    }
  }
  let headerLine = 0;
  let found: Mapping | undefined;
  for (const current of physicalLines(text)) {
    if (!current.text) {
      continue;
    }
    const candidate = mapping(splitRow(current.text, separator));
    if (candidate) {
      headerLine = current.line;
      found = candidate;
      break;
    }
  }
  const columns: Mapping = found ?? [
    [0, "date"],
    [1, "description"],
    [2, "amount"],
    [3, "currency"],
  ];
  const rows: Row[] = [];
  const issues: Report["issues"] = [];
  for (const current of physicalLines(text)) {
    if (current.line <= headerLine || isPreamble(current.text)) {
      continue;
    }
    const row = parseRow(current.line, splitRow(current.text, separator), columns);
    if (typeof row === "string") {
      issues.push({ line: current.line, code: row });
    } else {
      rows.push(row);
    }
  }
  return { rows, issues, candidate_count: rows.length + issues.length };
}
