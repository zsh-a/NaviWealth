//! Statement parsing: an Alipay CSV, a WeChat Pay CSV or XLSX, or a CMB
//! credit-card statement's text becomes rows (expenses and income, each
//! with its payee, item, provider category, payment method and reference)
//! and issues (lines that were skipped, with a stable reason). Every
//! candidate line is accounted for. Nothing here touches the journal.

mod cmb;
mod delimited;
pub mod scalars;
mod source;

use jiff::civil::DateTime;
use serde::{Deserialize, Serialize};

pub use source::{MAX_FILE_BYTES, StatementError, decode, decode_bounded};

/// Who issued a statement.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Provider {
    Alipay,
    WechatPay,
    CmbCreditCard,
    /// A delimited statement of no known provider, read by its headers.
    Generic,
    /// One explicitly selected installed parser. The key is stable across versions;
    /// its human-readable name and version are the provenance of this report.
    Extension(ExtensionProvider),
}

/// Stable source identity for the sources recognized by the bundled
/// statement parser. It is independent of the parser package's provenance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CanonicalSource {
    Alipay,
    Wechat,
    CmbCredit,
    BankSms,
    Generic,
}

impl CanonicalSource {
    pub fn key(self) -> &'static str {
        match self {
            Self::Alipay => "alipay",
            Self::Wechat => "wechat",
            Self::CmbCredit => "cmb-credit",
            Self::BankSms => "bank-sms",
            Self::Generic => "generic",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtensionProvider {
    key: String,
    pub name: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<CanonicalSource>,
}

impl ExtensionProvider {
    pub fn new(id: &str, name: String, version: String) -> Result<Self, &'static str> {
        let provider = Self {
            key: format!("ext:{id}"),
            name,
            version,
            source: None,
        };
        provider.check()?;
        Ok(provider)
    }

    /// The app has verified the exact bundled parser; retain its provenance
    /// while preserving the original statement source's mapping/dedupe key.
    pub fn canonical(
        id: &str,
        name: String,
        version: String,
        source: CanonicalSource,
    ) -> Result<Self, &'static str> {
        let mut provider = Self::new(id, name, version)?;
        provider.source = Some(source);
        provider.check()?;
        Ok(provider)
    }

    pub fn id(&self) -> &str {
        self.key.strip_prefix("ext:").unwrap_or("")
    }

    fn check(&self) -> Result<(), &'static str> {
        let id = self.id();
        if id.is_empty()
            || id.len() > 40
            || !id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || (self.source.is_some() && id != "statement-importers")
            || self.name.trim().is_empty()
            || self.name.chars().count() > 40
            || self.name.chars().any(char::is_control)
            || self.version.is_empty()
            || self.version.len() > 40
            || !self
                .version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
        {
            return Err("invalid statement parser provenance");
        }
        Ok(())
    }
}

impl Provider {
    /// A stable key, kept with imported transactions and mapping rules.
    pub fn key(&self) -> &str {
        match self {
            Provider::Alipay => "alipay",
            Provider::WechatPay => "wechat",
            Provider::CmbCreditCard => "cmb-credit",
            Provider::Generic => "generic",
            Provider::Extension(parser) => match parser.source {
                Some(source) => source.key(),
                None => parser.key.as_str(),
            },
        }
    }
}

/// Money in or out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Expense,
    Income,
    Refund,
    TransferIn,
    TransferOut,
    NeedsDirection,
}

/// Why a candidate line did not become a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IssueCode {
    InvalidDate,
    IgnoredStatus,
    UnsupportedDirection,
    InvalidAmount,
    ZeroAmount,
    MalformedRow,
}

impl IssueCode {
    /// The name the corpus fixtures use.
    pub fn name(self) -> &'static str {
        match self {
            IssueCode::InvalidDate => "invalidDate",
            IssueCode::IgnoredStatus => "ignoredStatus",
            IssueCode::UnsupportedDirection => "unsupportedDirection",
            IssueCode::InvalidAmount => "invalidAmount",
            IssueCode::ZeroAmount => "zeroAmount",
            IssueCode::MalformedRow => "malformedRow",
        }
    }
}

/// A skipped line: its number in the statement's text, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Issue {
    pub line: usize,
    pub code: IssueCode,
}

