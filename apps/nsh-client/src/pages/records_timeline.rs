//! The current page holds references into the day index. NSH builds a view
//! only when a heading, disclosure or individual record enters its window.
use super::*;
use crate::{
    i18n::statement_import::copy,
    pages::rows::{ICON_COLUMN, garmin_row},
    ui::surface::row_button,
};

#[derive(Clone, PartialEq)]
pub(super) enum Row {
    Header(DayHeader),
    Entry {
        entry: Entry,
        first: bool,
        leading: f32,
    },
    Weight(Weight),
    Garmin {
        day: Day,
        summary: navi_health::garmin::GarminDay,
        after_weight: bool,
    },
    Run {
        newest_day: Day,
        oldest_day: Day,
        newest_weight: Option<Weight>,
        oldest_weight: Option<Weight>,
        weight_days: usize,
        garmin_days: usize,
        count: usize,
        open: bool,
    },
}

impl Row {
    pub(super) fn key(&self) -> String {
        match self {
            Self::Header(d) => format!("day:{}", d.day),
            Self::Entry { entry, .. } => match entry {
                Entry::Meal(m) => format!("meal:{}", m.id),
                Entry::Transaction(t) => format!("transaction:{}", t.id),
                #[cfg(feature = "extensions")]
                Entry::Event(e) => format!("event:{}:{}", e.extension_id, e.id),
            },
            Self::Weight(w) => format!("weight:{}", w.day),
            Self::Garmin { day, .. } => format!("garmin:{day}"),
            Self::Run { newest_day, .. } => format!("run:{newest_day}"),
        }
    }

    /// A collapsed body-only span is a section boundary too: the previous
    /// day's title must not stay pinned above an unrelated span.
    fn starts_section(&self) -> bool {
        matches!(self, Self::Header(_) | Self::Run { .. })
    }

    fn render(&self, before_section: bool, expanded: Signal<BTreeSet<Day>>) -> AnyElement {
        let bottom = px(if before_section { 20.0 } else { 0.0 });
        match self {
            Self::Header(day) => day_header(day).into_element(),
            Self::Entry {
                entry,
                first,
                leading,
            } => {
                let row = match entry {
                    Entry::Meal(meal) => {
                        if let Some(photo) = &meal.photo {
                            spawn(photos::load(vec![photo.clone()]));
                        }
                        meal_row(meal.as_ref().clone(), *leading).into_element()
                    }
                    Entry::Transaction(t) => {
                        let sheets = Sheets::get();
                        let id = t.id.clone();
                        transaction_row(t.as_ref().clone(), *leading, move || {
                            sheets.finance.set(Some(id.clone()))
                        })
                        .into_element()
                    }
                    #[cfg(feature = "extensions")]
                    Entry::Event(e) => crate::ui::ext_view::event_row(e.as_ref().clone()),
                };
                view()
                    .px(px(space::GUTTER))
                    .pb(bottom)
                    .pt(if *first { px(12.0) } else { px(0.0) })
                    .child((!*first).then(|| divider(text_inset(*leading))))
                    .child(row)
                    .into_element()
            }
            Self::Weight(w) => {
                let sheets = Sheets::get();
                let day = w.day;
                view()
                    .px(px(space::GUTTER))
                    .pb(bottom)
                    .pt_2()
                    .child(weight_row(*w, move || sheets.body.set(Some(day))))
                    .into_element()
            }
            Self::Garmin {
                day,
                summary,
                after_weight,
            } => {
                let sheets = Sheets::get();
                let day = *day;
                view()
                    .px(px(space::GUTTER))
                    .pb(bottom)
                    .pt(if *after_weight { px(0.0) } else { px(8.0) })
                    .child((*after_weight).then(|| divider(text_inset(ICON_COLUMN))))
                    .child(garmin_row(summary.clone(), move || {
                        sheets.garmin.set(Some(day));
                    }))
                    .into_element()
            }
            Self::Run {
                newest_day,
                oldest_day,
                newest_weight,
                oldest_weight,
                weight_days,
                garmin_days,
                count,
                open,
            } => crate::ui::material::glass_card(view().px(px(space::GUTTER)))
                .test_id(&format!("records-run-{newest_day}"))
                .child(disclosure(
                    *newest_day,
                    *oldest_day,
                    *newest_weight,
                    *oldest_weight,
                    *weight_days,
                    *garmin_days,
                    *count,
                    *open,
                    expanded,
                ))
                .into_element(),
        }
    }
}

