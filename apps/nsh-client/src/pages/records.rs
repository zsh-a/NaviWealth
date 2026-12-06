//! Records timeline, newest day first. Filters share one daily index; the
//! scrolling window constructs headers and individual entries on demand.

#[path = "records_data.rs"]
mod data;
#[path = "records_timeline.rs"]
mod timeline;
use data::group;
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use navi_finance::{journal::Transaction, money};
use navi_health::garmin::GarminDay;
use nsh_base::button;
use nsh_core::{geometry::Point, prelude::*};

use super::{
    drafts::drafts_section,
    finance::transaction_row,
    home::Sheets,
    rows::{divider, leading_width, meal_row, text_inset, weight_row},
};
use crate::{
    data::{clock, finance, garmin, meals, photos, weights},
    domain::{
        format,
        meal::{Day, Meal},
        weight::Weight,
    },
    i18n::{s, statement_import::copy},
    ui::{
        Btn, Icon, IconBtn, Size, Type, Typo, chip, color,
        feedback::empty_state,
        icon,
        segmented::{Segment, segmented},
        space,
        toolbar::{cluster_icon, toolbar_cluster},
    },
};

/// Days shown at first, and added by Show earlier.
const PAGE: usize = 21;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Meals,
    Body,
    Transactions,
    #[cfg(feature = "extensions")]
    Events,
}

/// One row of a day.
#[derive(Clone, PartialEq)]
enum Entry {
    Meal(Rc<Meal>),
    Transaction(Rc<Transaction>),
    #[cfg(feature = "extensions")]
    Event(Rc<crate::data::extensions::EventRecord>),
}

impl Filter {
    fn accepts(self, entry: &Entry) -> bool {
        match (self, entry) {
            (Self::All, _)
            | (Self::Meals, Entry::Meal(_))
            | (Self::Transactions, Entry::Transaction(_)) => true,
            #[cfg(feature = "extensions")]
            (Self::Events, Entry::Event(_)) => true,
            _ => false,
        }
    }
}

/// A day with entries, newest entry first.
#[derive(Clone, PartialEq)]
struct DayRecords {
    day: Day,
    kcal: f64,
    meals: usize,
    weight: Option<Weight>,
    garmin: Option<GarminDay>,
    spending: Option<money::Minor>,
    foreign_spending: Vec<(navi_finance::currency::Currency, i64)>,
    entries: Vec<Entry>,
}

/// Only the totals and actions visible in this filter.
#[derive(Clone, PartialEq)]
struct DayHeader {
    day: Day,
    kcal: Option<f64>,
    weight: Option<Weight>,
    garmin: Option<GarminDay>,
    spending: Option<money::Minor>,
    foreign_spending: Vec<(navi_finance::currency::Currency, i64)>,
}

impl DayRecords {
    fn empty(day: Day) -> Self {
        Self {
            day,
            kcal: 0.0,
            meals: 0,
            weight: None,
            garmin: None,
            spending: None,
            foreign_spending: Vec::new(),
            entries: Vec::new(),
        }
    }

    fn matches(&self, filter: Filter, weights_only: bool) -> bool {
        match filter {
            Filter::All => true,
            Filter::Body => self.weight.is_some() || (!weights_only && self.garmin.is_some()),
            _ => self.entries.iter().any(|e| filter.accepts(e)),
        }
    }

    fn header(&self, filter: Filter, focused: bool) -> DayHeader {
        let money = matches!(filter, Filter::All | Filter::Transactions);
        let meals = matches!(filter, Filter::All | Filter::Meals);
        let fold_body_into_header = filter == Filter::All && !focused;
        DayHeader {
            day: self.day,
            weight: self.weight.filter(|_| fold_body_into_header),
            garmin: self.garmin.clone().filter(|_| fold_body_into_header),
            kcal: (meals && self.meals > 0).then_some(self.kcal),
            spending: self.spending.filter(|_| money),
            foreign_spending: if money {
                self.foreign_spending.clone()
            } else {
                Vec::new()
            },
        }
    }
}

/// Whether the timeline has any confirmed data, across enabled record kinds.
pub(super) fn has_records() -> bool {
    #[cfg(feature = "extensions")]
    let has_events = !crate::data::extensions::events().is_empty();
    #[cfg(not(feature = "extensions"))]
    let has_events = false;
    !meals::all().is_empty()
        || !weights::all().is_empty()
        || !finance::transactions_snapshot().is_empty()
        || garmin::all().iter().any(|(_, summary)| !summary.is_empty())
        || has_events
}

