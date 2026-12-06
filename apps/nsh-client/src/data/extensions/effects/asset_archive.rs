//! Read-only archive projections share the recovery lists' native state.
use crate::{
    data::finance,
    pages::{assets, holdings},
    ui::account_purpose,
};
use navi_extensions::{AssetArchiveKind, AssetArchiveResult, AssetArchiveRow, PageRequest};
use navi_finance::account::{Account, AccountKind};

pub(super) fn account_available(account: &Account) -> bool {
    account.is_cash() && finance::archived_accounts().contains(account)
}

pub(super) fn holding_available(id: &str) -> bool {
    holdings::closed_holdings()
        .iter()
        .any(|(_, security)| security.id == id)
}

pub(super) fn query(
    kind: AssetArchiveKind,
    request: &PageRequest,
) -> Result<AssetArchiveResult, String> {
    let page = match kind {
        AssetArchiveKind::ArchivedAccounts => {
            super::portfolio::page(request, assets::archived_rows()?, |(account, balance)| {
                AssetArchiveRow::Account {
                    id: account.as_str().to_owned(),
                    name: account.name().to_owned(),
                    currency: account.currency().to_string(),
                    balance_minor: balance.map(|value| value.to_string()),
                    kind: if account.kind() == AccountKind::Liabilities {
                        "liability"
                    } else {
                        "asset"
                    }
                    .into(),
                    purpose: account_purpose::description(
                        &account,
                        finance::account_purpose(&account),
                    )
                    .into(),
                }
            })?
        }
        AssetArchiveKind::ClosedHoldings => {
            super::portfolio::page(request, holdings::closed_holdings(), |(at, security)| {
                AssetArchiveRow::Holding {
                    id: security.id.clone(),
                    name: security.name.clone(),
                    currency: security.currency().to_string(),
                    closed_at: at.to_string(),
                }
            })?
        }
    };
    Ok(AssetArchiveResult { kind, page })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::clock;
    use navi_finance::{
        holdings::{self, Kind, Security, Trade},
        journal::{self, Entry, Source},
        repository::BalanceCheck,
    };
    use nsh_core::prelude::*;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    #[component]
    fn ArchiveProbe() -> impl IntoElement {
        crate::data::db::open().unwrap();
        finance::load().unwrap();
        let day = clock::today().0;
        let cash = Account::parse("资产:Cash").unwrap();
        let zero = Account::parse("资产:Checked zero").unwrap();
        let unknown = Account::parse("资产:Missing").unwrap();
        let debt = Account::parse("负债:Credit balance").unwrap();
        for account in [&cash, &zero, &unknown, &debt] {
            finance::create_account(account.clone()).unwrap();
        }
        for (account, amount, id) in [(&cash, 10_000, "cash"), (&debt, 500, "debt")] {
            finance::save(
                journal::opening(
                    Entry {
                        id: id.into(),
                        at: day.at(8, 0, 0, 0),
                        payee: String::new(),
                        note: String::new(),
                        source: Source::Manual,
                    },
                    account,
                    amount,
                )
                .unwrap(),
            )
            .unwrap();
        }
        finance::confirm_opening(BalanceCheck {
            id: "zero".into(),
            account: zero.clone(),
            day,
            actual: 0,
            checked_at: day.at(9, 0, 0, 0),
        })
        .unwrap();
        for account in [&zero, &unknown, &debt] {
            finance::set_account_archived(account, true).unwrap();
        }

        let page = |offset| PageRequest { offset, limit: 2 };
        let first = query(AssetArchiveKind::ArchivedAccounts, &page(0)).unwrap();
        assert_eq!(first.page.total, 3);
        let second = query(AssetArchiveKind::ArchivedAccounts, &page(2)).unwrap();
        let accounts = first
            .page
            .items
            .into_iter()
            .chain(second.page.items)
            .collect::<Vec<_>>();
        for (account, expected) in [(&zero, Some("0")), (&unknown, None), (&debt, Some("-500"))] {
            let row = accounts.iter().find(|row| matches!(row, AssetArchiveRow::Account { id, .. } if id == account.as_str())).unwrap();
            assert!(
                matches!(row, AssetArchiveRow::Account { balance_minor, .. } if balance_minor.as_deref() == expected)
            );
            assert!(account_available(account));
        }
        assert!(!account_available(&cash));
        finance::set_account_archived(&zero, false).unwrap();
        assert!(!account_available(&zero));
        assert_eq!(
            query(AssetArchiveKind::ArchivedAccounts, &page(0))
                .unwrap()
                .page
                .total,
            2
        );

        for (index, id) in ["earlier", "later", "open"].into_iter().enumerate() {
            let security = Security::new(id, id).unwrap();
            let trade = Trade {
                id: format!("{id}-opening"),
                security: id.into(),
                at: day.at(10, 0, 0, 0),
                kind: Kind::Opening,
                quantity: holdings::SCALE,
                price: holdings::SCALE,
                amount: 0,
                fee: 0,
                cash: None,
            };
            finance::add_trade(Some(&security), &trade).unwrap();
            if id != "open" {
                finance::add_trade(
                    None,
                    &Trade {
                        id: format!("{id}-close"),
                        kind: Kind::Sell,
                        at: day.at(11 + i8::try_from(index).unwrap(), 0, 0, 0),
                        cash: Some(cash.clone()),
                        ..trade
                    },
                )
                .unwrap();
            }
        }
        let closed = query(AssetArchiveKind::ClosedHoldings, &page(0)).unwrap();
        assert_eq!(closed.page.total, 2);
        assert!(
            matches!(&closed.page.items[0], AssetArchiveRow::Holding { id, .. } if id == "later")
        );
        assert!(
            matches!(&closed.page.items[1], AssetArchiveRow::Holding { id, .. } if id == "earlier")
        );
        assert!(holding_available("later"));
        assert!(!holding_available("open"));
        assert!(
            query(AssetArchiveKind::ClosedHoldings, &page(2))
                .unwrap()
                .page
                .items
                .is_empty()
        );
        text("Archived lists verified")
    }

    #[test]
    fn archive_projection_preserves_unknown_zero_signed_balance_and_exact_closed_order() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<ArchiveProbe>())).unwrap();
        app.wait_for("Archived lists verified").unwrap();
    }
}
