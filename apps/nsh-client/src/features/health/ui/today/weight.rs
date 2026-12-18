//! Correcting or deleting an existing day's weight, in a sheet.

use std::rc::Rc;

use nsh_core::prelude::*;

use crate::{
    features::{
        health::{body_metrics, measurements, weights},
        settings::preferences as settings,
    },
    i18n::{
        format::{field_number, parse_number},
        s,
    },
    ui::{
        Btn, Type, Typo, color,
        field::{note, solo_number},
        sheet::{SheetMode, retained, sheet_back, sheet_close, task_dismiss, task_sheet},
        toast::show_toast,
    },
};
use navi_health::{
    bodycomp,
    meal::Day,
    weight::records::{rounded, valid_kg},
};

/// What the day already knows beyond the number: a scale estimate's three
/// shares, and the BMI of the weight as typed (or as kept).
fn scale_details(day: Day, typed: impl Fn() -> Option<f64> + Copy + 'static) -> impl IntoElement {
    let unchanged = move || {
        weights::on(day)
            .zip(typed())
            .is_some_and(|(entry, kg)| entry.kg == rounded(kg))
    };
    let estimate = move || {
        if !unchanged() {
            return None;
        }
        let saved = body_metrics::on(day).map(|entry| entry.metrics);
        measurements::evidence_snapshot().composition(day, saved)
    };
    let bmi_text = move || -> Option<String> {
        let kg = typed()
            .or_else(|| weights::on(day).map(|entry| entry.kg))
            .filter(|kg| valid_kg(*kg))?;
        let frozen = unchanged()
            .then(|| measurements::measurement_on(day))
            .flatten();
        let bmi = frozen.map_or_else(
            || settings::height_cm().and_then(|height| bodycomp::bmi(kg, height)),
            |m| m.summary().bmi,
        )?;
        Some(format!("{} {bmi:.1}", s().bmi))
    };
    when(
        move || estimate().is_some() || bmi_text().is_some(),
        move || {
            view()
                .gap_1()
                .child(when(
                    move || estimate().is_some(),
                    move || {
                        let metrics = estimate().unwrap();
                        text(format!(
                            "{} · {} {:.1}% · {} {:.1}% · {} {:.1}%",
                            s().scale_estimate,
                            s().body_fat,
                            metrics.body_fat_percent,
                            s().muscle,
                            metrics.muscle_percent,
                            s().water,
                            metrics.water_percent,
                        ))
                        .typo(Type::Subhead)
                        .tabular_nums()
                        .text_color(color::muted())
                        .number_of_lines(2)
                        .into_element()
                    },
                ))
                .child(when(
                    move || bmi_text().is_some(),
                    move || {
                        text(move || bmi_text().unwrap_or_default())
                            .text_center()
                            .typo(Type::Subhead)
                            .tabular_nums()
                            .text_color(color::muted())
                            .into_element()
                    },
                ))
        },
    )
}

/// Logs a new day's weight or corrects an existing one, in a sheet.
pub fn weight_editor(open: Signal<Option<Day>>, overview: Signal<Option<Day>>) -> impl IntoElement {
    retained(
        move || open.get(),
        move |day| editor(day, open, overview).into_element(),
    )
}

fn editor(day: Day, open: Signal<Option<Day>>, overview: Signal<Option<Day>>) -> impl IntoElement {
    let existing = weights::on(day);
    let start = existing
        .as_ref()
        .map(|entry| field_number(entry.kg))
        .unwrap_or_default();
    let initial = stored(start.clone());
    let value = signal(start);
    let asking = signal(false);
    let close = move |whole: bool| {
        dismiss_keyboard();
        open.set(None);
        if whole {
            overview.set(None);
        }
    };
    let dirty = move || value.with_untracked(|v| initial.with(|start| v != start));
    let leave = move |whole: bool| {
        if dirty() {
            crate::ui::feedback::confirm_discard(asking, move || close(whole));
        } else {
            close(whole);
        }
    };
    task_dismiss(move || leave(true));
    let write_error = signal(None);
    let attempted = signal(false);
    let parsed = move || value.with(|v| parse_number(v));
    let error = move || attempted.get() && !parsed().is_some_and(valid_kg);
    let save = move || {
        if open.get_untracked() != Some(day) || asking.get_untracked() {
            return false;
        }
        attempted.set(true);
        if let Some(kg) = untracked(parsed).filter(|kg| valid_kg(*kg)) {
            if weights::set(day, kg) {
                close(false);
                return true;
            }
            write_error.set(Some(s().error_transaction_storage));
        }
        false
    };
    let nested = overview.get_untracked().is_some();
    let header = view()
        .flex_row()
        .items_center()
        .gap_3()
        .child(nested.then(|| sheet_back(|| s().back.into(), move || leave(false))))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(
                    text(move || {
                        if existing.is_some() {
                            s().edit_weight
                        } else {
                            s().log_weight
                        }
                    })
                    .typo(Type::Title)
                    .text_color(color::ink())
                    .role(AccessibilityRole::Header),
                )
                .child(
                    text(move || s().short_date(day))
                        .typo(Type::Subhead)
                        .text_color(color::muted()),
                ),
        )
        .child((!nested).then(|| sheet_close(|| s().close.into(), move || leave(false))));
    let kg_focus = crate::ui::sheet::initial_focus();
    let body = view()
        .gap_2()
        .child(solo_number(
            value,
            || "kg",
            || s().weight,
            kg_focus,
            error,
            save,
        ))
        .child(note(
            move || {
                if error() {
                    Some(s().error_weight.into())
                } else {
                    write_error.get().map(Into::into)
                }
            },
            || true,
        ))
        .child(scale_details(day, move || value.with(|v| parse_number(v))));
    let actions = Btn::primary()
        .label(|| s().save_weight.into())
        .on_save(save);
    task_sheet(
        move || open.get().is_some(),
        move || leave(false),
        || SheetMode::Compact,
        header,
        body,
        actions,
    )
}

pub(super) fn undo_weight(weight: navi_health::weight::records::Weight) {
    match weights::restore_removed(weight) {
        Ok(true) => {}
        Ok(false) => show_toast(
            crate::i18n::catalog::copy(
                "This weight has changed. Your newer measurement was kept.",
                "体重记录已更改，已保留较新的测量。",
            ),
            None,
        ),
        Err(error) => {
            log::error!("weight undo: {error}");
            show_toast(
                s().error_transaction_restore,
                Some((s().try_again.into(), Rc::new(move || undo_weight(weight)))),
            )
        }
    }
}
