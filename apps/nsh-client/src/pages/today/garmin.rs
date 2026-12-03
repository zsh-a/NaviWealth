//! What Garmin measured today in full: last night's sleep, HRV, resting
//! heart rate, Body Battery, steps, stress and calories burned. A failed
//! update keeps the last data and says so.

use navi_health::garmin::GarminDay;
use nsh_core::prelude::*;

use crate::{
    data::{
        clock,
        garmin::{self, Failure, SyncState},
        tasks,
    },
    domain::format,
    i18n::{s, statement_import::copy},
    pages::home::Sheets,
    ui::{
        Btn, Icon, Size, Type, Typo, color,
        feedback::{Tone, badge},
        icon,
        sheet::sheet_header,
        surface::{HAIRLINE, hairline},
    },
};

/// Today's Garmin data in full, opened from a Garmin vital.
pub fn garmin_sheet() -> impl IntoElement {
    let sheets = Sheets::get();
    let summary = computed(|| garmin::on(clock::today()));
    let syncing = move || garmin::sync_state() == SyncState::Syncing;
    let failed = move || matches!(garmin::sync_state(), SyncState::Failed(_));
    view()
        .gap_4()
        .child(sheet_header(
            || s().garmin.into(),
            Some(Box::new(|| {
                let st = status();
                if !st.is_empty() {
                    return st.into();
                }
                if let Some(ms) = garmin::last_sync_ms() {
                    let day = clock::day_of(ms);
                    let time = clock::time_label(ms);
                    return format!(
                        "{} · {} {time}",
                        s().long_date(clock::today()),
                        s().short_date(day)
                    )
                    .into();
                }
                s().long_date(clock::today()).into()
            })),
            || s().close.into(),
            move || sheets.garmin.set(false),
        ))
        .child(when(failed, || {
            badge(status, Tone::Danger, Some(Icon::Alert))
        }))
        .child(
            when(
                move || summary.with(Option::is_some),
                move || metrics(move || summary.get().unwrap_or_default()),
            )
            .otherwise(|| {
                text(|| s().garmin_no_data)
                    .typo(Type::Subhead)
                    .text_color(color::MUTED)
            }),
        )
        .child(when(garmin::connected, move || {
            Btn::secondary()
                .size(Size::Small)
                .icon(Icon::Refresh)
                .label(move || {
                    if failed() {
                        s().try_again.into()
                    } else {
                        copy("Sync now", "立即同步").into()
                    }
                })
                .busy(syncing)
                .on_press(|| {
                    tasks::spawn_app(garmin::refresh(true));
                })
                .self_start()
        }))
}

fn status() -> String {
    match garmin::sync_state() {
        SyncState::Syncing => s().garmin_syncing.to_owned(),
        SyncState::Failed(Failure::KeyRejected) => s().garmin_key_rejected.to_owned(),
        SyncState::Failed(Failure::Network) => s().garmin_network.to_owned(),
        SyncState::Failed(Failure::Unreadable) => s().garmin_unreadable.to_owned(),
        SyncState::Idle => String::new(),
    }
}

/// Hairline-divided rows of flat metric tiles.
fn metrics(day: impl Fn() -> GarminDay + Copy + 'static) -> impl IntoElement {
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
                        || None,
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
                    .number_of_lines(1)
            },
        ))
        .into_element()
}
