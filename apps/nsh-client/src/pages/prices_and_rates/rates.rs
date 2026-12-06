//! Inspect one dated currency pair at a time.
use crate::{
    data::{
        clock, finance, history,
        market::{self, RateStatus, rate_status},
    },
    domain::meal::Day,
    i18n::{catalog::is_zh, market::source_label, s, statement_import::copy},
    nav,
    ui::{
        Btn, Icon, Size, Type, Typo, color, field, icon, radius, sheet, space,
        surface::row_button,
        toast,
        trend::{self, ChartDates, Unit, Window},
    },
};
use navi_finance::{
    currency::{self, Currency, FxRate},
    holdings::{format_units, parse_units},
};
use nsh_base::{tab, tabs};
use nsh_core::prelude::*;

/// Native longer-window rate backfill policy. All may need rates before the
/// first existing observation when the owner has older currency movements.
pub(crate) fn backfill_start(
    currency: Currency,
    window: Window,
    today: jiff::civil::Date,
    entries: &[navi_finance::journal::Transaction],
    rates: &[FxRate],
) -> Option<jiff::civil::Date> {
    let from = window.backfill_start(today, today)?;
    if window != Window::All {
        return Some(from);
    }
    Some(
        entries
            .iter()
            .filter(|entry| {
                entry.at.date() <= today
                    && entry
                        .postings
                        .iter()
                        .any(|p| p.account.currency() == currency)
            })
            .map(|entry| entry.at.date())
            .chain(
                rates
                    .iter()
                    .filter(|rate| rate.currency == currency && rate.day <= today)
                    .map(|rate| rate.day),
            )
            .fold(from, std::cmp::min),
    )
}

