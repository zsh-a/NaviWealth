//! Actual native quote windows, trade ordering and returns. Both the native
//! fallback and the extension detail consume these exact calculations.
use crate::ui::trend::Window;
use jiff::civil::Date;
use navi_finance::holdings::{Book, Position, Trade};

pub(crate) fn realized_total(position: &Position) -> i128 {
    i128::from(position.realized) + i128::from(position.dividends)
}

/// Signed tenths of a percent, rounded to the nearest tenth away from zero
/// at a tie, without overflowing the native money or quantity range.
pub(crate) fn unrealized_tenths(position: &Position) -> Option<i128> {
    if position.quantity <= 0 || position.cost <= 0 {
        return None;
    }
    let gain = i128::from(position.unrealized()?);
    let cost = i128::from(position.cost);
    Some(gain.signum() * ((gain.abs() * 1000 + cost / 2) / cost))
}

pub(crate) fn trades<'a>(book: &'a Book, id: &str, today: Date) -> Vec<&'a Trade> {
    let mut rows = book
        .trades
        .iter()
        .filter(|trade| trade.security == id && trade.at.date() <= today)
        .collect::<Vec<_>>();
    rows.sort_by(|a, b| (b.at, &b.id).cmp(&(a.at, &a.id)));
    rows
}

/// Same longer-window history backfill policy as native chart selection.
/// All can include dates earlier than the first displayed quote because an
/// existing trade predates available price observations.
pub(crate) fn backfill_start(book: &Book, id: &str, window: Window, today: Date) -> Option<Date> {
    let from = window.backfill_start(today, today)?;
    if window != Window::All {
        return Some(from);
    }
    Some(
        book.trades
            .iter()
            .filter(|trade| trade.security == id && trade.at.date() <= today)
            .map(|trade| trade.at.date())
            .chain(
                book.quotes
                    .iter()
                    .filter(|quote| quote.security == id && quote.day <= today)
                    .map(|quote| quote.day),
            )
            .fold(from, std::cmp::min),
    )
}
