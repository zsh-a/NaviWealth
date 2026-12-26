//! Native holding edits and receipts; the selected extension owns its detail page.
mod editor;
mod lookup;
mod receipt;
use crate::{
    features::finance::{catalog, ledger as finance},
    i18n::s,
    ui::{Type, Typo, color, toast::show_toast},
};
pub(crate) use editor::{add_trade_host, open_add_trade, open_purchase, trade_edit_editor};
use navi_finance::holdings::{self, Kind, Security};
use nsh_base::alert_dialog;
use nsh_core::prelude::*;
pub(crate) use receipt::trade_receipt;

pub(crate) fn kind_label(kind: Kind) -> &'static str {
    crate::features::records::record_labels::holding_kind_label(kind, s())
}

pub(crate) fn failure(error: &holdings::Error) -> &'static str {
    match error {
        holdings::Error::Oversell => s().holding_oversell,
        holdings::Error::Cash => s().holding_cash_error,
        holdings::Error::Duplicate => s().holding_duplicate,
        holdings::Error::Invalid | holdings::Error::Overflow => s().holding_error,
        _ => s().error_transaction_storage,
    }
}
pub(crate) fn pair(
    label: impl IntoReactive<SharedString>,
    value: impl IntoReactive<SharedString>,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_baseline()
        .gap_3()
        .child(
            text(label)
                .typo(Type::Body)
                .text_color(color::muted())
                .flex_1(),
        )
        .child(
            text(value)
                .typo(Type::Headline)
                .tabular_nums()
                .text_color(color::ink()),
        )
}

/// One owner-confirmed catalog link path for the native chooser. The selected listing is not written on tap.
fn confirm_listing(
    security: Security,
    entry: navi_finance::catalog::Entry,
    valid: impl Fn() -> bool + 'static,
    completed: impl FnOnce(Option<Result<(), String>>) + 'static,
) {
    let binding = entry.binding(&security.id);
    let answer = alert_dialog()
        .title(crate::i18n::catalog::confirm())
        .description(format!(
            "{} · {} · {} · {}\n{}",
            entry.name(),
            crate::i18n::catalog::market(&entry.market),
            entry.symbol,
            entry.currency,
            crate::i18n::catalog::body()
        ))
        .cancel("cancel", s().cancel)
        .action("bind", crate::i18n::catalog::confirm())
        .show();
    spawn(async move {
        let accepted = answer
            .await
            .is_ok_and(|r| r.action.as_deref() == Some("bind"));
        if !valid() {
            return;
        }
        completed(accepted.then(|| catalog::bind(&binding)));
    });
}

/// Standalone native tasks preserve the invoking feature page. No duplicate
/// holding page or chart/network watcher is mounted behind the editor.
pub(crate) fn holding_task(
    id: &str,
    task: &crate::shell::nav::HoldingTask,
    serial: u64,
    finish: impl Fn() + Copy + 'static,
) -> AnyElement {
    use crate::shell::nav::HoldingTask;
    let available = {
        let book = finance::holdings_snapshot();
        book.securities.iter().any(|security| security.id == id)
            && match task {
                HoldingTask::OpenTrade { trade } => book
                    .trades
                    .iter()
                    .any(|entry| entry.id == *trade && entry.security == id),
                _ => true,
            }
    };
    if !available {
        show_toast(
            crate::i18n::catalog::copy(
                "This holding or trade is unavailable.",
                "该持仓或交易已不可用。",
            ),
            None,
        );
        spawn(async move {
            next_frame().await;
            finish();
        });
        return view().into_element();
    }
    let id = stored(id.to_owned());
    let security = move || {
        id.with(|id| {
            finance::holdings_snapshot()
                .securities
                .iter()
                .find(|security| &security.id == id)
                .cloned()
        })
    };
    match task {
        HoldingTask::EditHolding => {
            let link = signal(false);
            let linking = signal(false);
            view()
                .child(editor::holding_editor_after_close(
                    signal(true),
                    security,
                    link,
                    move || {
                        if link.get_untracked() {
                            linking.set(true);
                        } else {
                            finish();
                        }
                    },
                ))
                .child(when(
                    move || linking.get(),
                    move || binding_task(security, serial, finish),
                ))
                .into_element()
        }
        HoldingTask::UpdatePrice { day } => {
            editor::price_editor_after_close(signal(true), security, *day, finish).into_element()
        }
        HoldingTask::BindListing => binding_task(security, serial, finish),
        HoldingTask::OpenTrade { trade } => {
            let receipt = signal(Some(trade.clone()));
            let pending_edit = signal(None::<holdings::Trade>);
            let edit_trade = signal(None::<holdings::Trade>);
            view()
                .child(crate::ui::sheet::retained_after_close(
                    move || receipt.get(),
                    move |chosen| {
                        trade_receipt(
                            &chosen,
                            move || receipt.set(None),
                            move |trade| {
                                pending_edit.set(Some(trade));
                                receipt.set(None);
                            },
                        )
                    },
                    move || {
                        if let Some(trade) = pending_edit.get_untracked() {
                            pending_edit.set(None);
                            edit_trade.set(Some(trade));
                        } else {
                            finish();
                        }
                    },
                ))
                .child(editor::trade_edit_editor_after_close(edit_trade, finish))
                .into_element()
        }
    }
}

fn binding_task(
    security: impl Fn() -> Option<Security> + Copy + 'static,
    serial: u64,
    finish: impl Fn() + Copy + 'static,
) -> AnyElement {
    // The picker closes before committing the explicit listing confirmation.
    // A failed binding leaves the actual holding page visible and retryable.
    let picker = signal(true);
    let closed = signal(false);
    let awaiting = signal(false);
    let selected = move |entry| {
        let Some(sec) = security() else {
            return;
        };
        awaiting.set(true);
        confirm_listing(
            sec,
            entry,
            move || crate::shell::presentation::task_active(serial),
            move |result| {
                awaiting.set(false);
                if let Some(Err(cause)) = result {
                    log::warn!("holding binding failed: {cause}");
                    show_toast(crate::i18n::catalog::bind_failed(), None);
                }
                if closed.get_untracked() {
                    finish();
                }
            },
        );
    };
    crate::features::finance::ui::security_picker::selector_after_close(
        picker,
        selected,
        move || {
            closed.set(true);
            if !awaiting.get_untracked() {
                finish();
            }
        },
    )
    .into_element()
}
