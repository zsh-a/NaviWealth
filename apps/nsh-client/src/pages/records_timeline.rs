//! The current page holds references into the day index. NSH builds a view
//! only when a heading, disclosure or individual record enters its window.
use super::*;
use crate::{
    data::body_metrics,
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
            },
            Self::Weight(w) => format!("weight:{}", w.day),
            Self::Garmin { day, .. } => format!("garmin:{day}"),
            Self::Run { newest_day, .. } => format!("run:{newest_day}"),
        }
    }

    fn render(&self, top: bool, expanded: Signal<BTreeSet<Day>>) -> AnyElement {
        match self {
            Self::Header(day) => view()
                .pt(if top { px(0.0) } else { px(20.0) })
                .child(day_header(day))
                .into_element(),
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
                };
                view()
                    .pt(if *first { px(12.0) } else { px(0.0) })
                    .child((!*first).then(|| divider(text_inset(*leading))))
                    .child(row)
                    .into_element()
            }
            Self::Weight(w) => {
                let sheets = Sheets::get();
                let day = w.day;
                view()
                    .pt_2()
                    .child(weight_row(*w, move || {
                        if body_metrics::on(day).is_some() {
                            sheets.body.set(Some(day));
                        } else {
                            sheets.weight.set(Some(day));
                        }
                    }))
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
            } => view()
                .pt(if top { px(0.0) } else { px(20.0) })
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
    let mut matching = days.iter().filter(|d| {
        focus.is_none_or(|day| d.day == day)
            && match filter {
                Filter::All => true,
                Filter::Transactions => d.entries.len() > d.meals,
                Filter::Meals => d.meals > 0,
                Filter::Body => {
                    if weights_only {
                        d.weight.is_some()
                    } else {
                        d.weight.is_some() || d.garmin.is_some()
                    }
                }
            }
    });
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
        if matches!(
            (filter, entry),
            (Filter::Meals, Entry::Transaction(_)) | (Filter::Transactions, Entry::Meal(_))
        ) {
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

pub(super) fn list(timeline: Memo<Timeline>, expanded: Signal<BTreeSet<Day>>) -> impl IntoElement {
    virtual_list(
        move || timeline.with(|t| t.rows.len()),
        move |at| {
            let cell = computed(move || {
                let index = at.index();
                timeline.with(|t| t.rows.get(index).cloned().map(|r| (r, index == 0)))
            });
            dynamic(move || {
                cell.with(|value| {
                    value
                        .as_ref()
                        .map(|(row, top)| untracked(|| row.render(*top, expanded)))
                })
            })
        },
    )
    .keys(move || timeline.with(|t| t.rows.iter().map(Row::key).collect::<Vec<_>>()))
    .estimated_item_size(px(80.0))
    .viewport(nsh_core::ListViewport::Parent)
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
