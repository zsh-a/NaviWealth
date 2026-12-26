//! The native Records date chooser. The mounted request carries the initiating
//! scope and grant. Browsing only reads local marks. A selection updates the
//! timeline, changes the focused day, or leaves the day for the full timeline.

use std::rc::Rc;

use navi_extensions::{Permission, RecordCalendar, RecordFocus, Scope};
use nsh_core::prelude::*;

use crate::{
    extension_host as extensions,
    i18n::{catalog::copy, s},
    infrastructure::clock,
    shell::nav,
    ui::{
        date_picker::{Limits, Picker, sheet},
        sheet::retained_after_close,
        toast::show_toast,
    },
};
use navi_health::meal::Day;

#[derive(Clone)]
struct Request {
    day: Day,
    earliest: Day,
    latest: Day,
    calendar: RecordCalendar,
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

#[derive(Clone, Copy, PartialEq)]
enum Choice {
    Date(Day),
    AllDays,
    Year(i16),
}

#[derive(Clone, Copy)]
struct Host {
    open: Signal<bool>,
    request: Signal<Option<Request>>,
    selected: Signal<Option<Choice>>,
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

pub(crate) fn clear_dates() {
    use extensions::registry::providers::{ProviderKey, available};

    if let Some(id) = available(ProviderKey::Records) {
        select_anchor(&id, None);
    }
}

fn select_anchor(extension: &str, target: Option<(Day, RecordFocus)>) {
    let (day, filter) = target
        .map(|(day, filter)| (day.to_string(), filter))
        .unzip();
    global::<Anchor>().update(|state| {
        state.revision += 1;
        state.value = Some(serde_json::json!({
            "revision":state.revision,"extension":extension,"day":day,"filter":filter,
        }));
    });
}

pub(crate) fn is_open() -> bool {
    mounted().is_some_and(|host| host.request.with(Option::is_some))
}

pub(crate) fn open(
    extension: &str,
    origin: &Scope,
    calendar: &RecordCalendar,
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
        || calendar
            .filter
            .kinds()
            .iter()
            .any(|kind| !spec.kinds.contains(kind))
    {
        return Err("Record dates unavailable".into());
    }
    let window = origin
        .read_window(clock::today().0, spec.days)
        .ok_or("Date outside granted record window")?;
    let (earliest, latest) = match &calendar.within {
        Some(span) => (span.from.parse::<Day>()?, span.to.parse::<Day>()?),
        None => (Day(*window.start()), Day(*window.end())),
    };
    let day = &calendar.day;
    let parsed: Day = day.parse().map_err(|_| "Invalid records date")?;
    if parsed.to_string() != *day
        || parsed < earliest
        || parsed > latest
        || !window.contains(&earliest.0)
        || !window.contains(&latest.0)
    {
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
            calendar: calendar.clone(),
            origin: origin.clone(),
            extension: extension.into(),
            timeline,
            active: Rc::new(active),
        }));
        host.open.set(true);
    });
    Ok(())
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
            let focused = request.timeline && matches!(request.origin, Scope::Feature { .. });
            let (earliest, latest) = (request.earliest, request.latest);
            let marks = extensions::calendar_marks(
                request.extension,
                request.origin.clone(),
                request.calendar,
                request.active,
            );
            sheet(
                host.open,
                || s().go_to_day.into(),
                state,
                Limits {
                    earliest: Some(earliest),
                    latest: Some(latest),
                    no_future: true,
                    quick: true,
                    immediate: true,
                    year_activity: (request.timeline
                        && matches!(request.origin, Scope::Tab { .. }))
                    .then(|| {
                        Rc::new(move |year| {
                            host.selected.set(Some(Choice::Year(year)));
                            host.open.set(false);
                        }) as Rc<dyn Fn(i16)>
                    }),
                    all_days: focused.then(|| {
                        Rc::new(move || {
                            host.selected.set(Some(Choice::AllDays));
                            host.open.set(false);
                        }) as Rc<dyn Fn()>
                    }),
                    ..Default::default()
                },
                Some(marks),
                move |day| host.selected.set(Some(Choice::Date(day))),
            )
            .into_element()
        },
        move || {
            let request = host.request.get_untracked();
            let selected = host.selected.get_untracked();
            // The origin stays leased until the actual native Close event.
            batch(|| {
                if let (Some(request), Some(choice)) = (request, selected) {
                    let allowed = (request.active)()
                        && match choice {
                            Choice::AllDays | Choice::Year(_) => true,
                            Choice::Date(day) => {
                                day >= request.earliest
                                    && day <= request.latest
                                    && day <= clock::today()
                            }
                        };
                    if !allowed {
                        show_toast(
                            copy("Records date is no longer available", "记录日期已不可用"),
                            None,
                        );
                    } else {
                        match choice {
                            Choice::AllDays => nav::all_records(),
                            Choice::Year(year) => global::<Anchor>().update(|state| {
                                state.revision += 1;
                                state.value = Some(serde_json::json!({
                                    "revision": state.revision,
                                    "extension": request.extension,
                                    "day": null,
                                    "year": year,
                                }));
                            }),
                            Choice::Date(day)
                                if request.timeline
                                    && matches!(request.origin, Scope::Feature { .. }) =>
                            {
                                extensions::bridge::native_pages::feature_input(
                                    &request.extension,
                                    &request.origin,
                                    serde_json::json!({"day":day.to_string()}),
                                );
                            }
                            Choice::Date(day) if request.timeline => select_anchor(
                                &request.extension,
                                Some((day, request.calendar.filter)),
                            ),
                            Choice::Date(day) => {
                                if matches!(&request.origin, Scope::Feature { route, .. } if route == "record-day")
                                {
                                    nav::pop();
                                }
                                nav::open_records_day(day, request.calendar.filter);
                            }
                        }
                    }
                }
                host.selected.set(None);
                host.request.set(None);
            });
        },
    )
}
