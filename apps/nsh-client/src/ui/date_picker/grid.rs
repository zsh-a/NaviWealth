//! One controlled viewport for the native chooser and inline extension calendars.
//! Month navigation, keyboard focus and the selection are independent. The visible
//! page may never move beyond the caller's window, even while picking a range.
use super::*;
use navi_health::{recognition::Lang, review::WeekStart};
use nsh_core::{AccessibilityState, keymap::When};

const CELL: f32 = 48.0;
const FACE: f32 = 38.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    Days,
    Months,
    Years,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Unit {
    Day,
    Week,
    Month,
}

/// A bounded inline calendar; its caller owns the selection.
#[derive(Clone, PartialEq, Props)]
pub struct DesignCalendarProps {
    /// An ISO day, or empty before the first tap.
    pub value: Prop<String>,
    /// Inclusive end of a selected week or custom range.
    pub through: Prop<String>,
    /// First permitted civil day.
    pub earliest: Prop<String>,
    /// Last permitted civil day, or empty for an open-ended schedule.
    pub latest: Prop<String>,
    /// Day, range, week or month.
    pub mode: Prop<String>,
}

#[derive(Debug, Clone, PartialEq, Event)]
pub enum DesignCalendarEvent {
    /// A selectable civil day, or the first selectable day of a month.
    #[args(value)]
    Change(String),
}

/// The same grid as a native date editor, without a separate sheet or save action.
#[component]
pub fn DesignCalendar(
    props: DesignCalendarProps,
    cx: Scope<DesignCalendarEvent>,
) -> impl IntoElement {
    let selected = computed(move || {
        let from = props.value.get().parse::<Day>().ok()?;
        let to = props.through.get().parse().unwrap_or(from);
        Some((from, to))
    });
    dynamic(move || {
        let first = props.earliest.get().parse::<Day>().ok()?;
        let latest = props.latest.get();
        let last = if latest.is_empty() {
            None
        } else {
            Some(latest.parse::<Day>().ok()?)
        };
        if last.is_some_and(|day| first > day) {
            return None;
        }
        let mode = props.mode.get();
        let unit = match mode.as_str() {
            "month" => Unit::Month,
            "week" => Unit::Week,
            _ => Unit::Day,
        };
        let limits = Limits {
            earliest: Some(first),
            latest: last,
            quick: mode == "day",
            ..Default::default()
        };
        let anchor = limits.clamp(
            selected
                .get_untracked()
                .map_or_else(|| last.unwrap_or_else(clock::today), |(_, day)| day),
        );
        Some(
            Grid {
                viewport: linked_signal(move || Viewport {
                    anchor,
                    page: if unit == Unit::Month {
                        Page::Months
                    } else {
                        Page::Days
                    },
                }),
                selected,
                marks: None,
                limits: stored(Rc::new(limits)),
                pick: stored(Rc::new(move |day: Day| {
                    cx.emit(DesignCalendarEvent::Change(day.to_string()));
                }) as Rc<dyn Fn(Day)>),
                unit,
            }
            .render()
            .into_element(),
        )
    })
}

#[derive(Clone, Copy)]
pub(super) struct Grid {
    viewport: LinkedSignal<Viewport>,
    selected: Memo<Option<(Day, Day)>>,
    marks: Option<Memo<BTreeSet<Day>>>,
    limits: Stored<Rc<Limits>>,
    pick: Stored<Rc<dyn Fn(Day)>>,
    unit: Unit,
}

impl Grid {
    pub(super) fn single(
        state: Picker,
        limits: Rc<Limits>,
        marks: Option<Memo<BTreeSet<Day>>>,
        pick: Stored<Rc<dyn Fn(Day)>>,
    ) -> Self {
        Self {
            viewport: state.viewport,
            selected: computed(move || state.selected.get().map(|day| (day, day))),
            marks,
            limits: stored(limits),
            pick,
            unit: Unit::Day,
        }
    }