/// One money movement on a statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// One-based source line, retained for typed external parser reports.
    #[serde(default)]
    pub line: Option<usize>,
    /// When it happened, as written (midnight when only a day is).
    pub at: DateTime,
    pub has_time: bool,
    /// Payee, item, provider category and payment method, joined by ` · `.
    pub description: String,
    pub payee: Option<String>,
    pub item: Option<String>,
    /// The provider's own category or type (`餐饮美食`, `商户消费`).
    pub provider_type: Option<String>,
    /// How it was paid (`余额`, `花呗`, `招商银行信用卡(1234)`).
    pub payment_method: Option<String>,
    /// Signed minor units: negative out, positive in.
    pub amount: i64,
    pub currency: String,
    pub kind: Kind,
    /// A category the statement makes unambiguous (`dining`, `salary`).
    pub category_hint: Option<String>,
    /// The provider's transaction id, or `merchant:<order id>`. For `bank-sms`
    /// this is a local notification evidence ID, not a bank transaction ID.
    pub reference: Option<String>,
}

/// Banks recognized by the normalized SMS receipt format. This list is about
/// local transaction evidence, not a claim of authenticated bank provenance.
pub(crate) const SMS_BANKS: [&str; 5] =
    ["招商银行", "建设银行", "工商银行", "中国银行", "农业银行"];

fn bank_sms_method(method: &str) -> Option<&str> {
    let card = method.strip_suffix(')')?;
    let (label, last4) = card.rsplit_once('(')?;
    if last4.len() == 4
        && last4.bytes().all(|b| b.is_ascii_digit())
        && SMS_BANKS.iter().any(|&bank| {
            label
                .strip_prefix(bank)
                .is_some_and(|kind| matches!(kind, "信用卡" | "储蓄卡"))
        })
    {
        Some(label)
    } else {
        None
    }
}

impl Row {
    /// A live payment notification has a local evidence ID, not a provider
    /// transaction reference. Its date is the notification delivery time.
    pub fn is_payment_notice(&self) -> bool {
        self.reference
            .as_deref()
            .and_then(|reference| reference.strip_prefix("notice-"))
            .is_some_and(|id| {
                id.len() == 32
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            })
    }

    fn check_bank_sms(&self) -> Result<(), &'static str> {
        let method = self
            .payment_method
            .as_deref()
            .and_then(bank_sms_method)
            .ok_or("invalid bank SMS card")?;
        let reference = self
            .reference
            .as_deref()
            .and_then(|r| r.strip_prefix("sms-"));
        if self.kind != Kind::Expense
            || self.amount >= 0
            || self.currency != "CNY"
            || !self.has_time
            || self.provider_type.as_deref() != Some("消费")
            || self.item.is_some()
            || self.category_hint.is_some()
            || reference.is_none_or(|id| {
                id.len() != 32
                    || !id
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            })
            || self.payee.as_deref().is_some_and(|p| {
                p.trim() != p || p.chars().count() > 128 || p.chars().any(char::is_control)
            })
            || match &self.payee {
                Some(p) => self.description != *p,
                None => self.description != format!("{method}消费"),
            }
        {
            return Err("invalid bank SMS receipt");
        }
        Ok(())
    }
}

/// What a statement came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub provider: Provider,
    pub rows: Vec<Row>,
    pub issues: Vec<Issue>,
    /// Lines that looked like transactions.
    pub candidates: usize,
}

impl Report {
    /// Persisted external reports are validated on the storage/restore boundary.
    /// They are inert and never depend on an installed parser at resume time.
    pub fn check_external(&self) -> Result<(), &'static str> {
        let Provider::Extension(parser) = &self.provider else {
            return Err("external parser provenance required");
        };
        parser.check()?;
        let canonical = parser.source.is_some();
        let (max_candidates, max_report, max_line) = if canonical {
            (100_000, 64 * 1024 * 1024, 32 * 1024 * 1024)
        } else {
            (2000, 1024 * 1024, 256 * 1024)
        };
        if self.candidates == 0
            || self.candidates > max_candidates
            || !self.accounts_for_every_candidate()
            || serde_json::to_vec(self).map_or(true, |encoded| encoded.len() > max_report)
        {
            return Err("invalid external statement size or candidate count");
        }
        if parser.source == Some(CanonicalSource::BankSms) && !self.issues.is_empty() {
            return Err("invalid bank SMS receipt batch");
        }
        let mut lines = std::collections::BTreeSet::new();
        for line in self
            .rows
            .iter()
            .map(|row| row.line)
            .chain(self.issues.iter().map(|issue| Some(issue.line)))
        {
            if line.is_none_or(|line| line == 0 || line > max_line || !lines.insert(line)) {
                return Err("invalid external statement line");
            }
        }
        for row in &self.rows {
            if row.amount == 0
                || row.amount == i64::MIN
                || if canonical {
                    row.currency.trim().is_empty()
                        || row.currency.len() > 1024
                        || row.currency.chars().any(char::is_control)
                } else {
                    crate::currency::Currency::parse(&row.currency).is_none()
                }
                || (!row.has_time && row.at.time() != jiff::civil::Time::MIN)
                || row.description.trim().is_empty()
                || row.description.len() > if canonical { 64 * 1024 } else { 4096 }
                || row
                    .description
                    .chars()
                    .any(|c| c.is_control() && !(canonical && c == '\t'))
                || match row.kind {
                    Kind::Expense | Kind::TransferOut => row.amount > 0,
                    Kind::Income | Kind::Refund | Kind::TransferIn => row.amount < 0,
                    Kind::NeedsDirection => false,
                }
            {
                return Err("invalid external statement row");
            }
            for field in [
                &row.payee,
                &row.item,
                &row.payment_method,
                &row.reference,
                &row.provider_type,
            ]
            .into_iter()
            .flatten()
            {
                if field.trim().is_empty()
                    || field.len() > if canonical { 16 * 1024 } else { 1024 }
                    || field
                        .chars()
                        .any(|c| c.is_control() && !(canonical && c == '\t'))
                {
                    return Err("invalid external statement text");
                }
            }
            if row.category_hint.as_deref().is_some_and(|hint| {
                !(canonical && matches!(hint, "interest" | "dividend"))
                    && !matches!(
                        hint,
                        "dining"
                            | "coffee"
                            | "groceries"
                            | "housing"
                            | "utilities"
                            | "shopping"
                            | "entertainment"
                            | "transport"
                            | "other"
                            | "salary"
                    )
            }) {
                return Err("invalid external statement category");
            }
            if parser.source == Some(CanonicalSource::BankSms) {
                row.check_bank_sms()?;
            }
        }
        Ok(())
    }

    /// Whether every candidate line is a row or an issue.
    pub fn accounts_for_every_candidate(&self) -> bool {
        self.rows.len() + self.issues.len() == self.candidates
    }
}

