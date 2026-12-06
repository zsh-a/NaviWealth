//! Assets answers what the recorded ledger says the owner owns. Account
//! details and balance observations use the same journal as Today/Records.
pub(crate) mod account_data;
pub(crate) mod allocation;
mod allocation_flow;
pub(crate) mod current;
mod editor;
mod foot;
mod lifecycle;
mod mini;
mod overview;
mod overview_parts;
mod summary;
mod trend;
pub use allocation::allocation_page;
pub use lifecycle::archived_accounts_page;
#[cfg(feature = "extensions")]
pub(crate) use lifecycle::archived_rows;
#[cfg(feature = "extensions")]
pub(crate) use overview::ask_to_add;
pub use overview::assets_tab;
#[cfg(feature = "extensions")]
pub(crate) use trend::history_page_with_window;
pub use trend::{history_page, snapshots_page};

use crate::{
    data::{clock, finance},
    domain::meal::Day,
    i18n::s,
    nav::{self, Route},
    ui::{
        Btn, Icon, Type, Typo, color, icon, space,
        surface::{hairline, row_button},
        toast::toast_view,
    },
};
use navi_finance::{
    account::{Account, AccountKind, defaults},
    assets,
    journal::{self, Transaction},
};
use nsh_base::nav_page;
use nsh_core::{element::NavPage, prelude::*};

/// Shared Instrument headline money figure: quiet currency & decimals on one
/// baseline with a light Display integer, exposed as one accessible value.
pub(crate) fn money_hero(
    value: i64,
    currency: navi_finance::currency::Currency,
) -> impl IntoElement {
    money_hero_wide(i128::from(value), currency)
}

pub(crate) fn money_hero_wide(
    value: i128,
    currency: navi_finance::currency::Currency,
) -> impl IntoElement {
    let written = crate::ui::currency::grouped_wide(value);
    let (whole, fraction) = written.split_once('.').expect("money decimals");
    let prefix = if currency == navi_finance::currency::Currency::CNY {
        "¥".to_owned()
    } else {
        format!("{} ", currency.code())
    };
    let whole_str = whole.trim_start_matches('-').to_owned();
    let long_whole = whole_str.len() >= 10;
    view()
        .flex_row()
        .items_baseline()
        .min_w(px(0.0))
        .accessible(true)
        .label(move || crate::ui::currency::format_wide(value, currency))
        .child((value < 0).then(|| {
            text("−")
                .typo(Type::Figure)
                .font_weight(FontWeight::LIGHT)
                .text_color(color::BODY)
                .mr(px(2.0))
        }))
        .child(
            text(prefix)
                .typo(Type::Figure)
                .font_weight(FontWeight::LIGHT)
                .text_color(color::MUTED)
                .mr(px(2.0)),
        )
        .child(
            text(whole_str)
                .typo(Type::Display)
                .min_w(px(0.0))
                .flex_shrink(1.0_f32)
                .number_of_lines(1)
                .shrink_to_fit(0.45)
                .tabular_nums()
                .text_color(color::INK),
        )
        .child(
            text(format!(".{fraction}"))
                .typo(if long_whole {
                    Type::Subhead
                } else {
                    Type::Figure
                })
                .font_weight(FontWeight::LIGHT)
                .flex_shrink_0()
                .number_of_lines(1)
                .tabular_nums()
                .text_color(color::MUTED),
        )
}

pub(super) fn amount_in(
    value: i64,
    style: Type,
    currency: navi_finance::currency::Currency,
) -> impl IntoElement {
    text(crate::ui::currency::format(value, currency))
        .typo(style)
        .number_of_lines(1)
        .shrink_to_fit(0.65)
        .min_w(px(0.0))
        .flex_shrink(1.0_f32)
        .tabular_nums()
        .text_color(color::INK)
}

