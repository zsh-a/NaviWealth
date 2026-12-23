//! Native actions of an account, security or history page: the pair pinned
//! under the thumb and the rare ones in the title bar.
use super::*;
use crate::{
    features::finance::{self, ledger, portfolio::account as account_data},
    ui::{
        Lift,
        theme::{shadow, size},
        toolbar::ToolbarIcon,
    },
};
use navi_extensions::{
    AccountAction, AssetHistoryAction, AssetHistoryPeriod, Command, HoldingAction, HoldingPeriod,
    RecordTrade, Scope,
};
use nsh_base::{MenuPresentation, menu, menu_item};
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

type Row = (Icon, &'static str, &'static str, Rc<dyn Fn()>);

/// Rare actions of a detail page, behind one button in its title bar.
fn more_menu(test_id: &'static str, rows: Vec<Row>) -> AnyElement {
    menu()
        .presentation(MenuPresentation::Popover)
        .align(nsh_core::overlay::Align::End)
        .offset(px(6.0))
        .margin(px(12.0))
        .popup_style(|s| {
            crate::ui::material::dialog_finish(s)
                .min_w(px(208.0))
                .p(px(6.0))
                .rounded(px(18.0))
                .lift(&shadow::FLOAT)
        })
        .trigger(
            ToolbarIcon::new(Icon::More, || copy("More actions", "更多操作").into())
                .on_press(|| {})
                .test_id(test_id),
        )
        .children(rows.into_iter().map(|(glyph, label, test_id, run)| {
            menu_item()
                .test_id(test_id)
                .accessibility_label(Some(label.into()))
                .on_select(move || run())
                .min_h(px(size::TOUCH))
                .flex_row()
                .items_center()
                .gap_3()
                .px_3()
                .child(crate::ui::icon(glyph, 18.0, color::muted()))
                .child(text(label).typo(Type::Body).text_color(color::ink()))
        }))
        .into_element()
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
    more_menu(
        "extension-action-history-more",
        vec![(
            Icon::Refresh,
            copy("Fill price history", "补全历史行情"),
            "extension-action-history-refresh",
            Rc::new(move || {
                run_object(
                    &owner,
                    scope.clone(),
                    Command::AssetHistoryAction {
                        target: AssetHistoryAction::Refresh {
                            period: AssetHistoryPeriod::All,
                        },
                    },
                )
            }),
        )],
    )
}

/// Allow both actions to grow to the same height if a long label wraps.
fn footer_pair(first: nsh_base::ButtonElement, second: nsh_base::ButtonElement) -> AnyElement {
    let side = |button: nsh_base::ButtonElement| button.flex_1().min_w(px(0.0)).px_2().py_2();
    task_footer(
        view()
            .flex_row()
            .items_stretch()
            .gap_3()
            .child(side(first))
            .child(side(second)),
    )
    .into_element()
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
        return task_footer(buying).into_element();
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