#[derive(PartialEq)]
pub(super) struct Timeline {
    pub(super) rows: Vec<Row>,
    pub(super) has_earlier: bool,
    pub(super) oldest_shown: Option<Day>,
}

pub(super) fn project(
    days: &[DayRecords],
    filter: Filter,
    weights_only: bool,
    focus: Option<Day>,
    shown: usize,
    expanded: &BTreeSet<Day>,
) -> Timeline {
    let mut matching = days
        .iter()
        .filter(|d| focus.is_none_or(|day| d.day == day) && d.matches(filter, weights_only));
    let page: Vec<_> = matching.by_ref().take(shown).collect();
    let oldest_shown = page.last().map(|d| d.day);
    let collapse = filter == Filter::All && focus.is_none();
    let focused = focus.is_some();
    let mut rows = Vec::new();
    for group in page.chunk_by(|a, b| collapse && a.entries.is_empty() && b.entries.is_empty()) {
        if let [first, .., last] = group {
            let newest_day = first.day;
            let oldest_day = last.day;
            let newest_weight = group.iter().find_map(|d| d.weight);
            let oldest_weight = group.iter().rev().find_map(|d| d.weight);
            let weight_days = group.iter().filter(|d| d.weight.is_some()).count();
            let garmin_days = group.iter().filter(|d| d.garmin.is_some()).count();
            let open = expanded.contains(&newest_day);
            rows.push(Row::Run {
                newest_day,
                oldest_day,
                newest_weight,
                oldest_weight,
                weight_days,
                garmin_days,
                count: group.len(),
                open,
            });
            if open {
                rows.extend(
                    group
                        .iter()
                        .map(|day| Row::Header(day.header(filter, false))),
                );
            }
        } else {
            for day in group {
                append_day(&mut rows, day, filter, focused);
            }
        }
    }
    Timeline {
        rows,
        has_earlier: matching.next().is_some(),
        oldest_shown,
    }
}

fn append_day(rows: &mut Vec<Row>, day: &DayRecords, filter: Filter, focused: bool) {
    rows.push(Row::Header(day.header(filter, focused)));
    if filter == Filter::Body {
        let mut had_weight = false;
        if let Some(weight) = day.weight {
            rows.push(Row::Weight(weight));
            had_weight = true;
        }
        if let Some(summary) = &day.garmin {
            rows.push(Row::Garmin {
                day: day.day,
                summary: summary.clone(),
                after_weight: had_weight,
            });
        }
        return;
    }
    if focused && filter == Filter::All {
        let mut had_weight = false;
        if let Some(weight) = day.weight {
            rows.push(Row::Weight(weight));
            had_weight = true;
        }
        if let Some(summary) = &day.garmin {
            rows.push(Row::Garmin {
                day: day.day,
                summary: summary.clone(),
                after_weight: had_weight,
            });
        }
    }
    let leading = leading_width(
        filter != Filter::Transactions
            && day
                .entries
                .iter()
                .any(|e| matches!(e, Entry::Meal(m) if m.photo.is_some())),
    );
    let mut first = true;
    for entry in &day.entries {
        if !filter.accepts(entry) {
            continue;
        }
        rows.push(Row::Entry {
            entry: entry.clone(),
            leading,
            first,
        });
        first = false;
    }
}

impl Timeline {
    pub(super) fn section_indices(&self) -> Vec<usize> {
        self.rows
            .iter()
            .enumerate()
            .filter_map(|(index, row)| row.starts_section().then_some(index))
            .collect()
    }
}

