//! One local-date chooser for draft edits, profile dates and record search.
//! The month grid is NSH's own unstyled `Calendar` (keyboard navigation,
//! month and year views, ISO-dated day labels for screen readers); this module
//! draws its items in the app's tokens and owns limits, marks and confirmation.
//! Browsing and pressing days only change the picker; confirmation is the
//! single boundary at which its caller receives a date. A navigation-only
//! chooser ([`Limits::immediate`]) writes nothing, so pressing an enabled day
//! there is itself the confirmation.

use std::{collections::BTreeSet, rc::Rc};

use chrono::{Datelike, NaiveDate};
use nsh_base::{CalendarEntry, CalendarItemKind, CalendarMonth, Date, Matcher, YearRange};
use nsh_core::prelude::*;

use crate::{
    i18n::{catalog::copy, s},
    infrastructure::clock,
    ui::{Btn, Icon, Type, Typo, color, icon},
};
use navi_health::{meal::Day, review::WeekStart};

const CELL: f32 = 44.0;

/// The selected day, plus the month shown while nothing is selected. A
/// selected value always turns the calendar to its own month.
#[derive(Clone, Copy)]
pub struct Picker {
    anchor: Signal<Day>,
    selected: Signal<Option<Day>>,
}

impl Picker {
    pub fn new(value: Option<Day>, anchor: Day) -> Self {
        Self {
            anchor: signal(value.unwrap_or(anchor)),
            selected: signal(value),
        }
    }

    pub fn reset(self, value: Option<Day>, anchor: Day) {
        batch(|| {
            self.selected.set(value);
            self.anchor.set(value.unwrap_or(anchor));
        });
    }

    fn select(self, day: Day) {
        if self.selected.get_untracked() != Some(day) {
            super::haptics::selection();
        }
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
    /// Return from an exact-day view to the whole journal (navigation only).
    pub all_days: Option<Rc<dyn Fn()>>,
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

    /// The calendar's year view pages only through years with a choosable day.
    fn years(&self) -> Option<YearRange> {
        let first = self.earliest?.0.year();
        let last = self.last()?.0.year();
        Some(YearRange::new(i32::from(first), i32::from(last) + 1))
    }
}

fn naive(day: Day) -> NaiveDate {
    NaiveDate::from_ymd_opt(
        i32::from(day.0.year()),
        day.0.month() as u32,
        day.0.day() as u32,
    )
    .expect("a civil date is a valid chrono date")
}

fn civil(date: NaiveDate) -> Day {
    Day(jiff::civil::date(
        date.year() as i16,
        date.month() as i8,
        date.day() as i8,
    ))
}

fn confirm_label(day: Day, include_year: bool) -> String {
    let year = include_year || day.0.year() != clock::today().0.year();
    if s().lang == navi_health::recognition::Lang::Zh {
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

#[derive(Clone)]
struct FieldRequest {
    title: SharedString,
    value: Option<Day>,
    limits: Limits,
    change: Rc<dyn Fn(Day)>,
}

impl PartialEq for FieldRequest {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.change, &other.change)
    }
}

#[derive(Clone, Default)]
struct FieldHost {
    open: Option<Signal<bool>>,
    request: Option<FieldRequest>,
}

/// A sheet inside a TSX slot can exist in the logical tree without a native
/// Android popup. Mount it alongside the Records calendar, outside the slot.
pub(crate) fn field_host() -> impl IntoElement {
    let open = signal(false);
    let host = global::<FieldHost>();
    host.set(FieldHost {
        open: Some(open),
        request: None,
    });
    super::sheet::retained_after_close(
        move || open.get().then(|| host.get().request).flatten(),
        move |request| {
            let state = Picker::new(request.value, clock::today());
            sheet(
                open,
                move || request.title.clone(),
                state,
                request.limits,
                None,
                move |day| {
                    if open.get_untracked() {
                        (request.change)(day);
                    }
                },
            )
            .into_element()
        },
        move || host.update(|host| host.request = None),
    )
}

/// A named date and one calendar. The caller owns the draft value; closing
/// the sheet without choosing a day leaves that value intact.
pub(crate) fn field(
    label: impl Fn() -> SharedString + Copy + 'static,
    value: impl Fn() -> Option<Day> + Copy + 'static,
    limits: impl Fn() -> Limits + 'static,
    change: impl Fn(Day) + Copy + 'static,
) -> impl IntoElement {
    let host = global::<FieldHost>();
    let change: Rc<dyn Fn(Day)> = Rc::new(change);
    let owner = change.clone();
    cleanup(move || {
        if let Some(FieldHost {
            open: Some(open),
            request: Some(request),
        }) = host.try_get()
            && Rc::ptr_eq(&request.change, &owner)
        {
            open.try_set(false);
        }
    });
    let choose = move || {
        let FieldHost {
            open: Some(open),
            request: None,
        } = host.get_untracked()
        else {
            return;
        };
        dismiss_keyboard();
        let request = FieldRequest {
            title: untracked(label),
            value: untracked(value),
            limits: untracked(&limits),
            change: change.clone(),
        };
        batch(|| {
            host.update(|host| host.request = Some(request));
            open.set(true);
        });
    };
    let shown = move || {
        value()
            .map(|day| {
                if day.0.year() == clock::today().0.year() {
                    s().short_date(day)
                } else {
                    s().axis_date(day, true)
                }
            })
            .unwrap_or_default()
    };
    nsh_base::button()
        .accessibility_label(move || Some(label()))
        .on_press(choose)
        .flex_row()
        .items_center()
        .gap_2()
        .min_h(px(48.0))
        .px_4()
        .rounded(px(super::radius::FIELD))
        .border(px(1.0))
        .border_color(color::line_strong())
        .active(|s| s.opacity(0.72))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
        .child(
            text(shown)
                .flex_1()
                .min_w(px(0.0))
                .number_of_lines(1)
                .typo(Type::Body)
                .tabular_nums()
                .text_color(color::ink()),
        )
        .child(icon(Icon::Calendar, 18.0, color::muted()))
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
        // A five- or six-week month needs the last row above the confirmation
        // action even at large text sizes. Detail still fits to its content.
        || crate::ui::sheet::SheetMode::Detail,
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
                    .flex_wrap()
                    .items_center()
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
                                .px(px(if quick_limits.all_days.is_some() {
                                    9.0
                                } else {
                                    16.0
                                }))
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
                    .child(quick_limits.all_days.clone().map(|show| {
                        Btn::ghost()
                            .size(crate::ui::Size::Small)
                            .label(|| s().all_days.into())
                            .on_press(move || show())
                            .test_id("extension-action-all-days")
                    }))
                    .into_element()
            })
        }))
        .child(month_grid(state, grid_limits, marks, pick))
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

