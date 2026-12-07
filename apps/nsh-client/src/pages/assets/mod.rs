//! Assets answers what the recorded ledger says the owner owns. Account
//! details and balance observations use the same journal as Today/Records.
pub(crate) mod account_data;
pub(crate) mod allocation;
pub(crate) mod current;
mod editor;
mod lifecycle;
#[cfg(feature = "extensions")]
pub(crate) use lifecycle::archived_rows;

use crate::{
    data::{clock, finance},
    domain::meal::Day,
    i18n::s,
    nav::{self, Route},
    ui::{Btn, Type, Typo, color},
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
        .child(crate::ui::surface::viewport().child(editor))
}

pub(super) fn balance_title(t: &Transaction) -> Option<&'static str> {
    balance_title_for(t, s())
}

pub(super) fn balance_title_for(
    t: &Transaction,
    strings: &crate::i18n::Strings,
) -> Option<&'static str> {
    if t.postings
        .iter()
        .any(|p| p.account == defaults::opening().in_currency(p.account.currency()))
    {
        Some(strings.opening_balance)
    } else if t
        .postings
        .iter()
        .any(|p| p.account == defaults::adjustment().in_currency(p.account.currency()))
    {
        Some(strings.balance_adjustment)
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

/// Open the assistant with an unsent addition request. The ordinary draft review owns writes.
#[cfg(feature = "extensions")]
pub(crate) fn ask_to_add() {
    crate::pages::assistant::ask(crate::i18n::catalog::copy("Add ", "加一个"));
}