pub(super) fn asset_group_header(
    label: impl IntoReactive<SharedString>,
    subtotal: Option<String>,
) -> impl IntoElement {
    let stacked = || font_scale() > 1.2 || window().width.0 < 350.0;
    view()
        .pt(px(16.0))
        .pb(px(6.0))
        .border_t(px(crate::ui::surface::HAIRLINE))
        .border_color(color::LINE)
        .flex_row()
        .items_baseline()
        .justify_between()
        .gap_2()
        .style_when(stacked, |s| s.flex_col().items_start().gap(px(2.0)))
        .child(
            text(label)
                .typo(Type::Label)
                .text_color(color::MUTED)
                .role(AccessibilityRole::Header),
        )
        .child(subtotal.map(|total| {
            text(total)
                .typo(Type::Subhead)
                .font_weight(FontWeight::SEMIBOLD)
                .tabular_nums()
                .text_color(color::BODY)
        }))
}

pub(super) fn asset_divider() -> impl IntoElement {
    crate::pages::rows::divider(crate::pages::rows::text_inset(
        crate::pages::rows::ICON_COLUMN,
    ))
}

pub(super) fn account_icon(
    account: &Account,
    purpose: Option<navi_finance::account::AccountPurpose>,
) -> Icon {
    use navi_finance::account::AccountPurpose;
    match purpose {
        Some(AccountPurpose::Bank) => Icon::Bank,
        Some(AccountPurpose::Cash) => Icon::Banknote,
        Some(AccountPurpose::Wallet) => Icon::Wallet,
        Some(AccountPurpose::Brokerage) => Icon::Briefcase,
        Some(AccountPurpose::Credit) => Icon::CreditCard,
        Some(AccountPurpose::Loan) => Icon::Receipt,
        None if account.kind() == AccountKind::Liabilities => Icon::CreditCard,
        None => Icon::Wallet,
    }
}

/// One alignment grid for the account and holding sections, including their spoken status.
/// Dividers sit between rows (never trailing) and align with the row title.
pub(super) fn asset_row(
    name: String,
    amount: String,
    status: String,
    show_status: bool,
    glyph: Icon,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    asset_row_detailed(
        name,
        amount,
        None,
        status,
        show_status,
        color::MUTED,
        glyph,
        press,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn asset_row_detailed(
    name: String,
    amount: String,
    trailing_caption: Option<String>,
    status: String,
    show_status: bool,
    status_tint: AdaptiveColor,
    glyph: Icon,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    let label = match &trailing_caption {
        Some(extra) => format!("{name}, {amount}, {status}, {extra}"),
        None => format!("{name}, {amount}, {status}"),
    };
    let long_amount = amount.chars().count() >= 18
        || trailing_caption
            .as_ref()
            .is_some_and(|c| c.chars().count() >= 26);
    let stacked = move || font_scale() > 1.2 || window().width.0 < 350.0 || long_amount;
    row_button(press)
        .accessibility_label(move || Some(label.clone().into()))
        .mx(px(-crate::pages::rows::PRESS_BLEED))
        .px(px(crate::pages::rows::PRESS_BLEED))
        .py(px(12.0))
        .rounded(px(crate::ui::radius::FIELD))
        .min_h(px(62.0))
        .gap(px(14.0))
        .child(
            view()
                .w(px(crate::pages::rows::ICON_COLUMN))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .child(icon(glyph, 20.0, color::MUTED)),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap_3()
                .style_when(stacked, |s| s.flex_col().items_start().gap_1())
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(2.0))
                        .style_when(stacked, |s| s.w_full().flex_grow(0.0).basis(auto()))
                        .child(text(name).typo(Type::Headline).text_color(color::INK))
                        .child(
                            show_status
                                .then(|| text(status).typo(Type::Caption).text_color(status_tint)),
                        ),
                )
                .child(
                    view()
                        .items_end()
                        .gap(px(2.0))
                        .min_w(px(0.0))
                        .style_when(stacked, |s| s.w_full().items_start())
                        .child(
                            text(amount)
                                .test_id("asset-row-value")
                                .style_when(stacked, |s| s.w_full())
                                .typo(Type::Headline)
                                .text_color(color::INK)
                                .tabular_nums()
                                .number_of_lines(1)
                                .shrink_to_fit(0.65)
                                .min_w(px(0.0)),
                        )
                        .child(trailing_caption.map(|extra| {
                            text(extra)
                                .typo(Type::Caption)
                                .tabular_nums()
                                .text_color(color::MUTED)
                                .number_of_lines(1)
                                .shrink_to_fit(0.75)
                                .min_w(px(0.0))
                        })),
                ),
        )
        .child(icon(Icon::ChevronRight, 15.0, color::FAINT))
}

