use super::lookup::{self, CatalogMatch, ExistingHolding};
use super::*;
use crate::i18n::catalog::{copy, is_zh};
use crate::pages::rows::PRESS_BLEED;
use crate::ui::{
    Size,
    account_purpose::{label as purpose_label, settlement_accounts},
    field::{field, text_input},
    radius,
    segmented::{Segment, segmented},
    sheet::{initial_focus, retained, task_sheet},
    surface::{HAIRLINE, disclosure},
};
use navi_finance::{
    account::{Account, AccountKind, AccountPurpose},
    currency::Currency,
    holdings::{Quote, Trade},
};
use nsh_core::element::KeyboardType;
use std::sync::atomic::{AtomicU64, Ordering};
static NEXT: AtomicU64 = AtomicU64::new(0);
fn id() -> String {
    format!(
        "{}-{}",
        clock::now_ms(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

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
    value: Signal<String>,
    label: impl Fn() -> &'static str + Copy + 'static,
) -> impl IntoElement {
    field(
        label,
        text_input(value)
            .keyboard_type(KeyboardType::Decimal)
            .label(label)
            .placeholder("0")
            .tabular_nums(),
    )
}
#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Main,
    Date,
    Cash,
    NewCash,
    Security,
}
#[derive(Clone, PartialEq)]
struct Values {
    kind: Kind,
    currency: Currency,
    name: String,
    quantity: String,
    price: String,
    dividend: String,
    fee: String,
    cash: Option<Account>,
    day: String,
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
                .text_color(color::MUTED)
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
                                .text_color(color::MUTED),
                        )
                        .child(
                            text(crate::ui::currency::signed(signed, currency))
                                .min_w(px(0.0))
                                .max_w(relative(1.0))
                                .typo(Type::Headline)
                                .tabular_nums()
                                .text_color(color::INK),
                        ),
                );
                if fee > 0 {
                    row = row.child(
                        text(format!(
                            "{} {}",
                            copy("Includes fee of", "已计入手续费"),
                            crate::ui::currency::format(fee, currency),
                        ))
                        .typo(Type::Caption)
                        .text_color(color::MUTED),
                    );
                }
                row.into_element()
            }
        }
    })
}

fn only_cash_account(currency: Currency) -> Option<Account> {
    match settlement_accounts(currency).as_slice() {
        [only] => Some(only.clone()),
        _ => None,
    }
}

fn new_cash_label(currency: Currency) -> &'static str {
    match currency {
        Currency::CNY => copy("New CNY settlement account", "新建人民币结算账户"),
        Currency::HKD => copy("New HKD settlement account", "新建港元结算账户"),
        Currency::USD => copy("New USD settlement account", "新建美元结算账户"),
    }
}

fn create_cash_account(
    name: &str,
    currency: Currency,
    purpose: AccountPurpose,
) -> Result<Account, &'static str> {
    let account = Account::new_in(AccountKind::Assets, name, currency)
        .ok()
        .filter(Account::is_cash)
        .ok_or_else(|| s().error_account)?;
    finance::create_account_with_purpose(account.clone(), purpose).map_err(|error| {
        log::debug!("holdings: creating cash account: {error}");
        match error {
            navi_finance::repository::Error::AccountExists => s().account_exists,
            _ => s().error_transaction_storage,
        }
    })?;
    Ok(account)
}

pub fn trade_editor(open: Signal<Option<String>>) -> impl IntoElement {
    trade_task(open, || {})
}

