//! Garmin Connect Personal API: the requests a host makes and how their
//! answers become one summary per day. No I/O: hosts send the requests
//! with their own transport and hand the bodies back.
//!
//! A self-serve personal key is exchanged for a bearer token
//! (`POST …/personal-api-key/token`, `Authorization: ApiKey <key>`, a
//! plain-text JWT valid for 24 hours, no refresh token). A key belongs to
//! one region: an account on garmin.cn gets 404 "does not exist" from the
//! global host, so hosts try [`Region::Global`] then [`Region::China`].
//! Read-only; values Garmin reports as negative mean "not measured".

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::meal::Day;

/// Where a personal key lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Region {
    Global,
    China,
}

impl Region {
    /// Both regions, in the order to try a new key.
    pub const ALL: [Region; 2] = [Region::Global, Region::China];

    pub fn host(self) -> &'static str {
        match self {
            Region::Global => "https://personal.connectapi.garmin.com",
            Region::China => "https://personal.connectapi.garmin.cn",
        }
    }

    /// The token endpoint of this region.
    pub fn token_url(self) -> String {
        format!(
            "{}/personalapitoken-service/personal-api/personal-api-key/token",
            self.host()
        )
    }
}

/// The `Authorization` header that exchanges `key` for a token.
pub fn token_authorization(key: &str) -> String {
    format!("ApiKey {}", key.trim())
}

/// The `Authorization` header of a data request.
pub fn bearer(token: &str) -> String {
    format!("Bearer {}", token.trim())
}

/// The token in a 200 answer of the token endpoint: the body itself.
pub fn read_token(body: &str) -> Option<String> {
    let token = body.trim().trim_matches('"');
    (token.split('.').count() == 3 && !token.contains(char::is_whitespace))
        .then(|| token.to_owned())
}

/// The most days asked for at once; longer spans are split.
pub const MAX_SPAN_DAYS: usize = 30;

/// An inclusive calendar date range (`from <= to`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DateSpan {
    pub from: Day,
    pub to: Day,
}

impl DateSpan {
    /// Returns `None` if `from > to`.
    pub fn new(from: Day, to: Day) -> Option<Self> {
        (from <= to).then_some(Self { from, to })
    }

    /// Inclusive number of calendar days in this span.
    pub fn len_days(self) -> usize {
        self.to.days_since(self.from).max(0) as usize + 1
    }

    pub fn contains(self, day: Day) -> bool {
        day >= self.from && day <= self.to
    }

    /// Sub-spans inside `self` not covered by any span in `covered`, oldest first.
    pub fn uncovered(self, covered: &[DateSpan]) -> Vec<DateSpan> {
        let merged = merge_spans(covered.iter().copied());
        let mut cursor = self.from;
        let mut gaps = Vec::new();
        for part in merged {
            if part.to < cursor {
                continue;
            }
            if part.from > self.to {
                break;
            }
            if part.from > cursor {
                gaps.push(DateSpan {
                    from: cursor,
                    to: part.from.plus_days(-1),
                });
            }
            if part.to >= self.to {
                return gaps;
            }
            let next = part.to.plus_days(1);
            if next <= cursor {
                return gaps;
            }
            cursor = next;
        }
        gaps.push(DateSpan {
            from: cursor,
            to: self.to,
        });
        gaps
    }

    /// Splits `self` into contiguous chunks of at most `max_days` inclusive days,
    /// ordered newest chunk first so interactive views populate recent dates first.
    pub fn split_newest_first(self, max_days: usize) -> Vec<DateSpan> {
        let step = max_days.max(1).min(i32::MAX as usize) as i32;
        let mut chunks = Vec::new();
        let mut end = self.to;
        loop {
            let start = end.plus_days(1 - step).max(self.from);
            chunks.push(DateSpan {
                from: start,
                to: end,
            });
            if start <= self.from {
                break;
            }
            let prev = start.plus_days(-1);
            if prev >= end {
                break;
            }
            end = prev;
        }
        chunks
    }
}

