//! Exact valuation period and history backfill policy.
use jiff::civil::Date;
use navi_finance::currency::{Currency, FxRate};

pub type Point = (Date, Option<i64>);

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Window {
    Week,
    #[default]
    Month,
    Quarter,
    YearToDate,
    Year,
    All,
}

impl Window {
    /// The day the range is measured from: N days ago, not N days shown.
    pub(crate) fn start(self, today: Date, earliest: Date) -> Date {
        match self {
            Self::Week => today.saturating_sub(jiff::Span::new().days(7)),
            Self::Month => today.saturating_sub(jiff::Span::new().days(30)),
            Self::Quarter => today.saturating_sub(jiff::Span::new().days(90)),
            Self::YearToDate => today.first_of_year().yesterday().unwrap_or(Date::MIN),
            Self::Year => today
                .checked_sub(jiff::Span::new().years(1))
                .unwrap_or(Date::MIN),
            Self::All => earliest,
        }
    }

    /// A partial year names its first complete valuation as the comparison
    /// date. Every other range keeps its original opening observation.
    pub(crate) fn baseline(self, points: &[Point]) -> Option<Point> {
        if self == Self::YearToDate {
            points.iter().copied().find(|p| p.1.is_some())
        } else {
            points.first().copied()
        }
    }

    /// Longer windows request dated observations on demand. All can extend
    /// earlier than one year when the ledger starts before that window.
    pub(crate) fn backfill_start(self, today: Date, earliest: Date) -> Option<Date> {
        match self {
            Self::Quarter | Self::YearToDate | Self::Year => Some(self.start(today, earliest)),
            Self::All => Some(earliest.min(Self::Year.start(today, earliest))),
            _ => None,
        }
    }
}

/// Native longer-window rate backfill policy. All may need rates before the
/// first existing observation when the owner has older currency movements.
pub(crate) fn rate_backfill_start(
    currency: Currency,
    window: Window,
    today: jiff::civil::Date,
    entries: &[navi_finance::journal::Transaction],
    rates: &[FxRate],
) -> Option<jiff::civil::Date> {
    let from = window.backfill_start(today, today)?;
    if window != Window::All {
        return Some(from);
    }
    Some(
        entries
            .iter()
            .filter(|entry| {
                entry.at.date() <= today
                    && entry
                        .postings
                        .iter()
                        .any(|p| p.account.currency() == currency)
            })
            .map(|entry| entry.at.date())
            .chain(
                rates
                    .iter()
                    .filter(|rate| rate.currency == currency && rate.day <= today)
                    .map(|rate| rate.day),
            )
            .fold(from, std::cmp::min),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_periods_start_that_many_days_ago_and_all_uses_first_observation() {
        use jiff::civil::date;
        let today = date(2026, 3, 1);
        let oldest = date(2025, 12, 20);
        assert_eq!(Window::Week.start(today, oldest), date(2026, 2, 22));
        assert_eq!(Window::Month.start(today, oldest), date(2026, 1, 30));
        assert_eq!(Window::All.start(today, oldest), oldest);
    }

    #[test]
    fn long_periods_follow_the_calendar_and_only_fetch_when_requested() {
        use jiff::civil::date;
        let leap = date(2024, 2, 29);
        let old = date(2020, 7, 1);
        assert_eq!(Window::Year.start(leap, old), date(2023, 2, 28));
        assert_eq!(
            Window::Year.start(date(2025, 2, 28), old),
            date(2024, 2, 28)
        );
        assert_eq!(
            Window::YearToDate.start(date(2025, 1, 1), old),
            date(2024, 12, 31)
        );
        assert_eq!(Window::Quarter.start(leap, old), date(2023, 12, 1));
        assert_eq!(
            Window::Quarter.backfill_start(leap, leap),
            Some(date(2023, 12, 1))
        );
        assert_eq!(
            Window::YearToDate.backfill_start(leap, old),
            Some(date(2023, 12, 31))
        );
        assert_eq!(
            Window::Year.backfill_start(leap, leap),
            Some(date(2023, 2, 28))
        );
        assert_eq!(
            Window::All.backfill_start(leap, leap),
            Some(date(2023, 2, 28))
        );
        assert_eq!(Window::All.backfill_start(leap, old), Some(old));
        assert_eq!(Window::Month.backfill_start(leap, old), None);
        let observations = [(date(2023, 12, 31), None), (date(2024, 1, 1), Some(42))];
        assert_eq!(
            Window::YearToDate.baseline(&observations),
            Some(observations[1])
        );
        assert_eq!(Window::Year.baseline(&observations), Some(observations[0]));
    }
}
