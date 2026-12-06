//! The asset overview is a scan of current values. History and maintenance
//! have explicit entries so neither interrupts the account/position list.
use super::overview_parts::*;
use super::summary::net_summary;
use super::*;
use crate::{
    i18n::catalog::copy,
    ui::sheet::{
        action_menu_group, action_menu_row, fitted_task_sheet, sheet_header,
        task_host_with_keyboard,
    },
};

pub fn assets_tab() -> impl IntoElement {
    let menu = signal(false);
    let sheet_open = move || menu.get() && nav::tab() == nav::Tab::Assets && nav::open().is_empty();
    let finish = move || menu.set(false);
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
    crate::preview::assets_opened(menu);
    view()
        .flex_1()
        .relative()
        .child(
            scroll()
                .flex_1()
                .element_ref(&list)
                .on_scroll(crate::pages::dock::follow_scroll(nav::Tab::Assets))
                .child(
                view()
                    .px(px(space::GUTTER))
                    .pt_safe_area_plus(px(12.0))
                    .pb(move || px(crate::pages::home::dock_top_inset() + 28.0))
                    .gap_5()
                    .child(crate::pages::home::receding_header(nav::Tab::Assets,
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
                                crate::ui::toolbar::ToolbarIcon::new(Icon::Plus, || {
                                    copy(
                                        "Add an account, holding or statement",
                                        "添加账户、持仓或账单",
                                    )
                                    .into()
                                })
                                .on_press(move || menu.set(true)),
                            ),
                    ))
                    .child(crate::ui::feedback::offline_notice())
                    .child(quote_notice())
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
                                return crate::ui::surface::card().child(crate::ui::feedback::empty_state(Icon::Wallet, || {
                                    s().assets_empty.into()
                                })
                                .body(|| {
                                    copy(
                                        "Net worth comes from your accounts and holdings. Tell AI about a bank card, wallet or cash, or import a statement.",
                                        "净资产由账户与持仓推导。告诉 AI 你的银行卡、钱包或现金，或导入账单。",
                                    )
                                    .into()
                                })
                                .action(
                                    view()
                                        .gap_2()
                                        .child(
                                            Btn::primary()
                                                .label(|| copy("Tell AI to add an account", "告诉 AI 添加账户").into())
                                                .on_press(|| {
                                                    crate::pages::assistant::ask(ask_prefill())
                                                })
                                                .w_full(),
                                        )
                                        .child(
                                            Btn::secondary()
                                                .label(|| {
                                                    crate::i18n::statement_import::title().into()
                                                })
                                                .on_press(|| nav::push(Route::StatementImport))
                                                .w_full(),
                                        ),
                                )
                                ).into_element();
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
                                .child(crate::pages::home::receding_hero(nav::Tab::Assets, if has_values {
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
                                }))
                                // V5: the lists sit together in one glass sheet.
                                .child(
                                    crate::ui::surface::card()
                                        .p(px(space::CARD))
                                        .gap_5()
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
                                .child(super::foot::accounts_foot(archived.len()))
                                .child(overview.has_open_holdings.then(|| {
                                    super::super::holdings::section(
                                        overview.holdings_subtotal.display(),
                                    )
                                }))
                                .child(super::foot::holdings_foot(
                                    overview.has_open_holdings,
                                    accounts.iter().any(|a| {
                                        a.currency() != navi_finance::currency::Currency::CNY
                                    }),
                                    overview.excluded.len() + overview.at_cost.len(),
                                ))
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
                                )),
                                )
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
            || false,
            move || {
                dynamic(move || {
                    untracked(move || {
                        fitted_task_sheet(
                            sheet_open,
                            finish,
                            sheet_header(
                                || copy("Add", "添加").into(),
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
                                            Icon::Conversation,
                                            ask_label,
                                            Some(|| {
                                                copy(
                                                    "An account, a buy or a budget, in one sentence; you confirm the card before it saves",
                                                    "账户、买入或预算，说一句话；确认卡片后才保存",
                                                )
                                            }),
                                            None,
                                            move || {
                                                finish();
                                                crate::pages::assistant::ask(ask_prefill());
                                            },
                                        ),
                                        action_menu_row(
                                            Icon::Receipt,
                                            crate::i18n::statement_import::title,
                                            Some(|| {
                                                copy(
                                                    "From a file; results become a draft to confirm",
                                                    "从文件导入，结果先成为待确认草稿",
                                                )
                                            }),
                                            None,
                                            move || {
                                                finish();
                                                nav::push(Route::StatementImport);
                                            },
                                        ),
                                    ],
                                )),
                            view(),
                        )
                        .into_element()
                    })
                })
                .into_element()
            },
        ))
}

/// The Assets add action: accounts, holdings and trades start as a sentence to the AI.
fn ask_label() -> &'static str {
    copy("Tell AI what to add", "告诉 AI 要添加什么")
}

fn ask_prefill() -> &'static str {
    copy("Add ", "加一个")
}

/// A network operation changes only this status; the saved valuation stays
/// readable and its rows retain their actual observation dates.
fn quote_notice() -> impl IntoElement {
    use crate::data::market::{self, QuoteRefresh};
    dynamic(|| {
        if !network().online() {
            return view().into_element();
        }
        match market::quote_refresh() {
            QuoteRefresh::Loading => {
                let sweep = crate::ui::feedback::shimmer();
                view()
                    .gap_1()
                    .child(
                        text(|| copy("Refreshing prices…", "正在刷新价格…"))
                            .typo(Type::Caption)
                            .text_color(color::MUTED),
                    )
                    .child(crate::ui::feedback::skeleton(None, 4.0, sweep))
                    .into_element()
            }
            QuoteRefresh::Failed => crate::ui::surface::card()
                .px(px(space::CARD))
                .py_2()
                .gap_1()
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(icon(Icon::Alert, 16.0, color::CAUTION))
                        .child(
                            text(|| copy("Price refresh failed", "价格刷新失败"))
                                .typo(Type::Subhead)
                                .text_color(color::CAUTION)
                                .flex_1(),
                        )
                        .child(
                            Btn::tonal()
                                .size(crate::ui::Size::Small)
                                .label(|| copy("Retry", "重试").into())
                                .on_press(market::retry_quotes),
                        ),
                )
                .child(
                    text(|| {
                        copy(
                            "Saved prices are used where available. Check their dates below.",
                            "仍使用已保存的价格（如有）。日期见下方。",
                        )
                    })
                    .typo(Type::Caption)
                    .text_color(color::MUTED),
                )
                .into_element(),
            _ => view().into_element(),
        }
    })
}
