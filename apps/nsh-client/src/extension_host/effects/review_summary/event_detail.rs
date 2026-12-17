//! Owner-visible event kinds, exact historical rows and period associations.
//! No source extension receives another package's rows; the owner's explicit
//! Review grant is the only capability and every query uses the host snapshot.
use super::{Periods, ReviewSnapshot, count, selection_period, span};
use crate::{extension_host::storage::events, i18n::s, infrastructure::clock};
use jiff::{Timestamp, tz::TimeZone};
use navi_extensions::{
    Manifest, Page, PageRequest, ReviewEvent, ReviewEventDetail, ReviewEventDetailValue,
    ReviewEventKindRow, ReviewEventQuery, ReviewEventRecord, ReviewEventRef, ReviewEvents,
    ReviewSelection, ReviewSleepAssociation,
};
use navi_health::{meal::Day, recognition::Lang, review::Period};

#[derive(Clone, PartialEq)]
pub(super) struct EventSnapshot {
    source: events::ReviewSnapshot,
    /// Only the record-detail grant needs local timestamp conversion.
    zone: Option<TimeZone>,
    associations: bool,
}
impl EventSnapshot {
    pub(super) fn current(details: bool, associations: bool) -> Self {
        Self {
            source: events::review_snapshot(),
            zone: details.then(clock::zone),
            associations,
        }
    }

    /// The summary's 24-row projection and paged kinds use exactly this
    /// relevance/ranking policy. Native archive/pin semantics stay intact.
    fn kinds(
        &self,
        selection: ReviewSelection,
        periods: &Periods,
        lang: Lang,
    ) -> Vec<ReviewEventKindRow> {
        let (from, to) = periods.current;
        let (previous_from, previous_to) = periods.previous_full;
        let mut stats: Vec<_> = self
            .source
            .stats(
                from,
                to,
                previous_from,
                previous_to,
                selection_period(selection) == Period::Week,
            )
            .into_iter()
            .filter(|stat| {
                (stat.mounted.kind.pinned && !stat.mounted.archived)
                    || stat.current != 0
                    || stat.previous != 0
            })
            .collect();
        stats.sort_by(|a, b| a.mounted.extension_id.cmp(&b.mounted.extension_id));
        stats
            .into_iter()
            .map(|stat| {
                let unit = stat.unit_label_for(lang);
                ReviewEventKindRow {
                    event: ReviewEvent {
                        owner: stat.mounted.extension_id,
                        owner_name: stat.mounted.extension_name,
                        name: stat.mounted.kind.name,
                        kind: stat.mounted.kind.id,
                        unit,
                        current: stat.current.to_string(),
                        previous: stat.previous.to_string(),
                        daily: stat
                            .daily
                            .into_iter()
                            .flatten()
                            .map(|value| value.to_string())
                            .collect(),
                    },
                    value: stat.mounted.kind.value,
                    pinned: stat.mounted.kind.pinned,
                    archived: stat.mounted.archived,
                }
            })
            .collect()
    }

    pub(super) fn summary(
        &self,
        selection: ReviewSelection,
        periods: &Periods,
        lang: Lang,
    ) -> ReviewEvents {
        let kinds = self.kinds(selection, periods, lang);
        ReviewEvents {
            total: count(kinds.len()),
            items: kinds.into_iter().take(24).map(|kind| kind.event).collect(),
        }
    }

    fn kind(&self, event: &ReviewEventRef) -> Result<&events::MountedKind, String> {
        self.source
            .kind(&event.owner, &event.kind)
            .ok_or_else(|| "review event kind is no longer visible".into())
    }
}

fn page<T>(rows: Vec<T>, request: &PageRequest) -> Result<Page<T>, String> {
    request.check()?;
    let total = u32::try_from(rows.len()).map_err(|_| "too many Review event rows")?;
    Ok(Page {
        offset: request.offset,
        limit: request.limit,
        total,
        items: rows
            .into_iter()
            .skip(request.offset as usize)
            .take(usize::from(request.limit))
            .collect(),
    })
}

