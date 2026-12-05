//! The Review tab: a unified periodic briefing across Finance and Health.
//! Leads with a compact period control band, a one-sentence insight and a
//! flat hairline 2×2 snapshot grid, then unfolds cleanly into Finance
//! (recorded spending, net-worth attribution) and Health (intake & macros,
//! weight & collapsible body-fat trends, Garmin recovery), closing with a
//! quiet period note.

use std::rc::Rc;

use navi_finance::{attribution::Outcome, currency::Currency, review as finance_review};
use nsh_base::button;
use nsh_core::{geometry::Point, prelude::*};

use super::{
    home::Sheets,
    review_calendar::{Pick, calendar, legend, month_days},
    review_charts::{chart, health_trend},
    rows::PRESS_BLEED,
};
use crate::{
    data::{body_metrics, clock, finance, garmin, meals, settings, weights},
    domain::{
        format,
        meal::Day,
        review::{self, Intake, Period},
    },
    i18n::{
        catalog::{copy, is_zh},
        s,
    },
    nav::{self, Tab},
    ui::{
        Btn, Icon, IconBtn, Size, Type, Typo, chip, color, currency,
        feedback::appear,
        figures::{Scale, macro_ribbon, stat},
        icon, radius,
        segmented::{Segment, pill_segmented},
        space,
        surface::{HAIRLINE, disclosure_chevron, hairline, row_button, section},
        theme::motion,
    },
};

#[derive(Clone, Default, PartialEq)]
struct RequestedWeek(Option<Day>);

pub(super) fn locate(day: Day) {
    global::<RequestedWeek>().set(RequestedWeek(Some(day)));
}

#[derive(Clone, Copy)]
struct Anchors {
    spending: Signal<f32>,
    net_worth: Signal<f32>,
    intake: Signal<f32>,
    weight: Signal<f32>,
    recovery: Signal<f32>,
}

impl Anchors {
    fn new() -> Self {
        Self {
            spending: signal(0.0),
            net_worth: signal(0.0),
            intake: signal(0.0),
            weight: signal(0.0),
            recovery: signal(0.0),
        }
    }
}

/// The Review tab's content.
pub fn review_tab() -> impl IntoElement {
    let period = signal(Period::Week);
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if crate::preview::review_month() {
        period.set(Period::Month);
    }
    // Periods back from the current one.
    let back = signal(0_i32);
    effect(move || {
        if let Some(day) = global::<RequestedWeek>().get().0 {
            untracked(|| {
                let today = clock::today();
                let start =
                    review::period_days_starting(Period::Week, today, 0, s().week_start())[0];
                back.set((start.days_since(day) + 6).div_euclid(7).max(0));
                period.set(Period::Week);
                global::<RequestedWeek>().set(RequestedWeek(None));
            });
        }
    });
    let days = computed(move || {
        review::period_days_starting(period.get(), clock::today(), back.get(), s().week_start())
    });
    let before = computed(move || {
        review::period_days_starting(
            period.get(),
            clock::today(),
            back.get() + 1,
            s().week_start(),
        )
    });
    let has_ledger = computed(|| !finance::transactions_snapshot().is_empty());
    let selected_currency = signal(Currency::CNY);
    // Keep Briefing and Recorded Spending on the exact same currency: if CNY has
    // no spending in the current period while a foreign currency does, switch
    // seamlessly so the two views never contradict each other.
    effect(move || {
        let current_days = days.get();
        let from = current_days[0];
        let to = Day(current_days[current_days.len() - 1].0.min(clock::today().0));
        let entries = finance::transactions_snapshot();
        let cur = selected_currency.get_untracked();
        if finance_review::spending_in(&entries, from.0, to.0, cur).records == 0
            && let Some(active) = Currency::ALL
                .into_iter()
                .find(|&c| finance_review::spending_in(&entries, from.0, to.0, c).records > 0)
        {
            selected_currency.set(active);
        }
    });
    let list = element_ref();
    let anchors = Anchors::new();
    let scroll_to_anchor = move |target: Signal<f32>| {
        let inset = untracked(|| safe_area().top.0) + 12.0;
        let y = (target.get_untracked() - inset).max(0.0);
        list.scroll_to(
            Point {
                x: px(0.0),
                y: px(y),
            },
            !untracked(reduce_motion),
        );
    };
    let seen = stored(untracked(|| nav::retap_count(Tab::Review)));
    effect(move || {
        let count = nav::retap_count(Tab::Review);
        if count != seen.replace(count) {
            list.scroll_to(
                Point {
                    x: px(0.0),
                    y: px(0.0),
                },
                !untracked(reduce_motion),
            );
        }
    });
    view()
        .flex_1()
        .relative()
        .child(
            scroll()
                .flex_1()
                .element_ref(&list)
                .on_scroll(crate::pages::dock::follow_scroll())
                .child(
                    view()
                        .px(px(space::GUTTER))
                        .pt_safe_area_plus(px(12.0))
                        .pb(move || px(crate::pages::home::dock_top_inset() + 28.0))
                        .gap(px(20.0))
                        // Unified compact header: page title, Week/Month switch, and centered date stepper.
                        .child(top_controls(period, back, days))
                        .child(super::review_reading::period_strip(period, back))
                        // Period briefing: one observed headline + jumpable cross-domain snapshot strip.
                        .child(briefing(
                            period,
                            days,
                            before,
                            selected_currency,
                            anchors,
                            scroll_to_anchor,
                        ))
                        .child(super::review_reading::reading_section(
                            period,
                            back,
                            days,
                            before,
                            selected_currency,
                        ))
                        .child(super::review_reading::ask_bar(days))
                        // Chapter 1: Finance (shown only once the ledger has records — no phantom gaps).
                        .child(when(
                            move || has_ledger.get(),
                            move || chapter_heading(|| copy("Finance", "财务")),
                        ))
                        .child(when(
                            move || has_ledger.get(),
                            move || {
                                view()
                                    .on_layout(move |b: &Bounds<Points>| {
                                        anchors.spending.set(b.origin.y.0)
                                    })
                                    .child(super::finance_review::spending_section(
                                        days,
                                        before,
                                        period,
                                        selected_currency,
                                        true,
                                    ))
                            },
                        ))
                        .child(when(
                            move || has_ledger.get(),
                            move || {
                                super::review_cashflow::cash_flow_section(
                                    period,
                                    days,
                                    selected_currency,
                                )
                            },
                        ))
                        .child(when(
                            move || has_ledger.get(),
                            move || {
                                view()
                                    .on_layout(move |b: &Bounds<Points>| {
                                        anchors.net_worth.set(b.origin.y.0)
                                    })
                                    .child(super::net_worth_review::net_worth_section(days))
                            },
                        ))
                        // Chapter 2: Health (chapter heading appears when paired with Finance).
                        .child(when(
                            move || has_ledger.get(),
                            move || chapter_heading(|| copy("Health", "健康")),
                        ))
                        .child(
                            view()
                                .on_layout(move |b: &Bounds<Points>| {
                                    anchors.intake.set(b.origin.y.0)
                                })
                                .child(intake_section(period, days, has_ledger)),
                        )
                        .child(when(
                            move || !weights::all().is_empty(),
                            move || {
                                view()
                                    .on_layout(move |b: &Bounds<Points>| {
                                        anchors.weight.set(b.origin.y.0)
                                    })
                                    .child(weight_section(days))
                            },
                        ))
                        .child(when(
                            || garmin::connected() || garmin::has_any_data(),
                            move || {
                                view()
                                    .on_layout(move |b: &Bounds<Points>| {
                                        anchors.recovery.set(b.origin.y.0)
                                    })
                                    .child(recovery_section(days, before))
                            },
                        ))
                        // Closing reflection note.
                        .child(super::review_note::note_editor(days)),
                ),
        )
        // Subtle status-bar dissolve so scrolled numerals never collide with system icons.
        .child(
            view()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(move || px(safe_area().top.0 + 14.0))
                .bg_linear_to_b()
                .gradient_from(color::CANVAS)
                .gradient_to(color::CANVAS.opacity(0.0))
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
        )
}