pub(super) fn panel(choice: Signal<Option<Currency>>) -> impl IntoElement {
    let from_overview = matches!(
        crate::nav::open().last(),
        Some(crate::nav::Route::ExchangeRate(_))
    );
    let window = signal(Window::Month);
    let manual_open = signal(false);
    let manual_day = signal(clock::today());
    let selected = computed(move || {
        choice.get().unwrap_or_else(|| {
            if currency::rate_in(&finance::rates_snapshot(), Currency::HKD, clock::today().0)
                .is_some()
                && currency::rate_in(&finance::rates_snapshot(), Currency::USD, clock::today().0)
                    .is_none()
            {
                Currency::HKD
            } else {
                Currency::USD
            }
        })
    });
    let request = computed(move || {
        let period = window.get();
        let day = clock::today().0;
        if lifecycle() != nsh_core::platform::Lifecycle::Active
            || !matches!(
                nav::open().last(),
                Some(nav::Route::PricesAndRates(None) | nav::Route::ExchangeRate(_))
            )
        {
            return None;
        }
        let c = selected.get();
        let from = backfill_start(
            c,
            period,
            day,
            &finance::transactions_snapshot(),
            &finance::rates_snapshot(),
        )?;
        Some((c, from, day))
    });
    effect(move || {
        if let Some((currency, from, to)) = request.get() {
            untracked(|| history::request_range(history::HistoryScope::Rate(currency), from, to));
        }
    });
    view()
        .gap_3()
        .child(
            tabs()
                .flex_row()
                .gap_2()
                .accessibility_label(|| Some(copy("Currency pair", "货币对").into()))
                .children([Currency::USD, Currency::HKD].map(move |c| {
                    let is_selected = move || selected.get() == c;
                    tab()
                        .on_press(move || choice.set(Some(c)))
                        .selected(is_selected)
                        .flex_col()
                        .items_stretch()
                        .gap(px(3.0))
                        .min_h(px(78.0))
                        .px_3()
                        .py_3()
                        .rounded(px(radius::WELL))
                        .border_1()
                        .border_color(move || {
                            if is_selected() {
                                color::ACCENT
                            } else {
                                color::LINE
                            }
                        })
                        .bg(move || {
                            if is_selected() {
                                color::SURFACE
                            } else {
                                color::SURFACE_2
                            }
                        })
                        .transition_colors()
                        .duration(crate::ui::theme::motion::INSTANT)
                        .active(|s| s.bg(color::SUNKEN))
                        .flex_1()
                        .child(
                            text(format!("{c} → CNY"))
                                .typo(Type::Caption)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || {
                                    if is_selected() {
                                        color::ACCENT_INK
                                    } else {
                                        color::MUTED
                                    }
                                }),
                        )
                        .child(dynamic(move || {
                            match currency::rate_in(&finance::rates_snapshot(), c, clock::today().0)
                            {
                                Some(r) => view()
                                    .gap(px(2.0))
                                    .child(
                                        text(format_units(r.rate))
                                            .typo(Type::Figure)
                                            .tabular_nums()
                                            .text_color(color::INK)
                                            .number_of_lines(1)
                                            .shrink_to_fit(0.75),
                                    )
                                    .child(
                                        text(format!("{} · {}", r.day, source_label(&r.source)))
                                            .typo(Type::Caption)
                                            .tabular_nums()
                                            .text_color(color::MUTED)
                                            .number_of_lines(1),
                                    )
                                    .into_element(),
                                None => text("—")
                                    .typo(Type::Figure)
                                    .text_color(color::MUTED)
                                    .into_element(),
                            }
                        }))
                })),
        )
        .child(dynamic(move || {
            let c = selected.get();
            let today = clock::today().0;
            let points: Vec<_> = finance::rates_snapshot()
                .iter()
                .filter(|r| r.currency == c && r.day <= today)
                .map(|r| (r.day, Some(r.rate)))
                .collect();
            let title = if c == Currency::USD {
                copy("CNY per US dollar", "1 美元兑人民币")
            } else {
                copy("CNY per HK dollar", "1 港元兑人民币")
            };
            if points.is_empty() {
                let dates = ChartDates {
                    today,
                    earliest: today,
                    comparison: None,
                };
                view()
                    .gap_2()
                    .child(text(title).typo(Type::Headline).text_color(color::BODY))
                    .child(trend::period_picker(Unit::Rate, window, dates, None))
                    .into_element()
            } else {
                untracked(|| trend::chart(title.into(), points, Unit::Rate, window, today))
            }
        }))
        .child(dynamic(move || {
            let c = selected.get();
            let period = request
                .get()
                .and_then(|(_, from, to)| to.yesterday().ok().map(|last_close| (from, last_close)));
            let status = rate_status(c, period);
            let live_status = rate_status(c, None);
            let has_rate =
                currency::rate_in(&finance::rates_snapshot(), c, clock::today().0).is_some();
            let message = attempt_label(status)
                .or_else(|| (!has_rate).then(|| copy("No rate available", "暂无汇率").into()));
            let show_retry = !matches!(live_status, Some(RateStatus::Loading))
                && (matches!(
                    live_status.or(status),
                    Some(RateStatus::Failed(_) | RateStatus::Empty)
                ) || !has_rate);
            view()
                .gap_2()
                .child(message.map(|label| {
                    text(label)
                        .typo(Type::Caption)
                        .text_color(color::BODY)
                        .into_element()
                }))
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Btn::secondary()
                                .size(Size::Small)
                                .label(|| copy("Manual rate", "手动录入汇率").into())
                                .on_press(move || {
                                    manual_day.set(clock::today());
                                    manual_open.set(true);
                                }),
                        )
                        .child(show_retry.then(move || {
                            Btn::ghost()
                                .size(Size::Small)
                                .label(|| copy("Retry", "重试获取").into())
                                .on_press(move || market::retry_fx(c))
                        })),
                )
                .into_element()
        }))
        .child(manual_rate_sheet(manual_open, selected, manual_day, None))
        .child(from_overview.then(|| {
            dynamic(move || {
                let currency = selected.get();
                let valuation = crate::pages::assets::current::get();
                let Some(group) = valuation.as_ref().and_then(|v| v.excluded.get(&currency)) else {
                    return view().into_element();
                };
                view()
                    .test_id("excluded-fx-items")
                    .pt_2()
                    .gap_3()
                    .child(
                        text(copy("Excluded from net worth", "未计入净资产"))
                            .typo(Type::Headline)
                            .text_color(color::INK)
                            .role(AccessibilityRole::Header),
                    )
                    .children(group.groups().map(|(label, names)| {
                        view()
                            .gap_1()
                            .child(text(label).typo(Type::Caption).text_color(color::MUTED))
                            .children(
                                names
                                    .iter()
                                    .cloned()
                                    .map(|name| text(name).typo(Type::Body).text_color(color::INK)),
                            )
                    }))
                    .into_element()
            })
        }))
}

