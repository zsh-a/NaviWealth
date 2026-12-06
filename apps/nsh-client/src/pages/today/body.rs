//! A compact, dated body summary, with composition disclosed on demand.

use nsh_core::prelude::*;

use crate::{
    data::{body_metrics, clock, scale, settings, weights},
    domain::{meal::Day, weight::Weight},
    i18n::{catalog::copy, s},
    pages::{detail_kit, home::Sheets},
    ui::{
        Icon, Type, Typo, color,
        figures::{Scale, stat},
        icon,
        sheet::{fitted_task_sheet, sheet_header},
        space,
        surface::{HAIRLINE, disclosure, row_button},
        toast::show_toast,
    },
};

#[derive(Clone, PartialEq)]
struct Snapshot {
    weight: Weight,
    metrics: Option<navi_health::bodycomp::BodyMetrics>,
    measurement: Option<navi_health::scale::Measurement>,
    bmi: Option<f64>,
}

/// Join only on the kept weight's day. A newer manual weight must never
/// borrow composition from an older measurement. Provenance freezes BMI's
/// height; manual weights use the current profile.
fn snapshot(day: Day) -> Option<Snapshot> {
    let weight = weights::latest_until(day)?;
    snapshot_for(weight)
}

fn snapshot_for(weight: Weight) -> Option<Snapshot> {
    // Read the mirror to track replacements, but trust frozen composition
    // only after its evidence validates against both persisted records.
    let legacy = body_metrics::on(weight.day).map(|entry| entry.metrics);
    let (metrics, measurement) = match scale::evidence_on(weight.day) {
        scale::MeasurementEvidence::Legacy => (legacy, None),
        scale::MeasurementEvidence::Confirmed(m) => (m.metrics.clone(), Some(m)),
        scale::MeasurementEvidence::Rejected => (None, None),
    };
    let bmi = measurement.as_ref().map_or_else(
        || settings::height_cm().and_then(|h| navi_health::bodycomp::bmi(weight.kg, h)),
        |m| m.summary().bmi,
    );
    Some(Snapshot {
        weight,
        metrics,
        measurement,
        bmi,
    })
}

/// Exact latest kept record for the native Today body action.
#[cfg(feature = "extensions")]
pub(crate) fn latest_body_day(day: Day) -> Option<Day> {
    weights::latest_until(day).map(|weight| weight.day)
}

/// Use the same exact-day evidence join as the native body card. No older
/// composition or current profile can replace a confirmed scale estimate.
#[cfg(feature = "extensions")]
pub(crate) fn today_body(day: Day) -> Option<navi_extensions::TodayBody> {
    let data = snapshot(day)?;
    Some(navi_extensions::TodayBody {
        day: data.weight.day.to_string(),
        kg: data.weight.kg,
        weekly_change_kg: weights::weekly_change(data.weight),
        bmi: data.bmi,
        body_fat_percent: data
            .metrics
            .as_ref()
            .map(|metrics| metrics.body_fat_percent),
    })
}

