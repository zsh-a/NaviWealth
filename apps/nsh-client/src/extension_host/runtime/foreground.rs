//! In-process foreground event receipts. An event can suggest changes, but
//! only a current owner-reviewed card can commit an extension's private data.

use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet, VecDeque},
    rc::Rc,
};

use navi_extensions::{
    ForegroundEvent, ForegroundEventPayload, ForegroundOutput, ForegroundSuggestion, Manifest,
    Permission, PrivateDatabase, PrivateOperation, PrivateRow, PrivateSchema, Slot,
};
use nsh_core::prelude::*;

use crate::extension_host::{
    audit,
    bridge::native_pages,
    clock, get, installed, revision,
    storage::{private_data, publications},
    tasks,
};

const MAX_PENDING: usize = 24;
const MAX_CARDS: usize = 24;
const MAX_RETAINED_BYTES: usize = 8 * 1024 * 1024;

type Revision = (u64, u64);

#[derive(Clone, PartialEq, Eq)]
struct Observer {
    id: String,
    version: String,
    revision: Revision,
    grants: Vec<Permission>,
    dependencies: Vec<(String, Revision)>,
}

fn dependency_revisions(manifest: &Manifest) -> Option<Vec<(String, Revision)>> {
    if !crate::extension_host::dependencies_available(&manifest.id) {
        return None;
    }
    let mut pending = manifest
        .dependencies
        .iter()
        .map(|d| d.provider.clone())
        .collect::<Vec<_>>();
    let mut seen = BTreeSet::new();
    while let Some(id) = pending.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let provider = get(&id).filter(|ext| ext.enabled)?;
        pending.extend(
            provider
                .manifest()
                .dependencies
                .iter()
                .map(|d| d.provider.clone()),
        );
    }
    Some(
        seen.into_iter()
            .map(|id| {
                let stamp = revision(&id);
                (id, stamp)
            })
            .collect(),
    )
}

impl Observer {
    fn capture(
        extension: &crate::extension_host::Extension,
        event: &ForegroundEvent,
    ) -> Option<Self> {
        let manifest = extension.manifest();
        if !extension.enabled
            || !extension.granted.contains(&Permission::ObserveEvents)
            || !manifest.subscriptions.contains(&event.kind())
        {
            return None;
        }
        Some(Self {
            id: manifest.id.clone(),
            version: manifest.version.clone(),
            revision: revision(&manifest.id),
            grants: extension.granted.clone(),
            dependencies: dependency_revisions(manifest)?,
        })
    }

    fn current(&self, event: &ForegroundEvent) -> bool {
        get(&self.id)
            .and_then(|ext| Self::capture(&ext, event))
            .as_ref()
            == Some(self)
    }
}

struct Receipt {
    event: ForegroundEvent,
    epoch: u64,
    guard: Rc<dyn Fn() -> bool>,
}

struct Work {
    receipt: Rc<Receipt>,
    observer: Observer,
    revoked: Cell<bool>,
}

impl Work {
    fn current(&self) -> bool {
        if self.revoked.get() {
            return false;
        }
        let valid = state().with(|s| s.active && s.epoch == self.receipt.epoch)
            && (self.receipt.guard)()
            && self.observer.current(&self.receipt.event);
        if !valid {
            self.revoked.set(true);
        }
        valid
    }
}

/// The exact sequential operations presented on the native review sheet.
/// Updates include the full prior row; deletes disclose the actual row.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Change {
    pub table: String,
    pub id: String,
    pub before: Option<PrivateRow>,
    pub after: Option<PrivateRow>,
}

fn preview(
    database: &PrivateDatabase,
    operations: &[PrivateOperation],
) -> Result<(Vec<Change>, PrivateDatabase), String> {
    // Validate the entire batch, including final quotas, before offering it.
    // Later operations may address rows created or changed by earlier ones.
    let next = database.transact(operations)?;
    let mut touched = BTreeMap::<(String, String), Option<PrivateRow>>::new();
    let mut result = Vec::with_capacity(operations.len());
    for operation in operations {
        let (table, id, after) = match operation {
            PrivateOperation::Insert { table, row } | PrivateOperation::Update { table, row } => {
                (table, &row.id, Some(row.clone()))
            }
            PrivateOperation::Delete { table, id } => (table, id, None),
        };
        let key = (table.clone(), id.clone());
        let before = touched.get(&key).cloned().unwrap_or_else(|| {
            database
                .tables
                .get(table)
                .and_then(|rows| rows.iter().find(|row| &row.id == id))
                .cloned()
        });
        result.push(Change {
            table: table.clone(),
            id: id.clone(),
            before,
            after: after.clone(),
        });
        touched.insert(key, after);
    }
    Ok((result, next))
}