    fn browse(self, day: Day, page: Page) {
        crate::ui::haptics::selection();
        self.viewport.set(Viewport {
            anchor: self.limits.with(|limits| limits.clamp(day)),
            page,
        });
    }

    fn choose(self, day: Day) {
        // The separate shortcut control supplies its own feedback.
        if self.selected.get_untracked() != Some((day, day)) {
            crate::ui::haptics::selection();
        }
        self.pick.with(|f| f(day));
    }

    pub(super) fn render(self) -> impl IntoElement {
        // Do not rebuild the day cells on selection within the same month.
        let visible = computed(move || {
            let view = self.viewport.get();
            let day = self.limits.with(|limits| limits.clamp(view.anchor));
            (view.page, day.0.first_of_month())
        });
        let columns = computed(|| {
            if window().width.0 / font_scale() < 340.0 {
                3
            } else {
                4
            }
        });
        let keyboard = DayFocus::new(self);
        let quick = shortcuts(self.limits.get(), self.viewport, self.selected, self.pick);
        let panel = dynamic(move || {
            let (page, date) = visible.get();
            let year = date.year();
            let limits = self.limits.get();
            let first = limits.earliest.unwrap_or(Day(jiff::civil::date(1, 1, 1)));
            let last = limits
                .last()
                .unwrap_or(Day(jiff::civil::date(9999, 12, 31)));
            let width = columns.get();
            let (title, start, end, content) = match page {
                Page::Days => {
                    let title = if s().lang == Lang::Zh {
                        format!("{}年{}月", year, date.month())
                    } else {
                        date.strftime("%B %Y").to_string()
                    };
                    (
                        title,
                        date,
                        date.last_of_month(),
                        self.days(Day(date), keyboard).into_element(),
                    )
                }
                Page::Months => {
                    let title = if s().lang == Lang::Zh {
                        format!("{year}年")
                    } else {
                        year.to_string()
                    };
                    let items = (1..=12).map(move |m| {
                        let month = jiff::civil::date(year, m, 1);
                        let day = Day(month).max(first);
                        let enabled = day <= last && day.0 <= month.last_of_month();
                        let label = if s().lang == Lang::Zh {
                            format!("{m}月")
                        } else {
                            month.strftime("%b").to_string()
                        };
                        choice(
                            format!("month-{year}-{m:02}"),
                            label,
                            enabled,
                            move || {
                                self.selected
                                    .get()
                                    .is_some_and(|(d, _)| d.0.first_of_month() == month)
                            },
                            move || {
                                if self.unit == Unit::Month {
                                    self.choose(day);
                                } else {
                                    self.browse(day, Page::Days);
                                }
                            },
                        )
                    });
                    (
                        title,
                        date.first_of_year(),
                        date.last_of_year(),
                        rows(items, 3),
                    )
                }
                Page::Years => {
                    let size = (width * 4) as i16;
                    let upper = last.0.year() - (last.0.year() - year) / size * size;
                    let lower = first.0.year().max(upper - size + 1);
                    let items = (lower..=upper).map(move |y| {
                        choice(
                            format!("year-{y}"),
                            y.to_string(),
                            true,
                            move || self.selected.get().is_some_and(|(d, _)| d.0.year() == y),
                            move || {
                                self.browse(
                                    Day(jiff::civil::date(y, date.month(), 1)),
                                    Page::Months,
                                )
                            },
                        )
                    });
                    (
                        format!("{lower}–{upper}"),
                        jiff::civil::date(lower, 1, 1),
                        jiff::civil::date(upper, 12, 31),
                        rows(items, width),
                    )
                }
            };
            view()
                .child(self.header(
                    page,
                    title,
                    (Day(start) > first).then(|| Day(start).plus_days(-1)),
                    (Day(end) < last).then(|| Day(end).plus_days(1)),
                ))
                .child(content)
                .into_element()
        });
        view().gap_2().child(quick).child(panel)
    }