/// Compact title + Week/Month switcher paired tightly with the period stepper.
fn top_controls(
    period: Signal<Period>,
    back: Signal<i32>,
    days: Memo<Vec<Day>>,
) -> impl IntoElement {
    let month = move || period.get() == Period::Month;
    view()
        .gap(px(8.0))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(|| s().review)
                        .typo(Type::LargeTitle)
                        .text_color(color::INK)
                        .role(AccessibilityRole::Header),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .ml(auto())
                        // Weeks return through the period strip; months keep a quick return.
                        .child(when(
                            move || back.get() > 0 && month(),
                            move || {
                                Btn::ghost()
                                    .size(Size::Small)
                                    .label(move || copy("This month", "本月").into())
                                    .on_press(move || back.set(0))
                            },
                        ))
                        .child(
                            view()
                                .min_w(|| px(132.0 * font_scale().max(1.0)))
                                .max_w(relative(1.0))
                                .child(pill_segmented(
                                    vec![
                                        Segment::new(Period::Week, || s().week_label.into()),
                                        Segment::new(Period::Month, || s().month_label.into()),
                                    ],
                                    move || period.get(),
                                    move |p| {
                                        if p == period.get_untracked() {
                                            return;
                                        }
                                        let next_back = if back.get_untracked() == 0 {
                                            0
                                        } else {
                                            let today = clock::today();
                                            let anchor =
                                                days.with_untracked(|d| d[d.len() - 1].min(today));
                                            match p {
                                                Period::Month => {
                                                    let months = (today.0.year() as i32
                                                        - anchor.0.year() as i32)
                                                        * 12
                                                        + (today.0.month() as i32
                                                            - anchor.0.month() as i32);
                                                    months.max(0)
                                                }
                                                Period::Week => {
                                                    let start = review::period_days_starting(
                                                        Period::Week,
                                                        today,
                                                        0,
                                                        s().week_start(),
                                                    )[0];
                                                    (start.days_since(anchor) + 6)
                                                        .div_euclid(7)
                                                        .max(0)
                                                }
                                            }
                                        };
                                        period.set(p);
                                        back.set(next_back);
                                    },
                                )),
                        ),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(
                    IconBtn::new(Icon::ChevronLeft, move || {
                        if month() {
                            s().previous_month
                        } else {
                            s().previous_week
                        }
                        .into()
                    })
                    .on_press(move || back.update(|b| *b += 1)),
                )
                .child(
                    text(move || {
                        let today = clock::today();
                        days.with(|d| {
                            if month() {
                                s().month_name(d[0])
                            } else {
                                s().week_span_for(d[0], d[d.len() - 1], today)
                            }
                        })
                    })
                    .flex_1()
                    .text_center()
                    .typo(Type::Headline)
                    .tabular_nums()
                    .text_color(color::INK),
                )
                .child(
                    IconBtn::new(Icon::ChevronRight, move || {
                        if month() {
                            s().next_month
                        } else {
                            s().next_week
                        }
                        .into()
                    })
                    .on_press(move || back.update(|b| *b = (*b - 1).max(0)))
                    .disabled(move || back.get() == 0),
                ),
        )
}

fn chapter_heading(title: fn() -> &'static str) -> impl IntoElement {
    view()
        .pt(px(10.0))
        .gap(px(8.0))
        .child(view().h(px(1.0)).bg(color::LINE_STRONG))
        .child(
            text(title)
                .typo(Type::Label)
                .text_color(color::MUTED)
                .role(AccessibilityRole::Header),
        )
}

fn intake_of(days: Vec<Day>) -> Intake {
    let summaries: Vec<_> = days.into_iter().map(meals::summary).collect();
    review::intake(&summaries)
}

struct SnapshotCell {
    label: &'static str,
    value: Option<String>,
    unit: String,
    caption: String,
    target: Signal<f32>,
}

