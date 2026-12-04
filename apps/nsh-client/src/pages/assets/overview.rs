//! The asset overview is a scan of current values. History and maintenance
//! have explicit entries so neither interrupts the account/position list.
use super::overview_parts::*;
use super::summary::net_summary;
use super::*;
use crate::{
    i18n::catalog::copy,
    ui::{
        sheet::{
            action_menu_group, action_menu_row, fitted_task_sheet, sheet_header,
            task_host_with_keyboard,
        },
        toolbar::ToolbarPill,
    },
};

#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Menu,
    Account,
    Holding,
}

pub fn assets_tab() -> impl IntoElement {
    let menu = signal(false);
    let create = signal(false);
    let holding = signal(None::<String>);
    let panel = signal(Panel::Menu);
    let typing_account = signal(true);
    let sheet_open = move || {
        (menu.get() || create.get() || holding.with(Option::is_some))
            && nav::tab() == nav::Tab::Assets
            && nav::open().is_empty()
    };
    let finish = move || {
        batch(|| {
            menu.set(false);
            create.set(false);
            holding.set(None);
        })
    };
    effect(move || {
        // Keep the last panel mounted while the sheet animates out. Only a
        // task entered through Manage has a menu to return to.
        if create.get() {
            panel.set(Panel::Account);
        } else if holding.with(Option::is_some) {
            panel.set(Panel::Holding);
        } else if menu.get() {
            panel.set(Panel::Menu);
        }
    });
    let list = element_ref();
    let seen = stored(untracked(|| nav::retap_count(nav::Tab::Assets)));
    effect(move || {
        let count = nav::retap_count(nav::Tab::Assets);
        if count != seen.replace(count) {
            list.scroll_to(
                nsh_core::geometry::Point {
                    x: px(0.0),
                    y: px(0.0),
                },
                !untracked(reduce_motion),
            );
        }
    });
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    crate::preview::assets_opened(menu, holding);
    view()
        .flex_1()
        .relative()
        .child(
            scroll().flex_1().element_ref(&list).child(
                view()
                    .px(px(space::GUTTER))
                    .pt_safe_area_plus(px(12.0))
                    .pb(move || px(crate::pages::home::dock_top_inset() + 28.0))
                    .gap_5()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .child(
                                text(|| s().assets)
                                    .typo(Type::LargeTitle)
                                    .text_color(color::INK)
                                    .flex_1()
                                    .role(AccessibilityRole::Header),
                            )
                            .child(
                                ToolbarPill::new(|| s().manage_assets.into())
                                    .icon(Icon::List)
                                    .accessibility_label(|| s().manage_assets.into())
                                    .on_press(move || menu.set(true)),
                            ),
                    )
                    .child(dynamic(move || {
                        let accounts: Vec<_> = finance::accounts()
                            .into_iter()
                            .filter(Account::is_cash)
                            .collect();
                        let entries = finance::transactions_snapshot();
                        let portfolio = finance::holdings_snapshot();
                        let checks = finance::checks_snapshot();
                        let archived = finance::archived_accounts();
                        let rates = finance::rates_snapshot();
                        let today = clock::today();
                        let overview = super::current::get();
                        untracked(move || {
                            if accounts.iter().all(|a| archived.contains(a))
                                && entries.is_empty()
                                && checks.is_empty()
                                && portfolio.securities.is_empty()
                            {
                                return crate::ui::feedback::empty_state(Icon::Wallet, || {
                                    s().assets_empty.into()
                                })
                                .body(|| {
                                    copy(
                                        "Add a cash account or holding to track net worth automatically.",
                                        "添加资金账户或投资持仓后，净资产会自动汇总。",
                                    )
                                    .into()
                                })
                                .action(
                                    view()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            Btn::primary()
                                                .label(|| s().add_account.into())
                                                .on_press(move || {
                                                    create.set(true);
                                                }),
                                        )
                                        .child(
                                            Btn::ghost().label(|| s().add_holding.into()).on_press(
                                                move || {
                                                    holding.set(Some(String::new()));
                                                },
                                            ),
                                        ),
                                )
                                .into_element();
                            }
                            let Some(overview) = overview else {
                                return view()
                                    .gap_3()
                                    .py_4()
                                    .child(
                                        text(crate::i18n::statement_import::copy(
                                            "Valuation unavailable",
                                            "估值暂不可用",
                                        ))
                                        .typo(Type::Headline)
                                        .text_color(color::DANGER),
                                    )
                                    .child(
                                        text(copy(
                                            "Check recorded prices and exchange rates to resolve invalid values.",
                                            "请前往「价格与汇率」检查已记录的价格或汇率数据。",
                                        ))
                                        .typo(Type::Subhead)
                                        .text_color(color::MUTED),
                                    )
                                    .child(
                                        Btn::secondary()
                                            .label(|| {
                                                super::super::prices_and_rates::title().into()
                                            })
                                            .on_press(|| nav::push(Route::PricesAndRates(None))),
                                    )
                                    .into_element();
                            };
                            let has_values = !overview.balances.is_empty()
                                || !checks.is_empty()
                                || !portfolio.securities.is_empty();
                            view()
                                .gap_5()
                                .child(if has_values {
                                    net_summary(
                                        overview.clone(),
                                        super::trend::NetWorthHistory::load(
                                            &entries, &portfolio, &rates, today,
                                        ),
                                    )
                                    .into_element()
                                } else {
                                    view()
                                        .pt_1()
                                        .gap(px(4.0))
                                        .child(
                                            text(|| s().portfolio_net)
                                                .typo(Type::Caption)
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(color::MUTED),
                                        )
                                        .child(
                                            text("—")
                                                .typo(Type::Display)
                                                .text_color(color::MUTED),
                                        )
                                        .child(
                                            text(|| {
                                                copy(
                                                    "Set an opening balance on an account below to calculate net worth.",
                                                    "在下方账户填写起始余额后，净资产会自动汇总。",
                                                )
                                            })
                                            .typo(Type::Subhead)
                                            .text_color(color::MUTED),
                                        )
                                        .into_element()
                                })
                                .child(account_group(
                                    AccountKind::Assets,
                                    &accounts,
                                    &overview.balances,
                                    &checks,
                                    &archived,
                                    &rates,
                                    today,
                                    &overview.excluded,
                                    &overview.cash_subtotal,
                                ))
                                .child(overview.has_open_holdings.then(|| {
                                    super::super::holdings::section(
                                        overview.holdings_subtotal.display(),
                                    )
                                }))
                                .child(account_group(
                                    AccountKind::Liabilities,
                                    &accounts,
                                    &overview.balances,
                                    &checks,
                                    &archived,
                                    &rates,
                                    today,
                                    &overview.excluded,
                                    &overview.debt_subtotal,
                                ))
                                .into_element()
                        })
                    })),
            ),
        )
        // Subtle status-bar dissolve so scrolled numerals never collide with system icons.
        .child(
            view()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(move || px(safe_area().top.0 + 14.0))
                .bg_linear_to_b()
                .gradient_from(color::CANVAS)
                .gradient_to(color::CANVAS.opacity(0.0))
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
        )
        .child(task_host_with_keyboard(
            sheet_open,
            finish,
            move || panel.get() == Panel::Account && typing_account.get(),
            move || {
                dynamic(move || {
                    let panel = panel.get();
                    untracked(move || match panel {
                        Panel::Account => {
                            editor::account_task(create, None, typing_account, finish)
                                .into_element()
                        }
                        Panel::Holding => {
                            super::super::holdings::trade_task(holding, finish).into_element()
                        }
                        Panel::Menu => fitted_task_sheet(
                            sheet_open,
                            finish,
                            sheet_header(
                                || s().manage_assets.into(),
                                None,
                                || s().close.into(),
                                finish,
                            ),
                            view()
                                .gap_4()
                                .child(action_menu_group(
                                    || copy("Add", "添加"),
                                    vec![
                                        action_menu_row(
                                            Icon::Wallet,
                                            || s().add_account,
                                            Some(|| s().manage_add_account_note),
                                            None,
                                            move || create.set(true),
                                        ),
                                        action_menu_row(
                                            Icon::Plus,
                                            || s().add_holding,
                                            Some(|| s().manage_add_holding_note),
                                            None,
                                            move || holding.set(Some(String::new())),
                                        ),
                                    ],
                                ))
                                .child(hairline(0.0))
                                .child(dynamic(move || {
                                    let archived = finance::archived_accounts().len();
                                    let closed = super::super::holdings::closed_holdings().len();
                                    let price_alerts = super::current::get()
                                        .map(|o| o.excluded.len() + o.at_cost.len())
                                        .filter(|&n| n > 0);
                                    untracked(move || {
                                        let mut rows = vec![action_menu_row(
                                            Icon::Chart,
                                            super::super::prices_and_rates::title,
                                            None,
                                            price_alerts,
                                            || nav::push(Route::PricesAndRates(None)),
                                        )];
                                        if archived > 0 {
                                            rows.push(action_menu_row(
                                                Icon::Archive,
                                                lifecycle::archived_title,
                                                None,
                                                Some(archived),
                                                || nav::push(Route::ArchivedAccounts),
                                            ));
                                        }
                                        if closed > 0 {
                                            rows.push(action_menu_row(
                                                Icon::List,
                                                || s().closed_holdings,
                                                None,
                                                Some(closed),
                                                || nav::push(Route::ClosedHoldings),
                                            ));
                                        }
                                        action_menu_group(
                                            || copy("Prices & archives", "价格与归档"),
                                            rows,
                                        )
                                    })
                                })),
                            view(),
                        )
                        .into_element(),
                    })
                })
                .into_element()
            },
        ))
}
