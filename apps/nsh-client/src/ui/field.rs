//! Form fields: a visible label, the control, and its description or error
//! right under it. Single-line inputs share one height and a bottom rule that
//! turns accent on focus; only a multi-line text area has a box.

use nsh_base::{SelectElement, TimeOfDay, input, select, time_field};
use nsh_core::{
    element::{Input, KeyboardType, ReturnKeyType, SubmitBehavior},
    prelude::*,
};

use super::{
    Lift, Typo,
    icons::{Icon, icon},
    theme::{Type, color, radius, shadow, size},
};

/// Local filters update as you type. Indexed history runs only on submit.
pub fn search_field(
    query: Signal<String>,
    id: &'static str,
    label: fn() -> &'static str,
    placeholder: &'static str,
    auto_focus: bool,
    submit: Option<impl Fn() + 'static>,
    clear: impl Fn() + Copy + 'static,
) -> View {
    let leading = match submit {
        Some(run) => crate::ui::IconBtn::new(Icon::Search, || {
            crate::i18n::catalog::copy("Search", "搜索").into()
        })
        .disabled(move || query.with(|s| s.trim().is_empty()))
        .on_press(run)
        .into_element(),
        None => view()
            .pl_3()
            .child(icon(Icon::Search, 19.0, color::muted()))
            .into_element(),
    };
    view()
        .flex_row()
        .items_center()
        .rounded_full()
        .style_with(crate::ui::material::card_face)
        .transition_colors()
        .duration(crate::ui::motion::FAST)
        .border_color(move || {
            if query.with(String::is_empty) {
                crate::ui::material::edge()
            } else {
                color::accent().opacity(0.4)
            }
        })
        .pl_1()
        .pr_1()
        .gap_2()
        .child(leading)
        .child(
            crate::ui::field::text_input(query)
                .test_id(id)
                .auto_focus(auto_focus)
                .label(label)
                .placeholder(placeholder)
                .border(px(0.0))
                .px_0()
                .flex_1()
                .min_w(px(0.0)),
        )
        .child(when(
            move || !query.with(String::is_empty),
            move || {
                crate::ui::toolbar::ToolbarIcon::new(Icon::Close, || {
                    crate::i18n::catalog::copy("Clear search", "清空搜索").into()
                })
                .on_press(clear)
            },
        ))
}

/// One divider for the input and its trailing action.
pub(crate) fn form_field(
    label: impl IntoReactive<SharedString>,
    control: impl IntoElement,
) -> View {
    view()
        .pt_2()
        .border_b(px(1.))
        .border_color(color::line())
        .focus_within(|s| s.border_color(color::accent()))
        .child(text(label).typo(Type::Subhead).text_color(color::muted()))
        .child(control)
}

pub(crate) fn form_picker<T: Clone + PartialEq + 'static>(
    label: impl Fn() -> &'static str + Copy + 'static,
    choices: impl Into<Vec<T>>,
    current: impl Fn() -> T + Copy + 'static,
    title: impl Fn(T) -> SharedString + Copy + 'static,
    choose: impl Fn(T) + 'static,
) -> SelectElement {
    let choices = stored(choices.into());
    select_surface()
        .trigger(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .min_h(px(54.))
                .py_2()
                .style_when(
                    || window().width.0 / font_scale() < 350.,
                    |s| s.flex_col().items_start().gap_1(),
                )
                .child(text(label).typo(Type::Body).text_color(color::muted()))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .style_when(|| window().width.0 / font_scale() >= 350., |s| s.flex_1())
                        .min_w(px(0.))
                        .gap_1()
                        .child(
                            text(move || title(current()))
                                .typo(Type::Body)
                                .text_color(color::ink())
                                .flex_shrink_1(),
                        )
                        .child(icon(Icon::ChevronDown, 18., color::muted())),
                ),
        )
        .accessibility_label(move || Some(label().into()))
        .items(move || {
            choices.with(|choices| {
                choices
                    .iter()
                    .enumerate()
                    .map(|(i, v)| nsh_base::SelectItem::new(i.to_string(), title(v.clone())))
                    .collect::<Vec<_>>()
            })
        })
        .value(move || {
            choices.with(|choices| {
                choices
                    .iter()
                    .position(|v| *v == current())
                    .map(|i| SharedString::from(i.to_string()))
            })
        })
        .on_change(move |v: &Option<SharedString>| {
            if let Some(choice) = v
                .as_deref()
                .and_then(|v| v.parse::<usize>().ok())
                .and_then(|i| choices.with(|rows| rows.get(i).cloned()))
            {
                choose(choice);
            }
        })
        .render_item(move |entry: &nsh_base::SelectEntry| {
            let choice = choices.with(|rows| rows[entry.index as usize].clone());
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(entry.title.clone())
                        .typo(Type::Body)
                        .text_color(color::ink())
                        .flex_1(),
                )
                .child(when(
                    move || current() == choice,
                    || icon(Icon::Check, 18., color::accent()),
                ))
        })
}