pub fn summary(day: impl Fn() -> Day + Copy + 'static) -> impl IntoElement {
    let sheets = Sheets::get();
    let data = computed(move || snapshot(day()));
    let value = move || data.with(|d| d.as_ref().map(|d| s().kg(d.weight.kg)));
    let date = move || {
        data.with(|d| match d.as_ref() {
            Some(d) if d.weight.day == day() => s().today.to_owned(),
            Some(d) if d.weight.day.0.year() != day().0.year() => d.weight.day.to_string(),
            Some(d) => s().short_date(d.weight.day),
            None => String::new(),
        })
    };
    let summary = row_button(move || {
        if let Some(record_day) = data.with(|d| d.as_ref().map(|d| d.weight.day)) {
            sheets.body.set(Some(record_day));
        } else {
            log_weight();
        }
    })
    .flex_col()
    .items_stretch()
    .px(px(space::CARD))
    .py_2()
    .gap_3()
    .rounded(px(crate::ui::radius::FIELD))
    .min_w(px(0.0))
    .accessibility_label(move || {
        let detail = value().map_or_else(
            || s().tap_to_log.to_owned(),
            |kg| format!("{kg} kg, {}", date()),
        );
        Some(format!("{}, {detail}", s().body_metrics).into())
    })
    .child(
        when(
            move || data.with(Option::is_some),
            move || {
                view()
                    .test_id("body-primary")
                    .flex_row()
                    .items_start()
                    .gap_3()
                    .style_when(|| font_scale() > 1.2, |s| s.flex_col())
                    .child(
                        view()
                            .flex_grow(2.0)
                            .basis(px(0.0))
                            .min_w(px(0.0))
                            .style_when(|| font_scale() > 1.2, |s| s.flex_grow(0.0).basis(auto()))
                            .gap_1()
                            .child(
                                text(|| s().weight)
                                    .typo(Type::Caption)
                                    .text_color(color::MUTED),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .items_baseline()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(stat(value, || "kg".into(), Scale::Tile))
                                    .child(
                                        text(move || {
                                            let mut parts = Vec::new();
                                            if data.with(|d| {
                                                d.as_ref().is_some_and(|d| d.weight.day < day())
                                            }) {
                                                parts.push(date());
                                            }
                                            if let Some(delta) = data.with(|d| {
                                                d.as_ref()
                                                    .and_then(|d| weights::weekly_change(d.weight))
                                            }) {
                                                parts.push(s().week_change(delta));
                                            }
                                            parts.join(" · ")
                                        })
                                        .typo(Type::Caption)
                                        .tabular_nums()
                                        .text_color(color::MUTED),
                                    ),
                            ),
                    )
                    .child(fact(
                        || s().body_fat,
                        move || {
                            data.with(|d| {
                                d.as_ref()
                                    .and_then(|d| d.metrics.as_ref())
                                    .map(|m| format!("{:.1}%", m.body_fat_percent))
                            })
                        },
                    ))
                    .child(fact(
                        || s().bmi,
                        move || {
                            data.with(|d| d.as_ref().and_then(|d| d.bmi).map(|v| format!("{v:.1}")))
                        },
                    ))
            },
        )
        .otherwise(|| {
            // Compact prompt before the first weight instead of three empty dashes.
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(icon(Icon::Plus, 16.0, color::ACCENT_INK))
                        .child(
                            text(|| s().tap_to_log)
                                .typo(Type::Subhead)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color::ACCENT_INK),
                        ),
                )
                .child(icon(Icon::ChevronRight, 16.0, color::FAINT))
        }),
    );
    view()
        .child(summary)
        .children(crate::scale::launch_button(|| {}).map(|button| {
            view()
                .px(px(space::CARD))
                .pb_2()
                .style_when(move || data.with(Option::is_some), |s| s.hidden())
                .accessibility_elements_hidden(move || data.with(Option::is_some))
                .child(button)
        }))
}

pub(crate) fn log_weight() {
    crate::pages::assistant::ask(crate::i18n::catalog::copy("My weight today: ", "今天体重 "));
}

fn fact(
    label: fn() -> &'static str,
    value: impl Fn() -> Option<String> + 'static,
) -> impl IntoElement {
    view()
        .flex_1()
        .min_w(px(0.0))
        .gap_1()
        .style_when(|| font_scale() > 1.2, |s| s.flex_grow(0.0).basis(auto()))
        .child(text(label).typo(Type::Caption).text_color(color::MUTED))
        .child(
            text(move || value().unwrap_or_else(|| "—".into()))
                .typo(Type::Figure)
                .tabular_nums()
                .text_color(color::INK),
        )
}

