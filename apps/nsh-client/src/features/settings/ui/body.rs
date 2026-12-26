//! Body profile and weight goals. Valid changes are kept as they are made.

use nsh_core::{element::NavPage, prelude::*};

use crate::features::settings::ui::kit::{form_section, page, section};

use crate::{
    features::settings::preferences as settings,
    i18n::{
        catalog::copy,
        format::{field_number, parse_number},
        s,
    },
    infrastructure::clock,
    shell::{nav, nav::Route, presentation, presentation::Task},
    ui::{
        Icon, Type, Typo, color,
        field::{choice_row, editing_input, inline_field, note},
        icon,
        segmented::{Segment, pill_segmented},
    },
};
use navi_health::{bodycomp::Sex, meal::Day, profile::AGE_RANGE};

/// Open the shared body profile from Settings or a measurement extension.
pub(crate) fn open_body_profile() {
    nav::push(Route::BodyProfile);
}

pub(super) fn title() -> &'static str {
    copy("Body profile & goals", "身体资料与健康目标")
}

pub(crate) fn profile_row() -> impl IntoElement {
    let is_complete = || {
        settings::height_cm().is_some()
            && settings::birth_date().is_some()
            && settings::age_years().is_some()
            && settings::sex().is_some()
    };
    let state = move || {
        if is_complete() {
            s().body_profile_complete
        } else {
            s().body_profile_incomplete
        }
    };
    let goals = computed(|| {
        let mut parts = Vec::new();
        if let Some(goal) = settings::goal() {
            parts.push(format!("{} kcal", field_number(goal)));
        }
        if let Some(kg) = settings::goal_kg() {
            parts.push(format!("{} kg", field_number(kg)));
        }
        parts.join(" · ")
    });
    crate::features::settings::ui::overview::entry_list_row(
        Icon::Profile,
        title,
        move || {
            let goals = goals.get();
            if goals.is_empty() {
                state().into()
            } else {
                goals
            }
        },
        color::muted,
        open_body_profile,
    )
    .accessibility_label(move || {
        let goals = goals.get();
        let mut label = format!("{}, {}", title(), state());
        if !goals.is_empty() {
            label.push_str(" · ");
            label.push_str(&goals);
        }
        Some(label.into())
    })
}

/// Profile fields are independent preferences; numeric goals reuse the
/// same explicit-save sheets as Today and Review.
pub(crate) fn body_profile_page() -> NavPage {
    page(
        title,
        crate::features::settings::ui::kit::groups()
            .child(
                view()
                    .gap_2()
                    .child(form_section(|| s().body_profile, profile_form()))
                    .child(
                        text(|| s().body_profile_note)
                            .typo(Type::Subhead)
                            .text_color(color::muted())
                            .px_2(),
                    ),
            )
            .child(section(
                || copy("Goals", "目标"),
                view()
                    .overflow_hidden()
                    .child(crate::features::settings::ui::overview::entry_list_row(
                        Icon::Target,
                        || s().daily_goal,
                        || {
                            settings::goal()
                                .map(|goal| format!("{} {}", field_number(goal), s().kcal))
                                .unwrap_or_else(|| s().goal_unset.into())
                        },
                        color::muted,
                        || presentation::present(Task::Goal),
                    ))
                    .child(crate::features::settings::ui::overview::row_divider())
                    .child(crate::features::settings::ui::overview::entry_list_row(
                        Icon::Scale,
                        || s().goal_weight,
                        || {
                            settings::goal_kg()
                                .map(|goal| format!("{} kg", field_number(goal)))
                                .unwrap_or_else(|| s().goal_unset.into())
                        },
                        color::muted,
                        || presentation::present(Task::WeightGoal),
                    )),
            )),
    )
}

