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
        sheet::{SheetMode, initial_focus, retained_after_close, step_header, task_sheet},
        surface::{hairline, row_button},
    },
};
use navi_finance::{
    account::Account,
    currency::Currency,
    holdings::{Quote, ShareChange, Trade},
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
            .label(|| s().fee)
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
        if kind.changes_shares() {
            let quantity = holdings::parse_units(quantity)
                .filter(|n| *n > 0)
                .ok_or_else(|| copy("Enter the change in shares.", "请填写变动份额。"))?;
            return Ok(Self {
                quantity,
                price: 0,
                amount: 0,
                fee: 0,
            });
        }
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
                                .max_w_full()
                                .typo(Type::Body)
                                .text_color(color::muted()),
                        )
                        .child(
                            text(crate::features::finance::ui::currency::signed(
                                signed, currency,
                            ))
                            .min_w(px(0.0))
                            .max_w_full()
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
        move |trade| {
            untracked(move || {
                let book = finance::holdings_snapshot();
                let Some(security) = book
                    .securities
                    .iter()
                    .find(|s| s.id == trade.security)
                    .cloned()
                else {
                    return view().into_element();
                };
                let draft = TradeDraft {
                    security,
                    kind: trade.kind,
                    new: false,
                    binding: None,
                    search: false,
                };
                trade_form(
                    draft,
                    Some(trade),
                    move || open.get().is_some(),
                    move || open.set(None),
                )
            })
        },
        after_close,
    )
}

#[derive(Clone, PartialEq)]
struct TradeDraft {
    security: Security,
    kind: Kind,
    new: bool,
    binding: Option<navi_finance::catalog::SecurityBinding>,
    search: bool,
}

#[derive(Clone, Default, PartialEq)]
struct AddTradeTarget(Option<TradeDraft>);

pub(crate) fn open_add_trade(id: String, kind: Kind) {
    let book = finance::holdings_snapshot();
    let Some(security) = book.securities.iter().find(|s| s.id == id).cloned() else {
        return;
    };
    global::<AddTradeTarget>().set(AddTradeTarget(Some(TradeDraft {
        security,
        kind,
        new: false,
        binding: None,
        search: false,
    })));
}

pub(crate) fn open_purchase(
    security: Security,
    binding: Option<navi_finance::catalog::SecurityBinding>,
) {
    let new = !finance::holdings_snapshot()
        .securities
        .iter()
        .any(|s| s.id == security.id);
    global::<AddTradeTarget>().set(AddTradeTarget(Some(TradeDraft {
        security,
        kind: Kind::Buy,
        new,
        binding,
        search: true,
    })));
}

pub(crate) fn add_trade_host() -> AnyElement {
    let target = global::<AddTradeTarget>();
    retained_after_close(
        move || target.get().0,
        move |subject| {
            untracked(move || {
                crate::ui::toast::clear_notice();
                trade_form(
                    subject,
                    None,
                    move || target.with(|t| t.0.is_some()),
                    move || target.set(AddTradeTarget(None)),
                )
            })
        },
        || {},
    )
    .into_element()
}

