//! Selected holding detail: real exact price and trade histories, native tasks.
#![cfg(feature = "extensions")]
mod common;
use common::*;
use navi_finance::{
    account::Account,
    holdings::{self, Kind, Quote, Security, Trade, store},
    repository,
};
use nsh_core::geometry::Points;

fn manager(app: &mut Headless) -> Result<(), String> {
    app.press("label:Today")?;
    app.press("label:Settings")?;
    app.scroll("text:Connections", Points(500.0))?;
    app.press("text:Extensions")
}

fn choose_asset(app: &mut Headless) -> Result<(), String> {
    app.wait_for("id:extension-asset-overview")?;
    app.press("text:资产概览")
}

fn back_to_assets(app: &mut Headless) -> Result<(), String> {
    for _ in 0..3 {
        app.press("label:Back")?;
    }
    app.press("label:Assets")
}

fn action(app: &mut Headless, action: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{action}");
    app.wait_until(&selector, GONE, |screen| {
        screen.enabled(&selector).unwrap_or(false)
    })?;
    app.press(&selector)
}

fn seed(dir: &Path) -> rusqlite::Connection {
    let db = prepared_db(dir);
    let cash = Account::parse("资产:Broker cash").unwrap();
    repository::create_account(&db, &cash).unwrap();
    let open = Security::new("fund-open", "Index fund").unwrap();
    let closed = Security::new("fund-closed", "Closed fund").unwrap();
    for (security, quantity) in [(&open, 10), (&closed, 5)] {
        store::add_trade(
            &db,
            Some(security),
            &Trade {
                id: format!("opening-{}", security.id),
                security: security.id.clone(),
                at: today().plus_days(-210).0.at(10, 0, 0, 0),
                kind: Kind::Opening,
                quantity: quantity * holdings::SCALE,
                price: 10 * holdings::SCALE,
                amount: 0,
                fee: 0,
                cash: None,
            },
            today().0,
        )
        .unwrap();
    }
    for i in 1..=9 {
        store::add_trade(
            &db,
            None,
            &Trade {
                id: format!("dividend-{i:02}"),
                security: open.id.clone(),
                at: today().plus_days(i - 10).0.at(11, 0, 0, 0),
                kind: Kind::Dividend,
                quantity: 0,
                price: 0,
                amount: 100,
                fee: 0,
                cash: Some(cash.clone()),
            },
            today().0,
        )
        .unwrap();
    }
    store::add_trade(
        &db,
        None,
        &Trade {
            id: "sale-closed".into(),
            security: closed.id.clone(),
            at: today().plus_days(-2).0.at(10, 0, 0, 0),
            kind: Kind::Sell,
            quantity: 5 * holdings::SCALE,
            price: 12 * holdings::SCALE,
            amount: 0,
            fee: 0,
            cash: Some(cash),
        },
        today().0,
    )
    .unwrap();
    // Sparse actual observations across a year, more than the chart sample cap.
    for i in 0..100 {
        store::set_quote(
            &db,
            &Quote {
                security: open.id.clone(),
                day: today().plus_days(-2 * i).0,
                price: 20 * holdings::SCALE - i64::from(i) * 1000,
            },
            today().0,
        )
        .unwrap();
    }
    db
}