/// `control` under its `label`.
pub fn field(label: impl IntoReactive<SharedString>, control: impl IntoElement) -> View {
    view()
        .gap(px(8.0))
        .child(
            text(label)
                .typo(Type::Subhead)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color::muted()),
        )
        .child(control)
}

/// A line under a field while `content` has one: an error in the danger
/// color, marked with an alert glyph, else a quiet description.
pub fn note(
    content: impl Fn() -> Option<SharedString> + Copy + 'static,
    error: impl Fn() -> bool + Copy + 'static,
) -> impl IntoElement {
    when(
        move || content().is_some(),
        move || {
            view()
                .flex_row()
                .items_start()
                .gap_1()
                .pl(px(4.0))
                .child(when(error, || {
                    icon(Icon::Alert, 14.0, color::danger()).into_element()
                }))
                .child(
                    text(move || content().unwrap_or_default())
                        .typo(Type::Subhead)
                        .text_color(move || {
                            if error() {
                                color::danger()
                            } else {
                                color::muted()
                            }
                        })
                        // The row must constrain the text, or long notes
                        // run off the edge instead of wrapping.
                        .flex_1()
                        .min_w(px(0.0)),
                )
        },
    )
}

/// A single-line text input bound to `value`.
pub fn text_input(value: Signal<String>) -> Input {
    editing_input(value, |_| {})
}

/// Run a user edit once, after updating the draft (never on mount or reset).
pub(crate) fn editing_input(value: Signal<String>, changed: impl Fn(&str) + 'static) -> Input {
    input_with(value, changed)
        .px_0()
        .border_b(px(1.0))
        .border_color(color::line_strong())
        .focus(|s| s.border_color(color::accent()))
}

/// Several lines of text: the one input whose extent needs an outline.
pub fn text_area(value: Signal<String>) -> Input {
    input_with(value, |_| {})
        .multiline(true)
        .px_3()
        .py_3()
        .rounded(px(radius::FIELD))
        .border(px(1.0))
        .border_color(color::line_strong())
        .focus(|s| s.border_color(color::accent()))
}

fn bound_input(value: Signal<String>) -> Input {
    input_with(value, |_| {})
}

fn input_with(value: Signal<String>, changed: impl Fn(&str) + 'static) -> Input {
    styled(
        input()
            .value(move || value.get())
            .on_change(move |text: &str| {
                value.set(text.to_owned());
                changed(text);
            }),
    )
    .min_h(px(size::MEDIUM + 2.0))
    .bg(AdaptiveColor::TRANSPARENT)
}

/// Short settings values share the picker baseline. Stack when labels
/// would crowd the value; trailing actions remain part of the same field.
pub fn inline_field(
    label: impl Fn() -> &'static str + Copy + 'static,
    control: Input,
    trailing: Option<AnyElement>,
) -> View {
    let stack = || window().width.0 / font_scale() < 350.0;
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .style_when(stack, |s| s.flex_col().items_start().gap_1())
        .border_b(px(1.0))
        .border_color(color::line())
        .transition_colors()
        .duration(super::motion::INSTANT)
        .focus_within(|s| s.border_color(color::accent()))
        .child(text(label).typo(Type::Body).text_color(color::muted()))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .min_w(px(0.0))
                .style_when(stack, |s| s.w_full())
                .style_when(move || !stack(), |s| s.flex_1())
                .child(
                    control
                        .label(label)
                        .border(px(0.0))
                        .px_0()
                        .flex_1()
                        .min_w(px(0.0))
                        .style_when(move || !stack(), |s| s.text_right()),
                )
                .child(trailing),
        )
}

