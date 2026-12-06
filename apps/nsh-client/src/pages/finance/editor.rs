//! The record detail sheet and editor for a saved expense, income or
//! transfer, with in-sheet panels and a guarded dismissal.
//! Investment entries open their trade receipt and balance entries their
//! summary instead.

use jiff::civil::Time;
use navi_finance::{
    account::{Account, AccountKind, defaults},
    journal::Source,
    money,
};
use nsh_core::prelude::*;

use super::{delete::*, form::*, main_panel::*, panels::*};
use crate::{
    data::{finance, settings},
    i18n::s,
    ui::{
        Btn, Size, Type, Typo, color,
        field::note,
        sheet::{record_task_sheet, retained, sheet_close},
    },
};

#[derive(Clone, Default, PartialEq)]
struct RecordEditor(Option<Signal<Option<String>>>);

#[cfg(feature = "extensions")]
#[derive(Clone, Default, PartialEq)]
struct EditIntent(Option<String>);

#[cfg(feature = "extensions")]
pub(crate) fn can_edit(entry: &navi_finance::journal::Transaction) -> bool {
    !matches!(entry.source, Source::Investment { .. })
        && crate::pages::assets::balance_title(entry).is_none()
        && parts(entry).is_some()
}

#[cfg(feature = "extensions")]
pub(crate) fn edit_record(id: String) {
    global::<EditIntent>().set(EditIntent(Some(id.clone())));
    open_record(id);
}

/// All saved transaction entry points share one sheet host at the app root.
pub(crate) fn record_signal() -> Signal<Option<String>> {
    global::<RecordEditor>()
        .get_untracked()
        .0
        .expect("record editor is mounted by the shell")
}

pub(crate) fn open_record(id: String) {
    record_signal().set(Some(id));
}

pub(crate) fn host() -> impl IntoElement {
    let open = signal(None);
    global::<RecordEditor>().set(RecordEditor(Some(open)));
    finance_editor(open)
}

/// Owns the detail and edit sheet, including dirty dismissal.
fn finance_editor(open: Signal<Option<String>>) -> impl IntoElement {
    let edit_trade = signal(None::<navi_finance::holdings::Trade>);
    view()
        .child(retained(
            move || {
                let id = open.get()?;
                #[cfg(feature = "extensions")]
                let edit = {
                    let intent = global::<EditIntent>();
                    let requested = intent.get_untracked().0.as_ref() == Some(&id);
                    intent.set(EditIntent(None));
                    requested
                };
                #[cfg(not(feature = "extensions"))]
                let edit = false;
                Some((id, edit))
            },
            move |(id, edit)| editor(id, edit, open, edit_trade).into_element(),
        ))
        .child(crate::pages::holdings::trade_edit_editor(edit_trade))
}