/// Executive briefing at the top of Review: one observed change sentence
/// paired with a jumpable cross-domain index sharing exact state with the chapters below.
fn briefing(
    period: Signal<Period>,
    days: Memo<Vec<Day>>,
    before: Memo<Vec<Day>>,
    selected_currency: Signal<Currency>,
    anchors: Anchors,
    jump: impl Fn(Signal<f32>) + Copy + 'static,
) -> impl IntoElement {
    view()
        .gap(px(14.0))
        .child(summary(period, days, before))
        .child(dynamic(move || {
            let current_days = days.get();
            let previous_days = before.get();
            let from = current_days[0];
            let to = Day(current_days[current_days.len() - 1].0.min(clock::today().0));
            let full_end = match period.get() {
                Period::Week => from.plus_days(6).0,
                Period::Month => from.0.last_of_month(),
            };
            let previous_to = finance_review::comparison_end(
                from.0,
                full_end,
                previous_days[0].0,
                previous_days[previous_days.len() - 1].0,
                clock::today().0,
            );
            let entries = finance::transactions_snapshot();
            let has_ledger = !entries.is_empty();
            let mut cells: Vec<SnapshotCell> = Vec::with_capacity(4);

            if has_ledger {
                // Use the exact same selected currency as Recorded Spending,
                // noting any additional active currencies in the same period.
                let spending_currency = selected_currency.get();
                let extra_currencies: Vec<&'static str> = Currency::ALL
                    .into_iter()
                    .filter(|&c| {
                        c != spending_currency
                            && finance_review::spending_in(&entries, from.0, to.0, c).records > 0
                    })
                    .map(|c| c.code())
                    .collect();
                let cur_spend =
                    finance_review::spending_in(&entries, from.0, to.0, spending_currency);
                let prev_spend = finance_review::spending_in(
                    &entries,
                    previous_days[0].0,
                    previous_to,
                    spending_currency,
                );
                let spend_value = (cur_spend.records > 0)
                    .then(|| currency::format(cur_spend.total, spending_currency));
                let mut spend_caption = if cur_spend.records == 0 {
                    copy("No spending", "暂无支出").to_owned()
                } else if prev_spend.records > 0 {
                    let delta = i128::from(cur_spend.total) - i128::from(prev_spend.total);
                    if delta == 0 {
                        copy("Same as prior", "与上期持平").to_owned()
                    } else {
                        let mag = currency::difference_magnitude(
                            cur_spend.total,
                            prev_spend.total,
                            spending_currency,
                        );
                        let sign = if delta > 0 { "+" } else { "−" };
                        format!("{} {sign}{mag}", copy("vs prior", "较上期"))
                    }
                } else {
                    copy("No prior data", "无上期对比").to_owned()
                };
                if !extra_currencies.is_empty() {
                    spend_caption.push_str(&format!(" · +{}", extra_currencies.join("/")));
                }
                cells.push(SnapshotCell {
                    label: copy("Spending", "支出"),
                    value: spend_value,
                    unit: String::new(),
                    caption: spend_caption,
                    target: anchors.spending,
                });

                // Net worth cell.
                let outcome = super::net_worth_review::period_outcome(&current_days);
                let (nw_value, nw_caption) = match outcome {
                    Some(Outcome::Complete(a)) => {
                        let change = a.change();
                        let top_driver = a
                            .parts()
                            .into_iter()
                            .filter(|(_, amt)| *amt != 0)
                            .max_by_key(|(_, amt)| amt.unsigned_abs())
                            .map(|(part, amt)| {
                                format!(
                                    "{} {}",
                                    s().net_worth_part(part),
                                    currency::signed(amt, Currency::CNY)
                                )
                            })
                            .unwrap_or_else(|| copy("Unchanged", "本期持平").to_owned());
                        (Some(currency::signed(change, Currency::CNY)), top_driver)
                    }
                    Some(Outcome::Missing(missing)) => (None, s().net_worth_missing(&missing)),
                    None => (None, String::new()),
                };
                cells.push(SnapshotCell {
                    label: copy("Net worth", "净资产"),
                    value: nw_value,
                    unit: String::new(),
                    caption: nw_caption,
                    target: anchors.net_worth,
                });
            }

            // Intake cell (when meals exist in this period).
            let intake = intake_of(current_days.clone());
            if let Some(avg) = intake.average {
                cells.push(SnapshotCell {
                    label: s().daily_intake,
                    value: Some(format::kcal(avg.kcal)),
                    unit: s().kcal.to_owned(),
                    caption: if is_zh() {
                        format!("{}/{} 天", intake.logged_days, intake.kcal.len())
                    } else {
                        format!("{}/{} days", intake.logged_days, intake.kcal.len())
                    },
                    target: anchors.intake,
                });
            }

            // Weight cell, falling back to Garmin sleep when no weight exists.
            let period_weights = weights::window(to, to.days_since(from) + 1);
            if let Some(latest) = period_weights.last().copied() {
                let all_w = weights::all();
                let trend = crate::domain::weight::trend_weight(&all_w, to);
                let shown_kg = trend.unwrap_or(latest.kg);
                let delta = review::weight_change(&all_w, from, to);
                let caption = match delta {
                    Some(d) => {
                        let sign = if d > 0.05 {
                            "+"
                        } else if d < -0.05 {
                            "−"
                        } else {
                            ""
                        };
                        if sign.is_empty() {
                            copy("Steady", "走势平稳").to_owned()
                        } else {
                            format!("{sign}{} kg", s().kg(d.abs()))
                        }
                    }
                    None => s().short_date(latest.day),
                };
                cells.push(SnapshotCell {
                    label: s().weight_week,
                    value: Some(s().kg(shown_kg)),
                    unit: "kg".to_owned(),
                    caption,
                    target: anchors.weight,
                });
            } else if garmin::connected() || garmin::has_any_data() {
                let measured: Vec<_> = current_days
                    .iter()
                    .copied()
                    .filter_map(garmin::on)
                    .collect();
                let rec = review::recovery(&measured);
                if rec.days > 0 {
                    cells.push(SnapshotCell {
                        label: s().avg_sleep,
                        value: rec.sleep_seconds.map(|v| s().sleep_time(v as u32)),
                        unit: String::new(),
                        caption: rec
                            .sleep_score
                            .map(|v| s().sleep_score(v.round() as u8))
                            .unwrap_or_else(|| days_count_label(rec.days)),
                        target: anchors.recovery,
                    });
                }
            }

            untracked(move || {
                // Only render the executive strip when at least two dimensions are active;
                // a single-metric period leads directly with its section without duplication.
                if cells.len() < 2 {
                    return view().into_element();
                }
                let mut rows = Vec::new();
                let mut iter = cells.into_iter();
                while let Some(first_cell) = iter.next() {
                    rows.push((first_cell, iter.next()));
                }
                let stacked = || font_scale() > 1.2 || window().width.0 < 340.0;
                view()
                    .test_id("review-briefing")
                    .child(hairline(0.0))
                    .children(
                        rows.into_iter()
                            .enumerate()
                            .map(move |(idx, (left, right))| {
                                view()
                                    .child((idx > 0).then(|| hairline(0.0)))
                                    .child(match right {
                                        Some(right) => view()
                                            .flex_row()
                                            .items_stretch()
                                            .style_when(stacked, |s| s.flex_col())
                                            .child(snapshot_tile(left, jump))
                                            .child(grid_divider(stacked))
                                            .child(snapshot_tile(right, jump))
                                            .into_element(),
                                        None => snapshot_tile(left, jump).into_element(),
                                    })
                            }),
                    )
                    .child(hairline(0.0))
                    .into_element()
            })
        }))
}

