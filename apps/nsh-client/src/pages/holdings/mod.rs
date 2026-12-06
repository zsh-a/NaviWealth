//! A compact portfolio inside Assets: one list, one detail, short editors.
mod editor;
mod list;
mod lookup;
mod receipt;
use crate::{
    data::{catalog, clock, finance, history},
    domain::meal::Day,
    i18n::s,
    nav::{self, Route},
    ui::{
        Btn, Icon, IconBtn, Type, Typo, Variant, color,
        field::note,
        surface::{hairline, row_button},
        toast::{show_toast, toast_view},
        trend::{self, ChartDates, Unit, Window},
    },
};
pub(in crate::pages) use editor::trade_edit_editor;
pub use editor::trade_editor;
pub(crate) use list::closed_holdings;
pub use list::{closed_page, section};
use navi_finance::{
    currency::Currency,
    holdings::{self, Kind, Security},
    money,
};
use nsh_base::{alert_dialog, nav_page};
use nsh_core::{element::NavPage, prelude::*};
pub(super) use receipt::trade_receipt;

/// Identify the observation used for this holding's value.
fn quote_caption(
    q: &holdings::Quote,
    source: Option<crate::data::market::PriceSource>,
    earlier: bool,
    show_observed_time: bool,
) -> String {
    use crate::{data::market::PriceSource, i18n::market::source_label};
    let today = clock::today().0;
    let mut date = s().axis_date(Day(q.day), q.day.year() != today.year());
    let source = match source {
        Some(PriceSource::Manual) => source_label("manual"),
        Some(PriceSource::Close(ref provider)) => source_label(provider),
        Some(PriceSource::Sampled {
            observed_at,
            previous_close,
        }) => {
            if show_observed_time {
                date = clock::zoned(observed_at.as_millisecond())
                    .strftime("%Y-%m-%d %H:%M %Z")
                    .to_string();
                if earlier {
                    date.push_str(" · ");
                    date.push_str(crate::i18n::catalog::stale());
                }
            }
            if previous_close {
                crate::i18n::catalog::previous_close()
            } else {
                source_label("tencent")
            }
        }
        None => source_label(""),
    };
    format!("{source} · {date}")
}

pub(super) fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Opening => s().opening_holding,
        Kind::Buy => s().buy,
        Kind::Sell => s().sell,
        Kind::Dividend => s().dividend,
    }
}
pub(super) fn failure(error: &holdings::Error) -> &'static str {
    match error {
        holdings::Error::Oversell => s().holding_oversell,
        holdings::Error::Cash => s().holding_cash_error,
        holdings::Error::Duplicate => s().holding_duplicate,
        holdings::Error::Invalid | holdings::Error::Overflow => s().holding_error,
        _ => s().error_transaction_storage,
    }
}
pub(super) fn pair(
    label: impl IntoReactive<SharedString>,
    value: impl IntoReactive<SharedString>,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_baseline()
        .gap_3()
        .child(
            text(label)
                .typo(Type::Body)
                .text_color(color::MUTED)
                .flex_1(),
        )
        .child(
            text(value)
                .typo(Type::Headline)
                .tabular_nums()
                .text_color(color::INK),
        )
}

fn watch_price_window(id: Stored<String>, window: Signal<Window>) {
    let request = computed(move || {
        let day = clock::today().0;
        let period = window.get();
        let mut from = period.backfill_start(day, day)?;
        let id = id.get();
        if lifecycle() != nsh_core::platform::Lifecycle::Active
            || !matches!(nav::open().last(), Some(Route::Holding(security) | Route::SavedTrade {security, ..}) if security == &id)
        {
            return None;
        }
        let binding = catalog::bindings().into_iter().find(|b| b.security == id)?;
        if period == Window::All {
            let book = finance::holdings_snapshot();
            from = book
                .trades
                .iter()
                .filter(|t| t.security == id)
                .map(|t| t.at.date())
                .chain(
                    book.quotes
                        .iter()
                        .filter(|q| q.security == id)
                        .map(|q| q.day),
                )
                .fold(from, std::cmp::min);
        }
        Some((binding, from, day))
    });
    effect(move || {
        if let Some((binding, from, to)) = request.get() {
            untracked(|| {
                history::request_range(history::HistoryScope::Security(binding.security), from, to)
            });
        }
    });
}

