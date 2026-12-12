//! Deleting a saved entry: a confirmation naming the record, then Undo that
//! restores it atomically or explains why it cannot.

use std::rc::Rc;

use navi_finance::{journal::Transaction, repository::RemovedTransaction};
use nsh_core::prelude::*;

use super::rows::*;
use crate::{
    features::finance::ledger as finance,
    i18n::s,
    infrastructure::clock,
    ui::{confirm, toast::show_toast},
};

pub(crate) fn confirm_delete(
    entry: Transaction,
    open: Signal<Option<String>>,
    error: Signal<Option<String>>,
    asking: Signal<bool>,
) {
    if asking.get_untracked() {
        return;
    }
    asking.set(true);
    error.set(None);
    dismiss_keyboard();
    spawn(async move {
        let confirmed = confirm_entry(&entry).await;
        asking.set(false);
        if !confirmed || open.get_untracked().as_deref() != Some(entry.id.as_str()) {
            return;
        }
        match finance::remove(&entry) {
            Ok(removed) => {
                open.set(None);
                offer_undo(removed, false);
            }
            Err(cause) => error.set(Some(removal_error(cause).into())),
        }
    });
}

async fn confirm_entry(entry: &Transaction) -> bool {
    let balance = crate::features::finance::ui::assets::balance_title(entry).is_some();
    let accounts = entry
        .own_postings()
        .map(|p| {
            format!(
                "{} · {}",
                crate::features::finance::ui::currency::account_label(&p.account),
                crate::features::finance::ui::currency::format(p.amount, p.account.currency()),
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let summary = format!(
        "{}\n{} · {}\n{}\n\n{}",
        transaction_title(entry),
        s().long_date(navi_health::meal::Day(entry.at.date())),
        clock::clock_time(entry.at.hour() as u8, entry.at.minute() as u8),
        accounts,
        if balance {
            s().revoke_balance_body
        } else {
            s().delete_transaction_body
        },
    );
    let title = if balance {
        s().revoke_balance_title
    } else {
        s().delete_transaction_title
    };
    let cancel = s().cancel;
    let action = if balance {
        s().revoke_balance
    } else {
        s().delete_transaction
    };
    confirm::destructive(title, summary, cancel, action).await
}

fn removal_error(cause: finance::RemovalError) -> &'static str {
    match cause {
        finance::RemovalError::Missing => s().error_transaction_missing,
        finance::RemovalError::Changed => s().error_transaction_changed,
        finance::RemovalError::Unavailable => s().error_transaction_delete,
    }
}

pub(crate) fn request_delete(entry: Transaction) {
    crate::shell::record_actions::confirm_delete(async move {
        if confirm_entry(&entry).await {
            match finance::remove(&entry) {
                Ok(removed) => offer_undo(removed, false),
                Err(cause) => show_toast(removal_error(cause), None),
            }
        }
    });
}

fn offer_undo(removed: RemovedTransaction, retry: bool) {
    let message = if retry {
        s().error_transaction_restore
    } else if crate::features::finance::ui::assets::balance_title(&removed.entry).is_some() {
        s().balance_entry_removed
    } else {
        s().transaction_deleted
    };
    show_toast(
        message,
        Some((
            if retry { s().try_again } else { s().undo }.into(),
            Rc::new(move || match finance::restore_removed(&removed) {
                Ok(()) => {}
                Err(finance::RemovalError::Unavailable) => offer_undo(removed.clone(), true),
                Err(finance::RemovalError::Missing | finance::RemovalError::Changed) => {
                    show_toast(s().error_transaction_undo_changed, None);
                }
            }),
        )),
    );
}