fn snapshot_tile(
    cell: SnapshotCell,
    jump: impl Fn(Signal<f32>) + Copy + 'static,
) -> impl IntoElement {
    let SnapshotCell {
        label,
        value,
        unit,
        caption,
        target,
    } = cell;
    let accessible = {
        let reading = match (&value, unit.is_empty()) {
            (Some(v), true) => v.clone(),
            (Some(v), false) => format!("{v} {unit}"),
            (None, _) => "—".to_owned(),
        };
        if caption.is_empty() {
            format!("{label}, {reading}")
        } else {
            format!("{label}, {reading}, {caption}")
        }
    };
    let stacked = || font_scale() > 1.2 || window().width.0 < 340.0;
    button()
        .on_press(move || jump(target))
        .flex_1()
        .min_w(px(0.0))
        .style_when(stacked, |s| s.flex_grow(0.0).basis(auto()))
        .px(px(6.0))
        .py(px(12.0))
        .gap(px(4.0))
        .rounded(px(radius::FIELD))
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(color::SURFACE_2))
        .active(|s| s.bg(color::SUNKEN))
        .focus_visible(|s| s.bg(color::SURFACE_2))
        .accessibility_label(move || Some(accessible.clone().into()))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_1()
                .child(
                    text(label)
                        .typo(Type::Caption)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color::MUTED)
                        .number_of_lines(1)
                        .flex_1(),
                )
                .child(icon(Icon::ChevronDown, 12.0, color::FAINT)),
        )
        .child(
            view()
                .flex_row()
                .items_baseline()
                .gap(px(3.0))
                .min_w(px(0.0))
                .child(
                    text(value.clone().unwrap_or_else(|| "—".to_owned()))
                        .typo(Type::Figure)
                        .tabular_nums()
                        .number_of_lines(1)
                        .shrink_to_fit(0.72)
                        .flex_shrink(1.0_f32)
                        .min_w(px(0.0))
                        .text_color(if value.is_some() {
                            color::INK
                        } else {
                            color::MUTED
                        }),
                )
                .child((value.is_some() && !unit.is_empty()).then(|| {
                    text(unit)
                        .typo(Type::Caption)
                        .text_color(color::MUTED)
                        .number_of_lines(1)
                })),
        )
        .child(
            text(caption)
                .typo(Type::Caption)
                .tabular_nums()
                .text_color(color::MUTED)
                .number_of_lines(1),
        )
}

/// Hairline between two columns; turns horizontal when stacked.
fn grid_divider(stacked: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
    view()
        .w(px(HAIRLINE))
        .my(px(10.0))
        .mx(px(4.0))
        .style_when(stacked, |s| {
            s.w_full().h(px(HAIRLINE)).my(px(0.0)).mx(px(0.0))
        })
        .bg(color::LINE)
}

/// One measured change across the period.
fn summary(
    period: Signal<Period>,
    days: Memo<Vec<Day>>,
    before: Memo<Vec<Day>>,
) -> impl IntoElement {
    let line = computed(move || {
        let current_days = days.get();
        let previous_days = before.get();
        let from = current_days[0];
        let to = *current_days.last().unwrap();
        let full_end = if period.get() == Period::Month {
            from.0.last_of_month()
        } else {
            from.plus_days(6).0
        };
        let previous_to = finance_review::comparison_end(
            from.0,
            full_end,
            previous_days[0].0,
            previous_days.last().unwrap().0,
            clock::today().0,
        );
        let net_worth = super::net_worth_review::period_outcome(&current_days);
        let average = intake_of(current_days).average.map(|a| a.kcal);
        let previous = intake_of(
            previous_days
                .into_iter()
                .filter(|d| d.0 <= previous_to)
                .collect(),
        )
        .average
        .map(|a| a.kcal);
        let change = average.zip(previous).map(|(a, p)| a - p);
        let weight = (from != to)
            .then(|| review::weight_change(&weights::all(), from, to))
            .flatten();
        // Health leads when it has a real period change; a ledger-only or
        // steady-health period still surfaces its net-worth change.
        s().review_summary(change, weight)
            .or_else(|| match net_worth {
                Some(Outcome::Complete(a)) if a.change() != 0 => Some(s().net_worth_summary(
                    &currency::format(a.change().abs(), Currency::CNY),
                    a.change() > 0,
                )),
                _ => None,
            })
    });
    when(
        move || line.with(Option::is_some),
        move || {
            text(move || line.get().unwrap_or_default())
                .typo(Type::Title)
                .text_color(color::INK)
        },
    )
}

