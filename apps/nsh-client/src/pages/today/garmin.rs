//! What Garmin measured on a day in full: last night's sleep, HRV, resting
//! heart rate, Body Battery, steps, stress and calories burned. Supports
//! stepping across historical days and pulling uncovered dates on demand.
//! A failed update keeps the last data and says so.

use navi_health::garmin::GarminDay;
use nsh_core::prelude::*;

use crate::{
    data::{
        clock,
        garmin::{self, Failure, SyncState},
        meals, tasks,
    },
    domain::{format, meal::Day},
    i18n::{s, statement_import::copy},
    ui::{
        Btn, Icon, IconBtn, Type, Typo, color,
        feedback::{Tone, badge},
        icon,
        sheet::{SheetMode, retained, sheet_header, task_sheet},
        surface::{HAIRLINE, hairline},
    },
};

/// Garmin data in full for the active day, opened from Today, Records or Review.
pub fn garmin_sheet(active: Signal<Option<Day>>) -> impl IntoElement {
    // Stepping dates changes the receipt contents but keeps one native overlay.
    retained(
        move || active.get().map(|_| ()),
        move |_| garmin_panel(active).into_element(),
    )
}
fn garmin_panel(active: Signal<Option<Day>>) -> impl IntoElement {
    let day = computed(move || active.get().unwrap_or_else(clock::today));
    let summary = computed(move || garmin::on(day.get()));
    let covered = computed(move || garmin::is_day_covered(day.get()));
    let syncing = move || garmin::sync_state() == SyncState::Syncing;
    let failed = move || matches!(garmin::sync_state(), SyncState::Failed(_));

    // When inspecting an earlier uncovered day while connected, pull a centered
    // 30-day window so stepping across neighbouring days is instant.
    effect(move || {
        let Some(selected) = active.get() else {
            return;
        };
        let today = clock::today();
        if selected < today && garmin::connected() && !garmin::is_day_covered(selected) {
            garmin::request_range(
                selected.plus_days(-14),
                selected.plus_days(14).min(today),
                false,
            );
        }
    });

    let header = sheet_header(
        || s().garmin.into(),
        Some(Box::new(move || {
            let st = status();
            if !st.is_empty() {
                return st.into();
            }
            let selected = day.get();
            if selected == clock::today()
                && let Some(ms) = garmin::last_sync_ms()
            {
                let synced_day = clock::day_of(ms);
                let time = clock::time_label(ms);
                return format!(
                    "{} · {} {time}",
                    s().long_date(selected),
                    s().short_date(synced_day)
                )
                .into();
            }
            s().long_date(selected).into()
        })),
        || s().close.into(),
        move || active.set(None),
    );
    let body = view()
        .gap_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    IconBtn::new(Icon::ChevronLeft, || s().previous_day.into()).on_press(
                        move || {
                            let prev = day.get_untracked().plus_days(-1);
                            active.set(Some(prev));
                        },
                    ),
                )
                .child(
                    text(move || {
                        let selected = day.get();
                        let today = clock::today();
                        match today.days_since(selected) {
                            0 => s().today.to_owned(),
                            1 => s().yesterday.to_owned(),
                            _ => s().short_date(selected),
                        }
                    })
                    .flex_1()
                    .text_center()
                    .typo(Type::Headline)
                    .tabular_nums()
                    .text_color(color::INK),
                )
                .child(
                    IconBtn::new(Icon::ChevronRight, || s().next_day.into())
                        .disabled(move || day.get() >= clock::today())
                        .on_press(move || {
                            let today = clock::today();
                            let next = day.get_untracked().plus_days(1).min(today);
                            active.set(Some(next));
                        }),
                ),
        )
        .child(when(failed, || {
            badge(status, Tone::Danger, Some(Icon::Alert))
        }))
        .child(
            when(
                move || summary.with(Option::is_some),
                move || metrics(move || summary.get().unwrap_or_default(), move || day.get()),
            )
            .otherwise(move || {
                text(move || {
                    if syncing() {
                        s().garmin_syncing.to_owned()
                    } else if !covered.get() && garmin::connected() {
                        copy(
                            "This day hasn't been synced from Garmin yet.",
                            "这一天的 Garmin 历史尚未同步。",
                        )
                        .to_owned()
                    } else {
                        s().garmin_no_data.to_owned()
                    }
                })
                .typo(Type::Subhead)
                .text_color(color::MUTED)
            }),
        )
        .children(record_extensions(active));
    let actions = when(garmin::connected, move || {
        Btn::primary()
            .icon(Icon::Refresh)
            .label(move || {
                if failed() {
                    s().try_again.into()
                } else if day.get() < clock::today() && !covered.get() {
                    copy("Sync this period", "同步该时段").into()
                } else {
                    copy("Sync now", "立即同步").into()
                }
            })
            .busy(syncing)
            .on_press(move || {
                let selected = day.get_untracked();
                let today = clock::today();
                if selected == today {
                    tasks::spawn_app(garmin::refresh(true));
                } else {
                    garmin::request_range(
                        selected.plus_days(-14),
                        selected.plus_days(14).min(today),
                        true,
                    );
                }
            })
    });
    task_sheet(
        move || active.with(Option::is_some),
        move || active.set(None),
        || SheetMode::Detail,
        header,
        body,
        actions,
    )
}