fn local_time(event: &events::EventRecord, zone: &TimeZone) -> Result<String, String> {
    let timestamp =
        Timestamp::from_millisecond(event.at_ms).map_err(|_| "invalid retained event time")?;
    let time = timestamp.to_zoned_datetime(zone.clone()).time();
    Ok(format!(
        "{:02}:{:02}:{:02}",
        time.hour(),
        time.minute(),
        time.second()
    ))
}

impl ReviewSnapshot {
    pub(in crate::extension_host::effects) fn event_detail(
        &self,
        selection: ReviewSelection,
        detail: &ReviewEventQuery,
    ) -> Result<ReviewEventDetail, String> {
        let events = self.events.as_ref().ok_or("review events not available")?;
        let periods = Periods::new(selection, self.today, self.week_start);
        let (from, to) = periods.current;
        let value = match detail {
            ReviewEventQuery::Kinds { page: requested } => {
                if events.zone.is_none() {
                    return Err("review event details are not declared".into());
                }
                ReviewEventDetailValue::Kinds {
                    page: page(events.kinds(selection, &periods, self.lang), requested)?,
                }
            }
            ReviewEventQuery::Records {
                event,
                day,
                page: requested,
            } => {
                let zone = events
                    .zone
                    .as_ref()
                    .ok_or("review event details are not declared")?;
                let kind = events.kind(event)?;
                let (first, last) = match day {
                    Some(raw) => {
                        let day = raw.parse::<Day>().map_err(|_| "invalid review event day")?;
                        if day.to_string() != *raw || !(from..=to).contains(&day) {
                            return Err("review event day outside selected period".into());
                        }
                        (day, day)
                    }
                    None => (from, to),
                };
                // Only project page items. Preserve original event owner/name
                // from the confirmed record, not today's renamed kind.
                let records = page(
                    events
                        .source
                        .records_in(&event.owner, &event.kind, first, last),
                    requested,
                )?;
                let items = records
                    .items
                    .into_iter()
                    .map(|record| {
                        Ok(ReviewEventRecord {
                            id: record.id.clone(),
                            day: record.day.to_string(),
                            time: local_time(record, zone)?,
                            owner_name: record.extension_name.clone(),
                            name: record.name.clone(),
                            value: record.value,
                        })
                    })
                    .collect::<Result<_, String>>()?;
                ReviewEventDetailValue::Records {
                    event: event.clone(),
                    day: day.clone(),
                    owner_name: kind.extension_name.clone(),
                    name: kind.kind.name.clone(),
                    value: kind.kind.value.clone(),
                    page: Page {
                        offset: records.offset,
                        limit: records.limit,
                        total: records.total,
                        items,
                    },
                }
            }
            ReviewEventQuery::SleepAssociation { event } => {
                if !events.associations {
                    return Err("review event associations are not declared".into());
                }
                let health = self.health.as_ref().ok_or("review health not available")?;
                let kind = events.kind(event)?;
                let logged = events
                    .source
                    .records_in(&event.owner, &event.kind, from, to)
                    .into_iter()
                    .map(|record| record.day)
                    .collect();
                let sleep = health
                    .garmin
                    .iter()
                    .filter(|(day, _)| (from..=to).contains(day))
                    .filter_map(|(day, reading)| {
                        reading.sleep_seconds.map(|seconds| (*day, seconds))
                    });
                let groups = events::compare_logged_sleep(&logged, sleep);
                let logged_days = count(groups.logged_days);
                let other_days = count(groups.other_days);
                let observation = match groups.means {
                    Some((logged_minutes, other_minutes)) => ReviewSleepAssociation::Complete {
                        logged_days,
                        other_days,
                        logged_minutes,
                        other_minutes,
                    },
                    None => ReviewSleepAssociation::Insufficient {
                        logged_days,
                        other_days,
                    },
                };
                ReviewEventDetailValue::SleepAssociation {
                    event: event.clone(),
                    owner_name: kind.extension_name.clone(),
                    name: kind.kind.name.clone(),
                    observation,
                }
            }
        };
        Ok(ReviewEventDetail {
            selection,
            current: span(from, to),
            previous: span(periods.previous.0, periods.previous.1),
            previous_full: span(periods.previous_full.0, periods.previous_full.1),
            detail: value,
        })
    }
}

