//! Statement-only wire contract. A parser receives just the file the owner
//! picked, and returns bounded, inert data for the ordinary ledger review.
//! No account IDs, business actions, storage, views or facts are accepted.
use std::collections::BTreeSet;

use jiff::civil::{Date, DateTime};
use serde::{Deserialize, Serialize};

pub const MAX_IMPORT_FILE_BYTES: usize = 256 * 1024;
pub const MAX_IMPORT_REPORT_BYTES: usize = 256 * 1024;
pub const MAX_IMPORT_CANDIDATES: usize = 2000;

/// The app-owned offline importer accepts the native picker's 20 MiB files.
/// Decoding Unicode or a workbook may expand them; bound the decoded text and
/// inert report separately. These limits are only for the exact bundled
/// provider and never relax a downloaded parser's resource budget.
pub const BUNDLED_IMPORT_FILE_BYTES: usize = 32 * 1024 * 1024;
pub const BUNDLED_IMPORT_REPORT_BYTES: usize = 64 * 1024 * 1024;
pub const BUNDLED_IMPORT_CANDIDATES: usize = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImportSource {
    Alipay,
    Jd,
    Wechat,
    CmbCredit,
    Ccb,
    BankSms,
    Generic,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImporterSpec {
    /// Lowercase filename suffixes without dots. The host decodes workbook
    /// and text files before the parser sees the selected text.
    pub extensions: Vec<String>,
}

impl ImporterSpec {
    pub fn check(&self) -> Result<(), String> {
        if self.extensions.is_empty()
            || self.extensions.len() > 3
            || self.extensions.iter().enumerate().any(|(i, ext)| {
                !matches!(ext.as_str(), "csv" | "txt" | "xlsx")
                    || self.extensions[..i].contains(ext)
            })
        {
            return Err("importer needs unique csv, txt or xlsx suffixes".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportFile {
    /// Display filename only, never the source path.
    pub name: String,
    pub text: String,
    /// Explicit canonical reader choice, never set for arbitrary extensions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ImportSource>,
}

impl ImportFile {
    pub fn check(&self, spec: &ImporterSpec) -> Result<(), String> {
        self.check_for(spec, false)
    }

    pub fn check_for(&self, spec: &ImporterSpec, bundled: bool) -> Result<(), String> {
        spec.check()?;
        let max = if bundled {
            BUNDLED_IMPORT_FILE_BYTES
        } else {
            MAX_IMPORT_FILE_BYTES
        };
        let suffix = self
            .name
            .rsplit_once('.')
            .map(|(_, suffix)| suffix.to_ascii_lowercase());
        if self.name.trim().is_empty()
            || self.name.len() > 4096
            || self
                .name
                .chars()
                .any(|c| c.is_control() || matches!(c, '/' | '\\'))
            || self.name.starts_with('.')
            || suffix.is_none_or(|ext| !spec.extensions.contains(&ext))
            || self.text.trim().is_empty()
            || self.text.len() > max
            || (!bundled && self.source.is_some())
            || self.text.contains('\0')
            || self.text.trim_start().starts_with("%PDF")
        {
            return Err("invalid import file name, format or size".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImportKind {
    Expense,
    Income,
    Refund,
    TransferIn,
    TransferOut,
    NeedsDirection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImportIssueCode {
    InvalidDate,
    IgnoredStatus,
    UnsupportedDirection,
    InvalidAmount,
    ZeroAmount,
    MalformedRow,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportRow {
    /// One-based physical line in the picked text file.
    pub line: usize,
    /// Civil date or date-time, no fabricated time or time zone.
    pub date: String,
    pub kind: ImportKind,
    /// Canonical signed integer minor units as text, avoiding JS precision loss.
    pub amount_minor: String,
    pub currency: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payee: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_hint: Option<String>,
    /// Exact source description used for canonical duplicate fingerprints.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_type: Option<String>,
}

impl ImportRow {
    pub fn at(&self) -> Result<(DateTime, bool), String> {
        let date = &self.date;
        if date.len() == 10
            && date.as_bytes().get(4) == Some(&b'-')
            && date.as_bytes().get(7) == Some(&b'-')
        {
            return date
                .parse::<Date>()
                .map(|day| (day.at(0, 0, 0, 0), false))
                .map_err(|_| "invalid civil date".into());
        }
        if date.len() == 19 && date.as_bytes().get(10) == Some(&b'T') {
            return date
                .parse::<DateTime>()
                .map(|at| (at, true))
                .map_err(|_| "invalid civil time".into());
        }
        Err("date must be YYYY-MM-DD or YYYY-MM-DDTHH:MM:SS".into())
    }

    pub fn amount(&self) -> Result<i64, String> {
        let value: i64 = self
            .amount_minor
            .parse()
            .map_err(|_| "invalid integer minor amount")?;
        if value == 0 || value == i64::MIN || value.to_string() != self.amount_minor {
            return Err("minor amount must be nonzero canonical signed integer text".into());
        }
        if match self.kind {
            ImportKind::Expense | ImportKind::TransferOut => value > 0,
            ImportKind::Income | ImportKind::Refund | ImportKind::TransferIn => value < 0,
            ImportKind::NeedsDirection => false,
        } {
            return Err("minor amount sign and direction disagree".into());
        }
        Ok(value)
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        self.check_for(false)
    }

    fn check_for(&self, bundled: bool) -> Result<(), String> {
        self.at()?;
        self.amount()?;
        // Unsupported currencies remain unresolved in the canonical review;
        // they can never become committed ledger postings.
        if if bundled {
            self.currency.trim().is_empty()
                || self.currency.len() > 1024
                || self.currency.chars().any(char::is_control)
        } else {
            !matches!(self.currency.as_str(), "CNY" | "HKD" | "USD")
        } {
            return Err("unsupported statement currency".into());
        }
        for field in [
            &self.payee,
            &self.item,
            &self.payment_method,
            &self.reference,
            &self.provider_type,
        ]
        .into_iter()
        .flatten()
        {
            if field.trim().is_empty()
                || field.len() > if bundled { 16 * 1024 } else { 1024 }
                || field
                    .chars()
                    .any(|c| c.is_control() && !(bundled && c == '\t'))
            {
                return Err("invalid statement row text".into());
            }
        }
        if bundled && self.description.is_none() {
            return Err("canonical import requires its exact description".into());
        }
        if self.description.as_ref().is_some_and(|description| {
            description.trim().is_empty()
                || description.len() > if bundled { 64 * 1024 } else { 4096 }
                || description
                    .chars()
                    .any(|c| c.is_control() && !(bundled && c == '\t'))
        }) {
            return Err("invalid statement description".into());
        }
        if self.category_hint.as_deref().is_some_and(|hint| {
            !(bundled && matches!(hint, "interest" | "dividend"))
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
            return Err("unknown category hint".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportIssue {
    pub line: usize,
    pub code: ImportIssueCode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportReport {
    pub rows: Vec<ImportRow>,
    pub issues: Vec<ImportIssue>,
    pub candidate_count: usize,
    /// Actual canonical statement source. Only the app-owned parser may
    /// identify a canonical source; all other parsers have their own namespace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ImportSource>,
}

impl ImportReport {
    pub fn parse(json: &str) -> Result<Self, String> {
        Self::parse_for(json, false)
    }

    pub fn parse_for(json: &str, bundled: bool) -> Result<Self, String> {
        let max = if bundled {
            BUNDLED_IMPORT_REPORT_BYTES
        } else {
            MAX_IMPORT_REPORT_BYTES
        };
        if json.len() > max {
            return Err("statement report over byte limit".into());
        }
        let report: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        report.check_for(bundled)?;
        Ok(report)
    }

    pub fn check(&self) -> Result<(), String> {
        self.check_for(false)
    }

    pub fn check_for(&self, bundled: bool) -> Result<(), String> {
        let (max_candidates, max_report, max_file) = if bundled {
            (
                BUNDLED_IMPORT_CANDIDATES,
                BUNDLED_IMPORT_REPORT_BYTES,
                BUNDLED_IMPORT_FILE_BYTES,
            )
        } else {
            (
                MAX_IMPORT_CANDIDATES,
                MAX_IMPORT_REPORT_BYTES,
                MAX_IMPORT_FILE_BYTES,
            )
        };
        if self.source.is_some() != bundled
            || self.candidate_count == 0
            || self.candidate_count > max_candidates
            || self.rows.len().checked_add(self.issues.len()) != Some(self.candidate_count)
            || serde_json::to_vec(self).map_err(|e| e.to_string())?.len() > max_report
        {
            return Err("statement report candidate count or size is invalid".into());
        }
        let mut lines = BTreeSet::new();
        for line in self
            .rows
            .iter()
            .map(|r| r.line)
            .chain(self.issues.iter().map(|i| i.line))
        {
            if line == 0 || line > max_file || !lines.insert(line) {
                return Err("statement report repeats or misnumbers a line".into());
            }
        }
        for row in &self.rows {
            row.check_for(bundled)?;
        }
        Ok(())
    }

    /// Physical source evidence: a parser cannot invent line positions outside
    /// the actual picked file (or its declared test sample).
    pub fn check_file(&self, file: &ImportFile) -> Result<(), String> {
        self.check_file_for(file, false)
    }

    pub fn check_file_for(&self, file: &ImportFile, bundled: bool) -> Result<(), String> {
        self.check_for(bundled)?;
        let lines = file.text.lines().count();
        if self
            .rows
            .iter()
            .map(|r| r.line)
            .chain(self.issues.iter().map(|i| i.line))
            .any(|line| line > lines)
        {
            return Err("statement report names a line outside the file".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const GOOD: &str = r#"{"rows":[{"line":2,"date":"2026-12-05","kind":"expense","amount_minor":"-9007199254740993","currency":"CNY","payee":"Lunch","payment_method":"CCB","reference":"id1"}],"issues":[{"line":3,"code":"zero-amount"}],"candidate_count":2}"#;

    #[test]
    fn exact_minor_units_and_source_lines_are_checked() {
        let report = ImportReport::parse(GOOD).unwrap();
        assert_eq!(report.rows[0].amount(), Ok(-9007199254740993));
        assert_eq!(
            report.rows[0].at().unwrap().0.date().to_string(),
            "2026-12-05"
        );
        let spec = ImporterSpec {
            extensions: vec!["csv".into()],
        };
        let file = ImportFile {
            name: "bank.csv".into(),
            text: "header\nrow\nzero".into(),
            source: None,
        };
        file.check(&spec).unwrap();
        report.check_file(&file).unwrap();
        assert!(
            report
                .check_file(&ImportFile {
                    text: "header\nrow".into(),
                    ..file.clone()
                })
                .is_err()
        );
        assert!(
            ImportFile {
                name: "../bank.csv".into(),
                ..file.clone()
            }
            .check(&spec)
            .is_err()
        );
        assert!(
            ImportFile {
                text: "a".repeat(MAX_IMPORT_FILE_BYTES + 1),
                ..file
            }
            .check(&spec)
            .is_err()
        );
    }

    #[test]
    fn rejects_bad_amounts_directions_and_payloads_at_the_wire() {
        for malformed in [
            GOOD.replace("\"-9007199254740993\"", "-9007199254740993"),
            GOOD.replace("-9007199254740993", "9007199254740993"),
            GOOD.replace("-9007199254740993", "-9223372036854775808"),
            GOOD.replace("-9007199254740993", "-001"),
            GOOD.replace("2026-12-05", "2026-02-30"),
            GOOD.replace("2026-12-05", "2026-12-05T12:00:00Z"),
            GOOD.replace("\"line\":3", "\"line\":2"),
            GOOD.replace("\"candidate_count\":2", "\"candidate_count\":1"),
            GOOD.replace("\"reference\":\"id1\"", "\"account\":\"Assets:Bank\""),
        ] {
            assert!(ImportReport::parse(&malformed).is_err(), "{malformed}");
        }
    }

    #[test]
    fn canonical_source_and_expanded_limits_are_reserved_for_the_bundled_parser() {
        let spec = ImporterSpec {
            extensions: vec!["csv".into(), "xlsx".into(), "txt".into()],
        };
        let file = ImportFile {
            name: "bank.xlsx".into(),
            text: "header\nrow\nzero\n".to_owned() + &"x".repeat(MAX_IMPORT_FILE_BYTES),
            source: Some(ImportSource::Wechat),
        };
        file.check_for(&spec, true).unwrap();
        assert!(file.check(&spec).is_err());
        assert!(
            ImportFile {
                text: "row".into(),
                ..file.clone()
            }
            .check(&spec)
            .is_err()
        );

        let mut report = ImportReport::parse(GOOD).unwrap();
        assert!(report.check_for(true).is_err());
        report.source = Some(ImportSource::Wechat);
        report.rows[0].description = Some("原始\t备注".into());
        report.rows[0].provider_type = Some("商户消费".into());
        report.rows[0].currency = "JPY".into();
        report.rows[0].category_hint = Some("interest".into());
        report.check_file_for(&file, true).unwrap();
        assert!(report.check().is_err());
        report.rows[0].description = None;
        assert!(report.check_for(true).is_err());
    }
}
