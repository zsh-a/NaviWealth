//! The daily intake goal and the monthly budget, changed where they are read (V5): Today's goal
//! line and Review's budget line open a compact modal over their caller. Invalid input is never applied; Save
//! keeps a valid value (an empty one clears it).

use crate::{
    features::settings::preferences as settings,
    i18n::{
        catalog::copy,
        format::{field_number, parse_number},
        s,
    },
    ui::{
        Btn,
        field::{note, number_input_focused},
        sheet::{SheetMode, initial_focus, retained_after_close, sheet_header, task_sheet},
        toast::show_toast,
    },
};
use nsh_core::prelude::*;

fn form(
    open: Signal<bool>,
    title: &'static str,
    body: impl IntoElement,
    save: impl Fn() + 'static,
    valid: impl Fn() -> bool + Copy + 'static,
) -> impl IntoElement {
    let close = move || {
        dismiss_keyboard();
        open.set(false);
    };
    task_sheet(
        move || open.get(),
        close,
        || SheetMode::Compact,
        sheet_header(move || title.into(), None, || s().close.into(), close),
        body,
        Btn::primary()
            .label(|| copy("Save", "保存").into())
            .disabled(move || !valid())
            .on_press(move || {
                save();
                close();
            }),
    )
}

/// The daily intake goal, from Today's goal line.
pub fn goal_sheet(closed: impl Fn() + 'static) -> impl IntoElement {
    let open = signal(true);
    retained_after_close(
        move || open.get().then_some(()),
        move |_| goal_form(open).into_element(),
        closed,
    )
}

fn goal_form(open: Signal<bool>) -> impl IntoElement {
    let text_of = signal(
        untracked(settings::goal)
            .map(field_number)
            .unwrap_or_default(),
    );
    let value = move || -> Result<Option<f64>, ()> {
        text_of.with(|text| {
            if text.trim().is_empty() {
                return Ok(None);
            }
            parse_number(text)
                .filter(|v| settings::GOAL_RANGE.contains(v))
                .map(Some)
                .ok_or(())
        })
    };
    let focus = initial_focus();
    form(
        open,
        s().daily_goal,
        view()
            .gap_2()
            .child(number_input_focused(
                text_of,
                || s().kcal,
                || s().daily_goal,
                Some(focus),
            ))
            .child(note(
                move || {
                    Some(
                        if value().is_err() {
                            s().error_goal
                        } else {
                            s().goal_note
                        }
                        .into(),
                    )
                },
                move || value().is_err(),
            )),
        move || {
            if let Ok(goal) = untracked(value) {
                settings::save_goal(goal);
                show_toast(copy("Daily goal saved", "每日目标已保存"), None);
            }
        },
        move || value().is_ok(),
    )
}

/// The optional goal weight, from the body profile Settings page.
pub fn weight_goal_sheet(closed: impl Fn() + 'static) -> impl IntoElement {
    let open = signal(true);
    retained_after_close(
        move || open.get().then_some(()),
        move |_| weight_goal_form(open).into_element(),
        closed,
    )
}

fn weight_goal_form(open: Signal<bool>) -> impl IntoElement {
    let text_of = signal(
        untracked(settings::goal_kg)
            .map(field_number)
            .unwrap_or_default(),
    );
    let value = move || -> Result<Option<f64>, ()> {
        text_of.with(|text| {
            if text.trim().is_empty() {
                return Ok(None);
            }
            parse_number(text)
                .filter(|v| navi_health::weight::records::valid_kg(*v))
                .map(Some)
                .ok_or(())
        })
    };
    let focus = initial_focus();
    form(
        open,
        s().goal_weight,
        view()
            .gap_2()
            .child(number_input_focused(
                text_of,
                || "kg",
                || s().goal_weight,
                Some(focus),
            ))
            .child(note(
                move || {
                    Some(
                        if value().is_err() {
                            s().error_weight
                        } else {
                            s().goal_weight_note
                        }
                        .into(),
                    )
                },
                move || value().is_err(),
            )),
        move || {
            if let Ok(goal) = untracked(value) {
                settings::save_goal_kg(goal);
                show_toast(copy("Goal weight saved", "目标体重已保存"), None);
            }
        },
        move || value().is_ok(),
    )
}

/// The monthly spending budget, from Review's budget line.
pub fn budget_sheet(closed: impl Fn() + 'static) -> impl IntoElement {
    let open = signal(true);
    retained_after_close(
        move || open.get().then_some(()),
        move |_| budget_form(open).into_element(),
        closed,
    )
}

fn budget_form(open: Signal<bool>) -> impl IntoElement {
    let text_of = signal(
        untracked(settings::monthly_budget)
            .map(navi_finance::money::format)
            .unwrap_or_default(),
    );
    let value = move || -> Result<Option<i64>, ()> {
        text_of.with(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            navi_finance::money::parse(trimmed, false)
                .filter(|v| crate::features::capture::model::valid_budget(*v))
                .map(Some)
                .ok_or(())
        })
    };
    let focus = initial_focus();
    let title = copy("Monthly budget", "每月预算");
    form(
        open,
        title,
        view()
            .gap_2()
            .child(number_input_focused(
                text_of,
                || "CNY",
                move || title,
                Some(focus),
            ))
            .child(note(
                move || {
                    Some(
                        if value().is_err() {
                            copy(
                                "Enter an amount like 6000 or 6000.50.",
                                "请输入金额，例如 6000 或 6000.50。",
                            )
                        } else {
                            copy(
                                "Spending in CNY each calendar month. Leave empty to remove it.",
                                "每个自然月的人民币支出。留空则移除。",
                            )
                        }
                        .into(),
                    )
                },
                move || value().is_err(),
            )),
        move || {
            if let Ok(budget) = untracked(value) {
                settings::save_monthly_budget(budget);
                show_toast(copy("Monthly budget saved", "每月预算已保存"), None);
            }
        },
        move || value().is_ok(),
    )
}