pub fn trade_task(
    open: Signal<Option<String>>,
    saved: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    retained(
        move || open.get(),
        move |chosen| {
            untracked(move || {
                let book = finance::holdings();
                let existing = book.securities.iter().find(|s| s.id == chosen).cloned();
                let new = chosen.is_empty();
                if !new && existing.is_none() {
                    return view().into_element();
                }
                let security_id = stored(
                    existing
                        .as_ref()
                        .map(|s| s.id.clone())
                        .unwrap_or_else(|| format!("s{}", id())),
                );
                let trade_id = stored(id());
                let empty_history = new || !book.trades.iter().any(|t| t.security == chosen);
                let kind = signal(if empty_history {
                    Kind::Opening
                } else {
                    Kind::Buy
                });
                let name = signal(
                    existing
                        .as_ref()
                        .map(|s| s.name.clone())
                        .unwrap_or_default(),
                );
                let currency = signal(
                    existing
                        .as_ref()
                        .map(Security::currency)
                        .unwrap_or(Currency::CNY),
                );
                let listing = signal(None::<navi_finance::catalog::Entry>);
                let linked_existing = signal(None::<ExistingHolding>);
                let embedded = crate::ui::sheet::is_task_panel();
                let search = crate::pages::security_picker::Search::new();
                let manual = signal(false);
                let custom_name = signal(false);
                let quantity = signal(String::new());
                let price = signal(String::new());
                let dividend = signal(String::new());
                let fee = signal(String::new());
                let cash = signal(only_cash_account(currency.get_untracked()));
                let new_cash_name = signal(String::new());
                let new_cash_purpose = signal(AccountPurpose::Brokerage);
                let existing_holdings = computed(lookup::current_holdings);
                let set_currency = move |c| {
                    if currency.get_untracked() != c {
                        currency.set(c);
                        cash.set(only_cash_account(c));
                        new_cash_name.set(String::new());
                        new_cash_purpose.set(AccountPurpose::Brokerage);
                    }
                };
                let creating_new = move || new && linked_existing.with(Option::is_none);
                let has_empty_history = move || {
                    linked_existing
                        .with(|h| h.as_ref().map_or(empty_history, |h| !h.state.has_trades()))
                };
                let live_conflict = computed(move || {
                    if !creating_new() {
                        return None;
                    }
                    let current = name.get();
                    existing_holdings
                        .with(|all| lookup::find_name_conflict(&current, all, None).cloned())
                });
                let day = signal(clock::today().to_string());
                let details = signal(false);
                let panel = signal(if new { Panel::Security } else { Panel::Main });
                crate::ui::sheet::reserve_keyboard_when(move || {
                    matches!(panel.get(), Panel::Security | Panel::NewCash)
                });
                let error = signal(None::<String>);
                let attach_existing = move |held: ExistingHolding| {
                    set_currency(held.security.currency());
                    name.set(held.security.name.clone());
                    listing.set(None);
                    manual.set(false);
                    custom_name.set(false);
                    if held.state.has_trades() {
                        if kind.get_untracked() == Kind::Opening {
                            kind.set(Kind::Buy);
                        }
                    } else if matches!(kind.get_untracked(), Kind::Sell | Kind::Dividend) {
                        kind.set(Kind::Opening);
                    }
                    linked_existing.set(Some(held));
                    error.set(None);
                    dismiss_keyboard();
                    panel.set(Panel::Main);
                };
                let open_cash = move || {
                    error.set(None);
                    dismiss_keyboard();
                    panel.set(
                        if settlement_accounts(currency.get_untracked()).is_empty() {
                            Panel::NewCash
                        } else {
                            Panel::Cash
                        },
                    );
                };
                let values = move || Values {
                    kind: kind.get_untracked(),
                    currency: currency.get_untracked(),
                    name: name.get_untracked(),
                    quantity: quantity.get_untracked(),
                    price: price.get_untracked(),
                    dividend: dividend.get_untracked(),
                    fee: fee.get_untracked(),
                    cash: cash.get_untracked(),
                    day: day.get_untracked(),
                };
                let initial = stored(values());
                let dirty = move || {
                    initial.with(|v| v != &values())
                        || !new_cash_name.get_untracked().is_empty()
                        || new_cash_purpose.get_untracked() != AccountPurpose::Brokerage
                };
                let discard = guarded(dirty, move || open.set(None));
                let visit_asking = signal(false);
                let open_holding = move |target_id: String| {
                    dismiss_keyboard();
                    let go = move || {
                        saved();
                        open.set(None);
                        nav::push(Route::Holding(target_id.clone()));
                    };
                    if !dirty() {
                        go();
                    } else {
                        crate::ui::feedback::confirm_discard(visit_asking, go);
                    }
                };
                // Swipe or backdrop leaves the whole task, not just this panel.
                crate::ui::sheet::task_dismiss(guarded(dirty, move || {
                    saved();
                    open.set(None);
                }));
                let close = move || {
                    if panel.get_untracked() == Panel::Security
                        && name.get_untracked().is_empty()
                        && quantity.get_untracked().is_empty()
                        && price.get_untracked().is_empty()
                        && !manual.get_untracked()
                        && linked_existing.with_untracked(Option::is_none)
                    {
                        discard();
                    } else if panel.get_untracked() != Panel::Main {
                        let back = if panel.get_untracked() == Panel::NewCash
                            && !settlement_accounts(currency.get_untracked()).is_empty()
                        {
                            Panel::Cash
                        } else {
                            Panel::Main
                        };
                        error.set(None);
                        panel.set(back);
                        dismiss_keyboard();
                    } else {
                        discard();
                    }
                };
                let heading = view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(move || match panel.get() {
                            Panel::Cash => s().cash_account,
                            Panel::NewCash => new_cash_label(currency.get()),
                            _ if creating_new() => s().add_holding,
                            _ => s().record_trade,
                        })
                        .typo(Type::Title)
                        .text_color(color::INK)
                        .flex_1(),
                    )
                    .child(
                        Btn::ghost()
                            .label(move || {
                                if panel.get() != Panel::Main || embedded {
                                    s().back.into()
                                } else {
                                    s().cancel.into()
                                }
                            })
                            .on_press(close),
                    );
                let header = view().gap_3().child(heading).child(when(
                    move || panel.get() == Panel::Security,
                    move || search.input(),
                ));
                let body = dynamic(move || {
                    let current_panel = panel.get();
                    let current_kind = kind.get();
                    let current_currency = currency.get();
                    let current_existing = linked_existing.get();
                    let current_empty_history = has_empty_history();
                    untracked(move || {
                        if current_panel == Panel::Security {
                            let local = computed(move || {
                                let q = search.query.get();
                                existing_holdings.with(|all| lookup::matching_holdings(all, &q))
                            });
                            let catalog_results = search.results_annotated(
                                move || !local.with(Vec::is_empty),
                                move |entry| {
                                    existing_holdings.with(|all| {
                                        all.iter()
                                            .find(|h| h.matches_entry(entry))
                                            .map(|h| lookup::status_pill(h.state))
                                    })
                                },
                                move |entry| {
                                    let book = finance::holdings_snapshot();
                                    let matched = existing_holdings.with_untracked(|all| {
                                        lookup::match_catalog_entry(&entry, all, &book.securities)
                                    });
                                    match matched {
                                        CatalogMatch::Existing(held) => attach_existing(held),
                                        CatalogMatch::NameCollision { suggested_name, .. } => {
                                            linked_existing.set(None);
                                            if let Some(c) = Currency::parse(&entry.currency) {
                                                set_currency(c);
                                            }
                                            name.set(suggested_name);
                                            listing.set(Some(entry));
                                            manual.set(false);
                                            custom_name.set(true);
                                            if matches!(
                                                kind.get_untracked(),
                                                Kind::Sell | Kind::Dividend
                                            ) {
                                                kind.set(Kind::Opening);
                                            }
                                            error.set(None);
                                            dismiss_keyboard();
                                            panel.set(Panel::Main);
                                        }
                                        CatalogMatch::Fresh(suggested_name) => {
                                            linked_existing.set(None);
                                            if let Some(c) = Currency::parse(&entry.currency) {
                                                set_currency(c);
                                            }
                                            name.set(suggested_name);
                                            listing.set(Some(entry));
                                            manual.set(false);
                                            custom_name.set(false);
                                            if matches!(
                                                kind.get_untracked(),
                                                Kind::Sell | Kind::Dividend
                                            ) {
                                                kind.set(Kind::Opening);
                                            }
                                            error.set(None);
                                            dismiss_keyboard();
                                            panel.set(Panel::Main);
                                        }
                                    }
                                },
                            );
                            return view()
                                .child(dynamic(move || {
                                    let query_empty = search.query.get().trim().is_empty();
                                    lookup::existing_holding_rows(
                                        local.get(),
                                        query_empty,
                                        move |item| open_holding(item.security.id),
                                    )
                                }))
                                .child(catalog_results)
                                .into_element();
                        }
                        if current_panel == Panel::Date {
                            return super::super::finance::date_picker(day, move || {
                                panel.set(Panel::Main)
                            })
                            .into_element();
                        }
                        if current_panel == Panel::Cash {
                            return view()
                                .children(settlement_accounts(current_currency).into_iter().map(
                                    move |a| {
                                        let selected = cash.get_untracked().as_ref() == Some(&a);
                                        crate::pages::finance::account_option(
                                            a,
                                            selected,
                                            move |a| {
                                                cash.set(Some(a.clone()));
                                                panel.set(Panel::Main);
                                            },
                                        )
                                    },
                                ))
                                .into_element();
                        }
                        if current_panel == Panel::NewCash {
                            return view()
                                .gap_2()
                                .child(field(
                                    || s().account_name,
                                    text_input(new_cash_name)
                                        .label(|| s().account_name)
                                        .on_change(move |value: &str| {
                                            new_cash_name.set(value.to_owned());
                                            error.set(None);
                                        })
                                        .element_ref(&initial_focus()),
                                ))
                                .child(field(
                                    || s().account_type,
                                    segmented(
                                        [AccountPurpose::Brokerage, AccountPurpose::Bank]
                                            .into_iter()
                                            .map(|purpose| {
                                                Segment::new(purpose, move || {
                                                    purpose_label(purpose).into()
                                                })
                                            })
                                            .collect(),
                                        move || new_cash_purpose.get(),
                                        move |purpose| new_cash_purpose.set(purpose),
                                    ),
                                ))
                                .child(note(move || error.get().map(Into::into), || true))
                                .into_element();
                        }
                        let options = if current_empty_history {
                            vec![
                                Segment::new(Kind::Opening, || s().opening_holding.into()),
                                Segment::new(Kind::Buy, || s().buy.into()),
                            ]
                        } else {
                            vec![
                                Segment::new(Kind::Buy, || s().buy.into()),
                                Segment::new(Kind::Sell, || s().sell.into()),
                                Segment::new(Kind::Dividend, || s().dividend.into()),
                            ]
                        };
                        view()
                            .gap_3()
                            .child(segmented(
                                options,
                                move || kind.get(),
                                move |v| {
                                    kind.set(v);
                                    error.set(None);
                                },
                            ))
                            .child(if let Some(held) = current_existing {
                                let title = held.security.name.clone();
                                let detail = held.binding.as_ref().map_or_else(
                                    || held.subtitle(clock::today().0),
                                    |b| {
                                        format!(
                                            "{} · {} · {}",
                                            crate::i18n::catalog::market(&b.market),
                                            b.symbol,
                                            b.currency,
                                        )
                                    },
                                );
                                let open_id = held.security.id;
                                view()
                                    .bg(color::SURFACE_2)
                                    .rounded(px(radius::WELL))
                                    .border_curve(BorderCurve::Continuous)
                                    .border(px(HAIRLINE))
                                    .border_color(color::LINE)
                                    .px(px(14.0))
                                    .py_3()
                                    .gap_2()
                                    .child(
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                view()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .gap(px(2.0))
                                                    .child(
                                                        text(title)
                                                            .typo(Type::Headline)
                                                            .text_color(color::INK),
                                                    )
                                                    .child(
                                                        text(detail)
                                                            .typo(Type::Caption)
                                                            .tabular_nums()
                                                            .text_color(color::MUTED),
                                                    ),
                                            )
                                            .child(lookup::status_pill(held.state)),
                                    )
                                    .child(hairline(0.0))
                                    .child(
                                        view()
                                            .flex_row()
                                            .flex_wrap()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .child(
                                                text(copy(
                                                    "Recording into this existing holding",
                                                    "将直接记入该已有持仓",
                                                ))
                                                .typo(Type::Caption)
                                                .text_color(color::MUTED),
                                            )
                                            .child(
                                                view()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_1()
                                                    .child(
                                                        Btn::ghost()
                                                            .size(Size::Small)
                                                            .label(|| copy("View", "查看").into())
                                                            .on_press(move || {
                                                                open_holding(open_id.clone())
                                                            }),
                                                    )
                                                    .child(
                                                        Btn::ghost()
                                                            .size(Size::Small)
                                                            .label(|| copy("Change", "更换").into())
                                                            .on_press(move || {
                                                                dismiss_keyboard();
                                                                panel.set(Panel::Security);
                                                            })
                                                            .accessibility_label(|| {
                                                                Some(
                                                                    crate::i18n::catalog::choose()
                                                                        .into(),
                                                                )
                                                            }),
                                                    ),
                                            ),
                                    )
                                    .into_element()
                            } else if new {
                                view()
                                    .gap_3()
                                    .child(dynamic(move || {
                                        let picked = listing.get();
                                        untracked(move || {
                                            if let Some(entry) = picked {
                                                let meta = format!(
                                                    "{} · {} · {}",
                                                    crate::i18n::catalog::market(&entry.market),
                                                    entry.symbol,
                                                    entry.currency,
                                                );
                                                view()
                                                    .bg(color::SURFACE_2)
                                                    .rounded(px(radius::WELL))
                                                    .border_curve(BorderCurve::Continuous)
                                                    .border(px(HAIRLINE))
                                                    .border_color(color::LINE)
                                                    .flex_row()
                                                    .items_center()
                                                    .pr_1()
                                                    .child(
                                                        row_button(move || {
                                                            dismiss_keyboard();
                                                            panel.set(Panel::Security);
                                                        })
                                                        .accessibility_label(|| {
                                                            Some(
                                                                crate::i18n::catalog::choose()
                                                                    .into(),
                                                            )
                                                        })
                                                        .flex_1()
                                                        .min_w(px(0.0))
                                                        .min_h(px(56.0))
                                                        .px(px(14.0))
                                                        .py(px(10.0))
                                                        .rounded(px(radius::WELL))
                                                        .child(
                                                            view()
                                                                .flex_1()
                                                                .min_w(px(0.0))
                                                                .gap(px(2.0))
                                                                .child(
                                                                    text(move || {
                                                                        if name.get().is_empty() {
                                                                            s().security_name
                                                                                .to_owned()
                                                                        } else {
                                                                            name.get()
                                                                        }
                                                                    })
                                                                    .typo(Type::Headline)
                                                                    .text_color(color::INK),
                                                                )
                                                                .child(
                                                                    text(meta)
                                                                        .typo(Type::Caption)
                                                                        .tabular_nums()
                                                                        .text_color(color::MUTED),
                                                                ),
                                                        )
                                                        .child(crate::ui::icon(
                                                            Icon::ChevronRight,
                                                            15.0,
                                                            color::FAINT,
                                                        )),
                                                    )
                                                    .child(
                                                        IconBtn::new(Icon::Pencil, || {
                                                            copy(
                                                                "Customize holding name",
                                                                "自定义持仓名称",
                                                            )
                                                            .into()
                                                        })
                                                        .variant(Variant::Ghost)
                                                        .on_press(move || {
                                                            custom_name.update(|v| *v = !*v)
                                                        }),
                                                    )
                                                    .into_element()
                                            } else {
                                                row_button(move || {
                                                    dismiss_keyboard();
                                                    panel.set(Panel::Security);
                                                })
                                                .accessibility_label(|| {
                                                    Some(crate::i18n::catalog::choose().into())
                                                })
                                                .mx(px(-PRESS_BLEED))
                                                .px(px(PRESS_BLEED))
                                                .rounded(px(radius::FIELD))
                                                .min_h(px(56.0))
                                                .py_2()
                                                .child(
                                                    view()
                                                        .flex_1()
                                                        .min_w(px(0.0))
                                                        .gap(px(2.0))
                                                        .child(
                                                            text(move || {
                                                                if name.get().is_empty() {
                                                                    s().security_name.to_owned()
                                                                } else {
                                                                    name.get()
                                                                }
                                                            })
                                                            .typo(Type::Headline)
                                                            .text_color(color::INK),
                                                        )
                                                        .child(
                                                            text(|| {
                                                                crate::i18n::catalog::search()
                                                                    .to_owned()
                                                            })
                                                            .typo(Type::Caption)
                                                            .text_color(color::MUTED),
                                                        ),
                                                )
                                                .child(crate::ui::icon(
                                                    Icon::ChevronRight,
                                                    15.0,
                                                    color::FAINT,
                                                ))
                                                .into_element()
                                            }
                                        })
                                    }))
                                    .child(when(
                                        move || manual.get() || custom_name.get(),
                                        move || {
                                            view()
                                                .gap_3()
                                                .child(field(
                                                    || s().security_name,
                                                    text_input(name)
                                                        .label(|| s().security_name)
                                                        .placeholder(|| s().security_hint)
                                                        .on_change(move |v: &str| {
                                                            name.set(v.to_owned());
                                                            error.set(None);
                                                        }),
                                                ))
                                                .child(when(
                                                    move || manual.get(),
                                                    move || {
                                                        segmented(
                                                            [
                                                                Currency::CNY,
                                                                Currency::HKD,
                                                                Currency::USD,
                                                            ]
                                                            .into_iter()
                                                            .map(|c| {
                                                                Segment::new(c, move || {
                                                                    c.to_string().into()
                                                                })
                                                            })
                                                            .collect(),
                                                            move || currency.get(),
                                                            move |c| {
                                                                set_currency(c);
                                                                listing.set(None);
                                                            },
                                                        )
                                                    },
                                                ))
                                        },
                                    ))
                                    .child(dynamic(move || {
                                        live_conflict.get().map(|conflict| {
                                            lookup::conflict_callout(
                                                conflict,
                                                attach_existing,
                                                open_holding,
                                            )
                                        })
                                    }))
                                    .child(when(
                                        move || !manual.get() && listing.get().is_none(),
                                        move || {
                                            Btn::ghost()
                                                .size(Size::Small)
                                                .label(|| crate::i18n::catalog::manual().into())
                                                .on_press(move || {
                                                    manual.set(true);
                                                    custom_name.set(false);
                                                    listing.set(None);
                                                })
                                        },
                                    ))
                                    .into_element()
                            } else {
                                text(move || format!("{} · {}", name.get(), current_currency))
                                    .typo(Type::Headline)
                                    .text_color(color::INK)
                                    .into_element()
                            })
                            .child(if current_kind == Kind::Dividend {
                                decimal(dividend, || s().dividend_amount).into_element()
                            } else {
                                view()
                                    .flex_row()
                                    .gap_3()
                                    .style_when(|| font_scale() > 1.2, |s| s.flex_col())
                                    .child(
                                        view()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .child(decimal(quantity, || s().quantity)),
                                    )
                                    .child(view().flex_1().min_w(px(0.0)).child(decimal(
                                        price,
                                        move || {
                                            if current_kind == Kind::Opening {
                                                s().unit_cost
                                            } else {
                                                s().trade_price
                                            }
                                        },
                                    )))
                                    .into_element()
                            })
                            .child((current_kind != Kind::Opening).then(|| {
                                row_button(open_cash)
                                    .accessibility_label(|| Some(s().cash_account.into()))
                                    .mx(px(-PRESS_BLEED))
                                    .px(px(PRESS_BLEED))
                                    .rounded(px(radius::FIELD))
                                    .min_h(px(48.0))
                                    .child(
                                        text(|| s().cash_account)
                                            .typo(Type::Body)
                                            .text_color(color::MUTED)
                                            .flex_1(),
                                    )
                                    .child(
                                        text(move || {
                                            cash.get()
                                                .map(|a| a.name().to_owned())
                                                .unwrap_or_else(|| s().choose_account.into())
                                        })
                                        .typo(Type::Body)
                                        .text_color(color::INK),
                                    )
                                    .child(crate::ui::icon(Icon::ChevronRight, 15.0, color::FAINT))
                            }))
                            .child((current_kind == Kind::Opening).then(|| {
                                text(s().opening_hint)
                                    .typo(Type::Subhead)
                                    .text_color(color::MUTED)
                            }))
                            .child(
                                nsh_base::collapsible()
                                    .open(details)
                                    .gap_3()
                                    .child(disclosure(details, || s().trade_details.into()))
                                    .content(dynamic(move || {
                                        view()
                                            .gap_3()
                                            .child(
                                                (current_kind != Kind::Opening)
                                                    .then(|| decimal(fee, || s().fee)),
                                            )
                                            .child(
                                                row_button(move || {
                                                    dismiss_keyboard();
                                                    panel.set(Panel::Date);
                                                })
                                                .accessibility_label(|| {
                                                    Some(s().transaction_date.into())
                                                })
                                                .mx(px(-PRESS_BLEED))
                                                .px(px(PRESS_BLEED))
                                                .rounded(px(radius::FIELD))
                                                .min_h(px(48.0))
                                                .child(
                                                    text(|| s().transaction_date)
                                                        .typo(Type::Body)
                                                        .text_color(color::MUTED)
                                                        .flex_1(),
                                                )
                                                .child(
                                                    text(move || {
                                                        day.get()
                                                            .parse::<Day>()
                                                            .map(|d| s().short_date(d))
                                                            .unwrap_or_default()
                                                    })
                                                    .typo(Type::Body)
                                                    .text_color(color::INK),
                                                )
                                                .child(crate::ui::icon(
                                                    Icon::ChevronRight,
                                                    15.0,
                                                    color::FAINT,
                                                )),
                                            )
                                    })),
                            )
                            .into_element()
                    })
                });
                let trade_action = move || {
                    view()
                        .gap_2()
                        .child(note(move || error.get().map(Into::into), || true))
                        .child(when(
                            move || panel.get() == Panel::Main && kind.get() != Kind::Opening,
                            move || {
                                cash_preview(kind, currency, quantity, price, dividend, fee, cash)
                            },
                        ))
                        .child(
                            Btn::primary()
                                .label(move || {
                                    if panel.get() != Panel::Main {
                                        s().done.into()
                                    } else if creating_new() {
                                        s().save_holding.into()
                                    } else {
                                        s().save_trade.into()
                                    }
                                })
                                .disabled(move || {
                                    panel.get() == Panel::Main
                                        && (name.get().trim().is_empty()
                                            || (creating_new()
                                                && live_conflict.with(Option::is_some))
                                            || if kind.get() == Kind::Dividend {
                                                dividend.get().trim().is_empty()
                                            } else {
                                                quantity.get().trim().is_empty()
                                                    || price.get().trim().is_empty()
                                            })
                                })
                                .on_press(move || {
                                    if panel.get_untracked() != Panel::Main {
                                        panel.set(Panel::Main);
                                        return;
                                    }
                                    let form = values();
                                    let existing_target = linked_existing.get_untracked();
                                    let build =
                                        || -> Result<(Security, Trade, bool), holdings::Error> {
                                            let (security, insert_new) = match &existing_target {
                                                Some(held) => (held.security.clone(), false),
                                                None => (
                                                    Security::new_in(
                                                        &security_id.with(|v| v.clone()),
                                                        &form.name,
                                                        form.currency,
                                                    )?,
                                                    new,
                                                ),
                                            };
                                            let day = form
                                                .day
                                                .parse::<Day>()
                                                .map_err(|_| holdings::Error::Invalid)?;
                                            let v = TradeAmounts::parse(
                                                form.kind,
                                                &form.quantity,
                                                &form.price,
                                                &form.dividend,
                                                &form.fee,
                                            )
                                            .map_err(|_| holdings::Error::Invalid)?;
                                            Ok((
                                                security.clone(),
                                                Trade {
                                                    id: trade_id.with(|v| v.clone()),
                                                    security: security.id,
                                                    at: day.0.to_datetime(
                                                        clock::zoned(clock::now_ms())
                                                            .datetime()
                                                            .time(),
                                                    ),
                                                    kind: form.kind,
                                                    quantity: v.quantity,
                                                    price: v.price,
                                                    amount: v.amount,
                                                    fee: v.fee,
                                                    cash: if form.kind == Kind::Opening {
                                                        None
                                                    } else {
                                                        form.cash.clone()
                                                    },
                                                },
                                                insert_new,
                                            ))
                                        };
                                    match build().and_then(|(sec, t, insert_new)| {
                                        let binding = insert_new
                                            .then(|| {
                                                listing.get_untracked().map(|e| e.binding(&sec.id))
                                            })
                                            .flatten();
                                        finance::add_trade_bound(
                                            insert_new.then_some(&sec),
                                            &t,
                                            binding.as_ref(),
                                        )?;
                                        Ok(sec)
                                    }) {
                                        Ok(sec) => {
                                            dismiss_keyboard();
                                            // Close the host first so the menu is
                                            // never swapped in during the exit.
                                            saved();
                                            open.set(None);
                                            show_toast(s().trade_saved, None);
                                            if new {
                                                nav::push(Route::Holding(sec.id));
                                            }
                                        }
                                        Err(holdings::Error::Cash) => open_cash(),
                                        Err(cause) => {
                                            log::error!("holdings: save failed: {cause}");
                                            error.set(Some(failure(&cause).into()));
                                        }
                                    }
                                }),
                        )
                };
                let action = dynamic(move || match panel.get() {
                    Panel::Security => crate::pages::security_picker::search_actions(move || {
                        linked_existing.set(None);
                        manual.set(true);
                        custom_name.set(false);
                        listing.set(None);
                        dismiss_keyboard();
                        panel.set(Panel::Main);
                    })
                    .into_element(),
                    Panel::Cash => Btn::secondary()
                        .icon(Icon::Plus)
                        .label(move || new_cash_label(currency.get()).into())
                        .on_press(move || panel.set(Panel::NewCash))
                        .into_element(),
                    Panel::NewCash => Btn::primary()
                        .label(|| s().create_account.into())
                        .disabled(move || new_cash_name.get().trim().is_empty())
                        .on_press(move || {
                            match create_cash_account(
                                &new_cash_name.get_untracked(),
                                currency.get_untracked(),
                                new_cash_purpose.get_untracked(),
                            ) {
                                Ok(account) => {
                                    cash.set(Some(account));
                                    new_cash_name.set(String::new());
                                    new_cash_purpose.set(AccountPurpose::Brokerage);
                                    error.set(None);
                                    dismiss_keyboard();
                                    panel.set(Panel::Main);
                                }
                                Err(message) => error.set(Some(message.to_owned())),
                            }
                        })
                        .into_element(),
                    Panel::Main | Panel::Date => trade_action().into_element(),
                });
                task_sheet(move || open.get().is_some(), close, header, body, action).into_element()
            })
        },
    )
}