    fn header(
        self,
        page: Page,
        title: String,
        previous: Option<Day>,
        next: Option<Day>,
    ) -> impl IntoElement {
        let arrow = move |back: bool, target: Option<Day>| {
            let label = match (page, back) {
                (Page::Days, true) => s().previous_month,
                (Page::Days, false) => s().next_month,
                (Page::Months, true) => copy("Previous year", "上年"),
                (Page::Months, false) => copy("Next year", "下年"),
                (Page::Years, true) => copy("Earlier years", "更早的年份"),
                (Page::Years, false) => copy("Later years", "更晚的年份"),
            };
            nsh_base::button()
                .size(px(CELL))
                .items_center()
                .justify_center()
                .rounded_full()
                .active(|s| s.bg(color::sunken()))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
                .disabled(target.is_none())
                .accessibility_label(move || Some(label.into()))
                .on_press(move || {
                    if let Some(to) = target {
                        self.browse(to, page);
                    }
                })
                .child(icon(
                    if back {
                        Icon::ChevronLeft
                    } else {
                        Icon::ChevronRight
                    },
                    19.,
                    if target.is_some() {
                        color::ink()
                    } else {
                        color::faint()
                    },
                ))
        };
        let action = match page {
            Page::Days => copy("Choose month", "选择月份"),
            Page::Months => copy("Choose year", "选择年份"),
            Page::Years => copy("Back to months", "返回月份"),
        };
        view()
            .flex_row()
            .items_center()
            .justify_between()
            .child(arrow(true, previous))
            .child(
                nsh_base::button()
                    .test_id("calendar-heading")
                    .accessibility_label(Some(format!("{title} · {action}").into()))
                    .min_h(px(CELL))
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .flex_shrink(1.)
                    .min_w(px(0.))
                    .active(|s| s.opacity(0.7))
                    .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
                    .on_press(move || {
                        crate::ui::haptics::selection();
                        self.viewport.update(|view| {
                            view.page = match page {
                                Page::Days => Page::Months,
                                Page::Months => Page::Years,
                                Page::Years => Page::Months,
                            }
                        });
                    })
                    .child(
                        text(title)
                            .typo(Type::Headline)
                            .tabular_nums()
                            .text_color(color::ink())
                            .flex_shrink(1.)
                            .number_of_lines(1)
                            .shrink_to_fit(0.75),
                    )
                    .child(icon(Icon::ChevronDown, 16., color::muted())),
            )
            .child(arrow(false, next))
    }

    fn days(self, first: Day, keyboard: DayFocus) -> impl IntoElement {
        let start = match s().week_start() {
            WeekStart::Monday => first.0.weekday().to_monday_zero_offset(),
            WeekStart::Sunday => first.0.weekday().to_sunday_zero_offset(),
        };
        let origin = first.plus_days(-i32::from(start));
        let first_valid = self.limits.with(|l| l.clamp(first));
        let today = clock::today();
        // A selected week is a single row even across New Year. Do not
        // fill other months' spare rows or expose their unselected dates.
        let week = if self.unit == Unit::Week {
            self.selected
                .get()
                .filter(|(a, b)| *a <= Day(first.0.last_of_month()) && *b >= first)
        } else {
            None
        };
        let visible = move |day: Day| {
            day.0.first_of_month() == first.0 || week.is_some_and(|(a, b)| a <= day && day <= b)
        };
        let stop = computed(move || {
            let selected = self.selected.get().map(|(d, _)| d);
            [
                keyboard.pending.get(),
                keyboard.current.get(),
                selected,
                Some(today),
            ]
            .into_iter()
            .flatten()
            .find(|day| visible(*day) && self.limits.with(|l| l.accepts(*day)))
            .unwrap_or(first_valid)
        });
        let heading = view().flex_row().children((0..7).map(move |i| {
            let label = s().weekday_short(origin.plus_days(i));
            view()
                .flex_1()
                .min_w(px(0.))
                .items_center()
                .justify_center()
                .h(px(28.))
                .child(
                    text(label.trim_start_matches('周'))
                        .typo(Type::Subhead)
                        .text_color(color::muted())
                        .number_of_lines(1)
                        .max_w_full()
                        .shrink_to_fit(0.75),
                )
        }));
        view().child(heading).children((0..6).map(move |row| {
            view()
                .flex_row()
                .h(px(CELL))
                .children((0..7).map(move |col| {
                    let day = origin.plus_days(row * 7 + col);
                    if visible(day) {
                        self.day(day, day == today, keyboard, stop)
                    } else {
                        view().flex_1().into_element()
                    }
                }))
        }))
    }

