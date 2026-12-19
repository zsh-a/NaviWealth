use crate::{
    features::finance::{ledger as finance, ui::account_purpose},
    i18n::{catalog::copy, s},
    infrastructure::clock,
    ui::{
        Btn, Type, Typo, color,
        field::{balance_input, field, figure_input, note, text_input, value_editor},
        segmented::{Segment, pill_segmented},
        sheet::{
            SheetMode, initial_focus, retained_after_close, sheet_header, step_header, task_sheet,
        },
        surface::row_button,
        toast::show_toast,
    },
};
use navi_finance::{
    account::{Account, AccountKind, AccountPurpose},
    assets,
    currency::Currency,
    journal, money,
    repository::{BalanceCheck, Error},
};
use navi_health::meal::Day;
use nsh_core::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

fn balance_check(account: Account, day: Day, actual: i64) -> BalanceCheck {
    let now = clock::now_ms();
    BalanceCheck {
        id: format!("balance:{now}:{}", NEXT.fetch_add(1, Ordering::Relaxed)),
        account,
        day: day.0,
        actual,
        checked_at: clock::zoned(now).datetime(),
    }
}

pub(super) fn opening_date(account: &Account) -> Option<Day> {
    navi_finance::repository::opening::latest_day(
        account,
        &finance::transactions_snapshot(),
        &finance::checks_snapshot(),
        clock::today().0,
    )
    .map(Day)
}

fn book_amount(account: &Account, value: &str) -> Option<i64> {
    money::parse(value, true)
        .and_then(|v| assets::book_value(account, v))
        .filter(|&v| v != i64::MIN)
}

fn amount_error() -> &'static str {
    copy(
        "Enter a balance with up to two decimal places.",
        "请输入余额，最多保留两位小数。",
    )
}

fn date_row(
    day: Signal<String>,
    label: &'static str,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    let value = move || {
        day.get()
            .parse::<Day>()
            .map(|d| s().axis_date(d, true))
            .unwrap_or_default()
    };
    account_value_row(move || label, value, press)
}

fn account_value_row(
    label: impl Fn() -> &'static str + Copy + 'static,
    value: impl Fn() -> String + Copy + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    crate::ui::field::picker_row(label, value, press)
        .accessibility_label(move || Some(format!("{}, {}", label(), value()).into()))
}

fn payment_methods_section(
    own: Signal<Account>,
    bindings: Signal<Vec<(String, String)>>,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    dynamic(move || {
        let items = bindings.get();
        if items.is_empty() {
            return view().into_element();
        }
        let mut list = view().gap_1();
        for (idx, (provider_key, method)) in items.into_iter().enumerate() {
            if idx > 0 {
                list = list.child(crate::ui::surface::hairline(0.0));
            }
            let provider_label = crate::i18n::statement_import::provider_name(&provider_key);
            let remove_provider = provider_key.clone();
            let remove_method = method.clone();
            list = list.child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .py_2()
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .gap(px(2.0))
                            .child(text(method).typo(Type::Body).text_color(color::ink()))
                            .child(
                                text(provider_label)
                                    .typo(Type::Caption)
                                    .text_color(color::muted()),
                            ),
                    )
                    .child(
                        Btn::ghost()
                            .label(|| copy("Unlink", "解绑").into())
                            .on_press(move || {
                                match finance::change_mapping(
                                    Some(&remove_provider),
                                    &remove_method,
                                    &own.get_untracked(),
                                    None,
                                ) {
                                    Ok(finance::MappingChange::Reviewing) => error.set(Some(
                                        copy(
                                            "Finish the open import review first.",
                                            "请先完成正在核对的账单。",
                                        )
                                        .into(),
                                    )),
                                    Ok(result) => {
                                        error.set(None);
                                        bindings.set(finance::payment_methods_for_account(
                                            &own.get_untracked(),
                                        ));
                                        show_toast(
                                            match result {
                                                finance::MappingChange::Saved => copy(
                                                    "Payment method unlinked",
                                                    "已解绑该付款方式",
                                                ),
                                                _ => copy(
                                                    "This rule has changed.",
                                                    "规则已更改，列表已刷新。",
                                                ),
                                            },
                                            None,
                                        );
                                    }
                                    Err(problem) => error.set(Some(message(&problem).to_owned())),
                                }
                            }),
                    ),
            );
        }
        view()
            .pt_2()
            .gap_2()
            .child(crate::ui::surface::hairline(0.0))
            .child(
                text(|| copy("Linked payment methods", "已绑定的付款方式"))
                    .typo(Type::Caption)
                    .text_color(color::muted()),
            )
            .child(list)
            .into_element()
    })
}