fn manual_rate_sheet(
    open: Signal<bool>,
    selected: Memo<Currency>,
    default_day: Signal<Day>,
    range: Option<(Day, Day)>,
) -> impl IntoElement {
    manual_rate_sheet_after_close(open, selected, default_day, range, || {})
}

fn manual_rate_sheet_after_close(
    open: Signal<bool>,
    selected: Memo<Currency>,
    default_day: Signal<Day>,
    range: Option<(Day, Day)>,
    after_close: impl Fn() + 'static,
) -> impl IntoElement {
    sheet::retained_after_close(
        move || open.get().then_some(()),
        move |_| manual_rate_form(open, selected, default_day, range).into_element(),
        after_close,
    )
}

fn manual_rate_form(
    open: Signal<bool>,
    selected: Memo<Currency>,
    default_day: Signal<Day>,
    range: Option<(Day, Day)>,
) -> impl IntoElement {
    let rate_text = signal(String::new());
    let day = signal(clock::today().to_string());
    let picking_date = signal(false);
    let earliest = range.map(|(from, _)| from);
    let latest = range.map_or_else(clock::today, |(_, to)| to.min(clock::today()));
    let date_choice =
        crate::ui::date_picker::DraftPicker::bounded(day, earliest, Some(latest), move || {
            picking_date.get()
        });
    let error = signal(None::<String>);
    effect(move || {
        if open.get() {
            // The draft is initialized on open. An in-flight history request
            // must never reset the owner's typed value or selected date.
            untracked(|| {
                let c = selected.get_untracked();
                let initial_day = default_day.get_untracked().min(clock::today());
                let rates = finance::rates_snapshot();
                let current = currency::rate_in(&rates, c, initial_day.0).or_else(|| {
                    // Only the general editor may suggest today's rate. A later
                    // observation is not an effective historical valuation input.
                    if range.is_none() {
                        currency::rate_in(&rates, c, clock::today().0)
                    } else {
                        None
                    }
                });
                rate_text.set(current.map(|r| format_units(r.rate)).unwrap_or_default());
                day.set(initial_day.to_string());
                picking_date.set(false);
                error.set(None);
            });
        }
    });
    effect(move || {
        let _ = rate_text.get();
        let _ = day.get();
        if error.get_untracked().is_some() {
            error.set(None);
        }
    });
    let rate_focus = sheet::initial_focus();
    let close = move || {
        if picking_date.get_untracked() {
            picking_date.set(false);
        } else {
            dismiss_keyboard();
            open.set(false);
        }
    };
    let save = move || {
        let Some(rate) = parse_units(rate_text.get_untracked().trim()).filter(|&r| r > 0) else {
            error.set(Some(
                copy("Enter a positive exchange rate", "请输入大于 0 的汇率").into(),
            ));
            return;
        };
        let Ok(chosen) = day.get_untracked().parse::<jiff::civil::Date>() else {
            error.set(Some(copy("Choose a valid date", "请选择有效日期").into()));
            return;
        };
        if chosen > clock::today().0 {
            error.set(Some(
                copy("Date cannot be in the future", "日期不能晚于今天").into(),
            ));
            return;
        }
        if range.is_some_and(|(from, to)| !(from.0..=to.0).contains(&chosen)) {
            error.set(Some(
                copy(
                    "Choose a date in the selected period",
                    "请选择当前区间内的日期",
                )
                .into(),
            ));
            return;
        }
        let c = selected.get_untracked();
        let row = FxRate {
            currency: c,
            day: chosen,
            rate,
            source: "manual".into(),
        };
        match finance::store_rates(&[row]).and_then(|_| market::reload_prices()) {
            Ok(()) => {
                dismiss_keyboard();
                open.set(false);
                toast::show_toast(copy("Exchange rate saved", "汇率已保存"), None);
            }
            Err(e) => error.set(Some(e)),
        }
    };
    sheet::reserve_keyboard_when(move || !picking_date.get());
    sheet::fitted_task_sheet(
        move || open.get(),
        close,
        sheet::sheet_header(
            move || {
                if picking_date.get() {
                    SharedString::from(copy("Choose date", "选择日期"))
                } else {
                    let c = selected.get();
                    if is_zh() {
                        format!("手动录入 {c} → CNY").into()
                    } else {
                        format!("Manual {c} → CNY rate").into()
                    }
                }
            },
            None,
            move || {
                if picking_date.get() {
                    s().back.into()
                } else {
                    s().close.into()
                }
            },
            close,
        ),
        dynamic(move || {
            if picking_date.get() {
                return date_choice.body().into_element();
            }
            untracked(move || {
                view()
                    .gap_3()
                    .child(field::field(
                        move || {
                            let c = selected.get();
                            if is_zh() {
                                format!("1 {c} 兑人民币 (CNY)")
                            } else {
                                format!("CNY per 1 {c}")
                            }
                        },
                        field::number_input_focused(
                            rate_text,
                            "CNY",
                            move || SharedString::from(copy("Exchange rate", "汇率")),
                            Some(rate_focus),
                        ),
                    ))
                    .child(field::field(
                        || SharedString::from(copy("Date", "日期")),
                        row_button(move || picking_date.set(true))
                            .px_4()
                            .min_h(px(50.0))
                            .rounded(px(radius::FIELD))
                            .bg(color::SUNKEN)
                            .gap_2()
                            .child(
                                text(move || {
                                    day.get()
                                        .parse::<jiff::civil::Date>()
                                        .map(|d| s().long_date(Day(d)))
                                        .unwrap_or_else(|_| day.get())
                                })
                                    .typo(Type::Body)
                                    .tabular_nums()
                                    .text_color(color::INK)
                                    .flex_1(),
                            )
                            .child(icon(Icon::ChevronRight, 15.0, color::FAINT)),
                    ))
                    .child(
                        text(|| {
                            copy(
                                "Manual rates take precedence over automatic quotes on the same day.",
                                "手动录入的汇率会优先于同日自动行情，并立即更新净资产换算。",
                            )
                        })
                        .typo(Type::Caption)
                        .text_color(color::MUTED),
                    )
                    .child(field::note(
                        move || error.get().map(SharedString::from),
                        move || error.get().is_some(),
                    ))
                    .into_element()
            })
        }),
        view()
            .child(when(
                move || picking_date.get(),
                move || date_choice.actions(move || picking_date.set(false)),
            ))
            .child(when(
                move || !picking_date.get(),
                move || {
                    Btn::primary()
                        .label(|| copy("Save rate", "保存汇率").into())
                        .on_press(save)
                },
            )),
    )
}