fn opening_action() -> &'static str {
    crate::i18n::catalog::copy("Set opening balance", "填写起始余额")
}

fn backfill_row(open: impl Fn() + 'static) -> impl IntoElement {
    let stacked = || font_scale() > 1.2 || window().width.0 < 350.0;
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .style_when(stacked, |s| s.flex_col().items_start().gap_1())
        .child(
            text(|| {
                crate::i18n::catalog::copy(
                    "No opening balance before first transaction",
                    "首笔流水前未设起始余额",
                )
            })
            .flex_1()
            .style_when(stacked, |s| s.flex_grow(0.0).basis(auto()))
            .typo(Type::Subhead)
            .text_color(color::MUTED),
        )
        .child(
            row_button(open)
                .min_h(px(48.0))
                .px_2()
                .mx(px(-8.0))
                .rounded(px(crate::ui::radius::FIELD))
                .child(
                    text(opening_action())
                        .typo(Type::Subhead)
                        .text_color(color::ACCENT_INK),
                ),
        )
}

/// A task-only native route from an extension detail. The existing guarded
/// editor owns all forms, previews, writes and dismissal; the feature page
/// remains below it and receives the exact committed account identity on Back.
#[cfg(feature = "extensions")]
pub(crate) fn account_task_page(id: &str, task: crate::nav::AccountTask) -> NavPage {
    use crate::nav::AccountTask;
    let old = id.to_owned();
    let own = signal(Account::parse(id).expect("validated account task"));
    let open = signal(true);
    let finish = move || nav::finish_account_task(&old, own.get_untracked().as_str());
    let editor = match task {
        AccountTask::EditAccount => {
            editor::account_editor_after_close(open, own, finish).into_element()
        }
        AccountTask::CheckBalance | AccountTask::BackfillOpening => {
            let account = own.get_untracked();
            let initial_opening = editor::opening_date(&account).is_some()
                && !account_data::observed(
                    &account,
                    &finance::transactions_snapshot(),
                    &finance::checks_snapshot(),
                    clock::today().0,
                );
            let opening = signal(task == AccountTask::BackfillOpening || initial_opening);
            editor::balance_editor_after_close(open, own, opening, finish).into_element()
        }
    };
    nav_page()
        .title(move || own.with(|account| account.name().to_owned()))
        .header_visible(false)
        .status_bar(super::parts::status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(editor),
        )
}