fn day_index() -> Vec<DayRecords> {
    let grouped = group(
        meals::all(),
        weights::all(),
        garmin::all(),
        finance::transactions(),
        &clock::zone(),
    );
    #[cfg(feature = "extensions")]
    let grouped = data::merge_events(grouped, crate::data::extensions::events(), &clock::zone());
    grouped
}

/// The same native timeline, explicitly focused on a semantic Records day.
/// Keep the selected Records extension intact; Back returns to the invoking
/// detail page, and All days returns to the user's chosen Records tab.
#[cfg(feature = "extensions")]
pub fn records_day_page(day: Day, kind: crate::nav::RecordsFocus) -> nsh_core::element::NavPage {
    use super::parts::{status_bar, top_bar};
    let focus = signal(Some(day));
    let selected = match kind {
        crate::nav::RecordsFocus::All => Filter::All,
        crate::nav::RecordsFocus::Transactions => Filter::Transactions,
    };
    let filter = signal(selected);
    let days = computed(day_index);
    let expanded = signal(BTreeSet::new());
    let timeline = computed(move || {
        days.with(|days| {
            expanded.with(|open| timeline::project(days, selected, false, focus.get(), 1, open))
        })
    });
    nsh_base::nav_page()
        .title(|| s().records)
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(top_bar(|| s().records.into(), crate::nav::pop, None))
                .child(view().px(px(space::GUTTER)).py_2().child(focus_bar(
                    focus,
                    filter,
                    days,
                    || {
                        crate::nav::truncate(0);
                        crate::nav::select(crate::nav::Tab::Records);
                    },
                )))
                .child(
                    scroll().flex_1().test_id("native-records-day").child(
                        view()
                            .gap_4()
                            .pb(move || px(safe_area().bottom.0 + 24.0))
                            .child(
                                when(
                                    move || timeline.with(|t| t.rows.is_empty()),
                                    || {
                                        view()
                                            .px(px(space::GUTTER))
                                            .child(empty_state(Icon::List, || s().empty_day.into()))
                                    },
                                )
                                .otherwise(move || timeline::list(timeline, expanded)),
                            ),
                    ),
                ),
        )
}

/// Native Today/Review/calendar interactions select the Records tab and
/// enter its current provider's exact-day workflow. Only the native tab
/// consumes the legacy focus signals.
pub(super) fn jump_to_day(sheets: Sheets, day: Day, filter: crate::nav::RecordsFocus) {
    use crate::nav::{self, RecordsFocus, Tab};
    nav::truncate(0);
    nav::select(Tab::Records);
    #[cfg(feature = "extensions")]
    if crate::data::extensions::providers::selected(
        crate::data::extensions::providers::ProviderKey::Records,
    )
    .is_some()
    {
        sheets.jump_to.set(None);
        sheets.jump_transactions.set(None);
        nav::open_records_day(day, filter);
        return;
    }
    match filter {
        RecordsFocus::All => {
            sheets.jump_transactions.set(None);
            sheets.jump_to.set(Some(day));
        }
        RecordsFocus::Transactions => {
            sheets.jump_to.set(None);
            sheets.jump_transactions.set(Some(day));
        }
    }
}