/// Normalizes spans into sorted, disjoint, non-adjacent ranges.
pub fn merge_spans(spans: impl IntoIterator<Item = DateSpan>) -> Vec<DateSpan> {
    let mut list: Vec<DateSpan> = spans.into_iter().filter(|s| s.from <= s.to).collect();
    list.sort_unstable();
    let mut merged: Vec<DateSpan> = Vec::with_capacity(list.len());
    for span in list {
        if let Some(last) = merged.last_mut()
            && span.from <= last.to.plus_days(1)
        {
            if span.to > last.to {
                last.to = span.to;
            }
            continue;
        }
        merged.push(span);
    }
    merged
}

/// The data requests for the days `start..=end` (`YYYY-MM-DD`).
pub fn day_requests(region: Region, start: &str, end: &str) -> [(Feed, String); 3] {
    let host = region.host();
    [
        (
            Feed::Daily,
            format!("{host}/usersummary-service/v2/dailysummaries?startDate={start}&endDate={end}"),
        ),
        (
            Feed::Sleep,
            format!(
                "{host}/sleep-service/sleep/dailySleepSummariesByDate?startDate={start}&endDate={end}"
            ),
        ),
        (
            Feed::Hrv,
            format!("{host}/hrv-service/hrv/daily/{start}/{end}"),
        ),
    ]
}

/// Which answer a body is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feed {
    Daily,
    Sleep,
    Hrv,
}

/// What Garmin measured on one day; `None` where it measured nothing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GarminDay {
    /// `YYYY-MM-DD`, the day the watch reported it for (sleep: the night
    /// ending that morning).
    pub day: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sleep_seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sleep_score: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resting_hr: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hrv_ms: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hrv_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_battery_high: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stress_avg: Option<u8>,
    /// Total energy expenditure reported by Garmin for the day, in kcal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burned_kcal: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_burned_kcal: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resting_burned_kcal: Option<u32>,
}

impl GarminDay {
    /// Prefer Garmin's reported total, or add the complete breakdown.
    pub fn total_burned_kcal(&self) -> Option<u32> {
        self.burned_kcal.or_else(|| {
            self.active_burned_kcal?
                .checked_add(self.resting_burned_kcal?)
        })
    }

    /// Merges non-empty fields from `incoming` into `self`, preserving any
    /// previously stored field that `incoming` omitted.
    pub fn merge_from(&mut self, incoming: &GarminDay) {
        if self.day.is_empty() && !incoming.day.is_empty() {
            self.day = incoming.day.clone();
        }
        if incoming.sleep_seconds.is_some() {
            self.sleep_seconds = incoming.sleep_seconds;
        }
        if incoming.sleep_score.is_some() {
            self.sleep_score = incoming.sleep_score;
        }
        if incoming.resting_hr.is_some() {
            self.resting_hr = incoming.resting_hr;
        }
        if incoming.hrv_ms.is_some() {
            self.hrv_ms = incoming.hrv_ms;
        }
        if incoming.hrv_status.is_some() {
            self.hrv_status = incoming.hrv_status.clone();
        }
        if incoming.body_battery_high.is_some() {
            self.body_battery_high = incoming.body_battery_high;
        }
        if incoming.steps.is_some() {
            self.steps = incoming.steps;
        }
        if incoming.stress_avg.is_some() {
            self.stress_avg = incoming.stress_avg;
        }
        if incoming.burned_kcal.is_some() {
            self.burned_kcal = incoming.burned_kcal;
        }
        if incoming.active_burned_kcal.is_some() {
            self.active_burned_kcal = incoming.active_burned_kcal;
        }
        if incoming.resting_burned_kcal.is_some() {
            self.resting_burned_kcal = incoming.resting_burned_kcal;
        }
    }

