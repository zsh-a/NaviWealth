//! One local-date chooser for draft edits, profile dates and record search.
//! Browsing and pressing days only change the picker; confirmation is the
//! single boundary at which its caller receives a date. A navigation-only
//! chooser ([`Limits::immediate`]) writes nothing, so pressing an enabled day
//! there is itself the confirmation.

use std::{collections::BTreeSet, rc::Rc};

use nsh_core::prelude::*;

use crate::{
    data::clock,
    domain::{meal::Day, review::WeekStart},
    i18n::{catalog::copy, s},
    ui::{Btn, Icon, IconBtn, Type, Typo, color, icon},
};

const CELL: f32 = 44.0;

#[derive(Clone, Copy)]
pub struct Picker {
    pub month: Signal<Day>,
    selected: Signal<Option<Day>>,
}

impl Picker {
    pub fn new(value: Option<Day>, anchor: Day) -> Self {
        Self {
            month: signal(Day(value.unwrap_or(anchor).0.first_of_month())),
            selected: signal(value),
        }
    }

    pub fn reset(self, value: Option<Day>, anchor: Day) {
        batch(|| {
            self.selected.set(value);
            self.month
                .set(Day(value.unwrap_or(anchor).0.first_of_month()));
        });
    }

    fn select(self, day: Day) {
        self.reset(Some(day), day);
    }
}

#[derive(Clone, Default)]
pub struct Limits {
    pub earliest: Option<Day>,
    pub latest: Option<Day>,
    pub no_future: bool,
    pub year_nav: bool,
    pub quick: bool,
    /// A caller's additional domain restriction (e.g. actual completed age).
    pub allowed: Option<Rc<dyn Fn(Day) -> bool>>,
    /// Navigation only: pressing an enabled day goes there at once and the
    /// sheet has no confirmation footer. Never set it for a date that is saved.
    pub immediate: bool,
}

impl Limits {
    fn last(&self) -> Option<Day> {
        if self.no_future {
            Some(
                self.latest
                    .map_or_else(clock::today, |day| day.min(clock::today())),
            )
        } else {
            self.latest
        }
    }

    fn accepts(&self, day: Day) -> bool {
        self.earliest.is_none_or(|min| day >= min)
            && self.last().is_none_or(|max| day <= max)
            && self.allowed.as_ref().is_none_or(|allowed| allowed(day))
    }

    fn step(&self, month: Day, months: i32) -> Day {
        let next = month
            .0
            .checked_add(jiff::Span::new().months(months))
            .map(Day)
            .unwrap_or(month);
        let next = if let Some(min) = self.earliest {
            next.max(Day(min.0.first_of_month()))
        } else {
            next
        };
        if let Some(max) = self.last() {
            next.min(Day(max.0.first_of_month()))
        } else {
            next
        }
    }
}

/// Actual calendar month, including its future days. Nothing is inferred about
/// whether a day has a record; the caller supplies marks from local evidence.
pub fn month_days(anchor: Day) -> impl Iterator<Item = Day> {
    let first = anchor.0.first_of_month();
    (0..i32::from(first.last_of_month().day())).map(move |n| Day(first).plus_days(n))
}

fn week_offset(day: Day, start: WeekStart) -> usize {
    let monday = day.0.weekday().to_monday_zero_offset() as usize;
    match start {
        WeekStart::Monday => monday,
        WeekStart::Sunday => (monday + 1) % 7,
    }
}

fn confirm_label(day: Day, include_year: bool) -> String {
    let year = include_year || day.0.year() != clock::today().0.year();
    if s().lang == crate::domain::recognition::Lang::Zh {
        if year {
            format!(
                "选择 {}年{}月{}日",
                day.0.year(),
                day.0.month(),
                day.0.day()
            )
        } else {
            format!("选择 {}月{}日", day.0.month(), day.0.day())
        }
    } else {
        format!(
            "Choose {}",
            day.0.strftime(if year { "%b %-d, %Y" } else { "%b %-d" })
        )
    }
}

