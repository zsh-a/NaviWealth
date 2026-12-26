//! Exact period identities and contextual Review reading facts for the host.
use super::{Fact, response::Segment};
use crate::{
    features::finance::ledger as finance,
    i18n::{catalog::copy, s},
};
use navi_finance::currency::Currency;
use navi_health::{meal::Day, review::Period};

fn key(period: Period, first: Day, currency: Currency) -> String {
    let unit = match period {
        Period::Month => "month",
        Period::Week => "week",
    };
    format!("{unit}-{first}-{currency}")
}

pub(super) fn valid_key(value: &str) -> bool {
    let Some((unit, rest)) = value.split_once('-') else {
        return false;
    };
    let Some((first, currency)) = rest.rsplit_once('-') else {
        return false;
    };
    let period = match unit {
        "week" => Period::Week,
        "month" => Period::Month,
        _ => return false,
    };
    let (Ok(first), Some(currency)) = (first.parse(), Currency::parse(currency)) else {
        return false;
    };
    key(period, first, currency) == value
}

/// The dates and currency actually selected in Review. A question keeps
/// those dates even after the owner changes tabs or opens a historical span.
#[derive(Clone, Copy)]
pub(crate) struct Context {
    pub period: Period,
    pub current: (Day, Day),
    pub previous: (Day, Day),
    pub currency: Currency,
}

impl Context {
    pub(crate) fn key(self) -> String {
        key(self.period, self.current.0, self.currency)
    }

    pub(crate) fn name(self) -> String {
        let (from, to) = self.current;
        let kind = match self.period {
            Period::Month => copy(" (month)", "（月）"),
            Period::Week => copy(" (week)", "（周）"),
        };
        let (previous_from, previous_to) = self.previous;
        format!(
            "{} – {}{kind} · {}: {} – {} · {}",
            s().long_date(from),
            s().long_date(to),
            copy("Compared with", "对比期"),
            s().long_date(previous_from),
            s().long_date(previous_to),
            self.currency.code()
        )
    }

    pub(crate) fn pending(self) -> bool {
        crate::extension_host::review_pending(self.current.0, self.current.1)
    }

    pub(crate) fn lens(self) -> crate::features::assistant::studio::Lens {
        use crate::features::metrics::Span;
        crate::features::assistant::studio::Lens {
            source: "review".into(),
            label: copy("Review", "回顾").into(),
            current: Some(Span {
                from: self.current.0,
                to: self.current.1,
            }),
            previous: Some(Span {
                from: self.previous.0,
                to: self.previous.1,
            }),
            currency: Some(self.currency),
            selection: self.question("").trim().into(),
        }
    }
    pub(crate) fn question(self, question: &str) -> String {
        let (from, to) = self.current;
        let (a, b) = self.previous;
        let currency = self.currency.code();
        let context = if crate::i18n::catalog::is_zh() {
            format!(
                "回顾期间：{from} 至 {to}（含首尾）；对比期间：{a} 至 {b}；支出币种：{currency}。"
            )
        } else {
            format!(
                "Review period: {from} to {to} (inclusive); previous comparison: {a} to {b}; spending currency: {currency}."
            )
        };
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

/// The last completed locale week is ready for its first native reading.
/// This is a read-only status check (never starts a model or warms the cache).
pub(crate) fn review_key(day: Day) -> String {
    let days = navi_health::review::period_days_starting(Period::Week, day, 1, s().week_start());
    key(Period::Week, days[0], Currency::CNY)
}