pub fn account_page(name: &str, check_on_open: bool) -> NavPage {
    let own = signal(Account::parse(name).expect("account route created from a valid account"));
    let archived = computed(move || finance::archived_accounts().contains(&own.get()));
    let balance = signal(check_on_open && !archived.get_untracked());
    let opening_mode =
        signal(check_on_open && editor::opening_date(&own.get_untracked()).is_some());
    let needs_opening = computed(move || {
        let account = own.get();
        let today = clock::today().0;
        !account_data::observed(
            &account,
            &finance::transactions_snapshot(),
            &finance::checks_snapshot(),
            today,
        )
    });
    let rename = signal(false);
    let transaction = crate::pages::finance::record_signal();
    let shown = signal(50usize);
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    crate::preview::balance_opened(balance);
    nav_page()
        .title(move || own.with(|a| a.name().to_owned()))
        .header_visible(false)
        .status_bar(super::parts::status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(super::parts::top_bar(
                    move || own.with(|a| a.name().to_owned().into()),
                    nav::pop,
                    Some(
                        crate::ui::toolbar::ToolbarIcon::new(Icon::Pencil, || {
                            s().edit_account.into()
                        })
                        .on_press(move || rename.set(true))
                        .into_element(),
                    ),
                ))
                .child(
                    scroll().flex_1().child(
                        view()
                            .px(px(space::GUTTER))
                            .pb_safe_area_plus(px(90.0))
                            .gap_6()
                            .child(
                                view()
                                    .gap_3()
                                    .pt_4()
                                    .child(dynamic(move || {
                                        let a = own.get();
                                        let entries = finance::transactions_snapshot();
                                        let today = clock::today().0;
                                        let purpose = finance::account_purpose(&a);
                                        let Ok(observation) = account_data::observation(&a, &entries, &finance::checks_snapshot(), today) else {
                                            return text(crate::i18n::catalog::copy("Balance unavailable", "余额暂不可用")).typo(Type::Body).text_color(color::CAUTION).into_element();
                                        };
                                        let series = observation.trend.iter().filter_map(|(_, value)| value.map(|value| value as f64 / 100.0)).collect::<Vec<_>>();
                                        let last_check = observation.checked_day;
                                        let change = observation.change_30d.map(|delta| {
                                            let written = crate::ui::currency::format_wide(delta, a.currency());
                                            let written = if delta > 0 { format!("+{written}") } else { written };
                                            let sign = delta.signum() as i64;
                                            let tone = if a.kind() == AccountKind::Liabilities { -sign } else { sign };
                                            (written, tone)
                                        });
                                        let flat = series.windows(2).all(|w| w[0] == w[1]);
                                        view()
                                            .gap_3()
                                            .child(crate::pages::detail_kit::identity(
                                                account_icon(&a, purpose),
                                                a.name().to_owned(),
                                                format!(
                                                    "{} · {}",
                                                    crate::ui::account_purpose::description(&a, purpose),
                                                    a.currency()
                                                ),
                                            ))
                                            .child(if let Some(balance) = observation.balance {
                                                view()
                                                    .gap(px(4.0))
                                                    .child(
                                                        text(if a.kind() == AccountKind::Liabilities {
                                                            s().account_debt
                                                        } else {
                                                            s().account_balance
                                                        })
                                                        .typo(Type::Caption)
                                                        .text_color(color::MUTED),
                                                    )
                                                    .child(money_hero(balance, a.currency()))
                                                    .child(crate::pages::detail_kit::change_line(
                                                        if change.is_some() { crate::i18n::catalog::copy("vs 30 days ago", "较 30 天前").to_owned() } else { crate::i18n::catalog::copy("No 30-day comparison", "暂无 30 天前对比").to_owned() },
                                                        change,
                                                        last_check.map(|d| {
                                                            format!(
                                                                "{} {}",
                                                                crate::i18n::catalog::copy("checked", "核对于"),
                                                                s().short_date(Day(d))
                                                            )
                                                        }),
                                                    ))
                                                    .into_element()
                                            } else {
                                                text(crate::i18n::catalog::copy(
                                                    "Opening balance not set",
                                                    "未设置起始余额",
                                                ))
                                                .typo(Type::Title)
                                                .text_color(color::INK)
                                                .pt_1()
                                                .into_element()
                                            })
                                            .children((!flat).then(|| crate::pages::detail_kit::sparkline(series)).flatten())
                                            .into_element()
                                    }))
                                    .child(when(
                                        move || !archived.get(),
                                        move || {
                                            view()
                                                .flex_row()
                                                .style_when(|| font_scale() > 1.2, |s| s.flex_col())
                                                .gap_3()
                                                .child(crate::pages::detail_kit::action(
                                                    Icon::Check,
                                                    move || {
                                                        if needs_opening.get() {
                                                            opening_action().into()
                                                        } else {
                                                            s().check_balance.into()
                                                        }
                                                    },
                                                    true,
                                                    move || {
                                                        opening_mode.set(needs_opening.get_untracked() && editor::opening_date(&own.get_untracked()).is_some());
                                                        balance.set(true);
                                                    },
                                                ))
                                                .child(crate::pages::detail_kit::action(
                                                    Icon::Conversation,
                                                    || crate::i18n::catalog::copy("Record", "记一笔").into(),
                                                    false,
                                                    move || {
                                                        crate::pages::assistant::ask(&format!(
                                                            "{} ",
                                                            own.get_untracked().name()
                                                        ))
                                                    },
                                                ))
                                        },
                                    ))
                                    .child(when(
                                        move || archived.get(),
                                        move || lifecycle::account_action(own, || {}),
                                    )),
                            )
                            .child(dynamic(move || {
                                let a = own.get();
                                let entries = finance::transactions_snapshot();
                                let checks = finance::checks_snapshot();
                                let observation = account_data::observation(&a, &entries, &checks, clock::today().0);
                                let opening = match &observation {
                                    Ok(obs) => obs.opening.map_or_else(|| crate::i18n::catalog::copy("Not set", "未设置").to_owned(), |(day,amount)| format!("{} · {}", crate::ui::currency::format(amount, a.currency()), s().short_date(Day(day)))),
                                    Err(_) => crate::i18n::catalog::copy("Unavailable", "暂不可用").to_owned(),
                                };
                                let last = account_data::checks(&a, &checks, clock::today().0).first().map_or_else(|| crate::i18n::catalog::copy("Never", "从未").to_owned(), |c| s().short_date(Day(c.day)));
                                untracked(move || {
                                    crate::pages::detail_kit::facts(
                                        crate::i18n::catalog::copy("Info", "信息"),
                                        vec![
                                            (crate::i18n::catalog::copy("Opening balance", "期初余额").into(), opening),
                                            (
                                                crate::i18n::catalog::copy("Balance source", "余额来源").into(),
                                                crate::i18n::catalog::copy(
                                                    "From the ledger; check differences go to equity",
                                                    "由流水推导，核对差额计入权益",
                                                )
                                                .into(),
                                            ),
                                            (crate::i18n::catalog::copy("Last check", "上次核对").into(), last),
                                        ],
                                    )
                                    .into_element()
                                })
                            }))
                            .children(account_extensions(own))
                            .child(when(
                                        move || !needs_opening.get(),
                                        move || {
                                            dynamic(move || {
                                                if archived.get()
                                                    || editor::opening_date(&own.get()).is_none()
                                                {
                                                    return check_history(own, transaction);
                                                }
                                                backfill_row(move || {
                                                    opening_mode.set(true);
                                                    balance.set(true);
                                                })
                                                .into_element()
                                            })
                                        },
                                    ))
                            .child(
                                crate::ui::surface::card()
                                    .px(px(space::CARD))
                                    .pt_3()
                                    .pb_2()
                                    .gap_2()
                                    .child(crate::ui::surface::section_header(
                                        || s().account_activity,
                                        None,
                                    ))
                                    .child(dynamic(move || {
                                        let a = own.get();
                                        let all_entries = finance::transactions_snapshot();
                                        let mut entries = account_data::activity(&a, &all_entries, clock::today().0).into_iter().cloned().collect::<Vec<_>>();
                                        let more = entries.len() > shown.get();
                                        entries.truncate(shown.get());
                                        let last_index = entries.len().saturating_sub(1);
                                        untracked(move || {
                                            if entries.is_empty() {
                                                return text(|| s().account_activity_empty)
                                                    .typo(Type::Body)
                                                    .text_color(color::MUTED)
                                                    .py_2()
                                                    .into_element();
                                            }
                                            view()
                                                .children(entries.into_iter().enumerate().map(
                                                    |(index, t)| {
                                                        let id = t.id.clone();
                                                        let (amount, spoken_amount) = match account_data::amount(&t, &a) {
                                                            Ok(value) => (crate::ui::currency::signed(value, a.currency()), crate::ui::currency::format(value, a.currency())),
                                                            Err(_) => {
                                                                let unavailable = crate::i18n::catalog::copy("Unavailable", "暂不可用").to_owned();
                                                                (unavailable.clone(), unavailable)
                                                            }
                                                        };
                                                        let caption = format!(
                                                            "{} · {}",
                                                            s().long_date(Day(t.at.date())),
                                                            t.note
                                                        );
                                                        let title =
                                                            super::finance::transaction_title(&t);
                                                        let label = format!("{title}, {spoken_amount}");
                                                        view()
                                                            .child(
                                                                row_button(move || {
                                                                    transaction
                                                                        .set(Some(id.clone()))
                                                                })
                                                                .accessibility_label(move || {
                                                                    Some(label.clone().into())
                                                                })
                                                                .mx(px(
                                                                    -crate::pages::rows::PRESS_BLEED,
                                                                ))
                                                                .px(px(
                                                                    crate::pages::rows::PRESS_BLEED,
                                                                ))
                                                                .py_3()
                                                                .rounded(px(
                                                                    crate::ui::radius::FIELD,
                                                                ))
                                                                .gap_3()
                                                                .child(
                                                                    view()
                                                                        .flex_1()
                                                                        .min_w(px(0.0))
                                                                        .gap(px(2.0))
                                                                        .child(
                                                                            text(title)
                                                                                .typo(
                                                                                    Type::Headline,
                                                                                )
                                                                                .text_color(
                                                                                    color::INK,
                                                                                )
                                                                                .number_of_lines(1),
                                                                        )
                                                                        .child(
                                                                            text(
                                                                                caption
                                                                                    .trim_end_matches(
                                                                                        " · ",
                                                                                    )
                                                                                    .to_owned(),
                                                                            )
                                                                            .typo(Type::Caption)
                                                                            .text_color(
                                                                                color::MUTED,
                                                                            )
                                                                            .number_of_lines(1),
                                                                        ),
                                                                )
                                                                .child(
                                                                    text(amount)
                                                                    .typo(Type::Headline)
                                                                    .number_of_lines(1)
                                                                    .shrink_to_fit(0.65)
                                                                    .tabular_nums()
                                                                    .text_color(color::INK),
                                                                )
                                                                .child(icon(
                                                                    Icon::ChevronRight,
                                                                    15.0,
                                                                    color::FAINT,
                                                                )),
                                                            )
                                                            .child(
                                                                (index < last_index)
                                                                    .then(|| hairline(0.0)),
                                                            )
                                                    },
                                                ))
                                                .child(more.then(|| {
                                                    view().pt_3().child(
                                                        Btn::secondary()
                                                            .label(|| s().show_earlier.into())
                                                            .on_press(move || {
                                                                shown.update(|n| *n += 50)
                                                            }),
                                                    )
                                                }))
                                                .into_element()
                                        })
                                    })),
                            ),
                    ),
                )
                .child(
                    view()
                        .absolute()
                        .inset_0()
                        .pointer_events(PointerEvents::BoxNone)
                        .style_when(
                            move || balance.get() || rename.get() || transaction.get().is_some(),
                            |s| s.hidden(),
                        )
                        .child(toast_view(|| 24.0)),
                )
                .child(editor::account_editor(rename, own))
                .child(editor::balance_editor(balance, own, opening_mode))
                ,
        )
}

