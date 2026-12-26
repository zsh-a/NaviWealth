//! Local projections use the existing account sheet and date field. Saving
//! never creates a repayment, moves money or enables a notification.
use super::{editor::guarded_close, finance};
use crate::{
    features::finance::ui::account_purpose,
    i18n::{catalog::copy, s},
    infrastructure::clock,
    ui::{
        Btn, Type,
        button::suggestion_chip,
        date_picker,
        field::{
            balance_input, choice_row, field, note, number_input, numeric_field, text_input,
            value_editor,
        },
        segmented::{Segment, pill_segmented},
        sheet::{SheetMode, retained_after_close, sheet_header, task_sheet},
        toast::show_toast,
    },
};
use navi_finance::{
    account::{Account, AccountKind, AccountPurpose},
    currency::Currency,
    money,
    plans::{Plan, Terms},
};
use nsh_core::prelude::*;

pub(super) fn sources(currency: Currency) -> Vec<Account> {
    account_purpose::daily_accounts()
        .into_iter()
        .filter(|account| account.is_settlement_cash(currency))
        .collect()
}

pub(super) fn source_chips(
    accounts: Vec<Account>,
    selected: Signal<Option<Account>>,
    optional: bool,
    changed: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    nsh_base::toggle_group()
        .flex_row()
        .flex_wrap()
        .gap_2()
        .children(accounts.into_iter().map(move |account| {
            let label = account.name().to_owned();
            let choice = account.clone();
            let active = computed(move || selected.with(|a| a.as_ref() == Some(&choice)));
            suggestion_chip(
                move || label.clone().into(),
                move || active.get(),
                move || {
                    dismiss_keyboard();
                    let clear =
                        optional && selected.with_untracked(|a| a.as_ref() == Some(&account));
                    selected.set((!clear).then(|| account.clone()));
                    changed();
                },
            )
        }))
}

#[derive(Clone, PartialEq)]
struct Draft {
    loan: bool,
    statement: String,
    due: String,
    first: String,
    count: String,
    principal: String,
    interest: String,
    funding: Option<Account>,
}
impl Draft {
    fn plan(&self, own: &Account) -> Option<Plan> {
        let terms = if own.kind() == AccountKind::Assets {
            Terms::Reserve {
                minor: money::parse(self.principal.trim(), false)?,
            }
        } else if self.loan {
            Terms::Loan {
                first_due: self.first.parse().ok()?,
                installments: self.count.trim().parse().ok()?,
                principal: money::parse(self.principal.trim(), false)?,
                interest: if self.interest.trim().is_empty() {
                    0
                } else {
                    money::parse(self.interest.trim(), false)?
                },
            }
        } else {
            Terms::Card {
                statement_day: self.statement.trim().parse().ok()?,
                due_day: self.due.trim().parse().ok()?,
            }
        };
        let plan = Plan {
            terms,
            funding: self.funding.clone(),
        };
        plan.valid_for(own, finance::account_purpose(own))
            .then_some(plan)
    }
}
fn count_row(label: &'static str, value: Signal<String>, suffix: &'static str) -> impl IntoElement {
    choice_row(
        move || label,
        numeric_field(
            text_input(value).keyboard_type(KeyboardType::Numeric),
            suffix,
            move || label,
            Type::Body,
        ),
    )
}