fn profile_form() -> impl IntoElement {
    let height = signal(
        untracked(settings::height_cm)
            .map(|h| h.to_string())
            .unwrap_or_default(),
    );
    let birth_date = signal(
        untracked(settings::birth_date)
            .map(|date| date.to_string())
            .unwrap_or_default(),
    );
    let height_value = move || whole(&height, |v| settings::HEIGHT_RANGE.contains(v));
    let date_value = move || -> Result<Option<Day>, ()> {
        birth_date.with(|text| {
            if text.trim().is_empty() {
                return Ok(None);
            }
            text.parse::<Day>()
                .ok()
                .filter(|date| settings::age_on(*date, clock::today()).is_some())
                .map(Some)
                .ok_or(())
        })
    };
    let save_date = move || {
        if let Ok(date) = date_value() {
            settings::edit_or_notify(|s| s.birth_date = date);
        }
    };
    // Mid-typing ("1" on the way to "175") is not an error yet.
    let height_error = move || {
        height_value().is_err()
            && height.with(|t| t.trim().len() >= 3 || parse_number(t).is_none_or(|v| v > 230.0))
    };
    let date_error = move || date_value().is_err();
    view()
        .child(
            view()
                .gap_1()
                .child(
                    inline_field(
                        || s().height,
                        editing_input(height, move |_| {
                            if let Ok(height) = height_value() {
                                settings::edit_or_notify(|s| s.height_cm = height);
                            }
                        })
                        .keyboard_type(nsh_core::element::KeyboardType::Decimal)
                        .tabular_nums(),
                        Some(
                            text("cm")
                                .typo(Type::Body)
                                .text_color(color::muted())
                                .into_element(),
                        ),
                    )
                    .style_when(height_error, |s| s.border_color(color::danger())),
                )
                .child(note(
                    move || height_error().then(|| s().error_height.into()),
                    height_error,
                )),
        )
        .child(
            view()
                .gap_1()
                .child(
                    inline_field(
                        || s().birth_date,
                        editing_input(birth_date, move |_| save_date())
                            .placeholder("YYYY-MM-DD")
                            .tabular_nums(),
                        Some(
                            view()
                                .flex_row()
                                .items_center()
                                .child(
                                    text(move || {
                                        date_value()
                                            .ok()
                                            .flatten()
                                            .and_then(|date| settings::age_on(date, clock::today()))
                                            .map(|age| {
                                                copy("Age %{n}", "%{n} 岁")
                                                    .replace("%{n}", &age.to_string())
                                            })
                                            .unwrap_or_default()
                                    })
                                    .typo(Type::Subhead)
                                    .text_color(color::muted()),
                                )
                                .child(birth_date_picker(birth_date, save_date))
                                .into_element(),
                        ),
                    )
                    .style_when(date_error, |s| s.border_color(color::danger())),
                )
                .child(note(
                    move || date_error().then(|| s().error_birth_date.into()),
                    date_error,
                )),
        )
        .child(
            choice_row(
                || s().sex,
                pill_segmented(
                    vec![
                        Segment::new(Some(Sex::Male), || s().male.into()),
                        Segment::new(Some(Sex::Female), || s().female.into()),
                    ],
                    settings::sex,
                    |sex| settings::edit_or_notify(|s| s.sex = sex),
                ),
            )
            .border_b(px(0.0)),
        )
}

/// An empty calendar is anchored to the latest valid birth-date month,
/// without preselecting or saving any date. ISO entry remains available.
fn birth_date_picker(date: Signal<String>, save: impl Fn() + Copy + 'static) -> impl IntoElement {
    use crate::ui::date_picker::{Limits, Picker, sheet};
    let open = signal(false);
    let today = clock::today();
    // The birthday at which a person turns one year older than the
    // maximum is excluded, including when the boundary falls on Feb 29.
    let years_ago = |years: u16| {
        Day(today
            .0
            .saturating_sub(jiff::Span::new().years(i64::from(years))))
    };
    let latest = years_ago(*AGE_RANGE.start());
    let earliest = years_ago(*AGE_RANGE.end() + 1).plus_days(1);
    let state = Picker::new(None, latest);
    view()
        .child(
            nsh_base::button()
                .accessibility_label(|| Some(s().pick_birth_date.into()))
                .size(px(48.0))
                .items_center()
                .justify_center()
                .active(|s| s.bg(color::sunken()))
                .rounded(px(12.0))
                .child(icon(Icon::Calendar, 20.0, color::ink()))
                .on_press(move || {
                    dismiss_keyboard();
                    let current = date
                        .get_untracked()
                        .parse::<Day>()
                        .ok()
                        .filter(|day| settings::age_on(*day, clock::today()).is_some());
                    state.reset(current, latest);
                    if current.is_none() {
                        state.start_with_year();
                    }
                    open.set(true);
                }),
        )
        .child(sheet(
            open,
            || s().birth_date.into(),
            state,
            Limits {
                earliest: Some(earliest),
                latest: Some(latest),
                include_year: true,
                ..Default::default()
            },
            None,
            move |day| {
                date.set(day.to_string());
                save();
            },
        ))
}

/// The whole number in `text`, or `None` when empty; `Err` when it is not a
/// whole number in range.
fn whole(text: &Signal<String>, in_range: impl Fn(&u16) -> bool) -> Result<Option<u16>, ()> {
    text.with(|text| {
        if text.trim().is_empty() {
            return Ok(None);
        }
        parse_number(text)
            .filter(|value| (1.0..=u16::MAX as f64).contains(value))
            .and_then(|value| {
                let whole = value.floor();
                (whole == value).then_some(whole as u16)
            })
            .filter(|value| in_range(value))
            .map(Some)
            .ok_or(())
    })
}
