import type { NaviExtension } from "naviwealth-sdk/types";
import { dateTime, parseMinor } from "./scalars";

/** An explicitly shared, single-payment text receipt. Unknown or incomplete
 * receipts are not statements and remain ordinary unsent capture text. */
export function parseReceipt(text: string): NaviExtension.ImportReport | undefined {
  const lines = text.trim().split(/\r?\n/);
  const source = lines[0] === "微信支付" ? "wechat" : lines[0] === "支付宝" ? "alipay" : undefined;
  if (!source) {
    return undefined;
  }
  const fields = new Map<string, string>();
  const accepted = new Set([
    "交易类型",
    "交易状态",
    "支付时间",
    "实付金额",
    "交易单号",
    "交易订单号",
    "交易对方",
    "支付方式",
  ]);
  for (const line of lines.slice(1)) {
    if (!line.trim()) {
      continue;
    }
    const match = /^([^:：]+)[:：]\s*(.+)$/u.exec(line.trim());
    if (!match || !accepted.has(match[1]) || fields.has(match[1])) {
      throw new Error("Unsupported or ambiguous receipt field");
    }
    const value = match[2].trim();
    if (!value || value.length > 256 || /\p{Cc}/u.test(value)) {
      throw new Error("Invalid receipt field");
    }
    fields.set(match[1], value);
  }

  const kind = fields.get("交易类型");
  const status = fields.get("交易状态");
  const timestamp = fields.get("支付时间") ?? "";
  const money = /^[¥￥]\s*(\d+(?:\.\d{1,2})?)$/u.exec(fields.get("实付金额") ?? "");
  const total = money ? parseMinor(money[1]) : undefined;
  const date = /^\d{4}-\d{2}-\d{2}[ T]\d{2}:\d{2}:\d{2}$/.test(timestamp)
    ? dateTime(timestamp)
    : undefined;
  const ref = fields.get(source === "wechat" ? "交易单号" : "交易订单号");
  if (
    (kind !== "消费" && kind !== "商户消费") ||
    (status !== "支付成功" && status !== "交易成功") ||
    !date ||
    total === undefined ||
    total <= 0n ||
    !ref ||
    !/^[0-9A-Za-z][0-9A-Za-z_-]{2,127}$/.test(ref) ||
    fields.has(source === "wechat" ? "交易订单号" : "交易单号")
  ) {
    throw new Error("Incomplete or unsupported payment receipt");
  }
  const payee = fields.get("交易对方");
  const method = fields.get("支付方式");
  return {
    source,
    rows: [
      {
        line: 1,
        date,
        kind: "expense",
        amount_minor: (-total).toString(),
        currency: "CNY",
        description: payee ?? "消费",
        payee,
        payment_method: method,
        provider_type: kind,
        reference: ref,
      },
    ],
    issues: [],
    candidate_count: 1,
  };
}