#[derive(Clone)]
pub(crate) struct Card {
    pub ticket: u64,
    pub extension: String,
    pub name: String,
    pub title: String,
    pub subtitle: String,
    pub changes: Vec<Change>,
    pub can_open_page: bool,
    key: String,
    work: Rc<Work>,
    operations: Vec<PrivateOperation>,
    schema: Option<PrivateSchema>,
    revoked: Rc<Cell<bool>>,
    retained_bytes: usize,
}

impl Card {
    fn current(&self) -> bool {
        if self.revoked.get() {
            return false;
        }
        let valid = self.work.current() && (self.operations.is_empty() || self.batch().is_ok());
        if !valid {
            self.revoked.set(true);
        }
        valid
    }

    /// Compare the user-visible ordered changes, not unrelated rows. This
    /// allows two independent receipts to be accepted in either order without
    /// ever reinterpreting a changed prior value or bypassing final quotas.
    fn batch(&self) -> Result<(PrivateDatabase, PrivateDatabase), String> {
        let schema = self
            .schema
            .as_ref()
            .ok_or("suggestion has no private changes")?;
        let database = private_data::load(&self.extension, schema)?;
        let (changes, next) = preview(&database, &self.operations)?;
        if changes != self.changes {
            return Err(stale());
        }
        Ok((database, next))
    }
}

#[derive(Clone, Default)]
struct State {
    active: bool,
    epoch: u64,
    next_ticket: u64,
    pending: VecDeque<Rc<Work>>,
    running: Option<Rc<Work>>,
    cards: Vec<Card>,
}
fn state() -> Signal<State> {
    global::<State>()
}

/// Foreground loss irreversibly revokes every receipt; late engine replies
/// cannot recreate cards. The current host job may finish, but no replay.
pub(crate) fn set_active(active: bool) {
    untracked(|| {
        if state().with_untracked(|s| s.active) == active {
            return;
        }
        state().update(|s| {
            s.active = active;
            if !active {
                clear(s);
            }
        });
    });
}

fn clear(state: &mut State) {
    state.epoch = state.epoch.wrapping_add(1);
    state.pending.clear();
    state.cards.clear();
    if let Some(work) = &state.running {
        work.revoked.set(true);
    }
}

/// A committed restore resets all receipts, even when the app remains active.
pub(crate) fn reset() {
    untracked(|| state().update(clear));
}

/// Track source snapshots, grant and dependency changes under the app owner.
/// Once a receipt becomes stale, removing it here prevents later resurrection.
pub(crate) fn watch() {
    effect(|| {
        // Typed namespace commits publish Activity after the SQLite transaction.
        global::<crate::extension_host::Activity>().get();
        let (pending, running, cards) =
            state().with(|s| (s.pending.clone(), s.running.clone(), s.cards.clone()));
        let mut stale_pending = false;
        for work in pending {
            if !work.current() {
                stale_pending = true;
            }
        }
        if let Some(work) = running {
            work.current();
        }
        let stale_cards = cards
            .iter()
            .filter(|card| !card.current())
            .map(|card| card.ticket)
            .collect::<BTreeSet<_>>();
        if stale_pending || !stale_cards.is_empty() {
            untracked(|| {
                state().update(|s| {
                    s.pending.retain(|work| !work.revoked.get());
                    s.cards.retain(|card| !stale_cards.contains(&card.ticket));
                })
            });
        }
    });
}