/// Native editor only; the invoking extension page resumes after the native
/// sheet actually closes (save, close, or system Back).
#[cfg(feature = "extensions")]
pub(crate) fn rate_task_page(
    currency: Currency,
    day: Day,
    range: Option<(Day, Day)>,
) -> nsh_core::element::NavPage {
    let open = signal(true);
    let selected = computed(move || currency);
    let initial = signal(day);
    nsh_base::nav_page()
        .title(move || format!("{currency} → CNY"))
        .header_visible(false)
        .status_bar(super::super::parts::status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(manual_rate_sheet_after_close(
                    open,
                    selected,
                    initial,
                    range,
                    move || nav::finish_rate_task(currency, day, range),
                )),
        )
}

fn attempt_label(status: Option<RateStatus>) -> Option<String> {
    match status? {
        RateStatus::Ready => None,
        RateStatus::Loading => Some(copy("Updating rates…", "正在获取汇率…").into()),
        RateStatus::Empty => Some(copy("No rate published", "数据源暂无报价").into()),
        RateStatus::Failed(at) => {
            let mut time = clock::time_label(at);
            if clock::day_of(at) != clock::today() {
                time = format!("{} {time}", clock::day_of(at));
            }
            Some(format!("{} · {time}", copy("Update failed", "更新失败")))
        }
    }
}