pub fn holding_page(id: &str) -> NavPage {
    holding_page_with_receipt(id, None)
}

pub(crate) fn holding_page_with_receipt(id: &str, initial_trade: Option<String>) -> NavPage {
    let id = stored(id.to_owned());
    let trade = signal(None::<String>);
    let edit_trade = signal(None::<holdings::Trade>);
    let edit_holding = signal(false);
    let price = signal(false);
    let chart_window = signal(Window::Month);
    watch_price_window(id, chart_window);
    let picker = signal(false);
    let binding_error = signal(None::<String>);
    let from_receipt = initial_trade.is_some();
    let receipt = signal(initial_trade);
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    crate::preview::holding_detail_opened(trade, price);
    let security = move || {
        id.with(|id| {
            finance::holdings()
                .securities
                .into_iter()
                .find(|s| s.id == *id)
        })
    };
    let title = move || {
        security()
            .map(|s| s.name)
            .unwrap_or_else(|| s().holdings.into())
    };
    nav_page()
        .title(title)
        .header_visible(false)
        .status_bar(super::parts::status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(super::parts::top_bar(
                    move || title().into(),
                    nav::pop,
                    Some(
                        crate::ui::toolbar::ToolbarIcon::new(Icon::Pencil, || {
                            crate::i18n::catalog::copy("Edit holding", "编辑持仓").into()
                        })
                        .on_press(move || edit_holding.set(true))
                        .into_element(),
                    ),
                ))
                .child(
                    scroll().flex_1().child(
                        view()
                            .px_5()
                            .pb_safe_area_plus(px(80.0))
                            .gap_5()
                            .child(dynamic(move || {
                                let book = finance::holdings();
                                let sec = id.with(|id| {
                                    book.securities.iter().find(|s| s.id == *id).cloned()
                                });
                                let today = clock::today();
                                // Rebuild formatted quote and listing metadata when the language changes.
                                let _ = locale();
                                let sources = crate::data::market::PriceSources::current();
                                untracked(move || {
                                    let Some(sec) = sec else {
                                        return view().into_element();
                                    };
                                    let currency = sec.currency();
                                    let binding = sources.binding(&sec.id);
                                    let p =
                                        book.position(&sec, today.0).expect("validated holdings");
                                    let value_minor = p.value.unwrap_or(p.cost);
                                    let quote = p.quote.as_ref().map(|q| {
                                        quote_caption(
                                            q,
                                            sources.source(q),
                                            sources.is_earlier(q, currency),
                                            true,
                                        )
                                    });
                                    let prices = book.dated_prices(&sec, today.0);
                                    let single_price =
                                        p.quote.as_ref().filter(|_| prices.len() == 1).map(|q| {
                                            crate::ui::currency::unit_price(q.price, currency)
                                        });
                                    let unrealized = unrealized_display(&p, currency);
                                    let stacked_grid =
                                        || font_scale() > 1.2 || window().width.0 < 350.0;
                                    view()
                                        .gap_4()
                                        .pt_3()
                                        .child(valuation_header(
                                            value_minor,
                                            currency,
                                            unrealized,
                                            &p,
                                            {
                                                let name = sec.name.clone();
                                                move || {
                                                    crate::pages::assistant::ask(&format!(
                                                        "{name} "
                                                    ))
                                                }
                                            },
                                        ))
                                        .child(
                                            (p.quantity > 0 || p.realized != 0 || p.dividends != 0)
                                                .then(|| {
                                                    view()
                                                        .py_3()
                                                        .gap_3()
                                                        .border_t(px(crate::ui::surface::HAIRLINE))
                                                        .border_b(px(crate::ui::surface::HAIRLINE))
                                                        .border_color(color::LINE)
                                                        .child((p.quantity > 0).then(|| {
                                                            view()
                                                        .flex_row()
                                                        .gap_3()
                                                        .style_when(stacked_grid, |s| {
                                                            s.flex_col().gap_2()
                                                        })
                                                        .child(metric_cell(
                                                            s().quantity,
                                                            holdings::format_units(p.quantity),
                                                        ))
                                                        .child(metric_cell(
                                                            s().unit_cost,
                                                            p.average()
                                                                .map(|v| {
                                                                    crate::ui::currency::unit_price(
                                                                        v, currency,
                                                                    )
                                                                })
                                                                .unwrap_or_else(|| "—".into()),
                                                        ))
                                                        .child(metric_cell(
                                                            s().holding_cost,
                                                            crate::ui::currency::format(
                                                                p.cost, currency,
                                                            ),
                                                        ))
                                                        }))
                                                        .child(
                                                            (p.realized != 0 || p.dividends != 0)
                                                                .then(|| {
                                                                    view()
                                                                        .flex_row()
                                                                        .gap_3()
                                                                        .style_when(
                                                                            stacked_grid,
                                                                            |s| {
                                                                                s.flex_col().gap_2()
                                                                            },
                                                                        )
                                                                        .child(
                                                                            (p.realized != 0).then(
                                                                                || {
                                                                                    metric_cell(
                                                                    s().realized,
                                                                    crate::ui::currency::signed(
                                                                        p.realized, currency,
                                                                    ),
                                                                )
                                                                                },
                                                                            ),
                                                                        )
                                                                        .child(
                                                                            (p.dividends != 0)
                                                                                .then(|| {
                                                                                    metric_cell(
                                                                    s().dividends,
                                                                    crate::ui::currency::format(
                                                                        p.dividends,
                                                                        currency,
                                                                    ),
                                                                )
                                                                                }),
                                                                        )
                                                                }),
                                                        )
                                                }),
                                        )
                                        .child(
                                            view()
                                                .gap_1()
                                                .child(listing_link(binding, picker))
                                                .child(note(
                                                    move || binding_error.get().map(Into::into),
                                                    || true,
                                                ))
                                                .child(price_controls(
                                                    single_price,
                                                    quote,
                                                    (p.quantity > 0).then_some(price),
                                                    move || {
                                                        nav::push(Route::PricesAndRates(Some(
                                                            id.get(),
                                                        )))
                                                    },
                                                ))
                                                .child(
                                                    (binding.is_some() || prices.len() > 1).then(
                                                        || {
                                                            view().pt_2().child(price_trend(
                                                                prices,
                                                                currency,
                                                                chart_window,
                                                                today,
                                                            ))
                                                        },
                                                    ),
                                                ),
                                        )
                                        .into_element()
                                })
                            }))
                            .child(
                                crate::ui::surface::section()
                                    .gap_2()
                                    .child(crate::ui::surface::section_header(
                                        || s().holding_history,
                                        None,
                                    ))
                                    .child(dynamic(move || {
                                        let book = finance::holdings();
                                        let currency = book
                                            .securities
                                            .iter()
                                            .find(|s| id.with(|id| *id == s.id))
                                            .map(Security::currency)
                                            .unwrap_or(Currency::CNY);
                                        let mut history: Vec<_> = book
                                            .trades
                                            .iter()
                                            .filter(|t| id.with(|id| *id == t.security))
                                            .cloned()
                                            .collect();
                                        history.reverse();
                                        let last_index = history.len().saturating_sub(1);
                                        untracked(move || {
                                            view().children(history.into_iter().enumerate().map(
                                                |(index, t)| {
                                                    let label = kind_label(t.kind);
                                                    let detail = if t.kind == Kind::Dividend {
                                                        crate::ui::currency::format(
                                                            t.amount, currency,
                                                        )
                                                    } else {
                                                        format!(
                                                            "{} × {}",
                                                            holdings::format_units(t.quantity),
                                                            crate::ui::currency::unit_price(
                                                                t.price, currency
                                                            )
                                                        )
                                                    };
                                                    let accessibility =
                                                        format!("{label}, {detail}");
                                                    let day = Day(t.at.date());
                                                    let date_label = s().axis_date(
                                                        day,
                                                        day.0.year() != clock::today().0.year(),
                                                    );
                                                    view()
                                                        .child(
                                                            row_button(move || {
                                                                receipt.set(Some(t.id.clone()))
                                                            })
                                                            .accessibility_label(move || {
                                                                Some(accessibility.clone().into())
                                                            })
                                                            .mx(px(
                                                                -crate::pages::rows::PRESS_BLEED,
                                                            ))
                                                            .px(px(crate::pages::rows::PRESS_BLEED))
                                                            .py_3()
                                                            .rounded(px(crate::ui::radius::FIELD))
                                                            .gap_2()
                                                            .child(
                                                                view()
                                                                    .flex_1()
                                                                    .gap(px(2.0))
                                                                    .child(
                                                                        text(label)
                                                                            .typo(Type::Headline)
                                                                            .text_color(color::INK),
                                                                    )
                                                                    .child(
                                                                        text(date_label)
                                                                            .typo(Type::Caption)
                                                                            .text_color(
                                                                                color::MUTED,
                                                                            ),
                                                                    ),
                                                            )
                                                            .child(
                                                                text(detail)
                                                                    .typo(Type::Body)
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(color::INK)
                                                                    .tabular_nums(),
                                                            )
                                                            .child(crate::ui::icon(
                                                                Icon::ChevronRight,
                                                                15.0,
                                                                color::FAINT,
                                                            )),
                                                        )
                                                        .child(
                                                            (index < last_index)
                                                                .then(|| hairline(0.0)),
                                                        )
                                                },
                                            ))
                                        })
                                    })),
                            ),
                    ),
                )
                .child(
                    view()
                        .absolute()
                        .inset_0()
                        .pointer_events(PointerEvents::BoxNone)
                        .style_when(
                            move || {
                                trade.get().is_some()
                                    || edit_trade.get().is_some()
                                    || edit_holding.get()
                                    || price.get()
                                    || receipt.get().is_some()
                            },
                            |s| s.hidden(),
                        )
                        .child(toast_view(|| 24.0)),
                )
                .child(crate::pages::security_picker::selector(
                    picker,
                    move |entry| {
                        let Some(sec) = security() else {
                            return;
                        };
                        let binding = entry.binding(&sec.id);
                        let answer = alert_dialog()
                            .title(crate::i18n::catalog::confirm())
                            .description(format!(
                                "{} · {} · {} · {}\n{}",
                                entry.name(),
                                crate::i18n::catalog::market(&entry.market),
                                entry.symbol,
                                entry.currency,
                                crate::i18n::catalog::body()
                            ))
                            .cancel("cancel", s().cancel)
                            .action("bind", crate::i18n::catalog::confirm())
                            .show();
                        crate::data::tasks::spawn_app(async move {
                            if answer
                                .await
                                .is_ok_and(|r| r.action.as_deref() == Some("bind"))
                            {
                                match crate::data::catalog::bind(&binding) {
                                    Ok(()) => binding_error.set(None),
                                    Err(e) => {
                                        log::warn!("holding binding failed: {e}");
                                        binding_error
                                            .set(Some(crate::i18n::catalog::bind_failed().into()));
                                    }
                                }
                            }
                        });
                    },
                ))
                .child(trade_editor(trade))
                .child(editor::trade_edit_editor(edit_trade))
                .child(editor::holding_editor(edit_holding, security))
                .child(editor::price_editor(price, security))
                .child(crate::ui::sheet::retained(
                    move || receipt.get(),
                    move |chosen| {
                        trade_receipt(
                            &chosen,
                            move || {
                                receipt.set(None);
                                if from_receipt {
                                    nav::pop();
                                }
                            },
                            move |t| {
                                receipt.set(None);
                                edit_trade.set(Some(t));
                            },
                        )
                    },
                )),
        )
}

