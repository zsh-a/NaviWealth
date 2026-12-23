use super::{lookup, *};
use crate::{
    features::finance::ui::account_purpose::{label as purpose_label, settlement_accounts},
    i18n::catalog::{copy, is_zh},
    infrastructure::clock,
    ui::{
        Btn, Icon,
        field::{field, inline_field, note, text_input},
        radius,
        segmented::{Segment, pill_segmented},
        sheet::{
            SheetMode, initial_focus, retained_after_close, sheet_header, step_header, task_sheet,
        },
        surface::{hairline, row_button},
    },
};
use navi_finance::{
    account::Account,
    currency::Currency,
    holdings::{Quote, Trade},
    money,
};
use navi_health::meal::Day;
use nsh_core::element::KeyboardType;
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

fn decimal(
    role: Type,
    value: Signal<String>,
    label: impl Fn() -> &'static str + Copy + 'static,
) -> impl IntoElement {
    field(
        label,
        text_input(value)
            .keyboard_type(KeyboardType::Decimal)
            .label(label)
            .placeholder("0")
            .tabular_nums()
            .typo(role),
    )
}

fn fee_row(value: Signal<String>) -> impl IntoElement {
    inline_field(
        || copy("Fee (optional)", "手续费（选填）"),
        text_input(value)
            .keyboard_type(KeyboardType::Decimal)
            .placeholder("0")
            .tabular_nums(),
        None,
    )
}

struct TradeAmounts {
    quantity: i64,
    price: i64,
    amount: i64,
    fee: i64,
}

impl TradeAmounts {
    fn parse(
        kind: Kind,
        quantity: &str,
        price: &str,
        dividend: &str,
        fee: &str,
    ) -> Result<Self, &'static str> {
        let (quantity, price, amount) = if kind == Kind::Dividend {
            let amount = money::parse(dividend, false)
                .filter(|v| *v > 0)
                .ok_or_else(|| copy("Enter a positive dividend amount.", "分红金额须大于零。"))?;
            (0, 0, amount)
        } else {
            let units = |s: &str| holdings::parse_units(s).filter(|v| *v > 0);
            let (Some(quantity), Some(price)) = (units(quantity), units(price)) else {
                return Err(copy(
                    "Enter a positive quantity and price per unit.",
                    "数量和单价须大于零，最多保留六位小数。",
                ));
            };
            (quantity, price, 0)
        };
        let fee = if kind == Kind::Opening || fee.trim().is_empty() {
            0
        } else {
            money::parse(fee, false).ok_or_else(|| {
                copy(
                    "Enter a nonnegative fee with up to two decimal places.",
                    "手续费须为非负数，最多保留两位小数。",
                )
            })?
        };
        Ok(Self {
            quantity,
            price,
            amount,
            fee,
        })
    }
}

fn cash_preview(
    kind: Signal<Kind>,
    currency: Signal<Currency>,
    quantity: Signal<String>,
    price: Signal<String>,
    dividend: Signal<String>,
    fee: Signal<String>,
    cash: Signal<Option<Account>>,
) -> impl IntoElement {
    dynamic(move || {
        let kind = kind.get();
        let currency = currency.get();
        let direction = if kind == Kind::Buy {
            copy("Cash out", "将扣款")
        } else {
            copy("Cash in", "将入账")
        };
        let amount_pending = if kind == Kind::Dividend {
            dividend.get().trim().is_empty()
        } else {
            quantity.get().trim().is_empty() || price.get().trim().is_empty()
        };
        if amount_pending {
            return pair(direction, "—").into_element();
        }
        let preview = TradeAmounts::parse(
            kind,
            &quantity.get(),
            &price.get(),
            &dividend.get(),
            &fee.get(),
        )
        .and_then(|v| {
            kind.settlement(v.quantity, v.price, v.amount, v.fee)
                .map(|total| (total, v.fee))
                .map_err(|error| match (error, kind) {
                    (holdings::Error::Invalid, Kind::Dividend) => copy(
                        "The dividend must exceed the fee.",
                        "分红金额须大于手续费。",
                    ),
                    (holdings::Error::Invalid, Kind::Sell) => copy(
                        "The fee exceeds the sale proceeds.",
                        "手续费已超过卖出金额。",
                    ),
                    _ => copy(
                        "Check the quantity, price and fee.",
                        "请检查数量、单价和手续费。",
                    ),
                })
        });
        match preview {
            Err(hint) => text(hint)
                .typo(Type::Subhead)
                .text_color(color::muted())
                .into_element(),
            Ok((total, fee)) => {
                let signed = if kind == Kind::Buy { -total } else { total };
                let label = cash.get().map_or_else(
                    || copy("Choose a settlement account", "选择结算账户").to_owned(),
                    |account| format!("{} · {direction}", account.name()),
                );
                let mut row = view().gap_1().child(
                    view()
                        .w_full()
                        .min_w(px(0.0))
                        .flex_row()
                        .flex_wrap()
                        .items_baseline()
                        .justify_between()
                        .gap_x(px(12.0))
                        .gap_y(px(2.0))
                        .child(
                            text(label)
                                .min_w(px(0.0))
                                .max_w(relative(1.0))
                                .typo(Type::Body)
                                .text_color(color::muted()),
                        )
                        .child(
                            text(crate::features::finance::ui::currency::signed(
                                signed, currency,
                            ))
                            .min_w(px(0.0))
                            .max_w(relative(1.0))
                            .typo(Type::Headline)
                            .tabular_nums()
                            .text_color(color::ink()),
                        ),
                );
                if fee > 0 {
                    row = row.child(
                        text(format!(
                            "{} {}",
                            copy("Includes fee of", "已计入手续费"),
                            crate::features::finance::ui::currency::format(fee, currency),
                        ))
                        .typo(Type::Caption)
                        .text_color(color::muted()),
                    );
                }
                row.into_element()
            }
        }
    })
}