/// The native owner emits only after a real occurrence. The guard holds the
/// exact native receipt locally and supplies no raw owner data to the script.
pub(crate) fn emit(payload: ForegroundEventPayload, guard: impl Fn() -> bool + 'static) {
    untracked(|| {
        if !state().with_untracked(|s| s.active) || !guard() {
            return;
        }
        let mut nonce = [0u8; 16];
        if getrandom::fill(&mut nonce).is_err() {
            return;
        }
        let event = ForegroundEvent {
            id: nonce.iter().map(|byte| format!("{byte:02x}")).collect(),
            day: clock::today().to_string(),
            payload,
        };
        if event.check().is_err() {
            return;
        }
        let receipt = Rc::new(Receipt {
            event,
            epoch: state().with_untracked(|s| s.epoch),
            guard: Rc::new(guard),
        });
        let works = installed()
            .into_iter()
            .filter_map(|extension| {
                let observer = Observer::capture(&extension, &receipt.event)?;
                Some(Rc::new(Work {
                    receipt: receipt.clone(),
                    observer,
                    revoked: Cell::new(false),
                }))
            })
            .collect::<Vec<_>>();
        if works.is_empty() {
            return;
        }
        state().update(|s| {
            s.pending.extend(works);
            while s.pending.len() > MAX_PENDING {
                s.pending.pop_front();
            }
        });
        pump();
    });
}

/// Serialize event jobs and bound queued work. No script receives a private
/// database: the host keeps that immutable CAS snapshot for proposal review.
fn pump() {
    loop {
        if state().with_untracked(|s| s.running.is_some()) {
            return;
        }
        let Some(work) = state().with_untracked(|s| s.pending.front().cloned()) else {
            return;
        };
        state().update(|s| {
            s.pending.pop_front();
        });
        if !work.current() {
            continue;
        }
        let id = work.observer.id.clone();
        let Some(extension) = get(&id) else {
            continue;
        };
        let database = match extension
            .manifest()
            .private_data
            .as_ref()
            .map(|schema| private_data::load(&id, schema))
            .transpose()
        {
            Ok(data) => data.map(Rc::new),
            Err(_) => {
                audit(&id, "foreground-failed");
                continue;
            }
        };
        state().update(|s| s.running = Some(work.clone()));
        tasks::spawn_app(async move {
            let output = async {
                let value = native_pages::call_handler(
                    &extension,
                    "onForegroundEvent",
                    serde_json::to_value(&work.receipt.event).map_err(|e| e.to_string())?,
                )
                .await?;
                let output: ForegroundOutput =
                    serde_json::from_value(value).map_err(|e| e.to_string())?;
                output.check(extension.manifest())?;
                Ok::<_, String>(output)
            }
            .await;
            if work.current() {
                match output {
                    Ok(output) => {
                        let mut failed = false;
                        for suggestion in output.suggestions {
                            match proposal(&work, &extension, suggestion, database.clone()) {
                                Ok(card) => publish(card),
                                Err(_) => failed = true,
                            }
                        }
                        audit(
                            &id,
                            if failed {
                                "foreground-failed"
                            } else {
                                "foreground-ran"
                            },
                        );
                    }
                    _ => audit(&id, "foreground-failed"),
                }
            }
            untracked(|| {
                state().update(|s| {
                    if s.running
                        .as_ref()
                        .is_some_and(|running| Rc::ptr_eq(running, &work))
                    {
                        s.running = None;
                    }
                });
                pump();
            });
        });
        return;
    }
}

fn proposal(
    work: &Rc<Work>,
    extension: &crate::extension_host::Extension,
    suggestion: ForegroundSuggestion,
    database: Option<Rc<PrivateDatabase>>,
) -> Result<Card, String> {
    let (schema, changes) = if suggestion.operations.is_empty() {
        (None, Vec::new())
    } else {
        let database = database.ok_or("private namespace is not declared")?;
        let (changes, _) = preview(&database, &suggestion.operations)?;
        (Some(database.schema.clone()), changes)
    };
    // Count the proposal and the reviewed row values against the in-memory
    // budget without retaining each full database snapshot on visible cards.
    let retained_bytes = serde_json::to_vec(&suggestion)
        .map_err(|e| e.to_string())?
        .len()
        + changes
            .iter()
            .flat_map(|change| [change.before.as_ref(), change.after.as_ref()])
            .flatten()
            .map(|row| serde_json::to_vec(row).map_or(MAX_RETAINED_BYTES, |bytes| bytes.len()))
            .sum::<usize>();
    Ok(Card {
        ticket: 0,
        extension: work.observer.id.clone(),
        name: extension.manifest().name.clone(),
        title: suggestion.title,
        subtitle: suggestion.subtitle,
        changes,
        can_open_page: extension.manifest().slots.contains(&Slot::ExtensionPage),
        key: suggestion.key,
        work: work.clone(),
        operations: suggestion.operations,
        schema,
        revoked: Rc::new(Cell::new(false)),
        retained_bytes,
    })
}