pub(super) fn editor(
    open: Signal<bool>,
    own: Signal<Account>,
    after_close: impl Fn() + 'static,
) -> impl IntoElement {
    retained_after_close(
        move || open.get().then_some(()),
        move |_| {
            untracked(move || {
                let account = own.get_untracked();
                let purpose = finance::account_purpose(&account);
                let reserve = account.kind() == AccountKind::Assets;
                let currency = account.currency();
                let sources = sources(currency);
                let saved = finance::plans_snapshot().get(&account).cloned();
                let existing = saved.is_some();
                let funding = signal(
                    saved
                        .as_ref()
                        .and_then(|p| p.funding.clone())
                        .filter(|a| sources.contains(a)),
                );
                let loan = signal(purpose == Some(AccountPurpose::Loan));
                let statement = signal(String::new());
                let due = signal(String::new());
                let first = signal(clock::today().to_string());
                let count = signal(String::new());
                let principal = signal(String::new());
                let interest = signal(String::new());
                if let Some(plan) = saved {
                    match plan.terms {
                        Terms::Reserve { minor } => principal.set(money::format(minor)),
                        Terms::Card {
                            statement_day,
                            due_day,
                        } => {
                            statement.set(statement_day.to_string());
                            due.set(due_day.to_string());
                        }
                        Terms::Loan {
                            first_due,
                            installments,
                            principal: p,
                            interest: i,
                        } => {
                            loan.set(true);
                            first.set(first_due.to_string());
                            count.set(installments.to_string());
                            principal.set(money::format(p));
                            interest.set(money::format(i));
                        }
                    }
                }
                let draft = move || Draft {
                    loan: loan.get(),
                    statement: statement.get(),
                    due: due.get(),
                    first: first.get(),
                    count: count.get(),
                    principal: principal.get(),
                    interest: interest.get(),
                    funding: funding.get(),
                };
                let initial = stored(draft());
                let dirty = move || initial.with(|d| *d != draft());
                let close = guarded_close(open, dirty);
                let error = signal(None::<&'static str>);
                let save = move |plan| {
                    dismiss_keyboard();
                    if finance::set_plan(&own.get_untracked(), plan).is_err() {
                        error.set(Some(s().error_transaction_storage));
                        return false;
                    }
                    open.set(false);
                    show_toast(copy("Plan updated", "计划已更新"), None);
                    true
                };
                let title = if reserve {
                    copy("Cash reserve", "资金预留")
                } else {
                    copy("Repayment plan", "还款计划")
                };
                let header = sheet_header(move || title.into(), None, || s().close.into(), close);
                let body = view()
                    .gap_4()
                    .child((!reserve && purpose.is_none()).then(|| {
                        pill_segmented(
                            vec![
                                Segment::new(false, || copy("Credit card", "信用卡").into()),
                                Segment::new(true, || copy("Loan", "贷款").into()),
                            ],
                            move || loan.get(),
                            move |next| {
                                loan.set(next);
                                error.set(None);
                            },
                        )
                    }))
                    .child(dynamic(move || {
                        if reserve {
                            let label = copy("Reserve amount", "预留金额");
                            return field(
                                move || label,
                                value_editor(
                                    balance_input(principal)
                                        .label(move || label)
                                        .placeholder("0.00"),
                                    currency.code(),
                                ),
                            )
                            .into_element();
                        }
                        if !loan.get() {
                            return view()
                                .gap_3()
                                .child(count_row(
                                    copy("Statement day", "账单日"),
                                    statement,
                                    copy("day", "日"),
                                ))
                                .child(count_row(copy("Due day", "还款日"), due, copy("day", "日")))
                                .into_element();
                        }
                        let p = copy("Monthly principal", "每期本金");
                        let i = copy("Estimated interest", "每期预计利息");
                        view()
                            .gap_3()
                            .child(date_picker::field(
                                || copy("First due date", "首期还款日").into(),
                                move || first.get().parse().ok(),
                                || date_picker::Limits {
                                    include_year: true,
                                    ..Default::default()
                                },
                                move |d| first.set(d.to_string()),
                            ))
                            .child(count_row(
                                copy("Installments", "还款期数"),
                                count,
                                copy("months", "期"),
                            ))
                            .child(choice_row(
                                move || p,
                                number_input(principal, currency.code(), move || p),
                            ))
                            .child(choice_row(
                                move || i,
                                number_input(interest, currency.code(), move || i),
                            ))
                            .into_element()
                    }))
                    .child((!reserve && !sources.is_empty()).then(|| {
                        field(
                            || copy("Preferred payment account", "优先还款账户"),
                            source_chips(sources, funding, true, move || error.set(None)),
                        )
                    }))
                    .child(note(move || error.get().map(Into::into), || true));
                let submit = move || {
                    let Some(plan) = draft().plan(&own.get_untracked()) else {
                        let reason = if reserve {
                            copy("Enter a positive reserve.", "请输入大于零的预留金额。")
                        } else if loan.get() {
                            copy(
                                "Enter 1–600 installments, positive principal and nonnegative interest.",
                                "请填写 1–600 期、大于零的本金和非负利息。",
                            )
                        } else {
                            copy(
                                "Enter days from 1 to 31.",
                                "账单日和还款日应在 1 到 31 之间。",
                            )
                        };
                        error.set(Some(reason));
                        return false;
                    };
                    save(Some(plan))
                };
                let remove = move || {
                    spawn(async move {
                        if crate::ui::confirm::destructive(
                            copy("Remove plan?", "移除计划？"),
                            copy(
                                "Recorded balances and payments will be kept.",
                                "保留已记录的余额和还款。",
                            ),
                            s().cancel,
                            copy("Remove", "移除"),
                        )
                        .await
                        {
                            save(None);
                        }
                    });
                };
                let actions = view()
                    .gap_1()
                    .child(
                        Btn::primary()
                            .label(|| copy("Save", "保存").into())
                            .disabled(move || !dirty())
                            .on_save(submit),
                    )
                    .child(existing.then(|| {
                        Btn::ghost()
                            .label(|| copy("Remove plan", "移除计划").into())
                            .on_press(remove)
                    }));
                task_sheet(
                    move || open.get(),
                    close,
                    || SheetMode::Compact,
                    header,
                    body,
                    actions,
                )
                .into_element()
            })
        },
        after_close,
    )
}