pub(super) fn price_editor_after_close(
    open: Signal<bool>,
    security: impl Fn() -> Option<Security> + Copy + 'static,
    initial_day: Day,
    after_close: impl Fn() + 'static,
) -> impl IntoElement {
    retained_after_close(
        move || open.get().then_some(()),
        move |_| {
            untracked(move || {
                let Some(sec) = security() else {
                    return view().into_element();
                };
                // Start from the price in force on that day; saving needs a change.
                let known = finance::holdings_snapshot()
                    .dated_prices(&sec, initial_day.0)
                    .last_key_value()
                    .map(|(_, price)| holdings::format_units(*price))
                    .unwrap_or_default();
                let value = signal(known.clone());
                let known = stored(known);
                let focus = initial_focus();
                let day = signal(initial_day.to_string());
                let unchanged = move || {
                    let typed = value.get();
                    let typed = typed.trim();
                    typed.is_empty()
                        || (known.with(|k| k == typed) && day.get() == initial_day.to_string())
                };
                let calendar = signal(false);
                let date_choice =
                    crate::ui::date_picker::DraftPicker::new(day, None, move || calendar.get());
                let error = signal(None::<String>);
                let discard = guarded(
                    move || known.with(|k| *k != value.get_untracked()),
                    move || open.set(false),
                );
                let close = move || {
                    if calendar.get_untracked() {
                        calendar.set(false);
                    } else {
                        discard();
                    }
                };
                let header = step_header(
                    move || {
                        if calendar.get() {
                            s().transaction_date.into()
                        } else {
                            s().update_price.into()
                        }
                    },
                    move || calendar.get(),
                    close,
                );
                let title = stored(format!("{} · {}", sec.name, sec.currency()));
                let sec_id = stored(sec.id.clone());
                let sec_currency = sec.currency();
                let manual_quotes = computed(move || {
                    let _ = finance::holdings_snapshot();
                    sec_id.with(|id| finance::manual_quotes_for(id))
                });
                let withdraw_target = computed(move || {
                    let quotes = manual_quotes.get();
                    let picked = day.get().parse::<Day>().ok().map(|d| d.0);
                    picked
                        .and_then(|d| quotes.iter().find(|q| q.day == d).cloned())
                        .or_else(|| quotes.last().cloned())
                });
                let body = dynamic(move || {
                    let show = calendar.get();
                    untracked(move || {
                        if show {
                            return date_choice.body().into_element();
                        }
                        view()
                            .gap_4()
                            .child(
                                text(title.with(|v| v.clone()))
                                    .typo(Type::Headline)
                                    .text_color(color::ink()),
                            )
                            .child(field(
                                || s().holding_price,
                                crate::ui::field::primary_number(value,sec_currency.code(),||s().holding_price,focus),
                            ))
                            .child(
                                row_button(move || {
                                    dismiss_keyboard();
                                    calendar.set(true);
                                })
                                .accessibility_label(|| Some(s().price_date.into()))
                                .mx(px(-crate::shell::components::rows::PRESS_BLEED))
                                .px(px(crate::shell::components::rows::PRESS_BLEED))
                                .rounded(px(crate::ui::radius::FIELD))
                                .child(
                                    text(|| s().price_date)
                                        .typo(Type::Body)
                                        .text_color(color::muted())
                                        .flex_1(),
                                )
                                .child(
                                    text(move || {
                                        day.get()
                                            .parse::<Day>()
                                            .map(|d| {
                                                s().axis_date(
                                                    d,
                                                    d.0.year() != clock::today().0.year(),
                                                )
                                            })
                                            .unwrap_or_default()
                                    })
                                    .typo(Type::Body)
                                    .text_color(color::ink()),
                                )
                                .child(crate::ui::icon(
                                    Icon::ChevronRight,
                                    15.0,
                                    color::faint(),
                                )),
                            )
                            .child(dynamic(move || {
                                let Some(existing) = withdraw_target.get() else {
                                    return view().into_element();
                                };
                                let date_str = s().axis_date(
                                    Day(existing.day),
                                    existing.day.year() != clock::today().0.year(),
                                );
                                let price_str = crate::features::finance::ui::currency::unit_price(
                                    existing.price,
                                    sec_currency,
                                );
                                view()
                                    .pt_2()
                                    .gap_2()
                                    .child(hairline(0.0))
                                    .child(
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .gap_2()
                                            .style_when(
                                                || font_scale() > 1.2,
                                                |s| s.flex_col().items_start().gap_1(),
                                            )
                                            .child(
                                                view()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .gap(px(2.0))
                                                    .child(
                                                        text(|| {
                                                            copy(
                                                                "Recorded manual price",
                                                                "已录手动价格",
                                                            )
                                                        })
                                                        .typo(Type::Caption)
                                                        .text_color(color::muted()),
                                                    )
                                                    .child(
                                                        text(format!("{date_str} · {price_str}"))
                                                            .typo(Type::Subhead)
                                                            .tabular_nums()
                                                            .text_color(color::body()),
                                                    ),
                                            )
                                            .child(
                                                Btn::ghost()
                                                    .size(crate::ui::Size::Small)
                                                    .label(|| {
                                                        copy("Withdraw", "撤回手动价").into()
                                                    })
                                                    .on_press(move || {
                                                        match finance::remove_quote(&existing) {
                                                            Ok(()) => {
                                                                dismiss_keyboard();
                                                                open.set(false);
                                                                show_toast(
                                                                    copy(
                                                                        "Manual price withdrawn",
                                                                        "已撤销手动价格",
                                                                    ),
                                                                    None,
                                                                );
                                                            }
                                                            Err(cause) => {
                                                                log::error!(
                                                                    "holdings: withdraw price failed: {cause}"
                                                                );
                                                                error.set(Some(
                                                                    failure(&cause).into(),
                                                                ));
                                                            }
                                                        }
                                                    })
                                                    .min_h(px(48.0))
                                                    .accessibility_label(|| {
                                                        Some(
                                                            copy(
                                                                "Withdraw manual price",
                                                                "撤回手动价格",
                                                            )
                                                            .into(),
                                                        )
                                                    }),
                                            ),
                                    )
                                    .into_element()
                            }))
                            .into_element()
                    })
                });
                let action = view()
                    .gap_2()
                    .child(when(
                        move || calendar.get(),
                        move || date_choice.actions(move || calendar.set(false)),
                    ))
                    .child(note(move || error.get().map(Into::into), || true))
                    .child(
                        Btn::primary()
                            .label(|| s().update_price.into())
                            .disabled(unchanged)
                            .on_save(move || {
                                let proposal = || -> Result<Quote, holdings::Error> {
                                    Ok(Quote {
                                        security: sec.id.clone(),
                                        day: day
                                            .get_untracked()
                                            .parse::<Day>()
                                            .map_err(|_| holdings::Error::Invalid)?
                                            .0,
                                        price: holdings::parse_units(&value.get_untracked())
                                            .ok_or(holdings::Error::Invalid)?,
                                    })
                                };
                                let result = proposal().and_then(|q| finance::set_quote(&q));
                                let saved = result.is_ok();
                                match result {
                                    Ok(()) => {
                                        dismiss_keyboard();
                                        open.set(false);
                                        show_toast(s().price_saved, None);
                                    }
                                    Err(cause) => {
                                        log::error!("holdings: price failed: {cause}");
                                        error.set(Some(failure(&cause).into()));
                                    }
                                }
                                saved
                            })
                            .style_when(move || calendar.get(), |s| s.hidden()),
                    );
                task_sheet(
                    move || open.get(),
                    close,
                    || SheetMode::Compact,
                    header,
                    crate::ui::feedback::panel_stack(move || u8::from(calendar.get()), body),
                    action,
                )
                .into_element()
            })
        },
        after_close,
    )
}

