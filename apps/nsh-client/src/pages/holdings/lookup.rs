//! A rename conflict can refer to an open, closed or saved (zero-trade)
//! holding. The ledger determines its state; the picker for new trades now
//! lives in the conversation.
use super::*;
use crate::i18n::catalog::copy;
use navi_finance::holdings::Book;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HoldingState {
    Open,
    Closed,
    Saved,
}

impl HoldingState {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Open => copy("Holding", "持有中"),
            Self::Closed => copy("Closed", "已清仓"),
            Self::Saved => copy("Saved", "已保存"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct NameConflict {
    pub security: Security,
    pub state: HoldingState,
}

pub(super) fn find_name_conflict(
    name: &str,
    book: &Book,
    today: jiff::civil::Date,
    exclude_id: &str,
) -> Option<NameConflict> {
    let key = Security::name_key(name);
    if key.is_empty() {
        return None;
    }
    let security = book
        .securities
        .iter()
        .find(|security| security.id != exclude_id && Security::name_key(&security.name) == key)?;
    let state = match holdings::replay(security, &book.trades, today) {
        Ok((position, _)) if position.quantity > 0 => HoldingState::Open,
        Ok((position, _)) if position.closed_at.is_some() => HoldingState::Closed,
        _ => HoldingState::Saved,
    };
    Some(NameConflict {
        security: security.clone(),
        state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_finance::{
        currency::Currency,
        holdings::{Kind, Trade},
    };

    fn day(y: i16, m: i8, d: i8) -> jiff::civil::Date {
        jiff::civil::date(y, m, d)
    }

    #[test]
    fn rename_conflicts_cover_open_closed_and_saved_holdings() {
        let qqq = Security::new_in("s-qqq", "Invesco QQQ Trust, Series 1", Currency::USD).unwrap();
        let qld = Security::new_in("s-qld", "ProShares Ultra QQQ", Currency::USD).unwrap();
        let draft = Security::new_in("s-tqqq", "ProShares UltraPro QQQ", Currency::USD).unwrap();
        let goog = Security::new_in("s-goog", "Alphabet Inc.", Currency::USD).unwrap();

        let book = Book {
            securities: vec![qqq.clone(), qld.clone(), draft.clone(), goog.clone()],
            trades: vec![
                Trade {
                    id: "t1".into(),
                    security: qqq.id.clone(),
                    at: day(2026, 10, 1).at(10, 0, 0, 0),
                    kind: Kind::Opening,
                    quantity: 10 * holdings::SCALE,
                    price: 500 * holdings::SCALE,
                    amount: 0,
                    fee: 0,
                    cash: None,
                },
                Trade {
                    id: "t2".into(),
                    security: qld.id.clone(),
                    at: day(2026, 10, 1).at(10, 0, 0, 0),
                    kind: Kind::Opening,
                    quantity: 5 * holdings::SCALE,
                    price: 100 * holdings::SCALE,
                    amount: 0,
                    fee: 0,
                    cash: None,
                },
                Trade {
                    id: "t3".into(),
                    security: qld.id.clone(),
                    at: day(2026, 10, 10).at(10, 0, 0, 0),
                    kind: Kind::Sell,
                    quantity: 5 * holdings::SCALE,
                    price: 110 * holdings::SCALE,
                    amount: 0,
                    fee: 0,
                    cash: Some(navi_finance::account::Account::parse("资产/USD:Broker").unwrap()),
                },
                Trade {
                    id: "t4".into(),
                    security: goog.id.clone(),
                    at: day(2026, 10, 2).at(10, 0, 0, 0),
                    kind: Kind::Opening,
                    quantity: 2 * holdings::SCALE,
                    price: 180 * holdings::SCALE,
                    amount: 0,
                    fee: 0,
                    cash: None,
                },
            ],
            quotes: vec![],
        };
        let day = day(2026, 11, 1);
        for (name, id, state) in [
            ("Invesco QQQ Trust, Series 1", qqq.id, HoldingState::Open),
            ("ProShares Ultra QQQ", qld.id, HoldingState::Closed),
            ("ProShares UltraPro QQQ", draft.id, HoldingState::Saved),
        ] {
            let conflict = find_name_conflict(&name.to_uppercase(), &book, day, "other").unwrap();
            assert_eq!(conflict.security.id, id);
            assert_eq!(conflict.state, state);
            assert!(find_name_conflict(name, &book, day, &id).is_none());
        }
        assert!(find_name_conflict("   ", &book, day, "other").is_none());
    }
}