fn publish(mut card: Card) {
    if !card.current() {
        return;
    }
    state().update(|s| {
        if s.cards.iter().any(|existing| {
            existing.extension == card.extension
                && existing.work.receipt.event.id == card.work.receipt.event.id
                && existing.key == card.key
        }) {
            return;
        }
        s.next_ticket = s.next_ticket.wrapping_add(1);
        card.ticket = s.next_ticket;
        s.cards.push(card);
        while s.cards.len() > MAX_CARDS
            || s.cards.iter().map(|c| c.retained_bytes).sum::<usize>() > MAX_RETAINED_BYTES
        {
            s.cards.remove(0);
        }
    });
}

pub(crate) fn cards() -> Vec<Card> {
    state()
        .with(|s| s.cards.clone())
        .into_iter()
        .filter(Card::current)
        .collect()
}

pub(crate) fn card(ticket: u64) -> Option<Card> {
    state()
        .with(|s| s.cards.iter().find(|card| card.ticket == ticket).cloned())
        .filter(Card::current)
}

fn stale() -> String {
    crate::i18n::catalog::copy("This suggestion is no longer current.", "此建议已失效。").into()
}

pub(crate) fn dismiss(ticket: u64) -> Result<(), String> {
    untracked(|| {
        let card = card(ticket).ok_or_else(stale)?;
        state().update(|s| s.cards.retain(|card| card.ticket != ticket));
        audit(&card.extension, "foreground-dismissed");
        Ok(())
    })
}

