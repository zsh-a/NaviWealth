//! Rows shared by Today and Records: a meal led by its photo when it has
//! one, and a weight entry, separated by hairlines on the canvas. Without a photo, meals use the same leading footprint with the
//! semantic meal icon.

use navi_health::wearable::WearableDay;
use nsh_core::prelude::*;

use crate::{
    features::health::body_metrics,
    i18n::{format, s, statement_import::copy},
    infrastructure::{clock, photos},
    ui::{
        Icon, Type, Typo, color, icon, radius,
        surface::{hairline, row_button},
    },
};
use navi_health::{meal::Meal, weight::records::Weight};

use crate::features::health::ui::today::{meal_title, slot_name};

/// A row's thumbnail side.
pub const THUMB: f32 = 52.0;
/// Align timeline rows flush with the page gutter (soft press bleed extends outside).
pub const INSET: f32 = 0.0;
/// Soft horizontal bleed for flat canvas row press highlights.
pub const PRESS_BLEED: f32 = 8.0;
/// Where the text of a row with a leading footprint starts; its divider
/// starts here too, so hairlines underline text rather than icons.
pub fn text_inset(leading: f32) -> f32 {
    INSET + leading + 14.0
}

pub const ICON_COLUMN: f32 = 28.0;

/// What precedes a row's title: the time column, then the photo when there is one.
pub fn leading_width(has_photo: bool) -> f32 {
    if has_photo {
        TIME_COLUMN + 14.0 + THUMB
    } else {
        TIME_COLUMN
    }
}

/// The leading footprint of a row without a photo: its semantic icon, small
/// and quiet, so the column aligns without reading as a column of icons.
pub fn glyph(icon: Icon, width: f32, height: f32) -> View {
    view()
        .w(px(width))
        .h(px(height))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .child(crate::ui::icon(icon, 20.0, color::muted()))
}

/// V5 timeline marker: the record's time, then a dot on the day's line.
pub const TIME_COLUMN: f32 = 64.0;

pub fn time_marker(time: String) -> View {
    view()
        .w(px(TIME_COLUMN))
        .flex_shrink_0()
        .flex_row()
        .self_stretch()
        .child(
            // Preserve the locale's AM/PM suffix instead of ellipsizing it
            // inside a narrow timeline column at Android font scales.
            text(time.replace(' ', "\n"))
                .typo(Type::Caption)
                .tabular_nums()
                .text_color(color::muted())
                .w(px(48.0))
                .mt(px(3.0)),
        )
        .child(
            view()
                .w(px(12.0))
                .items_center()
                .child(
                    view()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .w(px(1.0))
                        .bg(color::line()),
                )
                .child(
                    view()
                        .mt(px(7.0))
                        .w(px(7.0))
                        .h(px(7.0))
                        .rounded_full()
                        .bg(color::ink()),
                ),
        )
}

/// The divider begins at the title of the following row.
pub fn divider(leading: f32) -> View {
    hairline(0.0).ml(px(leading))
}

/// A saved meal; pressing it opens it.
pub fn meal_row(meal: Meal, _leading: f32) -> impl IntoElement {
    let id = meal.id.clone();
    let total = meal.total();
    let label = format!(
        "{}, {} {}",
        meal_title(&meal),
        format::kcal(total.kcal),
        s().kcal
    );
    let photo = meal.photo.clone();
    row_button(move || crate::features::health::ui::meal_detail::open(id.clone()))
        .mx(px(-PRESS_BLEED))
        .px(px(INSET + PRESS_BLEED))
        .py(px(10.0))
        .rounded(px(radius::FIELD))
        .gap(px(14.0))
        .accessibility_label(move || Some(label.clone().into()))
        .child(time_marker(clock::occurrence_label(
            meal.occurrence,
            meal.logged_at_ms,
        )))
        .children(photo.map(|photo| thumbnail(photo).into_element()))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(3.0))
                .child(
                    text(meal_title(&meal))
                        .typo(Type::Headline)
                        .text_color(color::ink())
                        .number_of_lines(1),
                )
                .child(
                    text(slot_name(s(), meal.slot).to_owned())
                        .typo(Type::Subhead)
                        .tabular_nums()
                        .text_color(color::muted())
                        .number_of_lines(1),
                )
                .child(when(
                    || font_scale() > 1.2,
                    move || figure(format::kcal(total.kcal), s().kcal),
                )),
        )
        .child(when(
            || font_scale() <= 1.2,
            move || figure(format::kcal(total.kcal), s().kcal),
        ))
}

