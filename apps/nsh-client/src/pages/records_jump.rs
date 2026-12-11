//! The native Records date chooser. The mounted request carries the initiating
//! scope and grant; browsing dates uses local marks, and pressing an enabled
//! day alone navigates to the selected provider's exact-day entry.

use std::{collections::BTreeSet, rc::Rc};

use navi_extensions::{Permission, RecordFocus, RecordType, Scope};
use nsh_core::prelude::*;

use crate::{
    data::{clock, extensions, finance, meals, wearable, weights},
    domain::meal::Day,
    i18n::{catalog::copy, s},
    nav::{self, RecordsFocus},
    ui::{
        date_picker::{Limits, Picker, sheet},
        sheet::retained_after_close,
        toast::show_toast,
    },
};

#[derive(Clone)]
struct Request {
    day: Day,
    earliest: Day,
    latest: Day,
    filter: RecordFocus,
    origin: Scope,
    extension: String,
    timeline: bool,
    active: Rc<dyn Fn() -> bool>,
}

impl PartialEq for Request {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.active, &other.active)
    }
}

#[derive(Clone, Copy)]
struct Host {
    open: Signal<bool>,
    request: Signal<Option<Request>>,
    selected: Signal<Option<Day>>,
}

#[derive(Clone, Default)]
struct Mounted(Option<Host>);

fn mounted() -> Option<Host> {
    global::<Mounted>().get_untracked().0
}

#[derive(Clone, Default, PartialEq)]
struct Anchor {
    revision: u64,
    value: Option<serde_json::Value>,
}

pub(crate) fn anchor() -> Option<serde_json::Value> {
    global::<Anchor>().with(|state| state.value.clone())
}

fn select_anchor(extension: &str, day: Day, filter: RecordFocus) {
    global::<Anchor>().update(|state| {
        state.revision += 1;
        state.value = Some(serde_json::json!({
            "revision":state.revision,"extension":extension,"day":day.to_string(),"filter":filter,
        }));
    });
}

pub(crate) fn is_open() -> bool {
    mounted().is_some_and(|host| host.request.with(Option::is_some))
}

pub(crate) fn open(
    extension: &str,
    origin: &Scope,
    day: &str,
    filter: RecordFocus,
    timeline: bool,
    active: impl Fn() -> bool + 'static,
) -> Result<(), String> {
    let owner = extensions::get(extension).ok_or("Records extension unavailable")?;
    let spec = owner
        .manifest()
        .inputs
        .records
        .as_ref()
        .ok_or("Record dates unavailable")?;
    if !owner.enabled
        || !owner.granted.contains(&Permission::ReadRecords)
        || !spec.day_index
        || filter.kinds().iter().any(|kind| !spec.kinds.contains(kind))
    {
        return Err("Record dates unavailable".into());
    }
    let today = clock::today();
    let mut earliest = today.plus_days(1 - i32::from(spec.days));
    let mut latest = today;
    if let Scope::Review { from, to } = origin {
        earliest = earliest.max(from.parse().map_err(|_| "Invalid review date")?);
        latest = latest.min(to.parse().map_err(|_| "Invalid review date")?);
    }
    let parsed: Day = day.parse().map_err(|_| "Invalid records date")?;
    if parsed.to_string() != day || parsed < earliest || parsed > latest {
        return Err("Date outside granted record window".into());
    }
    let host = mounted().ok_or("Record date host unavailable")?;
    if host.request.with_untracked(Option::is_some) || !active() {
        return Err("Record date chooser is unavailable".into());
    }
    batch(|| {
        host.selected.set(None);
        host.request.set(Some(Request {
            day: parsed,
            earliest,
            latest,
            filter,
            origin: origin.clone(),
            extension: extension.into(),
            timeline,
            active: Rc::new(active),
        }));
        host.open.set(true);
    });
    Ok(())
}

fn native_focus(focus: RecordFocus) -> RecordsFocus {
    match focus {
        RecordFocus::All => RecordsFocus::All,
        RecordFocus::Transaction => RecordsFocus::Transactions,
        RecordFocus::Meal => RecordsFocus::Meal,
        RecordFocus::Body => RecordsFocus::Body,
        RecordFocus::Weight => RecordsFocus::Weight,
        RecordFocus::Garmin => RecordsFocus::Garmin,
        RecordFocus::Event => RecordsFocus::Event,
    }
}

pub(crate) fn host() -> impl IntoElement {
    let host = Host {
        open: signal(false),
        request: signal(None),
        selected: signal(None),
    };
    global::<Mounted>().set(Mounted(Some(host)));
    retained_after_close(
        move || host.open.get().then(|| host.request.get()).flatten(),
        move |request| {
            let state = Picker::new(Some(request.day), request.day);
            let kinds = request.filter.kinds();
            let earliest = request.earliest;
            let latest = request.latest;
            let marks = computed(move || {
                let month = state.month.get();
                let last = Day(month.0.last_of_month()).min(latest);
                let first = month.max(earliest);
                let mut marked = BTreeSet::new();
                if kinds.contains(&RecordType::Transaction) {
                    marked.extend(
                        finance::transactions_snapshot()
                            .iter()
                            .map(|txn| Day(txn.at.date()))
                            .filter(|day| *day >= first && *day <= last),
                    );
                }
                if kinds.contains(&RecordType::Event) {
                    marked.extend(extensions::event_days(first, last));
                }
                if kinds.contains(&RecordType::Meal) {
                    marked.extend(meals::record_days(first, last));
                }
                if kinds.contains(&RecordType::Weight) {
                    marked.extend(
                        weights::window(last, last.days_since(first) + 1)
                            .into_iter()
                            .map(|weight| weight.day),
                    );
                }
                if kinds.contains(&RecordType::Garmin) {
                    marked.extend(
                        wearable::between(first, last)
                            .into_iter()
                            .filter(|(_, summary)| !summary.is_empty())
                            .map(|(day, _)| day),
                    );
                }
                marked
            });
            sheet(
                host.open,
                || s().go_to_day.into(),
                state,
                Limits {
                    earliest: Some(earliest),
                    latest: Some(latest),
                    no_future: true,
                    quick: true,
                    year_nav: true,
                    immediate: true,
                    ..Default::default()
                },
                Some(marks),
                move |day| host.selected.set(Some(day)),
            )
            .into_element()
        },
        move || {
            let request = host.request.get_untracked();
            let selected = host.selected.get_untracked();
            // The origin stays leased until the actual native Close event.
            batch(|| {
                if let (Some(request), Some(day)) = (request, selected) {
                    if !(request.active)()
                        || day < request.earliest
                        || day > request.latest
                        || day > clock::today()
                    {
                        show_toast(
                            copy("Records date is no longer available", "记录日期已不可用"),
                            None,
                        );
                    } else if request.timeline {
                        select_anchor(&request.extension, day, request.filter);
                    } else {
                        if matches!(&request.origin, Scope::Feature { route, .. } if route == "record-day")
                        {
                            nav::pop();
                        }
                        nav::open_records_day(day, native_focus(request.filter));
                    }
                }
                host.selected.set(None);
                host.request.set(None);
            });
        },
    )
}