/// Shared state for an inline date subpanel of a larger editor. Entering it
/// snapshots the field; its fixed footer confirms or discards just the date.
#[derive(Clone, Copy)]
pub struct DraftPicker {
    state: Picker,
    day: Signal<String>,
    earliest: Option<Day>,
    latest: Option<Day>,
}
impl DraftPicker {
    pub fn new(
        day: Signal<String>,
        latest: Option<Day>,
        active: impl Fn() -> bool + 'static,
    ) -> Self {
        Self::bounded(day, None, latest, active)
    }

    /// Inline date choice constrained to the caller's exact date interval.
    pub fn bounded(
        day: Signal<String>,
        earliest: Option<Day>,
        latest: Option<Day>,
        active: impl Fn() -> bool + 'static,
    ) -> Self {
        let state = Picker::new(day.get_untracked().parse().ok(), clock::today());
        effect(move || {
            if active() {
                state.reset(day.get_untracked().parse().ok(), untracked(clock::today));
            }
        });
        Self {
            state,
            day,
            earliest,
            latest,
        }
    }
    fn limits(self) -> Limits {
        Limits {
            earliest: self.earliest,
            latest: self.latest,
            quick: true,
            ..Default::default()
        }
    }
    pub fn body(self) -> impl IntoElement {
        body(self.state, self.limits(), None, None)
    }
    pub fn actions(self, done: impl Fn() + Copy + 'static) -> impl IntoElement {
        actions(self.state, self.limits(), move |date| {
            self.day.set(date.to_string());
            done();
        })
    }
}

/// Date-only sheet: no estimated keyboard reserve. The day grid can scroll
/// on very small screens while Cancel and the exact-date action stay fixed.
pub fn sheet(
    open: Signal<bool>,
    title: impl Fn() -> SharedString + 'static,
    state: Picker,
    limits: Limits,
    marks: Option<Memo<BTreeSet<Day>>>,
    confirm: impl Fn(Day) + 'static,
) -> impl IntoElement {
    let close = move || open.set(false);
    let confirm: Rc<dyn Fn(Day)> = Rc::new(move |day| {
        confirm(day);
        close();
    });
    let pick: Option<Rc<dyn Fn(Day)>> = limits.immediate.then(|| confirm.clone());
    let footer =
        (!limits.immediate).then(|| actions(state, limits.clone(), move |day| confirm(day)));
    crate::ui::sheet::task_sheet(
        move || open.get(),
        close,
        || crate::ui::sheet::SheetMode::Compact,
        crate::ui::sheet::sheet_header(title, None, || s().close.into(), close),
        body(state, limits, marks, pick),
        view().child(footer),
    )
}