fn record_extensions(active: Signal<Option<Day>>) -> Option<AnyElement> {
    #[cfg(feature = "extensions")]
    return Some(
        when(
            move || active.with(Option::is_some),
            move || {
                crate::ui::extension_surfaces::record_slot_for(
                    move || navi_extensions::Scope::Garmin {
                        day: active.get().unwrap_or_else(clock::today).to_string(),
                    },
                    move || {
                        active
                            .try_get()
                            .flatten()
                            .is_some_and(|day| garmin::on(day).is_some())
                    },
                )
            },
        )
        .into_element(),
    );
    #[cfg(not(feature = "extensions"))]
    {
        let _ = active;
        None
    }
}

fn status() -> String {
    match garmin::sync_state() {
        SyncState::Syncing => {
            if let Some(p) = garmin::progress() {
                format!(
                    "{} {}/{}",
                    copy("Syncing history", "正在回溯历史"),
                    p.completed,
                    p.total
                )
            } else {
                s().garmin_syncing.to_owned()
            }
        }
        SyncState::Failed(Failure::KeyRejected) => s().garmin_key_rejected.to_owned(),
        SyncState::Failed(Failure::RateLimited) => copy(
            "Garmin rate limit reached. Showing saved data.",
            "触发 Garmin 限流，显示已保存的数据。",
        )
        .to_owned(),
        SyncState::Failed(Failure::Network) => s().garmin_network.to_owned(),
        SyncState::Failed(Failure::Unreadable) => s().garmin_unreadable.to_owned(),
        SyncState::Idle => String::new(),
    }
}