    /// Whether anything was measured.
    pub fn is_empty(&self) -> bool {
        self.sleep_seconds.is_none()
            && self.resting_hr.is_none()
            && self.hrv_ms.is_none()
            && self.body_battery_high.is_none()
            && self.steps.is_none()
            && self.stress_avg.is_none()
            && self.burned_kcal.is_none()
            && self.active_burned_kcal.is_none()
            && self.resting_burned_kcal.is_none()
    }
}

/// Why an answer could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GarminError {
    #[error("the answer is not JSON")]
    NotJson,
    #[error("the answer has no list of days")]
    Shape,
}

/// Adds what `body` (an answer of `feed`) says to `days`, by day.
pub fn merge(
    days: &mut BTreeMap<String, GarminDay>,
    feed: Feed,
    body: &str,
) -> Result<(), GarminError> {
    let value: Value = serde_json::from_str(body).map_err(|_| GarminError::NotJson)?;
    let rows = match feed {
        Feed::Daily => value.get("data"),
        Feed::Sleep => Some(&value),
        Feed::Hrv => value.get("hrvSummaries"),
    }
    .and_then(Value::as_array)
    .ok_or(GarminError::Shape)?;
    for row in rows {
        let Some(date) = row.get("calendarDate").and_then(Value::as_str) else {
            continue;
        };
        if !is_date(date) {
            continue;
        }
        let day = days.entry(date.to_owned()).or_insert_with(|| GarminDay {
            day: date.to_owned(),
            ..GarminDay::default()
        });
        match feed {
            Feed::Daily => {
                day.resting_hr = measured(row, &["heartRate", "restingValue"]);
                day.body_battery_high = measured(row, &["bodyBattery", "maxValue"]);
                day.steps = measured(row, &["movement", "steps", "value"]);
                day.stress_avg = measured(row, &["stress", "avgLevel"]);
                day.burned_kcal = measured(row, &["calories", "burnedTotal"]);
                day.active_burned_kcal = measured(row, &["calories", "burnedActive"]);
                day.resting_burned_kcal = measured(row, &["calories", "burnedResting"]);
            }
            Feed::Sleep => {
                day.sleep_seconds = measured::<u32>(row, &["sleepTimeSeconds"]).filter(|s| *s > 0);
                day.sleep_score = measured(row, &["sleepScores", "overall", "value"]);
            }
            Feed::Hrv => {
                day.hrv_ms = measured(row, &["lastNightAvg"]);
                day.hrv_status = row
                    .get("status")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
            }
        }
    }
    Ok(())
}

/// The number at `path`, if it is a non-negative whole number in range.
fn measured<T: TryFrom<u64>>(row: &Value, path: &[&str]) -> Option<T> {
    let mut at = row;
    for key in path {
        at = at.get(key)?;
    }
    let number = at.as_f64()?;
    if !number.is_finite() || number < 0.0 {
        return None;
    }
    T::try_from(number.round() as u64).ok()
}