/// A short fixed choice opposite its label, on the same baseline as the
/// inline inputs around it.
pub fn choice_row(
    label: impl Fn() -> &'static str + Copy + 'static,
    control: impl IntoElement,
) -> View {
    let stack = || window().width.0 / font_scale() < 350.0;
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .py_1()
        .style_when(stack, |s| s.flex_col().items_stretch().gap_1())
        .border_b(px(1.0))
        .border_color(color::line())
        .focus_within(|s| s.border_color(color::accent()))
        .child(
            text(label)
                .typo(Type::Body)
                .text_color(color::muted())
                .style_when(move || !stack(), |s| s.flex_1()),
        )
        .child(
            view()
                .style_when(move || !stack(), |s| s.w(px(204.0)))
                .child(control),
        )
}

pub fn inline_text(
    value: Signal<String>,
    label: impl Fn() -> &'static str + Copy + 'static,
) -> View {
    inline_field(label, bound_input(value), None)
}

/// Money leads with its symbol; every other unit follows the number.
fn currency_sign(unit: &str) -> Option<&'static str> {
    match unit {
        "CNY" => Some("¥"),
        "HKD" => Some("HK$"),
        "USD" => Some("US$"),
        _ => None,
    }
}

/// The principal editable value. Keep the unit out of the editable string;
/// use the same field in a draft, a saved record and a single-value task.
pub fn value_editor(control: Input, unit: impl IntoReactive<SharedString>) -> View {
    let unit = unit.into_reactive();
    let unit = computed(move || unit.get());
    let currency = move || currency_sign(&unit.get()).is_some();
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .border_b(px(1.0))
        .border_color(color::line_strong())
        .transition_colors()
        .duration(super::theme::motion::INSTANT)
        .focus_within(|s| s.border_color(color::accent()))
        .child(when(currency, move || {
            text(move || currency_sign(&unit.get()).unwrap_or_default())
                .typo(Type::Title)
                .text_color(color::accent_ink())
        }))
        .child(
            control
                .px_0()
                .rounded(px(0.0))
                .border(px(0.0))
                .typo(Type::Report)
                .tabular_nums()
                .min_h(move || px((Type::Report.metrics().1 * font_scale() + 16.0).max(64.0)))
                .flex_1()
                .min_w(px(0.0)),
        )
        .child(when(
            move || !currency(),
            move || {
                text(move || unit.get())
                    .typo(Type::Callout)
                    .text_color(color::muted())
                    .pr_1()
            },
        ))
}

/// Android's decimal pad omits the minus key. Both an overdrawn account
/// and a credit on a liability can have a negative displayed balance.
pub fn balance_input(value: Signal<String>) -> Input {
    text_input(value)
        .keyboard_type(KeyboardType::Numeric)
        .tabular_nums()
}

/// A 24-hour time of day bound to `value` (`"HH:MM"`, empty while unset):
/// NSH's `TimeField` edits the hour and minute as segments on the numeric
/// keypad, so a typed time is always well formed. It shares a text field's
/// surface, height and focus edge.
pub fn time_input(
    value: Signal<String>,
    label: impl Fn() -> &'static str + 'static,
) -> impl IntoElement {
    let parse = |text: &str| {
        chrono::NaiveTime::parse_from_str(text.trim(), "%H:%M")
            .ok()
            .map(TimeOfDay)
    };
    time_field()
        .value(move || value.with(|text| parse(text)))
        .on_change(move |time: &TimeOfDay| value.set(time.0.format("%H:%M").to_string()))
        .accessibility_label(move || Some(SharedString::from(label())))
        .segment_class("rounded px-1 focus:underline")
        .min_h(px(size::MEDIUM + 2.0))
        .px_0()
        .items_center()
        .bg(AdaptiveColor::TRANSPARENT)
        .justify_end()
        .typo(Type::Body)
        .tabular_nums()
        .text_color(color::ink())
}

/// Choice lists longer than this show a filter field above their rows.
pub const FILTER_AFTER: usize = 8;