pub(crate) fn accept(ticket: u64) -> Result<(), String> {
    untracked(|| {
        let card = card(ticket).ok_or_else(stale)?;
        let (database, next) = card.batch()?;
        // The complete checked proposal and its audit are one SQLite CAS.
        // Failed writes leave the card available for retry if still current.
        private_data::commit_with_audit(&card.extension, &database, &next, "foreground-applied")?;
        state().update(|s| s.cards.retain(|card| card.ticket != ticket));
        publications::storage_changed(&card.extension);
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_extensions::{ConfirmedRecordKind, Package};
    use nsh_engine::{Bundle, EngineConfig};
    use nsh_testing::Headless;

    async fn settled() {
        for _ in 0..100 {
            if state().with_untracked(|s| s.running.is_none() && s.pending.is_empty()) {
                return;
            }
            timer(std::time::Duration::from_millis(10)).await;
        }
        panic!("foreground event did not settle");
    }

    #[component]
    fn ForegroundProbe() -> impl IntoElement {
        crate::extension_host::db::open().unwrap();
        tasks::mark_root();
        watch();
        let status = signal("Waiting");
        spawn(async move {
            while !native_pages::handlers_ready() {
                timer(std::time::Duration::from_millis(10)).await;
            }
            let package = Package::from_source_json(br#"{
              "manifest":{"id":"foreground-probe","name":"Foreground probe","version":"1.0.0","api":"4","slots":[],
                "permissions":["observe-events"],"subscriptions":["record-confirmed"],
                "private_data":{"version":1,"tables":[{"name":"receipts","fields":[{"name":"day","type":"day"}],"indexes":[]}]}},
              "script":"export function onForegroundEvent(event) { return {suggestions:[{key:'remember',title:'Keep receipt',subtitle:'A local receipt',operations:[{type:'insert',table:'receipts',row:{id:event.id,values:{day:event.day}}}]}]}; }"}"#).unwrap();
            let schema = package.manifest.private_data.clone().unwrap();
            crate::extension_host::db::with(|db| {
                private_data::install(db, "foreground-probe", None, Some(&schema)).unwrap();
            })
            .unwrap();
            crate::extension_host::registry().set(crate::extension_host::Registry(vec![
                crate::extension_host::Extension {
                    granted: package.manifest.permissions.clone(),
                    package: Rc::new(package),
                    enabled: true,
                },
            ]));
            let load = || private_data::load("foreground-probe", &schema).unwrap();
            let payload = || ForegroundEventPayload::RecordConfirmed {
                kinds: vec![ConfirmedRecordKind::Weight],
                count: 1,
            };
            set_active(true);
            emit(payload(), || true);
            emit(payload(), || true);
            settled().await;
            let proposed = cards();
            assert_eq!(proposed.len(), 2);
            assert!(load().tables["receipts"].is_empty(), "handler never writes");
            accept(proposed[0].ticket).unwrap();
            assert_eq!(
                cards().len(),
                1,
                "unrelated inserts remain independently reviewable"
            );
            accept(proposed[1].ticket).unwrap();
            assert!(
                accept(proposed[0].ticket).is_err(),
                "accepted ticket is one-shot"
            );
            assert_eq!(load().tables["receipts"].len(), 2);

            // A conflicting insertion after preview cannot be reinterpreted.
            emit(payload(), || true);
            settled().await;
            let proposal = cards().pop().unwrap();
            let before = load();
            let next = before.transact(&proposal.operations).unwrap();
            private_data::commit("foreground-probe", &before, &next).unwrap();
            assert!(accept(proposal.ticket).is_err());
            assert_eq!(load().tables["receipts"].len(), 3);
            // Even a subsequently restored value cannot revive a stale card
            // between reactive publication turns.
            private_data::commit("foreground-probe", &next, &before).unwrap();
            assert!(accept(proposal.ticket).is_err());
            crate::extension_host::activity_changed();
            assert_eq!(load().tables["receipts"].len(), 2);

            // Undoing a native source revokes a pending result or existing card.
            let source = signal(true);
            emit(payload(), move || source.get());
            source.set(false);
            settled().await;
            assert!(cards().is_empty());
            source.set(true);
            assert!(cards().is_empty());
            emit(payload(), move || source.get());
            settled().await;
            let stale = cards().pop().unwrap().ticket;
            source.set(false);
            assert!(accept(stale).is_err());
            source.set(true);
            assert!(cards().is_empty(), "a revoked receipt cannot resurrect");

            emit(payload(), || true);
            set_active(false);
            set_active(true);
            settled().await;
            assert!(
                cards().is_empty(),
                "late result cannot survive background exit"
            );
            emit(payload(), || true);
            settled().await;
            let ticket = cards().pop().unwrap().ticket;
            reset();
            assert!(cards().is_empty());
            assert!(accept(ticket).is_err());

            emit(payload(), || true);
            settled().await;
            let ticket = cards().pop().unwrap().ticket;
            crate::extension_host::set_grants(
                &crate::extension_host::get("foreground-probe").unwrap(),
                &[Permission::ObserveEvents],
                false,
            )
            .unwrap();
            assert!(accept(ticket).is_err());
            assert!(cards().is_empty());
            emit(payload(), || true);
            settled().await;
            assert!(cards().is_empty());

            assert_eq!(load().tables["receipts"].len(), 2);
            let applied = crate::extension_host::db::with(|db| db.query_row(
                "SELECT count(*) FROM ext_audit WHERE ext='foreground-probe' AND event='foreground-applied'",
                [], |r| r.get::<_,i64>(0),
            ).unwrap()).unwrap();
            assert_eq!(applied, 2);
            status.set("Foreground receipt lifecycle checked");
        });
        text(move || status.get())
    }

    #[native_module("foreground/test")]
    fn native_test(registry: &mut Registry) {
        registry.register::<ForegroundProbe>();
    }

    #[test]
    fn foreground_proposals_are_review_only_scoped_and_one_shot() {
        let script = r#"
import { mount } from "nsh";
import { component } from "nsh:rt";
import { NativePages } from "naviwealth/native";
import { ForegroundProbe } from "foreground/test";
NativePages.setHandlerLoader(async ({module,entry,input}) => (await __nsh_import(module, []))[entry](input));
mount(() => component(ForegroundProbe, {}));
"#;
        let mut config = EngineConfig::new(Bundle::source(script.to_owned()));
        config.ui_sets = vec![crate::__nsh_native_module(), __nsh_native_module()];
        let mut app = Headless::start(config).unwrap();
        app.wait_for("Foreground receipt lifecycle checked")
            .unwrap();
    }
}