fn unrealized_display(position: &holdings::Position, currency: Currency) -> String {
    let Some(gain) = position.unrealized() else {
        return "—".into();
    };
    let amount = crate::ui::currency::signed(gain, currency);
    if position.cost <= 0 {
        return amount;
    }
    let cost = i128::from(position.cost);
    let tenths = (i128::from(gain).abs() * 1000 + cost / 2) / cost;
    let sign = if gain < 0 {
        "−"
    } else if gain > 0 {
        "+"
    } else {
        ""
    };
    format!("{amount} · {sign}{}.{:01}%", tenths / 10, tenths % 10)
}

fn metric_cell(label: &'static str, value: String) -> impl IntoElement {
    view()
        .flex_1()
        .min_w(px(0.0))
        .gap(px(2.0))
        .child(text(label).typo(Type::Caption).text_color(color::MUTED))
        .child(
            text(value)
                .typo(Type::Headline)
                .tabular_nums()
                .text_color(color::INK)
                .number_of_lines(1)
                .shrink_to_fit(0.65)
                .min_w(px(0.0)),
        )
}

fn valuation_header(
    value_minor: i64,
    currency: Currency,
    unrealized: String,
    position: &holdings::Position,
    record_trade: impl Fn() + 'static,
) -> impl IntoElement {
    let closed = position.quantity == 0;
    let total_realized = position.realized.saturating_add(position.dividends);
    let has_unrealized = position.unrealized().is_some();
    let at_cost = position.value.is_none() && position.quantity > 0;
    let closed_detail = closed.then(|| {
        let mut parts = Vec::new();
        if let Some(dt) = position.closed_at {
            let day = Day(dt.date());
            parts.push(format!(
                "{} {}",
                crate::i18n::catalog::copy("Closed", "清仓于"),
                s().short_date(day)
            ));
        }
        if position.dividends != 0 {
            parts.push(format!(
                "{} {} · {} {}",
                s().realized,
                crate::ui::currency::signed(position.realized, currency),
                s().dividends,
                crate::ui::currency::format(position.dividends, currency),
            ));
        }
        parts.join(" · ")
    });
    view()
        .gap(px(6.0))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .flex_1()
                        .child(
                            text(move || {
                                if closed {
                                    crate::i18n::catalog::copy("Realized return", "累计实现收益")
                                } else {
                                    s().market_value
                                }
                            })
                            .typo(Type::Caption)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::MUTED),
                        )
                        .child(closed.then(|| {
                            view()
                                .px(px(7.0))
                                .py(px(2.0))
                                .rounded_full()
                                .bg(color::SURFACE_2)
                                .child(
                                    text(|| crate::i18n::catalog::copy("Closed", "已清仓"))
                                        .typo(Type::Label)
                                        .text_color(color::MUTED),
                                )
                        })),
                )
                .child(
                    Btn::primary()
                        .size(crate::ui::Size::Small)
                        .icon(Icon::Plus)
                        .label(|| s().holding_trade_action.into())
                        .on_press(record_trade)
                        .min_h(px(48.0))
                        .accessibility_label(|| Some(s().record_trade.into())),
                ),
        )
        .child(crate::pages::assets::money_hero(
            if closed { total_realized } else { value_minor },
            currency,
        ))
        .child(if closed {
            let detail = closed_detail.unwrap_or_default();
            if detail.is_empty() {
                view().into_element()
            } else {
                text(detail)
                    .typo(Type::Caption)
                    .tabular_nums()
                    .text_color(color::MUTED)
                    .into_element()
            }
        } else {
            view()
                .flex_row()
                .flex_wrap()
                .items_baseline()
                .gap_x(px(8.0))
                .gap_y(px(2.0))
                .child(
                    text(|| s().unrealized)
                        .typo(Type::Caption)
                        .text_color(color::MUTED),
                )
                .child(
                    text(unrealized)
                        .typo(Type::Subhead)
                        .font_weight(FontWeight::SEMIBOLD)
                        .tabular_nums()
                        .text_color(if has_unrealized {
                            color::BODY
                        } else {
                            color::MUTED
                        }),
                )
                .into_element()
        })
        .child(at_cost.then(|| {
            text(|| s().unpriced)
                .typo(Type::Caption)
                .text_color(color::CAUTION)
        }))
}