pub fn body_overview(
    day: Day,
    body_open: Signal<Option<Day>>,
    weight_open: Signal<Option<Day>>,
) -> impl IntoElement {
    let data = computed(move || weights::on(day).and_then(snapshot_for));
    let more = signal(false);
    let error = signal(false);
    let close = move || body_open.set(None);
    let header = sheet_header(|| s().body_metrics.into(), None, || s().back.into(), close);
    let body = dynamic(move || {
        let Some(d) = data.get() else {
            return view().into_element();
        };
        let date = if d.weight.logged_at_ms > 0 {
            format!(
                "{} · {}",
                s().long_date(day),
                clock::time_label(d.weight.logged_at_ms)
            )
        } else {
            s().long_date(day)
        };
        let source = if d.measurement.is_some() || d.metrics.is_some() {
            s().scale_estimate
        } else {
            copy("Recorded weight", "已记录体重")
        };
        let mut facts = vec![
            (
                s().body_fat.to_owned(),
                d.metrics
                    .as_ref()
                    .map(|m| format!("{:.1}%", m.body_fat_percent))
                    .unwrap_or_else(|| "—".into()),
            ),
            (
                s().bmi.to_owned(),
                d.bmi
                    .map(|v| format!("{v:.1}"))
                    .unwrap_or_else(|| "—".into()),
            ),
            (
                s().muscle.to_owned(),
                d.metrics
                    .as_ref()
                    .map(|m| format!("{:.1}%", m.muscle_percent))
                    .unwrap_or_else(|| "—".into()),
            ),
            (
                s().water.to_owned(),
                d.metrics
                    .as_ref()
                    .map(|m| format!("{:.1}%", m.water_percent))
                    .unwrap_or_else(|| "—".into()),
            ),
        ];
        if let Some(algorithm) = d.measurement.as_ref().and_then(|m| m.algorithm()) {
            let name = crate::scale::algorithm_name(algorithm);
            facts.push((
                s().scale_algorithm.to_owned(),
                if algorithm.experimental() {
                    format!("{name} · {}", s().algorithm_experimental)
                } else {
                    name.to_owned()
                },
            ));
        }
        if let Some(goal) = settings::goal_kg() {
            facts.push((
                s().goal_weight.to_owned(),
                format!("{} kg · {}", s().kg(goal), s().to_goal(d.weight.kg - goal)),
            ));
        }
        let change = weights::weekly_change(d.weight).map(|v| s().week_change(v));
        view()
            .gap_3()
            .child(detail_kit::identity(
                Icon::Scale,
                s().weight.to_owned(),
                date,
            ))
            .child(
                view()
                    .flex_row()
                    .items_baseline()
                    .gap_2()
                    .child(
                        text(s().kg(d.weight.kg))
                            .typo(Type::Display)
                            .tabular_nums()
                            .text_color(color::INK),
                    )
                    .child(text("kg").typo(Type::Headline).text_color(color::MUTED)),
            )
            .child(
                text(change.map_or_else(|| source.to_owned(), |c| format!("{source} · {c}")))
                    .typo(Type::Subhead)
                    .text_color(color::MUTED),
            )
            .child(
                view()
                    .flex_row()
                    .gap_2()
                    .style_when(|| font_scale() > 1.2, |s| s.flex_col())
                    .child(detail_kit::action(
                        Icon::Pencil,
                        || s().edit_weight.into(),
                        true,
                        move || weight_open.set(Some(day)),
                    ))
                    .child(when(
                        move || day < clock::today() && weights::on(clock::today()).is_none(),
                        move || {
                            detail_kit::action(
                                Icon::Conversation,
                                || s().log_weight.into(),
                                false,
                                move || {
                                    close();
                                    log_weight();
                                },
                            )
                        },
                    )),
            )
            .child(detail_kit::facts(copy("Details", "详情"), facts))
            .child(d.metrics.is_none().then(|| {
                text(|| s().body_missing)
                    .typo(Type::Subhead)
                    .text_color(color::MUTED)
            }))
            .child(d.measurement.is_some().then(|| {
                nsh_base::collapsible()
                    .open(more)
                    .gap_3()
                    .child(disclosure(more, || s().body_more.into()))
                    .content(provenance(move || {
                        data.with(|d| d.as_ref().and_then(|d| d.measurement.clone()))
                    }))
            }))
            .child(crate::scale::launch_button(close))
            .into_element()
    });
    let actions = view()
        .gap_1()
        .child(when(
            move || error.get(),
            || {
                text(|| s().error_transaction_delete)
                    .typo(Type::Caption)
                    .text_color(color::DANGER)
            },
        ))
        .child(detail_kit::delete_action(
            || s().delete_weight.into(),
            || false,
            move || {
                if let Some(removed) = weights::remove(day) {
                    close();
                    offer_undo(removed);
                } else {
                    error.set(true);
                }
            },
        ));
    fitted_task_sheet(
        move || body_open.get().is_some(),
        close,
        header,
        view()
            .gap_3()
            .child(body)
            .children(record_extensions(day, body_open, weight_open)),
        actions,
    )
}