pub(crate) fn historical_rate(
    currency: Currency,
    from: Day,
    to: Day,
) -> nsh_core::element::NavPage {
    effect(move || {
        if lifecycle() == nsh_core::platform::Lifecycle::Active
            && nav::open().last() == Some(&nav::Route::HistoricalRate { currency, from, to })
        {
            history::request_gap(currency, from.0, to.0);
        }
    });
    let shown = signal(30usize);
    let manual_open = signal(false);
    let manual_day = signal(from.min(clock::today()));
    let currency_memo = computed(move || currency);
    nsh_base::nav_page()
        .header_visible(false)
        .status_bar(super::super::parts::status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(super::super::parts::top_bar(
                    move || format!("{currency} → CNY").into(),
                    nav::pop,
                    None,
                ))
                .child(
                    scroll().flex_1().child(
                        view()
                            .px(px(space::GUTTER))
                            .pt_4()
                            .pb_safe_area_plus(px(24.0))
                            .gap_4()
                            .child(
                                text(if from == to {
                                    from.to_string()
                                } else {
                                    format!("{from} – {to}")
                                })
                                .typo(Type::Headline)
                                .text_color(color::INK)
                                .tabular_nums(),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(
                                        Btn::secondary()
                                            .size(Size::Small)
                                            .label(|| copy("Manual rate", "手动补录汇率").into())
                                            .on_press(move || {
                                                manual_day.set(from.min(clock::today()));
                                                manual_open.set(true);
                                            }),
                                    )
                                    .child(when(
                                        move || {
                                            !matches!(
                                                history::gap_status(currency, from.0, to.0),
                                                Some(RateStatus::Loading)
                                            )
                                        },
                                        move || {
                                            Btn::ghost()
                                                .size(Size::Small)
                                                .label(|| copy("Retry", "重试获取").into())
                                                .on_press(move || {
                                                    history::request_gap(currency, from.0, to.0);
                                                })
                                        },
                                    )),
                            )
                            .child(dynamic(move || {
                                historical_records(currency, from, to, shown)
                            })),
                    ),
                )
                .child(manual_rate_sheet(
                    manual_open,
                    currency_memo,
                    manual_day,
                    Some((from, to)),
                )),
        )
}