/// Compact sheet to rename a holding or unlink its catalog code while keeping
/// its trades, cost basis, currency and manual prices intact.
pub(super) fn holding_editor_after_close(
    open: Signal<bool>,
    security: impl Fn() -> Option<Security> + Copy + 'static,
    link: Signal<bool>,
    after_close: impl Fn() + 'static,
) -> impl IntoElement {
    retained_after_close(
        move || open.get().then_some(()),
        move |_| {
            untracked(move || {
                let Some(sec) = security() else {
                    return view().into_element();
                };
                let sec_id = stored(sec.id.clone());
                let original_name = stored(sec.name.clone());
                let sec_currency = sec.currency();
                let name = signal(sec.name);
                let focus = initial_focus();
                let error = signal(None::<String>);
                let asking = signal(false);
                let dirty =
                    move || original_name.with(|saved| saved != name.get_untracked().trim());
                let close = guarded(dirty, move || open.set(false));
                let choose_listing = guarded(dirty, move || {
                    link.set(true);
                    open.set(false);
                });
                let binding = computed(move || {
                    sec_id.with(|id| catalog::bindings().into_iter().find(|b| b.security == *id))
                });
                let rename_conflict = computed(move || {
                    sec_id.with(|id| {
                        lookup::find_name_conflict(
                            &name.get(),
                            &finance::holdings_snapshot(),
                            clock::today().0,
                            id,
                        )
                    })
                });
                let header =
                    step_header(|| copy("Edit security", "编辑标的").into(), || false, close);
                let body = view()
                    .gap_4()
                    .child(field(
                        || s().security_name,
                        text_input(name)
                            .element_ref(&focus)
                            .label(|| s().security_name)
                            .on_change(move |value: &str| {
                                name.set(value.to_owned());
                                error.set(None);
                            }),
                    ))
                    .child(dynamic(move || {
                        rename_conflict.get().map(|conflict| {
                            let message = if is_zh() {
                                format!(
                                    "与已有持仓「{}」（{}）重名，请使用其他名称。",
                                    conflict.security.name,
                                    conflict.state.label()
                                )
                            } else {
                                format!(
                                    "Conflicts with “{}” ({}). Choose a distinct name.",
                                    conflict.security.name,
                                    conflict.state.label()
                                )
                            };
                            view()
                                .bg(color::caution_soft())
                                .rounded(px(radius::WELL))
                                .border_curve(BorderCurve::Continuous)
                                .px(px(14.0))
                                .py(px(10.0))
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(crate::ui::icon(Icon::Alert, 16.0, color::caution()))
                                .child(
                                    text(message)
                                        .typo(Type::Caption)
                                        .text_color(color::body())
                                        .flex_1(),
                                )
                        })
                    }))
                    .child(
                        text(format!("{} · {}", s().currency_label, sec_currency.code()))
                            .typo(Type::Caption)
                            .text_color(color::muted()),
                    )
                    .child(dynamic(move || {
                        let Some(b) = binding.get() else {
                            return row_button(choose_listing)
                                .px_0()
                                .child(
                                    text(|| copy("Link a market listing", "关联市场标的"))
                                        .typo(Type::Body)
                                        .text_color(color::ink())
                                        .flex_1(),
                                )
                                .child(crate::ui::icon(Icon::ChevronRight, 15.0, color::faint()))
                                .into_element();
                        };
                        let summary = format!(
                            "{} · {} · {}",
                            crate::i18n::catalog::market(&b.market),
                            b.symbol,
                            b.currency
                        );
                        view()
                            .pt_2()
                            .gap_2()
                            .child(hairline(0.0))
                            .child(
                                row_button(choose_listing)
                                    .px_0()
                                    .child(
                                        view()
                                            .flex_1()
                                            .gap(px(2.0))
                                            .child(
                                                text(|| copy("Market listing", "市场标的"))
                                                    .typo(Type::Body)
                                                    .text_color(color::ink()),
                                            )
                                            .child(
                                                text(summary)
                                                    .typo(Type::Caption)
                                                    .text_color(color::muted()),
                                            ),
                                    )
                                    .child(
                                        text(|| copy("Change", "更换"))
                                            .typo(Type::Subhead)
                                            .text_color(color::muted()),
                                    )
                                    .child(crate::ui::icon(
                                        Icon::ChevronRight,
                                        15.0,
                                        color::faint(),
                                    )),
                            )
                            .child(
                                Btn::ghost()
                                    .label(|| copy("Unlink code", "解除代码关联").into())
                                    .disabled(move || asking.get())
                                    .on_press(move || {
                                        if asking.get_untracked() {
                                            return;
                                        }
                                        asking.set(true);
                                        dismiss_keyboard();
                                        let answer = alert_dialog()
                                            .title(copy("Unlink this code?", "解除代码关联？"))
                                            .description(copy(
                                                "Automatic quotes will stop and provider marks will be archived. Your trades, cost and manual prices stay intact.",
                                                "将停止自动获取行情并归档已有行情报价，原有交易、成本和手动价格会完整保留。",
                                            ))
                                            .cancel("keep", s().cancel)
                                            .destructive(
                                                "unlink",
                                                copy("Unlink code", "解除代码关联"),
                                            )
                                            .show();
                                        spawn(async move {
                                            let confirmed = answer
                                                .await
                                                .is_ok_and(|r| r.action.as_deref() == Some("unlink"));
                                            asking.set(false);
                                            if !confirmed {
                                                return;
                                            }
                                            // Publish can synchronously recompute binding and conflict signals.
                                            let id = sec_id.get();
                                            match catalog::unbind(&id) {
                                                Ok(_) => {
                                                    open.set(false);
                                                    show_toast(
                                                        copy("Code unlinked", "已解除代码关联"),
                                                        None,
                                                    );
                                                }
                                                Err(cause) => {
                                                    log::warn!("holdings: unbind failed: {cause}");
                                                    error.set(Some(
                                                        s().error_transaction_storage.into(),
                                                    ));
                                                }
                                            }
                                        });
                                    }),
                            )
                            .into_element()
                    }));
                let action = view()
                    .gap_2()
                    .child(note(move || error.get().map(Into::into), || true))
                    .child(
                        Btn::primary()
                            .label(|| s().save_account_changes.into())
                            .disabled(move || {
                                let trimmed = name.get();
                                let trimmed = trimmed.trim();
                                trimmed.is_empty()
                                    || original_name.with(|saved| saved == trimmed)
                                    || rename_conflict.with(Option::is_some)
                            })
                            .on_save(move || {
                                let trimmed = name.get_untracked();
                                // Release the Stored borrow before the ledger publishes its new snapshot.
                                let id = sec_id.get();
                                let result = finance::rename_security(&id, &trimmed);
                                let saved = result.is_ok();
                                match result {
                                    Ok(()) => {
                                        dismiss_keyboard();
                                        open.set(false);
                                        show_toast(copy("Security updated", "标的已更新"), None);
                                    }
                                    Err(cause) => {
                                        log::error!("holdings: rename failed: {cause}");
                                        error.set(Some(failure(&cause).into()));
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
                    action,
                )
                .into_element()
            })
        },
        after_close,
    )
}

#[derive(Clone, Copy, PartialEq)]
enum EditPanel {
    Main,
    Date,
    Cash,
}

/// Edits an existing saved trade (quantity, price/dividend, fee, date, and
/// settlement cash account) atomically while preserving its id and security.
pub fn trade_edit_editor(open: Signal<Option<Trade>>) -> impl IntoElement {
    trade_edit_editor_after_close(open, || {})
}

pub(super) fn trade_edit_editor_after_close(
    open: Signal<Option<Trade>>,
    after_close: impl Fn() + 'static,
) -> impl IntoElement {
    retained_after_close(
        move || open.get(),
        move |initial| {
            untracked(move || {
                let book = finance::holdings_snapshot();
                let Some(sec) = book
                    .securities
                    .iter()
                    .find(|s| s.id == initial.security)
                    .cloned()
                else {
                    return view().into_element();
                };
                let sec_currency = sec.currency();
                let kind = signal(initial.kind);
                let currency = signal(sec_currency);
                let quantity = signal(if initial.kind == Kind::Dividend {
                    String::new()
                } else {
                    holdings::format_units(initial.quantity)
                });
                let price = signal(if initial.kind == Kind::Dividend {
                    String::new()
                } else {
                    holdings::format_units(initial.price)
                });
                let dividend = signal(if initial.kind == Kind::Dividend {
                    money::format(initial.amount)
                } else {
                    String::new()
                });
                let fee = signal(if initial.fee == 0 {
                    String::new()
                } else {
                    money::format(initial.fee)
                });
                let cash = signal(initial.cash.clone());
                let day = signal(Day(initial.at.date()).to_string());
                let original_qty = stored(quantity.get());
                let original_price = stored(price.get());
                let original_div = stored(dividend.get());
                let original_fee = stored(fee.get());
                let original_day = stored(day.get());
                let original_cash = stored(initial.cash.clone());
                let original = stored(initial);
                let panel = signal(EditPanel::Main);
                let date_choice = crate::ui::date_picker::DraftPicker::new(day, None, move || {
                    panel.get() == EditPanel::Date
                });
                let error = signal(None::<String>);
                let dirty = move || {
                    original_qty.with(|v| v != &quantity.get_untracked())
                        || original_price.with(|v| v != &price.get_untracked())
                        || original_div.with(|v| v != &dividend.get_untracked())
                        || original_fee.with(|v| v != &fee.get_untracked())
                        || original_day.with(|v| v != &day.get_untracked())
                        || original_cash.with(|v| *v != cash.get_untracked())
                };
                let discard = guarded(dirty, move || open.set(None));
                let close = move || {
                    if panel.get_untracked() != EditPanel::Main {
                        panel.set(EditPanel::Main);
                        error.set(None);
                    } else {
                        discard();
                    }
                };
                let header = step_header(
                    move || match panel.get() {
                        EditPanel::Date => s().transaction_date.into(),
                        EditPanel::Cash => s().cash_account.into(),
                        EditPanel::Main => copy("Edit trade", "编辑交易").into(),
                    },
                    move || panel.get() != EditPanel::Main,
                    close,
                );
                let subtitle = stored(format!(
                    "{} · {} · {}",
                    kind_label(kind.get_untracked()),
                    sec.name,
                    sec_currency.code()
                ));
                let body = dynamic(move || {
                    let active = panel.get();
                    untracked(move || match active {
                        EditPanel::Date => date_choice.body().into_element(),
                        EditPanel::Cash => {
                            let accounts = settlement_accounts(sec_currency);
                            let chosen = cash.get_untracked();
                            let mut list = view().gap_1();
                            if accounts.is_empty() {
                                list = list.child(
                                    text(copy(
                                        "No settlement accounts in this currency.",
                                        "当前币种暂无结算账户。",
                                    ))
                                    .typo(Type::Body)
                                    .text_color(color::muted())
                                    .py_4(),
                                );
                            }
                            for account in accounts {
                                let selected = chosen.as_ref() == Some(&account);
                                let purpose = finance::account_purpose(&account);
                                let detail = format!(
                                    "{} · {}",
                                    purpose.map(purpose_label).unwrap_or(s().asset_account),
                                    account.currency().code()
                                );
                                let name = account.name().to_owned();
                                let label = format!("{name}, {detail}");
                                list = list.child(
                                    row_button(move || {
                                        cash.set(Some(account.clone()));
                                        error.set(None);
                                        panel.set(EditPanel::Main);
                                    })
                                    .accessibility_label(Some(label.into()))
                                    .mx(px(-crate::shell::components::rows::PRESS_BLEED))
                                    .px(px(crate::shell::components::rows::PRESS_BLEED))
                                    .rounded(px(crate::ui::radius::FIELD))
                                    .min_h(px(52.0))
                                    .child(
                                        view()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .gap(px(2.0))
                                            .child(text(name).typo(Type::Body).text_color(
                                                if selected {
                                                    color::accent_ink()
                                                } else {
                                                    color::ink()
                                                },
                                            ))
                                            .child(
                                                text(detail)
                                                    .typo(Type::Caption)
                                                    .text_color(color::muted()),
                                            ),
                                    )
                                    .child(selected.then(
                                        || crate::ui::icon(Icon::Check, 18.0, color::accent_ink()),
                                    )),
                                );
                            }
                            list.into_element()
                        }
                        EditPanel::Main => {
                            let is_dividend = kind.get_untracked() == Kind::Dividend;
                            let is_opening = kind.get_untracked() == Kind::Opening;
                            view()
                                .gap_3()
                                .child(
                                    text(subtitle.with(|v| v.clone()))
                                        .typo(Type::Subhead)
                                        .text_color(color::muted()),
                                )
                                .child(if is_dividend {
                                    decimal(Type::Figure, dividend, || s().dividend_amount)
                                        .into_element()
                                } else {
                                    let price_label = if is_opening {
                                        || s().unit_cost
                                    } else {
                                        || s().trade_price
                                    };
                                    view()
                                        .flex_row()
                                        .gap_3()
                                        .style_when(
                                            || window().width.0 / font_scale() < 380.0,
                                            |s| s.flex_col(),
                                        )
                                        .child(view().flex_1().min_w(px(0.0)).child(decimal(
                                            Type::Figure,
                                            quantity,
                                            || s().quantity,
                                        )))
                                        .child(view().flex_1().min_w(px(0.0)).child(decimal(
                                            Type::Figure,
                                            price,
                                            price_label,
                                        )))
                                        .into_element()
                                })
                                .child((!is_opening).then(|| {
                                    row_button(move || {
                                        dismiss_keyboard();
                                        panel.set(EditPanel::Cash);
                                    })
                                    .accessibility_label(|| Some(s().cash_account.into()))
                                    .mx(px(-crate::shell::components::rows::PRESS_BLEED))
                                    .px(px(crate::shell::components::rows::PRESS_BLEED))
                                    .rounded(px(crate::ui::radius::FIELD))
                                    .min_h(px(48.0))
                                    .child(
                                        text(|| s().cash_account)
                                            .typo(Type::Body)
                                            .text_color(color::muted())
                                            .flex_1(),
                                    )
                                    .child(
                                        text(move || {
                                            cash.get()
                                                .map(|a| a.name().to_owned())
                                                .unwrap_or_else(|| s().choose_account.to_owned())
                                        })
                                        .typo(Type::Body)
                                        .text_color(color::ink()),
                                    )
                                    .child(crate::ui::icon(
                                        Icon::ChevronRight,
                                        15.0,
                                        color::faint(),
                                    ))
                                }))
                                .child(
                                    row_button(move || {
                                        dismiss_keyboard();
                                        panel.set(EditPanel::Date);
                                    })
                                    .accessibility_label(|| Some(s().transaction_date.into()))
                                    .mx(px(-crate::shell::components::rows::PRESS_BLEED))
                                    .px(px(crate::shell::components::rows::PRESS_BLEED))
                                    .rounded(px(crate::ui::radius::FIELD))
                                    .min_h(px(48.0))
                                    .child(
                                        text(|| s().transaction_date)
                                            .typo(Type::Body)
                                            .text_color(color::muted())
                                            .flex_1(),
                                    )
                                    .child(
                                        text(move || {
                                            day.get()
                                                .parse::<Day>()
                                                .map(|d| {
                                                    s().axis_date(
                                                        d,
                                                        d.0.year() != clock::today().0.year(),
                                                    )
                                                })
                                                .unwrap_or_default()
                                        })
                                        .typo(Type::Body)
                                        .text_color(color::ink()),
                                    )
                                    .child(crate::ui::icon(
                                        Icon::ChevronRight,
                                        15.0,
                                        color::faint(),
                                    )),
                                )
                                .child((!is_opening).then(|| decimal(Type::Body, fee, || s().fee)))
                                .into_element()
                        }
                    })
                });
                let action = view()
                    .gap_2()
                    .child(when(
                        move || panel.get() == EditPanel::Date,
                        move || date_choice.actions(move || panel.set(EditPanel::Main)),
                    ))
                    .child(note(move || error.get().map(Into::into), || true))
                    .child(when(
                        move || panel.get() == EditPanel::Main && kind.get() != Kind::Opening,
                        move || cash_preview(kind, currency, quantity, price, dividend, fee, cash),
                    ))
                    .child(
                        Btn::primary()
                            .label(move || {
                                if panel.get() != EditPanel::Main {
                                    s().done.into()
                                } else {
                                    s().save_account_changes.into()
                                }
                            })
                            .disabled(move || {
                                let changed = original_qty.with(|v| *v != quantity.get())
                                    || original_price.with(|v| *v != price.get())
                                    || original_div.with(|v| *v != dividend.get())
                                    || original_fee.with(|v| *v != fee.get())
                                    || original_day.with(|v| *v != day.get())
                                    || original_cash.with(|v| *v != cash.get());
                                panel.get() == EditPanel::Main
                                    && (!changed
                                        || if kind.get() == Kind::Dividend {
                                            dividend.get().trim().is_empty()
                                        } else {
                                            quantity.get().trim().is_empty()
                                                || price.get().trim().is_empty()
                                        })
                            })
                            .on_press_silent(move || {
                                if panel.get_untracked() != EditPanel::Main {
                                    panel.set(EditPanel::Main);
                                    return;
                                }
                                let build = || -> Result<Trade, holdings::Error> {
                                    let old = original.with(|v| v.clone());
                                    let chosen_day = day
                                        .get_untracked()
                                        .parse::<Day>()
                                        .map_err(|_| holdings::Error::Invalid)?;
                                    let amounts = TradeAmounts::parse(
                                        old.kind,
                                        &quantity.get_untracked(),
                                        &price.get_untracked(),
                                        &dividend.get_untracked(),
                                        &fee.get_untracked(),
                                    )
                                    .map_err(|_| holdings::Error::Invalid)?;
                                    Ok(Trade {
                                        at: chosen_day.0.to_datetime(old.at.time()),
                                        quantity: amounts.quantity,
                                        price: amounts.price,
                                        amount: amounts.amount,
                                        fee: amounts.fee,
                                        cash: if old.kind == Kind::Opening {
                                            None
                                        } else {
                                            cash.get_untracked()
                                        },
                                        ..old
                                    })
                                };
                                let result =
                                    build().and_then(|updated| finance::update_trade(&updated));
                                crate::ui::haptics::outcome(result.is_ok());
                                match result {
                                    Ok(()) => {
                                        dismiss_keyboard();
                                        open.set(None);
                                        show_toast(copy("Trade updated", "交易已更新"), None);
                                    }
                                    Err(holdings::Error::Cash) => {
                                        error.set(Some(s().holding_cash_error.into()));
                                        panel.set(EditPanel::Cash);
                                    }
                                    Err(cause) => {
                                        log::error!("holdings: update trade failed: {cause}");
                                        error.set(Some(failure(&cause).into()));
                                    }
                                }
                            })
                            .style_when(move || panel.get() == EditPanel::Date, |s| s.hidden()),
                    );
                task_sheet(
                    move || open.get().is_some(),
                    close,
                    move || {
                        if panel.get() == EditPanel::Date {
                            SheetMode::Compact
                        } else {
                            SheetMode::Editor
                        }
                    },
                    header,
                    crate::ui::feedback::panel_stack(
                        move || u8::from(panel.get() != EditPanel::Main),
                        body,
                    ),
                    action,
                )
                .into_element()
            })
        },
        after_close,
    )
}

#[derive(Clone, Default, PartialEq)]
struct AddTradeTarget(Option<(String, Kind)>);

pub(crate) fn open_add_trade(security_id: String, kind: Kind) {
    global::<AddTradeTarget>().set(AddTradeTarget(Some((security_id, kind))));
}

pub(crate) fn add_trade_host() -> AnyElement {
    let target = global::<AddTradeTarget>();
    retained_after_close(
        move || {
            let (id, kind) = target.get().0?;
            let book = finance::holdings_snapshot();
            let security = book.securities.iter().find(|s| s.id == id)?;
            Some((security.clone(), kind))
        },
        move |(security, chosen)| {
            crate::ui::toast::clear_notice();
            untracked(move || {
                let currency = security.currency();
                let accounts = settlement_accounts(currency);
                let kind = signal(chosen);
                let quantity = signal(String::new());
                let price = signal(String::new());
                let dividend = signal(String::new());
                let fee = signal(String::new());
                let cash = signal(accounts.first().cloned());
                let error = signal(None::<String>);
                let close_now = move || target.set(AddTradeTarget(None));
                let dirty = move || {
                    !quantity.get_untracked().trim().is_empty()
                        || !price.get_untracked().trim().is_empty()
                        || !dividend.get_untracked().trim().is_empty()
                        || !fee.get_untracked().trim().is_empty()
                };
                let close = guarded(dirty, close_now);

                let title_name = security.name.clone();
                let header = sheet_header(
                    move || {
                        format!("{} · {title_name}", copy("Record trade", "记录交易")).into()
                    },
                    None,
                    || s().close.into(),
                    close,
                );

                let cash_chips = if accounts.is_empty() {
                    text(copy(
                        "No matching-currency bank or brokerage cash account. Create one in Assets first.",
                        "暂无同币种银行或证券资金账户，请先在资产页新建。",
                    ))
                    .typo(Type::Subhead)
                    .text_color(color::caution())
                    .into_element()
                } else {
                    nsh_base::toggle_group()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .children(accounts.into_iter().map(move |account| {
                            let chip_acc = account.clone();
                            let active = computed(move || cash.get().as_ref() == Some(&chip_acc));
                            let label = account.name().to_owned();
                            let pick_acc = account.clone();
                            crate::ui::button::suggestion_chip(
                                move || label.clone().into(),
                                move || active.get(),
                                move || {
                                    dismiss_keyboard();
                                    error.set(None);
                                    cash.set(Some(pick_acc.clone()));
                                },
                            )
                        }))
                        .into_element()
                };

                let body = view()
                    .gap_4()
                    .child(pill_segmented(
                        vec![
                            Segment::new(Kind::Buy, || s().buy.into()),
                            Segment::new(Kind::Sell, || s().sell.into()),
                            Segment::new(Kind::Dividend, || s().dividend.into()),
                        ],
                        move || kind.get(),
                        move |next| {
                            kind.set(next);
                            error.set(None);
                        },
                    ))
                    .child(dynamic(move || {
                        if kind.get() == Kind::Dividend {
                            decimal(Type::Figure, dividend, || copy("Dividend amount", "分红金额"))
                                .into_element()
                        } else {
                            view()
                                .flex_row()
                                .gap_3()
                                .style_when(|| window().width.0 / font_scale() < 380.0, |s| s.flex_col())
                                .child(
                                    view()
                                        .flex_1()
                                        .child(decimal(Type::Figure, quantity, || s().quantity)),
                                )
                                .child(
                                    view().flex_1().child(decimal(Type::Figure, price, || {
                                        copy("Unit price", "成交单价")
                                    })),
                                )
                                .into_element()
                        }
                    }))
                    .child(fee_row(fee))
                    .child(field(
                        move || -> SharedString {
                            format!(
                                "{} ({})",
                                copy("Settlement account", "结算账户"),
                                currency.code()
                            )
                            .into()
                        },
                        cash_chips,
                    ))
                    .child(note(move || error.get().map(Into::into), || true));

                let security_id = security.id.clone();
                let security_name_for_ai = security.name.clone();
                let security_for_ai=security.id.clone();
                let actions = view()
                    .gap_2()
                    .child(
                        Btn::primary()
                            .label(|| copy("Save trade", "保存交易").into())
                            .disabled(move || cash.get().is_none())
                            .on_save(move || {
                                dismiss_keyboard();
                                let chosen_kind = kind.get_untracked();
                                let amounts = match TradeAmounts::parse(
                                    chosen_kind,
                                    &quantity.get_untracked(),
                                    &price.get_untracked(),
                                    &dividend.get_untracked(),
                                    &fee.get_untracked(),
                                ) {
                                    Ok(parsed) => parsed,
                                    Err(msg) => {
                                        error.set(Some(msg.to_owned()));
                                        return false;
                                    }
                                };
                                let Some(settlement) = cash.get_untracked() else {
                                    error.set(Some(s().holding_cash_error.to_owned()));
                                    return false;
                                };
                                let now = clock::now_ms();
                                let trade = Trade {
                                    id: format!("trade:{now}:{}", std::process::id()),
                                    security: security_id.clone(),
                                    at: clock::zoned(now).datetime(),
                                    kind: chosen_kind,
                                    quantity: amounts.quantity,
                                    price: amounts.price,
                                    amount: amounts.amount,
                                    fee: amounts.fee,
                                    cash: Some(settlement),
                                };
                                let result = finance::add_trade(None, &trade);
                                let saved = result.is_ok();
                                match result {
                                    Ok(()) => {
                                        close_now();
                                        show_toast(copy("Trade saved", "交易已保存"), None);
                                    }
                                    Err(cause) => {
                                        error.set(Some(failure(&cause).to_owned()));
                                    }
                                }
                                saved
                            }),
                    )
                    .child(
                        Btn::ghost()
                            .label(|| copy("Record via AI", "用 AI 对话记录").into())
                            .on_press(move || {
                                dismiss_keyboard();
                                close_now();
                                if let Err(reason)=crate::features::assistant::ui::ask_context(format!("{security_name_for_ai} "),crate::features::assistant::studio::Lens::object("holding",security_name_for_ai.clone(),security_for_ai.clone())){show_toast(reason,None);}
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
