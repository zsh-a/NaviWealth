//! Assets answers what the recorded ledger says the owner owns. Account
//! details and balance observations use the same journal as Today/Records.
pub(crate) mod account_data;
pub(crate) mod allocation;
pub(crate) mod current;
mod editor;
pub(crate) use editor::{
    create_account_host, open_create_account, open_repay_account, repay_account_host,
};
mod lifecycle;
#[cfg(feature = "extensions")]
pub(crate) use lifecycle::archived_rows;

use crate::{
    data::{clock, finance},
    domain::meal::Day,
    i18n::s,
    nav::Route,
    ui::{Btn, Type, Typo, color},
};
use navi_finance::{
    account::{Account, AccountKind, defaults},
    assets,
    journal::{self, Transaction},
};
use nsh_core::prelude::*;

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
pub(crate) fn account_task(
    id: &str,
    task: crate::nav::AccountTask,
    closed: impl Fn(&str) + Copy + 'static,
) -> AnyElement {
    use crate::nav::AccountTask;
    let own = signal(Account::parse(id).expect("validated account task"));
    let open = signal(true);
    let finish = move || closed(own.get_untracked().as_str());
    match task {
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
    }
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
    let kind = balance_title(&t).unwrap_or(s().transactions);
    let close = move || {
        if !asking.get_untracked() {
            open.set(None);
        }
    };
    let header =
        crate::ui::sheet::sheet_header(move || kind.into(), None, || s().close.into(), close);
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
        )
        .child(crate::pages::detail_kit::delete_action(
            || s().revoke_balance.into(),
            move || asking.get(),
            move || super::finance::confirm_delete(removed.clone(), open, error, asking),
        ));
    let record = stored(t.id.clone());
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
                    if let Some(a) = &own {
                        crate::presentation::follow(
                            crate::presentation::Detail::Transaction(record.get()),
                            crate::presentation::Link::Page(Route::Account(a.to_string())),
                            close,
                        );
                    }
                }),
        );
    crate::ui::sheet::track_record_scroll();
    crate::ui::sheet::task_sheet(
        move || open.get().is_some(),
        close,
        || crate::ui::sheet::SheetMode::Detail,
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
