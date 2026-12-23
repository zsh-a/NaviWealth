//! Owner-confirmed records of declarative extension kinds; the SQL store is
//! namespaced by extension. The runtime is never given a write handle.

use crate::features::records::attachments;
use crate::{
    extension_host::{EPOCH, Extension, append_audit, audit_changed, installed, with_db},
    infrastructure::clock,
};
use navi_extensions::{
    EventValue, Fact, FactUnit, OwnerKind, Permission, RecordKind, StoredEvent, ValueSpec,
};
use navi_health::meal::Day;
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

// The timeline matches immutable stored records by owner, id and value
// semantics. A rename, archive or first pin override cannot change that set.
#[derive(Clone, PartialEq)]
struct Visibility {
    owner: String,
    id: String,
    value: ValueSpec,
}

struct Catalog {
    mounted: Memo<Vec<MountedKind>>,
    visible: Memo<Arc<Vec<Visibility>>>,
    writable: Memo<Vec<MountedKind>>,
    facts: Memo<Vec<MountedKind>>,
}

impl Default for Catalog {
    fn default() -> Self {
        let mounted = computed(|| {
            installed()
                .iter()
                .filter(|ext| ext.enabled)
                .flat_map(mounted_kinds)
                .collect::<Vec<_>>()
        });
        let visible = computed(move || {
            mounted.with(|kinds| {
                Arc::new(
                    kinds
                        .iter()
                        .map(|kind| Visibility {
                            owner: kind.extension_id.clone(),
                            id: kind.kind.id.clone(),
                            value: kind.kind.value.clone(),
                        })
                        .collect(),
                )
            })
        });
        let granted = move |permission| {
            let providers = installed();
            mounted.with(|kinds| {
                kinds
                    .iter()
                    .filter(|kind| {
                        providers.iter().any(|ext| {
                            ext.manifest().id == kind.extension_id
                                && ext.granted.contains(&permission)
                        })
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            })
        };
        let writable = computed(move || {
            let mut kinds = granted(Permission::WriteEvents);
            kinds.retain(|kind| !kind.archived);
            kinds
        });
        // Compare effective definitions, not override rows. Even a first pin
        // (an INSERT) leaves the facts for the reading unchanged.
        let facts = computed(move || {
            let mut kinds = granted(Permission::PublishFacts);
            for kind in &mut kinds {
                kind.kind.pinned = false;
            }
            kinds
        });
        Self {
            mounted,
            visible,
            writable,
            facts,
        }
    }
}

pub(in crate::extension_host) fn observe_records() {
    rows().with(|_| ());
    global::<Catalog>()
        .with_untracked(|catalog| catalog.visible)
        .with(|_| ());
}

pub(in crate::extension_host) fn fact_kinds() -> Memo<Vec<MountedKind>> {
    global::<Catalog>().with_untracked(|catalog| catalog.facts)
}

pub(in crate::extension_host) fn enabled_kinds() -> Memo<Vec<MountedKind>> {
    global::<Catalog>().with_untracked(|catalog| catalog.mounted)
}

thread_local! {
    static NAMESPACES: RefCell<HashMap<String, u64>> = RefCell::new(HashMap::new());
}
fn namespace_generation(id: &str) -> u64 {
    NAMESPACES.with(|versions| versions.borrow().get(id).copied().unwrap_or_default())
}
pub(in crate::extension_host) fn invalidate_namespace(id: &str) {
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

pub(in crate::extension_host) fn clear() {
    rows().set(Rows::default());
    owner_kinds().set(OwnerKinds::default());
}
pub(in crate::extension_host) struct Loaded {
    events: Vec<EventRecord>,
    definitions: Vec<(String, OwnerKind)>,
}

pub(in crate::extension_host) fn read_loaded(
    connection: &rusqlite::Connection,
) -> Result<Loaded, String> {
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

pub(in crate::extension_host) fn publish_loaded(mut loaded: Loaded) {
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
pub(in crate::extension_host) fn load() -> Result<(), String> {
    let loaded = crate::extension_host::db::with(read_loaded).ok_or("database unavailable")??;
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

fn save_kind(
    extension: &str,
    definition: OwnerKind,
    previous: Option<&MountedKind>,
) -> Result<(), String> {
    let creating = previous.is_none();
    let bookmark_only = previous.is_some_and(|old| {
        old.kind.name == definition.kind.name && old.archived == definition.archived
    });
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
    // Bookmarks are already observable through the catalog and shared
    // definitions. They do not revoke other providers' query results.
    if !bookmark_only {
        crate::extension_host::queries::query_sources::changed(extension);
    }
    audit_changed();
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
        None,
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
        Some(current),
    )
}

pub fn writable_kinds() -> Vec<MountedKind> {
    global::<Catalog>()
        .with_untracked(|catalog| catalog.writable)
        .get()
}

pub(crate) fn writable_kind(owner: &str, id: &str) -> Option<MountedKind> {
    global::<Catalog>()
        .with_untracked(|catalog| catalog.writable)
        .with(|kinds| {
            kinds
                .iter()
                .find(|kind| kind.extension_id == owner && kind.kind.id == id)
                .cloned()
        })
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
pub(in crate::extension_host) struct VisibleEvents {
    rows: Arc<Vec<EventRecord>>,
    mounted: Arc<Vec<Visibility>>,
}

impl VisibleEvents {
    fn visible(&self, event: &EventRecord) -> bool {
        self.mounted.iter().any(|kind| {
            kind.owner == event.extension_id
                && kind.id == event.kind_id
                && kind.value == event.kind.value
        })
    }

    pub(in crate::extension_host) fn iter(&self) -> impl Iterator<Item = &EventRecord> {
        self.rows.iter().filter(|event| self.visible(event))
    }

    /// The record projection's indexes retain this exact immutable visibility
    /// snapshot. Positions identify source rows without cloning event bodies.
    pub(in crate::extension_host) fn indexed(
        &self,
    ) -> impl Iterator<Item = (usize, Option<&EventRecord>)> {
        self.rows
            .iter()
            .enumerate()
            .map(|(position, event)| (position, self.visible(event).then_some(event)))
    }

    pub(in crate::extension_host) fn at(&self, position: usize) -> &EventRecord {
        &self.rows[position]
    }

    pub(in crate::extension_host) fn same_revision(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.rows, &other.rows) && self.mounted == other.mounted
    }
}

pub(in crate::extension_host) fn visible_snapshot() -> VisibleEvents {
    let mounted = global::<Catalog>()
        .with_untracked(|catalog| catalog.visible)
        .get();
    VisibleEvents {
        rows: rows().with(|r| r.0.clone()),
        mounted,
    }
}
/// Read exactly one visible event without cloning unrelated history.
pub(crate) fn selected_event(owner: &str, id: &str) -> Option<EventRecord> {
    let extension = crate::extension_host::get(owner).filter(|extension| extension.enabled)?;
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
    visible_snapshot()
        .iter()
        .filter(|e| e.day == day)
        .cloned()
        .collect()
}

/// A reinstall may rename/pin a kind, but never reinterpret retained values.
pub(in crate::extension_host) fn compatible(
    manifest: &navi_extensions::Manifest,
) -> Result<(), String> {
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

pub(crate) fn when_ms(day: Day, time: &str) -> Option<i64> {
    let (h, m) = time.split_once(':')?;
    let hour = h.parse::<i8>().ok().filter(|h| (0..24).contains(h))?;
    let minute = m.parse::<i8>().ok().filter(|m| (0..60).contains(m))?;
    let date = day.0.at(hour, minute, 0, 0);
    let zoned = date.to_zoned_datetime(clock::zone()).ok()?;
    // Reject skipped local times instead of silently shifting the observation.
    let ms = zoned.timestamp().as_millisecond();
    (zoned.datetime() == date && (0..=clock::now_ms()).contains(&ms)).then_some(ms)
}

pub(crate) fn new_event(
    mounted: &MountedKind,
    value: EventValue,
    at_ms: i64,
) -> Result<StoredEvent, String> {
    let mut random = [0_u8; 16];
    getrandom::fill(&mut random).map_err(|_| "could not identify event")?;
    Ok(StoredEvent {
        id: random.iter().map(|b| format!("{b:02x}")).collect(),
        extension_id: mounted.extension_id.clone(),
        extension_name: mounted.extension_name.clone(),
        kind: mounted.kind.clone(),
        day: clock::day_of(at_ms).to_string(),
        at_ms,
        value,
    })
}

/// Insert a confirmed observation or replace exactly the revision shown by the editor.
/// Only new rows use the current label: edits keep the original provenance.
pub fn save_event(
    mounted: &MountedKind,
    value: EventValue,
    at_ms: i64,
    original: Option<&EventRecord>,
) -> Result<EventRecord, String> {
    if !untracked(writable_kinds).contains(mounted) {
        return Err("event kind is unavailable or write permission is off".into());
    }
    if !mounted.kind.value.accepts(value) || !(0..=clock::now_ms()).contains(&at_ms) {
        return Err("invalid event value or time".into());
    }
    let mut stored = if let Some(prior) = original {
        check_receipt(prior)?;
        if prior.extension_id != mounted.extension_id
            || prior.kind_id != mounted.kind.id
            || prior.kind.value != mounted.kind.value
        {
            return Err("event kind changed".into());
        }
        prior.stored()
    } else {
        new_event(mounted, value, at_ms)?
    };
    if stored.at_ms != at_ms {
        stored.day = clock::day_of(at_ms).to_string();
        stored.at_ms = at_ms;
    }
    stored.value = value;
    let record = EventRecord::from_stored(stored)?;
    let saved = with_db(|c| {
        let tx = c.unchecked_transaction()?;
        if !write_event(&tx, &record, original)? {
            return Ok(false);
        }
        tx.commit()?;
        Ok(true)
    })?;
    if !saved {
        return Err("event has changed".into());
    }
    publish_save(&record, original.is_none());
    Ok(record)
}

fn write_event(
    tx: &rusqlite::Transaction<'_>,
    record: &EventRecord,
    original: Option<&EventRecord>,
) -> rusqlite::Result<bool> {
    let body = serde_json::to_string(&record.stored())
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    if let Some(prior) = original {
        if !matches_stored(tx, prior)? {
            return Ok(false);
        }
        tx.execute(
            "UPDATE ext_events SET body=?3 WHERE id=?1 AND ext=?2",
            params![record.id, record.extension_id, body],
        )?;
    } else {
        tx.execute(
            "INSERT INTO ext_events(id,ext,body) VALUES(?1,?2,?3)",
            params![record.id, record.extension_id, body],
        )?;
    }
    append_audit(
        tx,
        &record.extension_id,
        if original.is_some() {
            "event-updated"
        } else {
            "event-recorded"
        },
    )?;
    Ok(true)
}

fn publish_save(record: &EventRecord, created: bool) {
    publish_row(record);
    if created {
        let expected = record.clone();
        crate::extension_host::runtime::emissions::record(
            navi_extensions::ConfirmedRecordKind::Event,
            move || events_on(expected.day).contains(&expected),
        );
    }
}

/// Join an owner-confirmed plan. No extension code runs in the transaction.
pub(crate) fn apply_log(
    tx: &rusqlite::Transaction<'_>,
    event: &StoredEvent,
    undo: bool,
) -> Result<EventRecord, String> {
    let stale = || {
        crate::features::assistant::copy(
            "Tracker or record changed. Review again.",
            "追踪项目或记录已变化，请重新核对。",
        )
    };
    let record = EventRecord::from_stored(event.clone()).map_err(|_| stale())?;
    if undo {
        if !attachments::read(tx, "event", &record.id)
            .map_err(|_| stale())?
            .is_empty()
            || !delete_event(tx, &record).map_err(|_| stale())?
        {
            return Err(stale());
        }
    } else {
        let kind = writable_kind(&event.extension_id, &event.kind.id).ok_or_else(stale)?;
        if kind.kind != event.kind
            || kind.extension_name != event.extension_name
            || event.at_ms > clock::now_ms()
            || clock::day_of(event.at_ms) != record.day
        {
            return Err(stale());
        }
        write_event(tx, &record, None).map_err(|_| stale())?;
    }
    Ok(record)
}

pub(crate) fn publish_log(record: &EventRecord, undo: bool) {
    if undo {
        publish_removal(record)
    } else {
        publish_save(record, true)
    }
}

fn publish_row(record: &EventRecord) {
    rows().update(|r| {
        let rows = Arc::make_mut(&mut r.0);
        rows.retain(|e| e.id != record.id);
        let index = rows.partition_point(|e| {
            e.at_ms > record.at_ms || (e.at_ms == record.at_ms && e.id < record.id)
        });
        rows.insert(index, record.clone());
    });
    crate::extension_host::queries::query_sources::changed(&record.extension_id);
    audit_changed();
}

fn matches_stored(tx: &rusqlite::Transaction<'_>, record: &EventRecord) -> rusqlite::Result<bool> {
    let body: String = tx.query_row(
        "SELECT body FROM ext_events WHERE id=?1 AND ext=?2",
        params![record.id, record.extension_id],
        |r| r.get(0),
    )?;
    Ok(serde_json::from_str::<StoredEvent>(&body).is_ok_and(|event| event == record.stored()))
}

/// An Undo or detail delete is bound to the exact row and the current restore
/// generation. It cannot remove a newer row with a reused identity.
#[derive(Clone)]
pub struct DeletedEvent(EventRecord, Vec<String>);

fn check_receipt(record: &EventRecord) -> Result<(), String> {
    if record.epoch != EPOCH.with(std::cell::Cell::get)
        || record.namespace_generation != namespace_generation(&record.extension_id)
    {
        return Err("event changed after restore or reinstall".into());
    }
    Ok(())
}

fn delete_event(tx: &rusqlite::Transaction<'_>, record: &EventRecord) -> rusqlite::Result<bool> {
    if !matches_stored(tx, record)? {
        return Ok(false);
    }
    tx.execute(
        "DELETE FROM ext_events WHERE id=?1 AND ext=?2",
        params![record.id, record.extension_id],
    )?;
    append_audit(tx, &record.extension_id, "event-removed")?;
    Ok(true)
}
fn publish_removal(record: &EventRecord) {
    rows().update(|r| Arc::make_mut(&mut r.0).retain(|e| e.id != record.id));
    crate::extension_host::queries::query_sources::changed(&record.extension_id);
    audit_changed();
}

pub fn remove_event(record: &EventRecord) -> Result<DeletedEvent, String> {
    check_receipt(record)?;
    let removed = with_db(|c| {
        let tx = c.unchecked_transaction()?;
        let files = attachments::read(&tx, "event", &record.id)?;
        if !delete_event(&tx, record)? {
            return Ok(None);
        }
        tx.commit()?;
        Ok(Some(files))
    })?
    .ok_or("event has changed")?;
    publish_removal(record);
    Ok(DeletedEvent(record.clone(), removed))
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
        attachments::replace(&tx, "event", &record.id, &receipt.1)?;
        append_audit(&tx, &record.extension_id, "event-restored")?;
        tx.commit()
    })?;
    publish_row(record);
    Ok(())
}
pub(in crate::extension_host) fn forget(extension_id: &str) {
    batch(|| {
        rows()
            .update(|r| Arc::make_mut(&mut r.0).retain(|event| event.extension_id != extension_id));
        owner_kinds().update(|all| all.0.retain(|(id, _)| id != extension_id));
    });
}

pub(in crate::extension_host) fn storage_bytes(extension_id: &str) -> usize {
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
    /// One count per selected date, oldest first. Future dates in the current
    /// incomplete week are absent rather than fictitious zero observations.
    pub daily: Vec<Option<i64>>,
}

impl EventStat {
    pub fn unit_label(&self) -> String {
        self.unit_label_for(crate::i18n::s().lang)
    }

    pub(in crate::extension_host) fn unit_label_for(
        &self,
        lang: navi_health::recognition::Lang,
    ) -> String {
        let copy = |en, zh| {
            if lang == navi_health::recognition::Lang::Zh {
                zh
            } else {
                en
            }
        };
        match &self.mounted.kind.value {
            ValueSpec::Quantity { unit, .. } => unit.clone(),
            ValueSpec::Duration { .. } => copy("min", "分").into(),
            _ => copy(if self.current == 1 { "time" } else { "times" }, "次").into(),
        }
    }
}

fn count_records(records: &[&EventRecord], spec: &ValueSpec, start: Day, end: Day) -> i64 {
    let selected = records
        .iter()
        .filter(|event| event.day >= start && event.day <= end);
    selected.map(|event| spec.count(event.value)).sum()
}

#[derive(Clone, PartialEq)]
pub(in crate::extension_host) struct ReviewSnapshot {
    kinds: Vec<MountedKind>,
    rows: Vec<EventRecord>,
}
pub(in crate::extension_host) fn review_snapshot() -> ReviewSnapshot {
    ReviewSnapshot {
        kinds: enabled_kinds().get(),
        rows: events(),
    }
}
impl ReviewSnapshot {
    pub(in crate::extension_host) fn kind(&self, owner: &str, kind: &str) -> Option<&MountedKind> {
        self.kinds
            .iter()
            .find(|mounted| mounted.extension_id == owner && mounted.kind.id == kind)
    }

    pub(in crate::extension_host) fn records_in(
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

    pub(in crate::extension_host) fn stats(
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
                let count = |start, end| count_records(&relevant, &kind.value, start, end);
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
                    daily,
                }
            })
            .collect()
    }
}

pub fn event_facts(from: Day, to: Day, weekly: bool) -> Vec<(String, String, Fact)> {
    ReviewSnapshot {
        kinds: fact_kinds().get(),
        rows: events(),
    }
    .stats(from, to, from, to, weekly)
    .into_iter()
    .filter(|s| !s.mounted.archived || s.current > 0)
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

/// Exact group counts even when there are too few measured days for either
/// mean. Sleep is attributed to the recorded civil day, never interpolated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::extension_host) struct SleepGroups {
    pub logged_days: usize,
    pub other_days: usize,
    pub means: Option<(u32, u32)>,
}
pub(in crate::extension_host) fn compare_logged_sleep(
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekly_and_monthly_count_each_observation() {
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
        assert_eq!(count_records(&rows, &ValueSpec::Scale, from, to), 3);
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
            vec![Some(2), Some(1), None, None, None, None, None]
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
        let observation = compare_logged_sleep(&headache_days, samples);
        assert_eq!(
            observation,
            SleepGroups {
                logged_days: 2,
                other_days: 2,
                means: Some((390, 510)),
            }
        );
        assert!(
            compare_logged_sleep(&headache_days, samples[..4].iter().copied())
                .means
                .is_none()
        );
        assert!(
            compare_logged_sleep(&headache_days, samples[1..].iter().copied())
                .means
                .is_none()
        );
    }
}
