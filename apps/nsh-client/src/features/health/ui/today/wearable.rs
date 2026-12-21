//! Native photos and read-only metrics for a saved wearable observation. The optional native
//! extension owns the dashboard, trends, date stepping and sync controls.

use navi_health::wearable::WearableDay;
use nsh_core::prelude::*;

use crate::{
    features::health::{meals, wearable},
    i18n::{format, s, statement_import::copy},
    infrastructure::clock,
    ui::{
        Icon, Type, Typo, color, icon,
        sheet::{SheetMode, retained, sheet_header, task_sheet},
        surface::{HAIRLINE, hairline},
    },
};
use navi_health::meal::Day;

/// Exact saved day, available when the optional provider cannot render.
pub fn wearable_sheet(active: Signal<Option<Day>>) -> impl IntoElement {
    // Keep the exact saved-record receipt on the shell overlay host.
    retained(
        move || active.get().map(|_| ()),
        move |_| wearable_panel(active).into_element(),
    )
}
fn wearable_panel(active: Signal<Option<Day>>) -> impl IntoElement {
    let day = computed(move || active.get().unwrap_or_else(clock::today));
    let summary = computed(move || wearable::on(day.get()));
    let header = sheet_header(
        || s().garmin.into(),
        Some(Box::new(move || s().long_date(day.get()).into())),
        || s().close.into(),
        move || active.set(None),
    );
    let body = view()
        .gap_3()
        .child(
            when(
                move || summary.with(Option::is_some),
                move || metrics(move || summary.get().unwrap_or_default(), move || day.get()),
            )
            .otherwise(|| {
                text(|| s().garmin_no_data)
                    .typo(Type::Subhead)
                    .text_color(color::muted())
            }),
        )
        .child(dynamic(move || {
            wearable::selected_source()
                .filter(|_| summary.with(Option::is_some))
                .map(|source| {
                    crate::features::records::ui::gallery::editor(
                        "garmin",
                        format!("{source}:{}", day.get()),
                    )
                })
        }))
        .child(record_extensions(active));
    task_sheet(
        move || active.with(Option::is_some),
        move || active.set(None),
        || SheetMode::Detail,
        header,
        body,
        view(),
    )
}

fn record_extensions(active: Signal<Option<Day>>) -> AnyElement {
    when(
        move || active.with(Option::is_some),
        move || {
            crate::features::extensions::ui::extension_surfaces::record_slot_for(
                move || navi_extensions::Scope::Garmin {
                    day: active.get().unwrap_or_else(clock::today).to_string(),
                },
                move || {
                    active
                        .try_get()
                        .flatten()
                        .is_some_and(|day| wearable::on(day).is_some())
                },
            )
        },
    )
    .into_element()
}

/// Hairline-divided rows of flat metric tiles.
fn metrics(
    day: impl Fn() -> WearableDay + Copy + 'static,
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
            .bg(color::line())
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

fn has_burn_breakdown(day: &WearableDay) -> bool {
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
                .child(icon(glyph, 15.0, color::muted()))
                .child(
                    text(label)
                        .typo(Type::Label)
                        .text_color(color::muted())
                        .number_of_lines(1),
                ),
        )
        .child(
            text(value)
                .typo(Type::Figure)
                .tabular_nums()
                .text_color(color::ink())
                .number_of_lines(1),
        )
        .child(when(
            move || detail().is_some(),
            move || {
                text(move || detail().unwrap_or_default())
                    .typo(Type::Caption)
                    .tabular_nums()
                    .text_color(color::muted())
            },
        ))
        .into_element()
}