fn historical_records(currency: Currency, from: Day, to: Day, shown: Signal<usize>) -> AnyElement {
    let rates = finance::rates_snapshot();
    let status = history::gap_status(currency, from.0, to.0);
    let Ok(data) = currency::historical_rates(&rates, currency, from.0, to.0, clock::today().0)
    else {
        return text(copy("Choose a valid rate period", "请选择有效的汇率区间"))
            .typo(Type::Body)
            .text_color(color::BODY)
            .into_element();
    };
    let mut content = view().gap_3();
    let count = data.rates.len() + usize::from(data.opening.is_some());
    if let Some((start, end)) = data.missing.filter(|_| count > 0) {
        content = content.child(
            text(format!(
                "{} · {start} – {end}",
                copy("Missing rate", "缺汇率"),
            ))
            .typo(Type::Subhead)
            .text_color(color::BODY),
        );
    }
    if count == 0 {
        content = content.child(
            text(copy("No rate for this period", "区间内暂无汇率"))
                .typo(Type::Body)
                .text_color(color::BODY),
        );
    }
    if let Some(message) = attempt_label(status) {
        content = content.child(text(message).typo(Type::Caption).text_color(color::BODY));
    }
    if count == 0 {
        if let Some(next) = data.next {
            content = content
                .child(
                    text(copy("Next recorded rate", "下一条汇率记录"))
                        .pt_4()
                        .typo(Type::Headline)
                        .text_color(color::INK),
                )
                .child(rate_row(next));
        }
    } else {
        let limit = shown.get();
        content = content.children(data.rates.iter().take(limit).map(|rate| rate_row(rate)));
        if let Some(opening) = data.opening.filter(|_| data.rates.len() < limit) {
            content = content.child(
                view()
                    .gap_1()
                    .child(
                        text(copy("Opening rate", "期初汇率"))
                            .typo(Type::Caption)
                            .text_color(color::MUTED),
                    )
                    .child(rate_row(opening)),
            );
        }
        if count > limit {
            content = content.child(
                Btn::ghost()
                    .label(|| copy("Show more", "查看更多").into())
                    .on_press(move || shown.update(|n| *n += 30)),
            );
        }
    }
    content.into_element()
}