fn intake_section(
    period: Signal<Period>,
    days: Memo<Vec<Day>>,
    has_ledger: Memo<bool>,
) -> impl IntoElement {
    let intake = computed(move || intake_of(days.get()));
    let goal = computed(settings::goal);
    let average = move || intake.with(|i| i.average.map(|a| a.kcal));
    let container = if has_ledger.get_untracked() {
        view().pt_1()
    } else {
        section()
    };
    container
        .gap_4()
        .child(
            view()
                .gap(px(4.0))
                .child(
                    text(|| s().daily_intake)
                        .typo(Type::Headline)
                        .text_color(color::INK)
                        .role(AccessibilityRole::Header),
                )
                .child(when(
                    move || average().is_some(),
                    move || {
                        view()
                            .gap(px(2.0))
                            .child(stat(
                                move || average().map(format::kcal),
                                || s().kcal_per_logged_day.to_owned(),
                                Scale::Section,
                            ))
                            .child(
                                text(move || {
                                    let (over, logged, of) = intake.with(|i| {
                                        (
                                            goal.get().map_or(0, |g| review::over_goal(&i.kcal, g)),
                                            i.logged_days,
                                            i.kcal.len(),
                                        )
                                    });
                                    let caption_goal = if period.get() == Period::Month {
                                        goal.get()
                                    } else {
                                        None // The weekly chart already labels its goal line.
                                    };
                                    s().intake_caption(caption_goal, over, logged, of)
                                })
                                .typo(Type::Caption)
                                .tabular_nums()
                                .text_color(color::MUTED),
                            )
                    },
                )),
        )
        .child(
            when(
                move || average().is_some(),
                move || {
                    view()
                        .gap_4()
                        .child(dynamic(move || {
                            let kcal = intake.with(|i| i.kcal.clone());
                            let (days, goal) = (days.get(), goal.get());
                            if period.get() == Period::Month {
                                let weighed: Vec<bool> =
                                    days.iter().map(|&d| weights::on(d).is_some()).collect();
                                let any_weighed = weighed.iter().any(|&w| w);
                                let start = s().week_start();
                                untracked(move || {
                                    let sheets = Sheets::get();
                                    let pick: Pick = Rc::new(move |day| {
                                        nav::select(Tab::Records);
                                        sheets.jump_to.set(Some(day));
                                    });
                                    appear(
                                        0,
                                        view()
                                            .gap(px(10.0))
                                            .child(calendar(
                                                month_days(&days, &kcal, &weighed),
                                                goal,
                                                start,
                                                Some(pick),
                                            ))
                                            .child(legend(goal.is_some(), any_weighed)),
                                    )
                                    .into_element()
                                })
                            } else {
                                untracked(move || chart(days, kcal, goal).into_element())
                            }
                        }))
                        .child(macro_ribbon(
                            [|| s().protein, || s().carbs, || s().fat],
                            move || intake.with(|i| i.average.unwrap_or_default()),
                            move || intake.with(|i| i.average.is_some()),
                        ))
                        .child(when(
                            move || {
                                intake.with(|i| i.average.as_ref().and_then(|a| a.extra).is_some())
                            },
                            move || {
                                text(move || {
                                    let extra = intake
                                        .with(|i| i.average.as_ref().and_then(|a| a.extra))
                                        .unwrap_or_default();
                                    s().extras_line(&extra, true)
                                })
                                .typo(Type::Caption)
                                .tabular_nums()
                                .text_color(color::MUTED)
                            },
                        ))
                },
            )
            .otherwise(|| {
                text(|| s().no_week_data)
                    .typo(Type::Subhead)
                    .text_color(color::MUTED)
            }),
        )
}

/// The chart windows the weight section offers, ending at the period's last day.
#[derive(Debug, Clone, Copy, PartialEq)]
enum WeightRange {
    D30,
    D90,
}

impl WeightRange {
    fn days(self) -> i32 {
        match self {
            WeightRange::D30 => 30,
            WeightRange::D90 => 90,
        }
    }
}

