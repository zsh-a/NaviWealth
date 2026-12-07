//! Date windows for native valuation requests and the remaining native health plot.
use crate::{domain::meal::Day, i18n::s};
use jiff::civil::Date;

mod plot;
pub(crate) use plot::{InspectionPlot, Sample};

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
    pub(crate) fn start(self, today: Date, earliest: Date) -> Date {
        match self {
            Self::Week => today.saturating_sub(jiff::Span::new().days(6)),
            Self::Month => today.saturating_sub(jiff::Span::new().days(29)),
            Self::Quarter => today.saturating_sub(jiff::Span::new().days(89)),
            Self::YearToDate => today.first_of_year().yesterday().unwrap_or(Date::MIN),
            Self::Year => today
                .checked_sub(jiff::Span::new().years(1))
                .and_then(Date::tomorrow)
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

pub(crate) fn date_caption(day: Date, from: Date, end: Date) -> String {
    if from.year() == end.year() {
        s().long_date(Day(day))
    } else {
        s().axis_date(Day(day), true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_periods_include_today_and_all_uses_first_observation() {
        use jiff::civil::date;
        let today = date(2026, 3, 1);
        let oldest = date(2025, 12, 20);
        assert_eq!(Window::Week.start(today, oldest), date(2026, 2, 23));
        assert_eq!(Window::Month.start(today, oldest), date(2026, 1, 31));
        assert_eq!(Window::All.start(today, oldest), oldest);
    }

    #[test]
    fn long_periods_follow_the_calendar_and_only_fetch_when_requested() {
        use jiff::civil::date;
        let leap = date(2024, 2, 29);
        let old = date(2020, 7, 1);
        assert_eq!(Window::Year.start(leap, old), date(2023, 3, 1));
        assert_eq!(
            Window::Year.start(date(2025, 2, 28), old),
            date(2024, 2, 29)
        );
        assert_eq!(
            Window::YearToDate.start(date(2025, 1, 1), old),
            date(2024, 12, 31)
        );
        assert_eq!(Window::Quarter.start(leap, old), date(2023, 12, 2));
        assert_eq!(
            Window::Quarter.backfill_start(leap, leap),
            Some(date(2023, 12, 2))
        );
        assert_eq!(
            Window::YearToDate.backfill_start(leap, old),
            Some(date(2023, 12, 31))
        );
        assert_eq!(
            Window::Year.backfill_start(leap, leap),
            Some(date(2023, 3, 1))
        );
        assert_eq!(
            Window::All.backfill_start(leap, leap),
            Some(date(2023, 3, 1))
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