fn body(
    state: Picker,
    limits: Limits,
    marks: Option<Memo<BTreeSet<Day>>>,
    pick: Option<Rc<dyn Fn(Day)>>,
) -> impl IntoElement {
    let limits = Rc::new(limits);
    let quick_pick = pick.clone();
    let quick_limits = limits.clone();
    let grid_limits = limits.clone();
    view()
        .gap_3()
        .child(limits.quick.then(|| {
            dynamic(move || {
                view()
                    .flex_row()
                    .gap_2()
                    .children([(0, s().today), (-1, s().yesterday)].into_iter().map(
                        |(back, label)| {
                            let day = clock::today().plus_days(back);
                            let enabled = quick_limits.accepts(day);
                            let pick = quick_pick.clone();
                            nsh_base::toggle()
                                .pressed(move || state.selected.get() == Some(day))
                                .disabled(!enabled)
                                .on_change(move |_: &bool| {
                                    state.select(day);
                                    if let Some(pick) = &pick {
                                        pick(day);
                                    }
                                })
                                .min_w(px(56.0))
                                .px_4()
                                .min_h(px(CELL))
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .border(px(0.75))
                                .border_color(color::line_strong())
                                .pressed_style(|s| {
                                    s.bg(color::accent_soft()).border_color(color::accent())
                                })
                                .active(|s| s.opacity(0.75))
                                .disabled_style(|s| s.opacity(0.4))
                                .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
                                .child(text(label).typo(Type::Subhead).text_color(move || {
                                    if state.selected.get() == Some(day) {
                                        color::accent_ink()
                                    } else {
                                        color::body()
                                    }
                                }))
                        },
                    ))
                    .into_element()
            })
        }))
        .child(
            view()
                .flex_row()
                .items_center()
                .child(
                    limits
                        .year_nav
                        .then(|| step_button(state, limits.clone(), -12)),
                )
                .child(step_button(state, limits.clone(), -1))
                .child(
                    text(move || s().month_name(state.month.get()))
                        .flex_1()
                        .text_center()
                        .typo(Type::Headline)
                        .tabular_nums()
                        .text_color(color::ink()),
                )
                .child(step_button(state, limits.clone(), 1))
                .child(limits.year_nav.then(|| step_button(state, limits, 12))),
        )
        .child(dynamic(move || {
            let month = state.month.get();
            let start = s().week_start();
            let first = week_offset(month, start);
            let days: Vec<_> = month_days(month).collect();
            let count = (first + days.len()).div_ceil(7) * 7;
            let marked = marks.map(|m| m.get()).unwrap_or_default();
            let today = clock::today();
            view()
                .gap_1()
                .child(view().flex_row().children((0..7).map(|n| {
                    let monday = Day(jiff::civil::date(2026, 11, 2));
                    let day = monday.plus_days(n - if start == WeekStart::Sunday { 1 } else { 0 });
                    text(s().weekday_short(day))
                        .flex_1()
                        .min_w(px(0.0))
                        .text_center()
                        .number_of_lines(1)
                        .typo(Type::Caption)
                        .text_color(color::muted())
                })))
                .children((0..count / 7).map(|week| {
                    view().flex_row().children((0..7).map(|column| {
                        let index = week * 7 + column;
                        let day = index.checked_sub(first).and_then(|i| days.get(i)).copied();
                        match day {
                            Some(day) => cell(
                                day,
                                today,
                                state,
                                grid_limits.accepts(day),
                                marked.contains(&day),
                                pick.clone(),
                            ),
                            None => view().flex_1().min_w(px(0.0)).h(px(CELL)).into_element(),
                        }
                    }))
                }))
                .into_element()
        }))
        .child(marks.map(|_| {
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(view().size(px(5.0)).rounded_full().bg(color::muted()))
                .child(
                    text(copy(
                        "Dates with a dot have records.",
                        "有圆点的日期有记录。",
                    ))
                    .typo(Type::Caption)
                    .text_color(color::muted()),
                )
        }))
}

fn actions(state: Picker, limits: Limits, confirm: impl Fn(Day) + 'static) -> impl IntoElement {
    let include_year = limits.year_nav;
    let confirm_limits = limits.clone();
    let disabled_limits = limits;
    view().child(
        Btn::primary()
            .label(move || {
                state.selected.get().map_or_else(
                    || copy("Choose date", "选择日期").into(),
                    |day| confirm_label(day, include_year).into(),
                )
            })
            .disabled(move || {
                !state
                    .selected
                    .get()
                    .is_some_and(|day| disabled_limits.accepts(day))
            })
            .on_press(move || {
                if let Some(day) = state.selected.get_untracked()
                    && confirm_limits.accepts(day)
                {
                    confirm(day);
                }
            })
            .w_full(),
    )
}

