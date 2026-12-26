//! Native actions of an account, security or history page: the pair pinned
//! under the thumb and the rare ones in the title bar.
use super::*;
use crate::{
    features::finance::{self, ledger, portfolio::account as account_data},
    ui::toolbar::{ToolbarIcon, more_menu},
};
use navi_extensions::{
    AccountAction, AssetHistoryAction, AssetHistoryPeriod, Command, HoldingAction, HoldingPeriod,
    RecordTrade, Scope,
};
use std::rc::Rc;

pub(super) fn run_object(owner: &str, scope: Scope, command: Command) {
    if let Err(error) =
        extensions::bridge::native_pages::run_command(owner.to_owned(), scope, command)
    {
        crate::ui::toast::show_toast(error, None);
    }
}

/// Following a listing is one press away on every security page.
pub(super) fn follow_button(id: String) -> AnyElement {
    let watched = finance::catalog::watched().contains(&id);
    let (glyph, label) = if watched {
        (Icon::StarFilled, copy("Remove from watchlist", "移出自选"))
    } else {
        (Icon::Star, copy("Add to watchlist", "加入自选"))
    };
    ToolbarIcon::new(glyph, move || label.into())
        .on_press(move || finance::ui::investments::toggle(&id))
        .accessibility_state(move || AccessibilityState {
            selected: watched,
            ..Default::default()
        })
        .test_id("extension-action-holding-watch")
        .into_element()
}

fn holding_runner(
    owner: String,
    scope: Scope,
    id: String,
) -> impl Fn(HoldingAction) + Clone + 'static {
    move |target| {
        let id = id.clone();
        run_object(&owner, scope.clone(), Command::HoldingAction { id, target })
    }
}

/// Units held today, and whether the security was ever traded.
fn held(id: &str) -> (i64, bool) {
    let book = ledger::holdings_snapshot();
    let units = book
        .securities
        .iter()
        .find(|security| security.id == id)
        .and_then(|security| book.position(security, clock::today().0).ok())
        .map_or(0, |position| position.quantity);
    (units, book.trades.iter().any(|trade| trade.security == id))
}

/// Everything about a security that is not an everyday action.
pub(super) fn holding_menu(owner: String, scope: Scope, id: String) -> AnyElement {
    let bound = crate::features::finance::catalog::bindings()
        .iter()
        .any(|binding| binding.security == id);
    // A sold-out position has nothing left to value.
    let (units, traded) = held(&id);
    let today = clock::today().to_string();
    let run = holding_runner(owner.clone(), scope.clone(), id);
    let act = move |target: HoldingAction| -> Rc<dyn Fn()> {
        let run = run.clone();
        Rc::new(move || run(target.clone()))
    };
    let mut rows = vec![(
        Icon::Bell,
        copy("Remind me", "提醒我"),
        "extension-action-price-alert",
        act(HoldingAction::Alert {}),
    )];
    if units > 0 || !traded {
        rows.push((
            Icon::Chart,
            copy("Update price", "更新价格"),
            "extension-action-holding-update-price",
            act(HoldingAction::UpdatePrice { day: today }),
        ));
    }
    if units > 0 {
        rows.push((
            Icon::Swap,
            copy("Share adjustment", "份额变动"),
            "extension-action-share-change",
            act(HoldingAction::ShareChange {}),
        ));
    }
    // The mounted provider owns the selected day and its source history.
    if let Scope::Feature { route, params } = &scope
        && extensions::get(&owner).is_some_and(|ext| {
            ext.manifest()
                .route(route, params)
                .is_ok_and(|page| page.toolbar.contains(&navi_extensions::ToolbarAction::More))
        })
    {
        rows.push((
            Icon::List,
            copy("Price sources and history", "价格来源与历史"),
            "extension-action-price-sources",
            Rc::new(move || {
                extensions::bridge::native_pages::feature_input(
                    &owner,
                    &scope,
                    navi_extensions::ToolbarAction::More,
                )
            }),
        ));
    }
    if bound {
        rows.push((
            Icon::Refresh,
            copy("Fill price history", "补全历史行情"),
            "extension-action-price-refresh",
            act(HoldingAction::RefreshPrices {
                period: HoldingPeriod::All,
            }),
        ));
    }
    rows.extend([
        (
            Icon::Bookmark,
            copy("Investment notes", "投资笔记"),
            "extension-action-investment-journal",
            act(HoldingAction::Journal {}),
        ),
        (
            Icon::Pencil,
            copy("Edit security", "编辑标的"),
            "extension-action-holding-edit",
            act(HoldingAction::EditHolding {}),
        ),
    ]);
    more_menu("extension-action-holding-more", rows)
}