fn rate_row(rate: &FxRate) -> AnyElement {
    view()
        .flex_row()
        .flex_wrap()
        .gap_2()
        .items_baseline()
        .justify_between()
        .child(
            text(format!("{} · {}", rate.day, source_label(&rate.source)))
                .typo(Type::Subhead)
                .text_color(color::MUTED),
        )
        .child(
            text(format_units(rate.rate))
                .typo(Type::Body)
                .text_color(color::INK)
                .tabular_nums(),
        )
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{db, market};
    use navi_finance::{account::Account, journal};
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;
    use std::sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    };

    static HISTORY_RESPONSE: Mutex<Option<mpsc::Receiver<()>>> = Mutex::new(None);
    static HISTORY_PUBLISHED: AtomicBool = AtomicBool::new(false);

    #[component]
    fn HistoricalEditor() -> impl IntoElement {
        db::open().unwrap();
        finance::load().unwrap();
        let from = clock::today().plus_days(-2);
        let to = from.plus_days(1);
        finance::store_rates(&[FxRate {
            currency: Currency::USD,
            day: clock::today().0,
            rate: 7_028_000,
            source: "manual".into(),
        }])
        .unwrap();
        market::reload_prices().unwrap();
        let release = HISTORY_RESPONSE.lock().unwrap().take().unwrap();
        spawn(async move {
            blocking(move || release.recv_timeout(std::time::Duration::from_secs(10)))
                .await
                .unwrap()
                .unwrap();
            finance::store_rates(&[FxRate {
                currency: Currency::USD,
                day: from.0,
                rate: 7_123_000,
                source: "frankfurter:ecb".into(),
            }])
            .unwrap();
            market::reload_prices().unwrap();
            HISTORY_PUBLISHED.store(true, Ordering::Release);
        });
        view()
            .flex_1()
            .child(text(move || {
                let value = currency::rate_in(&finance::rates_snapshot(), Currency::USD, from.0)
                    .map_or("unknown".into(), |rate| format_units(rate.rate));
                format!("Opening {value}")
            }))
            .child(manual_rate_sheet(
                signal(true),
                computed(|| Currency::USD),
                signal(from),
                Some((from, to)),
            ))
    }

    #[test]
    fn arriving_historical_rate_does_not_replace_the_manual_draft() {
        let (send, receive) = mpsc::channel();
        *HISTORY_RESPONSE.lock().unwrap() = Some(receive);
        HISTORY_PUBLISHED.store(false, Ordering::Release);
        let mut app = Headless::start(EngineConfig::new(Root::of::<HistoricalEditor>())).unwrap();
        app.wait_for("label:Exchange rate").unwrap();
        assert_eq!(
            app.screen().input_text("label:Exchange rate").unwrap(),
            Some("")
        );
        app.type_text("label:Exchange rate", "7.42").unwrap();
        send.send(()).unwrap();
        app.wait_until(
            "historical response published",
            std::time::Duration::from_secs(3),
            |_| HISTORY_PUBLISHED.load(Ordering::Acquire),
        )
        .unwrap();
        app.settle();
        assert_eq!(
            app.screen().input_text("label:Exchange rate").unwrap(),
            Some("7.42")
        );
        app.press("Save rate").unwrap();
        app.wait_for("Opening 7.42").unwrap();
    }

    #[component]
    fn RateRefresh() -> impl IntoElement {
        db::open().unwrap();
        finance::load().unwrap();
        let bank = Account::parse("资产/USD:Dollar bank").unwrap();
        finance::create_account(bank.clone()).unwrap();
        let entry = journal::Entry {
            id: "balance".into(),
            at: clock::today().0.at(12, 0, 0, 0),
            payee: String::new(),
            note: String::new(),
            source: journal::Source::Manual,
        };
        finance::save(journal::opening(entry, &bank, 100).unwrap()).unwrap();
        crate::pages::assets::current::provide();
        crate::nav::push(crate::nav::Route::ExchangeRate(Currency::USD));
        view()
            .child(text("Receive rate").on_press(|| {
                finance::store_rates(&[currency::FxRate {
                    currency: Currency::USD,
                    day: clock::today().0,
                    rate: 7_000_000,
                    source: "frankfurter:ecb".into(),
                }])
                .unwrap();
                market::reload_prices().unwrap();
            }))
            .child(panel(signal(Some(Currency::USD))))
    }

    #[component]
    fn RatePeriod() -> impl IntoElement {
        db::open().unwrap();
        finance::load().unwrap();
        let from = clock::today().plus_days(-12);
        let to = from.plus_days(4);
        let save = move |day: Day, rate| {
            finance::store_rates(&[FxRate {
                currency: Currency::USD,
                day: day.0,
                rate,
                source: "manual".into(),
            }])
            .unwrap();
            market::reload_prices().unwrap();
        };
        save(to.plus_days(1), 7_028_000);
        let shown = signal(30);
        view()
            .child(text("Midperiod rate").on_press(move || save(from.plus_days(1), 7_123_000)))
            .child(
                text("Opening rate arrives").on_press(move || save(from.plus_days(-1), 7_109_000)),
            )
            .child(dynamic(move || {
                historical_records(Currency::USD, from, to, shown)
            }))
    }

    #[test]
    fn historical_gap_uses_only_rates_available_on_the_selected_dates() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<RatePeriod>())).unwrap();
        app.wait_for("No rate for this period").unwrap();
        app.wait_for("Next recorded rate").unwrap();
        app.wait_for("text:7.028").unwrap();
        app.press("Midperiod rate").unwrap();
        app.wait_for("text:/^Missing rate/").unwrap();
        app.wait_for("text:7.123").unwrap();
        assert!(!app.shows("text:7.028"));
        app.press("Opening rate arrives").unwrap();
        app.wait_for("text:Opening rate").unwrap();
        app.wait_for("text:7.109").unwrap();
        assert!(!app.shows("text:/^Missing rate/"));
    }

    #[test]
    fn excluded_list_disappears_on_an_open_pair_when_the_rate_arrives() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<RateRefresh>())).unwrap();
        app.wait_for("id:excluded-fx-items >> text:Dollar bank")
            .unwrap();
        app.press("Receive rate").unwrap();
        app.wait_for_gone("id:excluded-fx-items", std::time::Duration::from_secs(2))
            .unwrap();
        app.wait_for("CNY per US dollar").unwrap();
    }
}