/// A type-to-filter field for an in-sheet choice list of `count` options:
/// the query, and the field when the list is long enough to need it. Rows
/// stay in the same sheet body (pickers never stack a second sheet).
pub fn list_filter(count: usize) -> (Signal<String>, Option<AnyElement>) {
    let query = signal(String::new());
    let field = (count > FILTER_AFTER).then(|| {
        text_input(query)
            .label(|| crate::i18n::catalog::copy("Filter", "筛选"))
            .placeholder(crate::i18n::catalog::copy("Filter", "筛选"))
            .into_element()
    });
    (query, field)
}

/// Case-insensitive containment of a trimmed query in any of `names`.
pub fn filter_matches(query: &str, names: &[&str]) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || names
            .iter()
            .any(|name| name.to_lowercase().contains(&query))
}

/// A borderless multiline input for the unified conversation composer capsule.
pub fn composer_input(value: nsh_core::element::LinkedSignal<String>) -> Input {
    styled(input().value(move || value.get()))
        .px_2()
        .py_3()
        .bg(AdaptiveColor::TRANSPARENT)
}

/// A native select with the same surface and height as a text field.
/// Desktop uses an anchored list; Android presents the touch picker.
pub fn select_input(label: impl IntoReactive<SharedString>) -> SelectElement {
    select_surface().trigger(
        view()
            .flex_row()
            .items_center()
            .gap_3()
            .min_h(px(size::MEDIUM + 2.0))
            .px_0()
            .py_2()
            .bg(AdaptiveColor::TRANSPARENT)
            .border_b(px(1.0))
            .border_color(color::line_strong())
            .focus_visible(|s| s.border_color(color::accent()))
            .child(
                text(label)
                    .typo(Type::Body)
                    .text_color(color::ink())
                    .flex_1()
                    .min_w(px(0.0)),
            )
            .child(icon(Icon::ChevronDown, 18.0, color::muted())),
    )
}

pub(crate) fn select_surface() -> SelectElement {
    select()
        .popup_style(|s| {
            super::material::dialog_finish(s)
                .rounded(px(radius::FIELD))
                .lift(&shadow::FLOAT)
        })
        .list_style(|s| s.p_1())
        .backdrop_style(|s| s.bg(color::scrim()))
        .search_style(|s| {
            s.px_3()
                .min_h(px(48.))
                .text_color(color::ink())
                .bg(color::accent_soft())
        })
        .item_style(|s| {
            s.min_h(px(52.0))
                .px_3()
                .py_3()
                .rounded(px(radius::BADGE))
                .typo(Type::Body)
                .text_color(color::ink())
                .selected(|s| s.bg(color::accent_soft()))
        })
}

/// A decimal input bound to `value` (the text as typed), with its `unit`
/// inside the field's trailing edge.
pub fn number_input(
    value: Signal<String>,
    unit: impl IntoReactive<SharedString>,
    accessibility_label: impl IntoReactive<SharedString>,
) -> View {
    numeric_field(
        bound_input(value).keyboard_type(KeyboardType::Decimal),
        unit,
        accessibility_label,
        Type::Body,
    )
}

/// Portion inputs and paired trade figures have less room than a single value.
pub fn figure_input(
    value: Signal<String>,
    unit: impl IntoReactive<SharedString>,
    label: impl IntoReactive<SharedString>,
) -> View {
    numeric_field(
        bound_input(value).keyboard_type(KeyboardType::Decimal),
        unit,
        label,
        Type::Figure,
    )
}

pub(crate) fn submit_number(value: Signal<String>, save: impl Fn() -> bool + 'static) -> Input {
    bound_input(value)
        .select_text_on_focus(true)
        .return_key_type(ReturnKeyType::Done)
        .submit_behavior(SubmitBehavior::Submit)
        .on_submit(move |text: &str| {
            // An IME can commit the last digit with its Done event.
            value.set(text.to_owned());
            super::haptics::outcome(save());
        })
}

/// A whole-number entry with a unit and the same save action as the sheet footer.
pub fn integer_entry(
    value: Signal<String>,
    unit: impl IntoReactive<SharedString>,
    label: impl IntoReactive<SharedString>,
    save: impl Fn() -> bool + 'static,
) -> View {
    numeric_field(
        submit_number(value, save).keyboard_type(KeyboardType::Numeric),
        unit,
        label,
        Type::Body,
    )
}

