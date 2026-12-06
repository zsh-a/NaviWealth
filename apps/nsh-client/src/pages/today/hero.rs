//! The day at a glance, flat on the canvas: the energy so far as a large
//! light figure counting up,
//! what is left of the goal, a compact goal progress ring, the macros in
//! grams and, once the ledger is in use, the day's spending.

use nsh_core::prelude::*;

use crate::{
    data::{finance, garmin, meals, settings},
    domain::{format, meal::Day, nutrition::Nutrients},
    i18n::s,
    nav,
    pages::{home::Sheets, rows::PRESS_BLEED},
    ui::{
        Icon, Type, Typo, color,
        figures::{Scale, counted, stat},
        icon, radius,
        surface::row_button,
    },
};

/// The glance of `day` (V5): intake and the day's spending side by side as large light figures,
/// the goal as a bar with what is left, and the macros in grams.
pub fn hero(day: impl Fn() -> Day + Copy + 'static) -> impl IntoElement {
    let summary = computed(move || meals::summary(day()));
    let goal = computed(settings::goal);
    let total = move || summary.with(|summary| summary.total);
    let logged = move || summary.with(|summary| summary.meals > 0);
    let progress = move || goal.get().filter(|g| *g > 0.0).map(|g| total().kcal / g);
    let over_goal = move || progress().is_some_and(|p| p > 1.0);
    let ledger = computed(|| !finance::transactions_snapshot().is_empty());
    let intake = view()
        .flex_1()
        .min_w(px(0.0))
        .gap(px(6.0))
        .child(
            text(|| s().intake)
                .typo(Type::Label)
                .text_color(color::MUTED),
        )
        .child(
            when(logged, move || figure(total, logged)).otherwise(move || {
                // Before the first meal: tapping opens Conversation directly.
                nsh_base::button()
                    .on_press(|| nav::push(nav::Route::Assistant))
                    .accessibility_label(|| Some(s().nothing_logged.into()))
                    .self_start()
                    .rounded(px(radius::FIELD))
                    .active(|s| s.opacity(0.7))
                    // Missing records never read as zero: a quiet dash.
                    .child(
                        text("—")
                            .typo(Type::Display)
                            .font_weight(FontWeight::LIGHT)
                            .text_color(color::MUTED),
                    )
            }),
        );
    view()
        .pt(px(4.0))
        .gap(px(14.0))
        .child(
            view()
                .flex_row()
                .gap_4()
                .style_when(|| font_scale() > 1.2, |s| s.flex_col())
                .child(intake)
                .child(when(
                    move || ledger.get(),
                    || view().w(px(0.5)).bg(color::LINE_STRONG).my_1(),
                ))
                .child(spending(day)),
        )
        .child(when(
            move || logged() && progress().is_some(),
            move || {
                view()
                    .h(px(6.0))
                    .rounded_full()
                    .bg(color::TRACK)
                    .overflow_hidden()
                    .child(
                        view()
                            .h_full()
                            .rounded_full()
                            .w(move || {
                                relative(progress().unwrap_or_default().clamp(0.0, 1.0) as f32)
                            })
                            .bg(move || {
                                if over_goal() {
                                    color::CAUTION
                                } else {
                                    color::INK
                                }
                            }),
                    )
            },
        ))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    // The goal line edits the goal in place.
                    nsh_base::button()
                        .on_press(|| crate::nav::push(crate::nav::Route::EditGoal))
                        .accessibility_label(move || {
                            Some(
                                format!(
                                    "{}, {}",
                                    goal_label(goal.get()),
                                    crate::i18n::catalog::copy("edit goal", "修改目标")
                                )
                                .into(),
                            )
                        })
                        .min_h(px(48.0))
                        .min_w(px(48.0))
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(
                            text(move || goal_label(goal.get()))
                                .typo(Type::Subhead)
                                .tabular_nums()
                                .text_color(color::MUTED),
                        )
                        .child(icon(Icon::Pencil, 13.0, color::MUTED)),
                )
                .child(when(logged, move || {
                    text(move || caption(total(), logged(), goal.get()))
                        .typo(Type::Subhead)
                        .tabular_nums()
                        .text_right()
                        .flex_shrink(1.0)
                        .text_color(move || {
                            if over_goal() {
                                color::CAUTION
                            } else {
                                color::MUTED
                            }
                        })
                })),
        )
        .child(when(
            move || !logged(),
            || {
                text(|| s().intake_hint)
                    .typo(Type::Subhead)
                    .text_color(color::MUTED)
            },
        ))
        .child(when(logged, move || macros(total)))
        .child(energy_burn(day))
}

pub(super) fn goal_label(goal: Option<f64>) -> String {
    match goal.filter(|g| *g > 0.0) {
        Some(g) => format!(
            "{} {} kcal",
            crate::i18n::catalog::copy("Goal", "目标"),
            format::kcal(g)
        ),
        None => crate::i18n::catalog::copy("Set a daily goal", "设置每日目标").to_owned(),
    }
}

/// Protein, carbs and fat in grams, on one line.
fn macros(total: impl Fn() -> Nutrients + Copy + 'static) -> impl IntoElement {
    let item = move |label: fn() -> &'static str, grams: fn(&Nutrients) -> f64| {
        view()
            .flex_row()
            .items_baseline()
            .gap(px(6.0))
            .child(text(label).typo(Type::Subhead).text_color(color::MUTED))
            .child(
                text(move || format!("{:.0} g", grams(&total())))
                    .typo(Type::Headline)
                    .tabular_nums()
                    .text_color(color::INK),
            )
    };
    view()
        .flex_row()
        .flex_wrap()
        .justify_between()
        .gap_3()
        .child(item(|| s().protein, |n| n.protein))
        .child(item(|| s().carbs, |n| n.carbs))
        .child(item(|| s().fat, |n| n.fat))
}

