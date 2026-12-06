//! The Review tab: a unified periodic briefing across Finance and Health.
//! Leads with a compact period control band, a one-sentence insight and a
//! flat hairline 2×2 snapshot grid, then unfolds cleanly into Finance
//! (recorded spending, net-worth attribution) and Health (intake & macros,
//! weight & collapsible body-fat trends, Garmin recovery), closing with a
//! quiet period note.

use std::rc::Rc;

use navi_finance::{currency::Currency, review as finance_review};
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
        Btn, Icon, Size, Type, Typo, chip, color,
        feedback::appear,
        figures::{Scale, macro_ribbon, stat},
        icon, radius, space,
        surface::{HAIRLINE, disclosure_chevron, hairline, row_button, section},
    },
};

#[derive(Clone, Default, PartialEq)]
struct RequestedWeek(Option<Day>);

pub(super) fn locate(day: Day) {
    global::<RequestedWeek>().set(RequestedWeek(Some(day)));
}

/// Review also includes dated balance checks and positions which need not
/// create a transaction in the Records timeline.
pub(super) fn has_review_data() -> bool {
    super::records::has_records()
        || !finance::checks_snapshot().is_empty()
        || !finance::holdings_snapshot().trades.is_empty()
}

/// The Review tab's content.
pub(super) fn extension_review(
    days: Memo<Vec<Day>>,
    before: Memo<Vec<Day>>,
    detail: Option<(
        navi_extensions::ReviewSelection,
        navi_extensions::ReviewArea,
    )>,
) -> Option<AnyElement> {
    #[cfg(feature = "extensions")]
    return Some(
        dynamic(move || {
            let days = days.get();
            let before = before.get();
            let Some((&from, &last)) = days.first().zip(days.last()) else {
                return view().into_element();
            };
            let Some((&previous_from, &previous_to)) = before.first().zip(before.last()) else {
                return view().into_element();
            };
            let to = Day(last.0.min(clock::today().0));
            if from > to {
                return view().into_element();
            }
            view()
                .gap_4()
                .child(crate::ui::ext_view::event_review(
                    from,
                    to,
                    previous_from,
                    previous_to,
                ))
                .child({
                    let scope = move || navi_extensions::Scope::Review {
                        from: from.to_string(),
                        to: to.to_string(),
                    };
                    match detail {
                        Some((selection, area)) => {
                            crate::ui::ext_view::review_detail_slot(scope, selection, area)
                        }
                        None => crate::ui::ext_view::mounted_slot(
                            navi_extensions::Slot::ReviewSections,
                            scope,
                            None,
                        ),
                    }
                })
                .into_element()
        })
        .into_element(),
    );
    #[cfg(not(feature = "extensions"))]
    {
        let _ = (days, before, detail);
        None
    }
}

pub fn review_tab() -> impl IntoElement {
    let period = signal(Period::Week);
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if crate::preview::review_month() {
        period.set(Period::Month);
    }
    // Periods back from the current one.
    // Opens on the last complete week, as the prototype does.
    let back = signal(1_i32);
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
    let selected_currency = signal(Currency::CNY);
    super::review_v5::share(period, back, selected_currency);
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
                .on_scroll(crate::pages::dock::follow_scroll(Tab::Review))
                .child(
                    view()
                        .px(px(space::GUTTER))
                        .pt_safe_area_plus(px(12.0))
                        .pb(move || px(crate::pages::home::dock_top_inset() + 28.0))
                        .gap(px(20.0))
                        .child(crate::pages::home::receding_header(
                            Tab::Review,
                            text(|| s().review)
                                .typo(Type::LargeTitle)
                                .text_color(color::INK)
                                .role(AccessibilityRole::Header),
                        ))
                        .child(crate::ui::feedback::offline_notice())
                        .child(crate::pages::home::receding_hero(
                            Tab::Review,
                            view()
                                .gap_3()
                                .child(super::review_v5::period_tabs(period, back))
                                .child(when(has_review_data, move || {
                                    super::review_v5::figures(days, selected_currency)
                                })),
                        ))
                        .child(super::review_reading::reading_section(
                            period,
                            back,
                            days,
                            before,
                            selected_currency,
                        ))
                        .child(super::review_reading::ask_bar(
                            period,
                            days,
                            before,
                            selected_currency,
                        ))
                        .child(when(has_review_data, move || {
                            view()
                                .gap_5()
                                .child(super::review_v5::domains(period, days, selected_currency))
                                .children(extension_review(days, before, None))
                        }))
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

fn intake_of(days: Vec<Day>) -> Intake {
    let summaries: Vec<_> = days.into_iter().map(meals::summary).collect();
    review::intake(&summaries)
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

pub(super) fn intake_section(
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
                                        // From Review's Body page: back to the tabs, on Records.
                                        super::records::jump_to_day(
                                            sheets,
                                            day,
                                            nav::RecordsFocus::All,
                                        );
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

pub(super) fn weight_section(days: Memo<Vec<Day>>) -> impl IntoElement {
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

pub(super) fn recovery_section(days: Memo<Vec<Day>>, before: Memo<Vec<Day>>) -> impl IntoElement {
    effect(move || {
        let review_visible = nav::tab() == Tab::Review;
        #[cfg(feature = "extensions")]
        let review_visible = review_visible
            || matches!(
                nav::open().last(),
                Some(nav::Route::ExtensionReview {
                    area: navi_extensions::ReviewArea::Body,
                    ..
                })
            );
        if !review_visible || !garmin::connected() {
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