fn latest_checked_day(
    checks: &[navi_finance::repository::BalanceCheck],
    account: &Account,
) -> Option<Day> {
    checks
        .iter()
        .filter(|c| &c.account == account && c.day <= clock::today().0)
        .map(|c| Day(c.day))
        .max()
}

fn checked_through(day: Day) -> String {
    s().checked_through(day, day.0.year() != clock::today().0.year())
}

/// Each saved check has an observation, including matches that did not post
/// anything. Its original difference lives in the linked posting; recomputing
/// today's journal at the historical date would include subsequent backfills.
fn check_history(own: Signal<Account>, entry: Signal<Option<String>>) -> AnyElement {
    let open = signal(false);
    let shown = signal(20usize);
    dynamic(move || {
        let account = own.get();
        let checks = finance::checks_snapshot();
        let Some(latest) = latest_checked_day(&checks, &account) else {
            return text(s().account_unchecked)
                .typo(Type::Subhead)
                .text_color(color::MUTED)
                .into_element();
        };
        nsh_base::collapsible()
            .open(open)
            .gap_2()
            .child(
                crate::ui::surface::disclosure(open, move || checked_through(latest).into())
                    .accessibility_label(move || {
                        let title =
                            crate::i18n::catalog::copy("Balance check history", "余额核对历史");
                        Some(format!("{title}, {}", checked_through(latest)).into())
                    }),
            )
            .content(dynamic(move || {
                let account = account.clone();
                let checks = checks.clone();
                dynamic(move || {
                    let txs = finance::transactions_snapshot();
                    let linked = txs
                        .iter()
                        .map(|t| (t.id.as_str(), t))
                        .collect::<std::collections::HashMap<_, _>>();
                    let limit = shown.get();
                    let mut rows = account_data::checks(&account, &checks, clock::today().0);
                    let more = rows.len() > limit;
                    rows.truncate(limit);
                    view()
                        .children(
                            rows.into_iter()
                                .map(|c| check_row(c, linked.get(c.id.as_str()).copied(), entry)),
                        )
                        .child(more.then(|| {
                            Btn::secondary()
                                .label(|| s().show_earlier.into())
                                .on_press(move || shown.update(|n| *n += 20))
                        }))
                })
            }))
            .into_element()
    })
    .into_element()
}