    fn day(self, day: Day, today: bool, keyboard: DayFocus, stop: Memo<Day>) -> AnyElement {
        let enabled = self.limits.with(|l| l.accepts(day));
        let marked = move || {
            enabled
                && self
                    .marks
                    .is_some_and(|m| m.with(|days| days.contains(&day)))
        };
        let inside = move || {
            self.selected
                .get()
                .is_some_and(|(a, b)| (a..=b).contains(&day))
        };
        let edge = move || {
            self.selected
                .get()
                .is_some_and(|(a, b)| a == day || b == day)
        };
        let cell = element_ref();
        let ready = signal(false);
        effect(move || {
            if ready.get() && keyboard.pending.get() == Some(day) {
                cell.focus();
            }
        });
        view()
            .test_id(&format!("date-{day}"))
            .role(AccessibilityRole::Button)
            .label(move || day.to_string())
            .optional_hint(move || match (today, marked()) {
                (true, true) => Some(copy("Today, matching records", "今天，有匹配记录").into()),
                (true, false) => Some(s().today.into()),
                (false, true) => Some(copy("Matching records", "有匹配记录").into()),
                _ => None,
            })
            .disabled(!enabled)
            .accessibility_state(move || AccessibilityState {
                selected: inside(),
                disabled: !enabled,
                ..Default::default()
            })
            .element_ref(&cell)
            .on_layout(move |_: &Bounds<Points>| ready.set(true))
            .focusable(move || enabled && stop.get() == day)
            .on_focus(move || {
                keyboard.current.set(Some(day));
                keyboard.pending.set(None);
            })
            .on_blur(move || {
                if keyboard.current.get_untracked() == Some(day) {
                    keyboard.current.set(None)
                }
            })
            .on_press(move |_: &()| {
                if enabled {
                    self.choose(day)
                }
            })
            .flex_1()
            .min_w(px(0.0))
            .items_center()
            .justify_center()
            .active(|s| s.opacity(0.68))
            .focus_visible(|s| s.outline(px(2.)).outline_color(color::ink()))
            .child(
                view()
                    .absolute()
                    .h(px(FACE))
                    .left(px(0.))
                    .right(px(0.))
                    .bg(color::accent_soft())
                    .style_when(move || !inside(), |s| s.hidden())
                    .style_when(
                        move || self.selected.get().is_some_and(|(a, _)| a == day),
                        |s| s.left(relative(0.5)),
                    )
                    .style_when(
                        move || self.selected.get().is_some_and(|(_, b)| b == day),
                        |s| s.right(relative(0.5)),
                    ),
            )
            .child(
                view()
                    .size(px(FACE))
                    .rounded_full()
                    .items_center()
                    .justify_center()
                    .bg(move || {
                        if edge() {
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
                                move || edge() || today,
                                |s| s.font_weight(FontWeight::SEMIBOLD),
                            )
                            .text_color(move || {
                                if edge() {
                                    color::on_action()
                                } else if !enabled {
                                    color::faint()
                                } else if today || inside() {
                                    color::accent_ink()
                                } else {
                                    color::ink()
                                }
                            }),
                    )
                    .child(dynamic(move || {
                        marked().then(|| {
                            view()
                                .absolute()
                                .bottom(px(3.0))
                                .test_id(&format!("date-mark-{day}"))
                                .size(px(4.))
                                .rounded_full()
                                .bg(move || {
                                    if edge() {
                                        color::on_action()
                                    } else {
                                        color::accent()
                                    }
                                })
                                .into_element()
                        })
                    })),
            )
            .into_element()
    }
}

fn choice(
    id: String,
    label: String,
    enabled: bool,
    selected: impl Fn() -> bool + Copy + 'static,
    choose: impl Fn() + 'static,
) -> AnyElement {
    nsh_base::button()
        .test_id(&id)
        .accessibility_label(Some(label.clone().into()))
        .flex_1()
        .min_w(px(0.))
        .items_center()
        .justify_center()
        .min_h(px(56.))
        .disabled(!enabled)
        .selected(selected)
        .on_press(choose)
        .active(|s| s.opacity(0.68))
        .focus_visible(|s| s.outline(px(2.)).outline_color(color::ink()))
        .child(
            view()
                .w(relative(0.92))
                .max_w(px(86.))
                .min_h(px(40.))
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
                    text(label)
                        .typo(Type::Body)
                        .tabular_nums()
                        .number_of_lines(1)
                        .shrink_to_fit(0.85)
                        .style_when(selected, |s| s.font_weight(FontWeight::SEMIBOLD))
                        .text_color(move || {
                            if selected() {
                                color::on_action()
                            } else if enabled {
                                color::ink()
                            } else {
                                color::faint()
                            }
                        }),
                ),
        )
        .into_element()
}