pub fn records_tab() -> impl IntoElement {
    let filter = signal(Filter::All);
    let weights_only = signal(false);
    let shown = signal(PAGE);
    let search_open = signal(false);
    let query = signal(String::new());
    let days = computed(day_index);
    #[cfg(feature = "extensions")]
    effect(move || {
        if !crate::data::extensions::has_event_kinds() && filter.get() == Filter::Events {
            filter.set(Filter::All);
        }
    });
    let has_both_body_sources = computed(move || {
        days.with(|all| {
            let has_w = all.iter().any(|d| d.weight.is_some());
            let has_g = all.iter().any(|d| d.garmin.is_some());
            has_w && has_g
        })
    });
    let filtered_days = computed(move || {
        let needle = query.get().trim().to_lowercase();
        if needle.is_empty() {
            return days.get();
        }
        days.with(|all| {
            all.iter()
                .filter_map(|day| {
                    let entries: Vec<Entry> = day
                        .entries
                        .iter()
                        .filter(|entry| match entry {
                            Entry::Meal(m) => {
                                m.title
                                    .as_deref()
                                    .is_some_and(|t| t.to_lowercase().contains(&needle))
                                    || m.foods
                                        .iter()
                                        .any(|f| f.name.to_lowercase().contains(&needle))
                            }
                            Entry::Transaction(t) => {
                                t.payee.to_lowercase().contains(&needle)
                                    || t.note.to_lowercase().contains(&needle)
                                    || t.postings.iter().any(|p| {
                                        p.account.as_str().to_lowercase().contains(&needle)
                                    })
                            }
                            #[cfg(feature = "extensions")]
                            Entry::Event(e) => {
                                e.name.to_lowercase().contains(&needle)
                                    || e.extension_name.to_lowercase().contains(&needle)
                            }
                        })
                        .cloned()
                        .collect();
                    if entries.is_empty() {
                        None
                    } else {
                        Some(DayRecords {
                            entries,
                            weight: None,
                            garmin: None,
                            ..day.clone()
                        })
                    }
                })
                .collect()
        })
    });
    let sheets = Sheets::get();
    // The one day the calendar opened, shown alone until All days.
    let focus = signal(None::<Day>);
    let expanded = signal(BTreeSet::<Day>::new());
    // Modal and pushed-page Back are handled by their native scopes. Within
    // Records, dismiss the most local reading state before leaving the tab.
    on_back_press(move || {
        if !crate::nav::open().is_empty() || crate::nav::tab() != crate::nav::Tab::Records {
            return false;
        }
        if search_open.get_untracked() {
            search_open.set(false);
            query.set(String::new());
        } else if focus.get_untracked().is_some() {
            focus.set(None);
        } else if filter.get_untracked() != Filter::All || weights_only.get_untracked() {
            expanded.update(BTreeSet::clear);
            filter.set(Filter::All);
            weights_only.set(false);
        } else {
            return false;
        }
        true
    });
    let list = element_ref();
    let seen = stored(untracked(|| {
        crate::nav::retap_count(crate::nav::Tab::Records)
    }));
    effect(move || {
        let count = crate::nav::retap_count(crate::nav::Tab::Records);
        if count != seen.replace(count) {
            untracked(|| focus.set(None));
            list.scroll_to(
                Point {
                    x: px(0.0),
                    y: px(0.0),
                },
                !untracked(reduce_motion),
            );
        }
    });
    effect(move || {
        let Some(day) = sheets.jump_to.get() else {
            return;
        };
        untracked(|| {
            sheets.jump_to.set(None);
            expanded.update(BTreeSet::clear);
            filter.set(Filter::All);
            focus.set(Some(day));
        });
        list.scroll_to(
            Point {
                x: px(0.0),
                y: px(0.0),
            },
            false,
        );
    });
    effect(move || {
        let Some(day) = sheets.jump_transactions.get() else {
            return;
        };
        untracked(|| {
            sheets.jump_transactions.set(None);
            expanded.update(BTreeSet::clear);
            filter.set(Filter::Transactions);
            focus.set(Some(day));
        });
        list.scroll_to(
            Point {
                x: px(0.0),
                y: px(0.0),
            },
            false,
        );
    });
    let timeline = computed(move || {
        let (filter, only_w, focus, shown) = (
            filter.get(),
            weights_only.get() && has_both_body_sources.get(),
            focus.get(),
            shown.get(),
        );
        filtered_days.with(|days| {
            expanded.with(|open| timeline::project(days, filter, only_w, focus, shown, open))
        })
    });
    view().flex_1().relative().child(scroll()
        .flex_1()
        .element_ref(&list)
        .on_scroll(crate::pages::dock::follow_scroll(crate::nav::Tab::Records))
        .test_id("records-scroll")
        .child(
            view()
                .pt_safe_area_plus(px(12.0))
                .pb(move || px(crate::pages::home::dock_top_inset() + 28.0))
                .gap_5()
                .child(crate::pages::home::receding_header(
                    crate::nav::Tab::Records,
                    view()
                        .px(px(space::GUTTER))
                        .gap_3()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    text(|| s().records)
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .typo(Type::LargeTitle)
                                        .text_color(color::INK)
                                        .number_of_lines(1)
                                        .shrink_to_fit(0.75)
                                        .role(AccessibilityRole::Header),
                                )
                                .child(toolbar_cluster(vec![
                                    cluster_icon(
                                        Icon::Search,
                                        || copy("Search records", "搜索记录").into(),
                                        move || {
                                            let next = !search_open.get_untracked();
                                            search_open.set(next);
                                            if !next {
                                                query.set(String::new());
                                            }
                                        },
                                    ),
                                    cluster_icon(
                                        Icon::Calendar,
                                        || s().go_to_day.into(),
                                        move || sheets.jump.set(true),
                                    ),
                                    cluster_icon(
                                        Icon::Receipt,
                                        || crate::i18n::statement_import::title().into(),
                                        || crate::nav::push(crate::nav::Route::StatementImport),
                                    ),
                                ])),
                        )
                        .child(when(
                            move || search_open.get(),
                            move || {
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        crate::ui::field::text_input(query)
                                            .label(|| copy("Search records", "搜索记录"))
                                            .test_id("records-search-input")
                                            .placeholder(|| {
                                                copy(
                                                    "Payee, category, or food…",
                                                    "搜索商户、分类或食物…",
                                                )
                                                .to_owned()
                                            })
                                            .flex_1()
                                            .min_w(px(0.0)),
                                    )
                                    .child(when(
                                        move || !query.with(String::is_empty),
                                        move || {
                                            IconBtn::new(Icon::Close, || s().close.into())
                                                .on_press(move || query.set(String::new()))
                                        },
                                    ))
                            },
                        )),
                ))
                .child(when(|| !network().online(), || gutter(crate::ui::feedback::offline_notice())))
                .child(crate::pages::home::receding_hero(
                    crate::nav::Tab::Records,
                    gutter(when(
                        move || focus.get().is_some(),
                        move || focus_bar(focus, filter, days, move || focus.set(None)),
                    )
                    .otherwise(move || {
                        view()
                            .gap_3()
                            .child(dynamic(move || {
                                let segments = vec![
                                    Segment::new(Filter::All, || s().all_records.into()),
                                    Segment::new(Filter::Transactions, || s().transactions.into()),
                                    Segment::new(Filter::Meals, || s().meals.into()),
                                    Segment::new(Filter::Body, || copy("Body", "身体").into()),
                                ];
                                #[cfg(feature = "extensions")]
                                let segments = {
                                    let mut segments = segments;
                                    if crate::data::extensions::has_event_kinds() {
                                        segments.push(Segment::new(Filter::Events, || {
                                            copy("Events", "事件").into()
                                        }));
                                    }
                                    segments
                                };
                                segmented(
                                    segments,
                                    move || filter.get(),
                                    move |f| {
                                        expanded.update(BTreeSet::clear);
                                        filter.set(f);
                                    },
                                )
                                .into_element()
                            }))
                            .child(when(
                                move || filter.get() == Filter::Body && has_both_body_sources.get(),
                                move || {
                                    nsh_base::toggle_group()
                                        .flex_row()
                                        .gap_2()
                                        .child(chip(
                                            || copy("All body", "全部身体").into(),
                                            move || !weights_only.get(),
                                            move || weights_only.set(false),
                                        ))
                                        .child(chip(
                                            || copy("With weight", "仅看含体重").into(),
                                            move || weights_only.get(),
                                            move || weights_only.set(true),
                                        ))
                                },
                            ))
                    })),
                ))
                .child(when(|| !crate::data::capture::all().is_empty(), || gutter(drafts_section(true))))
                .child(
                    when(
                        move || timeline.with(|t| t.rows.is_empty()),
                        move || {
                            // The header's 导入账单 already names the import path;
                            // the empty state offers the one universal entry.
                            gutter(crate::ui::surface::card().child(empty_state(Icon::List, move || {
                                    if focus.get().is_some() { s().empty_day.into() }
                                    else { s().no_records.into() }
                                })
                                .body(|| copy("Meals, spending, body metrics and events appear here in order. You can also import a statement.", "餐食、支出、身体指标与事件会按时间显示在这里，也可以导入账单。").into())
                                .action(view().gap_2().w_full()
                                    .child(Btn::primary().label(|| s().new_entry.into()).on_press(|| crate::nav::push(crate::nav::Route::Assistant)))
                                    .child(Btn::secondary().label(|| crate::i18n::statement_import::title().into()).on_press(|| crate::nav::push(crate::nav::Route::StatementImport))))))
                        },
                    )
                    .otherwise(move || {
                        let can_pull_earlier_garmin = move || {
                            filter.get() == Filter::Body
                                && !weights_only.get()
                                && focus.get().is_none()
                                && garmin::connected()
                        };
                        view()
                            .gap_5()
                            .child(timeline::list(timeline, expanded))
                            .child(when(
                                move || timeline.with(|t| t.has_earlier),
                                move || {
                                    gutter(Btn::secondary()
                                        .label(|| s().show_earlier.into())
                                        .on_press(move || shown.update(|n| *n += PAGE)))
                                },
                            ))
                            .child(when(
                                move || {
                                    can_pull_earlier_garmin() && timeline.with(|t| !t.has_earlier)
                                },
                                move || {
                                    gutter(Btn::secondary()
                                        .icon(Icon::Refresh)
                                        .busy(|| garmin::sync_state() == garmin::SyncState::Syncing)
                                        .label(|| {
                                            if let Some(p) = garmin::progress() {
                                                format!(
                                                    "{} {}/{}",
                                                    copy(
                                                        "Syncing earlier Garmin",
                                                        "正在加载更早 Garmin"
                                                    ),
                                                    p.completed,
                                                    p.total
                                                )
                                                .into()
                                            } else {
                                                copy(
                                                    "Load earlier 90 days from Garmin",
                                                    "从 Garmin 加载更早 90 天",
                                                )
                                                .into()
                                            }
                                        })
                                        .on_press(move || {
                                            let anchor = garmin::coverage_bounds()
                                                .map(|(from, _)| from)
                                                .or_else(|| {
                                                    timeline.with_untracked(|t| t.oldest_shown)
                                                })
                                                .unwrap_or_else(clock::today);
                                            let to = anchor.plus_days(-1);
                                            let from = anchor.plus_days(-90);
                                            garmin::request_range(from, to, false);
                                            shown.update(|n| *n += 90);
                                        }))
                                },
                            ))
                    }),
                ),
        ))
        // The sticky band starts below the Android status inset. Mask the
        // scrolled rows above the band so they cannot compete with system icons.
        .child(view().absolute().top_0().left_0().right_0()
            .h(move || safe_area().top)
            .bg(color::CANVAS)
            .opacity(move || (crate::pages::dock::scroll_offset(crate::nav::Tab::Records) / 40.0).clamp(0.0, 1.0))
            .pointer_events(PointerEvents::None)
            .accessibility_elements_hidden(true))
}

