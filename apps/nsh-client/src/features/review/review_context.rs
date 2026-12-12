//! Exact period identities and contextual Review reading facts for the host.
use crate::{
    features::{
        finance::ledger as finance,
        review::{reading::Segment, review_reading::Fact},
    },
    i18n::{catalog::copy, s},
};
use navi_finance::currency::Currency;
use navi_health::{meal::Day, review::Period};
pub(crate) fn key(period: Period, days: &[Day]) -> String {
    format!(
        "{}-{}",
        if period == Period::Month {
            "month"
        } else {
            "week"
        },
        days.first().map(ToString::to_string).unwrap_or_default()
    )
}

pub(crate) fn name(period: Period, days: &[Day]) -> String {
    let range = match (days.first(), days.last()) {
        (Some(a), Some(b)) => format!("{} – {}", s().long_date(*a), s().long_date(*b)),
        _ => String::new(),
    };
    let kind = match period {
        Period::Month => copy(" (month)", "（月）"),
        _ => copy(" (week)", "（周）"),
    };
    range + kind
}

/// The dates and currency actually selected in Review. A question keeps
/// those dates even after the owner changes tabs or opens a historical span.
#[derive(Clone, Copy)]
pub(crate) struct Context {
    from: Day,
    to: Day,
    before: Option<(Day, Day)>,
    currency: Currency,
}

impl Context {
    pub(crate) fn selected(
        period: Period,
        days: &[Day],
        before: &[Day],
        currency: Currency,
    ) -> Option<Self> {
        let (from, to) = crate::features::review::review_facts::span(days)?;
        Some(Self {
            from,
            to,
            before: crate::features::review::review_facts::comparison_span(period, days, before),
            currency,
        })
    }

    pub(crate) fn lens(self) -> crate::features::assistant::studio::Lens {
        use crate::features::assistant::reports::Span;
        crate::features::assistant::studio::Lens {
            source: "review".into(),
            label: copy("Review", "回顾").into(),
            current: Some(Span {
                from: self.from,
                to: self.to,
            }),
            previous: self.before.map(|(from, to)| Span { from, to }),
            currency: Some(self.currency),
            selection: self.question("").trim().into(),
        }
    }
    pub(crate) fn question(self, question: &str) -> String {
        let Self {
            from,
            to,
            before,
            currency,
        } = self;
        let mut context = if crate::i18n::catalog::is_zh() {
            format!("回顾期间：{from} 至 {to}（含首尾）")
        } else {
            format!("Review period: {from} to {to} (inclusive)")
        };
        if let Some((a, b)) = before {
            context.push_str(&if crate::i18n::catalog::is_zh() {
                format!("；对比期间：{a} 至 {b}")
            } else {
                format!("; previous comparison: {a} to {b}")
            });
        }
        context.push_str(&if crate::i18n::catalog::is_zh() {
            format!("；支出币种：{}。", currency.code())
        } else {
            format!("; spending currency: {}.", currency.code())
        });
        // Put the owner's question first, so the draft's history title is
        // recognisable rather than a list of dates.
        format!("{}\n\n{context}", question.trim())
    }
}

pub(crate) fn joined(segments: &[Segment], facts: &[Fact]) -> String {
    segments
        .iter()
        .map(|seg| match seg {
            Segment::Text(t) => t.clone(),
            Segment::Fact(id) => facts
                .iter()
                .find(|f| &f.id == id)
                .map(|f| f.value.clone())
                .unwrap_or_default(),
        })
        .collect()
}

/// Include balance checks and positions, even without a Records transaction.
pub(crate) fn has_review_data() -> bool {
    crate::features::records::record_projection::has_records()
        || !finance::checks_snapshot().is_empty()
        || !finance::holdings_snapshot().trades.is_empty()
}
fn last_week(day: navi_health::meal::Day) -> Vec<navi_health::meal::Day> {
    navi_health::review::period_days_starting(
        navi_health::review::Period::Week,
        day,
        1,
        s().week_start(),
    )
}

/// The last completed locale week is ready for its first native reading.
/// This is a read-only status check (never starts a model or warms the cache).
pub(crate) fn review_key(day: Day) -> String {
    let days = last_week(day);
    key(navi_health::review::Period::Week, &days)
}
