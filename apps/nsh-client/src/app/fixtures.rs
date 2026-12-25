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

pub(super) fn seed_investments(with_bars: bool) {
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
    if with_bars {
        use navi_finance::{
            catalog,
            currency::{self, Currency, FxRate},
            history,
        };
        let fund =
            Security::new_in("demo-qqq", "Invesco QQQ Trust, Series 1", Currency::USD).unwrap();
        let day = clock::today();
        finance::add_trade(
            Some(&fund),
            &Trade {
                id: "demo-qqq-entry".into(),
                security: fund.id.clone(),
                at: day.plus_days(-12).0.at(12, 0, 0, 0),
                kind: Kind::Opening,
                quantity: navi_finance::holdings::SCALE,
                price: 103 * navi_finance::holdings::SCALE,
                amount: 0,
                fee: 0,
                cash: None,
            },
        )
        .unwrap();
        finance::set_quote(&Quote {
            security: fund.id.clone(),
            day: day.0,
            price: 102 * navi_finance::holdings::SCALE,
        })
        .unwrap();

        let binding = catalog::SecurityBinding {
            security: security.id,
            market: "cn_a".into(),
            symbol: "510300".into(),
            currency: "CNY".into(),
        };
        let now = jiff::Timestamp::from_millisecond(clock::now_ms()).unwrap();
        let bars = prices
            .windows(2)
            .enumerate()
            .map(|(i, pair)| history::DailyBar {
                market: binding.market.clone(),
                symbol: "510300.SH".into(),
                currency: binding.currency.clone(),
                provider: "tencent:raw".into(),
                day: clock::today().plus_days(i as i32 - 13).0,
                open: pair[0] * 1000,
                close: pair[1] * 1000,
                high: (pair[0].max(pair[1]) + 20) * 1000,
                low: (pair[0].min(pair[1]) - 20) * 1000,
                volume: Some(1000 + i as i64 * 200),
                fetched_at: now,
            })
            .collect::<Vec<_>>();
        crate::infrastructure::database::with(|c| {
            catalog::bind(c, &binding).unwrap();
            catalog::bind(
                c,
                &catalog::SecurityBinding {
                    security: fund.id,
                    market: "us_stock".into(),
                    symbol: "QQQ".into(),
                    currency: "USD".into(),
                },
            )
            .unwrap();
            currency::save_rate(
                c,
                &FxRate {
                    currency: Currency::USD,
                    day: day.plus_days(-12).0,
                    rate: 7_000_000,
                    source: "manual".into(),
                },
            )
            .unwrap();
            history::save_bars(c, &binding, &bars, now).unwrap();
        })
        .unwrap();
        // The market and the owner's manual valuation intentionally differ.
        // Feed the same snapshot parser and commit path as a foreground poll.
        let mut fields = vec![""; 35];
        let observed = format!("{}100000", day.plus_days(-1).0.to_string().replace('-', ""));
        fields[2] = "510300";
        fields[3] = "4.42";
        fields[4] = "4.38";
        fields[5] = "4.39";
        fields[6] = "7100";
        fields[30] = &observed;
        fields[33] = "4.45";
        fields[34] = "4.36";
        let raw = format!("v_sh510300=\"{}\";", fields.join("~"));
        let snapshot = navi_finance::market::observation(&binding, &raw, now).unwrap();
        let (_, accepted) =
            crate::features::finance::market::save_observations(std::iter::once(snapshot), now);
        assert_eq!(accepted, 1);
        crate::features::finance::market::reload_prices().unwrap();
    }
}

pub(super) fn seed_meal_payment() {
    use crate::features::{
        assistant,
        capture::{record_proposal, workflow},
    };
    use navi_finance::{
        account::{Account, defaults},
        journal::{self, Entry, Source},
    };
    let day = clock::today();
    let wallet = Account::parse("资产:Wallet").unwrap();
    for (i, payee) in ["Company canteen", "Coffee shop"].into_iter().enumerate() {
        let entry = Entry {
            id: format!("test-lunch-{i}"),
            at: day.0.at(12, i as i8, 0, 0),
            payee: payee.into(),
            note: String::new(),
            source: Source::Manual,
        };
        finance::save(journal::spend(entry, &wallet, &defaults::expense("餐饮"), 1800).unwrap())
            .unwrap();
    }
    let mut draft = workflow::new();
    let proposal = serde_json::json!({"text":"Rice for lunch","records":[{"kind":"meal","day":day,"slot":"lunch","meal":{"title":"Rice","foods":[
        {"name":"Rice","grams":150,"per_100g":{"kcal":130,"protein":2,"carbs":28,"fat":0}}]}}]});
    record_proposal::apply_with_images(&proposal, &mut draft, &[], "Rice for lunch").unwrap();
    if let [
        crate::features::capture::model::Record::Meal {
            portion, estimate, ..
        },
    ] = draft.records.as_mut_slice()
    {
        *portion = Some(Box::new(crate::features::capture::model::PortionBasis {
            amount: 1800,
            from_payment: false,
            price: 400,
            currency: Some(navi_finance::currency::Currency::CNY),
            basis_grams: 100,
            memory_revision: None,
            original_grams: vec![estimate.foods[0].grams],
        }));
        estimate.foods[0].grams = 450.;
    }
    let id = draft.id.clone();
    workflow::put(draft).unwrap();
    assistant::ui::open_capture_session(&id).unwrap();
}
