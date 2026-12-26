use super::*;
use crate::{
    i18n::catalog::copy,
    ui::{
        Icon, IconBtn,
        field::note,
        sheet::{SheetMode, task_sheet},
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
    let book = finance::holdings_snapshot();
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
    let asking = signal(false);
    let tools = crate::features::records::ui::detail::RecordTools::new(
        "transaction",
        format!("trade:{}", t.id),
    )
    .photos_allowed(!kind.changes_shares());
    let for_edit = t.clone();
    let name = sec.name.clone();
    let when = format!("{} · {}", kind_label(kind), s().long_date(Day(t.at.date())));
    let header = tools.header(
        move || name.clone().into(),
        move || when.clone().into(),
        Some(
            IconBtn::new(Icon::Pencil, || copy("Edit trade", "编辑交易").into()).on_press(
                move || {
                    if !asking.get_untracked() {
                        open.set(false);
                        edit(for_edit.clone());
                    }
                },
            ),
        ),
        close,
    );
    let mut rows = Vec::new();
    if kind.changes_shares() {
        rows.push((
            if kind.removes_shares() {
                copy("Shares removed", "减少份额")
            } else {
                copy("Shares added", "增加份额")
            }
            .into(),
            holdings::format_units(t.quantity),
        ));
        if let Kind::Shares {
            prior_price: Some(price),
            ..
        } = kind
        {
            rows.push((
                copy("Price before adjustment", "变动前手动价").into(),
                crate::features::finance::ui::currency::unit_price(price, sec.currency()),
            ));
        }
    } else if t.kind == Kind::Dividend {
        rows.push((
            s().dividend_amount.into(),
            crate::features::finance::ui::currency::format(t.amount, sec.currency()),
        ));
    } else {
        rows.push((s().quantity.into(), holdings::format_units(t.quantity)));
        rows.push((
            if kind == Kind::Opening {
                copy("Unit cost", "单位成本")
            } else {
                s().trade_price
            }
            .into(),
            crate::features::finance::ui::currency::unit_price(t.price, sec.currency()),
        ));
    }
    if t.fee != 0 {
        rows.push((
            s().fee.into(),
            crate::features::finance::ui::currency::format(t.fee, sec.currency()),
        ));
    }
    if let Some(cash) = &t.cash {
        rows.push((s().cash_account.into(), cash.name().to_owned()));
    }
    let for_delete = t.clone();
    let body = view()
        .gap_3()
        .child(crate::shell::components::detail_kit::facts("", rows));
    let delete = move || {
        let for_delete = for_delete.clone();
        crate::shell::components::detail_kit::menu_delete(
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
        )
    };
    let action = note(move || error.get().map(Into::into), || true);
    task_sheet(
        move || open.get(),
        move || tools.back(close),
        || SheetMode::Detail,
        header,
        tools.body(body, delete, close),
        action,
    )
    .into_element()
}
