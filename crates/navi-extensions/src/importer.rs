//! Statement-only wire contract. A parser receives just the file the owner
//! picked, and returns bounded, inert data for the ordinary ledger review.
//! No account IDs, business actions, storage, views or facts are accepted.
use std::collections::BTreeSet;

use jiff::civil::{Date, DateTime};
use serde::{Deserialize, Serialize};

pub const MAX_IMPORT_FILE_BYTES: usize = 256 * 1024;
pub const MAX_IMPORT_REPORT_BYTES: usize = 256 * 1024;
pub const MAX_IMPORT_CANDIDATES: usize = 2000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImporterSpec {
    /// Lowercase filename suffixes without dots. External parsers take text;
    /// native workbook decoding remains a built-in statement reader.
    pub extensions: Vec<String>,
}

impl ImporterSpec {
    pub fn check(&self) -> Result<(), String> {
        if self.extensions.is_empty()
            || self.extensions.len() > 2
            || self.extensions.iter().enumerate().any(|(i, ext)| {
                !matches!(ext.as_str(), "csv" | "txt") || self.extensions[..i].contains(ext)
            })
        {
            return Err("importer needs unique csv or txt suffixes".into());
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
}

impl ImportFile {
    pub fn check(&self, spec: &ImporterSpec) -> Result<(), String> {
        spec.check()?;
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
            || self.text.len() > MAX_IMPORT_FILE_BYTES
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
        self.at()?;
        self.amount()?;
        if !matches!(self.currency.as_str(), "CNY" | "HKD" | "USD") {
            return Err("unsupported statement currency".into());
        }
        for field in [
            &self.payee,
            &self.item,
            &self.payment_method,
            &self.reference,
        ]
        .into_iter()
        .flatten()
        {
            if field.trim().is_empty() || field.len() > 1024 || field.chars().any(char::is_control)
            {
                return Err("invalid statement row text".into());
            }
        }
        if self.category_hint.as_deref().is_some_and(|hint| {
            !matches!(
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
}

impl ImportReport {
    pub fn parse(json: &str) -> Result<Self, String> {
        if json.len() > MAX_IMPORT_REPORT_BYTES {
            return Err("statement report over byte limit".into());
        }
        let report: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        report.check()?;
        Ok(report)
    }

    pub fn check(&self) -> Result<(), String> {
        if self.candidate_count == 0
            || self.candidate_count > MAX_IMPORT_CANDIDATES
            || self.rows.len().checked_add(self.issues.len()) != Some(self.candidate_count)
            || serde_json::to_vec(self).map_err(|e| e.to_string())?.len() > MAX_IMPORT_REPORT_BYTES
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
            if line == 0 || line > MAX_IMPORT_FILE_BYTES || !lines.insert(line) {
                return Err("statement report repeats or misnumbers a line".into());
            }
        }
        for row in &self.rows {
            row.check()?;
        }
        Ok(())
    }

    /// Physical source evidence: a parser cannot invent line positions outside
    /// the actual picked file (or its declared test sample).
    pub fn check_file(&self, file: &ImportFile) -> Result<(), String> {
        self.check()?;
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportSample {
    pub file: ImportFile,
    pub expected: ImportReport,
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

    #[cfg(feature = "runtime")]
    #[test]
    fn ccb_package_checks_independent_sample_then_parses_the_picked_csv() {
        use crate::{Host, Limits, Package, Permission};
        let package = Package::parse(include_bytes!("../examples/ccb-import.nwx")).unwrap();
        let host = Host::start(Limits::default());
        host.activate(package.clone()).wait().unwrap().unwrap();
        let file = ImportFile {
            name: "ccb-statement.csv".into(),
            text: include_str!("../examples/ccb-statement.csv").into(),
        };
        assert!(
            host.parse_statement("ccb", file.clone(), &[])
                .wait()
                .unwrap()
                .is_err()
        );
        let report = host
            .parse_statement("ccb", file, &[Permission::ImportFile])
            .wait()
            .unwrap()
            .unwrap();
        assert_eq!(report.candidate_count, 6);
        assert_eq!(report.rows.len(), 5);
        assert_eq!(
            report.issues,
            vec![ImportIssue {
                line: 7,
                code: ImportIssueCode::IgnoredStatus
            }]
        );
        assert_eq!(
            report.rows.iter().map(|r| r.amount().unwrap()).sum::<i64>(),
            1119672
        );
        assert_eq!(report.rows[0].reference.as_deref(), Some("b1"));
        assert_ne!(
            report,
            package.import_contracts().next().unwrap().1.expected
        );
        let unknown = ImportFile {
            name: "other.csv".into(),
            text: "other,columns\n1,2".into(),
        };
        assert!(
            host.parse_statement("ccb", unknown, &[Permission::ImportFile])
                .wait()
                .unwrap()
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
}