/// Keep individual rows inset while the day glass band spans the scroll view.
fn gutter(content: impl IntoElement) -> impl IntoElement {
    view().px(px(space::GUTTER)).child(content)
}

/// Over a focused day: its short date, steps to the days matching `filter`
/// before and after it, and All days back to the whole list.
fn focus_bar(
    focus: Signal<Option<Day>>,
    filter: Signal<Filter>,
    days: Memo<Vec<DayRecords>>,
    all_days: impl Fn() + 'static,
) -> impl IntoElement {
    // A calendar selection need not have records. Step to the adjacent
    // recorded day in the chosen filter relative to that date, not an
    // implicit replacement of the date itself.
    let step = move |earlier: bool| {
        let day = focus.get()?;
        let active_filter = filter.get();
        days.with(|d| {
            if earlier {
                d.iter()
                    .find(|r| r.day < day && r.matches(active_filter, false))
            } else {
                d.iter()
                    .rev()
                    .find(|r| r.day > day && r.matches(active_filter, false))
            }
            .map(|record| record.day)
        })
    };
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            IconBtn::new(Icon::ChevronLeft, || s().previous_day.into())
                .on_press(move || {
                    if let Some(day) = untracked(|| step(true)) {
                        focus.set(Some(day));
                    }
                })
                .disabled(move || step(true).is_none()),
        )
        .child(
            text(move || focus.get().map(|d| s().short_date(d)).unwrap_or_default())
                .typo(Type::Headline)
                .text_color(color::INK)
                .text_center()
                .number_of_lines(1)
                .flex_1(),
        )
        .child(
            IconBtn::new(Icon::ChevronRight, || s().next_day.into())
                .on_press(move || {
                    if let Some(day) = untracked(|| step(false)) {
                        focus.set(Some(day));
                    }
                })
                .disabled(move || step(false).is_none()),
        )
        .child(
            Btn::tonal()
                .size(Size::Small)
                .label(|| s().all_days.into())
                .on_press(all_days),
        )
}