fn energy_burn(day: impl Fn() -> Day + Copy + 'static) -> impl IntoElement {
    let sheets = Sheets::get();
    let total = computed(move || garmin::on(day()).and_then(|day| day.total_burned_kcal()));
    let meal_summary = computed(move || meals::summary(day()));
    when(
        move || total.with(Option::is_some),
        move || {
            let value = move || {
                total.with(|total| {
                    total.map_or_else(String::new, |kcal| {
                        format!("{} {}", format::kcal(f64::from(kcal)), s().kcal)
                    })
                })
            };
            let balance = move || {
                let burned = total.get()? as f64;
                let intake = meal_summary.with(|m| (m.meals > 0).then_some(m.total.kcal))?;
                let delta = (intake - burned).round() as i64;
                let sign = if delta > 0 {
                    "+"
                } else if delta < 0 {
                    "−"
                } else {
                    ""
                };
                Some(format!(
                    "{} {sign}{} {}",
                    crate::i18n::statement_import::copy("Net", "净差"),
                    format::kcal(delta.unsigned_abs() as f64),
                    s().kcal
                ))
            };
            row_button(move || sheets.garmin.set(Some(day())))
                .mx(px(-PRESS_BLEED))
                .px(px(PRESS_BLEED))
                .min_h(px(48.0))
                .rounded(px(radius::FIELD))
                .gap_2()
                .flex_wrap()
                .accessibility_label(move || {
                    Some(format!("{}, {}", s().garmin_burn, value()).into())
                })
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(2.0))
                        .child(
                            text(|| s().garmin_burn)
                                .typo(Type::Subhead)
                                .text_color(color::MUTED),
                        )
                        .child(when(
                            move || balance().is_some(),
                            move || {
                                text(move || balance().unwrap_or_default())
                                    .typo(Type::Caption)
                                    .tabular_nums()
                                    .text_color(color::MUTED)
                            },
                        )),
                )
                .child(
                    text(value)
                        .typo(Type::Headline)
                        .tabular_nums()
                        .text_color(color::INK),
                )
                .child(icon(Icon::ChevronRight, 15.0, color::FAINT))
        },
    )
}

/// Complete native-currency spending, including observed net-zero categories.
pub(crate) fn today_spending(day: Day) -> Vec<(i128, navi_finance::currency::Currency)> {
    use navi_finance::{
        currency::Currency,
        review::{FlowKind, flow_in},
    };
    let entries = finance::transactions_snapshot();
    Currency::ALL
        .into_iter()
        .filter_map(|currency| {
            let spending = flow_in(&entries, day.0, day.0, currency, FlowKind::Spending);
            (spending.records > 0).then_some((spending.total, currency))
        })
        .collect()
}

/// The day's spending in each currency (exact, never converted; opening balances,
/// adjustments, income and transfers are not spending), as the hero's second figure. A dash
/// when nothing was spent; absent until the ledger has any entry.
fn spending(day: impl Fn() -> Day + Copy + 'static) -> impl IntoElement {
    let sheets = Sheets::get();
    let ledger = computed(|| !finance::transactions_snapshot().is_empty());
    let spent = computed(move || today_spending(day()));
    let value = move || {
        spent.with(|spent| {
            if spent.is_empty() {
                "—".to_owned()
            } else {
                spent
                    .iter()
                    .map(|(v, c)| crate::ui::currency::format_wide(*v, *c))
                    .collect::<Vec<_>>()
                    .join(" / ")
            }
        })
    };
    when(
        move || ledger.get(),
        move || {
            nsh_base::button()
                .on_press(move || {
                    crate::pages::records::jump_to_day(
                        sheets,
                        day(),
                        nav::RecordsFocus::Transactions,
                    );
                })
                .flex_1()
                .min_w(px(0.0))
                .gap(px(6.0))
                .accessibility_label(move || {
                    Some(format!("{}, {}", s().spent_today, value()).into())
                })
                .child(
                    text(|| s().spent_today)
                        .typo(Type::Label)
                        .text_color(color::MUTED),
                )
                .child(dynamic(move || {
                    let list = spent.get();
                    untracked(move || match list.as_slice() {
                        [(v, c)] if i64::try_from(*v).is_ok() => {
                            crate::pages::assets::money_hero(*v as i64, *c).into_element()
                        }
                        [] => text("—")
                            .typo(Type::Display)
                            .font_weight(FontWeight::LIGHT)
                            .text_color(color::MUTED)
                            .into_element(),
                        _ => text(value())
                            .typo(Type::Figure)
                            .tabular_nums()
                            .text_color(color::INK)
                            .into_element(),
                    })
                }))
        },
    )
}

/// The energy counting up, or a dash before anything is logged (missing
/// records never read as zero).
fn figure(
    total: impl Fn() -> Nutrients + Copy + 'static,
    logged: impl Fn() -> bool + Copy + 'static,
) -> impl IntoElement {
    let shown = counted(move || total().kcal);
    stat(
        move || logged().then(|| format::kcal(shown.get())),
        || s().kcal.to_owned(),
        Scale::Hero,
    )
}

/// What is left of the goal (the bar shows how much of it is eaten), or that nothing is
/// logged yet.
fn caption(total: Nutrients, logged: bool, goal: Option<f64>) -> String {
    match (logged, goal) {
        (false, _) => s().intake_hint.to_owned(),
        (true, Some(goal)) if goal > 0.0 => s().goal_status(total.kcal, goal),
        (true, _) => s().kcal_today.to_owned(),
    }
}