#[test]
fn generated_holding_detail_keeps_price_history_and_native_tasks() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = seed(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    manager(&mut app)?;
    let child = json!({
        "format":1,
        "manifest":{"id":"holding-contributor","name":"Holding contributor","version":"1","api":"2","slots":["holding-details"],"permissions":["read-portfolio","read-holding-details"]},
        "script":r#"function handle({slot,api}) {
            if (!api.can('read-portfolio') || !api.can('read-holding-details')) {
                return {views:[{slot,view:{type:'text',text:'Holding contribution hidden'}}]};
            }
            if (api.event?.type === 'query-result' && api.event.query === 'holding-detail') {
                return {views:[{slot,view:{type:'text',text:'Holding contribution '+api.event.value.holding.id}}]};
            }
            return {effect:{type:'query',id:'holding',query:{type:'holding-detail',id:api.scope.id,period:'month',
                trades:{offset:0,limit:1},prices:{offset:0,limit:1}}}};
        }"#,
        "contracts":[{"id":"view-1","type":"view","case":{"slot":"holding-details","inputs":{"today":"2026-12-06","scope":{"type":"holding","id":"sample"},"storage":{}},"expected":{"effect":{"type":"query","id":"holding","query":{"type":"holding-detail","id":"sample","period":"month","trades":{"offset":0,"limit":1},"prices":{"offset":0,"limit":1}}}}}}]}).to_string().into_bytes();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "holding.nwx",
            "application/json",
            ImageData::new(child.clone()),
        )]
    });
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    app.wait_for("id:extension-holding-contributor")?;
    app.press("text:Holding contributor")?;
    app.press("text:Read current portfolio (account balances and holdings)")?;
    app.press("text:/^Read selected holding details/")?;
    app.press("label:Back")?;
    choose_asset(&mut app)?;
    assert!(!db.query_row("SELECT granted FROM ext_grants WHERE ext='asset-overview' AND permission='read-holding-details'",[],|r|r.get::<_,bool>(0)).unwrap());
    app.press("Use as main page · Assets")?;
    app.press("text:Read current portfolio (account balances and holdings)")?;
    back_to_assets(&mut app)?;
    app.wait_for("Index fund")?;
    app.scroll("text:持仓", Points(550.0))?;
    app.press("Index fund")?;
    app.wait_for("label:Record trade")?;
    app.press("label:Back")?;
    manager(&mut app)?;
    choose_asset(&mut app)?;
    app.press("text:/^Read selected holding details/")?;
    back_to_assets(&mut app)?;
    app.wait_for("Index fund")?;
    app.press("Index fund")?;
    app.wait_for("text:持仓详情")?;
    app.wait_for("text:CNY 200.00")?;
    app.wait_for("text:Holding contribution fund-open")?;
    app.wait_for("id:extension-sparkline")?;
    assert!(!app.shows("Closed fund"));
    action(&mut app, "holding-trades-next")?;
    app.wait_for("id:extension-action-holding-trades-prev")?;
    app.press("label:价格期间: 近 1 年")?;
    app.wait_for("text:/本期共 100 个实际报价，图中抽样 90 点.*/")?;
    app.wait_for("id:extension-action-holding-trades-prev")?;
    app.wait_for("id:extension-sparkline")?;
    action(&mut app, "holding-prices-next")?;
    app.wait_for("id:extension-action-holding-prices-prev")?;
    action(&mut app, "holding-trades-prev")?;
    app.wait_for_gone("id:extension-action-holding-trades-prev", GONE)?;
    action(&mut app, "holding-trade-0")?;
    app.wait_for("Edit trade")?;
    app.press("Edit trade")?;
    app.wait_for("label:Dividend amount")?;
    app.clear("label:Dividend amount")?;
    app.type_text("label:Dividend amount", "2")?;
    app.press("Save changes")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:持仓详情")?;
    let security = Security::new("fund-open", "Index fund").unwrap();
    assert_eq!(
        store::load(&db)
            .unwrap()
            .position(&security, today().0)
            .unwrap()
            .dividends,
        1000
    );
    action(&mut app, "holding-trade-0")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Delete trade".into()));
    app.press("Delete trade")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:持仓详情")?;
    assert_eq!(
        store::load(&db)
            .unwrap()
            .position(&security, today().0)
            .unwrap()
            .dividends,
        800
    );
    app.press("Undo")?;
    app.wait_for("text:持仓详情")?;
    assert_eq!(
        store::load(&db)
            .unwrap()
            .position(&security, today().0)
            .unwrap()
            .dividends,
        1000
    );
    action(&mut app, "holding-bind-listing")?;
    app.wait_for("Find a security")?;
    app.press("Cancel")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:持仓详情")?;
    action(&mut app, "holding-update-price")?;
    app.wait_for("label:Price")?;
    app.press("Cancel")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:CNY 200.00")?;
    action(&mut app, "holding-update-price")?;
    app.wait_for("label:Price")?;
    app.clear("label:Price")?;
    app.type_text("label:Price", "22")?;
    app.press("task-sheet >> text:Update price")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:CNY 220.00")?;
    action(&mut app, "holding-edit-holding")?;
    app.wait_for("label:Name or code")?;
    app.clear("label:Name or code")?;
    app.type_text("label:Name or code", "Long-term index")?;
    app.press("Save changes")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:Long-term index")?;
    app.wait_for("text:Holding contribution fund-open")?;
    action(&mut app, "holding-record")?;
    app.wait_for("label:Message")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Long-term index ")
    );
    app.press("label:Back")?;
    app.wait_for("text:持仓详情")?;
    app.press("label:Back")?;
    app.wait_for("Long-term index")?;
    action(&mut app, "tool-closed-holdings")?;
    app.wait_for("Closed fund")?;
    app.press("Closed fund")?;
    app.wait_for("text:持仓详情")?;
    app.wait_for("text:累计实现收益")?;
    app.wait_for("text:CNY +10.00")?;
    assert!(!app.shows("id:extension-action-holding-update-price"));
    Ok(())
}