pub(crate) fn numeric_field(
    input: Input,
    unit: impl IntoReactive<SharedString>,
    accessibility_label: impl IntoReactive<SharedString>,
    role: Type,
) -> View {
    let field = input
        .label(accessibility_label)
        .text_right()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(size::MEDIUM))
        .px_0()
        .tabular_nums();
    let field = field.typo(role);
    view()
        .flex_row()
        .items_center()
        .min_h(px(size::MEDIUM + 2.0))
        .bg(AdaptiveColor::TRANSPARENT)
        .border_b(px(1.0))
        .border_color(color::line_strong())
        .transition_colors()
        .duration(super::theme::motion::INSTANT)
        .focus_within(|s| s.border_color(color::accent()))
        .gap_1()
        .child(field)
        .child(
            text(unit)
                .typo(Type::Callout)
                .text_color(color::muted())
                .pr_1(),
        )
}

/// A sheet with one value has no other rows competing for the baseline.
/// Use the full width for long budgets instead of squeezing digits to fit.
pub fn solo_number(
    value: Signal<String>,
    unit: impl IntoReactive<SharedString>,
    label: impl IntoReactive<SharedString>,
    focus: nsh_core::element::ElementRef,
    invalid: impl Fn() -> bool + Copy + 'static,
    save: impl Fn() -> bool + 'static,
) -> View {
    let unit = unit.into_reactive();
    let unit = computed(move || unit.get());
    let sign = move || currency_sign(&unit.get());
    // Reserve the cursor, not a whole extra digit. The separator is
    // narrower than a tabular digit; include it in the visual center.
    let width = move |role: Type| {
        let ems = value.with(|v| {
            v.chars()
                .map(|c| match c {
                    '.' | ',' => 0.30,
                    _ => 0.62,
                })
                .sum::<f32>()
        });
        (ems * role.metrics().0 * font_scale() + 10.0).max(48.0)
    };
    let compact = move || {
        width(Type::Display) > window().width.0 - 2.0 * super::space::GUTTER - 84.0 * font_scale()
    };
    view()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .py_1()
        .border_b(px(1.0))
        .border_color(move || {
            if invalid() {
                color::danger()
            } else {
                color::line()
            }
        })
        .transition_colors()
        .duration(super::motion::INSTANT)
        .focus_within(move |s| {
            s.border_color(move || {
                if invalid() {
                    color::danger()
                } else {
                    color::accent()
                }
            })
        })
        .child(when(
            move || sign().is_some(),
            move || {
                text(move || sign().unwrap_or_default())
                    .typo(Type::Title)
                    .text_color(color::accent_ink())
            },
        ))
        .child(
            submit_number(value, save)
                .keyboard_type(KeyboardType::Decimal)
                .placeholder("0")
                .element_ref(&focus)
                .label(label)
                .typo(Type::Display)
                .tabular_nums()
                // The spare cursor width stays on the far side of the symbol.
                .text_right()
                .style_when(move || sign().is_some(), |s| s.text_left())
                .px_0()
                .min_h(move || px(20.0 + Type::Display.metrics().1 * font_scale()))
                .w(move || px(width(if compact() { Type::Lead } else { Type::Display })))
                .flex_shrink_1()
                .min_w(px(0.0))
                .style_when(compact, |s| s.typo(Type::Lead)),
        )
        .child(when(
            move || sign().is_none(),
            move || {
                text(move || unit.get())
                    .typo(Type::Headline)
                    .text_color(color::muted())
            },
        ))
}

pub fn primary_number(
    value: Signal<String>,
    unit: impl IntoReactive<SharedString>,
    label: impl IntoReactive<SharedString>,
    focus: nsh_core::element::ElementRef,
) -> View {
    value_editor(
        text_input(value)
            .keyboard_type(KeyboardType::Decimal)
            .label(label)
            .element_ref(&focus),
        unit,
    )
}