fn price_trend(
    prices: std::collections::BTreeMap<jiff::civil::Date, i64>,
    currency: Currency,
    window: Signal<Window>,
    today: Day,
) -> AnyElement {
    let unit = Unit::Price(currency);
    if prices.len() > 1 {
        return trend::chart(
            crate::i18n::catalog::copy("Unit price", "单位价格").into(),
            prices
                .into_iter()
                .map(|(day, price)| (day, Some(price)))
                .collect(),
            unit,
            window,
            today.0,
        );
    }
    let last_quote = prices.first_key_value().map(|(&day, _)| day);
    let dates = ChartDates {
        today: today.0,
        earliest: last_quote.unwrap_or(today.0),
        comparison: None,
    };
    view()
        .gap_1()
        .child(trend::period_picker(unit, window, dates, None))
        .child(when(
            move || last_quote.is_some_and(|day| day < dates.bounds(window.get()).0),
            || {
                text(crate::i18n::catalog::copy(
                    "No quotes in this period",
                    "区间内暂无报价",
                ))
                .typo(Type::Caption)
                .text_color(color::MUTED)
            },
        ))
        .into_element()
}

fn price_controls(
    single_price: Option<String>,
    quote: Option<String>,
    editor: Option<Signal<bool>>,
    history: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .gap_1()
        .child(
            single_price
                .map(|value| pair(crate::i18n::catalog::copy("Unit price", "单位价格"), value)),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .style_when(|| font_scale() > 1.2, |s| s.flex_col().items_start())
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .style_when(|| font_scale() > 1.2, |s| s.flex_grow(0.0).basis(auto()))
                        .child(price_line(quote, editor)),
                )
                .child(
                    Btn::ghost()
                        .size(crate::ui::Size::Small)
                        .label(|| s().holding_prices_action.into())
                        .on_press(history)
                        .min_h(px(48.0))
                        .accessibility_label(|| Some(s().price_history.into())),
                ),
        )
}