fn check_row(
    check: &navi_finance::repository::BalanceCheck,
    transaction: Option<&Transaction>,
    entry: Signal<Option<String>>,
) -> AnyElement {
    use crate::i18n::catalog::copy;
    let account = &check.account;
    let observation = account_data::check_amount(check)
        .map(|value| crate::ui::currency::format(value, account.currency()))
        .unwrap_or_else(|_| copy("Unavailable", "暂不可用").to_owned());
    let effective = s().long_date(Day(check.day));
    let time = clock::clock_time(
        check.checked_at.hour() as u8,
        check.checked_at.minute() as u8,
    );
    let stamp = if check.checked_at.date() == check.day {
        format!("{effective} · {time}")
    } else {
        format!(
            "{effective} · {} {} {time}",
            copy("Checked", "核对于"),
            s().axis_date(Day(check.checked_at.date()), true)
        )
    };
    let outcome = account_data::check_outcome(check, transaction, clock::today().0);
    let (linked, outcome) = match outcome {
        Ok(account_data::CheckOutcome::Adjusted { entry, minor }) => (
            Some(entry),
            format!(
                "{} {}",
                balance_title(entry).unwrap_or(s().balance_adjustment),
                crate::ui::currency::signed(minor, account.currency())
            ),
        ),
        Ok(account_data::CheckOutcome::Matched) => {
            (None, copy("Matched at the time", "核对时相符").to_owned())
        }
        _ => (
            None,
            copy("Original correction unavailable", "原核对凭证不可用").to_owned(),
        ),
    };
    let label = format!("{stamp}, {observation}, {outcome}");
    let scaled = || font_scale() > 1.2 || window().width.0 < 350.0;
    let summary = view()
        .flex_1()
        .min_w(px(0.0))
        .gap_1()
        .child(
            text(stamp)
                .typo(Type::Caption)
                .text_color(color::MUTED)
                .tabular_nums(),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .style_when(scaled, |s| s.flex_col().items_start())
                .child(
                    text(observation)
                        .typo(Type::Figure)
                        .text_color(color::INK)
                        .tabular_nums(),
                )
                .child(
                    text(outcome)
                        .typo(Type::Subhead)
                        .text_color(color::BODY)
                        .tabular_nums(),
                ),
        );
    let row = if let Some(t) = linked {
        let id = t.id.clone();
        row_button(move || entry.set(Some(id.clone())))
            .accessibility_label(Some(label.into()))
            .mx(px(-crate::pages::rows::PRESS_BLEED))
            .px(px(crate::pages::rows::PRESS_BLEED))
            .rounded(px(crate::ui::radius::FIELD))
            .min_h(px(48.0))
            .py_2()
            .gap_2()
            .child(summary)
            .child(icon(Icon::ChevronRight, 15.0, color::FAINT))
            .into_element()
    } else {
        view().py_2().child(summary).into_element()
    };
    view().child(row).child(hairline(0.0)).into_element()
}

