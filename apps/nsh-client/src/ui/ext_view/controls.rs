//! Native widgets for typed extension settings. Previews disclose their
//! values without an active target; mounted controls can only change one
//! accepted private key through the host.
use navi_extensions::{Control, ControlSpec, ControlValue, Scope, Slot};
use nsh_base::{CalendarEntry, CalendarItemKind, DateTime, PickedDate, date_picker};
use nsh_core::prelude::*;

use crate::{
    data::extensions::{ControlTarget, set_control},
    i18n::{catalog::copy, s},
    ui::{
        Btn, Icon, IconBtn, Size, Type, Typo, Variant, color,
        field::{field, text_input},
        icon,
        surface::row_button,
        toggle::bound_switch,
    },
};

#[derive(Clone)]
pub(super) struct Mount {
    pub id: String,
    pub slot: Slot,
    pub scope: Scope,
    pub ticket: u64,
    pub action_owner: Option<crate::data::extensions::ActionOwner>,
}

fn commit(target: &ControlTarget, next: ControlValue, error: Signal<Option<String>>) {
    error.set(None);
    if let Err(problem) = set_control(target, next) {
        announce_for_accessibility(problem.clone());
        error.try_set(Some(problem));
    }
}

fn value_text(control: &Control) -> String {
    match (&control.spec, &control.value) {
        (ControlSpec::Chips { options }, ControlValue::Text(current)) => options
            .iter()
            .find(|opt| &opt.value == current)
            .map_or_else(|| current.clone(), |opt| opt.label.clone()),
        (ControlSpec::Stepper { unit, .. }, ControlValue::Integer(current)) => unit
            .as_ref()
            .map_or_else(|| current.to_string(), |unit| format!("{current} {unit}")),
        (ControlSpec::Toggle, ControlValue::Bool(current)) => {
            if *current {
                copy("On", "开启").into()
            } else {
                copy("Off", "关闭").into()
            }
        }
        (_, ControlValue::Text(current)) => current.clone(),
        (_, ControlValue::Integer(current)) => current.to_string(),
        (_, ControlValue::Bool(current)) => current.to_string(),
    }
}

