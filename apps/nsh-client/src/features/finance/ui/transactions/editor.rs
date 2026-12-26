//! The record detail sheet and editor for a saved expense, income or
//! transfer, with in-sheet panels and a guarded dismissal.
//! Investment entries open their trade receipt and balance entries their
//! summary instead.

use jiff::civil::Time;
use navi_finance::{
    account::{Account, AccountKind, defaults},
    journal::{ExpenseType, Source},
    money,
};
use nsh_core::prelude::*;

use super::{delete::*, form::*, main_panel::*, panels::*};
use crate::{
    features::{finance::ledger as finance, settings::preferences as settings},
    i18n::{catalog::copy, s},
    ui::{
        Btn,
        field::note,
        sheet::{
            SheetMode, navigable_header, retained_after_close, task_sheet, track_record_scroll,
        },
    },
};

#[derive(Clone, Default, PartialEq)]
struct RecordEditor(Option<Signal<Option<String>>>);

#[derive(Clone, Default, PartialEq)]
struct EditIntent(Option<String>);

pub(crate) fn can_edit(entry: &navi_finance::journal::Transaction) -> bool {
    !matches!(entry.source, Source::Investment { .. })
        && crate::features::finance::ui::assets::balance_title(entry).is_none()
        && parts(entry).is_some()
}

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
        .child(retained_after_close(
            move || {
                let id = open.get()?;
                let edit = {
                    let intent = global::<EditIntent>();
                    let requested = intent.get_untracked().0.as_ref() == Some(&id);
                    intent.set(EditIntent(None));
                    requested
                };
                Some((id, edit))
            },
            move |(id, edit)| editor(id, edit, open, edit_trade).into_element(),
            || {
                crate::shell::presentation::detail_closed(
                    crate::shell::presentation::DetailKind::Transaction,
                )
            },
        ))
        .child(crate::features::finance::ui::holdings::trade_edit_editor(
            edit_trade,
        ))
}