pub(super) fn balance_title(t: &Transaction) -> Option<&'static str> {
    if t.postings
        .iter()
        .any(|p| p.account == defaults::opening().in_currency(p.account.currency()))
    {
        Some(s().opening_balance)
    } else if t
        .postings
        .iter()
        .any(|p| p.account == defaults::adjustment().in_currency(p.account.currency()))
    {
        Some(s().balance_adjustment)
    } else {
        None
    }
}

/// Balance entries remain readable from Today/Records as well as an account.
pub(super) fn balance_entry(t: Transaction, open: Signal<Option<String>>) -> AnyElement {
    let error = signal(None::<String>);
    let asking = signal(false);
    let removed = t.clone();
    let own = t.own_postings().next().map(|p| p.account.clone());
    let header = view()
        .flex_row()
        .items_center()
        .child(
            text(balance_title(&t).unwrap_or(s().transactions))
                .typo(Type::Title)
                .text_color(color::INK)
                .flex_1()
                .min_w(px(0.0)),
        )
        .child(
            Btn::ghost()
                .label(|| s().undo.into())
                .disabled(move || asking.get())
                .on_press(move || {
                    super::finance::confirm_delete(removed.clone(), open, error, asking)
                })
                .accessibility_label(|| Some(s().revoke_balance.into())),
        )
        .child(
            Btn::ghost()
                .label(|| s().close.into())
                .disabled(move || asking.get())
                .on_press(move || open.set(None)),
        );
    let body = view()
        .gap_4()
        .child(
            text(s().long_date(Day(t.at.date())))
                .typo(Type::Body)
                .text_color(color::MUTED),
        )
        .children(t.own_postings().map(|p| {
            view()
                .gap_2()
                .child(
                    text(p.account.name().to_owned())
                        .typo(Type::Headline)
                        .text_color(color::INK),
                )
                .child(amount_in(
                    assets::displayed(&p.account, p.amount),
                    Type::Lead,
                    p.account.currency(),
                ))
        }))
        .child(
            text(|| s().balance_readonly)
                .typo(Type::Body)
                .text_color(color::MUTED),
        );
    let action = view()
        .gap_2()
        .child(crate::ui::field::note(
            move || error.get().map(Into::into),
            || true,
        ))
        .child(
            Btn::primary()
                .label(|| s().view_account.into())
                .disabled(move || asking.get())
                .on_press(move || {
                    open.set(None);
                    if let Some(a) = &own {
                        nav::push(Route::Account(a.to_string()));
                    }
                }),
        );
    crate::ui::sheet::fitted_task_sheet(
        move || open.get().is_some(),
        move || {
            if !asking.get_untracked() {
                open.set(None);
            }
        },
        header,
        body,
        action,
    )
    .into_element()
}

fn account_extensions(own: Signal<Account>) -> Option<AnyElement> {
    #[cfg(feature = "extensions")]
    return Some(crate::ui::ext_view::mounted_slot(
        navi_extensions::Slot::AccountDetails,
        move || navi_extensions::Scope::Account {
            id: own.with(|a| a.to_string()),
        },
        None,
    ));
    #[cfg(not(feature = "extensions"))]
    {
        let _ = own;
        None
    }
}