pub(super) fn render(control: &Control, mount: Option<&Mount>) -> AnyElement {
    let label = control.label.clone();
    let test_id = format!("extension-control-{}", control.key);
    let Some(mount) = mount else {
        return view()
            .test_id(&test_id)
            .min_h(px(44.0))
            .flex_row()
            .items_center()
            .gap_3()
            .child(
                text(label)
                    .typo(Type::Body)
                    .text_color(color::MUTED)
                    .flex_1()
                    .min_w(px(0.0)),
            )
            .child(
                text(value_text(control))
                    .typo(Type::Body)
                    .tabular_nums()
                    .text_color(color::INK)
                    .flex_shrink(1.0),
            )
            .into_element();
    };
    let target = ControlTarget::new(
        mount.id.clone(),
        mount.slot,
        mount.scope.clone(),
        mount.ticket,
        control.clone(),
    );
    let error = signal(None::<String>);
    let widget = match (&control.spec, &control.value) {
        (ControlSpec::Chips { options }, ControlValue::Text(value)) => view()
            .gap_2()
            .child(text(label.clone()).typo(Type::Body).text_color(color::INK))
            .child(
                view().flex_row().flex_wrap().gap_2().children(
                    options
                        .iter()
                        .map(|option| {
                            let selected = &option.value == value;
                            let opt = option.value.clone();
                            let target = target.clone();
                            let accessible = format!("{label}: {}", option.label);
                            row_button(move || {
                                commit(&target, ControlValue::Text(opt.clone()), error)
                            })
                            .accessibility_label(Some(accessible.into()))
                            .selected(selected)
                            .disabled(move || selected)
                            .min_h(px(44.0))
                            .px_3()
                            .py_2()
                            .rounded_full()
                            .border(px(0.5))
                            .border_color(if selected {
                                color::ACCENT
                            } else {
                                color::LINE_STRONG
                            })
                            .bg(if selected {
                                color::ACCENT_SOFT
                            } else {
                                AdaptiveColor::TRANSPARENT
                            })
                            .child(selected.then(|| icon(Icon::Check, 14.0, color::ACCENT_INK)))
                            .child(
                                text(option.label.clone()).typo(Type::Subhead).text_color(
                                    if selected {
                                        color::ACCENT_INK
                                    } else {
                                        color::INK
                                    },
                                ),
                            )
                        })
                        .collect::<Vec<_>>(),
                ),
            )
            .into_element(),
        (ControlSpec::Stepper { min, max, step, .. }, ControlValue::Integer(value)) => {
            let decrease = *value - *step;
            let increase = *value + *step;
            let can_decrease = decrease >= *min;
            let can_increase = increase <= *max;
            let decrease_target = target.clone();
            let increase_target = target.clone();
            let decrease_label = format!("{} {label}", copy("Decrease", "减少"));
            let increase_label = format!("{} {label}", copy("Increase", "增加"));
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .min_h(px(52.0))
                .style_when(
                    || font_scale() > 1.2 || window().width.0 < 340.0,
                    |s| s.flex_col().items_start(),
                )
                .child(
                    text(label)
                        .typo(Type::Body)
                        .text_color(color::INK)
                        .flex_1()
                        .min_w(px(0.0)),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .flex_shrink(0.0)
                        .child(
                            IconBtn::new(Icon::Minus, move || decrease_label.clone().into())
                                .variant(Variant::Secondary)
                                .disabled(move || !can_decrease)
                                .on_press(move || {
                                    commit(&decrease_target, ControlValue::Integer(decrease), error)
                                }),
                        )
                        .child(
                            text(value_text(control))
                                .typo(Type::Headline)
                                .tabular_nums()
                                .text_color(color::INK)
                                .text_center(),
                        )
                        .child(
                            IconBtn::new(Icon::Plus, move || increase_label.clone().into())
                                .variant(Variant::Secondary)
                                .disabled(move || !can_increase)
                                .on_press(move || {
                                    commit(&increase_target, ControlValue::Integer(increase), error)
                                }),
                        ),
                )
                .into_element()
        }
        (ControlSpec::Toggle, ControlValue::Bool(value)) => {
            let checked = *value;
            bound_switch(
                move || checked,
                move |next| commit(&target, ControlValue::Bool(next), error),
                move || label.clone().into(),
            )
            .into_element()
        }
        (ControlSpec::Date { min, max }, ControlValue::Text(value)) => date_control(
            label,
            value.clone(),
            min.clone(),
            max.clone(),
            target,
            error,
        )
        .into_element(),
        (ControlSpec::Text { max_chars, .. }, ControlValue::Text(current)) => {
            let draft = signal(current.clone());
            let descriptor = stored(control.clone());
            let initial = current.clone();
            let saved = initial.clone();
            let valid = move || {
                descriptor.with(|control| control.accepts(&ControlValue::Text(draft.get())))
            };
            let button_label = format!("{} {label}", copy("Save", "保存"));
            view()
                .gap_2()
                .child(field(label.clone(), text_input(draft).label(label)))
                .child(when(move || !valid(), {
                    let max = *max_chars;
                    move || {
                        text(format!(
                            "{} {max}",
                            copy(
                                "Use a valid single line, up to characters:",
                                "请输入有效单行文字，最多字符："
                            )
                        ))
                        .typo(Type::Caption)
                        .text_color(color::DANGER)
                    }
                }))
                .child(
                    Btn::tonal()
                        .size(Size::Small)
                        .label(move || button_label.clone().into())
                        .disabled(move || !valid() || draft.get() == saved)
                        .on_press(move || {
                            dismiss_keyboard();
                            commit(&target, ControlValue::Text(draft.get_untracked()), error);
                        }),
                )
                .into_element()
        }
        // Checked nodes cannot reach this branch; a read-only value is still
        // safer than constructing a control with the wrong primitive type.
        _ => text(value_text(control))
            .typo(Type::Body)
            .text_color(color::MUTED)
            .into_element(),
    };
    view()
        .test_id(&test_id)
        .gap_1()
        .child(widget)
        .child(when(
            move || error.get().is_some(),
            move || {
                text(move || error.get().unwrap_or_default())
                    .typo(Type::Caption)
                    .text_color(color::DANGER)
            },
        ))
        .into_element()
}

