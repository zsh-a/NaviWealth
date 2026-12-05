//! The day at a glance, flat on the canvas: the energy so far as a large
//! light figure counting up,
//! what is left of the goal, a compact goal progress ring, the macros in
//! grams and, once the ledger is in use, the day's spending.

use nsh_core::prelude::*;

use crate::{
    data::{finance, garmin, meals, settings},
    domain::{format, meal::Day, nutrition::Nutrients},
    i18n::s,
    nav::{self, Tab},
    pages::{home::Sheets, rows::PRESS_BLEED},
    ui::{
        Icon, Type, Typo, color,
        figures::{Scale, counted, macro_ribbon, stat},
        icon, radius,
        ring::goal_ring,
        surface::{hairline, row_button},
    },
};

const RING: f32 = 84.0;
const STROKE: f32 = 9.0;

/// The glance of `day`: intake is the one headline number; the day's
/// spending sits beneath it once the ledger has any entry.
pub fn hero(day: impl Fn() -> Day + Copy + 'static) -> impl IntoElement {
    let summary = computed(move || meals::summary(day()));
    let goal = computed(settings::goal);
    let total = move || summary.with(|summary| summary.total);
    let logged = move || summary.with(|summary| summary.meals > 0);
    let progress = move || goal.get().filter(|g| *g > 0.0).map(|g| total().kcal / g);
    let over_goal = move || progress().is_some_and(|p| p > 1.0);
    let legacy = use_context::<crate::LegacyCaptureMode>().is_some();
    let sheets = Sheets::get();
    // The page's one headline figure lies on the canvas, not in a card.
    view()
        .pt(px(4.0))
        .gap(px(18.0))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_4()
                .style_when(|| font_scale() > 1.2, |s| s.flex_col().items_start())
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(6.0))
                        .child(
                            text(|| s().intake)
                                .typo(Type::Label)
                                .text_color(color::MUTED),
                        )
                        .child(
                            when(logged, move || figure(total, logged))
                                // Before the first meal: tapping opens Conversation directly.
                                .otherwise(move || {
                                    nsh_base::button()
                                        .on_press(move || {
                                            if legacy {
                                                sheets.capture_draft.set(None);
                                                sheets.capture.set(true);
                                            } else {
                                                nav::push(nav::Route::Assistant);
                                            }
                                        })
                                        .mx(px(-PRESS_BLEED))
                                        .px(px(PRESS_BLEED))
                                        .py_1()
                                        .rounded(px(radius::FIELD))
                                        .active(|s| s.bg(color::SURFACE_2))
                                        .child(
                                            text(|| s().nothing_logged)
                                                .typo(Type::Title)
                                                .text_color(color::INK),
                                        )
                                }),
                        )
                        .child(when(
                            move || !logged() || goal.get().is_some_and(|goal| goal > 0.0),
                            move || {
                                // The goal line edits the goal in place.
                                nsh_base::button()
                                    .on_press(|| crate::nav::push(crate::nav::Route::EditGoal))
                                    .accessibility_label(move || {
                                        Some(
                                            format!(
                                                "{}, {}",
                                                caption(total(), logged(), goal.get()),
                                                crate::i18n::catalog::copy("edit goal", "修改目标")
                                            )
                                            .into(),
                                        )
                                    })
                                    .min_h(px(32.0))
                                    .justify_center()
                                    .child(
                                        text(move || caption(total(), logged(), goal.get()))
                                            .typo(Type::Subhead)
                                            .tabular_nums()
                                            .text_color(move || {
                                                if over_goal() {
                                                    color::CAUTION
                                                } else {
                                                    color::MUTED
                                                }
                                            }),
                                    )
                            },
                        )),
                )
                .child(when(
                    move || logged() && progress().is_some(),
                    move || {
                        view()
                            .size(px(RING))
                            .flex_shrink_0()
                            .child(goal_ring(RING, STROKE, move || {
                                progress().unwrap_or_default() as f32
                            }))
                            .child(
                                view()
                                    .absolute()
                                    .inset_0()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        text(move || {
                                            format!(
                                                "{:.0}%",
                                                progress().unwrap_or_default() * 100.0
                                            )
                                        })
                                        .typo(Type::Callout)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .tabular_nums()
                                        .text_color(
                                            move || {
                                                if over_goal() {
                                                    color::CAUTION
                                                } else {
                                                    color::INK
                                                }
                                            },
                                        ),
                                    ),
                            )
                    },
                )),
        )
        .child(when(logged, move || {
            macro_ribbon([|| s().protein, || s().carbs, || s().fat], total, logged)
        }))
        .child(energy_burn(day))
        .child(spending(day))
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

/// The day's spending in each currency (exact, never converted; opening
/// balances, adjustments, income and transfers are not spending). A dash
/// when nothing was spent; absent until the ledger has any entry.
fn spending(day: impl Fn() -> Day + Copy + 'static) -> impl IntoElement {
    let sheets = Sheets::get();
    let ledger = computed(|| !finance::transactions_snapshot().is_empty());
    let spent = computed(move || {
        let entries = finance::transactions_snapshot();
        let date = day().0;
        navi_finance::currency::Currency::ALL
            .into_iter()
            .filter_map(|currency| {
                let spending = navi_finance::review::spending_in(&entries, date, date, currency);
                (spending.records > 0)
                    .then(|| crate::ui::currency::format(spending.total, currency))
            })
            .collect::<Vec<_>>()
    });
    let value = move || {
        spent.with(|spent| {
            if spent.is_empty() {
                "—".to_owned()
            } else {
                spent.join(" / ")
            }
        })
    };
    when(
        move || ledger.get(),
        move || {
            view().gap(px(6.0)).child(hairline(0.0)).child(
                row_button(move || {
                    nav::select(Tab::Records);
                    sheets.jump_transactions.set(Some(day()));
                })
                .mx(px(-PRESS_BLEED))
                .px(px(PRESS_BLEED))
                .py_2()
                .min_h(px(48.0))
                .rounded(px(radius::FIELD))
                .gap_2()
                .flex_wrap()
                .accessibility_label(move || {
                    Some(format!("{}, {}", s().spent_today, value()).into())
                })
                .child(
                    text(|| s().spent_today)
                        .typo(Type::Subhead)
                        .text_color(color::MUTED)
                        .flex_1(),
                )
                .child(
                    text(value)
                        .typo(Type::Headline)
                        .tabular_nums()
                        .text_color(move || {
                            if spent.with(Vec::is_empty) {
                                color::MUTED
                            } else {
                                color::INK
                            }
                        }),
                )
                .child(when(
                    move || !spent.with(Vec::is_empty),
                    || icon(Icon::ChevronRight, 15.0, color::FAINT),
                )),
            )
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

/// What is left of the goal (the ring shows how much of it is eaten), or
/// that nothing is logged yet.
fn caption(total: Nutrients, logged: bool, goal: Option<f64>) -> String {
    match (logged, goal) {
        (false, _) => s().intake_hint.to_owned(),
        (true, Some(goal)) if goal > 0.0 => s().goal_status(total.kcal, goal),
        (true, _) => s().kcal_today.to_owned(),
    }
}
