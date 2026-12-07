use super::*;
use crate::data::clock;

pub(crate) fn closed_holdings() -> Vec<(jiff::civil::DateTime, Security)> {
    let book = finance::holdings_snapshot();
    let day = clock::today();
    let mut closed: Vec<_> = book
        .securities
        .iter()
        .filter_map(|security| {
            let (position, _) =
                holdings::replay(security, &book.trades, day.0).expect("validated holdings");
            Some((position.closed_at?, security.clone()))
        })
        .collect();
    closed.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    closed
}