fn weight_section(days: Memo<Vec<Day>>) -> impl IntoElement {
    let range = signal(WeightRange::D30);
    let fat_open = signal(false);
    // Show whenever there is any weight recorded in the trailing 90-day chart
    // window ending at this period, so the chart never vanishes on Monday morning.
    let window_entries = computed(move || {
        let last = days.with(|d| d[d.len() - 1]).min(clock::today());
        weights::window(last, 90)
    });
    let latest = move || window_entries.with(|e| e.last().copied());
    when(
        move || latest().is_some(),
        move || {
            section()
                .gap_3()
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(|| s().weight_week)
                                .typo(Type::Headline)
                                .text_color(color::INK)
                                .flex_1()
                                .role(AccessibilityRole::Header),
                        )
                        .child(
                            nsh_base::toggle_group()
                                .flex_row()
                                .gap_2()
                                .child(chip(
                                    || s().range_30d.into(),
                                    move || range.get() == WeightRange::D30,
                                    move || range.set(WeightRange::D30),
                                ))
                                .child(chip(
                                    || s().range_90d.into(),
                                    move || range.get() == WeightRange::D90,
                                    move || range.set(WeightRange::D90),
                                )),
                        ),
                )
                .child(dynamic(move || {
                    let last = days.with(|d| d[d.len() - 1]).min(clock::today());
                    let active_range = range.get();
                    let days_span = active_range.days();
                    let range_tag = match active_range {
                        WeightRange::D30 => s().range_30d,
                        WeightRange::D90 => s().range_90d,
                    };
                    // The first plotted mean also needs the preceding six days.
                    let history = weights::window(last, days_span + 6);
                    let first = last.plus_days(1 - days_span);
                    let points: Vec<(Day, Option<f64>)> = (0..days_span)
                        .map(|offset| {
                            let day = first.plus_days(offset);
                            (day, crate::domain::weight::trend_weight(&history, day))
                        })
                        .collect();
                    let trend_count = points.iter().filter(|(_, y)| y.is_some()).count();
                    let raw_in_window: Vec<(Day, Option<f64>)> = history
                        .iter()
                        .filter(|w| w.day >= first && w.day <= last)
                        .map(|w| (w.day, Some(w.kg)))
                        .collect();
                    let goal = settings::goal_kg();
                    let latest_reading = latest();
                    let latest_trend = points.iter().rev().find_map(|(_, y)| *y);
                    let mut note_parts = Vec::new();
                    if let Some(delta) = review::weight_change(&history, first, last) {
                        let sign = if delta > 0.05 {
                            "+"
                        } else if delta < -0.05 {
                            "−"
                        } else {
                            ""
                        };
                        if !sign.is_empty() {
                            note_parts
                                .push(format!("{range_tag} {sign}{} kg", s().kg(delta.abs())));
                        }
                    }
                    if let (Some(current_kg), Some(goal_kg)) = (latest_trend, goal) {
                        note_parts.push(s().to_goal(current_kg - goal_kg));
                    }
                    let summary_note = (!note_parts.is_empty()).then(|| note_parts.join(" · "));

                    // A model switch is not a change in the body. Keep each
                    // algorithm's observations in its own labelled curve.
                    let mut fat_all = std::collections::BTreeMap::<String, Vec<(Day, f64)>>::new();
                    let mut latest_fat: Option<(Day, f64, String)> = None;
                    for metric in body_metrics::window(last, days_span) {
                        let algorithm =
                            navi_health::bodycomp::Algorithm::from_model_id(&metric.metrics.model);
                        let key = algorithm
                            .map(|a| a.id())
                            .unwrap_or(&metric.metrics.model)
                            .to_owned();
                        if latest_fat.as_ref().is_none_or(|(d, _, _)| metric.day >= *d) {
                            let algo_label = algorithm
                                .map(crate::scale::algorithm_name)
                                .unwrap_or(s().scale_estimate)
                                .to_owned();
                            latest_fat =
                                Some((metric.day, metric.metrics.body_fat_percent, algo_label));
                        }
                        fat_all
                            .entry(key)
                            .or_default()
                            .push((metric.day, metric.metrics.body_fat_percent));
                    }
                    let fat_curves: Vec<_> = fat_all
                        .iter()
                        .filter(|(_, pts)| pts.len() >= 2)
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    let fat_singles: Vec<_> = fat_all
                        .iter()
                        .filter(|(_, pts)| pts.len() == 1)
                        .map(|(k, v)| (k.clone(), v[0]))
                        .collect();

                    untracked(move || {
                        let mut body = view().gap_3();
                        if trend_count >= 1 {
                            body = body.child(health_trend(
                                s().trend_average.into(),
                                first,
                                last,
                                points,
                                goal,
                                color::ACCENT,
                                |v| format!("{} kg", s().kg(v)),
                                summary_note,
                            ));
                        } else if raw_in_window.len() >= 2 {
                            body = body.child(health_trend(
                                copy("Weigh-ins", "单次称重").into(),
                                first,
                                last,
                                raw_in_window,
                                goal,
                                color::ACCENT,
                                |v| format!("{} kg", s().kg(v)),
                                None,
                            ));
                        } else if let Some(w) = latest_reading {
                            body = body
                                .child(stat(
                                    move || Some(s().kg(w.kg)),
                                    || "kg".to_owned(),
                                    Scale::Section,
                                ))
                                .child(
                                    text(s().long_date(w.day))
                                        .typo(Type::Caption)
                                        .tabular_nums()
                                        .text_color(color::MUTED),
                                );
                        }
                        if !fat_curves.is_empty() {
                            let (fat_readout, fat_meta) = latest_fat
                                .as_ref()
                                .map(|(d, pct, algo)| {
                                    (
                                        format!("{pct:.1}%"),
                                        format!("{algo} · {}", s().short_date(*d)),
                                    )
                                })
                                .unwrap_or_else(|| ("—".to_owned(), String::new()));
                            let readout_for_label = fat_readout.clone();
                            body = body.child(hairline(0.0)).child(
                                nsh_base::collapsible()
                                    .open(fat_open)
                                    .child(
                                        row_button(move || fat_open.update(|o| *o = !*o))
                                            .mx(px(-PRESS_BLEED))
                                            .px(px(PRESS_BLEED))
                                            .py(px(6.0))
                                            .min_h(px(48.0))
                                            .rounded(px(radius::FIELD))
                                            .gap_2()
                                            .accessibility_label(move || {
                                                Some(
                                                    format!(
                                                        "{}, {}, {}",
                                                        s().body_fat,
                                                        readout_for_label,
                                                        s().net_worth_details(fat_open.get())
                                                    )
                                                    .into(),
                                                )
                                            })
                                            .child(
                                                view()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .gap(px(1.0))
                                                    .child(
                                                        text(|| s().body_fat)
                                                            .typo(Type::Body)
                                                            .text_color(color::INK),
                                                    )
                                                    .child((!fat_meta.is_empty()).then(|| {
                                                        text(fat_meta)
                                                            .typo(Type::Caption)
                                                            .tabular_nums()
                                                            .text_color(color::MUTED)
                                                    })),
                                            )
                                            .child(
                                                text(fat_readout)
                                                    .typo(Type::Subhead)
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .tabular_nums()
                                                    .text_color(color::INK),
                                            )
                                            .child(disclosure_chevron(fat_open)),
                                    )
                                    .content(dynamic(move || {
                                        view()
                                            .pt_2()
                                            .gap_4()
                                            .children(fat_curves.iter().map(move |(model, pts)| {
                                                let label =
                                                    navi_health::bodycomp::Algorithm::from_id(
                                                        model,
                                                    )
                                                    .map(crate::scale::algorithm_name)
                                                    .unwrap_or(s().scale_estimate);
                                                health_trend(
                                                    label.into(),
                                                    first,
                                                    last,
                                                    pts.iter()
                                                        .map(|&(d, v)| (d, Some(v)))
                                                        .collect(),
                                                    None,
                                                    color::ACCENT.opacity(0.55),
                                                    |v| format!("{v:.1}%"),
                                                    None,
                                                )
                                            }))
                                            .children(fat_singles.iter().map(|(model, (d, v))| {
                                                let label =
                                                    navi_health::bodycomp::Algorithm::from_id(
                                                        model,
                                                    )
                                                    .map(crate::scale::algorithm_name)
                                                    .unwrap_or(s().scale_estimate);
                                                view()
                                                    .flex_row()
                                                    .items_baseline()
                                                    .gap_2()
                                                    .child(
                                                        text(format!(
                                                            "{label} · {}",
                                                            s().short_date(*d)
                                                        ))
                                                        .typo(Type::Caption)
                                                        .tabular_nums()
                                                        .text_color(color::MUTED)
                                                        .flex_1(),
                                                    )
                                                    .child(
                                                        text(format!("{v:.1}%"))
                                                            .typo(Type::Subhead)
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .tabular_nums()
                                                            .text_color(color::INK),
                                                    )
                                            }))
                                    })),
                            );
                        } else if let Some((fat_day, pct, algo)) = latest_fat {
                            body = body.child(hairline(0.0)).child(
                                view()
                                    .flex_row()
                                    .items_baseline()
                                    .gap_2()
                                    .py(px(6.0))
                                    .child(
                                        text(|| s().body_fat)
                                            .typo(Type::Body)
                                            .text_color(color::INK)
                                            .flex_1(),
                                    )
                                    .child(
                                        text(format!("{algo} · {}", s().short_date(fat_day)))
                                            .typo(Type::Caption)
                                            .tabular_nums()
                                            .text_color(color::MUTED),
                                    )
                                    .child(
                                        text(format!("{pct:.1}%"))
                                            .typo(Type::Subhead)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .tabular_nums()
                                            .text_color(color::INK),
                                    ),
                            );
                        }
                        body.into_element()
                    })
                }))
        },
    )
}

