//! Exact day recovery rows. Long days use the same keyed native virtual list.
use super::*;
use crate::pages::rows::{ICON_COLUMN, garmin_row};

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
        }
    }

    fn render(&self) -> AnyElement {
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
                        let id = t.id.clone();
                        transaction_row(t.as_ref().clone(), *leading, move || {
                            crate::pages::finance::open_record(id.clone())
                        })
                        .into_element()
                    }
                    #[cfg(feature = "extensions")]
                    Entry::Event(e) => crate::ui::extension_surfaces::event_row(e.as_ref().clone()),
                };
                view()
                    .px(px(space::GUTTER))
                    .pt(if *first { px(12.0) } else { px(0.0) })
                    .child((!*first).then(|| divider(text_inset(*leading))))
                    .child(row)
                    .into_element()
            }
            Self::Weight(w) => {
                let day = w.day;
                view()
                    .px(px(space::GUTTER))
                    .pt_2()
                    .child(weight_row(*w, move || {
                        crate::pages::home::health_sheets().body.set(Some(day))
                    }))
                    .into_element()
            }
            Self::Garmin {
                day,
                summary,
                after_weight,
            } => {
                let day = *day;
                view()
                    .px(px(space::GUTTER))
                    .pt(if *after_weight { px(0.0) } else { px(8.0) })
                    .child((*after_weight).then(|| divider(text_inset(ICON_COLUMN))))
                    .child(garmin_row(summary.clone(), move || {
                        crate::pages::home::health_sheets().garmin.set(Some(day));
                    }))
                    .into_element()
            }
        }
    }
}

pub(super) fn project(days: &[DayRecords], filter: Filter, focus: Option<Day>) -> Vec<Row> {
    let mut rows = Vec::new();
    if let Some(day) = days
        .iter()
        .find(|d| Some(d.day) == focus && d.matches(filter))
    {
        append_day(&mut rows, day, filter);
    }
    rows
}

fn append_day(rows: &mut Vec<Row>, day: &DayRecords, filter: Filter) {
    rows.push(Row::Header(day.header(filter)));
    if filter == Filter::All {
        if let Some(weight) = day.weight {
            rows.push(Row::Weight(weight));
        }
        if let Some(summary) = &day.garmin {
            rows.push(Row::Garmin {
                day: day.day,
                summary: summary.clone(),
                after_weight: day.weight.is_some(),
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

pub(super) fn list(timeline: Memo<Vec<Row>>) -> impl IntoElement {
    virtual_list(
        move || timeline.with(Vec::len),
        move |at| {
            let cell = computed(move || timeline.with(|rows| rows.get(at.index()).cloned()));
            dynamic(move || cell.with(|row| row.as_ref().map(|row| untracked(|| row.render()))))
        },
    )
    .key("records-timeline")
    .test_id("records-timeline")
    .keys(move || timeline.with(|rows| rows.iter().map(Row::key).collect::<Vec<_>>()))
    .estimated_item_size(px(80.0))
    .viewport(nsh_core::ListViewport::Parent)
}