fn message(error: &Error) -> &'static str {
    match error {
        Error::AccountExists => s().account_exists,
        Error::BalanceChanged => s().balance_changed,
        Error::Invalid("recognition running") => s().rename_running,
        _ => s().error_transaction_storage,
    }
}

fn guarded_close(
    open: Signal<bool>,
    dirty: impl Fn() -> bool + Copy + 'static,
) -> impl Fn() + Copy {
    guarded(dirty, move || open.set(false))
}

/// Runs `close` at once when nothing changed; otherwise only after the owner
/// confirms discarding the edit.
fn guarded(
    dirty: impl Fn() -> bool + Copy + 'static,
    close: impl Fn() + Copy + 'static,
) -> impl Fn() + Copy {
    let asking = signal(false);
    move || {
        dismiss_keyboard();
        if !dirty() {
            close();
            return;
        }
        crate::ui::feedback::confirm_discard(asking, close);
    }
}

/// Edit the name and purpose of an existing account. Its accounting side and
/// currency are fixed; opening and reconciliation use the balance sheet.
pub(super) fn account_editor_after_close(
    open: Signal<bool>,
    own: Signal<Account>,
    after_close: impl Fn() + 'static,
) -> impl IntoElement {
    retained_after_close(
        move || open.get().then_some(()),
        move |_| {
            crate::ui::toast::clear_notice();
            untracked(move || {
                let initial = own.get();
                let name = signal(initial.name().to_owned());
                let kind = initial.kind();
                let currency = initial.currency();
                let original_purpose = finance::account_purpose(&initial);
                let purpose = signal(original_purpose);
                let original_name = stored(name.get());
                let purpose_label = move || account_purpose::description(&own.get(), purpose.get());
                let focus = initial_focus();
                let choosing_purpose = signal(false);
                let error = signal(None::<String>);
                let bindings = signal(finance::payment_methods_for_account(&initial));
                let dirty = move || {
                    original_name.with(|saved| saved != name.get_untracked().trim())
                        || purpose.get_untracked() != original_purpose
                };
                let discard = guarded_close(open, dirty);
                let close = move || {
                    if choosing_purpose.get_untracked() {
                        choosing_purpose.set(false);
                        error.set(None);
                        dismiss_keyboard();
                    } else {
                        discard();
                    }
                };
                let header = step_header(
                    move || {
                        if choosing_purpose.get() {
                            s().account_type.into()
                        } else {
                            s().edit_account.into()
                        }
                    },
                    move || choosing_purpose.get(),
                    close,
                );
                let body = view()
                    .child(
                        view()
                            .gap_3()
                            .child(field(
                                || s().account_name,
                                text_input(name)
                                    .label(|| s().account_name)
                                    .element_ref(&focus),
                            ))
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        row_button(move || {
                                            dismiss_keyboard();
                                            error.set(None);
                                            choosing_purpose.set(true);
                                        })
                                        .mx(px(-crate::shell::components::rows::PRESS_BLEED))
                                        .px(px(crate::shell::components::rows::PRESS_BLEED))
                                        .py_2()
                                        .rounded(px(crate::ui::radius::FIELD))
                                        .min_h(px(48.0))
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .accessibility_label(move || {
                                            Some(
                                                format!(
                                                    "{}, {}",
                                                    s().account_type,
                                                    purpose_label()
                                                )
                                                .into(),
                                            )
                                        })
                                        .child(
                                            view()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .gap(px(2.0))
                                                .child(
                                                    text(|| s().account_type)
                                                        .typo(Type::Caption)
                                                        .text_color(color::muted()),
                                                )
                                                .child(
                                                    text(purpose_label)
                                                        .typo(Type::Body)
                                                        .text_color(color::ink()),
                                                ),
                                        )
                                        .child(
                                            crate::ui::icon(
                                                crate::ui::Icon::ChevronRight,
                                                15.0,
                                                color::faint(),
                                            ),
                                        ),
                                    )
                                    .child(
                                        view()
                                            .gap(px(2.0))
                                            .child(
                                                text(|| s().currency_label)
                                                    .typo(Type::Caption)
                                                    .text_color(color::muted()),
                                            )
                                            .child(
                                                text(currency.code())
                                                    .typo(Type::Body)
                                                    .text_color(color::muted()),
                                            ),
                                    ),
                            )
                            .child(payment_methods_section(own, bindings, error))
                            .child(when(
                                move || {
                                    name.get().trim() == own.get().name()
                                        && purpose.get() == original_purpose
                                },
                                move || {
                                    view()
                                        .pt_2()
                                        .gap_2()
                                        .child(crate::ui::surface::hairline(0.0))
                                        .child(super::lifecycle::account_action(own, move || {
                                            open.set(false)
                                        }))
                                },
                            ))
                            .style_when(move || choosing_purpose.get(), |s| s.hidden()),
                    )
                    .child(when(
                        move || choosing_purpose.get(),
                        move || {
                            account_purpose::picker(
                                purpose.get_untracked(),
                                Some(kind),
                                move |selected| {
                                    purpose.set(Some(selected));
                                    choosing_purpose.set(false);
                                },
                            )
                        },
                    ));
                let actions = view()
                    .style_when(move || choosing_purpose.get(), |s| s.hidden())
                    .gap_2()
                    .child(note(move || error.get().map(Into::into), || true))
                    .child(
                        Btn::primary()
                            .label(|| s().save_account_changes.into())
                            .disabled(move || {
                                let name = name.get();
                                name.trim().is_empty()
                                    || (own.get().name() == name.trim()
                                        && purpose.get() == original_purpose)
                            })
                            .on_save(move || {
                                let Ok(account) =
                                    Account::new_in(kind, &name.get_untracked(), currency)
                                else {
                                    error.set(Some(s().error_account.into()));
                                    return false;
                                };
                                let result = finance::edit_account(
                                    &own.get_untracked(),
                                    &account,
                                    purpose.get_untracked(),
                                );
                                let saved = result.is_ok();
                                match result {
                                    Err(cause) => {
                                        log::error!("assets: account write failed: {cause}");
                                        error.set(Some(message(&cause).into()));
                                    }
                                    Ok(()) => {
                                        own.set(account);
                                        dismiss_keyboard();
                                        open.set(false);
                                        show_toast(s().account_updated, None);
                                    }
                                }
                                saved
                            }),
                    );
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

#[derive(Clone, PartialEq)]
struct Preview {
    day: Day,
    book: i64,
    actual: i64,
}

fn balance_clues(a: Account, day: Day, difference: i64, open: Signal<bool>) -> impl IntoElement {
    use crate::{
        features::import::statement_import as import,
        shell::nav::{self, Route},
    };
    use navi_finance::import::{
        audit::{Clue, explain},
        receipts,
    };
    let hints = signal(None);
    let draft = import::current();
    let journal = finance::transactions_snapshot();
    let after = finance::checks_snapshot()
        .iter()
        .filter(|c| c.account == a && c.day < day.0)
        .map(|c| c.day)
        .max();
    spawn(async move {
        let result = crate::infrastructure::database::read(move |c| {
            let reports = receipts::pending_reports(c).map_err(|e| e.to_string())?;
            let rules = navi_finance::repository::rules(c).map_err(|e| e.to_string())?;
            Ok(explain(
                &a,
                (after, day.0),
                difference,
                &journal,
                &reports,
                draft.as_deref(),
                &rules,
            ))
        })
        .await;
        hints.try_set(Some(result));
    });
    dynamic(move || {
        let mut body = view().gap_1();
        let clues = match hints.get() {
            None => return body,
            Some(Err(_)) => {
                return body.child(
                    text(copy("Comparison unavailable", "暂时无法比对差额"))
                        .typo(Type::Caption)
                        .text_color(color::muted()),
                );
            }
            Some(Ok(v)) => v,
        };
        if clues.is_empty() {
            return body;
        }
        body = body.child(
            text(copy(
                "Possible causes · check before adjusting",
                "可能的原因 · 调整前请核实",
            ))
            .typo(Type::Callout)
            .text_color(color::ink()),
        );
        let pending = clues
            .iter()
            .any(|v| matches!(v, Clue::Unposted(..) | Clue::Pair(..)));
        for clue in clues.iter().take(4) {
            let (label, date, name, minor) = match clue {
                Clue::Unposted(d, n, m) => (copy("Pending", "待入账"), d, n, m),
                Clue::Pair((day, name, minor), (day2, name2, minor2)) => {
                    body = body.child(
                        text(format!(
                            "{} · {day} · {name} {}\n{day2} · {name2} {}",
                            copy("Two pending payments", "两笔合计相符"),
                            money::format(*minor),
                            money::format(*minor2)
                        ))
                        .typo(Type::Subhead)
                        .text_color(color::body()),
                    );
                    continue;
                }
                Clue::Repeated(d, n, m) => (copy("Possible duplicate", "疑似重复"), d, n, m),
            };
            body = body.child(
                text(format!(
                    "{label} · {date} · {name} · {}",
                    money::format(*minor)
                ))
                .typo(Type::Subhead)
                .text_color(color::body()),
            );
        }
        body.child(pending.then(|| {
            Btn::tonal()
                .label(|| copy("Review first", "先核对待入账记录").into())
                .on_press(move || {
                    open.set(false);
                    nav::push(if import::statement_pending() {
                        Route::StatementImport
                    } else {
                        Route::ReceiptReview
                    });
                })
        }))
    })
}

pub(super) fn balance_editor_after_close(
    open: Signal<bool>,
    own: Signal<Account>,
    opening: Signal<bool>,
    after_close: impl Fn() + 'static,
) -> impl IntoElement {
    retained_after_close(
        move || open.get().then_some(()),
        move |_| {
            untracked(move || {
                let value = signal(String::new());
                let focus = initial_focus();
                let today = clock::today();
                let latest = if opening.get_untracked() {
                    opening_date(&own.get_untracked()).unwrap_or(today)
                } else {
                    today
                };
                let day = signal(latest.to_string());
                let date_panel = signal(false);
                let date_choice =
                    crate::ui::date_picker::DraftPicker::new(day, Some(latest), move || {
                        date_panel.get()
                    });
                let preview = signal(None::<Preview>);
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                if let Some(actual) = crate::app::preview::balance_value() {
                    value.set(money::format(actual));
                    let a = own.get_untracked();
                    if let Ok(book) = journal::balance_on_checked(
                        &*finance::transactions_snapshot(),
                        &a,
                        latest.0,
                    ) {
                        preview.set(Some(Preview {
                            day: latest,
                            book,
                            actual,
                        }));
                    }
                }
                let error = signal(None::<String>);
                let discard = guarded_close(open, move || !value.get_untracked().trim().is_empty());
                let close = move || {
                    if date_panel.get_untracked() {
                        date_panel.set(false);
                    } else if preview.get_untracked().is_some() {
                        preview.set(None);
                    } else {
                        discard();
                    }
                };
                let header = step_header(
                    move || {
                        if date_panel.get() {
                            s().transaction_date.into()
                        } else if opening.get() {
                            s().opening_balance.into()
                        } else {
                            s().check_balance.into()
                        }
                    },
                    move || date_panel.get() || preview.get().is_some(),
                    close,
                );
                let body = dynamic(move || {
                    let selecting_date = date_panel.get();
                    let proposed = preview.get();
                    let a = own.get();
                    untracked(move || {
                        if selecting_date {
                            return date_choice.body().into_element();
                        }
                        let title = if a.kind() == AccountKind::Liabilities {
                            s().actual_debt
                        } else {
                            s().actual_balance
                        };
                        if let Some(p) = proposed {
                            let difference = p
                                .actual
                                .checked_sub(p.book)
                                .expect("preview checked exact difference");
                            return view()
                                .gap_4()
                                .child(
                                    text(crate::features::finance::ui::currency::account_label(&a))
                                        .typo(Type::Headline)
                                        .text_color(color::ink()),
                                )
                                .child(
                                    text(s().axis_date(p.day, true))
                                        .typo(Type::Subhead)
                                        .text_color(color::muted()),
                                )
                                .child(pair(
                                    if a.kind() == AccountKind::Liabilities {
                                        s().account_debt
                                    } else {
                                        s().account_balance
                                    },
                                    assets::displayed(&a, p.book),
                                    a.currency(),
                                ))
                                .child(pair(title, assets::displayed(&a, p.actual), a.currency()))
                                .child(pair(
                                    s().balance_difference,
                                    assets::displayed(&a, difference),
                                    a.currency(),
                                ))
                                .child(
                                    (difference != 0 && !opening.get_untracked())
                                        .then(|| balance_clues(a.clone(), p.day, difference, open)),
                                )
                                .child(
                                    text(if difference == 0 {
                                        s().balance_equal
                                    } else {
                                        s().balance_explanation
                                    })
                                    .typo(Type::Body)
                                    .text_color(color::body()),
                                )
                                .into_element();
                        }
                        // A single field heading leaves the date above the IME, even with large text.
                        view()
                            .gap_2()
                            .child(field(
                                format!(
                                    "{} · {title}",
                                    crate::features::finance::ui::currency::account_label(&a)
                                ),
                                value_editor(
                                    balance_input(value)
                                        .label(title)
                                        .placeholder("0.00")
                                        .element_ref(&focus),
                                    a.currency().code(),
                                ),
                            ))
                            .child(date_row(day, s().transaction_date, move || {
                                dismiss_keyboard();
                                date_panel.set(true);
                            }))
                            .child((a.kind() == AccountKind::Liabilities).then(|| {
                                text(|| s().debt_hint)
                                    .typo(Type::Subhead)
                                    .text_color(color::muted())
                            }))
                            .child(
                                text(if opening.get_untracked() && latest < today {
                                    copy(
                                        "Use the balance before the first transaction.",
                                        "填写首笔流水之前的日终余额。",
                                    )
                                } else {
                                    s().balance_date_hint
                                })
                                .typo(Type::Subhead)
                                .text_color(color::muted()),
                            )
                            .into_element()
                    })
                });
                let actions = view()
                    .gap_2()
                    .child(when(
                        move || date_panel.get(),
                        move || date_choice.actions(move || date_panel.set(false)),
                    ))
                    .child(note(move || error.get().map(Into::into), || true))
                    .child(
                        Btn::primary()
                            .label(move || {
                                if preview.get().is_some() {
                                    s().balance_confirm.into()
                                } else {
                                    s().balance_preview.into()
                                }
                            })
                            .on_press_silent(move || {
                                error.set(None);
                                let a = own.get_untracked();
                                if let Some(p) = preview.get_untracked() {
                                    let check = balance_check(a, p.day, p.actual);
                                    let result = if opening.get_untracked() {
                                        finance::confirm_opening(check)
                                    } else {
                                        finance::confirm_balance(check, p.book)
                                    };
                                    crate::ui::haptics::outcome(result.is_ok());
                                    match result {
                                        Ok(()) => {
                                            dismiss_keyboard();
                                            open.set(false);
                                            show_toast(s().balance_saved, None);
                                        }
                                        Err(cause) => {
                                            log::error!("assets: balance check failed: {cause}");
                                            if matches!(cause, Error::BalanceChanged) {
                                                preview.set(None);
                                            }
                                            error.set(Some(message(&cause).into()));
                                        }
                                    }
                                    return;
                                }
                                let invalid = |message: &str| {
                                    crate::ui::haptics::outcome(false);
                                    error.set(Some(message.to_owned()));
                                };
                                let Some(actual) = book_amount(&a, &value.get_untracked()) else {
                                    return invalid(amount_error());
                                };
                                let Ok(selected) = day.get_untracked().parse::<Day>() else {
                                    return invalid(s().error_transaction_date);
                                };
                                if selected > latest {
                                    return invalid(s().error_transaction_date);
                                }
                                let Ok(book) = journal::balance_on_checked(
                                    &*finance::transactions_snapshot(),
                                    &a,
                                    selected.0,
                                ) else {
                                    return invalid(amount_error());
                                };
                                if (a.kind() == AccountKind::Liabilities && book == i64::MIN)
                                    || actual.checked_sub(book).is_none_or(|d| d == i64::MIN)
                                {
                                    return invalid(amount_error());
                                }
                                dismiss_keyboard();
                                crate::ui::haptics::impact();
                                preview.set(Some(Preview {
                                    day: selected,
                                    book,
                                    actual,
                                }));
                            })
                            .style_when(move || date_panel.get(), |s| s.hidden()),
                    );
                task_sheet(
                    move || open.get(),
                    close,
                    || SheetMode::Compact,
                    header,
                    crate::ui::feedback::panel_stack(
                        move || u8::from(date_panel.get() || preview.get().is_some()),
                        body,
                    ),
                    actions,
                )
                .into_element()
            })
        },
        after_close,
    )
}

fn pair(label: &'static str, value: i64, currency: Currency) -> impl IntoElement {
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
        .child(super::amount_in(value, Type::Figure, currency))
}

#[derive(Clone, Default, PartialEq)]
struct CreateAccountOpen(bool);

pub(crate) fn open_create_account() {
    global::<CreateAccountOpen>().set(CreateAccountOpen(true));
}

fn purpose_placeholder(purpose: AccountPurpose) -> &'static str {
    match purpose {
        AccountPurpose::Bank => copy("e.g. CMB Debit Card", "例如：招行储蓄卡"),
        AccountPurpose::Wallet => copy("e.g. WeChat Wallet", "例如：微信零钱"),
        AccountPurpose::Cash => copy("e.g. Cash", "例如：日常现金"),
        AccountPurpose::Brokerage => copy("e.g. Brokerage Cash", "例如：券商资金"),
        AccountPurpose::Credit => copy("e.g. CMB Credit Card", "例如：招行信用卡"),
        AccountPurpose::Loan => copy("e.g. Mortgage", "例如：住房贷款"),
    }
}

pub(crate) fn create_account_host() -> AnyElement {
    let open = global::<CreateAccountOpen>();
    retained_after_close(
        move || open.get().0.then_some(()),
        move |_| {
            crate::ui::toast::clear_notice();
            untracked(move || {
                let name = signal(String::new());
                let purpose = signal(AccountPurpose::Bank);
                let currency = signal(Currency::CNY);
                let opening = signal(String::new());
                let error = signal(None::<String>);
                let focus = initial_focus();
                let close_now = move || open.set(CreateAccountOpen(false));
                let dirty = move || {
                    !name.get_untracked().trim().is_empty()
                        || !opening.get_untracked().trim().is_empty()
                };
                let close = guarded(dirty, close_now);

                let header = sheet_header(
                    || copy("New account", "新建账户").into(),
                    None,
                    || s().close.into(),
                    close,
                );

                // Keep the editor compact. A new name is the only required entry;
                // default account type and currency can be changed in place.
                let add_holding = guarded(dirty, move || {
                    close_now();
                    super::ask_to_add();
                });
                effect(move || {
                    purpose.get();
                    currency.get();
                    name.with(|_| ());
                    opening.with(|_| ());
                    error.set(None);
                });

                let balance_label = move || {
                    if purpose.get().kind() == AccountKind::Liabilities {
                        copy("Current balance owed", "当前待还金额")
                    } else {
                        copy("Current balance", "当前余额")
                    }
                };
                let body = view()
                    .gap_4()
                    .child(field(
                        || s().account_name,
                        text_input(name)
                            .label(|| s().account_name)
                            .placeholder(move || purpose_placeholder(purpose.get()).to_owned())
                            .element_ref(&focus),
                    ))
                    .child(crate::features::finance::ui::transactions::purpose_field(
                        purpose,
                    ))
                    .child(field(
                        || s().currency_label,
                        pill_segmented(
                            vec![
                                Segment::new(Currency::CNY, || "CNY".into()),
                                Segment::new(Currency::HKD, || "HKD".into()),
                                Segment::new(Currency::USD, || "USD".into()),
                            ],
                            move || currency.get(),
                            move |next| currency.set(next),
                        ),
                    ))
                    .child(field(
                        move || format!("{}{}", balance_label(), copy(" (optional)", "（选填）")),
                        value_editor(balance_input(opening).label(balance_label), move || {
                            currency.get().code()
                        }),
                    ))
                    .child(
                        Btn::ghost()
                            .size(crate::ui::Size::Small)
                            .icon(crate::ui::Icon::Pencil)
                            .label(|| {
                                copy("Add stock or holding via AI", "添加股票或持仓（对话）").into()
                            })
                            .on_press(add_holding),
                    );

                let actions = view()
                    .gap_2()
                    .child(note(move || error.get().map(Into::into), || true))
                    .child(
                        Btn::primary()
                            .label(|| copy("Create account", "创建账户").into())
                            .on_save(move || {
                                dismiss_keyboard();
                                let chosen_purpose = purpose.get_untracked();
                                let chosen_currency = currency.get_untracked();
                                let raw_name = name.get_untracked();
                                let Ok(account) = Account::new_in(
                                    chosen_purpose.kind(),
                                    &raw_name,
                                    chosen_currency,
                                ) else {
                                    error.set(Some(
                                        copy(
                                            "Enter a valid account name without ':'.",
                                            "请输入有效的账户名称（不能包含冒号）。",
                                        )
                                        .to_owned(),
                                    ));
                                    return false;
                                };
                                let raw_opening = opening.get_untracked();
                                let check = if raw_opening.trim().is_empty() {
                                    None
                                } else {
                                    let Some(actual) = book_amount(&account, raw_opening.trim())
                                    else {
                                        error.set(Some(amount_error().to_owned()));
                                        return false;
                                    };
                                    Some(balance_check(account.clone(), clock::today(), actual))
                                };
                                let result = finance::create_account_with_purpose(
                                    account,
                                    chosen_purpose,
                                    check,
                                );
                                let saved = result.is_ok();
                                match result {
                                    Ok(()) => {
                                        close_now();
                                        show_toast(copy("Account created", "账户已创建"), None);
                                    }
                                    Err(problem) => error.set(Some(message(&problem).to_owned())),
                                }
                                saved
                            }),
                    );

                task_sheet(
                    move || open.get().0,
                    close,
                    || SheetMode::Compact,
                    header,
                    body,
                    actions,
                )
                .into_element()
            })
        },
        || {},
    )
    .into_element()
}

#[derive(Clone, Default, PartialEq)]
struct RepayAccountTarget(Option<Account>);

pub(crate) fn open_repay_account(account: Account) {
    global::<RepayAccountTarget>().set(RepayAccountTarget(Some(account)));
}

pub(crate) fn repay_account_host() -> AnyElement {
    let target = global::<RepayAccountTarget>();
    retained_after_close(
        move || target.get().0,
        move |liability| {
            crate::ui::toast::clear_notice();
            untracked(move || {
                let currency = liability.currency();
                let current_balance = {
                    let entries = finance::transactions_snapshot();
                    let checks = finance::checks_snapshot();
                    let today = clock::today().0;
                    if super::account_data::observed(&liability, &entries, &checks, today) {
                        let book: i64 = entries
                            .iter()
                            .filter(|t| t.at.date() <= today)
                            .map(|t| t.amount_in(&liability))
                            .sum();
                        // Liability book balances are negative when money is owed.
                        (-book).max(0)
                    } else {
                        0
                    }
                };
                let sources: Vec<Account> = account_purpose::daily_accounts()
                    .into_iter()
                    .filter(|account| {
                        account.kind() == AccountKind::Assets
                            && account.currency() == currency
                            && *account != liability
                    })
                    .collect();
                let selected_source = signal(sources.first().cloned());
                let amount = signal(String::new());
                let error = signal(None::<String>);
                let close_now = move || target.set(RepayAccountTarget(None));
                let dirty = move || !amount.get_untracked().trim().is_empty();
                let close = guarded(dirty, close_now);

                let header_name = liability.name().to_owned();
                let header = sheet_header(
                    move || format!("{} · {header_name}", copy("Repay", "还款")).into(),
                    None,
                    || s().close.into(),
                    close,
                );

                let source_chips = if sources.is_empty() {
                    text(copy(
                        "No active asset account in this currency. Create a bank or wallet account first.",
                        "暂无同币种资产账户，请先新建银行账户或电子钱包。",
                    ))
                    .typo(Type::Subhead)
                    .text_color(color::caution())
                    .into_element()
                } else {
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .children(sources.into_iter().map(move |src| {
                            let chip_src = src.clone();
                            let active =
                                computed(move || selected_source.get().as_ref() == Some(&chip_src));
                            let label = src.name().to_owned();
                            let pick_src = src.clone();
                            nsh_base::button()
                                .on_press(move || {
                                    dismiss_keyboard();
                                    error.set(None);
                                    selected_source.set(Some(pick_src.clone()));
                                })
                                .px(px(12.0))
                                .py(px(8.0))
                                .rounded(px(16.0))
                                .border_1()
                                .border_color(move || {
                                    if active.get() {
                                        color::accent_ink()
                                    } else {
                                        color::line()
                                    }
                                })
                                .bg(move || {
                                    if active.get() {
                                        color::accent_soft()
                                    } else {
                                        AdaptiveColor::TRANSPARENT
                                    }
                                })
                                .child(
                                    text(label).typo(Type::Subhead).text_color(move || {
                                        if active.get() {
                                            color::accent_ink()
                                        } else {
                                            color::body()
                                        }
                                    }),
                                )
                        }))
                        .into_element()
                };

                let full_button = (current_balance > 0).then(|| {
                    let formatted = crate::features::finance::ui::currency::format(current_balance, currency);
                    let plain = format!(
                        "{}.{:02}",
                        current_balance / 100,
                        (current_balance % 100).abs()
                    );
                    Btn::tonal()
                        .label(move || {
                            format!(
                                "{} {}",
                                copy("Pay full balance", "全额还清"),
                                formatted
                            )
                            .into()
                        })
                        .on_press(move || {
                            error.set(None);
                            amount.set(plain.clone());
                        })
                });

                let body = view()
                    .gap_4()
                    .child(field(
                        || copy("Pay from", "转出账户"),
                        source_chips,
                    ))
                    .child(
                        view()
                            .gap_2()
                            .child(field(
                                || copy("Repayment amount", "还款金额"),
                                figure_input(
                                    amount,
                                    move || SharedString::from(currency.code()),
                                    || SharedString::from(copy("Repayment amount", "还款金额")),
                                ),
                            ))
                            .child(full_button),
                    )
                    .child(note(move || error.get().map(Into::into), || true));

                let liability_for_save = liability.clone();
                let liability_for_ai = liability.clone();
                let actions = view()
                    .gap_2()
                    .child(
                        Btn::primary()
                            .label(|| copy("Confirm repayment", "确认还款").into())
                            .disabled(move || selected_source.get().is_none())
                            .on_save(move || {
                                dismiss_keyboard();
                                let Some(from) = selected_source.get_untracked() else {
                                    return false;
                                };
                                let raw = amount.get_untracked();
                                let Some(minor) = money::parse(raw.trim(), false).filter(|v| *v > 0)
                                else {
                                    error.set(Some(
                                        copy(
                                            "Enter a positive amount with up to two decimal places.",
                                            "请输入大于零的金额，最多保留两位小数。",
                                        )
                                        .to_owned(),
                                    ));
                                    return false;
                                };
                                let payee = format!(
                                    "{}{}",
                                    copy("Repay ", "还"),
                                    liability_for_save.name()
                                );
                                let result = finance::record_transfer(
                                    from,
                                    liability_for_save.clone(),
                                    minor,
                                    payee,
                                );
                                let saved = result.is_ok();
                                match result {
                                    Ok(_) => {
                                        close_now();
                                        show_toast(
                                            copy("Repayment recorded", "还款已记录"),
                                            None,
                                        );
                                    }
                                    Err(problem) => error.set(Some(message(&problem).to_owned())),
                                }
                                saved
                            }),
                    )
                    .child(
                        Btn::ghost()
                            .label(|| copy("Record other entry via AI", "用 AI 记其他交易").into())
                            .on_press(move || {
                                dismiss_keyboard();
                                close_now();
                                crate::features::assistant::ui::ask(&format!(
                                    "{} ",
                                    liability_for_ai.name()
                                ));
                            }),
                    );

                task_sheet(
                    move || target.get().0.is_some(),
                    close,
                    || SheetMode::Editor,
                    header,
                    body,
                    actions,
                )
                .into_element()
            })
        },
        || {},
    )
    .into_element()
}