fn editor(
    id: String,
    edit: bool,
    open: Signal<Option<String>>,
    edit_trade: Signal<Option<navi_finance::holdings::Trade>>,
) -> impl IntoElement {
    let Some(existing) = finance::transactions_snapshot()
        .iter()
        .find(|t| t.id == id)
        .cloned()
    else {
        open.set(None);
        return view().into_element();
    };
    if let Source::Investment { trade_id } = &existing.source {
        return crate::features::finance::ui::holdings::trade_receipt(
            trade_id,
            move || open.set(None),
            move |t| {
                open.set(None);
                edit_trade.set(Some(t));
            },
        );
    }
    if crate::features::finance::ui::assets::balance_title(&existing).is_some() {
        return crate::features::finance::ui::assets::balance_entry(existing, open);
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
    let original_type = existing.expense_type;
    let expense_type = signal(original_type);
    let original_category = stored(parsed.as_ref().map(|p| p.2.clone()));
    let merchant = stored(existing.payee.clone());
    let expected_rule = stored(
        finance::mapping_rules()
            .ok()
            .map(|m| m.payees.get(&existing.payee).cloned()),
    );
    let remember = signal(None::<Account>);
    let proposed = computed(move || {
        if form.kind.get() != Kind::Expense
            || kind != Kind::Expense
            || form
                .payee
                .with(|s| s.trim().is_empty() || merchant.with(|old| s.trim() != old))
        {
            return None;
        }
        let category = Account::parse(&form.category.get())
            .ok()?
            .in_currency(form.own.account()?.currency());
        if original_category.with(|old| old.as_ref() == Some(&category))
            || expected_rule.with(|r| {
                r.as_ref().is_none_or(|old| {
                    old.as_ref()
                        .is_some_and(|a| a == &category || a.kind() != AccountKind::Expenses)
                })
            })
        {
            return None;
        }
        Some(category)
    });
    let initial = stored((
        form.values(),
        last_expense.get_untracked(),
        last_income.get_untracked(),
    ));
    let changed = move || {
        initial.with(|(saved, _, _)| *saved != form.values() || expense_type.get() != original_type)
    };
    let error = signal(None::<String>);
    let mut tools =
        crate::features::records::ui::detail::RecordTools::new("transaction", existing.id.clone());
    if existing.purchase().is_some() {
        tools = tools.with_dining(
            crate::shell::presentation::Detail::Transaction(existing.id.clone()),
            navi_health::meal::Day(existing.at.date()),
        );
    }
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
        let leave_edit = move || {
            dismiss_keyboard();
            if edit {
                // Direct record actions have no detail underneath.
                open.set(None);
                return;
            }
            batch(|| {
                initial.with(|(saved, expense, income)| {
                    form.restore(saved);
                    expense_type.set(original_type);
                    remember.set(None);
                    last_expense.set(expense.clone());
                    last_income.set(income.clone());
                });
                error.set(None);
                panel.set(Panel::Detail);
            });
        };
        if !untracked(changed) {
            leave_edit();
        } else {
            crate::ui::feedback::confirm_discard(asking, leave_edit);
        }
    };
    let kept = stored(existing);
    let delete = move || confirm_delete(kept.with(|t| t.clone()), open, error, asking);
    let save = move || {
        if !editable || asking.get_untracked() || !untracked(changed) {
            return false;
        }
        let (id, source) = kept.with(|t| (t.id.clone(), t.source.clone()));
        match untracked(|| form.build(id, source)) {
            Err(message) => error.set(Some(message.to_owned())),
            Ok(mut t) => {
                if kind == Kind::Expense
                    && t.purchase().is_none()
                    && crate::features::dining::is_linked(&t.id)
                {
                    error.set(Some(
                        copy(
                            "Unlink the meals before changing this payment to another type.",
                            "请先在付款详情解除餐食关联，再更改交易类型。",
                        )
                        .into(),
                    ));
                    return false;
                }
                kept.with(|old| {
                    t.original_at = old.original_at;
                    if t.at != old.at && !old.time_unknown {
                        t.original_at.get_or_insert(old.at);
                    }
                    t.time_unknown = old.time_unknown && t.at.time() == old.at.time();
                });
                if form.kind.get_untracked() == Kind::Expense {
                    t.expense_type = expense_type.get_untracked();
                    t.category_corrected = kept.with(|e| e.category_corrected)
                        || (kind == Kind::Expense
                            && original_category.with(|old| {
                                old.as_ref()
                                    .is_some_and(|a| a.as_str() != form.category.get_untracked())
                            }));
                }
                let result = if remember.get_untracked().is_some()
                    && remember.get_untracked() == proposed.get_untracked()
                {
                    match expected_rule.with(|rule| {
                        finance::correct_and_remember(t, rule.as_ref().and_then(Option::as_ref))
                    }) {
                        Ok(finance::MappingChange::Saved) => Ok(()),
                        Ok(finance::MappingChange::Reviewing) => {
                            error.set(Some(
                                copy(
                                    "Finish the open import or save just this purchase.",
                                    "请先完成账单核对，或取消勾选仅保存本笔。",
                                )
                                .into(),
                            ));
                            return false;
                        }
                        Ok(finance::MappingChange::Stale) => {
                            error.set(Some(
                                copy(
                                    "Rule changed. Reopen this purchase.",
                                    "规则已变更，请重新打开这笔交易。",
                                )
                                .into(),
                            ));
                            return false;
                        }
                        Err(e) => Err(e.to_string()),
                    }
                } else {
                    finance::save(t)
                };
                match result {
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
                        settings::edit_or_notify(|s| s.ledger = defaults);
                        dismiss_keyboard();
                        open.set(None);
                        return true;
                    }
                    Err(cause) => {
                        log::error!("finance: save failed: {cause}");
                        error.set(Some(s().error_transaction_storage.to_owned()));
                    }
                }
            }
        }
        false
    };
    let title = move || {
        match panel.get() {
            // The reading header names the record instead.
            Panel::Detail => s().transactions,
            Panel::Main => s().edit_transaction,
            Panel::Own => s().own_account,
            Panel::Other => s().to_account,
            Panel::Category => s().category,
            Panel::Nature => copy("Spending", "支出性质"),
            Panel::Date => s().transaction_date,
            Panel::Details => s().transaction_details,
        }
        .into()
    };
    let header = dynamic(move || {
        if panel.get() == Panel::Detail {
            let (name, when) = kept.with(|t| {
                (
                    super::rows::transaction_title(t),
                    super::detail::subtitle(t),
                )
            });
            tools
                .header(
                    move || name.clone().into(),
                    move || when.clone().into(),
                    editable.then(|| {
                        crate::ui::IconBtn::new(crate::ui::Icon::Pencil, || {
                            copy("Edit", "编辑").into()
                        })
                        .on_press(move || panel.set(Panel::Main))
                    }),
                    close,
                )
                .into_element()
        } else {
            navigable_header(
                title,
                move || !(edit && panel.get() == Panel::Main),
                || s().cancel.into(),
                close,
            )
            .into_element()
        }
    });
    let body = dynamic(move || {
        let selected = panel.get();
        untracked(move || match selected {
            Panel::Detail => tools
                .body(
                    super::detail::body(kept.get(), open, panel),
                    move || {
                        crate::shell::components::detail_kit::menu_delete(
                            || s().delete_transaction.into(),
                            move || asking.get(),
                            delete,
                        )
                    },
                    close,
                )
                .into_element(),
            Panel::Main => {
                let focus = element_ref();
                main_panel(form, panel, (last_expense, last_income), focus, editable)
                    .child(when(
                        move || form.kind.get() == Kind::Expense,
                        move || {
                            crate::ui::field::picker_row(
                                || copy("Expense type", "支出性质"),
                                move || {
                                    super::detail::expense_type_label(expense_type.get()).into()
                                },
                                move || {
                                    dismiss_keyboard();
                                    panel.set(Panel::Nature);
                                },
                            )
                        },
                    ))
                    .into_element()
            }
            Panel::Own | Panel::Other => {
                accounts_panel(form, panel, selected == Panel::Other, false).into_element()
            }
            Panel::Category => category_panel(form, panel).into_element(),
            Panel::Nature => view()
                .gap_1()
                .children(
                    [
                        ExpenseType::Routine,
                        ExpenseType::Fixed,
                        ExpenseType::OneOff,
                    ]
                    .map(|kind| {
                        crate::ui::compact::option(
                            super::detail::expense_type_label(kind).to_owned(),
                            expense_type.get() == kind,
                            move || {
                                expense_type.set(kind);
                                panel.set(Panel::Main);
                            },
                        )
                    }),
                )
                .into_element(),
            Panel::Date => date_choice.body().into_element(),
            Panel::Details => details_panel(form).into_element(),
        })
    });
    let body = crate::ui::feedback::panel_stack(
        move || match panel.get() {
            Panel::Detail => 0,
            Panel::Main => 1,
            _ => 2,
        },
        body,
    );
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
        .child(dynamic(move || {
            if panel.get() != Panel::Main {
                return None;
            }
            let category = proposed.get()?;
            let today = crate::infrastructure::clock::today();
            let name = merchant.with(|v| v.clone());
            let preview = navi_finance::import::audit::preview(
                finance::transactions_snapshot().iter().filter(|t| {
                    t.payee == name && (today.plus_days(-29).0..=today.0).contains(&t.at.date())
                }),
                &category,
            );
            let totals = preview
                .totals
                .iter()
                .map(|(cur, n)| crate::i18n::money_format::format_wide(*n, *cur))
                .collect::<Vec<_>>()
                .join(" / ");
            let caption = format!(
                "{} · {} → {}\n{} {}{} · {} {}{}",
                copy("Also remember", "同步记住"),
                name,
                super::rows::category_label(&category),
                copy("30-day matches", "近 30 天匹配"),
                preview.matches,
                copy("", " 笔"),
                copy("Different", "分类不同"),
                preview.different,
                if totals.is_empty() {
                    String::new()
                } else {
                    format!(" · {} {totals}", copy("Net", "净支出"))
                }
            );
            Some(dynamic(move || {
                let selected = remember.with(|r| r.as_ref() == Some(&category));
                let value = category.clone();
                crate::ui::compact::option(caption.clone(), selected, move || {
                    remember.set((!selected).then(|| value.clone()))
                })
            }))
        }))
        .child(note(move || error.get().map(Into::into), || true))
        .child(
            when(
                move || panel.get() == Panel::Main,
                move || {
                    Btn::primary()
                        .label(|| s().save_transaction.into())
                        .disabled(move || !editable || asking.get() || !changed())
                        .on_save(save)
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
    track_record_scroll();
    task_sheet(
        move || open.get().is_some(),
        move || tools.back(close),
        move || match panel.get() {
            Panel::Detail | Panel::Date => SheetMode::Detail,
            Panel::Main | Panel::Details | Panel::Nature => SheetMode::Compact,
            Panel::Own | Panel::Other | Panel::Category => SheetMode::Editor,
        },
        header,
        body,
        actions,
    )
    .into_element()
}