pub(super) fn history_menu(owner: String, scope: Scope) -> AnyElement {
    let mut rows: Vec<crate::ui::toolbar::MenuRow> = Vec::new();
    if let Scope::Feature { route, params } = &scope
        && extensions::get(&owner).is_some_and(|ext| {
            ext.granted
                .contains(&navi_extensions::Permission::ReadPortfolio)
                && ext
                    .manifest()
                    .route(route, params)
                    .is_ok_and(|page| page.toolbar.contains(&navi_extensions::ToolbarAction::More))
        })
    {
        let id = owner.clone();
        let origin = scope.clone();
        rows.push((
            Icon::Chart,
            copy("Allocation targets", "配置目标"),
            "extension-action-target-edit",
            Rc::new(move || {
                extensions::bridge::native_pages::feature_input(
                    &id,
                    &origin,
                    navi_extensions::ToolbarAction::More,
                )
            }),
        ));
    }
    rows.push((
        Icon::Refresh,
        copy("Fill price history", "补全历史行情"),
        "extension-action-history-refresh",
        Rc::new(move || {
            run_object(
                &owner,
                scope.clone(),
                Command::AssetHistoryAction {
                    range: None,
                    currency: Default::default(),
                    target: AssetHistoryAction::Refresh {
                        period: AssetHistoryPeriod::All,
                    },
                },
            )
        }),
    ));
    more_menu("extension-action-history-more", rows)
}

// The page scrolls above this safe-area inset, never behind the buttons.
fn asset_footer(content: impl IntoElement) -> AnyElement {
    view()
        .flex_shrink_0()
        .px(px(space::GUTTER))
        .pt_2()
        .pb_safe_area_plus(px(12.0))
        .child(
            view()
                .p_1()
                .rounded_full()
                .style_with(crate::ui::material::floating)
                .child(content),
        )
        .into_element()
}

/// Allow both actions to grow to the same height if a long label wraps.
fn footer_pair(first: nsh_base::ButtonElement, second: nsh_base::ButtonElement) -> AnyElement {
    let side = |button: nsh_base::ButtonElement| button.flex_1().min_w(px(0.0)).px_2().py_2();
    asset_footer(
        view()
            .flex_row()
            .items_stretch()
            .gap_2()
            .child(side(first))
            .child(side(second)),
    )
}

pub(super) fn holding_footer(owner: String, scope: Scope, id: String) -> AnyElement {
    let (units, _) = held(&id);
    let buy = holding_runner(owner, scope, id);
    let sell = buy.clone();
    // These record a trade already made elsewhere; the label says so.
    let buying = Btn::primary()
        .label(|| copy("Record buy", "记买入").into())
        .on_press(move || {
            buy(HoldingAction::Record {
                kind: RecordTrade::Buy,
            })
        })
        .test_id("extension-action-holding-record");
    if units <= 0 {
        return asset_footer(buying);
    }
    footer_pair(
        buying,
        Btn::tonal()
            .label(|| copy("Record sell", "记卖出").into())
            .on_press(move || {
                sell(HoldingAction::Record {
                    kind: RecordTrade::Sell,
                })
            })
            .test_id("extension-action-holding-record-sell"),
    )
}

/// An archived account is only read.
pub(super) fn account_footer(owner: String, scope: Scope, id: String) -> Option<AnyElement> {
    let account = navi_finance::account::Account::parse(&id).ok()?;
    if ledger::archived_accounts().contains(&account) {
        return None;
    }
    let started = ledger::checks_snapshot()
        .iter()
        .any(|check| check.account == account)
        || ledger::transactions_snapshot()
            .iter()
            .any(|entry| account_data::touches(entry, &account));
    let debt = account.kind() == navi_finance::account::AccountKind::Liabilities;
    let run = move |target| {
        run_object(
            &owner,
            scope.clone(),
            Command::AccountAction {
                id: id.clone(),
                target,
            },
        )
    };
    let check = run.clone();
    Some(footer_pair(
        Btn::tonal()
            .label(move || {
                if started {
                    copy("Check balance", "核对余额").into()
                } else {
                    copy("Set opening balance", "设置起始余额").into()
                }
            })
            .on_press(move || check(AccountAction::CheckBalance {}))
            .test_id("extension-action-account-check-balance"),
        Btn::primary()
            .label(move || {
                if debt {
                    copy("Repay", "还款").into()
                } else {
                    copy("Record", "记一笔").into()
                }
            })
            .on_press(move || run(AccountAction::Record {}))
            .test_id("extension-action-account-record"),
    ))
}