fn days_count_label(n: usize) -> String {
    if n == 0 {
        return String::new();
    }
    if is_zh() {
        format!("记录 {n} 天")
    } else if n == 1 {
        "1 day".to_owned()
    } else {
        format!("{n} days")
    }
}

fn recovery_section(days: Memo<Vec<Day>>, before: Memo<Vec<Day>>) -> impl IntoElement {
    effect(move || {
        if nav::tab() != Tab::Review || !garmin::connected() {
            return;
        }
        let cur = days.get();
        let prev = before.get();
        if let (Some(&from), Some(&to)) = (prev.first().or(cur.first()), cur.last())
            && !garmin::is_range_covered(from, to)
        {
            garmin::request_range(from, to, false);
        }
    });
    let period_covered = computed(move || {
        let cur = days.get();
        match (cur.first(), cur.last()) {
            (Some(&from), Some(&to)) => garmin::is_range_covered(from, to),
            _ => true,
        }
    });
    let summary = computed(move || {
        let cur_days = days.get();
        let total_days = cur_days.len();
        let measured: Vec<_> = cur_days.into_iter().filter_map(garmin::on).collect();
        let prev_measured: Vec<_> = before.get().into_iter().filter_map(garmin::on).collect();
        let rec = review::recovery(&measured);
        let prev = review::recovery(&prev_measured);
        let sleep_days = measured
            .iter()
            .filter(|d| d.sleep_seconds.is_some())
            .count();
        let hr_days = measured.iter().filter(|d| d.resting_hr.is_some()).count();
        let hrv_days = measured.iter().filter(|d| d.hrv_ms.is_some()).count();
        let steps_days = measured.iter().filter(|d| d.steps.is_some()).count();
        (
            rec, prev, total_days, sleep_days, hr_days, hrv_days, steps_days,
        )
    });
    let stacked = || font_scale() > 1.2 || window().width.0 < 340.0;
    let delta_int = |cur: Option<f64>,
                     prev: Option<f64>,
                     unit: &'static str,
                     fallback_days: usize,
                     total: usize| {
        if let (Some(c), Some(p)) = (cur, prev) {
            let d = (c - p).round() as i64;
            if d == 0 {
                return copy("Same as prior", "与上期持平").to_owned();
            }
            let sign = if d > 0 { "+" } else { "−" };
            let mag = format::kcal(d.abs() as f64);
            return if unit.is_empty() {
                format!("{sign}{mag} {}", copy("vs prior", "较上期"))
            } else {
                format!("{sign}{mag} {unit}")
            };
        }
        if fallback_days < total && fallback_days > 0 {
            days_count_label(fallback_days)
        } else {
            String::new()
        }
    };
    let tile = move |glyph: Icon,
                     name: fn() -> &'static str,
                     value: Box<dyn Fn() -> Option<(String, String)>>,
                     detail: Box<dyn Fn() -> String>| {
        view()
            .flex_1()
            .min_w(px(0.0))
            .style_when(stacked, |s| s.flex_grow(0.0).basis(auto()))
            .px(px(6.0))
            .py(px(12.0))
            .gap(px(5.0))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .child(icon(glyph, 15.0, color::MUTED))
                    .child(
                        text(name)
                            .typo(Type::Caption)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::MUTED)
                            .number_of_lines(1),
                    ),
            )
            .child({
                let value = computed(value);
                stat(
                    move || value.get().map(|(v, _)| v),
                    move || value.get().map(|(_, u)| u).unwrap_or_default(),
                    Scale::Tile,
                )
            })
            .child(
                text(detail)
                    .typo(Type::Caption)
                    .tabular_nums()
                    .text_color(color::MUTED)
                    .number_of_lines(1),
            )
    };
    let show_status_card = move || {
        summary.with(|(a, ..)| a.days == 0)
            && garmin::connected()
            && (garmin::sync_state() == garmin::SyncState::Syncing
                || !period_covered.get()
                || matches!(garmin::sync_state(), garmin::SyncState::Failed(_)))
    };
    when(
        move || summary.with(|(a, ..)| a.days > 0),
        move || {
            section()
                .gap_3()
                .child(
                    view()
                        .flex_row()
                        .items_baseline()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(|| s().recovery)
                                .typo(Type::Headline)
                                .text_color(color::INK)
                                .role(AccessibilityRole::Header),
                        )
                        .child(
                            text(move || {
                                summary.with(|(a, _, total, ..)| {
                                    if is_zh() {
                                        format!("Garmin 均值 · {}/{} 天", a.days, total)
                                    } else {
                                        format!("Garmin · {}/{} days", a.days, total)
                                    }
                                })
                            })
                            .typo(Type::Caption)
                            .tabular_nums()
                            .text_color(color::MUTED),
                        ),
                )
                .child(
                    view()
                        .child(hairline(0.0))
                        .child(
                            view()
                                .flex_row()
                                .items_stretch()
                                .style_when(stacked, |s| s.flex_col())
                                .child(tile(
                                    Icon::Moon,
                                    || s().avg_sleep,
                                    Box::new(move || {
                                        summary.with(|(a, ..)| {
                                            a.sleep_seconds
                                                .map(|v| (s().sleep_time(v as u32), String::new()))
                                        })
                                    }),
                                    Box::new(move || {
                                        summary.with(|(a, prev, total, sleep_days, ..)| {
                                            if let (Some(c), Some(p)) =
                                                (a.sleep_seconds, prev.sleep_seconds)
                                            {
                                                let mins = ((c - p) / 60.0).round() as i64;
                                                let mut parts = Vec::new();
                                                if let Some(sc) = a.sleep_score {
                                                    parts.push(s().sleep_score(sc.round() as u8));
                                                }
                                                if mins != 0 {
                                                    let sign = if mins > 0 { "+" } else { "−" };
                                                    parts.push(if is_zh() {
                                                        format!("{sign}{}分", mins.abs())
                                                    } else {
                                                        format!("{sign}{}m", mins.abs())
                                                    });
                                                }
                                                if !parts.is_empty() {
                                                    return parts.join(" · ");
                                                }
                                            }
                                            a.sleep_score
                                                .map(|v| s().sleep_score(v.round() as u8))
                                                .unwrap_or_else(|| {
                                                    if *sleep_days < *total {
                                                        days_count_label(*sleep_days)
                                                    } else {
                                                        String::new()
                                                    }
                                                })
                                        })
                                    }),
                                ))
                                .child(grid_divider(stacked))
                                .child(tile(
                                    Icon::Heart,
                                    || s().resting_hr,
                                    Box::new(move || {
                                        summary.with(|(a, ..)| {
                                            a.resting_hr
                                                .map(|v| (format!("{v:.0}"), "bpm".to_owned()))
                                        })
                                    }),
                                    Box::new(move || {
                                        summary.with(|(a, prev, total, _, hr_days, ..)| {
                                            delta_int(
                                                a.resting_hr,
                                                prev.resting_hr,
                                                "bpm",
                                                *hr_days,
                                                *total,
                                            )
                                        })
                                    }),
                                )),
                        )
                        .child(hairline(0.0))
                        .child(
                            view()
                                .flex_row()
                                .items_stretch()
                                .style_when(stacked, |s| s.flex_col())
                                .child(tile(
                                    Icon::Pulse,
                                    || s().hrv,
                                    Box::new(move || {
                                        summary.with(|(a, ..)| {
                                            a.hrv_ms.map(|v| (format!("{v:.0}"), "ms".to_owned()))
                                        })
                                    }),
                                    Box::new(move || {
                                        summary.with(|(a, prev, total, _, _, hrv_days, _)| {
                                            delta_int(
                                                a.hrv_ms,
                                                prev.hrv_ms,
                                                "ms",
                                                *hrv_days,
                                                *total,
                                            )
                                        })
                                    }),
                                ))
                                .child(grid_divider(stacked))
                                .child(tile(
                                    Icon::Steps,
                                    || s().steps,
                                    Box::new(move || {
                                        summary.with(|(a, ..)| {
                                            a.steps.map(|v| (format::kcal(v), String::new()))
                                        })
                                    }),
                                    Box::new(move || {
                                        summary.with(|(a, prev, total, _, _, _, steps_days)| {
                                            delta_int(a.steps, prev.steps, "", *steps_days, *total)
                                        })
                                    }),
                                )),
                        )
                        .child(when(
                            move || summary.with(|(a, ..)| a.burned_kcal.is_some()),
                            move || {
                                view().child(hairline(0.0)).child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .px(px(6.0))
                                        .py(px(12.0))
                                        .child(icon(Icon::Flame, 15.0, color::MUTED))
                                        .child(
                                            text(|| s().avg_daily_burn)
                                                .typo(Type::Body)
                                                .text_color(color::INK)
                                                .flex_1(),
                                        )
                                        .child(
                                            text(move || {
                                                summary.with(|(a, prev, ..)| {
                                                    let val = a
                                                        .burned_kcal
                                                        .map(|k| {
                                                            format!(
                                                                "{} {}",
                                                                format::kcal(k),
                                                                s().kcal
                                                            )
                                                        })
                                                        .unwrap_or_default();
                                                    if let (Some(c), Some(p)) =
                                                        (a.burned_kcal, prev.burned_kcal)
                                                    {
                                                        let d = (c - p).round() as i64;
                                                        if d != 0 {
                                                            let sign =
                                                                if d > 0 { "+" } else { "−" };
                                                            return format!(
                                                                "{val} ({sign}{})",
                                                                format::kcal(d.abs() as f64)
                                                            );
                                                        }
                                                    }
                                                    val
                                                })
                                            })
                                            .typo(Type::Subhead)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .tabular_nums()
                                            .text_color(color::INK),
                                        ),
                                )
                            },
                        )),
                )
        },
    )
    .otherwise(move || {
        when(show_status_card, move || {
            let syncing = move || garmin::sync_state() == garmin::SyncState::Syncing;
            let failed = move || matches!(garmin::sync_state(), garmin::SyncState::Failed(_));
            section()
                .gap_3()
                .child(
                    text(|| s().recovery)
                        .typo(Type::Headline)
                        .text_color(color::INK)
                        .role(AccessibilityRole::Header),
                )
                .child(
                    text(move || {
                        if syncing() {
                            if let Some(p) = garmin::progress() {
                                format!(
                                    "{} {}/{}",
                                    copy("Syncing Garmin history", "正在同步 Garmin 历史"),
                                    p.completed,
                                    p.total
                                )
                            } else {
                                s().garmin_syncing.to_owned()
                            }
                        } else if failed() {
                            match garmin::sync_state() {
                                garmin::SyncState::Failed(garmin::Failure::RateLimited) => copy(
                                    "Garmin rate limit reached. Try again later.",
                                    "触发 Garmin 限流，请稍后再试。",
                                )
                                .to_owned(),
                                garmin::SyncState::Failed(garmin::Failure::KeyRejected) => {
                                    s().garmin_key_rejected.to_owned()
                                }
                                garmin::SyncState::Failed(garmin::Failure::Network) => {
                                    s().garmin_network.to_owned()
                                }
                                _ => s().garmin_unreadable.to_owned(),
                            }
                        } else {
                            copy(
                                "Garmin history for this period hasn't been synced yet.",
                                "该时段的 Garmin 历史尚未同步。",
                            )
                            .to_owned()
                        }
                    })
                    .typo(Type::Subhead)
                    .text_color(color::MUTED),
                )
                .child(
                    Btn::secondary()
                        .size(Size::Small)
                        .icon(Icon::Refresh)
                        .busy(syncing)
                        .label(move || {
                            if failed() {
                                s().try_again.into()
                            } else {
                                copy("Sync this period", "同步该时段").into()
                            }
                        })
                        .on_press(move || {
                            let cur = days.get_untracked();
                            let prev = before.get_untracked();
                            if let (Some(&from), Some(&to)) =
                                (prev.first().or(cur.first()), cur.last())
                            {
                                garmin::request_range(from, to, true);
                            }
                        })
                        .self_start(),
                )
        })
    })
}