/// NSH's `Calendar` with the app's tokens. The calendar owns month and year
/// navigation, keyboard focus and each day's ISO label; this draws every
/// item from what it is and the app's own selection, limits and marks.
fn month_grid(
    state: Picker,
    limits: Rc<Limits>,
    marks: Option<Memo<BTreeSet<Day>>>,
    pick: Option<Rc<dyn Fn(Day)>>,
) -> impl IntoElement {
    let matcher_limits = limits.clone();
    let change_limits = limits.clone();
    let mut grid = nsh_base::calendar()
        .first_day_of_week(match s().week_start() {
            WeekStart::Monday => 1,
            WeekStart::Sunday => 0,
        })
        .value(move || Date::Single(state.selected.get().map(naive)))
        .default_month(CalendarMonth(naive(state.anchor.get_untracked())))
        .disabled_matcher(Matcher::Custom(Rc::new(move |date: &NaiveDate| {
            !matcher_limits.accepts(civil(*date))
        })))
        .previous_accessibility_label(s().previous_month)
        .next_accessibility_label(s().next_month)
        .header_class("flex-row items-center justify-between")
        .item_class(
            "items-center justify-center rounded-full disabled:opacity-35 focus-visible:outline-2",
        )
        .render_item(move |entry: &CalendarEntry| item(entry, state, marks))
        .on_change(move |value: &Date| {
            let Date::Single(Some(date)) = *value else {
                return;
            };
            let day = civil(date);
            if !change_limits.accepts(day) {
                return;
            }
            state.select(day);
            if let Some(pick) = &pick {
                pick(day);
            }
        });
    if let Some(years) = limits.years() {
        grid = grid.year_range(years);
    }
    grid
}

fn item(entry: &CalendarEntry, state: Picker, marks: Option<Memo<BTreeSet<Day>>>) -> AnyElement {
    let label = |value: String, role: Type| {
        view()
            .min_h(px(CELL))
            .px_2()
            .items_center()
            .justify_center()
            .child(
                text(value)
                    .typo(role)
                    .tabular_nums()
                    .number_of_lines(1)
                    .text_color(color::ink()),
            )
            .into_element()
    };
    match entry.kind {
        CalendarItemKind::Previous | CalendarItemKind::Next => view()
            .size(px(CELL))
            .items_center()
            .justify_center()
            .child(icon(
                if entry.kind == CalendarItemKind::Previous {
                    Icon::ChevronLeft
                } else {
                    Icon::ChevronRight
                },
                20.0,
                color::ink(),
            ))
            .into_element(),
        CalendarItemKind::MonthToggle => label(month_label(entry.value), Type::Headline),
        CalendarItemKind::YearToggle => label(year_label(entry.value), Type::Headline),
        // The month and year views mark the selected date's month and year
        // (or the month the picker opened on), in the same accent as a day.
        CalendarItemKind::Month => {
            let (year, month) = (entry.year, entry.value);
            choice(month_label(month), move || {
                let day = state.selected.get().unwrap_or_else(|| state.anchor.get());
                i32::from(day.0.year()) == year && i32::from(day.0.month()) == month
            })
        }
        CalendarItemKind::Year => {
            let year = entry.value;
            choice(year.to_string(), move || {
                let day = state.selected.get().unwrap_or_else(|| state.anchor.get());
                i32::from(day.0.year()) == year
            })
        }
        CalendarItemKind::Weekday => {
            // `value` counts from Sunday; 2026-11-01 was a Sunday.
            let day = Day(jiff::civil::date(2026, 11, 1)).plus_days(entry.value);
            text(s().weekday_short(day))
                .min_h(px(24.0))
                .text_center()
                .number_of_lines(1)
                .typo(Type::Caption)
                .text_color(color::muted())
                .into_element()
        }
        CalendarItemKind::Day => {
            let Some(day) = entry
                .date
                .as_deref()
                .and_then(|iso| iso.parse::<Day>().ok())
            else {
                return view().into_element();
            };
            day_item(day, entry.today, entry.outside, state, marks)
        }
    }
}