fn editor(
    id: String,
    edit: bool,
    open: Signal<Option<String>>,
    edit_trade: Signal<Option<navi_finance::holdings::Trade>>,
) -> impl IntoElement {
    let Some(existing) = finance::transactions().into_iter().find(|t| t.id == id) else {
        open.set(None);
        return view().into_element();
    };
    if let Source::Investment { trade_id } = &existing.source {
        return crate::pages::holdings::trade_receipt(
            trade_id,
            move || open.set(None),
            move |t| {
                open.set(None);
                edit_trade.set(Some(t));
            },
        );
    }
    if crate::pages::assets::balance_title(&existing).is_some() {
        return crate::pages::assets::balance_entry(existing, open);
    }
    let parsed = parts(&existing);
    let editable = parsed.is_some();
    let preferences = settings::current().ledger;
    let accounts = finance::active_accounts();
    let valid = |value: &Option<String>| {
        value
            .as_ref()
            .and_then(|v| Account::parse(v).ok())
            .filter(|a| accounts.contains(a))
    };
    let at = existing.at;
    let kind = parsed.as_ref().map_or(Kind::Expense, |p| p.0);
    let form = Form {
        kind: signal(kind),
        received: signal(
            existing
                .own_postings()
                .find(|p| p.amount > 0)
                .map(|p| money::format(p.amount))
                .unwrap_or_default(),
        ),
        amount: signal(
            parsed
                .as_ref()
                .map(|p| money::format(p.3))
                .unwrap_or_default(),
        ),
        day: signal(at.date().to_string()),
        time: signal(if at.second() != 0 {
            at.time().to_string()
        } else {
            format!("{:02}:{:02}", at.hour(), at.minute())
        }),
        own: Own::new(parsed.as_ref().map(|p| p.1.clone())),
        other: Own::new(
            parsed
                .as_ref()
                .filter(|p| p.0 == Kind::Transfer)
                .map(|p| p.2.clone())
                .or_else(|| valid(&preferences.other).filter(|a| a.is_cash())),
        ),
        category: signal(
            parsed
                .as_ref()
                .filter(|p| p.0 != Kind::Transfer)
                .map(|p| p.2.to_string())
                .unwrap_or_else(|| {
                    valid(&preferences.expense)
                        .filter(|a| a.kind() == AccountKind::Expenses)
                        .unwrap_or_else(defaults::other_expense)
                        .to_string()
                }),
        ),
        payee: signal(existing.payee.clone()),
        memo: signal(existing.note.clone()),
    };
    let last_expense = signal(if kind == Kind::Expense {
        form.category.get_untracked()
    } else {
        preferences
            .expense
            .clone()
            .unwrap_or_else(|| defaults::other_expense().to_string())
    });
    let last_income = signal(if kind == Kind::Income {
        form.category.get_untracked()
    } else {
        preferences
            .income
            .clone()
            .unwrap_or_else(|| defaults::other_income().to_string())
    });
    let panel = signal(if edit && editable {
        Panel::Main
    } else {
        Panel::Detail
    });
    let date_choice = crate::ui::date_picker::DraftPicker::new(form.day, None, move || {
        panel.get() == Panel::Date
    });
    let initial = stored(form.values());
    let error = signal(None::<String>);
    let asking = signal(false);
    let close = move || {
        if asking.get_untracked() {
            return;
        }
        if panel.get_untracked() == Panel::Detail {
            open.set(None);
            return;
        }
        if panel.get_untracked() != Panel::Main {
            panel.set(Panel::Main);
            dismiss_keyboard();
            return;
        }
        if untracked(|| initial.with(|v| *v == form.values())) {
            open.set(None);
            return;
        }
        crate::ui::feedback::confirm_discard(asking, move || open.set(None));
    };
    let kept = stored(existing);
    let delete = move || confirm_delete(kept.with(|t| t.clone()), open, error, asking);
    let save = move || {
        if !editable {
            return;
        }
        let (id, source) = kept.with(|t| (t.id.clone(), t.source.clone()));
        match untracked(|| form.build(id, source)) {
            Err(message) => error.set(Some(message.to_owned())),
            Ok(t) => match finance::save(t) {
                Ok(()) => {
                    let mut defaults = settings::current().ledger;
                    defaults.own = form.own.account().map(|a| a.to_string());
                    match form.kind.get() {
                        Kind::Expense => defaults.expense = Some(form.category.get()),
                        Kind::Income => defaults.income = Some(form.category.get()),
                        Kind::Transfer => {
                            defaults.other = form.other.account().map(|a| a.to_string())
                        }
                    }
                    settings::save_ledger_defaults(defaults);
                    dismiss_keyboard();
                    open.set(None);
                }
                Err(cause) => {
                    log::error!("finance: save failed: {cause}");
                    error.set(Some(s().error_transaction_storage.to_owned()));
                }
            },
        }
    };
    let header = view()
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            text(move || match panel.get() {
                Panel::Detail => {
                    if editable {
                        kind.label(s())
                    } else {
                        s().transactions
                    }
                }
                Panel::Main => s().edit_transaction,
                Panel::Own => s().own_account,
                Panel::Other => s().to_account,
                Panel::Category => s().category,
                Panel::Date => s().transaction_date,
                Panel::Details => s().transaction_details,
            })
            .typo(Type::Title)
            .text_color(color::INK)
            .flex_1()
            .min_w(px(0.0))
            .role(AccessibilityRole::Header),
        )
        .child(when(
            move || panel.get() == Panel::Main,
            move || {
                Btn::new(crate::ui::Variant::Danger)
                    .size(Size::Small)
                    .label(|| s().delete_transaction_action.into())
                    .disabled(move || asking.get())
                    .on_press(delete)
                    .accessibility_label(|| Some(s().delete_transaction.into()))
            },
        ))
        .child(
            when(
                move || panel.get() == Panel::Detail,
                move || sheet_close(|| s().close.into(), close),
            )
            .otherwise(move || {
                Btn::ghost()
                    .size(Size::Small)
                    .label(move || {
                        if panel.get() == Panel::Main {
                            s().cancel
                        } else {
                            s().back
                        }
                        .into()
                    })
                    .disabled(move || asking.get())
                    .on_press(close)
            }),
        );
    let body = dynamic(move || {
        let selected = panel.get();
        untracked(move || match selected {
            Panel::Detail => {
                super::detail::body(kept.with(|t| t.clone()), open, panel, editable).into_element()
            }
            Panel::Main => {
                let focus = element_ref();
                main_panel(form, panel, (last_expense, last_income), focus, editable).into_element()
            }
            Panel::Own | Panel::Other => {
                accounts_panel(form, panel, selected == Panel::Other).into_element()
            }
            Panel::Category => category_panel(form, panel).into_element(),
            Panel::Date => date_choice.body().into_element(),
            Panel::Details => details_panel(form).into_element(),
        })
    });
    effect(move || {
        let _ = (
            form.amount.get(),
            form.received.get(),
            form.own.selected.get(),
            form.other.selected.get(),
            form.time.get(),
            form.kind.get(),
        );
        untracked(|| {
            if error.get_untracked().is_some() {
                error.set(None);
            }
        });
    });
    let actions = view()
        .gap_2()
        .child(when(
            move || panel.get() == Panel::Date,
            move || date_choice.actions(move || panel.set(Panel::Main)),
        ))
        .child(note(move || error.get().map(Into::into), || true))
        .child(when(
            move || panel.get() == Panel::Detail,
            move || super::detail::actions(delete, asking),
        ))
        .child(
            when(
                move || panel.get() == Panel::Main,
                move || {
                    Btn::primary()
                        .label(|| s().save_transaction.into())
                        .disabled(move || !editable || asking.get())
                        .on_press(save)
                },
            )
            .otherwise(move || {
                Btn::secondary()
                    .label(|| s().done.into())
                    .on_press(move || {
                        if panel.get() == Panel::Details && form.time.get().parse::<Time>().is_err()
                        {
                            error.set(Some(s().error_time.into()));
                            return;
                        }
                        error.set(None);
                        dismiss_keyboard();
                        panel.set(Panel::Main);
                    })
                    .style_when(move || panel.get() != Panel::Details, |s| s.hidden())
            }),
        );
    record_task_sheet(
        move || open.get().is_some(),
        close,
        move || !matches!(panel.get(), Panel::Detail | Panel::Date),
        header,
        body,
        actions,
    )
    .into_element()
}
