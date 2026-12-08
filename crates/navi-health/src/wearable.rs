//! Source-neutral daily wearable observations and exact calendar intervals.
//! Transport, vendor response parsing, credentials and scheduling are outside
//! the domain model. Missing incoming fields never erase kept measurements.

use serde::{Deserialize, Serialize};

use crate::meal::Day;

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

/// One day of wearable observations; an omitted value is not a measurement.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WearableDay {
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
    /// Total measured energy expenditure for the day, in kcal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burned_kcal: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_burned_kcal: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resting_burned_kcal: Option<u32>,
}

impl WearableDay {
    /// Prefer a reported total, or add the complete breakdown.
    pub fn total_burned_kcal(&self) -> Option<u32> {
        self.burned_kcal.or_else(|| {
            self.active_burned_kcal?
                .checked_add(self.resting_burned_kcal?)
        })
    }

    /// Merges non-empty fields from `incoming` into `self`, preserving any
    /// previously stored field that `incoming` omitted.
    pub fn merge_from(&mut self, incoming: &WearableDay) {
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
            && self.sleep_score.is_none()
            && self.resting_hr.is_none()
            && self.hrv_ms.is_none()
            && self.hrv_status.is_none()
            && self.body_battery_high.is_none()
            && self.steps.is_none()
            && self.stress_avg.is_none()
            && self.burned_kcal.is_none()
            && self.active_burned_kcal.is_none()
            && self.resting_burned_kcal.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

        let chunks = span("2026-09-01", "2026-11-15").split_newest_first(30);
        assert_eq!(
            chunks,
            [
                span("2026-10-17", "2026-11-15"),
                span("2026-09-17", "2026-10-16"),
                span("2026-09-01", "2026-09-16"),
            ]
        );
        assert!(chunks.iter().all(|c| c.len_days() <= 30));
        assert_eq!(merge_spans(chunks), [span("2026-09-01", "2026-11-15")]);
    }

    #[test]
    fn merge_from_updates_present_fields_without_erasing_existing_history() {
        let mut kept = WearableDay {
            day: "2026-10-10".into(),
            sleep_seconds: Some(26000),
            hrv_ms: Some(72),
            hrv_status: Some("BALANCED".into()),
            steps: Some(8000),
            ..WearableDay::default()
        };
        let incoming = WearableDay {
            day: "2026-10-10".into(),
            steps: Some(9500),
            burned_kcal: Some(2200),
            ..WearableDay::default()
        };
        kept.merge_from(&incoming);
        assert_eq!(kept.sleep_seconds, Some(26000));
        assert_eq!(kept.hrv_ms, Some(72));
        assert_eq!(kept.hrv_status.as_deref(), Some("BALANCED"));
        assert_eq!(kept.steps, Some(9500));
        assert_eq!(kept.burned_kcal, Some(2200));
    }
}