/// The provider of a statement's text.
pub fn detect(raw: &str) -> Provider {
    let compact: String = raw.split_whitespace().collect();
    let alipay = compact.contains("支付宝交易记录明细")
        || compact.contains("交易号,商家订单号,交易创建时间,付款时间")
        || compact.contains("支付宝支付科技有限公司电子客户回单")
        || (compact.contains("交易时间,交易分类,交易对方")
            && compact.contains("商品说明,收/支,金额,收/付款方式")
            && compact.contains("交易订单号,商家订单号"));
    if alipay {
        Provider::Alipay
    } else if compact.contains("微信支付账单明细")
        || compact.contains("交易时间,交易类型,交易对方,商品,收/支")
    {
        Provider::WechatPay
    } else if cmb::is_statement(raw) {
        Provider::CmbCreditCard
    } else {
        Provider::Generic
    }
}

/// The rows of a statement's text, in `default_currency` unless a row
/// says otherwise.
pub fn parse(raw: &str, default_currency: &str) -> Report {
    parse_mode(raw, default_currency, false)
}

/// Ledger review keeps refunds and transfers for explicit account correction.
/// The legacy parser remains the frozen corpus compatibility contract.
pub fn review(raw: &str, default_currency: &str) -> Report {
    parse_mode(raw, default_currency, true)
}

fn parse_mode(raw: &str, default_currency: &str, review: bool) -> Report {
    let provider = detect(raw);
    let (rows, issues, candidates) = match provider {
        Provider::CmbCreditCard => cmb::parse(raw, default_currency, review),
        // Alipay's payment time, not its order creation time, is when the
        // money moved.
        Provider::Alipay => {
            let (rows, issues, candidates) = delimited::parse(
                &raw.replacen("交易创建时间", "交易创建时间(平台)", 1),
                default_currency,
                review,
            );
            (
                rows.into_iter().map(alipay_hint).collect(),
                issues,
                candidates,
            )
        }
        Provider::WechatPay | Provider::Generic => delimited::parse(raw, default_currency, review),
        Provider::Extension(_) => unreachable!("native detection never chooses extensions"),
    };
    Report {
        provider,
        rows,
        issues,
        candidates,
    }
}

/// The statement in a file's `bytes` (CSV or text in UTF-8 or GB18030, or
/// an XLSX workbook).
pub fn parse_file(bytes: &[u8], default_currency: &str) -> Result<Report, StatementError> {
    Ok(parse(&decode(bytes)?, default_currency))
}

/// Alipay categories with one clear meaning; broad ones (`充值缴费`) stay
/// unset rather than confidently wrong.
fn alipay_hint(mut row: Row) -> Row {
    let hint = |part: &str| match part.trim() {
        "餐饮美食" => Some("dining"),
        "日用百货" => Some("groceries"),
        "住房物业" => Some("housing"),
        "数码电器" => Some("shopping"),
        "文化休闲" => Some("entertainment"),
        "其他" => Some("other"),
        _ => None,
    };
    if let Some(found) = row.description.split(" · ").find_map(hint) {
        row.category_hint = Some(found.into());
    }
    row
}
