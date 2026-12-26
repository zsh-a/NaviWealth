//! Assets answers what the recorded ledger says the owner owns. Account
//! details and balance observations use the same journal as Today/Records.
mod editor;
pub(crate) use editor::{
    create_account_host, open_create_account, open_create_debt, open_repay_account,
    repay_account_host,
};
mod lifecycle;
mod plan;

use crate::{
    features::finance::{ledger as finance, portfolio::account as account_data},
    i18n::s,
    infrastructure::clock,
    shell::nav::Route,
    ui::{Btn, Type, Typo, color},
};
use navi_finance::{account::Account, assets, journal::Transaction};
use navi_health::meal::Day;
use nsh_core::prelude::*;

pub(crate) fn amount_in(
    value: i64,
    style: Type,
    currency: navi_finance::currency::Currency,
) -> impl IntoElement {
    crate::features::finance::ui::currency::headline(
        crate::features::finance::ui::currency::format(value, currency),
        style,
        color::ink(),
        0.0,
    )
}

/// A task-only native route from an extension detail. The existing guarded
/// editor owns all forms, previews, writes and dismissal; the feature page
/// remains below it and receives the exact committed account identity on Back.
pub(crate) fn account_task(
    id: &str,
    task: crate::shell::nav::AccountTask,
    closed: impl Fn(&str) + Copy + 'static,
) -> AnyElement {
    use crate::shell::nav::AccountTask;
    let own = signal(Account::parse(id).expect("validated account task"));
    let open = signal(true);
    let finish = move || closed(own.get_untracked().as_str());
    match task {
        AccountTask::ManagePlan => plan::editor(open, own, finish).into_element(),
        AccountTask::EditAccount { proposed_name } => {
            editor::account_editor_after_close(open, own, proposed_name, finish).into_element()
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

pub(crate) fn balance_title(t: &Transaction) -> Option<&'static str> {
    crate::features::records::record_labels::balance_title_for(t, s())
}

/// Balance entries remain readable from Today/Records as well as an account.
pub(crate) fn balance_entry(t: Transaction, open: Signal<Option<String>>) -> AnyElement {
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
    let tools = crate::features::records::ui::detail::RecordTools::new("transaction", t.id.clone());
    let when = s().long_date(Day(t.at.date()));
    let header = tools.header(
        move || kind.into(),
        move || when.clone().into(),
        None,
        close,
    );
    let record = stored(t.id.clone());
    let body = view()
        .gap_4()
        .children(t.own_postings().map(|p| {
            view()
                .gap_2()
                .child(
                    text(p.account.name().to_owned())
                        .typo(Type::Headline)
                        .text_color(color::ink()),
                )
                .child(amount_in(
                    assets::displayed(&p.account, p.amount),
                    Type::Lead,
                    p.account.currency(),
                ))
        }))
        .child(own.map(|account| {
            crate::shell::components::detail_kit::linked_fact(
                s().view_account.to_owned(),
                String::new(),
                move || {
                    if !asking.get_untracked() {
                        crate::shell::presentation::follow(
                            crate::shell::presentation::Detail::Transaction(record.get()),
                            crate::shell::presentation::Link::Page(Route::Account(
                                account.to_string(),
                            )),
                            close,
                        );
                    }
                },
            )
        }))
        .child(
            text(|| s().balance_readonly)
                .typo(Type::Body)
                .text_color(color::muted()),
        );
    let delete = move || {
        let removed = removed.clone();
        crate::shell::components::detail_kit::menu_delete(
            || s().revoke_balance.into(),
            move || asking.get(),
            move || {
                crate::features::finance::ui::transactions::confirm_delete(
                    removed.clone(),
                    open,
                    error,
                    asking,
                )
            },
        )
    };
    let action = crate::ui::field::note(move || error.get().map(Into::into), || true);
    crate::ui::sheet::track_record_scroll();
    crate::ui::sheet::task_sheet(
        move || open.get().is_some(),
        move || tools.back(close),
        || crate::ui::sheet::SheetMode::Detail,
        header,
        tools.body(body, delete, close),
        action,
    )
    .into_element()
}

/// Open the assistant with an unsent addition request. The ordinary draft review owns writes.
pub(crate) fn ask_to_add() {
    crate::features::assistant::ui::ask(crate::i18n::catalog::copy("Add ", "加一个"));
}