pub fn price_editor(
    open: Signal<bool>,
    security: impl Fn() -> Option<Security> + Copy + 'static,
) -> impl IntoElement {
    retained(
        move || open.get().then_some(()),
        move |_| {
            untracked(move || {
                let Some(sec) = security() else {
                    return view().into_element();
                };
                let value = signal(String::new());
                let focus = initial_focus();
                let day = signal(clock::today().to_string());
                let calendar = signal(false);
                let error = signal(None::<String>);
                let discard = guarded(
                    move || !value.get_untracked().is_empty(),
                    move || open.set(false),
                );
                let close = move || {
                    if calendar.get_untracked() {
                        calendar.set(false);
                    } else {
                        discard();
                    }
                };
                let header = view()
                    .flex_row()
                    .items_center()
                    .child(
                        text(|| s().update_price)
                            .typo(Type::Title)
                            .text_color(color::INK)
                            .flex_1(),
                    )
                    .child(
                        Btn::ghost()
                            .label(move || {
                                if calendar.get() {
                                    s().back.into()
                                } else {
                                    s().cancel.into()
                                }
                            })
                            .on_press(close),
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
                            return super::super::finance::date_picker(day, move || {
                                calendar.set(false)
                            })
                            .into_element();
                        }
                        view()
                            .gap_4()
                            .child(
                                text(title.with(|v| v.clone()))
                                    .typo(Type::Headline)
                                    .text_color(color::INK),
                            )
                            .child(field(
                                || s().holding_price,
                                text_input(value)
                                    .element_ref(&focus)
                                    .keyboard_type(KeyboardType::Decimal)
                                    .label(|| s().holding_price)
                                    .placeholder("0")
                                    .tabular_nums(),
                            ))
                            .child(
                                row_button(move || {
                                    dismiss_keyboard();
                                    calendar.set(true);
                                })
                                .accessibility_label(|| Some(s().price_date.into()))
                                .mx(px(-crate::pages::rows::PRESS_BLEED))
                                .px(px(crate::pages::rows::PRESS_BLEED))
                                .rounded(px(crate::ui::radius::FIELD))
                                .child(
                                    text(|| s().price_date)
                                        .typo(Type::Body)
                                        .text_color(color::MUTED)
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
                                    .text_color(color::INK),
                                )
                                .child(crate::ui::icon(
                                    Icon::ChevronRight,
                                    15.0,
                                    color::FAINT,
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
                                let price_str = crate::ui::currency::unit_price(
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
                                                        .text_color(color::MUTED),
                                                    )
                                                    .child(
                                                        text(format!("{date_str} · {price_str}"))
                                                            .typo(Type::Subhead)
                                                            .tabular_nums()
                                                            .text_color(color::BODY),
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
                    .child(note(move || error.get().map(Into::into), || true))
                    .child(
                        Btn::primary()
                            .label(move || {
                                if calendar.get() {
                                    s().done.into()
                                } else {
                                    s().update_price.into()
                                }
                            })
                            .on_press(move || {
                                if calendar.get_untracked() {
                                    calendar.set(false);
                                    return;
                                }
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
                                match proposal().and_then(|q| finance::set_quote(&q)) {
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
                            }),
                    );
                task_sheet(move || open.get(), close, header, body, action).into_element()
            })
        },
    )
}

/// Compact sheet to rename a holding or unlink its catalog code while keeping
/// its trades, cost basis, currency and manual prices intact.
pub fn holding_editor(
    open: Signal<bool>,
    security: impl Fn() -> Option<Security> + Copy + 'static,
) -> impl IntoElement {
    retained(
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
                let binding = computed(move || {
                    sec_id.with(|id| catalog::bindings().into_iter().find(|b| b.security == *id))
                });
                let existing_holdings = computed(lookup::current_holdings);
                let rename_conflict = computed(move || {
                    let current = name.get();
                    sec_id.with(|id| {
                        existing_holdings.with(|all| {
                            lookup::find_name_conflict(&current, all, Some(id)).cloned()
                        })
                    })
                });
                let header = view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(|| copy("Edit holding", "编辑持仓"))
                            .typo(Type::Title)
                            .text_color(color::INK)
                            .flex_1(),
                    )
                    .child(Btn::ghost().label(|| s().cancel.into()).on_press(close));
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
                                .bg(color::CAUTION_SOFT)
                                .rounded(px(radius::WELL))
                                .border_curve(BorderCurve::Continuous)
                                .px(px(14.0))
                                .py(px(10.0))
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(crate::ui::icon(Icon::Alert, 16.0, color::CAUTION))
                                .child(
                                    text(message)
                                        .typo(Type::Caption)
                                        .text_color(color::BODY)
                                        .flex_1(),
                                )
                        })
                    }))
                    .child(
                        text(format!("{} · {}", s().currency_label, sec_currency.code()))
                            .typo(Type::Caption)
                            .text_color(color::MUTED),
                    )
                    .child(dynamic(move || {
                        let Some(b) = binding.get() else {
                            return view().into_element();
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
                                text(summary)
                                    .typo(Type::Caption)
                                    .text_color(color::MUTED),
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
                                            match sec_id.with(|id| catalog::unbind(id)) {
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
                            .on_press(move || {
                                let trimmed = name.get_untracked();
                                match sec_id.with(|id| finance::rename_security(id, &trimmed)) {
                                    Ok(()) => {
                                        dismiss_keyboard();
                                        open.set(false);
                                        show_toast(copy("Holding updated", "持仓已更新"), None);
                                    }
                                    Err(cause) => {
                                        log::error!("holdings: rename failed: {cause}");
                                        error.set(Some(failure(&cause).into()));
                                    }
                                }
                            }),
                    );
                crate::ui::sheet::fitted_task_sheet(move || open.get(), close, header, body, action)
                    .into_element()
            })
        },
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
    retained(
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
                let header = view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(move || match panel.get() {
                            EditPanel::Date => s().transaction_date,
                            EditPanel::Cash => s().cash_account,
                            EditPanel::Main => copy("Edit trade", "编辑交易"),
                        })
                        .typo(Type::Title)
                        .text_color(color::INK)
                        .flex_1(),
                    )
                    .child(
                        Btn::ghost()
                            .label(move || {
                                if panel.get() != EditPanel::Main {
                                    s().back.into()
                                } else {
                                    s().cancel.into()
                                }
                            })
                            .on_press(close),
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
                        EditPanel::Date => super::super::finance::date_picker(day, move || {
                            panel.set(EditPanel::Main);
                        })
                        .into_element(),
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
                                    .text_color(color::MUTED)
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
                                    .mx(px(-crate::pages::rows::PRESS_BLEED))
                                    .px(px(crate::pages::rows::PRESS_BLEED))
                                    .rounded(px(crate::ui::radius::FIELD))
                                    .min_h(px(52.0))
                                    .child(
                                        view()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .gap(px(2.0))
                                            .child(text(name).typo(Type::Body).text_color(
                                                if selected {
                                                    color::ACCENT_INK
                                                } else {
                                                    color::INK
                                                },
                                            ))
                                            .child(
                                                text(detail)
                                                    .typo(Type::Caption)
                                                    .text_color(color::MUTED),
                                            ),
                                    )
                                    .child(selected.then(
                                        || crate::ui::icon(Icon::Check, 18.0, color::ACCENT_INK),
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
                                        .text_color(color::MUTED),
                                )
                                .child(if is_dividend {
                                    decimal(dividend, || s().dividend_amount).into_element()
                                } else {
                                    let price_label = if is_opening {
                                        || s().unit_cost
                                    } else {
                                        || s().trade_price
                                    };
                                    view()
                                        .flex_row()
                                        .gap_3()
                                        .style_when(|| font_scale() > 1.2, |s| s.flex_col())
                                        .child(
                                            view()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .child(decimal(quantity, || s().quantity)),
                                        )
                                        .child(
                                            view()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .child(decimal(price, price_label)),
                                        )
                                        .into_element()
                                })
                                .child((!is_opening).then(|| {
                                    row_button(move || {
                                        dismiss_keyboard();
                                        panel.set(EditPanel::Cash);
                                    })
                                    .accessibility_label(|| Some(s().cash_account.into()))
                                    .mx(px(-crate::pages::rows::PRESS_BLEED))
                                    .px(px(crate::pages::rows::PRESS_BLEED))
                                    .rounded(px(crate::ui::radius::FIELD))
                                    .min_h(px(48.0))
                                    .child(
                                        text(|| s().cash_account)
                                            .typo(Type::Body)
                                            .text_color(color::MUTED)
                                            .flex_1(),
                                    )
                                    .child(
                                        text(move || {
                                            cash.get()
                                                .map(|a| a.name().to_owned())
                                                .unwrap_or_else(|| s().choose_account.to_owned())
                                        })
                                        .typo(Type::Body)
                                        .text_color(color::INK),
                                    )
                                    .child(crate::ui::icon(Icon::ChevronRight, 15.0, color::FAINT))
                                }))
                                .child(
                                    row_button(move || {
                                        dismiss_keyboard();
                                        panel.set(EditPanel::Date);
                                    })
                                    .accessibility_label(|| Some(s().transaction_date.into()))
                                    .mx(px(-crate::pages::rows::PRESS_BLEED))
                                    .px(px(crate::pages::rows::PRESS_BLEED))
                                    .rounded(px(crate::ui::radius::FIELD))
                                    .min_h(px(48.0))
                                    .child(
                                        text(|| s().transaction_date)
                                            .typo(Type::Body)
                                            .text_color(color::MUTED)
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
                                        .text_color(color::INK),
                                    )
                                    .child(crate::ui::icon(Icon::ChevronRight, 15.0, color::FAINT)),
                                )
                                .child((!is_opening).then(|| decimal(fee, || s().fee)))
                                .into_element()
                        }
                    })
                });
                let action = view()
                    .gap_2()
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
                            .on_press(move || {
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
                                match build().and_then(|updated| finance::update_trade(&updated)) {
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
                            }),
                    );
                task_sheet(move || open.get().is_some(), close, header, body, action).into_element()
            })
        },
    )
}