fn date_control(
    label: String,
    value: String,
    min: String,
    max: String,
    target: ControlTarget,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let min_day = min
        .parse::<jiff::civil::Date>()
        .expect("validated control minimum");
    let max_day = max
        .parse::<jiff::civil::Date>()
        .expect("validated control maximum");
    let shown = value.clone();
    let help = label.clone();
    field(
        label,
        date_picker()
            .accessibility_label(Some(help.into()))
            .value(DateTime::Single(
                nsh_base::Date::Single(value.parse().ok())
                    .start()
                    .and_then(|day| day.and_hms_opt(0, 0, 0)),
            ))
            .disabled_matcher(Some(nsh_base::Matcher::interval(
                min.parse().ok(),
                max.parse().ok(),
            )))
            .year_range(Some(nsh_base::YearRange::new(
                i32::from(min_day.year()),
                i32::from(max_day.year()),
            )))
            .first_day_of_week(|| {
                if s().week_start() == crate::domain::review::WeekStart::Monday {
                    1u32
                } else {
                    0u32
                }
            })
            .previous_accessibility_label(|| Some(s().previous_month.into()))
            .next_accessibility_label(|| Some(s().next_month.into()))
            .trigger(
                view()
                    .flex_row()
                    .min_h(px(48.0))
                    .px_3()
                    .items_center()
                    .gap_3()
                    .bg(color::SUNKEN)
                    .rounded(px(12.0))
                    .child(
                        text(shown)
                            .typo(Type::Body)
                            .tabular_nums()
                            .text_color(color::INK)
                            .flex_1(),
                    )
                    .child(icon(Icon::Calendar, 20.0, color::MUTED)),
            )
            .popup_style(|s| s.bg(color::SURFACE).p_3().rounded(px(12.0)))
            .header_style(|s| s.gap_2().pb_3())
            .row_style(|s| s.gap_1())
            .month_style(|s| s.gap_1())
            .item_style(|s| {
                s.min_h(px(44.0))
                    .rounded(px(8.0))
                    .typo(Type::Body)
                    .text_color(color::INK)
                    .selected(|s| s.bg(color::SURFACE_2))
            })
            .render_item(|entry: &CalendarEntry| match entry.kind {
                CalendarItemKind::Previous => {
                    icon(Icon::ChevronLeft, 18.0, color::INK).into_element()
                }
                CalendarItemKind::Next => icon(Icon::ChevronRight, 18.0, color::INK).into_element(),
                CalendarItemKind::Weekday => text(s().weekday_short(
                    crate::domain::meal::Day(jiff::civil::date(2026, 11, 1)).plus_days(entry.value),
                ))
                .typo(Type::Caption)
                .text_color(color::MUTED)
                .into_element(),
                CalendarItemKind::MonthToggle => text(format!("{}-{:02}", entry.year, entry.month))
                    .typo(Type::Subhead)
                    .into_element(),
                CalendarItemKind::Month => text(format!("{:02}", entry.month))
                    .typo(Type::Body)
                    .into_element(),
                _ => text(entry.value.to_string())
                    .typo(Type::Body)
                    .tabular_nums()
                    .into_element(),
            })
            .on_change(move |picked: &PickedDate| {
                if let Some(day) = picked.value.start() {
                    commit(&target, ControlValue::Text(day.date().to_string()), error);
                }
            }),
    )
}
