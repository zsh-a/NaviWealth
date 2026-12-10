import type { NaviExtension } from "naviwealth-sdk/types";
import { dateTime, parseMinor } from "./scalars";

const smsBanks = new Set(["招商银行", "建设银行", "工商银行", "中国银行", "农业银行"]);

/** Only the normalized transaction evidence from the Android host, never raw SMS. */
function parseBankSms(lines: string[]): NaviExtension.ImportReport {
  const fields = new Map<string, string>();
  const accepted = new Set([
    "银行",
    "卡种",
    "尾号",
    "交易类型",
    "交易时间",
    "实付金额",
    "凭证编号",
    "交易对方",
  ]);
  for (const line of lines.slice(1)) {
    const field = /^([^:：]+)[:：]\s*(.+)$/u.exec(line.trim());
    if (!field || !accepted.has(field[1]) || fields.has(field[1])) {
      throw new Error("Unsupported or ambiguous bank SMS field");
    }
    const value = field[2].trim();
    if (!value || [...value].length > 128 || /\p{Cc}/u.test(value)) {
      throw new Error("Invalid bank SMS field");
    }
    fields.set(field[1], value);
  }
  const bank = fields.get("银行") ?? "";
  const card = fields.get("卡种");
  const last4 = fields.get("尾号") ?? "";
  const dateText = fields.get("交易时间") ?? "";
  const date = /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}$/.test(dateText)
    ? dateTime(dateText)
    : undefined;
  const money = /^¥(\d+(?:\.\d{1,2})?)$/u.exec(fields.get("实付金额") ?? "");
  const total = money ? parseMinor(money[1]) : undefined;
  const reference = fields.get("凭证编号");
  if (
    !smsBanks.has(bank) ||
    (card !== "信用卡" && card !== "储蓄卡") ||
    !/^\d{4}$/.test(last4) ||
    fields.get("交易类型") !== "消费" ||
    date !== dateText.replace(" ", "T") ||
    total === undefined ||
    total <= 0n ||
    !reference ||
    !/^sms-[0-9a-f]{32}$/.test(reference)
  ) {
    throw new Error("Incomplete or unsupported bank SMS receipt");
  }
  const merchant = fields.get("交易对方");
  return {
    source: "bank-sms",
    rows: [
      {
        line: 1,
        date,
        kind: "expense",
        amount_minor: (-total).toString(),
        currency: "CNY",
        description: merchant ?? `${bank}${card}消费`,
        payee: merchant,
        payment_method: `${bank}${card}(${last4})`,
        provider_type: "消费",
        reference,
      },
    ],
    issues: [],
    candidate_count: 1,
  };
}

/** An explicitly shared, single-payment text receipt. Unknown or incomplete
 * receipts are not statements and remain ordinary unsent capture text. */
export function parseReceipt(text: string): NaviExtension.ImportReport | undefined {
  const lines = text.trim().split(/\r?\n/);
  if (lines[0] === "银行短信") {
    return parseBankSms(lines);
  }
  const source = lines[0] === "微信支付" ? "wechat" : lines[0] === "支付宝" ? "alipay" : undefined;
  if (!source) {
    return undefined;
  }
  const fields = new Map<string, string>();
  const accepted = new Set([
    "交易类型",
    "交易状态",
    "支付时间",
    "通知时间",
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
  const isNotice = fields.has("通知时间");
  const timestamp = fields.get(isNotice ? "通知时间" : "支付时间") ?? "";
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
    (isNotice && (fields.has("支付时间") || !/^notice-[0-9a-f]{32}$/.test(ref))) ||
    (!isNotice && /^notice-[0-9a-f]{32}$/.test(ref)) ||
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
        description: payee ?? (isNotice ? "支付通知" : "消费"),
        ...(isNotice ? { item: "通知时间（实际付款时间待核对）" } : {}),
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