fn step_button(state: Picker, limits: Rc<Limits>, months: i32) -> AnyElement {
    let previous = months < 0;
    let year = months.abs() == 12;
    let icon_kind = if previous {
        Icon::ChevronLeft
    } else {
        Icon::ChevronRight
    };
    let disabled = limits.clone();
    if year {
        // The two chevrons are the same glyph used by month navigation.
        nsh_base::button()
            .accessibility_label(move || {
                Some(
                    if previous {
                        copy("Previous year", "上一年")
                    } else {
                        copy("Next year", "下一年")
                    }
                    .into(),
                )
            })
            .disabled(move || disabled.step(state.month.get(), months) == state.month.get())
            .on_press(move || {
                state
                    .month
                    .set(limits.step(state.month.get_untracked(), months))
            })
            .size(px(CELL))
            .flex_row()
            .items_center()
            .justify_center()
            .rounded_full()
            .active(|s| s.bg(color::sunken()))
            .disabled_style(|s| s.opacity(0.35))
            .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
            .child(icon(icon_kind, 13.0, color::ink()))
            .child(icon(icon_kind, 13.0, color::ink()))
            .into_element()
    } else {
        IconBtn::new(icon_kind, move || {
            if previous {
                s().previous_month
            } else {
                s().next_month
            }
            .into()
        })
        .disabled(move || disabled.step(state.month.get(), months) == state.month.get())
        .on_press(move || {
            state
                .month
                .set(limits.step(state.month.get_untracked(), months))
        })
        .into_element()
    }
}