fn choice(value: String, current: impl Fn() -> bool + Copy + 'static) -> AnyElement {
    view()
        .min_h(px(CELL))
        .px_3()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(move || {
            if current() {
                color::action()
            } else {
                AdaptiveColor::TRANSPARENT
            }
        })
        .child(
            text(value)
                .typo(Type::Body)
                .tabular_nums()
                .number_of_lines(1)
                .style_when(current, |s| s.font_weight(FontWeight::SEMIBOLD))
                .text_color(move || {
                    if current() {
                        color::on_action()
                    } else {
                        color::ink()
                    }
                }),
        )
        .into_element()
}

fn month_label(month: i32) -> String {
    let date = jiff::civil::date(2026, month.clamp(1, 12) as i8, 1);
    if s().lang == navi_health::recognition::Lang::Zh {
        format!("{month}月")
    } else {
        date.strftime("%B").to_string()
    }
}

fn year_label(year: i32) -> String {
    if s().lang == navi_health::recognition::Lang::Zh {
        format!("{year}年")
    } else {
        year.to_string()
    }
}

fn day_item(
    day: Day,
    today: bool,
    outside: bool,
    state: Picker,
    marks: Option<Memo<BTreeSet<Day>>>,
) -> AnyElement {
    let selected = move || state.selected.get() == Some(day);
    let marked = move || marks.is_some_and(|marks| marks.with(|set| set.contains(&day)));
    let ink = move || {
        if selected() {
            color::on_action()
        } else if outside {
            color::faint()
        } else if today {
            color::accent_ink()
        } else {
            color::ink()
        }
    };
    view()
        .test_id(&format!("date-{day}"))
        .w(px(CELL))
        .h(px(CELL))
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(move || {
            if selected() {
                color::action()
            } else {
                AdaptiveColor::TRANSPARENT
            }
        })
        .child(
            text(day.0.day().to_string())
                .typo(Type::Body)
                .tabular_nums()
                .style_when(
                    move || selected() || today,
                    |s| s.font_weight(FontWeight::SEMIBOLD),
                )
                .text_color(ink),
        )
        // Screen readers hear the calendar's ISO day label; the record mark
        // is visual, and its own test id exists only while it is shown.
        .child(dynamic(move || {
            let dot = view().size(px(4.0)).rounded_full();
            Some(if marked() && !outside {
                dot.test_id(&format!("date-mark-{day}"))
                    .bg(move || {
                        if selected() {
                            color::on_action()
                        } else {
                            color::muted()
                        }
                    })
                    .into_element()
            } else {
                dot.into_element()
            })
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
    fn calendar_dates_convert_exactly_and_years_follow_limits() {
        for value in ["2020-02-29", "2019-01-01", "2026-12-31"] {
            assert_eq!(civil(naive(day(value))), day(value));
        }
        let limits = Limits {
            earliest: Some(day("2019-01-01")),
            latest: Some(day("2020-11-04")),
            ..Default::default()
        };
        assert_eq!(limits.years(), Some(YearRange::new(2019, 2021)));
        assert_eq!(Limits::default().years(), None);
    }

    #[test]
    fn date_choice_has_explicit_confirmation_and_cancel_no_write() -> Result<(), String> {
        use nsh_engine::{EngineConfig, Root};
        use nsh_testing::Headless;
        let mut app = Headless::start(EngineConfig::new(Root::of::<Fixture>())).unwrap();
        app.wait_for("id:date-2020-11-02")?;
        // The calendar's day items carry ISO labels and their disabled state.
        assert!(app.screen().enabled("label:2020-11-02")?);
        assert!(!app.screen().enabled("label:2020-11-05")?);
        assert!(app.screen().matches("id:date-mark-2020-11-02")?);
        assert!(!app.screen().matches("id:date-mark-2020-11-03")?);
        let bounds = app.screen().layout("id:date-2020-11-02")?.unwrap().bounds;
        assert!(bounds.size.height.0 >= 44.0 && bounds.size.width.0 >= 44.0);
        app.press("id:date-2020-11-02")?;
        app.wait_for("text:Choose Nov 2, 2020")?;
        assert!(app.screen().matches("text:Accepted None")?);
        // The year view pages only through the limited years.
        app.press("text:2020")?;
        app.wait_for("text:2019")?;
        assert!(!app.screen().matches("text:2021")?);
        app.press("text:2019")?;
        app.wait_for("id:date-2019-11-01")?;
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
