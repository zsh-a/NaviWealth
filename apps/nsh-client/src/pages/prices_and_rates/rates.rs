//! Inspect one dated currency pair at a time.
use crate::{
    data::{clock, finance, market},
    domain::meal::Day,
    i18n::{catalog::is_zh, s, statement_import::copy},
    nav,
    ui::{
        Btn, Icon, Type, Typo, color, field, icon, radius, sheet, surface::row_button, toast,
        trend::Window,
    },
};
use navi_finance::{
    currency::{self, Currency, FxRate},
    holdings::{format_units, parse_units},
};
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

#[cfg(test)]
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{db, market};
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
}
