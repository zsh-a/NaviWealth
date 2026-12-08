//! Owner-confirmed records of declarative extension kinds; the SQL store is
//! namespaced by extension. The runtime is never given a write handle.

use super::{EPOCH, Extension, activity_changed, append_audit, installed, with_db};
use crate::{data::clock, domain::meal::Day};
use navi_extensions::{
    EventValue, Fact, FactUnit, OwnerKind, Permission, RecordKind, StoredEvent, ValueSpec,
};
use nsh_core::prelude::*;
use rusqlite::params;
use std::{cell::RefCell, collections::HashMap, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventRecord {
    pub id: String,
    pub extension_id: String,
    pub extension_name: String,
    pub kind_id: String,
    pub name: String,
    pub day: Day,
    pub at_ms: i64,
    pub value: EventValue,
    kind: RecordKind,
    epoch: u64,
    namespace_generation: u64,
}

impl EventRecord {
    fn from_stored(event: StoredEvent) -> Result<Self, String> {
        event.check()?;
        let day = event.day.parse::<Day>().map_err(|_| "invalid event day")?;
        let namespace_generation = namespace_generation(&event.extension_id);
        Ok(Self {
            id: event.id,
            extension_id: event.extension_id,
            extension_name: event.extension_name,
            kind_id: event.kind.id.clone(),
            name: event.kind.name.clone(),
            day,
            at_ms: event.at_ms,
            value: event.value,
            kind: event.kind,
            epoch: EPOCH.with(std::cell::Cell::get),
            namespace_generation,
        })
    }
    fn stored(&self) -> StoredEvent {
        StoredEvent {
            id: self.id.clone(),
            extension_id: self.extension_id.clone(),
            extension_name: self.extension_name.clone(),
            kind: self.kind.clone(),
            day: self.day.to_string(),
            at_ms: self.at_ms,
            value: self.value,
        }
    }
    /// The immutable kind stored with this event, not today's renamed or
    /// repinned definition. Value semantics remain the same across updates.
    pub(crate) fn recorded_kind(&self) -> &RecordKind {
        &self.kind
    }
    pub fn value_label(&self) -> String {
        match (&self.kind.value, self.value) {
            (ValueSpec::Quantity { unit, .. }, EventValue::Quantity(n)) => format!("{n} {unit}"),
            (ValueSpec::Scale, EventValue::Scale(n)) => format!("{n}/5"),
            (ValueSpec::Duration { .. }, EventValue::Duration(n)) => {
                format!("{n} {}", crate::i18n::catalog::copy("min", "分"))
            }
            _ => String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MountedKind {
    pub extension_id: String,
    pub extension_name: String,
    pub kind: RecordKind,
    pub archived: bool,
    pub custom: bool,
}

#[derive(Clone, Default, PartialEq)]
struct Rows(Arc<Vec<EventRecord>>);
fn rows() -> Signal<Rows> {
    global::<Rows>()
}

#[derive(Clone, Default, PartialEq)]
struct OwnerKinds(Vec<(String, OwnerKind)>);
fn owner_kinds() -> Signal<OwnerKinds> {
    global::<OwnerKinds>()
}

/// Subscribe to event record and kind edits without scanning stored events.
pub(super) fn observe_changes() {
    rows().with(|_| ());
    owner_kinds().with(|_| ());
}

thread_local! {
    static NAMESPACES: RefCell<HashMap<String, u64>> = RefCell::new(HashMap::new());
}
fn namespace_generation(id: &str) -> u64 {
    NAMESPACES.with(|versions| versions.borrow().get(id).copied().unwrap_or_default())
}
pub(super) fn invalidate_namespace(id: &str) {
    let generation = NAMESPACES.with(|versions| {
        let mut versions = versions.borrow_mut();
        let version = versions.entry(id.into()).or_default();
        *version += 1;
        *version
    });
    rows().update(|r| {
        for event in Arc::make_mut(&mut r.0)
            .iter_mut()
            .filter(|event| event.extension_id == id)
        {
            event.namespace_generation = generation;
        }
    });
}

pub(super) fn clear() {
    rows().set(Rows::default());
    owner_kinds().set(OwnerKinds::default());
}
pub(super) struct Loaded {
    events: Vec<EventRecord>,
    definitions: Vec<(String, OwnerKind)>,
}

pub(super) fn read_loaded(connection: &rusqlite::Connection) -> Result<Loaded, String> {
    let bodies = (|| -> rusqlite::Result<_> {
        let mut q = connection.prepare("SELECT id,ext,body FROM ext_events")?;
        q.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()
    })()
    .map_err(|error| error.to_string())?;
    let mut events = Vec::new();
    for (id, extension, body) in bodies {
        let stored: StoredEvent = serde_json::from_str(&body).map_err(|e| e.to_string())?;
        if stored.id != id || stored.extension_id != extension {
            return Err("invalid event identity".into());
        }
        events.push(EventRecord::from_stored(stored)?);
    }
    let kinds = (|| -> rusqlite::Result<_> {
        let mut q = connection.prepare("SELECT ext,id,body FROM ext_event_kinds ORDER BY rowid")?;
        q.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()
    })()
    .map_err(|error| error.to_string())?;
    let mut definitions = Vec::new();
    for (extension, id, body) in kinds {
        let stored: OwnerKind = serde_json::from_str(&body).map_err(|e| e.to_string())?;
        stored.check()?;
        if id != stored.kind.id || !navi_extensions::valid_extension_id(&extension) {
            return Err("invalid event kind identity".into());
        }
        definitions.push((extension, stored));
    }
    events.sort_by_key(|e| (std::cmp::Reverse(e.at_ms), e.id.clone()));
    Ok(Loaded {
        events,
        definitions,
    })
}

pub(super) fn publish_loaded(mut loaded: Loaded) {
    // Epoch and namespace generations belong to the application thread.
    // The worker has validated every durable field before this publication.
    let epoch = EPOCH.with(std::cell::Cell::get);
    for event in &mut loaded.events {
        event.epoch = epoch;
        event.namespace_generation = namespace_generation(&event.extension_id);
    }
    batch(|| {
        rows().set(Rows(loaded.events.into()));
        owner_kinds().set(OwnerKinds(loaded.definitions));
    });
}

#[cfg(test)]
pub(super) fn load() -> Result<(), String> {
    let loaded = super::db::with(read_loaded).ok_or("database unavailable")??;
    publish_loaded(loaded);
    Ok(())
}

/// The immutable package supplies the base definitions. Owner preferences and
/// additional kinds are separate and survive package versions. Archiving a
/// kind prevents new logs without concealing its historical records.
fn mounted_kinds(ext: &Extension) -> Vec<MountedKind> {
    let manifest = ext.manifest();
    owner_kinds().with(|all| {
        let overrides = all
            .0
            .iter()
            .filter(|(id, _)| id == &manifest.id)
            .map(|(_, kind)| kind)
            .collect::<Vec<_>>();
        let mount = |kind: RecordKind, archived, custom| MountedKind {
            extension_id: manifest.id.clone(),
            extension_name: manifest.name.clone(),
            kind,
            archived,
            custom,
        };
        let mut kinds = manifest
            .record_kinds
            .iter()
            .map(|kind| {
                let mut effective = kind.clone();
                let owner = overrides.iter().find(|owner| {
                    !owner.custom && owner.kind.id == kind.id && owner.kind.value == kind.value
                });
                if let Some(owner) = owner {
                    effective.pinned = owner.kind.pinned && !owner.archived;
                }
                mount(effective, owner.is_some_and(|k| k.archived), false)
            })
            .collect::<Vec<_>>();
        if manifest.owner_defined_kinds {
            kinds.extend(overrides.into_iter().filter(|k| k.custom).map(|owner| {
                let mut kind = owner.kind.clone();
                kind.pinned &= !owner.archived;
                mount(kind, owner.archived, true)
            }));
        }
        kinds
    })
}

pub fn managed_kinds(id: &str) -> Vec<MountedKind> {
    installed()
        .iter()
        .find(|ext| ext.manifest().id == id && ext.manifest().owner_defined_kinds)
        .map(mounted_kinds)
        .unwrap_or_default()
}

/// Effective installed definitions, including retained overrides on a version
/// that does not expose the owner editor itself.
pub fn package_kinds(id: &str) -> Vec<MountedKind> {
    installed()
        .iter()
        .find(|ext| ext.manifest().id == id)
        .map(mounted_kinds)
        .unwrap_or_default()
}

pub fn can_manage_kinds(id: &str) -> bool {
    installed()
        .iter()
        .any(|ext| ext.manifest().id == id && ext.manifest().owner_defined_kinds)
}

fn name_available(kinds: &[MountedKind], except: Option<&str>, name: &str) -> bool {
    !kinds.iter().any(|k| {
        Some(k.kind.id.as_str()) != except
            && k.kind.name.trim().to_lowercase() == name.trim().to_lowercase()
    })
}

fn save_kind(extension: &str, definition: OwnerKind, creating: bool) -> Result<(), String> {
    definition.check()?;
    let body = serde_json::to_string(&definition).map_err(|e| e.to_string())?;
    let id = &definition.kind.id;
    let permitted = untracked(|| {
        owner_kinds().with(|all| {
            let owners: Vec<_> = all
                .0
                .iter()
                .filter(|(ext, _)| ext == extension)
                .map(|(_, k)| k)
                .collect();
            if owners.iter().any(|k| &k.kind.id == id) {
                !creating
            } else {
                owners
                    .iter()
                    .filter(|k| k.custom == definition.custom)
                    .count()
                    < 12
            }
        })
    });
    if !permitted {
        return Err("event kind limit reached".into());
    }
    with_db(|c| {
        let tx = c.unchecked_transaction()?;
        if creating {
            tx.execute(
                "INSERT INTO ext_event_kinds(ext,id,body) VALUES(?1,?2,?3)",
                params![extension, id, body],
            )?;
        } else {
            tx.execute("INSERT INTO ext_event_kinds(ext,id,body) VALUES(?1,?2,?3) ON CONFLICT(ext,id) DO UPDATE SET body=excluded.body", params![extension, id, body])?;
        }
        append_audit(
            &tx,
            extension,
            if creating {
                "event-kind-added"
            } else {
                "event-kind-updated"
            },
        )?;
        tx.commit()
    })?;
    owner_kinds().update(|all| {
        if let Some((_, kind)) = all
            .0
            .iter_mut()
            .find(|(ext, k)| ext == extension && k.kind.id == definition.kind.id)
        {
            *kind = definition;
        } else {
            all.0.push((extension.into(), definition));
        }
    });
    activity_changed();
    Ok(())
}

pub fn add_owner_kind(
    extension: &str,
    name: String,
    value: ValueSpec,
    pinned: bool,
) -> Result<(), String> {
    if !untracked(|| can_manage_kinds(extension)) {
        return Err("event kind management is unavailable".into());
    }
    let name = name.trim().to_owned();
    let kinds = untracked(|| managed_kinds(extension));
    if !name_available(&kinds, None, &name) {
        return Err("an event kind already uses this name".into());
    }
    let mut random = [0_u8; 12];
    getrandom::fill(&mut random).map_err(|_| "could not identify event kind")?;
    let id = format!(
        "owner-{}",
        random
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    save_kind(
        extension,
        OwnerKind {
            kind: RecordKind {
                id,
                name,
                value,
                pinned,
            },
            archived: false,
            custom: true,
        },
        true,
    )
}

/// Only owner-created kinds can be renamed. Values and units never change
/// beneath previously logged records; pin/archive are host preferences.
pub fn update_owner_kind(
    expected: &MountedKind,
    name: String,
    pinned: bool,
    archived: bool,
) -> Result<(), String> {
    let extension = &expected.extension_id;
    let kinds = untracked(|| managed_kinds(extension));
    let current = kinds
        .iter()
        .find(|kind| *kind == expected)
        .ok_or("event kind has changed")?;
    let mut kind = current.kind.clone();
    if current.custom {
        kind.name = name.trim().to_owned();
        if !name_available(&kinds, Some(&kind.id), &kind.name) {
            return Err("an event kind already uses this name".into());
        }
    }
    kind.pinned = pinned && !archived;
    save_kind(
        extension,
        OwnerKind {
            kind,
            archived,
            custom: current.custom,
        },
        false,
    )
}

/// Active record kinds are visible independently of whether the user granted
/// new writes, or recorded anything yet.
pub fn writable_kinds() -> Vec<MountedKind> {
    installed()
        .into_iter()
        .filter(|e| e.enabled && e.granted.contains(&Permission::WriteEvents))
        .flat_map(|e| mounted_kinds(&e))
        .filter(|kind| !kind.archived)
        .collect()
}

/// Hidden while its package is disabled/uninstalled; retained records remain
/// in the DB, with their own original type and unit.
pub fn events() -> Vec<EventRecord> {
    visible_snapshot().iter().cloned().collect()
}

/// Existence check for Today/Review invitations, without cloning event rows.
pub(crate) fn has_visible_events() -> bool {
    visible_snapshot().iter().next().is_some()
}

/// Immutable rows and their current visibility rule. Workers can filter the
/// package/kind grant without copying unrelated history on the UI thread.
#[derive(Clone, PartialEq)]
pub(super) struct VisibleEvents {
    rows: Arc<Vec<EventRecord>>,
    mounted: Vec<MountedKind>,
}

impl VisibleEvents {
    fn visible(&self, event: &EventRecord) -> bool {
        self.mounted.iter().any(|kind| {
            kind.extension_id == event.extension_id
                && kind.kind.id == event.kind_id
                && kind.kind.value == event.kind.value
        })
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &EventRecord> {
        self.rows.iter().filter(|event| self.visible(event))
    }

    /// The record projection's indexes retain this exact immutable visibility
    /// snapshot. Positions identify source rows without cloning event bodies.
    pub(super) fn indexed(&self) -> impl Iterator<Item = (usize, Option<&EventRecord>)> {
        self.rows
            .iter()
            .enumerate()
            .map(|(position, event)| (position, self.visible(event).then_some(event)))
    }

    pub(super) fn at(&self, position: usize) -> &EventRecord {
        &self.rows[position]
    }

    pub(super) fn same_revision(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.rows, &other.rows) && self.mounted == other.mounted
    }
}

pub(super) fn visible_snapshot() -> VisibleEvents {
    let mounted = installed()
        .into_iter()
        .filter(|ext| ext.enabled)
        .flat_map(|ext| mounted_kinds(&ext))
        .collect();
    VisibleEvents {
        rows: rows().with(|r| r.0.clone()),
        mounted,
    }
}
/// Read exactly one visible event without cloning unrelated history.
pub(crate) fn selected_event(owner: &str, id: &str) -> Option<EventRecord> {
    let extension = super::get(owner).filter(|extension| extension.enabled)?;
    let kinds = mounted_kinds(&extension);
    rows().with(|rows| {
        rows.0
            .iter()
            .find(|event| {
                event.extension_id == owner
                    && event.id == id
                    && kinds.iter().any(|kind| {
                        kind.kind.id == event.kind_id && kind.kind.value == event.kind.value
                    })
            })
            .cloned()
    })
}

pub fn events_on(day: Day) -> Vec<EventRecord> {
    events().into_iter().filter(|e| e.day == day).collect()
}

/// A reinstall may rename/pin a kind, but never reinterpret retained values.
pub(super) fn compatible(manifest: &navi_extensions::Manifest) -> Result<(), String> {
    let invalid = rows().with_untracked(|r| {
        r.0.iter().any(|event| {
            event.extension_id == manifest.id
                && manifest
                    .record_kinds
                    .iter()
                    .any(|kind| kind.id == event.kind_id && kind.value != event.kind.value)
        })
    });
    let invalid_kind = owner_kinds().with_untracked(|all| {
        all.0.iter().any(|(id, owner)| {
            id == &manifest.id
                && manifest
                    .record_kinds
                    .iter()
                    .any(|kind| kind.id == owner.kind.id && kind.value != owner.kind.value)
        })
    });
    if invalid || invalid_kind {
        Err("record kind conflicts with retained data".into())
    } else {
        Ok(())
    }
}

pub fn log_event(
    extension_id: &str,
    kind_id: &str,
    value: EventValue,
) -> Result<EventRecord, String> {
    let mounted = untracked(writable_kinds)
        .into_iter()
        .find(|k| k.extension_id == extension_id && k.kind.id == kind_id)
        .ok_or("event kind is unavailable or write permission is off")?;
    if !mounted.kind.value.accepts(value) {
        return Err("invalid event value".into());
    }
    let mut random = [0_u8; 16];
    getrandom::fill(&mut random).map_err(|_| "could not identify event")?;
    let id: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let at_ms = clock::now_ms();
    let stored = StoredEvent {
        id,
        extension_id: extension_id.into(),
        extension_name: mounted.extension_name,
        kind: mounted.kind,
        day: clock::day_of(at_ms).to_string(),
        at_ms,
        value,
    };
    let record = EventRecord::from_stored(stored.clone())?;
    let body = serde_json::to_string(&stored).map_err(|e| e.to_string())?;
    with_db(|c| {
        let tx = c.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO ext_events(id,ext,body) VALUES(?1,?2,?3)",
            params![stored.id, stored.extension_id, body],
        )?;
        append_audit(&tx, extension_id, "event-recorded")?;
        tx.commit()
    })?;
    rows().update(|r| Arc::make_mut(&mut r.0).insert(0, record.clone()));
    activity_changed();
    let expected = record.clone();
    super::emissions::record(navi_extensions::ConfirmedRecordKind::Event, move || {
        events_on(expected.day).contains(&expected)
    });
    Ok(record)
}

/// An Undo or detail delete is bound to the exact row and the current restore
/// generation. It cannot remove a newer row with a reused identity.
#[derive(Clone)]
pub struct DeletedEvent(EventRecord);

fn check_receipt(record: &EventRecord) -> Result<(), String> {
    if record.epoch != EPOCH.with(std::cell::Cell::get)
        || record.namespace_generation != namespace_generation(&record.extension_id)
    {
        return Err("event changed after restore or reinstall".into());
    }
    Ok(())
}

pub fn remove_event(record: &EventRecord) -> Result<DeletedEvent, String> {
    check_receipt(record)?;
    let expected = record.stored();
    let removed = with_db(|c| {
        let tx = c.unchecked_transaction()?;
        let body: String = tx.query_row(
            "SELECT body FROM ext_events WHERE id=?1 AND ext=?2",
            params![record.id, record.extension_id],
            |r| r.get(0),
        )?;
        let matches =
            serde_json::from_str::<StoredEvent>(&body).is_ok_and(|event| event == expected);
        if !matches {
            return Ok(false);
        }
        tx.execute(
            "DELETE FROM ext_events WHERE id=?1 AND ext=?2",
            params![record.id, record.extension_id],
        )?;
        append_audit(&tx, &record.extension_id, "event-removed")?;
        tx.commit()?;
        Ok(true)
    })?;
    if !removed {
        return Err("event has changed".into());
    }
    rows().update(|r| Arc::make_mut(&mut r.0).retain(|e| e.id != record.id));
    activity_changed();
    Ok(DeletedEvent(record.clone()))
}

/// Undo of an explicit deletion never overwrites or recreates an identity
/// after restore/uninstall. It is the owner's restoration of their old record,
/// not a new script-originated write, so a revoked logging grant is harmless.
pub fn restore_event(receipt: &DeletedEvent) -> Result<(), String> {
    let record = &receipt.0;
    check_receipt(record)?;
    let active = untracked(installed).iter().any(|ext| {
        ext.enabled
            && ext.manifest().id == record.extension_id
            && untracked(|| mounted_kinds(ext))
                .iter()
                .any(|kind| kind.kind.id == record.kind_id && kind.kind.value == record.kind.value)
    });
    if !active {
        return Err("event kind is no longer active".into());
    }
    let body = serde_json::to_string(&record.stored()).map_err(|e| e.to_string())?;
    with_db(|c| {
        let tx = c.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO ext_events VALUES(?1,?2,?3)",
            params![record.id, record.extension_id, body],
        )?;
        append_audit(&tx, &record.extension_id, "event-restored")?;
        tx.commit()
    })?;
    rows().update(|r| {
        let rows = Arc::make_mut(&mut r.0);
        rows.push(record.clone());
        rows.sort_by_key(|event| (std::cmp::Reverse(event.at_ms), event.id.clone()));
    });
    activity_changed();
    Ok(())
}
pub(super) fn forget(extension_id: &str) {
    batch(|| {
        rows()
            .update(|r| Arc::make_mut(&mut r.0).retain(|event| event.extension_id != extension_id));
        owner_kinds().update(|all| all.0.retain(|(id, _)| id != extension_id));
    });
}

pub(super) fn storage_bytes(extension_id: &str) -> usize {
    with_db(|c| {
        c.query_row(
            "SELECT (SELECT coalesce(sum(length(CAST(body AS BLOB))),0) FROM ext_events WHERE ext=?1) + (SELECT coalesce(sum(length(CAST(body AS BLOB))),0) FROM ext_event_kinds WHERE ext=?1)",
            [extension_id],
            |r| r.get::<_, i64>(0),
        )
    })
    .ok()
    .and_then(|n| usize::try_from(n).ok())
    .unwrap_or_default()
}

pub fn record_count(extension_id: &str) -> usize {
    rows().with(|r| {
        r.0.iter()
            .filter(|event| event.extension_id == extension_id)
            .count()
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventStat {
    pub mounted: MountedKind,
    pub current: i64,
    pub previous: i64,
    pub weekly: bool,
    /// One count per selected date, oldest first. Future dates in the current
    /// incomplete week are absent rather than fictitious zero observations.
    pub daily: Vec<Option<i64>>,
}

impl EventStat {
    pub fn unit_label(&self) -> String {
        self.unit_label_for(crate::i18n::s().lang)
    }

    pub(super) fn unit_label_for(&self, lang: crate::domain::recognition::Lang) -> String {
        let copy = |en, zh| {
            if lang == crate::domain::recognition::Lang::Zh {
                zh
            } else {
                en
            }
        };
        match &self.mounted.kind.value {
            ValueSpec::Quantity { unit, .. } => unit.clone(),
            ValueSpec::Duration { .. } => copy("min", "分").into(),
            _ if self.weekly => copy(if self.current == 1 { "day" } else { "days" }, "天").into(),
            _ => copy(if self.current == 1 { "time" } else { "times" }, "次").into(),
        }
    }
}

fn count_records(
    records: &[&EventRecord],
    spec: &ValueSpec,
    start: Day,
    end: Day,
    weekly: bool,
) -> i64 {
    let selected = records
        .iter()
        .filter(|event| event.day >= start && event.day <= end);
    if weekly && matches!(spec, ValueSpec::Occurrence | ValueSpec::Scale) {
        selected
            .map(|event| event.day)
            .collect::<std::collections::BTreeSet<_>>()
            .len() as i64
    } else {
        selected.map(|event| spec.count(event.value)).sum()
    }
}

pub fn review_stats(
    from: Day,
    to: Day,
    previous_from: Day,
    previous_to: Day,
    weekly: bool,
) -> Vec<EventStat> {
    review_snapshot().stats(from, to, previous_from, previous_to, weekly)
}

#[derive(Clone, PartialEq)]
pub(super) struct ReviewSnapshot {
    kinds: Vec<MountedKind>,
    rows: Vec<EventRecord>,
}
pub(super) fn review_snapshot() -> ReviewSnapshot {
    let kinds: Vec<_> = installed()
        .into_iter()
        .filter(|e| e.enabled)
        .flat_map(|ext| mounted_kinds(&ext))
        .collect();
    let source = VisibleEvents {
        rows: rows().with(|r| r.0.clone()),
        mounted: kinds,
    };
    let rows = source.iter().cloned().collect();
    ReviewSnapshot {
        kinds: source.mounted,
        rows,
    }
}
impl ReviewSnapshot {
    pub(super) fn kind(&self, owner: &str, kind: &str) -> Option<&MountedKind> {
        self.kinds
            .iter()
            .find(|mounted| mounted.extension_id == owner && mounted.kind.id == kind)
    }

    pub(super) fn records_in(
        &self,
        owner: &str,
        kind: &str,
        from: Day,
        to: Day,
    ) -> Vec<&EventRecord> {
        let mut records: Vec<_> = self
            .rows
            .iter()
            .filter(|row| {
                row.extension_id == owner && row.kind_id == kind && (from..=to).contains(&row.day)
            })
            .collect();
        records.sort_by(|a, b| b.at_ms.cmp(&a.at_ms).then(a.id.cmp(&b.id)));
        records
    }

    pub(super) fn stats(
        &self,
        from: Day,
        to: Day,
        previous_from: Day,
        previous_to: Day,
        weekly: bool,
    ) -> Vec<EventStat> {
        // Keep the core counting policy identical for Review and model facts.
        self.kinds
            .iter()
            .cloned()
            .map(|mounted| {
                let kind = &mounted.kind;
                let relevant: Vec<_> = self
                    .rows
                    .iter()
                    .filter(|e| e.extension_id == mounted.extension_id && e.kind_id == kind.id)
                    .collect();
                // Weekly occurrence/scale review reports days with an
                // event; monthly review reports individual occurrences.
                let count = |start, end| count_records(&relevant, &kind.value, start, end, weekly);
                let day_count = if weekly { 7 } else { to.days_since(from) + 1 };
                let daily = (0..day_count)
                    .map(|offset| {
                        let day = from.plus_days(offset);
                        (day <= to).then(|| count(day, day))
                    })
                    .collect();
                let (current, previous) = (count(from, to), count(previous_from, previous_to));
                EventStat {
                    mounted,
                    current,
                    previous,
                    weekly,
                    daily,
                }
            })
            .collect()
    }
}

pub fn event_facts(from: Day, to: Day, weekly: bool) -> Vec<(String, String, Fact)> {
    let granted = installed();
    review_stats(from, to, from, to, weekly)
        .into_iter()
        .filter(|s| !s.mounted.archived || s.current > 0)
        .filter(|s| {
            granted.iter().any(|e| {
                e.manifest().id == s.mounted.extension_id
                    && e.granted.contains(&Permission::PublishFacts)
            })
        })
        .map(|stat| {
            let unit = stat.unit_label();
            let kind = stat.mounted.kind;
            let label = format!("{} ({unit})", kind.name);
            (
                stat.mounted.extension_id,
                stat.mounted.extension_name,
                Fact {
                    id: format!("event-{}", kind.id),
                    label,
                    value: stat.current,
                    unit: FactUnit::Count,
                },
            )
        })
        .collect()
}

/// An observation of logged event days, not a diagnosis or a causal claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SleepObservation {
    pub headache_days: usize,
    pub other_days: usize,
    pub headache_minutes: u32,
    pub other_minutes: u32,
}

/// Exact group counts even when there are too few measured days for either
/// mean. Sleep is attributed to the recorded civil day, never interpolated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SleepGroups {
    pub logged_days: usize,
    pub other_days: usize,
    pub means: Option<(u32, u32)>,
}
pub(super) fn compare_logged_sleep(
    logged_days: &std::collections::BTreeSet<Day>,
    sleep: impl IntoIterator<Item = (Day, u32)>,
) -> SleepGroups {
    let mut groups = [(0_usize, 0_u64); 2];
    for (day, seconds) in sleep {
        if seconds == 0 {
            continue;
        }
        let group = &mut groups[usize::from(!logged_days.contains(&day))];
        group.0 += 1;
        group.1 += u64::from(seconds);
    }
    let [(logged, logged_seconds), (others, other_seconds)] = groups;
    let minutes = |seconds: u64, n: usize| ((seconds + n as u64 * 30) / (n as u64 * 60)) as u32;
    SleepGroups {
        logged_days: logged,
        other_days: others,
        means: (logged >= 2 && others >= 2).then(|| {
            (
                minutes(logged_seconds, logged),
                minutes(other_seconds, others),
            )
        }),
    }
}

fn compare_sleep(
    headache_days: &std::collections::BTreeSet<Day>,
    sleep: impl IntoIterator<Item = (Day, u32)>,
) -> Option<SleepObservation> {
    let groups = compare_logged_sleep(headache_days, sleep);
    let (headache_minutes, other_minutes) = groups.means?;
    Some(SleepObservation {
        headache_days: groups.logged_days,
        other_days: groups.other_days,
        headache_minutes,
        other_minutes,
    })
}

/// General events' host-owned weekly observation. Garmin dates identify the
/// night ending that morning, so the sleep observation and headache log share
/// the same date. Only local sleep durations within the grant's recent window
/// are read. A missing duration is never interpreted as zero, and "other"
/// means no headache *logged*, not a medical assertion of no headache.
pub fn headache_sleep_observation(from: Day, to: Day) -> Option<SleepObservation> {
    let today = clock::today();
    if from > to || to > today || from < today.plus_days(-29) || to.days_since(from) >= 7 {
        return None;
    }
    let ext = installed().into_iter().find(|ext| {
        ext.manifest().id == "events"
            && ext.enabled
            && ext.granted.contains(&Permission::ReadHealth)
    })?;
    if !mounted_kinds(&ext)
        .iter()
        .any(|kind| kind.kind.id == "headache" && kind.kind.value == ValueSpec::Scale)
    {
        return None;
    }
    let headache_days = events()
        .into_iter()
        .filter(|event| {
            event.extension_id == "events"
                && event.kind_id == "headache"
                && event.day >= from
                && event.day <= to
        })
        .map(|event| event.day)
        .collect();
    let sleep = crate::data::wearable::between(from, to)
        .into_iter()
        .filter_map(|(day, row)| row.sleep_seconds.map(|seconds| (day, seconds)));
    compare_sleep(&headache_days, sleep)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekly_occurrences_count_distinct_days_and_monthly_counts_records() {
        let event = |day: &str, suffix: &str| {
            EventRecord::from_stored(StoredEvent {
                id: suffix.repeat(32),
                extension_id: "events".into(),
                extension_name: "Events".into(),
                kind: RecordKind {
                    id: "headache".into(),
                    name: "Level".into(),
                    value: ValueSpec::Scale,
                    pinned: true,
                },
                day: day.into(),
                at_ms: 1,
                value: EventValue::Scale(3),
            })
            .unwrap()
        };
        let a = event("2026-12-01", "a");
        let b = event("2026-12-01", "b");
        let c = event("2026-12-02", "c");
        let rows = [&a, &b, &c];
        let from = a.day;
        let to = c.day;
        assert_eq!(count_records(&rows, &ValueSpec::Scale, from, to, true), 2);
        assert_eq!(count_records(&rows, &ValueSpec::Scale, from, to, false), 3);
        let snapshot = ReviewSnapshot {
            kinds: vec![MountedKind {
                extension_id: "events".into(),
                extension_name: "Events".into(),
                kind: a.kind.clone(),
                archived: false,
                custom: false,
            }],
            rows: vec![a, b, c],
        };
        let week = snapshot.stats(from, to, from, to, true);
        assert_eq!(
            week[0].daily,
            vec![Some(1), Some(1), None, None, None, None, None]
        );
        let month = snapshot.stats(from, to, from, to, false);
        assert_eq!(month[0].daily, vec![Some(2), Some(1)]);
        assert_eq!(month[0].mounted.extension_name, "Events");
    }

    #[test]
    fn sleep_comparison_counts_measured_days_and_requires_two_in_each_group() {
        let days = (1..=7)
            .map(|n| format!("2026-12-0{n}").parse::<Day>().unwrap())
            .collect::<Vec<_>>();
        let headache_days = [days[0], days[1], days[2]].into_iter().collect();
        let samples = [
            (days[0], 6 * 3600),
            (days[1], 7 * 3600),
            (days[2], 0),
            (days[3], 8 * 3600),
            (days[4], 9 * 3600),
        ];
        let observation = compare_sleep(&headache_days, samples).unwrap();
        assert_eq!(
            observation,
            SleepObservation {
                headache_days: 2,
                other_days: 2,
                headache_minutes: 390,
                other_minutes: 510
            }
        );
        assert!(compare_sleep(&headache_days, samples[..4].iter().copied()).is_none());
        assert!(compare_sleep(&headache_days, samples[1..].iter().copied()).is_none());
    }
}
