//! The manual entry editor's main panel.

use navi_finance::{account::Account, currency::Currency};
use nsh_core::prelude::*;

use super::{form::*, panels::*, rows::*};
use crate::{
    data::clock,
    i18n::s,
    ui::{
        Type, Typo, color,
        field::{field, text_input},
        segmented::{Segment, segmented},
    },
};

/// The main body: kind, amount, account and category (or transfer accounts),
/// the received amount of an exchange, date and details.
pub(super) fn main_panel(
    form: Form,
    panel: Signal<Panel>,
    last: (Signal<String>, Signal<String>),
    focus: nsh_core::element::ElementRef,
    editable: bool,
) -> View {
    let (last_expense, last_income) = last;
    view()
        .gap_3()
        .child(segmented(
            vec![
                Segment::new(Kind::Expense, || s().spending.into()),
                Segment::new(Kind::Income, || s().income.into()),
                Segment::new(Kind::Transfer, || s().transfer.into()),
            ],
            move || form.kind.get(),
            move |kind| {
                match form.kind.get_untracked() {
                    Kind::Expense => last_expense.set(form.category.get_untracked()),
                    Kind::Income => last_income.set(form.category.get_untracked()),
                    _ => {}
                }
                form.kind.set(kind);
                if kind == Kind::Transfer
                    && form.own.account().is_some()
                    && form.own.account() == form.other.account()
                {
                    form.other.selected.set(String::new());
                    form.other.creating.set(false);
                }
                if kind != Kind::Transfer {
                    form.category.set(if kind == Kind::Expense {
                        last_expense.get_untracked()
                    } else {
                        last_income.get_untracked()
                    });
                }
            },
        ))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(move || {
                        form.own
                            .account()
                            .map_or(Currency::CNY, |a| a.currency())
                            .code()
                    })
                    .typo(Type::Title)
                    .text_color(color::MUTED),
                )
                .child(
                    text_input(form.amount)
                        .label(|| s().money_amount)
                        .placeholder("0.00")
                        .element_ref(&focus)
                        .keyboard_type(nsh_core::element::KeyboardType::Decimal)
                        .typo(Type::Lead)
                        .tabular_nums()
                        .h(px(68.0))
                        .flex_1()
                        .min_w(px(0.0)),
                ),
        )
        .child(
            view()
                .flex_row()
                .gap_3()
                .child(
                    choice(
                        move || {
                            if form.kind.get() == Kind::Transfer {
                                s().from_account
                            } else {
                                s().own_account
                            }
                        },
                        move || {
                            form.own
                                .account()
                                .map(|a| selected_account_label(&a))
                                .unwrap_or_else(|| s().choose_account.into())
                        },
                        move || {
                            dismiss_keyboard();
                            panel.set(Panel::Own);
                        },
                    )
                    .flex_1()
                    .min_w(px(0.0)),
                )
                .child(
                    choice(
                        move || {
                            if form.kind.get() == Kind::Transfer {
                                s().to_account
                            } else {
                                s().category
                            }
                        },
                        move || {
                            if form.kind.get() == Kind::Transfer {
                                form.other
                                    .account()
                                    .map(|a| selected_account_label(&a))
                                    .unwrap_or_else(|| s().choose_account.into())
                            } else {
                                Account::parse(&form.category.get())
                                    .map(|a| category_label(&a))
                                    .unwrap_or_default()
                            }
                        },
                        move || {
                            dismiss_keyboard();
                            panel.set(if form.kind.get() == Kind::Transfer {
                                Panel::Other
                            } else {
                                Panel::Category
                            });
                        },
                    )
                    .flex_1()
                    .min_w(px(0.0)),
                ),
        )
        .child(when(
            move || {
                form.kind.get() == Kind::Transfer
                    && form.own.account().is_some()
                    && form.other.account().is_some()
            },
            move || {
                crate::ui::Btn::ghost()
                    .size(crate::ui::Size::Small)
                    .icon(crate::ui::Icon::Refresh)
                    .label(|| {
                        crate::i18n::statement_import::copy("Swap accounts", "互换转出与转入账户")
                            .into()
                    })
                    .on_press(move || {
                        let a_sel = form.own.selected.get_untracked();
                        let a_create = form.own.creating.get_untracked();
                        let a_purp = form.own.purpose.get_untracked();
                        let a_name = form.own.name.get_untracked();
                        let a_cur = form.own.currency.get_untracked();
                        form.own.selected.set(form.other.selected.get_untracked());
                        form.own.creating.set(form.other.creating.get_untracked());
                        form.own.purpose.set(form.other.purpose.get_untracked());
                        form.own.name.set(form.other.name.get_untracked());
                        form.own.currency.set(form.other.currency.get_untracked());
                        form.other.selected.set(a_sel);
                        form.other.creating.set(a_create);
                        form.other.purpose.set(a_purp);
                        form.other.name.set(a_name);
                        form.other.currency.set(a_cur);
                    })
                    .self_start()
            },
        ))
        .child(when(
            move || {
                form.kind.get() == Kind::Transfer
                    && form
                        .own
                        .account()
                        .zip(form.other.account())
                        .is_some_and(|(a, b)| a.currency() != b.currency())
            },
            move || {
                let implied = move || {
                    let (from, to) = form.own.account().zip(form.other.account())?;
                    let sent = navi_finance::money::parse(&form.amount.get(), false)?;
                    let got = navi_finance::money::parse(&form.received.get(), false)?;
                    if sent <= 0 || got <= 0 {
                        return None;
                    }
                    let rate = got as f64 / sent as f64;
                    Some(format!(
                        "1 {} ≈ {:.4} {}",
                        from.currency().code(),
                        rate,
                        to.currency().code()
                    ))
                };
                view()
                    .gap_1()
                    .child(field(
                        move || {
                            let base = crate::i18n::statement_import::copy(
                                "Amount received",
                                "实际到账金额",
                            );
                            match form.other.account() {
                                Some(to) => format!("{base} ({})", to.currency().code()),
                                None => base.to_owned(),
                            }
                        },
                        text_input(form.received)
                            .label(|| {
                                crate::i18n::statement_import::copy(
                                    "Amount received",
                                    "实际到账金额",
                                )
                            })
                            .keyboard_type(nsh_core::element::KeyboardType::Decimal),
                    ))
                    .child(when(
                        move || implied().is_some(),
                        move || {
                            text(move || implied().unwrap_or_default())
                                .typo(Type::Caption)
                                .tabular_nums()
                                .text_color(color::MUTED)
                        },
                    ))
            },
        ))
        .child(choice(
            || s().transaction_date,
            move || {
                form.day
                    .get()
                    .parse()
                    .ok()
                    .map(|d| s().day_title(crate::domain::meal::Day(d), clock::today()))
                    .unwrap_or_default()
            },
            move || {
                dismiss_keyboard();
                panel.set(Panel::Date);
            },
        ))
        .child(choice(
            || s().transaction_details,
            move || {
                let values = [form.payee.get(), form.memo.get()];
                let text = values
                    .iter()
                    .filter(|v| !v.is_empty())
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" · ");
                if text.is_empty() {
                    s().add_details.into()
                } else {
                    text
                }
            },
            move || {
                dismiss_keyboard();
                panel.set(Panel::Details);
            },
        ))
        .child((!editable).then(|| {
            text(|| s().error_transaction)
                .typo(Type::Subhead)
                .text_color(color::DANGER)
        }))
}