fn record_extensions(
    day: Day,
    body_open: Signal<Option<Day>>,
    weight_open: Signal<Option<Day>>,
) -> Option<AnyElement> {
    #[cfg(feature = "extensions")]
    return Some(crate::ui::ext_view::record_slot(
        navi_extensions::Scope::Body {
            day: day.to_string(),
        },
        move || {
            body_open.try_get() == Some(Some(day))
                && weight_open.try_get() == Some(None)
                && weights::on(day).is_some()
        },
    ));
    #[cfg(not(feature = "extensions"))]
    {
        let _ = (day, body_open, weight_open);
        None
    }
}

/// Details are formatted from the original confirmed measurement, never
/// from today's profile or a different manual weight.
fn provenance(
    measurement: impl Fn() -> Option<navi_health::scale::Measurement> + Copy + 'static,
) -> impl IntoElement {
    view()
        .gap_4()
        .child(detail(
            || s().fat_mass,
            move || {
                measurement()
                    .and_then(|m| m.summary().fat_mass_kg)
                    .map(|v| format!("{v:.2} kg"))
            },
        ))
        .child(detail(
            || s().fat_free_mass,
            move || {
                measurement()
                    .and_then(|m| m.summary().fat_free_mass_kg)
                    .map(|v| format!("{v:.2} kg"))
            },
        ))
        .child(detail(
            || s().muscle_mass,
            move || {
                measurement()
                    .and_then(|m| m.summary().muscle_mass_kg)
                    .map(|v| format!("{v:.2} kg"))
            },
        ))
        .child(detail(
            || s().water_mass,
            move || {
                measurement()
                    .and_then(|m| m.summary().water_mass_kg)
                    .map(|v| format!("{v:.2} kg"))
            },
        ))
        .child(detail(
            || s().resistance,
            move || {
                measurement()
                    .and_then(|m| m.resistance_ohm)
                    .map(|v| format!("{v:.1} Ω"))
            },
        ))
        .child(detail(
            || s().measurement_profile,
            move || {
                measurement().map(|m| {
                    format!(
                        "{:.0} cm · {} {}",
                        m.profile.height_cm,
                        s().age_years,
                        m.profile.age_years
                    )
                })
            },
        ))
}

fn detail(
    label: fn() -> &'static str,
    value: impl Fn() -> Option<String> + 'static,
) -> impl IntoElement {
    view()
        .gap_1()
        .pb_3()
        .border_b(px(HAIRLINE))
        .border_color(color::LINE)
        .child(text(label).typo(Type::Caption).text_color(color::MUTED))
        .child(
            text(move || value().unwrap_or_else(|| "—".into()))
                .typo(Type::Headline)
                .tabular_nums()
                .text_color(color::INK),
        )
}

fn offer_undo(removed: Weight) {
    show_toast(
        s().weight_deleted,
        Some((
            s().undo.into(),
            std::rc::Rc::new(move || super::weight::undo_weight(removed)),
        )),
    );
}

#[cfg(feature = "extensions")]
pub(crate) fn request_delete(weight: Weight) -> Result<(), String> {
    let remove = weights::expected_removal(weight)
        .ok_or_else(|| s().error_transaction_changed.to_owned())?;
    crate::pages::record_actions::confirm_delete(async move {
        let summary = format!("{} · {} kg", s().long_date(weight.day), s().kg(weight.kg));
        if crate::ui::confirm::destructive(
            s().delete_weight,
            summary,
            s().cancel,
            s().delete_weight,
        )
        .await
        {
            if let Some(removed) = remove() {
                offer_undo(removed);
            } else {
                show_toast(s().error_transaction_changed, None);
            }
        }
    });
    Ok(())
}
