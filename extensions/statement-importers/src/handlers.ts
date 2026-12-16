import type { NaviExtension } from "naviwealth-sdk/types";
import { isCcbStatement, parseCcb } from "./ccb";
import { isCmbStatement, parseCmb } from "./cmb";
import { parseDelimited } from "./delimited";
import { parseReceipt } from "./receipt";
import { compact } from "./scalars";

type Source = NonNullable<NaviExtension.ImportReport["source"]>;

function detect(raw: string): Source {
  const text = compact(raw);
  const alipay =
    text.includes("支付宝交易记录明细") ||
    text.includes("交易号,商家订单号,交易创建时间,付款时间") ||
    text.includes("支付宝支付科技有限公司电子客户回单") ||
    (text.includes("交易时间,交易分类,交易对方") &&
      text.includes("商品说明,收/支,金额,收/付款方式") &&
      text.includes("交易订单号,商家订单号"));
  if (alipay) {
    return "alipay";
  }
  if (text.includes("微信支付账单明细") || text.includes("交易时间,交易类型,交易对方,商品,收/支")) {
    return "wechat";
  }
  return isCmbStatement(raw) ? "cmb-credit" : "generic";
}

const alipayCategories = new Map<string, NaviExtension.ImportRow["category_hint"]>([
  ["餐饮美食", "dining"],
  ["日用百货", "groceries"],
  ["住房物业", "housing"],
  ["数码电器", "shopping"],
  ["文化休闲", "entertainment"],
  ["其他", "other"],
]);

function applyAlipayHint(row: NaviExtension.ImportRow) {
  // Broad labels such as 充值缴费 stay undecided. Only explicit old hints survive.
  for (const part of row.description?.split(" · ") ?? []) {
    const hint = alipayCategories.get(part.trim());
    if (hint) {
      row.category_hint = hint;
      return;
    }
  }
}

// The host supplies already-decoded text, the original display filename,
// and (when explicitly selected) requested source. Detect actual provenance
// from the contents regardless of that selection; the host checks any mismatch.
export function parseStatement(file: NaviExtension.ImportFile): NaviExtension.ImportReport {
  const receipt = parseReceipt(file.text);
  if (receipt) {
    return receipt;
  }
  if (isCcbStatement(file.text)) {
    return parseCcb(file.text);
  }
  const source = detect(file.text);
  let report: Pick<NaviExtension.ImportReport, "rows" | "issues" | "candidate_count">;
  if (source === "cmb-credit") {
    report = parseCmb(file.text);
  } else if (source === "alipay") {
    // Alipay's payment time, not order creation time, is the money date.
    report = parseDelimited(file.text.replace("交易创建时间", "交易创建时间(平台)"));
    for (const row of report.rows) {
      applyAlipayHint(row);
    }
  } else {
    report = parseDelimited(file.text);
  }
  return { ...report, source };
}
