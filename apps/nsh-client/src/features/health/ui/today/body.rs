//! A compact, dated body summary, with composition disclosed on demand.

use nsh_core::prelude::*;

use crate::{
    features::{
        health::weights, review::today_projection::snapshot_for, settings::preferences as settings,
    },
    i18n::{catalog::copy, s},
    infrastructure::clock,
    shell::components::detail_kit,
    ui::{
        Btn, Icon, IconBtn, Type, Typo, color,
        sheet::{SheetMode, task_sheet},
        surface::disclosure,
        toast::show_toast,
    },
};
use navi_health::{meal::Day, weight::records::Weight};

pub(crate) fn log_weight() {
    crate::shell::home::health_sheets()
        .weight
        .set(Some(crate::infrastructure::clock::today()));
}

/// Only enabled measurement providers can open a scale. The extension still
/// owns Bluetooth, the reading preview and explicit save confirmation.
pub(super) fn scale_links(close: impl Fn() + Copy + 'static) -> impl IntoElement {
    use crate::extension_host as extensions;
    use navi_extensions::{Permission, Slot};
    dynamic(move || {
        let links = extensions::installed()
            .into_iter()
            .filter(|ext| {
                ext.enabled
                    && ext.manifest().ble.is_some()
                    && ext.manifest().slots.contains(&Slot::ExtensionPage)
                    && ext.granted.contains(&Permission::UseBle)
                    && ext.granted.contains(&Permission::WriteMeasurementDrafts)
                    && extensions::dependencies_available(&ext.manifest().id)
            })
            .collect::<Vec<_>>();
        if links.is_empty() {
            return view().into_element();
        }
        let single = links.len() == 1;
        view()
            .test_id("weight-scales")
            .children(links.into_iter().map(move |ext| {
                let id = ext.manifest().id.clone();
                let label = if single {
                    copy("Connect scale", "连接体脂秤").to_owned()
                } else {
                    ext.manifest().name.clone()
                };
                crate::ui::surface::row_button(move || {
                    close();
                    if let Err(problem) = crate::shell::nav::open_extension_root(&id) {
                        show_toast(problem, None);
                    }
                })
                .min_h(px(48.))
                .child(
                    text(label)
                        .typo(Type::Callout)
                        .text_color(color::accent_ink()),
                )
            }))
            .into_element()
    })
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
    let tools = crate::features::records::ui::detail::RecordTools::new("weight", day.to_string());
    let header = tools.header(
        || s().weight.into(),
        move || {
            data.get()
                .map(|d| {
                    if d.weight.logged_at_ms > 0 {
                        format!(
                            "{} {}",
                            s().short_date(day),
                            clock::occurrence_label(d.weight.occurrence, d.weight.logged_at_ms)
                        )
                    } else {
                        s().short_date(day)
                    }
                })
                .unwrap_or_default()
                .into()
        },
        Some(
            IconBtn::new(Icon::Pencil, || s().edit_weight.into())
                .on_press(move || weight_open.set(Some(day))),
        ),
        close,
    );
    let body = dynamic(move || {
        let Some(d) = data.get() else {
            return view().into_element();
        };
        let source = if d.metrics.is_some() {
            s().scale_estimate
        } else if d.measurement.is_some() {
            copy("Scale · weight only", "体脂秤 · 仅体重")
        } else {
            copy("Recorded weight", "已记录体重")
        };
        let mut facts = Vec::new();
        if let Some(bmi) = d.bmi {
            facts.push((s().bmi.to_owned(), format!("{bmi:.1}")));
        }
        if let Some(metrics) = &d.metrics {
            for (label, percent) in [
                (s().body_fat, metrics.body_fat_percent),
                (s().muscle, metrics.muscle_percent),
                (s().water, metrics.water_percent),
            ] {
                facts.push((label.to_owned(), format!("{percent:.1}%")));
            }
        }
        if let Some(algorithm) = d.measurement.as_ref().and_then(|m| m.algorithm()) {
            let name = crate::features::health::measurements::algorithm_name(algorithm);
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
            .child(
                view()
                    .flex_row()
                    .items_baseline()
                    .gap_2()
                    .child(
                        text(s().kg(d.weight.kg))
                            .typo(Type::Display)
                            .tabular_nums()
                            .text_color(color::ink()),
                    )
                    .child(text("kg").typo(Type::Headline).text_color(color::muted())),
            )
            .child(
                text(change.map_or_else(|| source.to_owned(), |c| format!("{source} · {c}")))
                    .typo(Type::Subhead)
                    .text_color(color::muted()),
            )
            .child((!facts.is_empty()).then(|| detail_kit::facts("", facts)))
            .child(scale_links(close))
            .child(d.measurement.as_ref().map(|measurement| {
                nsh_base::collapsible()
                    .open(more)
                    .gap_3()
                    .child(disclosure(more, || s().body_more.into()))
                    .content(provenance(measurement))
            }))
            .into_element()
    });
    let menu = move || {
        let delete = view()
            .gap_1()
            .child(when(
                move || error.get(),
                || {
                    text(|| s().error_transaction_delete)
                        .typo(Type::Caption)
                        .text_color(color::danger())
                },
            ))
            .child(detail_kit::menu_delete(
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
        view()
            .child(when(
                move || day < clock::today() && weights::on(clock::today()).is_none(),
                move || {
                    detail_kit::menu_row(
                        Btn::ghost()
                            .icon(Icon::Conversation)
                            .label(|| s().log_weight.into()),
                        move || {
                            close();
                            log_weight();
                        },
                    )
                },
            ))
            .child(delete)
    };
    task_sheet(
        move || body_open.get().is_some(),
        move || tools.back(close),
        || SheetMode::Detail,
        header,
        tools.body(
            view()
                .gap_3()
                .child(body)
                .child(record_extensions(day, body_open, weight_open)),
            menu,
            close,
        ),
        view(),
    )
}

fn record_extensions(
    day: Day,
    body_open: Signal<Option<Day>>,
    weight_open: Signal<Option<Day>>,
) -> AnyElement {
    crate::features::extensions::ui::extension_surfaces::record_slot(
        navi_extensions::Scope::Body {
            day: day.to_string(),
        },
        move || {
            body_open.try_get() == Some(Some(day))
                && weight_open.try_get() == Some(None)
                && weights::on(day).is_some()
        },
    )
}

/// Details are formatted from the original confirmed measurement, never
/// from today's profile or a different manual weight.
fn provenance(measurement: &navi_health::measurement::Measurement) -> View {
    let summary = measurement.summary();
    let masses = [
        (s().fat_mass, summary.fat_mass_kg),
        (s().fat_free_mass, summary.fat_free_mass_kg),
        (s().muscle_mass, summary.muscle_mass_kg),
        (s().water_mass, summary.water_mass_kg),
    ];
    view()
        .children(masses.into_iter().filter_map(|(label, mass)| {
            mass.map(|kg| detail_kit::fact(label, format!("{kg:.2} kg")))
        }))
        .child(
            measurement
                .resistance_ohm
                .map(|ohms| detail_kit::fact(s().resistance, format!("{ohms:.1} Ω"))),
        )
        .child(detail_kit::fact(
            s().measurement_profile,
            format!(
                "{} cm · {} {}",
                measurement.profile.height_cm,
                s().age_years,
                measurement.profile.age_years
            ),
        ))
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

pub(crate) fn request_delete(weight: Weight) -> Result<(), String> {
    let remove = weights::expected_removal(weight)
        .ok_or_else(|| s().error_transaction_changed.to_owned())?;
    crate::shell::record_actions::confirm_delete(async move {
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
