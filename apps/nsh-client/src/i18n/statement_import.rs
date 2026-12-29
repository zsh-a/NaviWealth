//! Import copy kept alongside the flow rather than expanding the global dictionary.
use crate::i18n::s;
use navi_health::recognition::Lang;
pub fn copy(en: &'static str, zh: &'static str) -> &'static str {
    if s().lang == Lang::Zh { zh } else { en }
}
pub fn title() -> &'static str {
    copy("Import statement", "导入账单")
}
pub fn count_label(action: &str, count: usize) -> String {
    format!("{action} {count}{}", copy("", " 笔"))
}
pub fn outside_filter(count: usize) -> String {
    match s().lang {
        Lang::Zh => format!("包含当前筛选外的 {count} 笔已选交易。"),
        Lang::En => format!("Includes {count} selected records outside this filter."),
    }
}
pub fn pending(count: usize, has_selection: bool) -> String {
    match s().lang {
        Lang::Zh if has_selection => format!("另有 {count} 笔待处理，本次不会导入。"),
        Lang::Zh => format!("{count} 笔交易待处理"),
        Lang::En if has_selection => format!("Excluded from this import: {count} pending"),
        Lang::En => format!("Pending review: {count}"),
    }
}
pub fn receipt_batch(total: usize, queued: usize) -> String {
    match s().lang {
        Lang::Zh if queued > total => format!("本批 {total} 张 · 共 {queued} 张待核对"),
        Lang::Zh => format!("待核对 · {total} 张凭证"),
        Lang::En if queued > total => format!("Pending receipts · {total} of {queued}"),
        Lang::En => format!("Pending receipts · {total}"),
    }
}
pub fn file_rows(name: &str, count: usize) -> String {
    match s().lang {
        Lang::Zh => format!("{name} · {count} 行"),
        Lang::En if count == 1 => format!("{name} · 1 line"),
        Lang::En => format!("{name} · {count} lines"),
    }
}
pub fn linked_methods(count: usize) -> String {
    match s().lang {
        Lang::Zh => format!("已关联 {count} 项"),
        Lang::En => format!("Linked: {count}"),
    }
}
pub fn saved(count: usize) -> String {
    match s().lang {
        Lang::Zh => format!("已记账 {count} 笔"),
        Lang::En if count == 1 => "1 record saved".into(),
        Lang::En => format!("{count} records saved"),
    }
}
pub fn confirm_title(count: usize) -> String {
    match s().lang {
        Lang::Zh => format!("导入 {count} 笔交易？"),
        Lang::En => format!("Import {count}?"),
    }
}
pub fn provider_name(provider_key: &str) -> String {
    match provider_key {
        "jd" => copy("JD Pay", "京东支付").into(),
        "alipay" => copy("Alipay", "支付宝").into(),
        "wechat" => copy("WeChat Pay", "微信支付").into(),
        "ccb" => copy("CCB debit card", "建行储蓄卡").into(),
        "cmb-credit" => copy("CMB credit card", "招行信用卡").into(),
        "bank-sms" => copy("Bank SMS", "银行短信").into(),
        "generic" => copy("Statement", "账单").into(),
        other => other.strip_prefix("ext:").unwrap_or(other).to_owned(),
    }
}

pub fn pick() -> &'static str {
    copy("Choose statement file", "选择账单文件")
}
pub fn formats() -> &'static str {
    copy(
        "The built-in reader detects the file format on this device. Review the transactions before saving.",
        "在本机自动识别账单格式，核对交易后再记账。",
    )
}
pub fn stale() -> &'static str {
    copy(
        "Your journal changed. Review the updated duplicates and confirm again.",
        "账本已变更，请核对更新后的重复记录，再次确认。",
    )
}
pub fn failed() -> &'static str {
    copy(
        "Could not save. Your review is retained; try again.",
        "未能保存，核对内容已保留，请重试。",
    )
}
pub fn unreadable() -> &'static str {
    copy(
        "Cannot read this statement. Choose a CSV, XLSX or CMB text export. PDF is not supported.",
        "无法读取账单，请选择 CSV、XLSX 或招行文本导出。暂不支持 PDF。",
    )
}
pub fn method() -> &'static str {
    copy(
        "Choose the account for this payment method",
        "为付款方式选择账户",
    )
}
pub fn other() -> &'static str {
    copy("Choose the other own account", "选择另一自有账户")
}
pub fn refund() -> &'static str {
    copy("Refund", "退款")
}
pub fn incoming() -> &'static str {
    copy("Transfer into this account", "转入此账户")
}
pub fn outgoing() -> &'static str {
    copy("Transfer out of this account", "从此账户转出")
}
pub fn attention() -> &'static str {
    copy("Needs correction", "待补充")
}
pub fn duplicate() -> &'static str {
    copy("Already imported", "已导入")
}
pub fn issues() -> &'static str {
    copy(
        "Failed, cancelled, refunded purchase statuses and invalid rows stay out of the journal. Export a corrected file for invalid dates or amounts.",
        "失败、取消、已退款的原购买记录和无效行不会写入账本。日期或金额有误时请修正文件后重新导入。",
    )
}