fn day_header(records: &DayHeader) -> impl IntoElement + use<> {
    let sheets = Sheets::get();
    let today = untracked(clock::today);
    let title = match today.days_since(records.day) {
        0 => s().today.to_owned(),
        1 => s().yesterday.to_owned(),
        _ => s().long_date(records.day),
    };
    let kcal = records
        .kcal
        .map(|kcal| format!("{} {}", format::kcal(kcal), s().kcal));
    let weight = records.weight.map(|w| {
        button()
            .on_press(move || sheets.body.set(Some(w.day)))
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .min_h(px(30.0))
            .px(px(10.0))
            .rounded_full()
            .hit_slop(EdgeInsets {
                top: px(9.0),
                bottom: px(9.0),
                left: px(4.0),
                right: px(4.0),
            })
            .bg(color::SURFACE_2)
            .active(|s| s.bg(color::SUNKEN))
            .accessibility_label({
                let label = format!(
                    "{}, {}, {} kg",
                    s().body_metrics,
                    s().long_date(w.day),
                    s().kg(w.kg)
                );
                move || Some(label.clone().into())
            })
            .child(icon(Icon::Scale, 13.0, color::MUTED))
            .child(
                text(format!("{} kg", s().kg(w.kg)))
                    .typo(Type::Caption)
                    .tabular_nums()
                    .text_color(color::BODY),
            )
    });
    let garmin_pill = records.garmin.as_ref().map(|g| {
        let day = records.day;
        let short = g
            .sleep_seconds
            .map(|secs| s().sleep_time(secs))
            .or_else(|| {
                g.total_burned_kcal()
                    .map(|k| format!("{} {}", format::kcal(f64::from(k)), s().kcal))
            })
            .or_else(|| g.steps.map(|st| format::kcal(f64::from(st))))
            .unwrap_or_else(|| s().garmin.to_owned());
        let label = format!("{}, {}, {short}", s().garmin, s().long_date(day));
        button()
            .on_press(move || sheets.garmin.set(Some(day)))
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .min_h(px(30.0))
            .px(px(10.0))
            .rounded_full()
            .hit_slop(EdgeInsets {
                top: px(9.0),
                bottom: px(9.0),
                left: px(4.0),
                right: px(4.0),
            })
            .bg(color::SURFACE_2)
            .active(|s| s.bg(color::SUNKEN))
            .accessibility_label(move || Some(label.clone().into()))
            .child(icon(Icon::Watch, 13.0, color::MUTED))
            .child(
                text(short)
                    .typo(Type::Caption)
                    .tabular_nums()
                    .text_color(color::BODY),
            )
    });
    let mut parts: Vec<String> = Vec::new();
    if let Some(amount) = records.spending {
        parts.push(format!(
            "{} {}",
            s().spending,
            crate::ui::currency::format(amount, navi_finance::currency::Currency::CNY)
        ));
    }
    if let Some(kcal) = kcal {
        parts.push(kcal);
    }
    for (currency, amount) in &records.foreign_spending {
        parts.push(format!(
            "{} {}",
            s().spending,
            crate::ui::currency::format(*amount, *currency)
        ));
    }
    // V5: each day heads its records with a glass band.
    crate::ui::material::glass_card(view().px(px(space::GUTTER)).py_2())
        .test_id(&format!("records-day-{}", records.day))
        .gap_1()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .min_h(px(30.0))
                .style_when(|| font_scale() > 1.2, |s| s.flex_col().items_start())
                .child(
                    text(title)
                        .typo(Type::Headline)
                        .text_color(color::INK)
                        .min_w(px(0.0))
                        .flex_1()
                        .style_when(
                            || font_scale() > 1.2,
                            |s| s.flex_grow(0.0).basis(auto()).w_full(),
                        )
                        .role(AccessibilityRole::Header),
                )
                .children((garmin_pill.is_some() || weight.is_some()).then(|| {
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .items_center()
                        .min_w(px(0.0))
                        .max_w(relative(1.0))
                        .child(garmin_pill)
                        .child(weight)
                })),
        )
        .child((!parts.is_empty()).then(|| {
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .style_when(|| font_scale() > 1.2, |s| s.flex_col().items_stretch())
                .children(parts.into_iter().enumerate().map(|(idx, part)| {
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .min_w(px(0.0))
                        .max_w(relative(1.0))
                        .style_when(|| font_scale() > 1.2, |s| s.w_full())
                        .child((idx > 0).then(|| {
                            text("·")
                                .style_when(|| font_scale() > 1.2, |s| s.hidden())
                                .typo(Type::Subhead)
                                .text_color(color::FAINT)
                                .accessibility_elements_hidden(true)
                        }))
                        .child(
                            text(part)
                                .typo(Type::Subhead)
                                .tabular_nums()
                                .min_w(px(0.0))
                                .style_when(|| font_scale() > 1.2, |s| s.flex_1())
                                .text_color(color::MUTED),
                        )
                }))
        }))
}