pub(super) fn list(timeline: Memo<Timeline>, expanded: Signal<BTreeSet<Day>>) -> impl IntoElement {
    let sections = computed(move || timeline.with(Timeline::section_indices));
    // The Rust host takes sticky indices as a static property. Reconcile the
    // same keyed virtual list only when that set changes. NSH keeps the
    // measured cell positions/keys, pins the actual header cell (including
    // its accessible actions), and lets the next section push it away.
    // Row sizes and the parent scroll offset remain native truth.
    dynamic(move || {
        virtual_list(
            move || timeline.with(|t| t.rows.len()),
            move |at| {
                let cell = computed(move || {
                    let index = at.index();
                    timeline.with(|t| {
                        t.rows.get(index).cloned().map(|row| {
                            let before_section =
                                t.rows.get(index + 1).is_some_and(Row::starts_section);
                            (row, before_section)
                        })
                    })
                });
                dynamic(move || {
                    cell.with(|value| {
                        value.as_ref().map(|(row, before_section)| {
                            untracked(|| row.render(*before_section, expanded))
                        })
                    })
                })
            },
        )
        .key("records-timeline")
        .test_id("records-timeline")
        .keys(move || timeline.with(|t| t.rows.iter().map(Row::key).collect::<Vec<_>>()))
        .estimated_item_size(px(80.0))
        .viewport(nsh_core::ListViewport::Parent)
        .sticky_header_indices(sections.get())
        .sticky_header_offset(safe_area().top)
    })
}

#[allow(clippy::too_many_arguments)]
fn disclosure(
    newest_day: Day,
    oldest_day: Day,
    newest_weight: Option<Weight>,
    oldest_weight: Option<Weight>,
    weight_days: usize,
    garmin_days: usize,
    count: usize,
    open: bool,
    expanded: Signal<BTreeSet<Day>>,
) -> impl IntoElement {
    let span = if oldest_day.0.year() == newest_day.0.year() {
        s().week_span(oldest_day, newest_day)
    } else {
        format!("{oldest_day} – {newest_day}")
    };
    let detail = if garmin_days == 0
        && let (Some(oldest), Some(newest)) = (oldest_weight, newest_weight)
    {
        format!(
            "{} · {} → {} kg",
            s().weight_only_days.replace("{n}", &count.to_string()),
            s().kg(oldest.kg),
            s().kg(newest.kg)
        )
    } else {
        let mut parts =
            vec![copy("{n} body-only days", "仅身体 {n} 天").replace("{n}", &count.to_string())];
        if weight_days >= 2
            && let (Some(oldest), Some(newest)) = (oldest_weight, newest_weight)
        {
            parts.push(format!("{} → {} kg", s().kg(oldest.kg), s().kg(newest.kg)));
        } else if let Some(w) = newest_weight {
            parts.push(format!("{} kg", s().kg(w.kg)));
        } else if garmin_days > 0 {
            parts.push(s().garmin.to_owned());
        }
        parts.join(" · ")
    };
    let summary = format!("{span} · {detail}");
    row_button(move || {
        expanded.update(|days| {
            if !days.remove(&newest_day) {
                days.insert(newest_day);
            }
        })
    })
    .px_1()
    .py_2()
    .min_h(px(48.0))
    .gap_2()
    .accessibility_label(move || {
        Some(
            format!(
                "{summary}, {}",
                if open {
                    s().collapse_records
                } else {
                    s().expand_records
                }
            )
            .into(),
        )
    })
    .selected(open)
    .child(
        view()
            .flex_1()
            .min_w(px(0.0))
            .gap_1()
            .child(
                text(span)
                    .typo(Type::Headline)
                    .text_color(color::INK)
                    .number_of_lines(1),
            )
            .child(
                text(detail)
                    .typo(Type::Subhead)
                    .tabular_nums()
                    .text_color(color::MUTED),
            ),
    )
    .child(icon(
        if open {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        },
        18.0,
        color::MUTED,
    ))
}
