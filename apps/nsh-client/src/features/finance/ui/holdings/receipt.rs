use super::*;
use crate::{
    i18n::catalog::copy,
    ui::{
        Btn, Icon,
        field::note,
        sheet::{SheetMode, sheet_header, task_sheet},
    },
};
use navi_health::meal::Day;
use std::rc::Rc;

fn offer_trade_undo(removed: holdings::Trade, files: Vec<String>, retry: bool) {
    let message = if retry {
        s().error_transaction_restore
    } else {
        s().trade_deleted
    };
    show_toast(
        message,
        Some((
            if retry { s().try_again } else { s().undo }.into(),
            Rc::new(move || match finance::restore_trade(&removed, &files) {
                Ok(()) => {}
                Err(holdings::Error::Sql(_) | holdings::Error::Ledger(_)) => {
                    offer_trade_undo(removed.clone(), files.clone(), true);
                }
                Err(_) => {
                    show_toast(
                        copy(
                            "Could not restore trade because the holding or account changed.",
                            "持仓或账户已变化，无法撤销删除。",
                        ),
                        None,
                    );
                }
            }),
        )),
    );
}

pub(crate) fn trade_receipt(
    id: &str,
    close: impl Fn() + Copy + 'static,
    edit: impl Fn(holdings::Trade) + Copy + 'static,
) -> AnyElement {
    let book = finance::holdings();
    let Some(t) = book.trades.iter().find(|t| t.id == id).cloned() else {
        return view().into_element();
    };
    let sec = book.securities.iter().find(|s| s.id == t.security).unwrap();
    let error = signal(None::<String>);
    let open = signal(true);
    let close = move || {
        open.set(false);
        close();
    };
    let kind = t.kind;
    let header = sheet_header(
        move || kind_label(kind).into(),
        None,
        || s().close.into(),
        close,
    );
    let mut rows = Vec::new();
    if t.kind == Kind::Dividend {
        rows.push((
            s().dividend_amount.into(),
            crate::features::finance::ui::currency::format(t.amount, sec.currency()),
        ));
    } else {
        rows.push((s().quantity.into(), holdings::format_units(t.quantity)));
        rows.push((
            s().trade_price.into(),
            crate::features::finance::ui::currency::unit_price(t.price, sec.currency()),
        ));
    }
    rows.push((
        s().fee.into(),
        crate::features::finance::ui::currency::format(t.fee, sec.currency()),
    ));
    if let Some(cash) = &t.cash {
        rows.push((s().cash_account.into(), cash.name().to_owned()));
    }
    let for_edit = t.clone();
    let for_delete = t.clone();
    let asking = signal(false);
    let body = view()
        .gap_3()
        .child(crate::features::records::ui::gallery::editor(
            "transaction",
            format!("trade:{}", t.id),
        ))
        .child(crate::shell::components::detail_kit::identity(
            Icon::Chart,
            sec.name.clone(),
            s().long_date(Day(t.at.date())),
        ))
        .child(crate::shell::components::detail_kit::facts(
            copy("Details", "详情"),
            rows,
        ))
        .child(crate::shell::components::detail_kit::delete_action(
            || s().remove_trade.into(),
            move || asking.get(),
            move || {
                if asking.get_untracked() {
                    return;
                }
                asking.set(true);
                let removed = for_delete.clone();
                spawn(async move {
                    if crate::ui::confirm::destructive(
                        s().holding_delete_title,
                        s().holding_delete_body,
                        s().cancel,
                        s().remove_trade,
                    )
                    .await
                    {
                        match finance::remove_trade(&removed.id) {
                            Ok(files) => {
                                close();
                                offer_trade_undo(removed, files, false);
                            }
                            Err(e) => {
                                log::error!("holdings: delete failed: {e}");
                                error.set(Some(failure(&e).into()));
                            }
                        }
                    }
                    asking.try_set(false);
                });
            },
        ));
    let action = view()
        .gap_2()
        .child(note(move || error.get().map(Into::into), || true))
        .child(
            Btn::secondary()
                .label(|| copy("Edit trade", "编辑交易").into())
                .disabled(move || asking.get())
                .on_press(move || {
                    open.set(false);
                    edit(for_edit.clone());
                }),
        );
    task_sheet(
        move || open.get(),
        close,
        || SheetMode::Detail,
        header,
        body,
        action,
    )
    .into_element()
}