fn rows(items: impl Iterator<Item = AnyElement>, width: usize) -> AnyElement {
    let mut items = items.peekable();
    let mut list = view().gap_1();
    while items.peek().is_some() {
        list = list.child(view().flex_row().children((0..width).map(|_| {
            items
                .next()
                .unwrap_or_else(|| view().flex_1().into_element())
        })));
    }
    list.into_element()
}

/// A single Tab stop in the day grid, including when Page Up/Down turns a month.
#[derive(Clone, Copy)]
struct DayFocus {
    current: Signal<Option<Day>>,
    pending: Signal<Option<Day>>,
}

impl DayFocus {
    fn new(grid: Grid) -> Self {
        let state = Self {
            current: signal(None),
            pending: signal(None),
        };
        effect(move || {
            let Some(day) = state.current.get() else {
                return;
            };
            let column = match s().week_start() {
                WeekStart::Monday => day.0.weekday().to_monday_zero_offset(),
                WeekStart::Sunday => day.0.weekday().to_sunday_zero_offset(),
            };
            let shift = |n| {
                day.0
                    .checked_add(jiff::Span::new().months(n))
                    .map(Day)
                    .unwrap_or(day)
            };
            for (key, next) in [
                ("left", day.plus_days(-1)),
                ("right", day.plus_days(1)),
                ("up", day.plus_days(-7)),
                ("down", day.plus_days(7)),
                ("home", day.plus_days(-i32::from(column))),
                ("end", day.plus_days(6 - i32::from(column))),
                ("pageup", shift(-1)),
                ("pagedown", shift(1)),
                ("shift+pageup", shift(-12)),
                ("shift+pagedown", shift(12)),
            ] {
                on_key_with(
                    key,
                    KeyOptions {
                        when: When::NotEditing,
                        repeat: true,
                        ..Default::default()
                    },
                    move |_| {
                        let date = grid.limits.with(|l| l.clamp(next));
                        if date != day && grid.limits.with(|l| l.accepts(date)) {
                            batch(|| {
                                state.pending.set(Some(date));
                                grid.viewport.set(Viewport::days(date));
                            });
                        }
                    },
                );
            }
            for key in ["space", "enter"] {
                on_key_with(
                    key,
                    KeyOptions {
                        when: When::NotEditing,
                        for_focus: true,
                        ..Default::default()
                    },
                    move |_| grid.choose(day),
                );
            }
        });
        state
    }
}