/// Both entry points use one draft, calendar, settlement preview and save path.
/// Never insert a new security merely because a search result was tapped.
fn trade_form(
    subject: TradeDraft,
    initial: Option<Trade>,
    open: impl Fn() -> bool + Copy + 'static,
    dismiss: impl Fn() + Copy + 'static,
) -> AnyElement {
    let creating = initial.is_none();
    let sec = &subject.security;
    let book = finance::holdings_snapshot();
    let first = !book.trades.iter().any(|t| t.security == sec.id);
    let held = !first
        && book
            .position(sec, clock::today().0)
            .is_ok_and(|p| p.quantity > 0);
    let sec_currency = sec.currency();
    let adjustment = subject.kind.changes_shares();
    let kind = signal(subject.kind);
    let currency = signal(sec_currency);
    let format = |v| {
        if v == 0 {
            String::new()
        } else {
            holdings::format_units(v)
        }
    };
    let quantity = signal(
        initial
            .as_ref()
            .map_or_else(String::new, |t| format(t.quantity)),
    );
    let price = signal(
        initial
            .as_ref()
            .map_or_else(String::new, |t| format(t.price)),
    );
    let dividend = signal(
        initial
            .as_ref()
            .filter(|t| t.amount > 0)
            .map_or_else(String::new, |t| money::format(t.amount)),
    );
    let fee = signal(
        initial
            .as_ref()
            .filter(|t| t.fee > 0)
            .map_or_else(String::new, |t| money::format(t.fee)),
    );
    let cash = signal(if let Some(t) = &initial {
        t.cash.clone()
    } else {
        settlement_accounts(sec_currency).into_iter().next()
    });
    let day = signal(
        initial
            .as_ref()
            .map_or_else(clock::today, |t| Day(t.at.date()))
            .to_string(),
    );
    let original_qty = stored(quantity.get());
    let original_price = stored(price.get());
    let original_div = stored(dividend.get());
    let original_fee = stored(fee.get());
    let original_day = stored(day.get());
    let original_cash = stored(cash.get());
    let original = stored(initial);
    let subject = stored(subject);
    // One effective identity for the preview and the eventual replay, even
    // when a backdated action falls between two trades on the same day.
    let trade_id = stored(original.with(|v| {
        v.as_ref()
            .map(|t| t.id.clone())
            .unwrap_or_else(|| format!("trade:{}:{}", clock::now_ms(), std::process::id()))
    }));
    let trade_time = original.with(|v| {
        v.as_ref()
            .map_or_else(|| clock::zoned(clock::now_ms()).time(), |t| t.at.time())
    });
    let share_base = computed(move || {
        if !adjustment {
            return None;
        }
        let at = day.get().parse::<Day>().ok()?.0.to_datetime(trade_time);
        let id = trade_id.get();
        let sec = subject.with(|draft| draft.security.clone());
        let before = finance::holdings_snapshot()
            .trades
            .iter()
            .filter(|t| t.security == sec.id && t.id != id && (t.at, &t.id) < (at, &id))
            .cloned()
            .collect::<Vec<_>>();
        holdings::replay(&sec, &before, at.date())
            .ok()
            .map(|(p, _)| p.quantity)
    });
    // Manual quotes carry a day but no time. The owner can distinguish a
    // mark entered for the old shares from an already adjusted close.
    let manual_mark = computed(move || {
        if !adjustment {
            return None;
        }
        let on = day.get().parse::<Day>().ok()?.0;
        let book = finance::holdings_snapshot();
        let q = subject.with(|draft| {
            book.quotes
                .iter()
                .rev()
                .find(|q| q.security == draft.security.id && q.day == on && q.price > 0)
        })?;
        crate::infrastructure::database::with(|db| navi_finance::history::has_manual_price(db, q))?
            .ok()?
            .then_some(q.price)
    });
    let initially_before = creating
        || matches!(
            kind.get_untracked(),
            Kind::Shares {prior_price: Some(p), ..} if Some(p) == manual_mark.get_untracked()
        );
    let before_change = signal(initially_before);
    let panel = signal(EditPanel::Main);
    let date_choice =
        crate::ui::date_picker::DraftPicker::new(day, Some(clock::today()), move || {
            panel.get() == EditPanel::Date
        });
    let error = signal(None::<String>);
    let changed = computed(move || {
        original_qty.with(|v| *v != quantity.get())
            || original_price.with(|v| *v != price.get())
            || original_div.with(|v| *v != dividend.get())
            || original_fee.with(|v| *v != fee.get())
            || original_day.with(|v| *v != day.get())
            || original_cash.with(|v| *v != cash.get())
            || (manual_mark.get().is_some() && before_change.get() != initially_before)
    });
    let discard = guarded(move || changed.get_untracked(), dismiss);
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
            EditPanel::Main if creating => {
                subject.with(|draft| format!("{} · {}", draft.security.name, sec_currency).into())
            }
            EditPanel::Main => copy("Edit trade", "编辑交易").into(),
        },
        move || panel.get() != EditPanel::Main,
        close,
    );
    let body = dynamic(move || {
        let active = panel.get();
        let selected = kind.get();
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
                                .child(text(name).typo(Type::Body).text_color(if selected {
                                    color::accent_ink()
                                } else {
                                    color::ink()
                                }))
                                .child(text(detail).typo(Type::Caption).text_color(color::muted())),
                        )
                        .child(
                            selected
                                .then(|| crate::ui::icon(Icon::Check, 18.0, color::accent_ink())),
                        ),
                    );
                }
                list.into_element()
            }
            EditPanel::Main => {
                let is_dividend = selected == Kind::Dividend;
                let is_opening = selected == Kind::Opening;
                let settle = !is_opening && !adjustment;
                view()
                    .gap_3()
                    .child(if creating && adjustment {
                        let choices = [
                            ShareChange::Split,
                            ShareChange::Consolidation,
                            ShareChange::Bonus,
                        ]
                        .into_iter()
                        .map(Kind::from)
                        .map(|v| Segment::new(v, move || kind_label(v).into()))
                        .collect();
                        pill_segmented(
                            choices,
                            move || kind.get(),
                            move |v| {
                                kind.set(v);
                                error.set(None);
                            },
                        )
                        .into_element()
                    } else if creating {
                        let mut choices = vec![Segment::new(Kind::Buy, || s().buy.into())];
                        if first {
                            choices.push(Segment::new(Kind::Opening, || {
                                kind_label(Kind::Opening).into()
                            }));
                        } else if held {
                            choices.push(Segment::new(Kind::Sell, || s().sell.into()));
                            choices.push(Segment::new(Kind::Dividend, || s().dividend.into()));
                        }
                        if choices.len() == 1 {
                            text(kind_label(selected))
                                .typo(Type::Headline)
                                .into_element()
                        } else {
                            pill_segmented(
                                choices,
                                move || kind.get(),
                                move |next| {
                                    dismiss_keyboard();
                                    kind.set(next);
                                    error.set(None);
                                },
                            )
                            .into_element()
                        }
                    } else {
                        text(format!(
                            "{} · {} · {}",
                            kind_label(selected),
                            subject.with(|t| t.security.name.clone()),
                            sec_currency
                        ))
                        .typo(Type::Subhead)
                        .text_color(color::muted())
                        .into_element()
                    })
                    .child(if adjustment {
                        let subtract = selected.removes_shares();
                        let label = move || {
                            if subtract {
                                copy("Shares removed", "减少份额")
                            } else {
                                copy("Shares added", "增加份额")
                            }
                        };
                        view()
                            .gap_2()
                            .child(decimal(Type::Figure, quantity, label))
                            .child(
                                text(move || {
                                    let Some(before) = share_base.get().filter(|n| *n > 0) else {
                                        return copy(
                                            "No shares held on that date.",
                                            "当日尚未持有。",
                                        )
                                        .to_owned();
                                    };
                                    let n =
                                        holdings::parse_units(&quantity.get()).filter(|v| *v > 0);
                                    let after = n
                                        .and_then(|delta| {
                                            before.checked_add(if subtract {
                                                -delta
                                            } else {
                                                delta
                                            })
                                        })
                                        .filter(|n| *n > 0);
                                    let next = after
                                        .map_or_else(|| "—".to_owned(), holdings::format_units);
                                    format!(
                                        "{} → {next} · {}",
                                        holdings::format_units(before),
                                        copy("Cost unchanged", "总成本不变")
                                    )
                                })
                                .typo(Type::Subhead)
                                .tabular_nums()
                                .text_color(color::muted()),
                            )
                            .into_element()
                    } else if is_dividend {
                        decimal(Type::Figure, dividend, || s().dividend_amount).into_element()
                    } else {
                        let price_label = if is_opening {
                            || s().unit_cost
                        } else if creating {
                            || copy("Unit price", "成交单价")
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
                    .child(settle.then(|| {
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
                                        s().axis_date(d, d.0.year() != clock::today().0.year())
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
                    .child(adjustment.then(|| {
                        dynamic(move || {
                            let Some(price) = manual_mark.get() else {
                                return view().into_element();
                            };
                            let amount = crate::features::finance::ui::currency::unit_price(
                                price,
                                sec_currency,
                            );
                            field(
                                move || {
                                    format!(
                                        "{} {amount}",
                                        copy("Manual price on this date", "当日手动价")
                                    )
                                },
                                pill_segmented(
                                    vec![
                                        Segment::new(true, || {
                                            copy("Before change", "变动前").into()
                                        }),
                                        Segment::new(false, || {
                                            copy("After change", "变动后").into()
                                        }),
                                    ],
                                    move || before_change.get(),
                                    move |before| {
                                        dismiss_keyboard();
                                        before_change.set(before);
                                    },
                                ),
                            )
                            .into_element()
                        })
                    }))
                    .child(settle.then(|| fee_row(fee)))
                    .child((settle && cash.get_untracked().is_none()).then(|| {
                        text(copy(
                            "Create a bank or brokerage cash account in this currency first.",
                            "请先新建同币种的银行或证券资金账户。",
                        ))
                        .typo(Type::Subhead)
                        .text_color(color::caution())
                    }))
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
            move || panel.get() == EditPanel::Main && kind.get() != Kind::Opening && !adjustment,
            move || cash_preview(kind, currency, quantity, price, dividend, fee, cash),
        ))
        .child(
            Btn::primary()
                .label(move || {
                    if panel.get() != EditPanel::Main {
                        s().done.into()
                    } else if adjustment {
                        copy("Save adjustment", "保存变动").into()
                    } else if creating {
                        copy("Save trade", "保存交易").into()
                    } else {
                        s().save_account_changes.into()
                    }
                })
                .disabled(move || {
                    let changed = changed.get();
                    if adjustment {
                        let valid = share_base
                            .get()
                            .zip(holdings::parse_units(&quantity.get()))
                            .is_some_and(|(n, delta)| {
                                n > 0
                                    && delta > 0
                                    && if kind.get().removes_shares() {
                                        n > delta
                                    } else {
                                        n.checked_add(delta).is_some()
                                    }
                            });
                        return panel.get() == EditPanel::Main && (!changed || !valid);
                    }
                    panel.get() == EditPanel::Main
                        && (!changed
                            || (kind.get() != Kind::Opening && cash.get().is_none())
                            || if kind.get() == Kind::Dividend {
                                dividend.get().trim().is_empty()
                            } else {
                                quantity.get().trim().is_empty() || price.get().trim().is_empty()
                            })
                })
                .on_press_silent(move || {
                    if panel.get_untracked() != EditPanel::Main {
                        panel.set(EditPanel::Main);
                        return;
                    }
                    let build = || -> Result<Trade, holdings::Error> {
                        let mut trade_kind = kind.get_untracked();
                        if let Kind::Shares { prior_price, .. } = &mut trade_kind {
                            *prior_price = manual_mark
                                .get_untracked()
                                .filter(|_| before_change.get_untracked());
                        }
                        let chosen_day = day
                            .get_untracked()
                            .parse::<Day>()
                            .map_err(|_| holdings::Error::Invalid)?;
                        let amounts = TradeAmounts::parse(
                            trade_kind,
                            &quantity.get_untracked(),
                            &price.get_untracked(),
                            &dividend.get_untracked(),
                            &fee.get_untracked(),
                        )
                        .map_err(|_| holdings::Error::Invalid)?;
                        Ok(Trade {
                            id: trade_id.get(),
                            security: subject.with(|draft| draft.security.id.clone()),
                            kind: trade_kind,
                            at: chosen_day.0.to_datetime(trade_time),
                            quantity: amounts.quantity,
                            price: amounts.price,
                            amount: amounts.amount,
                            fee: amounts.fee,
                            cash: if trade_kind == Kind::Opening || adjustment {
                                None
                            } else {
                                cash.get_untracked()
                            },
                        })
                    };
                    let result = build().and_then(|updated| {
                        if !creating {
                            return finance::update_trade(&updated);
                        }
                        subject.with(|draft| {
                            if draft.new {
                                finance::add_trade_bound(
                                    Some(&draft.security),
                                    &updated,
                                    draft.binding.as_ref(),
                                )
                            } else {
                                finance::add_trade(None, &updated)
                            }
                        })
                    });
                    crate::ui::haptics::outcome(result.is_ok());
                    match result {
                        Ok(()) => {
                            dismiss_keyboard();
                            dismiss();
                            if subject.with(|draft| draft.search) {
                                crate::shell::nav::pop();
                            }
                            show_toast(
                                if adjustment {
                                    copy("Share adjustment saved", "份额变动已保存")
                                } else if creating {
                                    copy("Trade saved", "交易已保存")
                                } else {
                                    copy("Trade updated", "交易已更新")
                                },
                                None,
                            );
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
        )
        .child((creating && !adjustment).then(|| {
            when(
                move || panel.get() == EditPanel::Main,
                move || {
                    let ask = move || {
                        dismiss();
                        let draft = subject.get();
                        let sec = draft.security;
                        if draft.new {
                            crate::features::assistant::ui::ask(&format!(
                                "{} {} {}",
                                kind_label(kind.get_untracked()),
                                sec.name,
                                sec.currency()
                            ));
                        } else if let Err(reason) = crate::features::assistant::ui::ask_context(
                            format!("{} ", sec.name),
                            crate::features::assistant::studio::Lens::object(
                                "holding", sec.name, sec.id,
                            ),
                        ) {
                            show_toast(reason, None);
                        }
                    };
                    Btn::ghost()
                        .label(|| copy("Record via AI", "用 AI 对话记录").into())
                        .on_press(guarded(move || changed.get_untracked(), ask))
                },
            )
        }));
    task_sheet(
        open,
        close,
        move || {
            if adjustment || panel.get() == EditPanel::Date {
                SheetMode::Compact
            } else {
                SheetMode::Editor
            }
        },
        header,
        crate::ui::feedback::panel_stack(move || u8::from(panel.get() != EditPanel::Main), body),
        action,
    )
    .into_element()
}
