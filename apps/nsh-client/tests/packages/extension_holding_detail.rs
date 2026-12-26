//! Selected holding detail: real exact price and trade histories, native tasks.
use crate::common;
use common::*;
use navi_finance::{
    account::Account,
    holdings::{self, Kind, Quote, Security, Trade, store},
    repository,
};

fn manager(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Today")?;
    app.open_extension_manager()
}

fn choose_asset(app: &mut Headless) -> Result<(), String> {
    app.press_ready("text:资产概览")
}

fn back_to_assets(app: &mut Headless) -> Result<(), String> {
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Assets")
}

fn action(app: &mut Headless, action: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{action}");
    tab::press(app, "pane-assets", &selector)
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
        "manifest":{"id":"holding-contributor","name":"Holding contributor","version":"1.0.0","api":"4","slots":["holding-details"],"permissions":["read-portfolio","read-holding-details"]},
        "script":r#"import {element,text,append,insert,component,prop,bindProp} from "nsh:rt";
import {signal,effect} from "nsh";
import {Button} from "nsh/base";
import {NativePages} from "naviwealth/native";
function label(value){const node=element("text");append(node,text(value));return node;}
function button(title,onPress,accessibilityLabel=title){return component(Button,{onPress,accessibilityLabel,get children(){return label(title)}});}
function view(render){const root=element("view");insert(root,render);return root;}
function data(props){const source=signal(null);NativePages.data(props.extension,props.scope).then(value=>source.set(value));return ()=>source()?.().data;}
export function Contribution(props){
  const source=data(props),result=signal("");
  effect(()=>{const d=source();if(!d)return;
    if(!d.permissions.includes("read-portfolio")||!d.permissions.includes("read-holding-details")){result.set("Holding contribution hidden");return;}
    NativePages.query(props.extension,props.scope,{type:"holding-detail",id:props.scope.id,period:"month",trades:{offset:0,limit:1},prices:{offset:0,limit:1}}).then(value=>result.set("Holding contribution "+value.holding.id),()=>result.set(""));
  });
  return view(()=>label(result()));
}"#}).to_string().into_bytes();
    pick_extension_source(&mut app, "holding.nshpkg", &child);
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-holding-contributor")?;
    app.press_ready("text:Holding contributor")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Accounts, holdings and valuations")?;
    assert_eq!(
        db.query_row(
            "SELECT COUNT(*) FROM ext_grants WHERE ext='holding-contributor' AND granted=1",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
    app.press_ready("label:Back")?;
    choose_asset(&mut app)?;
    assert_eq!(db.query_row("SELECT count(*) FROM ext_grants WHERE ext='asset-overview' AND permission='read-holding-details'",[], |r| r.get::<_, i64>(0)).unwrap(),0);
    app.press_ready("Disable")?;
    back_to_assets(&mut app)?;
    app.wait_for("id:provider-unavailable")?;
    assert!(!app.shows("id:extension-action-holding-more"));
    manager(&mut app)?;
    choose_asset(&mut app)?;
    app.press_ready("Enable")?;
    back_to_assets(&mut app)?;
    app.wait_for("Index fund")?;
    action(&mut app, "holding-0")?;
    app.wait_for("id:native-assets-holding")?;
    assert!(app.screen().layout_nodes().iter().any(|node| {
        node.test_id.as_deref() == Some("page-title")
            && node
                .text
                .as_ref()
                .is_some_and(|text| text.text.text == "Index fund")
    }));
    app.wait_for("label:CNY 200.00")?;
    app.wait_for("text:Holding contribution fund-open")?;
    app.wait_for("id:price-value >> text:¥20")?;
    app.wait_for("id:price-inspector")?;
    let holding_chart = |app: &mut Headless| -> Result<nsh_testing::LayoutNode, String> {
        let nodes = app.screen().layout_nodes();
        let page = nodes
            .iter()
            .find(|node| !node.hidden && node.test_id.as_deref() == Some("native-assets-holding"))
            .ok_or("holding page missing")?;
        nodes
            .iter()
            .find(|node| {
                if node.hidden || node.test_id.as_deref() != Some("price-explorer") {
                    return false;
                }
                let mut parent = node.parent;
                while let Some(ancestor) = nodes.iter().find(|candidate| candidate.id == parent) {
                    if ancestor.id == page.id {
                        return true;
                    }
                    parent = ancestor.parent;
                }
                false
            })
            .cloned()
            .ok_or_else(|| "holding price chart missing".into())
    };
    let initial_chart = holding_chart(&mut app)?;
    assert!(!app.shows("Closed fund"));
    app.wait_for("id:holding-trades")?;
    action(&mut app, "holding-trades-more")?;
    app.wait_for("id:extension-action-holding-trade-8")?;
    app.wait_for("id:extension-action-holding-trade-0")?;
    assert!(
        !app.screen()
            .matches("id:extension-action-holding-prices-more")?
    );
    common::tab::scroll_until(
        &mut app,
        "id:holding-trades",
        "id:extension-action-holding-trade-8",
        nsh_core::geometry::Points(450.0),
        8,
    )?;
    let retained_chart = holding_chart(&mut app)?;
    assert_eq!(
        initial_chart.id, retained_chart.id,
        "holding chart was remounted"
    );
    assert_eq!(initial_chart.bounds.size, retained_chart.bounds.size);
    common::tab::scroll_until(
        &mut app,
        "id:holding-trades",
        "id:extension-control-price-period-year",
        nsh_core::geometry::Points(-450.0),
        8,
    )?;
    app.press_ready("id:extension-control-price-period-year")?;
    app.wait_for("text:/^since /")?;
    app.wait_for("id:price-change")?;
    // Manual prices alone have no candles to offer.
    assert!(!app.shows("id:extension-action-price-toggle"));
    action(&mut app, "holding-trade-0")?;
    app.wait_for("Edit trade")?;
    app.press_ready("id:record-edit")?;
    app.wait_for("label:Dividend amount")?;
    app.clear_ready("label:Dividend amount")?;
    app.type_ready("label:Dividend amount", "2")?;
    app.press_ready("Save changes")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("id:native-assets-holding")?;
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
    app.press_ready("id:record-more")?;
    app.press_sheet_action("text:Delete trade")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("id:native-assets-holding")?;
    assert_eq!(
        store::load(&db)
            .unwrap()
            .position(&security, today().0)
            .unwrap()
            .dividends,
        800
    );
    app.press_ready("Undo")?;
    app.wait_for("id:native-assets-holding")?;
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
    app.press_ready("Cancel")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("id:native-assets-holding")?;
    action(&mut app, "holding-more")?;
    action(&mut app, "holding-update-price")?;
    app.wait_for("label:Price")?;
    app.press_ready("Cancel")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("label:CNY 200.00")?;
    action(&mut app, "holding-more")?;
    action(&mut app, "holding-update-price")?;
    app.wait_for("label:Price")?;
    app.clear_ready("label:Price")?;
    app.type_ready("label:Price", "22")?;
    app.press_ready("task-sheet >> text:Update price")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("label:CNY 220.00")?;
    action(&mut app, "holding-more")?;
    action(&mut app, "holding-edit")?;
    app.wait_for("label:Name or code")?;
    app.clear_ready("label:Name or code")?;
    app.type_ready("label:Name or code", "Long-term index")?;
    app.press_ready("Save changes")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:Long-term index")?;
    assert!(app.screen().layout_nodes().iter().any(|node| {
        node.test_id.as_deref() == Some("page-title")
            && node
                .text
                .as_ref()
                .is_some_and(|text| text.text.text == "Long-term index")
    }));
    app.wait_for("text:Holding contribution fund-open")?;
    action(&mut app, "holding-record")?;
    app.wait_for("text:Save trade")?;
    app.press_ready("text:Record via AI")?;
    app.wait_for("label:Message")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Long-term index ")
    );
    app.press_ready("label:Back")?;
    app.wait_for("id:native-assets-holding")?;
    // Its neighbour opens the same editor already set to a sale.
    action(&mut app, "holding-record-sell")?;
    app.type_ready("label:Quantity", "1")?;
    app.type_ready("label:Unit price", "12")?;
    app.press_ready("text:Save trade")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("id:extension-action-holding-trade-0 >> text:Sell")?;
    app.press_ready("label:Back")?;
    app.wait_for("Long-term index")?;
    app.press_ready("id:extension-control-asset-section-holdings")?;
    action(&mut app, "closed-holdings")?;
    app.wait_for("Closed fund")?;
    action(&mut app, "closed-holding-0")?;
    app.wait_for("id:native-assets-holding")?;
    app.wait_for("text:Total realized gain")?;
    app.wait_for("text:+¥10.00")?;
    // Nothing is left to sell or to value.
    app.wait_for("id:extension-action-holding-record")?;
    assert!(!app.shows("id:extension-action-holding-record-sell"));
    action(&mut app, "holding-more")?;
    app.wait_for("id:extension-action-investment-journal")?;
    assert!(!app.shows("id:extension-action-holding-update-price"));
    Ok(())
}

#[test]
fn watch_and_journal_are_separate_from_the_underlying_trades() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = seed(dir.path());
    let trades = store::load(&db).unwrap().trades;
    let (mut app, _) = start_in(Some(dir.path()), vec![], None);
    app.press_ready("label:Assets")?;
    action(&mut app, "holding-0")?;
    app.wait_for("id:native-assets-holding")?;
    app.press_ready("label:Add to watchlist")?;
    app.wait_for("label:Remove from watchlist")?;
    assert_eq!(
        db.query_row("SELECT security FROM watchlist", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "fund-open"
    );
    action(&mut app, "holding-more")?;
    action(&mut app, "investment-journal")?;
    app.type_ready("label:Investment note", "Review at next earnings")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Keep editing".into()));
    app.back()?;
    app.wait_for("label:Investment note")?;
    assert_eq!(
        app.screen().input_text("label:Investment note")?,
        Some("Review at next earnings")
    );
    app.press_ready("text:Save note")?;
    app.wait_for("text:Review at next earnings")?;
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM investment_notes WHERE security='fund-open'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    app.back()?;
    app.wait_for_gone("task-sheet", GONE)?;
    action(&mut app, "holding-more")?;
    action(&mut app, "price-alert")?;
    app.press_ready("text:5% below cost")?;
    app.wait_for("text:/^As soon as .*versus cost at most -5%$/")?;
    app.press_ready("id:reminder-confirm")?;
    app.wait_for("text:Reminder is on")?;
    app.wait_for_gone("id:reminder-preview", GONE)?;
    app.wait_for("id:extension-action-holding-more")?;
    assert_eq!(store::load(&db).unwrap().trades, trades);
    Ok(())
}

#[test]
fn corporate_action_preview_and_receipt_keep_the_ledger_unchanged() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = seed(dir.path());
    let original = repository::transactions(&db).unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Assets")?;
    action(&mut app, "holding-0")?;
    action(&mut app, "holding-more")?;
    action(&mut app, "share-change")?;
    app.type_ready("label:Shares added", "10")?;
    app.wait_for("text:10 → 20 · Cost unchanged")?;
    app.wait_for("task-sheet >> text:Before change")?;
    app.wait_for("task-sheet >> text:After change")?;
    assert!(!app.shows("label:Settlement account"));
    assert!(
        store::load(&db)
            .unwrap()
            .trades
            .iter()
            .all(|t| !t.kind.changes_shares())
    );
    app.press_ready("text:Save adjustment")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("id:extension-action-holding-trade-0 >> text:Split")?;
    let book = store::load(&db).unwrap();
    let fund = book
        .securities
        .iter()
        .find(|s| s.id == "fund-open")
        .unwrap();
    let p = book.position(fund, today().0).unwrap();
    assert_eq!(
        (p.quantity, p.cost, p.value),
        (20 * holdings::SCALE, 10000, Some(20000))
    );
    assert_eq!(p.valuation_price(), Some(10 * holdings::SCALE));
    app.wait_for("id:extension-action-share-adjusted-price")?;
    assert_eq!(repository::transactions(&db).unwrap(), original);
    action(&mut app, "holding-trade-0")?;
    app.wait_for("task-sheet >> text:Shares added")?;
    app.press_ready("label:Edit trade")?;
    app.clear_ready("label:Shares added")?;
    app.type_ready("label:Shares added", "5")?;
    app.wait_for("text:10 → 15 · Cost unchanged")?;
    app.press_ready("text:Save adjustment")?;
    app.wait_for("text:Share adjustment saved")?;
    app.wait_for_gone("task-sheet", GONE)?;
    let changed = store::load(&db).unwrap().position(fund, today().0).unwrap();
    assert_eq!(
        (changed.quantity, changed.value),
        (15 * holdings::SCALE, Some(20000))
    );

    // If the owner originally entered an ex-split price, only the basis
    // changes. Editing it must not require a spurious quantity or date change.
    action(&mut app, "holding-trade-0")?;
    app.press_ready("label:Edit trade")?;
    app.press_ready("task-sheet >> text:After change")?;
    app.press_ready("text:Save adjustment")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for_gone("id:extension-action-share-adjusted-price", GONE)?;
    let updated = store::load(&db).unwrap().position(fund, today().0).unwrap();
    assert_eq!(
        (updated.quantity, updated.value),
        (15 * holdings::SCALE, Some(30000))
    );
    assert_eq!(repository::transactions(&db).unwrap(), original);
    Ok(())
}
