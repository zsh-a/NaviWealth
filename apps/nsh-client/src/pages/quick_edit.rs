//! The daily intake goal and the monthly budget, changed where they are read (V5): Today's goal
//! line and Review's budget line open these small pages. Invalid input is never applied; Save
//! keeps a valid value (an empty one clears it).

use nsh_base::nav_page;
use nsh_core::{element::NavPage, prelude::*};

use super::parts::{status_bar, top_bar};
use crate::{
    data::settings,
    domain::format::{field_number, parse_number},
    i18n::{catalog::copy, s},
    nav,
    ui::{
        Btn, Type, Typo, color,
        field::{note, number_input_focused},
        space,
        surface::card,
        toast::show_toast,
    },
};

fn page(
    title: &'static str,
    body: impl IntoElement,
    save: impl Fn() + 'static,
    valid: impl Fn() -> bool + Copy + 'static,
) -> NavPage {
    nav_page()
        .title(move || SharedString::from(title))
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(top_bar(move || title.into(), nav::pop, None))
                .child(
                    view()
                        .px(px(space::GUTTER))
                        .pt_2()
                        .gap_3()
                        .child(card().p(px(space::CARD)).gap_3().child(body))
                        .child(
                            Btn::primary()
                                .label(|| copy("Save", "保存").into())
                                .disabled(move || !valid())
                                .on_press(move || {
                                    save();
                                    nav::pop();
                                }),
                        ),
                ),
        )
}

/// The daily intake goal, from Today's goal line.
pub fn goal_page() -> NavPage {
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
    let focus = element_ref();
    set_timeout(std::time::Duration::from_millis(60), move || focus.focus());
    page(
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

/// The monthly spending budget, from Review's budget line.
pub fn budget_page() -> NavPage {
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
                .filter(|v| crate::domain::capture::valid_budget(*v))
                .map(Some)
                .ok_or(())
        })
    };
    let focus = element_ref();
    set_timeout(std::time::Duration::from_millis(60), move || focus.focus());
    let title = copy("Monthly budget", "每月预算");
    page(
        title,
        view()
            .gap_2()
            .child(number_input_focused(
                text_of,
                || "CNY",
                move || title,
                Some(focus),
            ))
            .child(
                text(move || {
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
                })
                .typo(Type::Caption)
                .text_color(move || {
                    if value().is_err() {
                        color::DANGER
                    } else {
                        color::MUTED
                    }
                }),
            ),
        move || {
            if let Ok(budget) = untracked(value) {
                settings::save_monthly_budget(budget);
                show_toast(copy("Monthly budget saved", "每月预算已保存"), None);
            }
        },
        move || value().is_ok(),
    )
}
