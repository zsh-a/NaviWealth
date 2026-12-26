//! One date chooser for saved fields, drafts and navigation. The calendar
//! owns browsing only; callers decide whether a choice needs confirmation.
mod editor;
mod grid;

pub(crate) use editor::DateStep;

use std::{collections::BTreeSet, rc::Rc};

use nsh_core::{
    element::{LinkedSignal, linked_signal},
    prelude::*,
};

use crate::{
    i18n::{catalog::copy, s},
    infrastructure::clock,
    ui::{Btn, Icon, Type, Typo, color, icon},
};
use navi_health::meal::Day;

pub(crate) use grid::DesignCalendar;

/// Browsing a month or a year never changes the day in the field.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Viewport {
    anchor: Day,
    page: grid::Page,
}

impl Viewport {
    fn days(anchor: Day) -> Self {
        Self {
            anchor,
            page: grid::Page::Days,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Picker {
    viewport: LinkedSignal<Viewport>,
    selected: LinkedSignal<Option<Day>>,
}

impl Picker {
    pub fn new(value: Option<Day>, anchor: Day) -> Self {
        Self::seeded(move || (value, anchor))
    }

    /// Retained editors take a fresh snapshot on entry. A cancelled draft
    /// must not reappear when the field still contains the very same day.
    pub fn draft(
        active: impl Fn() -> bool + 'static,
        read: impl Fn() -> Option<Day> + Copy + 'static,
    ) -> Self {
        let active = computed(active);
        Self::seeded(move || {
            active.get();
            untracked(|| (read(), clock::today()))
        })
    }

    fn seeded(seed: impl Fn() -> (Option<Day>, Day) + Copy + 'static) -> Self {
        Self {
            viewport: linked_signal(move || {
                let (value, anchor) = seed();
                Viewport::days(value.unwrap_or(anchor))
            }),
            selected: linked_signal(move || seed().0),
        }
    }

    pub fn reset(self, value: Option<Day>, anchor: Day) {
        batch(|| {
            self.selected.set(value);
            self.viewport.set(Viewport::days(value.unwrap_or(anchor)));
        });
    }

    pub fn start_with_year(self) {
        self.viewport.update(|view| view.page = grid::Page::Years);
    }
}

#[derive(Clone, Default)]
pub struct Limits {
    pub earliest: Option<Day>,
    pub latest: Option<Day>,
    pub no_future: bool,
    pub include_year: bool,
    pub quick: bool,
    /// Return from an exact-day view to the whole journal (navigation only).
    pub all_days: Option<Rc<dyn Fn()>>,
    pub year_activity: Option<Rc<dyn Fn(i16)>>,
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
        self.earliest.is_none_or(|min| day >= min) && self.last().is_none_or(|max| day <= max)
    }

    fn clamp(&self, mut day: Day) -> Day {
        if let Some(min) = self.earliest {
            day = day.max(min);
        }
        if let Some(max) = self.last() {
            day = day.min(max);
        }
        day
    }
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
        let state = Picker::draft(active, move || day.get().parse().ok());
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
    field_button(label, value, choose)
}

fn field_button(
    label: impl Fn() -> SharedString + Copy + 'static,
    value: impl Fn() -> Option<Day> + Copy + 'static,
    choose: impl Fn() + 'static,
) -> impl IntoElement {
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
    let choose = stored(Rc::new(move |day| {
        state.reset(Some(day), day);
        if let Some(pick) = &pick {
            pick(day);
        }
    }) as Rc<dyn Fn(Day)>);
    grid::Grid::single(state, limits, marks, choose).render()
}

fn shortcuts(
    limits: Rc<Limits>,
    viewport: LinkedSignal<Viewport>,
    selected: Memo<Option<(Day, Day)>>,
    choose: Stored<Rc<dyn Fn(Day)>>,
) -> Option<AnyElement> {
    if !limits.quick {
        return None;
    }
    let today = clock::today();
    let yesterday = today.plus_days(-1);
    let tomorrow = today.plus_days(1);
    let shortcuts = [
        (today, s().today),
        if limits.accepts(yesterday) {
            (yesterday, s().yesterday)
        } else {
            (tomorrow, copy("Tomorrow", "明天"))
        },
    ];
    let days: Vec<_> = shortcuts
        .into_iter()
        .filter(|(day, _)| limits.accepts(*day))
        .collect();
    let pick = move |day| {
        viewport.set(Viewport::days(day));
        choose.with(|f| f(day));
    };
    let choices = match days.as_slice() {
        [] => None,
        &[(day, label)] => Some(
            Btn::ghost()
                .size(super::Size::Small)
                .label(move || label.into())
                .on_press(move || pick(day))
                .into_element(),
        ),
        _ => {
            let options = days
                .iter()
                .map(|&(_, label)| super::segmented::DesignOption {
                    label: label.into(),
                    ..Default::default()
                })
                .collect();
            let days = [days[0].0, days[1].0];
            Some(
                view()
                    .w(px(168.0))
                    .min_w(px(128.0))
                    .flex_shrink(1.0)
                    .child(super::segmented::optional_segments(
                        options,
                        move || {
                            let view = viewport.get();
                            days.iter().position(|&day| {
                                view.page == grid::Page::Days
                                    && selected.get() == Some((day, day))
                                    && day.0.first_of_month() == view.anchor.0.first_of_month()
                            })
                        },
                        move |i| pick(days[i]),
                    ))
                    .into_element(),
            )
        }
    };
    let link = limits
        .year_activity
        .clone()
        .map(|show| {
            Btn::ghost()
                .size(super::Size::Small)
                .label(|| copy("Year heatmap", "年度热力图").into())
                .on_press(move || show(viewport.get_untracked().anchor.0.year()))
                .test_id("extension-action-year-overview")
                .into_element()
        })
        .or_else(|| {
            limits.all_days.clone().map(|show| {
                Btn::ghost()
                    .size(super::Size::Small)
                    .label(|| s().all_days.into())
                    .on_press(move || show())
                    .test_id("extension-action-all-days")
                    .into_element()
            })
        });
    (choices.is_some() || link.is_some()).then(|| {
        view()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .child(choices)
            .child(link)
            .into_element()
    })
}

fn actions(state: Picker, limits: Limits, confirm: impl Fn(Day) + 'static) -> impl IntoElement {
    let include_year = limits.include_year;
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
            include_year: true,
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
                    include_year: true,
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
    fn initial_page_stays_inside_the_available_days() {
        let limits = Limits {
            earliest: Some(day("2019-01-01")),
            latest: Some(day("2020-11-04")),
            ..Default::default()
        };
        assert_eq!(limits.clamp(day("2018-12-01")), day("2019-01-01"));
        assert_eq!(limits.clamp(day("2020-02-29")), day("2020-02-29"));
        assert_eq!(limits.clamp(day("2026-01-01")), day("2020-11-04"));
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
        assert!(app.screen().matches("label:November 2020 · Choose month")?);
        let bounds = app.screen().layout("id:date-2020-11-02")?.unwrap().bounds;
        assert!(bounds.size.height.0 >= 44.0 && bounds.size.width.0 >= 44.0);
        app.press("id:date-2020-11-02")?;
        app.wait_for("text:Choose Nov 2, 2020")?;
        assert!(app.screen().matches("text:Accepted None")?);
        // The latest month is a real endpoint. Turning a five/six-week page
        // leaves the heading under the same finger and the draft untouched.
        assert!(!app.screen().enabled("label:Next month")?);
        let y = app
            .screen()
            .layout("id:calendar-heading")?
            .unwrap()
            .bounds
            .origin
            .y;
        app.press("label:Previous month")?;
        app.wait_for("id:date-2020-10-02")?;
        assert_eq!(
            app.screen()
                .layout("id:calendar-heading")?
                .unwrap()
                .bounds
                .origin
                .y,
            y
        );
        app.press("label:Next month")?;
        app.wait_for("id:date-2020-11-02")?;
        app.press("id:calendar-heading")?;
        app.wait_for("id:month-2020-11")?;
        assert!(!app.screen().enabled("id:month-2020-12")?);
        app.press("id:calendar-heading")?;
        app.wait_for("text:2019")?;
        assert!(!app.screen().matches("text:2021")?);
        app.press("id:year-2019")?;
        app.wait_for("id:month-2019-11")?;
        app.press("id:month-2019-11")?;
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
