//! A local expense or transfer draft. The host, not the caller, chooses the defaults,
//! checks the live ledger and performs the confirmed write.
use std::rc::Rc;

use navi_finance::{
    account::{Account, AccountKind, defaults},
    journal::{Source, Transaction},
};
use navi_health::meal::Day;
use nsh_core::{element::linked_signal, prelude::*};

use super::{form::*, main_panel::fields, panels::*};
use crate::{
    features::{
        finance::{ledger as finance, ui::account_purpose::daily_accounts},
        settings::preferences as settings,
    },
    i18n::{catalog::copy, s},
    infrastructure::clock,
    ui::{
        Btn,
        date_picker::DraftPicker,
        field::{editing_input, note},
        sheet::{SheetMode, initial_focus, navigable_header, retained_after_close, task_sheet},
        toast::show_toast,
    },
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Transfer {
    From(Option<Account>),
    Into {
        account: Account,
        minor: Option<i64>,
    },
}

pub(crate) enum QuickEntry {
    Expense(Day),
    Transfer(Transfer),
}

pub(crate) fn quick_entry_sheet(
    entry: QuickEntry,
    closed: impl Fn() + 'static,
) -> impl IntoElement {
    let open = signal(true);
    let (day, transfer) = match entry {
        QuickEntry::Expense(day) => (day, None),
        QuickEntry::Transfer(transfer) => (clock::today(), Some(transfer)),
    };
    retained_after_close(
        move || open.get().then_some(()),
        move |_| draft(open, day, transfer.clone()).into_element(),
        closed,
    )
}

fn cash_account(name: &str) -> String {
    Account::new(AccountKind::Assets, name.trim())
        .map(|a| a.to_string())
        .unwrap_or_default()
}

fn similar(entry: &Transaction, saved: &[Transaction]) -> bool {
    let Some((Kind::Expense, account, _, amount)) = parts(entry) else {
        return false;
    };
    let day = entry.at.date();
    saved[finance::transaction_range(saved, day, day)].iter().any(|t| {
        matches!(parts(t), Some((Kind::Expense, other, _, value)) if other == account && amount == value)
    })
}

fn draft(open: Signal<bool>, day: Day, preset: Option<Transfer>) -> impl IntoElement {
    let transfer = preset.is_some();
    let kind = if transfer {
        Kind::Transfer
    } else {
        Kind::Expense
    };
    let accounts = daily_accounts();
    let defaults = settings::current().ledger;
    let known = |id: Option<String>| {
        id.and_then(|id| Account::parse(&id).ok())
            .filter(|a| accounts.contains(a))
    };
    let incoming = matches!(preset, Some(Transfer::Into { .. }));
    let (own, other, amount, received) = match preset {
        Some(Transfer::Into { account, minor }) => {
            // A deficit is an amount to receive. Do not guess a debit in another
            // currency or use a credit account as the automatic source.
            let eligible = |a: &&Account| a.kind() == AccountKind::Assets && **a != account;
            let same = |a: &&Account| a.currency() == account.currency();
            let mut sources = accounts.iter().filter(eligible);
            let mut local = sources.clone().filter(same);
            let source = known(defaults.own)
                .filter(|a| eligible(&a) && same(&a))
                .or_else(|| local.next().filter(|_| local.next().is_none()).cloned())
                .or_else(|| sources.next().filter(|_| sources.next().is_none()).cloned());
            let value = minor.map(navi_finance::money::format).unwrap_or_default();
            let foreign = source
                .as_ref()
                .is_some_and(|from| from.currency() != account.currency());
            let (amount, received) = if foreign {
                (String::new(), value)
            } else {
                (value, String::new())
            };
            (source, Some(account), amount, received)
        }
        initial => {
            let source = match initial {
                Some(Transfer::From(source)) => source,
                _ => None,
            };
            let own = source
                .or_else(|| known(defaults.own))
                .or_else(|| (accounts.len() == 1).then(|| accounts[0].clone()));
            let other = if transfer {
                known(defaults.other)
                    .filter(|a| Some(a) != own.as_ref())
                    .or_else(|| {
                        (accounts.len() == 2 && own.is_some())
                            .then(|| accounts.iter().find(|a| Some(*a) != own.as_ref()).cloned())
                            .flatten()
                    })
            } else {
                None
            };
            (own, other, String::new(), String::new())
        }
    };
    let new_cash =
        (!transfer && accounts.is_empty()).then(|| signal(copy("Cash", "现金").to_owned()));
    let category = defaults
        .expense
        .and_then(|id| Account::parse(&id).ok())
        .filter(|a| a.kind() == AccountKind::Expenses && finance::active_accounts().contains(a))
        .unwrap_or_else(defaults::other_expense);
    let (hour, minute) = clock::hour_minute(clock::now_ms());
    let form = Form {
        kind: signal(kind),
        amount: signal(amount),
        received: signal(received),
        day: signal(day.to_string()),
        time: signal(format!("{hour:02}:{minute:02}")),
        own: match new_cash {
            Some(name) => Own {
                selected: signal(cash_account(&name.get_untracked())),
            },
            None => Own::new(own),
        },
        other: Own::new(other),
        category: signal(category.to_string()),
        payee: signal(String::new()),
        memo: signal(String::new()),
    };
    let panel = signal(Panel::Main);
    let calendar = DraftPicker::new(form.day, Some(clock::today()), move || {
        panel.get() == Panel::Date
    });
    let initial = stored(form.values());
    let asking = signal(false);
    // Editing the draft or undoing the preceding payment invalidates
    // any previous decision about keeping two similar payments.
    let notice = linked_signal(move || {
        form.values();
        finance::transactions_snapshot();
        None::<(String, bool)>
    });
    let duplicate =
        move || notice.with(|issue| issue.as_ref().is_some_and(|(_, duplicate)| *duplicate));
    let close = move || {
        dismiss_keyboard();
        open.set(false);
    };
    let cancel = move || {
        if asking.get_untracked() {
            return;
        }
        if panel.get_untracked() != Panel::Main {
            dismiss_keyboard();
            panel.set(Panel::Main);
        } else if untracked(|| initial.with(|saved| *saved == form.values())) {
            close();
        } else {
            crate::ui::feedback::confirm_discard(asking, close);
        }
    };
    let submit = move || -> Result<bool, &'static str> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(|_| s().error_transaction_storage)?;
        let id = format!("manual:{:032x}", u128::from_ne_bytes(bytes));
        let entry = form.build(id, Source::Manual)?;
        if entry.at.date() > clock::today().0 {
            return Err(s().error_transaction_date);
        }
        let account = form.own.account().ok_or(s().error_account)?;
        if new_cash.is_some() {
            if finance::archived_accounts().contains(&account)
                || finance::active_accounts().contains(&account)
            {
                return Err(copy(
                    "Choose an unused account name.",
                    "请换一个未使用的账户名。",
                ));
            }
        } else if !daily_accounts().contains(&account) {
            return Err(s().error_account);
        }
        if transfer
            && !form
                .other
                .account()
                .is_some_and(|to| to != account && daily_accounts().contains(&to))
        {
            return Err(s().error_transfer);
        }
        if !transfer && !duplicate() && similar(&entry, &finance::transactions_snapshot()) {
            notice.set(Some((
                copy(
                    "Same day, account and amount as another expense. Save both?",
                    "同一天、同一账户已有同额支出，确定是另一笔吗？",
                )
                .into(),
                true,
            )));
            return Ok(false);
        }
        finance::save(entry.clone()).map_err(|_| s().error_transaction_storage)?;
        settings::edit_or_notify(|settings| {
            settings.ledger.own = Some(account.to_string());
            if transfer {
                settings.ledger.other = Some(form.other.selected.get_untracked());
            } else {
                settings.ledger.expense = Some(form.category.get_untracked());
            }
        });
        close();
        show_toast(
            if transfer {
                copy("Transfer saved", "已记录转账")
            } else {
                copy("Expense saved", "已记下支出")
            },
            Some((
                s().undo.into(),
                Rc::new(move || {
                    if let Err(cause) = finance::remove(&entry) {
                        show_toast(
                            match cause {
                                finance::RemovalError::Unavailable => s().error_transaction_delete,
                                _ => s().error_transaction_undo_changed,
                            },
                            None,
                        );
                    }
                }),
            )),
        );
        Ok(true)
    };
    let save = move || {
        if !open.get_untracked() || asking.get_untracked() || panel.get_untracked() != Panel::Main {
            return false;
        }
        match untracked(submit) {
            Ok(saved) => saved,
            Err(reason) => {
                notice.set(Some((reason.into(), false)));
                false
            }
        }
    };
    let header = navigable_header(
        move || {
            match panel.get() {
                Panel::Own if transfer => s().from_account,
                Panel::Other => s().to_account,
                Panel::Own => s().own_account,
                Panel::Category => s().category,
                Panel::Date => s().transaction_date,
                Panel::Details => s().transaction_details,
                _ if transfer => s().transfer,
                _ => copy("Quick expense", "快捷支出"),
            }
            .into()
        },
        move || panel.get() != Panel::Main,
        || s().cancel.into(),
        cancel,
    );
    let focus = initial_focus();
    let body = dynamic(move || {
        let selected = panel.get();
        untracked(|| match selected {
            Panel::Own | Panel::Other => {
                accounts_panel(form, panel, selected == Panel::Other, incoming).into_element()
            }
            Panel::Category => category_panel(form, panel).into_element(),
            Panel::Date => calendar.body().into_element(),
            Panel::Details => details_panel(form).into_element(),
            _ => {
                let cash = new_cash.map(|name| {
                    editing_input(name, move |value| {
                        form.own.selected.set(cash_account(value));
                    })
                });
                fields(form, panel, focus, cash).into_element()
            }
        })
    });
    let actions = view()
        .gap_2()
        .child(when(
            move || panel.get() == Panel::Date,
            move || calendar.actions(move || panel.set(Panel::Main)),
        ))
        .child(when(
            move || panel.get() == Panel::Details,
            move || Btn::secondary().label(|| s().done.into()).on_press(cancel),
        ))
        .child(when(
            move || panel.get() == Panel::Main,
            move || {
                view()
                    .gap_2()
                    .child(note(
                        move || notice.get().map(|(message, _)| message.into()),
                        || true,
                    ))
                    .child(
                        Btn::primary()
                            .label(move || {
                                if transfer {
                                    copy("Save transfer", "保存转账")
                                } else if duplicate() {
                                    copy("Save as another expense", "仍记为另一笔")
                                } else {
                                    s().save_transaction
                                }
                                .into()
                            })
                            .disabled(move || {
                                asking.get()
                                    || form.amount.with(|value| value.trim().is_empty())
                                    || transfer
                                        && !form
                                            .own
                                            .account()
                                            .zip(form.other.account())
                                            .is_some_and(|(a, b)| {
                                                a != b
                                                    && (a.currency() == b.currency()
                                                        || !form.received.get().is_empty())
                                            })
                            })
                            .on_save(save),
                    )
            },
        ));
    task_sheet(
        move || open.get(),
        cancel,
        move || match panel.get() {
            Panel::Date => SheetMode::Detail,
            Panel::Own | Panel::Other | Panel::Category => SheetMode::Editor,
            _ => SheetMode::Compact,
        },
        header,
        body,
        actions,
    )
}
