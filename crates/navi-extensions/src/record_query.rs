//! Bounded projections of the owner's native records. The query reads
//! confirmed rows (and explicitly declared drafts), not private app tables.

use std::{cmp::Ordering, collections::BTreeSet};

use jiff::{
    Span,
    civil::{Date, Time},
};
use serde::{Deserialize, Serialize};

use crate::{
    EventValue, GarminDayInput, Page, RecordKind,
    io::{civil, exact_integer, required_nullable},
    valid_extension_id,
};

/// Exact native record categories that a package asks permission to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RecordType {
    Transaction,
    Meal,
    Weight,
    Garmin,
    Event,
    Draft,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordReadSpec {
    /// Inclusive civil-day window ending today.
    pub days: u16,
    pub kinds: Vec<RecordType>,
}

impl RecordReadSpec {
    pub fn check(&self) -> Result<(), String> {
        if !(1..=3660).contains(&self.days) || !valid_kinds(&self.kinds) {
            return Err("records require 1–3660 inclusive days and unique kinds".into());
        }
        Ok(())
    }
}

/// A native record identity, including its effective civil date.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordRef {
    pub kind: RecordType,
    pub id: String,
    pub day: String,
}

impl RecordRef {
    pub fn check(&self) -> Result<(), String> {
        let id_ok = match self.kind {
            RecordType::Weight | RecordType::Garmin => self.id == self.day,
            RecordType::Event => {
                self.id.len() == 32
                    && self
                        .id
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            }
            _ => identity(&self.id),
        };
        if !id_ok || civil(&self.day).is_none() {
            return Err("invalid native record identity or civil day".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RecordAction {
    Open,
    Edit,
    Delete,
    Review,
}

impl RecordType {
    /// A kind's possible native actions; the app rechecks their current
    /// availability for the exact record before dispatching an owner tap.
    pub fn allows_action(self, action: RecordAction) -> bool {
        use RecordAction::{Delete, Edit, Open, Review};
        match self {
            Self::Transaction | Self::Meal | Self::Weight => matches!(action, Open | Edit | Delete),
            Self::Garmin => matches!(action, Open),
            Self::Event => matches!(action, Open | Delete),
            Self::Draft => matches!(action, Review),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordPosting {
    pub account: String,
    pub currency: String,
    pub minor: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordOrigin {
    pub kind: String,
    #[serde(deserialize_with = "required_nullable")]
    pub detail: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum RecordSummary {
    Transaction {
        postings: Vec<RecordPosting>,
        /// Full count of own postings before taking the first eight.
        posting_count: u32,
        source: RecordOrigin,
    },
    Meal {
        slot: String,
        kcal: f64,
        food_count: u32,
        source: RecordOrigin,
    },
    Weight {
        kg: f64,
    },
    Garmin {
        summary: GarminDayInput,
    },
    Event {
        owner: String,
        kind: RecordKind,
        value: EventValue,
    },
    Draft {
        status: String,
        record_count: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordRow {
    pub record: RecordRef,
    #[serde(deserialize_with = "required_nullable")]
    pub time: Option<String>,
    pub title: String,
    pub summary: RecordSummary,
    pub actions: Vec<RecordAction>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordsResult {
    pub from: String,
    pub to: String,
    pub kinds: Vec<RecordType>,
    pub page: Page<RecordRow>,
}

pub(crate) fn valid_kinds(kinds: &[RecordType]) -> bool {
    !kinds.is_empty()
        && kinds.len() <= 6
        && kinds
            .iter()
            .enumerate()
            .all(|(i, kind)| !kinds[..i].contains(kind))
}

fn identity(id: &str) -> bool {
    !id.is_empty() && id.len() <= 180 && !id.chars().any(char::is_control)
}

pub(crate) fn exact_time(value: &str) -> bool {
    value.len() == 8
        && value
            .parse::<Time>()
            .is_ok_and(|time| time.to_string() == value)
}

fn bounded_text(value: &str, max: usize) -> bool {
    value.chars().count() <= max && !value.chars().any(char::is_control)
}

fn provenance(value: Option<&str>) -> bool {
    value
        .is_none_or(|v| !v.trim().is_empty() && v.len() <= 2048 && !v.chars().any(char::is_control))
}

/// Canonical own account identity. Category and equity postings are not
/// part of this projection; the native domain determines the rows.
fn own_account(value: &str, currency: &str) -> bool {
    if !identity(value) {
        return false;
    }
    let Some((prefix, name)) = value.split_once(':') else {
        return false;
    };
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= 40
        && !name.chars().any(|c| matches!(c, ':' | '：'))
        && match currency {
            "CNY" => matches!(prefix, "资产" | "负债"),
            "HKD" => matches!(prefix, "资产/HKD" | "负债/HKD"),
            "USD" => matches!(prefix, "资产/USD" | "负债/USD"),
            _ => false,
        }
}

impl RecordOrigin {
    fn check(&self, meal: bool) -> bool {
        let detail = self.detail.as_deref();
        let version = self.version.as_deref();
        if !provenance(detail) || !provenance(version) {
            return false;
        }
        let valid = match self.kind.as_str() {
            "manual" | "balance-check" | "unknown" => detail.is_none() && version.is_none(),
            // Some historical provider strings cannot be projected safely;
            // keep the source kind, but leave its detail explicitly unknown.
            "statement" => version.is_none(),
            "investment" => detail.is_some_and(identity) && version.is_none(),
            // Legacy estimates may not have both pieces of provenance.
            "recognition" => true,
            "extension" => {
                detail.is_some_and(valid_extension_id)
                    && version.is_some_and(|v| {
                        !v.is_empty()
                            && v.len() <= 40
                            && v.bytes().all(|b| {
                                b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+')
                            })
                    })
            }
            _ => false,
        };
        valid && (!meal || matches!(self.kind.as_str(), "manual" | "recognition" | "extension"))
    }
}

impl RecordSummary {
    fn check(&self, record: &RecordRef) -> bool {
        match (self, record.kind) {
            (
                Self::Transaction {
                    postings,
                    posting_count,
                    source,
                },
                RecordType::Transaction,
            ) => {
                postings.len() == (*posting_count).min(8) as usize
                    && postings.iter().all(|p| {
                        own_account(&p.account, &p.currency)
                            && exact_integer(&p.minor)
                            && p.minor != "0"
                    })
                    && source.check(false)
            }
            (
                Self::Meal {
                    slot,
                    kcal,
                    food_count,
                    source,
                },
                RecordType::Meal,
            ) => {
                matches!(slot.as_str(), "breakfast" | "lunch" | "dinner" | "snack")
                    && kcal.is_finite()
                    && (0.0..=1_000_000_000.0).contains(kcal)
                    && (1..=30).contains(food_count)
                    && source.check(true)
            }
            (Self::Weight { kg }, RecordType::Weight) => crate::health::weight(*kg),
            (Self::Garmin { summary }, RecordType::Garmin) => {
                summary.day == record.day && summary.valid_fields()
            }
            (Self::Event { owner, kind, value }, RecordType::Event) => {
                valid_extension_id(owner) && kind.check().is_ok() && kind.value.accepts(*value)
            }
            (
                Self::Draft {
                    status,
                    record_count,
                },
                RecordType::Draft,
            ) => {
                matches!(
                    status.as_str(),
                    "editing" | "analyzing" | "ready" | "failed"
                ) && *record_count <= 10
            }
            _ => false,
        }
    }
}

impl RecordRow {
    pub fn check(&self) -> Result<(), String> {
        self.record.check()?;
        if !self.time.as_deref().is_none_or(exact_time)
            || (self.record.kind == RecordType::Garmin && self.time.is_some())
            || !bounded_text(&self.title, 160)
            || !self.summary.check(&self.record)
            || !self.actions.iter().enumerate().all(|(i, action)| {
                self.record.kind.allows_action(*action) && !self.actions[..i].contains(action)
            })
        {
            return Err("invalid native record summary or actions".into());
        }
        Ok(())
    }
}

pub(crate) fn checked_interval(from: &str, to: &str) -> Option<(Date, Date)> {
    let (from, to) = civil(from).zip(civil(to))?;
    (from <= to
        && !from
            .checked_add(Span::new().days(365))
            .is_ok_and(|cap| to > cap))
    .then_some((from, to))
}

fn compare_rows(left: &RecordRow, left_day: Date, right: &RecordRow, right_day: Date) -> Ordering {
    right_day
        .cmp(&left_day)
        .then_with(|| right.time.cmp(&left.time))
        .then_with(|| left.record.kind.cmp(&right.record.kind))
        .then_with(|| left.record.id.cmp(&right.record.id))
}

impl RecordsResult {
    pub fn check(&self) -> Result<(), String> {
        let (from, to) = checked_interval(&self.from, &self.to)
            .ok_or("invalid record query response interval")?;
        if !valid_kinds(&self.kinds) {
            return Err("invalid record query response kinds".into());
        }
        self.page.check()?;
        let mut identities = BTreeSet::new();
        let mut prior = None;
        for row in &self.page.items {
            row.check()?;
            let day = civil(&row.record.day).ok_or("invalid record day")?;
            if !(from..=to).contains(&day)
                || !self.kinds.contains(&row.record.kind)
                || !identities.insert((row.record.kind, &row.record.id))
                || prior.is_some_and(|(previous, previous_day)| {
                    compare_rows(previous, previous_day, row, day) == Ordering::Greater
                })
            {
                return Err("record response violates its date, kind, identity or order".into());
            }
            prior = Some((row, day));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn row(
        kind: &str,
        id: &str,
        day: &str,
        time: Value,
        summary: Value,
        actions: &[&str],
    ) -> Value {
        json!({
            "record":{"kind":kind,"id":id,"day":day},
            "time":time,"title":"示例","summary":summary,"actions":actions
        })
    }

    fn transaction() -> Value {
        row(
            "transaction",
            "txn-1",
            "2026-12-06",
            json!("18:01:02"),
            json!({
                "type":"transaction","posting_count":2,"postings":[
                    {"account":"资产:银行卡","currency":"CNY","minor":"-9007199254740993"},
                    {"account":"负债/USD:信用卡","currency":"USD","minor":"100"}
                ],"source":{"kind":"statement","detail":"custom-provider","version":null}
            }),
            &["open", "edit", "delete"],
        )
    }

    fn meal() -> Value {
        row(
            "meal",
            "meal-1",
            "2026-12-06",
            json!("12:00:00"),
            json!({
                "type":"meal","slot":"lunch","kcal":321.5,"food_count":2,
                "source":{"kind":"recognition","detail":"model","version":null}
            }),
            &["open", "delete"],
        )
    }

    fn weight() -> Value {
        row(
            "weight",
            "2026-12-05",
            "2026-12-05",
            json!("07:00:00"),
            json!({"type":"weight","kg":71.2}),
            &["open", "edit"],
        )
    }

    fn garmin() -> Value {
        row(
            "garmin",
            "2026-12-05",
            "2026-12-05",
            json!(null),
            json!({
                "type":"garmin","summary":{"day":"2026-12-05"}
            }),
            &["open"],
        )
    }

    fn event() -> Value {
        row(
            "event",
            "1234567890abcdef1234567890abcdef",
            "2026-12-04",
            json!("01:02:03"),
            json!({
                "type":"event","owner":"other-extension",
                "kind":{"id":"water","name":"Water","value":{"type":"quantity","unit":"ml","step":250}},
                "value":{"type":"quantity","value":500}
            }),
            &["open", "delete"],
        )
    }

    fn draft() -> Value {
        row(
            "draft",
            "draft-1",
            "2026-12-04",
            json!(null),
            json!({
                "type":"draft","status":"editing","record_count":0
            }),
            &["review"],
        )
    }

    fn valid(value: Value) -> bool {
        serde_json::from_value::<RecordRow>(value).is_ok_and(|row| row.check().is_ok())
    }

    #[test]
    fn validates_all_native_record_shapes_and_explicit_nullable_fields() {
        for row in [transaction(), meal(), weight(), garmin(), event(), draft()] {
            assert!(valid(row.clone()), "{row}");
            let mut missing = row;
            missing.as_object_mut().unwrap().remove("time");
            assert!(!valid(missing));
        }
        for (path, bad) in [
            ("/time", json!("18:1:02")),
            ("/time", json!("18:01:02.1")),
            ("/record/day", json!("2026-12-32")),
            ("/record/id", json!("x".repeat(181))),
            ("/record/id", json!("line\nbreak")),
            ("/title", json!("字".repeat(161))),
            ("/summary/posting_count", json!(1)),
            ("/summary/posting_count", json!(3)),
            ("/summary/postings/0/minor", json!("0")),
            ("/summary/postings/0/minor", json!("010")),
            ("/summary/postings/0/minor", json!(10)),
            ("/summary/postings/0/account", json!("支出:餐饮")),
            ("/summary/postings/1/currency", json!("CNY")),
            ("/summary/source/version", json!("v1")),
            ("/actions", json!(["open", "open"])),
            ("/actions", json!(["review"])),
        ] {
            let mut row = transaction();
            *row.pointer_mut(path).unwrap() = bad;
            assert!(!valid(row), "{path}");
        }
        let mut row = transaction();
        row["summary"]["postings"] = json!([]);
        row["summary"]["posting_count"] = json!(0);
        assert!(
            valid(row.clone()),
            "ledger rows without own postings remain valid"
        );
        let one = json!({"account":"资产:银行卡","currency":"CNY","minor":"10"});
        row["summary"]["postings"] = json!(vec![one.clone(); 8]);
        row["summary"]["posting_count"] = json!(15);
        assert!(valid(row.clone()));
        row["summary"]["postings"] = json!(vec![one; 9]);
        assert!(!valid(row));

        let mut row = transaction();
        row["summary"]["source"]["detail"] = json!(null);
        assert!(valid(row.clone()));
        row["summary"]["source"]["detail"] = json!("x".repeat(2048));
        assert!(valid(row.clone()));
        row["summary"]["source"]["detail"] = json!("x".repeat(2049));
        assert!(!valid(row));
        let mut row = meal();
        row["summary"]["source"] =
            json!({"kind":"extension","detail":"health-overview","version":"2.1"});
        assert!(valid(row.clone()));
        row["summary"]["source"]["version"] = json!(null);
        assert!(!valid(row));
        let mut row = meal();
        row["summary"]["food_count"] = json!(31);
        assert!(!valid(row));
        let mut row = meal();
        row["summary"]["source"] = json!({"kind":"statement","detail":"ccb","version":null});
        assert!(!valid(row));
        let mut row: RecordRow = serde_json::from_value(meal()).unwrap();
        let RecordSummary::Meal { kcal, .. } = &mut row.summary else {
            panic!()
        };
        *kcal = f64::NAN;
        assert!(row.check().is_err());

        let mut row = weight();
        row["record"]["id"] = json!("weight-id");
        assert!(!valid(row));
        let mut row = weight();
        row["summary"]["kg"] = json!(19.5);
        assert!(!valid(row));
        let mut row = garmin();
        row["time"] = json!("01:00:00");
        assert!(!valid(row));
        let mut row = garmin();
        row["summary"]["summary"]["sleep_seconds"] = json!(0);
        assert!(!valid(row));
        let mut row = event();
        row["record"]["id"] = json!("1234567890ABCDEF1234567890abcdef");
        assert!(!valid(row));
        let mut row = event();
        row["summary"]["value"]["value"] = json!(499);
        assert!(!valid(row));
        let mut row = draft();
        row["summary"]["record_count"] = json!(11);
        assert!(!valid(row));
        let mut row = draft();
        row["actions"] = json!(["open"]);
        assert!(!valid(row));

        let mut row = transaction();
        row["summary"]["source"]
            .as_object_mut()
            .unwrap()
            .remove("version");
        assert!(!valid(row), "explicit nullable origin version is required");
        let mut row = meal();
        row["record"]["kind"] = json!("weight");
        row["record"]["id"] = row["record"]["day"].clone();
        assert!(!valid(row), "summary must match native identity kind");
    }

    #[test]
    fn page_requires_exact_bounds_declared_kinds_unique_rows_and_native_order() {
        let rows = vec![transaction(), meal(), weight(), garmin(), event(), draft()];
        let result = json!({
            "from":"2026-12-04","to":"2026-12-06",
            "kinds":["transaction","meal","weight","garmin","event","draft"],
            "page":{"offset":0,"limit":16,"total":6,"items":rows}
        });
        let valid = |value: Value| {
            serde_json::from_value::<RecordsResult>(value).is_ok_and(|r| r.check().is_ok())
        };
        assert!(valid(result.clone()));
        let mut changed = result.clone();
        changed["page"]["items"].as_array_mut().unwrap().swap(0, 1);
        assert!(!valid(changed), "time descending");
        let mut changed = result.clone();
        changed["page"]["items"].as_array_mut().unwrap().swap(2, 3);
        assert!(!valid(changed), "null time last");
        let mut changed = result.clone();
        changed["page"]["items"].as_array_mut().unwrap().swap(3, 4);
        assert!(!valid(changed), "day descending");
        let mut changed = result.clone();
        changed["page"]["items"][1] = changed["page"]["items"][0].clone();
        assert!(!valid(changed), "duplicate native identity");
        let mut changed = result.clone();
        changed["kinds"] = json!(["transaction"]);
        assert!(!valid(changed), "undeclared kind in response");
        let mut changed = result.clone();
        changed["from"] = json!("2026-12-05");
        assert!(!valid(changed), "out-of-range response row");
        let mut changed = result.clone();
        changed["page"]["total"] = json!(7);
        assert!(!valid(changed), "incomplete page");
        let mut changed = result;
        changed["page"]["items"][1]["time"] = json!("18:01:02");
        assert!(valid(changed.clone()), "ties use declared kind order");
        changed["page"]["items"].as_array_mut().unwrap().swap(0, 1);
        assert!(!valid(changed), "ties do not reorder record kinds");
    }

    #[test]
    fn record_read_spec_has_exact_bounded_unique_kind_selection() {
        for days in [1, 3660] {
            assert!(
                RecordReadSpec {
                    days,
                    kinds: vec![RecordType::Transaction, RecordType::Event]
                }
                .check()
                .is_ok()
            );
        }
        for days in [0, 3661] {
            assert!(
                RecordReadSpec {
                    days,
                    kinds: vec![RecordType::Draft]
                }
                .check()
                .is_err()
            );
        }
        assert!(
            RecordReadSpec {
                days: 1,
                kinds: vec![]
            }
            .check()
            .is_err()
        );
        assert!(
            RecordReadSpec {
                days: 1,
                kinds: vec![RecordType::Meal, RecordType::Meal]
            }
            .check()
            .is_err()
        );
    }
}