fn cell(
    day: Day,
    today: Day,
    state: Picker,
    enabled: bool,
    marked: bool,
    pick: Option<Rc<dyn Fn(Day)>>,
) -> AnyElement {
    let selected = move || state.selected.get() == Some(day);
    let ink = move || {
        if !enabled {
            color::faint()
        } else if selected() {
            color::on_action()
        } else if day == today {
            color::accent_ink()
        } else {
            color::ink()
        }
    };
    nsh_base::toggle()
        .pressed(selected)
        .disabled(!enabled)
        .accessibility_label(move || {
            Some(
                if marked {
                    format!("{day}, {}", copy("Has records", "有记录"))
                } else {
                    day.to_string()
                }
                .into(),
            )
        })
        .test_id(&format!("date-{day}"))
        .on_change(move |_: &bool| {
            state.select(day);
            if let Some(pick) = &pick {
                pick(day);
            }
        })
        .flex_1()
        .min_w(px(0.0))
        .h(px(CELL))
        .items_center()
        .justify_center()
        .rounded_full()
        .pressed_style(|s| s.bg(color::action()))
        .active(|s| s.opacity(0.72))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
        .child(
            text(day.0.day().to_string())
                .typo(Type::Body)
                .tabular_nums()
                .style_when(
                    move || selected() || day == today,
                    |s| s.font_weight(FontWeight::SEMIBOLD),
                )
                .text_color(ink),
        )
        .child(view().size(px(4.0)).rounded_full().bg(move || {
            if !marked {
                AdaptiveColor::TRANSPARENT
            } else if selected() {
                color::on_action()
            } else {
                color::muted()
            }
        }))
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(value: &str) -> Day {
        value.parse().unwrap()
    }

    #[component]
    fn Fixture() -> impl IntoElement {
        let state = Picker::new(Some(day("2020-11-03")), day("2020-11-03"));
        let accepted = signal(None::<Day>);
        let marks = computed(|| BTreeSet::from([day("2020-11-02")]));
        let limits = Limits {
            earliest: Some(day("2019-01-01")),
            latest: Some(day("2020-11-04")),
            year_nav: true,
            ..Default::default()
        };
        view()
            .w(px(320.0))
            .child(body(state, limits.clone(), Some(marks), None))
            .child(actions(state, limits, move |day| accepted.set(Some(day))))
            .child(text(move || {
                format!("Accepted {:?}", accepted.get().map(|d| d.to_string()))
            }))
    }

    #[component]
    fn SheetFixture() -> impl IntoElement {
        let open = signal(true);
        let state = Picker::new(Some(day("2020-11-03")), day("2020-11-03"));
        let accepted = signal(None::<Day>);
        view()
            .flex_1()
            .child(text(move || {
                accepted
                    .get()
                    .map_or("Not chosen".into(), |d| d.to_string())
            }))
            .child(sheet(
                open,
                || "Choose a day".into(),
                state,
                Limits {
                    quick: true,
                    year_nav: true,
                    ..Default::default()
                },
                Some(computed(|| BTreeSet::from([day("2020-11-03")]))),
                move |day| accepted.set(Some(day)),
            ))
    }

    #[test]
    fn compact_large_type_sheet_keeps_the_confirmation_fixed_and_visible() -> Result<(), String> {
        use nsh_core::geometry::{Points, Size};
        use nsh_engine::{EngineConfig, Root};
        use nsh_testing::Headless;
        let mut app = Headless::start(EngineConfig::new(Root::of::<SheetFixture>())).unwrap();
        app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
        app.set_environment("large date picker", |env| env.font_scale = 1.3)?;
        app.wait_for("task-actions >> text:Choose Nov 3, 2020")?;
        let footer = app.screen().layout("task-actions")?.unwrap().bounds;
        assert!(footer.origin.y.0 >= 0.0);
        assert!(footer.origin.y.0 + footer.size.height.0 <= 640.0);
        let confirm = app
            .screen()
            .layout("task-actions >> text:Choose Nov 3, 2020")?
            .unwrap();
        assert!(!confirm.clipped);
        app.press("task-actions >> text:Choose Nov 3, 2020")?;
        app.wait_for("text:2020-11-03")?;
        Ok(())
    }

    #[test]
    fn month_math_respects_locale_and_leap_years() {
        assert_eq!(month_days(day("2020-02-10")).count(), 29);
        assert_eq!(month_days(day("2021-02-10")).count(), 28);
        assert_eq!(week_offset(day("2020-11-01"), WeekStart::Monday), 6);
        assert_eq!(week_offset(day("2020-11-01"), WeekStart::Sunday), 0);
        let limits = Limits {
            earliest: Some(day("2019-01-01")),
            latest: Some(day("2020-11-04")),
            ..Default::default()
        };
        assert_eq!(limits.step(day("2020-11-01"), 1), day("2020-11-01"));
        assert_eq!(limits.step(day("2019-05-01"), -12), day("2019-01-01"));
    }

    #[test]
    fn date_choice_has_explicit_confirmation_and_cancel_no_write() -> Result<(), String> {
        use nsh_engine::{EngineConfig, Root};
        use nsh_testing::Headless;
        let mut app = Headless::start(EngineConfig::new(Root::of::<Fixture>())).unwrap();
        app.wait_for("id:date-2020-11-02")?;
        assert!(app.screen().enabled("id:date-2020-11-02")?);
        assert!(!app.screen().enabled("id:date-2020-11-05")?);
        let bounds = app.screen().layout("id:date-2020-11-02")?.unwrap().bounds;
        assert!(bounds.size.height.0 >= 44.0 && bounds.size.width.0 >= 44.0);
        app.press("id:date-2020-11-02")?;
        app.wait_for("text:Choose Nov 2, 2020")?;
        assert!(app.screen().matches("text:Accepted None")?);
        app.press("label:Previous year")?;
        app.wait_for("text:November 2019")?;
        app.press("id:date-2019-11-01")?;
        app.press("text:Choose Nov 1, 2019")?;
        app.wait_for("text:Accepted Some(\"2019-11-01\")")?;
        drop(app);

        let mut modal = Headless::start(EngineConfig::new(Root::of::<SheetFixture>())).unwrap();
        modal.wait_for("id:date-2020-11-02")?;
        modal.press("id:date-2020-11-02")?;
        modal.wait_for("task-actions >> text:Choose Nov 2, 2020")?;
        modal.press("task-header >> label:Close")?;
        modal.wait_for_gone("task-sheet", std::time::Duration::from_secs(5))?;
        modal.wait_for("text:Not chosen")?;
        Ok(())
    }
}