fn is_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAILY: &str = r#"{"data":[
        {"calendarDate":"2026-11-12","heartRate":{"restingValue":44,"minValue":43},
         "bodyBattery":{"maxValue":76,"latestValue":30},"stress":{"avgLevel":25},
         "movement":{"steps":{"value":8614,"goal":8700}}},
        {"calendarDate":"2026-11-13","heartRate":{"restingValue":-1},
         "bodyBattery":{},"stress":{"avgLevel":-2},"movement":{"steps":{"value":13794}}},
        {"calendarDate":"not-a-day","heartRate":{"restingValue":50}}
    ]}"#;
    const SLEEP: &str = r#"[
        {"calendarDate":"2026-11-13","sleepTimeSeconds":27120,
         "sleepScores":{"overall":{"value":89,"qualifierKey":"GOOD"}}},
        {"calendarDate":"2026-11-11","sleepTimeSeconds":0}
    ]"#;
    const HRV: &str = r#"{"hrvSummaries":[
        {"calendarDate":"2026-11-13","lastNightAvg":75,"weeklyAvg":71,"status":"LOW"}
    ],"userProfilePk":1}"#;

    #[test]
    fn answers_merge_into_one_summary_per_day() {
        let mut days = BTreeMap::new();
        merge(&mut days, Feed::Daily, DAILY).unwrap();
        merge(&mut days, Feed::Sleep, SLEEP).unwrap();
        merge(&mut days, Feed::Hrv, HRV).unwrap();
        assert_eq!(
            days.keys().collect::<Vec<_>>(),
            ["2026-11-11", "2026-11-12", "2026-11-13"]
        );
        let today = &days["2026-11-13"];
        assert_eq!(today.sleep_seconds, Some(27120));
        assert_eq!(today.sleep_score, Some(89));
        assert_eq!(today.hrv_ms, Some(75));
        assert_eq!(today.hrv_status.as_deref(), Some("LOW"));
        assert_eq!(today.steps, Some(13794));
        // Negative values are "not measured", missing ones too.
        assert_eq!(today.resting_hr, None);
        assert_eq!(today.stress_avg, None);
        assert_eq!(today.body_battery_high, None);
        let before = &days["2026-11-12"];
        assert_eq!(
            (
                before.resting_hr,
                before.body_battery_high,
                before.stress_avg
            ),
            (Some(44), Some(76), Some(25))
        );
        // A night with no sleep recorded is not zero hours.
        assert!(days["2026-11-11"].is_empty());
    }

    #[test]
    fn unreadable_answers_are_errors_not_empty_days() {
        let mut days = BTreeMap::new();
        assert_eq!(
            merge(&mut days, Feed::Daily, "<html>"),
            Err(GarminError::NotJson)
        );
        assert_eq!(merge(&mut days, Feed::Hrv, "{}"), Err(GarminError::Shape));
        assert!(days.is_empty());
    }

    #[test]
    fn daily_calories_distinguish_reported_totals_breakdowns_and_missing_data() {
        let mut days = BTreeMap::new();
        merge(
            &mut days,
            Feed::Daily,
            r#"{"data":[
                {"calendarDate":"2026-11-10","calories":{"burnedTotal":2100,"burnedActive":500,"burnedResting":1601}},
                {"calendarDate":"2026-11-11","calories":{"burnedTotal":null,"burnedActive":0,"burnedResting":1600}},
                {"calendarDate":"2026-11-12","calories":{"burnedTotal":-1,"burnedActive":400,"burnedResting":-1}},
                {"calendarDate":"2026-11-13","calories":{"burnedTotal":0,"burnedActive":-1,"burnedResting":null}},
                {"calendarDate":"2026-11-14","calories":{"consumedValue":1700}},
                {"calendarDate":"2026-11-15","calories":null},
                {"calendarDate":"2026-11-16","calories":{"burnedActive":4294967295,"burnedResting":1}}
            ]}"#,
        )
        .unwrap();
        let reported = &days["2026-11-10"];
        assert_eq!(reported.total_burned_kcal(), Some(2100));
        assert_eq!(reported.active_burned_kcal, Some(500));
        assert_eq!(reported.resting_burned_kcal, Some(1601));

        let calculated = &days["2026-11-11"];
        assert_eq!(calculated.burned_kcal, None);
        assert_eq!(calculated.total_burned_kcal(), Some(1600));
        assert_eq!(calculated.active_burned_kcal, Some(0));
        assert!(!calculated.is_empty());

        let partial = &days["2026-11-12"];
        assert_eq!(partial.total_burned_kcal(), None);
        assert_eq!(partial.resting_burned_kcal, None);
        assert!(!partial.is_empty());
        assert_eq!(days["2026-11-13"].total_burned_kcal(), Some(0));
        assert!(!days["2026-11-13"].is_empty());
        assert!(days["2026-11-14"].is_empty());
        assert!(days["2026-11-15"].is_empty());
        assert_eq!(days["2026-11-16"].total_burned_kcal(), None);
    }

    #[test]
    fn requests_and_tokens() {
        assert_eq!(
            Region::China.token_url(),
            "https://personal.connectapi.garmin.cn/personalapitoken-service/personal-api/personal-api-key/token"
        );
        assert_eq!(token_authorization(" GCDC-x \n"), "ApiKey GCDC-x");
        assert_eq!(read_token("aaa.bbb.ccc\n").as_deref(), Some("aaa.bbb.ccc"));
        assert_eq!(read_token("{\"error\":1}"), None);
        let requests = day_requests(Region::Global, "2026-11-01", "2026-11-13");
        assert!(
            requests[2]
                .1
                .ends_with("/hrv-service/hrv/daily/2026-11-01/2026-11-13")
        );
        let stored = serde_json::to_string(&GarminDay {
            day: "2026-11-13".into(),
            steps: Some(5),
            ..GarminDay::default()
        })
        .unwrap();
        assert_eq!(stored, r#"{"day":"2026-11-13","steps":5}"#);
        let legacy: GarminDay = serde_json::from_str(&stored).unwrap();
        assert_eq!(legacy.total_burned_kcal(), None);
        assert_eq!(legacy.steps, Some(5));
    }

    fn day(text: &str) -> Day {
        text.parse().unwrap()
    }

    fn span(from: &str, to: &str) -> DateSpan {
        DateSpan::new(day(from), day(to)).unwrap()
    }

    #[test]
    fn date_spans_merge_find_gaps_and_split_newest_first() {
        assert!(DateSpan::new(day("2026-11-10"), day("2026-11-09")).is_none());
        let merged = merge_spans([
            span("2026-10-10", "2026-10-20"),
            span("2026-10-01", "2026-10-09"),
            span("2026-10-15", "2026-10-25"),
            span("2026-11-01", "2026-11-05"),
        ]);
        assert_eq!(
            merged,
            [
                span("2026-10-01", "2026-10-25"),
                span("2026-11-01", "2026-11-05"),
            ]
        );

        let gaps = span("2026-09-20", "2026-11-10").uncovered(&merged);
        assert_eq!(
            gaps,
            [
                span("2026-09-20", "2026-09-30"),
                span("2026-10-26", "2026-10-31"),
                span("2026-11-06", "2026-11-10"),
            ]
        );
        assert!(
            span("2026-10-05", "2026-10-20")
                .uncovered(&merged)
                .is_empty()
        );

        let chunks = span("2026-09-01", "2026-11-15").split_newest_first(MAX_SPAN_DAYS);
        assert_eq!(
            chunks,
            [
                span("2026-10-17", "2026-11-15"),
                span("2026-09-17", "2026-10-16"),
                span("2026-09-01", "2026-09-16"),
            ]
        );
        assert!(chunks.iter().all(|c| c.len_days() <= MAX_SPAN_DAYS));
        assert_eq!(merge_spans(chunks), [span("2026-09-01", "2026-11-15")]);
    }

    #[test]
    fn merge_from_updates_present_fields_without_erasing_existing_history() {
        let mut kept = GarminDay {
            day: "2026-10-10".into(),
            sleep_seconds: Some(26000),
            hrv_ms: Some(72),
            hrv_status: Some("BALANCED".into()),
            steps: Some(8000),
            ..GarminDay::default()
        };
        let incoming = GarminDay {
            day: "2026-10-10".into(),
            steps: Some(9500),
            burned_kcal: Some(2200),
            ..GarminDay::default()
        };
        kept.merge_from(&incoming);
        assert_eq!(kept.sleep_seconds, Some(26000));
        assert_eq!(kept.hrv_ms, Some(72));
        assert_eq!(kept.hrv_status.as_deref(), Some("BALANCED"));
        assert_eq!(kept.steps, Some(9500));
        assert_eq!(kept.burned_kcal, Some(2200));
    }
}