fn price_line(caption: Option<String>, editor: Option<Signal<bool>>) -> AnyElement {
    let Some(editor) = editor else {
        return caption
            .map(|caption| {
                text(caption)
                    .typo(Type::Subhead)
                    .text_color(color::MUTED)
                    .into_element()
            })
            .unwrap_or_else(|| view().into_element());
    };
    let caption =
        caption.unwrap_or_else(|| crate::i18n::catalog::copy("Add price", "录入价格").into());
    row_button(move || editor.set(true))
        .accessibility_label(|| Some(s().update_price.into()))
        .mx(px(-crate::pages::rows::PRESS_BLEED))
        .px(px(crate::pages::rows::PRESS_BLEED))
        .rounded(px(crate::ui::radius::FIELD))
        .min_h(px(48.0))
        .gap_2()
        .child(
            text(caption)
                .typo(Type::Subhead)
                .text_color(color::BODY)
                .flex_shrink(1.0),
        )
        .child(crate::ui::icon(Icon::Pencil, 15.0, color::MUTED))
        .into_element()
}

fn listing_link(
    binding: Option<&navi_finance::catalog::SecurityBinding>,
    picker: Signal<bool>,
) -> AnyElement {
    let identity = binding.map(|b| {
        format!(
            "{} · {} · {}",
            crate::i18n::catalog::market(&b.market),
            b.symbol,
            b.currency
        )
    });
    let label = identity
        .clone()
        .unwrap_or_else(|| s().holding_link_action.into());
    row_button(move || picker.set(true))
        .accessibility_label(move || {
            Some(match &identity {
                Some(name) => format!("{name}, {}", crate::i18n::catalog::bind()).into(),
                None => crate::i18n::catalog::bind().into(),
            })
        })
        .self_start()
        .justify_start()
        .px_0()
        .rounded(px(crate::ui::radius::FIELD))
        .min_h(px(48.0))
        .gap_2()
        .child(crate::ui::icon(Icon::Link, 16.0, color::MUTED))
        .child(
            text(label)
                .typo(Type::Subhead)
                .text_color(color::BODY)
                .flex_shrink(1.0),
        )
        .child(crate::ui::icon(Icon::ChevronRight, 14.0, color::FAINT))
        .into_element()
}