/// One selection target. Long values take the next line without changing
/// the label, press area or navigation affordance.
pub fn picker_row(
    label: impl Fn() -> &'static str + Copy + 'static,
    value: impl Fn() -> String + 'static,
    press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    let value = computed(value);
    let stack = move || {
        font_scale() > 1.2
            || window().width.0 / font_scale() < 350.0
            || value.with(|v| v.chars().count() > 18)
    };
    super::surface::row_button(press)
        .accessibility_label(move || Some(label().into()))
        .px_0()
        .min_h(px(super::compact::ROW))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .gap_3()
                .items_center()
                .style_when(stack, |s| s.flex_col().items_start().gap_1())
                .child(text(label).typo(Type::Subhead).text_color(color::muted()))
                .child(
                    text(move || value.get())
                        .typo(Type::Callout)
                        .text_color(color::ink())
                        .min_w(px(0.0))
                        .style_when(move || !stack(), |s| s.flex_1().text_right()),
                ),
        )
        .child(icon(Icon::ChevronRight, 15.0, color::faint()))
}

fn styled(input: Input) -> Input {
    input
        .typo(Type::Body)
        .text_color(color::ink())
        .placeholder_color(|| nsh_core::prelude::color(color::muted()))
        .caret_color(|| nsh_core::prelude::color(color::accent()))
        .selection_color(|| nsh_core::prelude::color(color::accent().opacity(0.2)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[component]
    fn TimeFixture() -> impl IntoElement {
        let value = signal("09:30".to_owned());
        view()
            .w(px(320.0))
            .child(time_input(value, || "Time"))
            .child(text(move || format!("Stored {}", value.get())))
    }

    #[derive(Clone, PartialEq, Props)]
    struct ListProps {
        count: usize,
    }

    #[component]
    fn ListFixture(props: ListProps) -> impl IntoElement {
        let names: Vec<String> = (0..props.count).map(|n| format!("Account {n}")).collect();
        let (query, filter) = list_filter(names.len());
        view()
            .w(px(320.0))
            .child(filter)
            .children(names.into_iter().map(move |name| {
                let key = name.clone();
                when(
                    move || query.with(|q| filter_matches(q, &[&key])),
                    move || text(name.clone()),
                )
            }))
    }

    #[test]
    fn long_choice_lists_filter_in_place_and_short_ones_do_not() -> Result<(), String> {
        use nsh_engine::{EngineConfig, Root};
        use nsh_testing::Headless;
        let mut app = Headless::start(EngineConfig::new(Root::new::<ListFixture>(|| ListProps {
            count: 10,
        })))
        .unwrap();
        app.wait_for("text:Account 9")?;
        app.wait_for("label:Filter")?;
        app.type_text("label:Filter", "account 1")?;
        app.wait_for_gone("text:Account 9", std::time::Duration::from_secs(5))?;
        assert!(app.screen().matches("text:Account 1")?);
        app.clear("label:Filter")?;
        app.wait_for("text:Account 9")?;
        drop(app);
        let short = Headless::start(EngineConfig::new(Root::new::<ListFixture>(|| ListProps {
            count: 8,
        })))
        .unwrap();
        assert!(!short.screen().matches("label:Filter")?);
        Ok(())
    }

    #[test]
    fn filter_matches_any_name_ignoring_case_and_blank_queries() {
        assert!(filter_matches("", &["餐饮"]));
        assert!(filter_matches("  ", &["餐饮"]));
        assert!(filter_matches("餐", &["餐饮"]));
        assert!(filter_matches("usd", &["美股现金", "资产/USD:美股现金"]));
        assert!(!filter_matches("交通", &["餐饮", "支出:餐饮"]));
    }

    #[test]
    fn time_input_edits_segments_and_stores_hh_mm() -> Result<(), String> {
        use nsh_engine::{EngineConfig, Root};
        use nsh_testing::Headless;
        let mut app = Headless::start(EngineConfig::new(Root::of::<TimeFixture>())).unwrap();
        app.wait_for("text:09")?;
        app.wait_for("text:30")?;
        app.press("text:09")?;
        app.press_key("1")?;
        app.press_key("8")?;
        app.press_key("4")?;
        app.press_key("5")?;
        app.wait_for("text:Stored 18:45")?;
        Ok(())
    }
}