/// Hairline-divided rows of flat metric tiles.
fn metrics(
    day: impl Fn() -> GarminDay + Copy + 'static,
    selected: impl Fn() -> Day + Copy + 'static,
) -> impl IntoElement {
    let dash = || "—".to_owned();
    let stacked = || font_scale() > 1.2 || window().width.0 < 340.0;
    let divider = move || {
        view()
            .w(px(HAIRLINE))
            .my(px(10.0))
            .mx(px(4.0))
            .style_when(stacked, |s| {
                s.w_full().h(px(HAIRLINE)).my(px(0.0)).mx(px(0.0))
            })
            .bg(color::LINE)
    };
    let row = move |a: AnyElement, b: AnyElement| {
        view()
            .flex_row()
            .items_stretch()
            .style_when(stacked, |s| s.flex_col())
            .child(a)
            .child(divider())
            .child(b)
    };
    view()
        .child(hairline(0.0))
        .child(when(
            move || day().total_burned_kcal().is_some() || has_burn_breakdown(&day()),
            move || {
                view()
                    .child(tile(
                        Icon::Flame,
                        || s().total_burn,
                        move || burn_value(day().total_burned_kcal()),
                        move || {
                            let burned = day().total_burned_kcal()?;
                            let intake = meals::summary(selected());
                            if intake.meals == 0 {
                                return None;
                            }
                            let net = (intake.total.kcal - f64::from(burned)).round();
                            let sign = if net < 0.0 {
                                "−"
                            } else if net > 0.0 {
                                "+"
                            } else {
                                ""
                            };
                            Some(format!(
                                "{} · {sign}{} {}",
                                copy("Intake − burn", "摄入与消耗净差"),
                                format::kcal(net.abs()),
                                s().kcal
                            ))
                        },
                        stacked,
                    ))
                    .child(when(
                        move || has_burn_breakdown(&day()),
                        move || {
                            row(
                                tile(
                                    Icon::Steps,
                                    || s().active_burn,
                                    move || burn_value(day().active_burned_kcal),
                                    || None,
                                    stacked,
                                ),
                                tile(
                                    Icon::Pulse,
                                    || s().resting_burn,
                                    move || burn_value(day().resting_burned_kcal),
                                    || None,
                                    stacked,
                                ),
                            )
                        },
                    ))
                    .child(hairline(0.0))
            },
        ))
        .child(row(
            tile(
                Icon::Moon,
                || s().sleep,
                move || {
                    day()
                        .sleep_seconds
                        .map(|v| s().sleep_time(v))
                        .unwrap_or_else(dash)
                },
                move || day().sleep_score.map(|v| s().sleep_score(v)),
                stacked,
            ),
            tile(
                Icon::Pulse,
                || s().hrv,
                move || day().hrv_ms.map(|v| format!("{v} ms")).unwrap_or_else(dash),
                move || day().hrv_status.map(|v| hrv_status(&v)),
                stacked,
            ),
        ))
        .child(hairline(0.0))
        .child(row(
            tile(
                Icon::Heart,
                || s().resting_hr,
                move || {
                    day()
                        .resting_hr
                        .map(|v| format!("{v} bpm"))
                        .unwrap_or_else(dash)
                },
                || None,
                stacked,
            ),
            tile(
                Icon::Bolt,
                || s().body_battery,
                move || {
                    day()
                        .body_battery_high
                        .map(|v| v.to_string())
                        .unwrap_or_else(dash)
                },
                || None,
                stacked,
            ),
        ))
        .child(hairline(0.0))
        .child(row(
            tile(
                Icon::Steps,
                || s().steps,
                move || {
                    day()
                        .steps
                        .map(|v| format::kcal(f64::from(v)))
                        .unwrap_or_else(dash)
                },
                || None,
                stacked,
            ),
            tile(
                Icon::Watch,
                || s().stress,
                move || day().stress_avg.map(|v| v.to_string()).unwrap_or_else(dash),
                || None,
                stacked,
            ),
        ))
        .child(hairline(0.0))
}

fn has_burn_breakdown(day: &GarminDay) -> bool {
    day.active_burned_kcal.is_some() || day.resting_burned_kcal.is_some()
}

fn burn_value(value: Option<u32>) -> String {
    value.map_or_else(
        || "—".to_owned(),
        |kcal| format!("{} {}", format::kcal(f64::from(kcal)), s().kcal),
    )
}

/// Garmin's HRV status words, readable.
fn hrv_status(status: &str) -> String {
    let mut words = status.to_lowercase().replace('_', " ");
    if let Some(first) = words.get(..1) {
        words = first.to_uppercase() + &words[1..];
    }
    words
}

fn tile(
    glyph: Icon,
    label: fn() -> &'static str,
    value: impl Fn() -> String + Copy + 'static,
    detail: impl Fn() -> Option<String> + Copy + 'static,
    stacked: impl Fn() -> bool + Copy + 'static,
) -> AnyElement {
    view()
        .flex_1()
        .min_w(px(0.0))
        .style_when(stacked, |s| s.flex_grow(0.0).basis(auto()))
        .gap(px(5.0))
        .px(px(6.0))
        .py(px(12.0))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(icon(glyph, 15.0, color::MUTED))
                .child(
                    text(label)
                        .typo(Type::Label)
                        .text_color(color::MUTED)
                        .number_of_lines(1),
                ),
        )
        .child(
            text(value)
                .typo(Type::Figure)
                .tabular_nums()
                .text_color(color::INK)
                .number_of_lines(1),
        )
        .child(when(
            move || detail().is_some(),
            move || {
                text(move || detail().unwrap_or_default())
                    .typo(Type::Caption)
                    .tabular_nums()
                    .text_color(color::MUTED)
            },
        ))
        .into_element()
}