pub(in crate::extension_host::effects) fn event_target(
    manifest: &Manifest,
    selection: ReviewSelection,
    event: &ReviewEventRef,
    id: &str,
    day: &str,
) -> Result<events::EventRecord, String> {
    let spec = manifest
        .inputs
        .review
        .as_ref()
        .ok_or("review event details are not declared")?;
    spec.check_selection(&selection)?;
    spec.check_event_details()?;
    let parsed = day.parse::<Day>().map_err(|_| "invalid review event day")?;
    let periods = Periods::new(selection, clock::today(), s().week_start());
    if parsed.to_string() != day || !(periods.current.0..=periods.current.1).contains(&parsed) {
        return Err("review event day outside selected period".into());
    }
    let record = events::selected_event(&event.owner, id)
        .filter(|record| record.kind_id == event.kind && record.day == parsed)
        .ok_or("review event record no longer available")?;
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        extension_host as extensions,
        extension_host::{Extension, Registry},
    };
    use navi_extensions::{
        EventValue, Package, Permission, RecordKind, ReviewCurrency, ReviewPeriod, StoredEvent,
        ValueSpec,
    };
    use nsh_core::prelude::*;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;
    use serde_json::json;
    use std::rc::Rc;

    fn reader(details: bool, associations: bool) -> Manifest {
        Manifest::parse(&json!({
            "id":"event-review","name":"Event review","version":"1.0.0","api":"4","slots":["extension-page"],
            "permissions":["read-review"],
            "inputs":{"review":{"max_back":12,"sections":["events","health"],"event_details":details,"event_associations":associations}}
        }).to_string()).unwrap()
    }

    fn provider(id: &str, kind_variants: bool) -> Extension {
        let kinds = (0..12)
            .map(|index| {
                let value = if kind_variants {
                    match index {
                        1 => ValueSpec::Quantity {
                            unit: "cups".into(),
                            step: 2,
                        },
                        2 => ValueSpec::Scale,
                        3 => ValueSpec::Duration { step_minutes: 15 },
                        _ => ValueSpec::Occurrence,
                    }
                } else {
                    ValueSpec::Occurrence
                };
                RecordKind {
                    id: format!("kind-{index:02}"),
                    name: format!("Kind {index}"),
                    value,
                    pinned: id != "provider-c" || index != 11,
                }
            })
            .collect::<Vec<_>>();
        let package = Package::from_source_json(
            &serde_json::to_vec(&json!({"manifest":{
            "id":id,"name":format!("{id} current"),"version":"1.0.0","api":"4","slots":["today-cards"],
            "permissions":["write-events"],"record_kinds":kinds,"owner_defined_kinds":true
        },"script":"export function Contribution() {}"}))
            .unwrap(),
        )
        .unwrap();
        Extension {
            package: Rc::new(package),
            enabled: true,

            granted: vec![Permission::WriteEvents],
        }
    }

    fn store_event(
        id: u32,
        kind: &events::MountedKind,
        day: Day,
        hour: i8,
        value: EventValue,
    ) -> StoredEvent {
        let stored = StoredEvent {
            id: format!("{id:032x}"),
            extension_id: kind.extension_id.clone(),
            extension_name: "Original owner label".into(),
            kind: kind.kind.clone(),
            day: day.to_string(),
            value,
            at_ms: day
                .0
                .at(hour, 12, 34, 0)
                .to_zoned_datetime(clock::zone())
                .unwrap()
                .timestamp()
                .as_millisecond(),
        };
        stored.check().unwrap();
        let body = serde_json::to_string(&stored).unwrap();
        crate::infrastructure::database::with(|connection| {
            connection.execute(
                "INSERT INTO ext_events(id,ext,body) VALUES(?1,?2,?3)",
                rusqlite::params![stored.id, stored.extension_id, body],
            )
        })
        .unwrap()
        .unwrap();
        stored
    }

    fn reference(kind: &events::MountedKind) -> ReviewEventRef {
        ReviewEventRef {
            owner: kind.extension_id.clone(),
            kind: kind.kind.id.clone(),
        }
    }

    #[component]
    fn Probe() -> impl IntoElement {
        crate::infrastructure::database::open().unwrap();
        extensions::registry().set(Registry(vec![
            provider("provider-a", true),
            provider("provider-b", false),
            provider("provider-c", false),
        ]));
        let advanced = reader(true, true);
        let details_only = reader(true, false);
        let summary_only = reader(false, false);
        let selection = ReviewSelection {
            period: ReviewPeriod::Month,
            back: 1,
            currency: ReviewCurrency::Cny,
        };
        let periods = Periods::new(selection, clock::today(), s().week_start());
        let (from, to) = periods.current;
        let a = events::managed_kinds("provider-a");
        let b = events::managed_kinds("provider-b");
        let occurrence = reference(&a[0]);
        let quantity = reference(&a[1]);
        let scale = reference(&a[2]);
        let duration = reference(&a[3]);
        // Repeat the event twice on the first date. Sleep association counts
        // days rather than events, and another provider does not count as a
        // log of this exact event kind.
        store_event(1, &a[0], from, 8, EventValue::Occurrence);
        store_event(2, &a[0], from, 9, EventValue::Occurrence);
        store_event(3, &a[0], from.plus_days(1), 8, EventValue::Occurrence);
        store_event(4, &a[1], from.plus_days(2), 8, EventValue::Quantity(4));
        store_event(5, &a[2], from.plus_days(2), 8, EventValue::Scale(3));
        store_event(6, &a[3], from.plus_days(2), 8, EventValue::Duration(30));
        store_event(7, &b[0], from.plus_days(2), 8, EventValue::Occurrence);
        store_event(8, &a[0], periods.previous_full.0, 8, EventValue::Occurrence);
        store_event(9, &a[0], to.plus_days(1), 8, EventValue::Occurrence);

        events::add_owner_kind(
            "provider-a",
            "Old custom name".into(),
            ValueSpec::Occurrence,
            true,
        )
        .unwrap();
        let custom = events::managed_kinds("provider-a")
            .into_iter()
            .find(|kind| kind.custom)
            .unwrap();
        let archived = store_event(10, &custom, from.plus_days(3), 10, EventValue::Occurrence);
        let custom_ref = reference(&custom);
        events::update_owner_kind(&custom, "Renamed archived".into(), true, true).unwrap();
        events::add_owner_kind(
            "provider-a",
            "Empty custom".into(),
            ValueSpec::Occurrence,
            true,
        )
        .unwrap();
        let empty = events::managed_kinds("provider-a")
            .into_iter()
            .find(|kind| kind.kind.name == "Empty custom")
            .unwrap();
        events::update_owner_kind(&empty, "Archived empty".into(), false, true).unwrap();
        events::load().unwrap();

        let association = ReviewEventQuery::SleepAssociation {
            event: occurrence.clone(),
        };
        let capture = |manifest: &Manifest, detail| {
            futures::executor::block_on(super::super::snapshot_for(
                manifest,
                &navi_extensions::Query::ReviewEventDetail { selection, detail },
            ))
            .unwrap()
        };
        let mut snapshot = capture(&advanced, association.clone());
        snapshot.health.as_mut().unwrap().garmin = vec![
            (
                from,
                navi_health::wearable::WearableDay {
                    sleep_seconds: Some(21_600),
                    ..Default::default()
                },
            ),
            (
                from.plus_days(1),
                navi_health::wearable::WearableDay {
                    sleep_seconds: Some(25_200),
                    ..Default::default()
                },
            ),
            (
                from.plus_days(2),
                navi_health::wearable::WearableDay {
                    sleep_seconds: Some(28_800),
                    ..Default::default()
                },
            ),
            (
                from.plus_days(3),
                navi_health::wearable::WearableDay {
                    sleep_seconds: Some(32_400),
                    ..Default::default()
                },
            ),
            (
                from.plus_days(4),
                navi_health::wearable::WearableDay {
                    sleep_seconds: Some(0),
                    ..Default::default()
                },
            ),
            (
                to.plus_days(1),
                navi_health::wearable::WearableDay {
                    sleep_seconds: Some(36_000),
                    ..Default::default()
                },
            ),
        ];
        let summary = snapshot.summary(selection).events.unwrap();
        let kinds = |offset| {
            let detail = snapshot
                .event_detail(
                    selection,
                    &ReviewEventQuery::Kinds {
                        page: PageRequest { offset, limit: 16 },
                    },
                )
                .unwrap();
            detail
                .check(&advanced, &clock::today().to_string())
                .unwrap();
            let ReviewEventDetailValue::Kinds { page } = detail.detail else {
                panic!("wrong detail")
            };
            page
        };
        let mut all = Vec::new();
        for offset in [0, 16, 32] {
            let page = kinds(offset);
            assert_eq!(page.total, 36);
            all.extend(page.items);
        }
        assert_eq!(all.len(), 36);
        assert_eq!(summary.total, 36);
        assert_eq!(
            summary.items,
            all.iter()
                .take(24)
                .map(|row| row.event.clone())
                .collect::<Vec<_>>()
        );
        assert!(kinds(48).items.is_empty());
        let row = |event: &ReviewEventRef| {
            all.iter()
                .find(|row| row.event.owner == event.owner && row.event.kind == event.kind)
                .unwrap()
        };
        assert_eq!(row(&occurrence).event.daily[0], "2");
        assert_eq!(row(&occurrence).event.current, "3");
        assert_eq!(row(&occurrence).event.previous, "1");
        assert_eq!(row(&quantity).event.current, "4");
        assert_eq!(row(&scale).event.current, "1");
        assert_eq!(row(&duration).event.current, "30");
        assert!(row(&custom_ref).archived && !row(&custom_ref).pinned);
        assert_eq!(row(&custom_ref).event.name, "Renamed archived");
        assert!(!all.iter().any(|row| row.event.name == "Archived empty"));

        let records = |event: ReviewEventRef, day: Option<String>, offset| {
            let result = snapshot
                .event_detail(
                    selection,
                    &ReviewEventQuery::Records {
                        event,
                        day,
                        page: PageRequest { offset, limit: 2 },
                    },
                )
                .unwrap();
            result
                .check(&advanced, &clock::today().to_string())
                .unwrap();
            result.detail
        };
        let ReviewEventDetailValue::Records { page, .. } = records(occurrence.clone(), None, 0)
        else {
            panic!("wrong records")
        };
        assert_eq!(page.total, 3);
        assert_eq!(page.items[0].id, format!("{:032x}", 3));
        assert_eq!(page.items[1].id, format!("{:032x}", 2));
        assert_eq!(page.items[1].time, "09:12:34");
        let ReviewEventDetailValue::Records { page, .. } =
            records(occurrence.clone(), Some(from.to_string()), 0)
        else {
            panic!("wrong records")
        };
        assert_eq!(page.total, 2);
        for (event, value) in [
            (quantity.clone(), EventValue::Quantity(4)),
            (scale.clone(), EventValue::Scale(3)),
            (duration.clone(), EventValue::Duration(30)),
        ] {
            let ReviewEventDetailValue::Records { page, .. } = records(event, None, 0) else {
                panic!("wrong records")
            };
            assert_eq!(page.items[0].value, value);
        }
        let ReviewEventDetailValue::Records {
            owner_name,
            name,
            page,
            ..
        } = records(custom_ref.clone(), None, 0)
        else {
            panic!("wrong records")
        };
        assert_eq!(owner_name, "provider-a current");
        assert_eq!(name, "Renamed archived");
        assert_eq!(page.items[0].owner_name, "Original owner label");
        assert_eq!(page.items[0].name, "Old custom name");
        assert_eq!(page.items[0].time, "10:12:34");

        let observed = snapshot.event_detail(selection, &association).unwrap();
        observed
            .check(&advanced, &clock::today().to_string())
            .unwrap();
        assert!(matches!(
            observed.detail,
            ReviewEventDetailValue::SleepAssociation {
                observation: ReviewSleepAssociation::Complete {
                    logged_days: 2,
                    other_days: 2,
                    logged_minutes: 390,
                    other_minutes: 510
                },
                ..
            }
        ));
        // The result carries only group counts and means. There is no raw
        // sleep series or event receipt in its wire projection.
        let observed_fields = serde_json::to_value(&observed).unwrap();
        assert_eq!(
            observed_fields["detail"]["observation"],
            json!({"status":"complete","logged_days":2,"other_days":2,"logged_minutes":390,"other_minutes":510})
        );
        assert!(
            capture(&details_only, association.clone())
                .event_detail(selection, &association)
                .is_err()
        );
        assert!(
            capture(
                &summary_only,
                ReviewEventQuery::Kinds {
                    page: PageRequest {
                        offset: 0,
                        limit: 16
                    }
                }
            )
            .event_detail(
                selection,
                &ReviewEventQuery::Kinds {
                    page: PageRequest {
                        offset: 0,
                        limit: 16
                    }
                }
            )
            .is_err()
        );
        let detail = ReviewEventQuery::SleepAssociation { event: quantity };
        let insufficient = snapshot.event_detail(selection, &detail).unwrap();
        assert!(matches!(
            insufficient.detail,
            ReviewEventDetailValue::SleepAssociation {
                observation: ReviewSleepAssociation::Insufficient {
                    logged_days: 1,
                    other_days: 3
                },
                ..
            }
        ));

        assert_eq!(
            event_target(
                &advanced,
                selection,
                &custom_ref,
                &archived.id,
                &archived.day
            )
            .unwrap()
            .name,
            "Old custom name"
        );
        assert!(
            event_target(
                &summary_only,
                selection,
                &custom_ref,
                &archived.id,
                &archived.day
            )
            .is_err()
        );
        assert!(
            event_target(
                &advanced,
                selection,
                &occurrence,
                &archived.id,
                &archived.day
            )
            .is_err()
        );
        assert!(
            event_target(
                &advanced,
                selection,
                &custom_ref,
                &archived.id,
                &from.to_string()
            )
            .is_err()
        );
        assert!(
            event_target(
                &advanced,
                selection,
                &custom_ref,
                &archived.id,
                &to.plus_days(1).to_string()
            )
            .is_err()
        );
        let before = capture(&advanced, association.clone());
        extensions::registry().update(|registry| {
            registry
                .0
                .iter_mut()
                .find(|extension| extension.manifest().id == "provider-a")
                .unwrap()
                .enabled = false
        });
        let after = capture(&advanced, association.clone());
        assert!(before != after);
        assert!(
            event_target(
                &advanced,
                selection,
                &custom_ref,
                &archived.id,
                &archived.day
            )
            .is_err()
        );
        assert!(after.event_detail(selection, &association).is_err());

        // Active calendar weeks report just the elapsed dates; future dates
        // are absent rather than fabricated zero counts.
        let current_selection = ReviewSelection {
            period: ReviewPeriod::Week,
            back: 0,
            currency: ReviewCurrency::Cny,
        };
        let current = after.summary(current_selection).events.unwrap();
        let elapsed = Periods::new(current_selection, clock::today(), s().week_start())
            .days
            .len();
        assert_eq!(current.items[0].daily.len(), elapsed);
        text("Review event projections and exact targets checked")
    }

    #[test]
    fn review_event_details_page_all_visible_kinds_keep_provenance_and_compare_sleep() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
        app.wait_for("Review event projections and exact targets checked")
            .unwrap();
    }
}