/// A weight entry; pressing it opens its body overview (when composition is
/// kept) or its editor directly.
pub fn weight_row(entry: Weight, open: impl Fn() + 'static) -> impl IntoElement {
    let kg = s().kg(entry.kg);
    let body_fat = body_metrics::on(entry.day)
        .map(|m| format!(" · {} {:.1}%", s().body_fat, m.metrics.body_fat_percent));
    let has_composition = body_fat.is_some();
    row_button(open)
        .mx(px(-PRESS_BLEED))
        .px(px(INSET + PRESS_BLEED))
        .py(px(10.0))
        .rounded(px(radius::FIELD))
        .gap(px(14.0))
        .accessibility_label({
            let label = format!("{}, {kg} kg", s().weight);
            move || Some(label.clone().into())
        })
        .child(glyph(Icon::Scale, ICON_COLUMN, 36.0))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(3.0))
                .child(
                    text(format!("{kg} kg"))
                        .typo(Type::Headline)
                        .tabular_nums()
                        .text_color(color::ink()),
                )
                .child(
                    text(format!(
                        "{} · {}{}",
                        s().weight,
                        clock::occurrence_label(entry.occurrence, entry.logged_at_ms),
                        body_fat.unwrap_or_default(),
                    ))
                    .typo(Type::Subhead)
                    .tabular_nums()
                    .text_color(color::muted()),
                ),
        )
        .child(has_composition.then(|| icon(Icon::ChevronRight, 15.0, color::faint())))
}

/// Compact summary of one day's wearable measurements; pressing opens its full sheet.
pub fn wearable_row(summary: WearableDay, open: impl Fn() + 'static) -> impl IntoElement {
    let mut primary = Vec::new();
    if let Some(secs) = summary.sleep_seconds {
        let mut sleep = format!("{} {}", s().sleep, s().sleep_time(secs));
        if let Some(score) = summary.sleep_score {
            sleep.push_str(&format!(" ({})", s().sleep_score(score)));
        }
        primary.push(sleep);
    }
    if let Some(rhr) = summary.resting_hr {
        primary.push(format!("{} {rhr} bpm", s().resting));
    }
    if let Some(hrv) = summary.hrv_ms {
        primary.push(format!("{} {hrv} ms", s().hrv));
    }

    let mut secondary = Vec::new();
    if let Some(bb) = summary.body_battery_high {
        secondary.push(format!("{} {bb}", copy("Battery", "电量")));
    }
    if let Some(steps) = summary.steps {
        secondary.push(format!("{} {}", s().steps, format::kcal(f64::from(steps))));
    }
    if let Some(burn) = summary.total_burned_kcal() {
        secondary.push(format!(
            "{} {} {}",
            copy("Burn", "消耗"),
            format::kcal(f64::from(burn)),
            s().kcal
        ));
    }
    if let Some(stress) = summary.stress_avg
        && secondary.len() < 3
    {
        secondary.push(format!("{} {stress}", s().stress));
    }

    let (line1, line2) = if primary.is_empty() {
        (secondary.join(" · "), String::new())
    } else {
        (primary.join(" · "), secondary.join(" · "))
    };
    let label = if line2.is_empty() {
        format!("{}, {}, {line1}", s().garmin, summary.day)
    } else {
        format!("{}, {}, {line1}, {line2}", s().garmin, summary.day)
    };
    row_button(open)
        .mx(px(-PRESS_BLEED))
        .px(px(INSET + PRESS_BLEED))
        .py(px(10.0))
        .rounded(px(radius::FIELD))
        .gap(px(14.0))
        .accessibility_label(move || Some(label.clone().into()))
        .child(glyph(Icon::Watch, ICON_COLUMN, 36.0))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(3.0))
                .child(
                    text(line1)
                        .typo(Type::Callout)
                        .font_weight(FontWeight::MEDIUM)
                        .tabular_nums()
                        .text_color(color::ink()),
                )
                .child((!line2.is_empty()).then(|| {
                    text(line2)
                        .typo(Type::Subhead)
                        .tabular_nums()
                        .text_color(color::muted())
                })),
        )
        .child(icon(Icon::ChevronRight, 15.0, color::faint()))
}

fn figure(value: String, unit: &'static str) -> impl IntoElement {
    view()
        .flex_row()
        .items_baseline()
        .gap(px(4.0))
        .child(
            text(value)
                .typo(Type::Headline)
                .tabular_nums()
                .text_color(color::ink()),
        )
        .child(text(unit).typo(Type::Caption).text_color(color::muted()))
}

/// The meal's photo; its well shows while the photo loads.
fn thumbnail(photo: String) -> impl IntoElement {
    let source = photos::resource(move || Some(photo.clone()), photos::MediaSize::Thumbnail);
    view()
        .size(px(THUMB))
        .rounded(px(radius::THUMB))
        .overflow_hidden()
        .bg(color::photo_well())
        .child(when(
            move || source.with(Option::is_some),
            move || {
                image(move || source.get().unwrap_or_else(|| "".into()))
                    .object_fit(ResizeMode::Cover)
                    .size(px(THUMB))
                    .accessibility_elements_hidden(true)
            },
        ))
}
