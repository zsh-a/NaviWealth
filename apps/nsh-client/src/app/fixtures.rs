//! Synthetic inputs shared by desktop preview and isolated debug renderer tests.
use crate::{features::finance::ledger as finance, infrastructure::clock};
use nsh_core::prelude::*;

pub(super) fn install(
    c: &rusqlite::Connection,
    bytes: &[u8],
    grants: &[navi_extensions::Permission],
) -> rusqlite::Result<bool> {
    let package = navi_extensions::Package::parse(bytes).expect("preview package");
    let id = &package.manifest.id;
    assert!(package.manifest.private_data.is_none());

    let tx = c.unchecked_transaction()?;
    let body = package.encode().expect("preview package encoding");
    let inserted = tx.execute(
        "INSERT OR IGNORE INTO ext_packages VALUES(?1,?2)",
        rusqlite::params![id, body],
    )? > 0;
    if inserted {
        for permission in &package.manifest.permissions {
            tx.execute(
                "INSERT INTO ext_grants VALUES(?1,?2,?3)",
                rusqlite::params![id, permission.key(), grants.contains(permission)],
            )?;
        }
        tx.execute("INSERT INTO ext_state VALUES(?1,1)", [id])?;
    }
    tx.commit()?;
    Ok(inserted)
}

pub(super) fn seed_subscription_scopes() {
    use navi_finance::{
        account::{Account, defaults},
        journal::{self, Entry, Source},
    };
    if untracked(finance::transactions).is_empty() {
        let today = clock::today().0;
        let due = today.checked_add(jiff::Span::new().days(2)).unwrap();
        for (payee, account, minor, offset) in [
            ("Renewal service", "Renewal card", 3200, 0),
            ("Other subscription", "Other card", 1200, 1),
        ] {
            let own = Account::parse(&format!("资产:{account}")).unwrap();
            let expected = due.checked_add(jiff::Span::new().days(offset)).unwrap();
            for months in [1, 2] {
                let day = expected
                    .checked_sub(jiff::Span::new().months(months))
                    .unwrap();
                let entry = Entry {
                    id: format!("preview-scoped-{account}-{months}"),
                    at: day.at(9, 0, 0, 0),
                    payee: payee.into(),
                    note: String::new(),
                    source: Source::Manual,
                };
                let _ = finance::save(
                    journal::spend(entry, &own, &defaults::other_expense(), minor).unwrap(),
                );
            }
        }
        let opening = today.checked_sub(jiff::Span::new().days(95)).unwrap();
        finance::confirm_opening(navi_finance::repository::BalanceCheck {
            account: Account::parse("资产:Renewal card").unwrap(),
            id: "preview-start".into(),
            day: opening,
            checked_at: today.at(8, 0, 0, 0),
            actual: 0,
        })
        .unwrap();
        let own = Account::parse("资产:Renewal card").unwrap();
        let entry = Entry {
            id: "preview-scoped-recent".into(),
            at: today.at(10, 0, 0, 0),
            payee: "Recorded lunch".into(),
            note: String::new(),
            source: Source::Manual,
        };
        let _ =
            finance::save(journal::spend(entry, &own, &defaults::other_expense(), 3150).unwrap());
    }
}

#[cfg(debug_assertions)]
pub(super) fn seed_rules() {
    use navi_finance::{
        account::{Account, defaults},
        journal::{self, Entry, Source},
    };
    if !untracked(finance::transactions).is_empty() {
        return;
    }
    let own = Account::parse("资产:Wallet").unwrap();
    for name in ["Coffee", "Tea"] {
        for i in 1..=2 {
            let entry = Entry {
                id: format!("{name}-{i}"),
                at: clock::today().plus_days(-i).0.at(8, 0, 0, 0),
                payee: name.into(),
                note: String::new(),
                source: Source::Manual,
            };
            finance::save(journal::spend(entry, &own, &defaults::expense("餐饮"), 1800).unwrap())
                .unwrap();
        }
    }
}

pub(super) fn seed_investments() {
    use navi_finance::holdings::{Kind, Quote, Security, Trade};
    if !finance::holdings().securities.is_empty() {
        return;
    }
    let security = Security::new("demo-index", "沪深300ETF").unwrap();
    let prices = [
        4125, 4090, 4140, 4110, 4152, 4200, 4120, 4170, 4230, 4240, 4310, 4300, 4380,
    ];
    for (i, price) in prices.into_iter().enumerate() {
        let day = clock::today().plus_days(i as i32 - 12).0;
        if i == 0 {
            let trade = Trade {
                id: "demo-entry".into(),
                security: security.id.clone(),
                at: day.at(12, 0, 0, 0),
                kind: Kind::Opening,
                quantity: 1_000_000_000,
                price: price * 1000,
                amount: 0,
                fee: 0,
                cash: None,
            };
            finance::add_trade(Some(&security), &trade).unwrap();
        }
        finance::set_quote(&Quote {
            security: security.id.clone(),
            day,
            price: price * 1000,
        })
        .unwrap();
    }
}
