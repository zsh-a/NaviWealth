//! Reactive native publications. Only typed facts, reminders and schedules are cached;
//! UI state and component lifecycle belong to NSH.
use crate::extension_host::{
    Activity, Extension, append_audit, audit_changed, bridge::native_pages, cash_flow, clock, get,
    inputs as ext_inputs, installed, revision, tasks, with_db,
};
use crate::features::finance::ledger;
mod cash;
pub(crate) use cash::{CashSource, cash_source};
use navi_extensions::{Fact, Inputs, Permission, Scope, SharedInput, Slot, Suggestion};
use navi_finance::{
    account::{Account, AccountKind},
    journal,
    repository::BalanceCheck,
};
use navi_health::meal::Day;
use nsh_core::prelude::*;
use std::{collections::HashSet, sync::Arc};

// Keep the cache key cheap. Only a granted suggestion handler receives balances,
// never the underlying postings, and only on a new snapshot.
#[derive(Clone)]
struct Funding {
    journal: Arc<Vec<journal::Transaction>>,
    archived: Arc<Vec<Account>>,
    checks: Arc<Vec<BalanceCheck>>,
    day: jiff::civil::Date,
}

impl PartialEq for Funding {
    fn eq(&self, other: &Self) -> bool {
        self.day == other.day
            && Arc::ptr_eq(&self.journal, &other.journal)
            && Arc::ptr_eq(&self.archived, &other.archived)
            && Arc::ptr_eq(&self.checks, &other.checks)
    }
}

impl Funding {
    fn for_slot(owner: &Extension, slot: Slot) -> Option<Self> {
        (slot == Slot::TodaySuggestions
            && !cash::sharing(owner)
            && owner.granted.contains(&Permission::ReadPortfolio))
        .then(|| Self {
            journal: ledger::transactions_snapshot(),
            archived: ledger::archived_accounts(),
            checks: ledger::checks_snapshot(),
            day: clock::today().0,
        })
    }

    fn accounts(&self) -> Vec<serde_json::Value> {
        let Ok(balances) =
            journal::own_balances_checked(self.journal.iter().filter(|t| t.at.date() <= self.day))
        else {
            return vec![];
        };
        let dates = navi_finance::assets::balance_dates(&self.journal, &self.checks, self.day);
        dates
            .into_iter()
            .filter(|(account, _)| {
                account.kind() == AccountKind::Assets
                    && account.is_cash()
                    && !self.archived.contains(account)
            })
            .take(128)
            .map(|(account, checked_day)| {
                let balance = balances.get(account).copied().unwrap_or_default();
                serde_json::json!({
                    "id": account.as_str(),
                    "currency": account.currency().code(),
                    "balance_minor": balance.to_string(),
                    "checked_day": checked_day.to_string()
                })
            })
            .collect()
    }
}

#[derive(Clone, PartialEq)]
struct Publication {
    owner: String,
    owner_snapshot: Extension,
    slot: Slot,
    scope: Scope,
    revision: (u64, u64),
    inputs: Inputs,
    funding: Option<Funding>,
    plan_accounts: Option<Arc<Vec<Account>>>,
    pending: bool,
    failed: bool,
    facts: Vec<Fact>,
    suggestions: Vec<Suggestion>,
    schedule: Option<cash::Schedule>,
}
#[derive(Clone, Default, PartialEq)]
struct Publications(Vec<Publication>);
fn cache() -> Signal<Publications> {
    global::<Publications>()
}
// The publisher sees only authorized IDs. A rename can still affect a
// schedule that references a bank with no transactions in the read window.
fn plan_accounts(owner: &Extension, slot: Slot) -> Option<Arc<Vec<Account>>> {
    (slot == Slot::TodaySuggestions && cash::sharing(owner)).then(ledger::accounts_snapshot)
}

fn key_matches(
    entry: &Publication,
    owner: &Extension,
    slot: Slot,
    scope: &Scope,
    inputs: &Inputs,
) -> bool {
    entry.owner == owner.manifest().id
        && &entry.owner_snapshot == owner
        && entry.slot == slot
        && &entry.scope == scope
        && entry.revision == revision(&entry.owner)
        && &entry.inputs == inputs
        && entry.funding == Funding::for_slot(owner, slot)
        && entry.plan_accounts == plan_accounts(owner, slot)
}
fn permitted(owner: &Extension, slot: Slot) -> bool {
    owner.enabled
        && owner.manifest().slots.contains(&slot)
        && match slot {
            Slot::TodayCards | Slot::ReviewSections => {
                owner.granted.contains(&Permission::PublishFacts)
            }
            Slot::TodaySuggestions => true,
            _ => false,
        }
}
pub(in crate::extension_host) fn clear(id: &str) {
    cache().update(|c| c.0.retain(|p| p.owner != id));
}
pub(in crate::extension_host) fn forget_inputs(id: &str) {
    clear(id);
}
pub(in crate::extension_host) fn reset() {
    cache().set(Publications::default());
    global::<StorageVersions>().set(StorageVersions::default());
}
#[derive(Clone, Default, PartialEq)]
struct StorageVersions(std::collections::HashMap<String, u64>);

pub(in crate::extension_host) fn observe_storage(id: &str) {
    global::<StorageVersions>().with(|v| v.0.get(id).copied());
}
pub(in crate::extension_host) fn storage_version(id: String) -> Memo<u64> {
    computed(move || {
        global::<StorageVersions>().with(|v| v.0.get(&id).copied().unwrap_or_default())
    })
}

pub fn storage_changed(id: &str) {
    crate::extension_host::queries::query_sources::changed(id);
    global::<StorageVersions>().update(|v| *v.0.entry(id.to_owned()).or_default() += 1);
    clear(id);
    audit_changed();
}

pub fn request_slot(slot: Slot, scope: Scope, only: Option<&str>) {
    if !native_pages::handlers_ready()
        || !matches!(
            slot,
            Slot::TodayCards | Slot::ReviewSections | Slot::TodaySuggestions
        )
    {
        return;
    }
    // A slot can aggregate multiple owners. A single mounted view instead
    // observes storage_version for just its own namespace.
    global::<StorageVersions>().with(|_| ());
    for owner in installed()
        .into_iter()
        .filter(|owner| permitted(owner, slot) && only.is_none_or(|id| owner.manifest().id == id))
    {
        let Ok(inputs) = ext_inputs::build(owner.manifest(), &owner.granted, scope.clone()) else {
            continue;
        };
        if cache().with(|c| {
            c.0.iter()
                .any(|entry| key_matches(entry, &owner, slot, &scope, &inputs))
        }) {
            continue;
        }
        let id = owner.manifest().id.clone();
        let mut entry = Publication {
            owner: id.clone(),
            owner_snapshot: owner.clone(),
            slot,
            scope: scope.clone(),
            revision: revision(&id),
            inputs: inputs.clone(),
            funding: Funding::for_slot(&owner, slot),
            plan_accounts: plan_accounts(&owner, slot),
            pending: true,
            failed: false,
            facts: vec![],
            suggestions: vec![],
            schedule: None,
        };
        cache().update(|c| {
            if slot == Slot::TodaySuggestions
                && let Some(previous) = c.0.iter().find(|p| {
                    p.owner == id
                        && p.slot == slot
                        && p.owner_snapshot == owner
                        && p.revision == entry.revision
                        && p.inputs.today == inputs.today
                        && p.inputs.storage == inputs.storage
                        && !p.failed
                })
            {
                entry.suggestions = previous.suggestions.clone();
            }
            c.0.retain(|p| p.owner != id || p.slot != slot);
            c.0.push(entry.clone());
        });
        tasks::spawn_app(async move {
            let handler = if slot == Slot::TodaySuggestions {
                "readSuggestions"
            } else {
                "readFacts"
            };
            let mut data = native_pages::data_value(&owner, &inputs);
            if let Some(snapshot) = entry.funding.clone() {
                let balances = blocking(move || snapshot.accounts()).await;
                // A permission or scope change during calculation invalidates this job.
                if !cache().with(|c| c.0.contains(&entry)) || get(&id).as_ref() != Some(&owner) {
                    return;
                }
                if let Ok(accounts) = balances {
                    data["funding"] = serde_json::Value::Array(accounts);
                }
            }
            let output = native_pages::call_handler(&owner, handler, data).await;
            let current = get(&id)
                .filter(|current| {
                    permitted(current, slot)
                        && current == &entry.owner_snapshot
                        && Funding::for_slot(current, slot) == entry.funding
                        && plan_accounts(current, slot) == entry.plan_accounts
                        && revision(&id) == entry.revision
                })
                .and_then(|current| {
                    ext_inputs::build(current.manifest(), &current.granted, entry.scope.clone())
                        .ok()
                });
            if current.as_ref() != Some(&inputs) {
                return;
            }
            let mut settled = entry.clone();
            settled.pending = false;
            let checked = output.and_then(|value| {
                if slot == Slot::TodaySuggestions {
                    let items: Vec<Suggestion> = if cash::sharing(&owner) {
                        let (schedule, items) = cash::publication(
                            value,
                            &inputs.today,
                            &ledger::account_references()?,
                        )?;
                        settled.schedule = Some(schedule);
                        items
                    } else {
                        serde_json::from_value(value).map_err(|error| error.to_string())?
                    };
                    if !valid_suggestions(&owner, &items) {
                        return Err("invalid suggestion publication".into());
                    }
                    settled.suggestions = items;
                } else {
                    let items: Vec<Fact> =
                        serde_json::from_value(value).map_err(|error| error.to_string())?;
                    if !valid_facts(&owner, &items) {
                        return Err("invalid fact publication".into());
                    }
                    settled.facts = items;
                }
                Ok(())
            });
            if let Err(error) = checked {
                settled.failed = true;
                log::warn!("extension {id} {handler}: {error}");
            }
            cache().update(|c| {
                if let Some(p) = c.0.iter_mut().find(|p| **p == entry) {
                    *p = settled;
                }
            });
        });
    }
}
fn valid_facts(owner: &Extension, facts: &[Fact]) -> bool {
    facts.len() <= 64
        && facts.iter().enumerate().all(|(i, f)| {
            !f.id.is_empty()
                && f.id.len() <= 40
                && f.id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                && !f.label.trim().is_empty()
                && f.label.chars().count() <= 80
                && (-navi_extensions::MAX_SAFE_INTEGER..=navi_extensions::MAX_SAFE_INTEGER)
                    .contains(&f.value)
                && !facts[..i].iter().any(|prev| prev.id == f.id)
                && ((owner.manifest().record_kinds.is_empty()
                    && !owner.manifest().owner_defined_kinds)
                    || !f.id.starts_with("event-"))
        })
}
fn valid_suggestions(owner: &Extension, items: &[Suggestion]) -> bool {
    items.len() <= 12
        && items.iter().enumerate().all(|(i, s)| {
            let valid_key = |key: &str| {
                !key.is_empty() && key.len() <= 120 && !key.chars().any(char::is_control)
            };
            valid_key(&s.key)
                && s.route
                    .as_deref()
                    .is_none_or(|route| owner.manifest().route(route, &s.route_params()).is_ok())
                && s.covers.len() <= 64
                && s.covers.iter().all(|k| valid_key(k))
                && !s.title.trim().is_empty()
                && s.title.chars().count() <= 160
                && s.subtitle.chars().count() <= 160
                && !items[..i].iter().any(|old| old.key == s.key)
        })
}
fn available(p: &Publication) -> Option<Extension> {
    let owner = get(&p.owner).filter(|owner| {
        permitted(owner, p.slot) && owner == &p.owner_snapshot && revision(&p.owner) == p.revision
    })?;
    let current = ext_inputs::with_shared(
        owner.manifest(),
        &owner.granted,
        p.scope.clone(),
        p.inputs.shared.clone(),
    )
    .ok()?;
    (current == p.inputs
        && Funding::for_slot(&owner, p.slot) == p.funding
        && plan_accounts(&owner, p.slot) == p.plan_accounts)
        .then_some(owner)
}
pub(in crate::extension_host) fn published_facts_checked(
    id: &str,
    scope: &Scope,
    expected: &[SharedInput],
) -> Option<Vec<Fact>> {
    cache().with(|c| {
        c.0.iter()
            .find(|p| {
                p.owner == id
                    && &p.scope == scope
                    && p.slot != Slot::TodaySuggestions
                    && !p.pending
                    && !p.failed
                    && p.inputs.shared == expected
                    && available(p).is_some()
            })
            .map(|p| p.facts.clone())
    })
}
pub(in crate::extension_host) fn published_facts(
    id: &str,
    scope: &Scope,
    expected: &[SharedInput],
) -> Vec<Fact> {
    published_facts_checked(id, scope, expected).unwrap_or_default()
}
// A single live publisher can contribute the two parts of a reserve.
// Never add competing forecasts for the same month's payments together.
pub(crate) fn budget_reserve() -> (i128, i128) {
    cache().with(|c| {
        let mut providers = c.0.iter().filter_map(|p| {
            if p.slot != Slot::TodayCards || p.scope != Scope::Today || p.pending || p.failed {
                return None;
            }
            let amount = |id: &str| {
                p.facts
                    .iter()
                    .find(|f| {
                        f.id == id && f.value >= 0 && f.unit == navi_extensions::FactUnit::CnyMinor
                    })
                    .map(|f| i128::from(f.value))
            };
            let pair = (amount("budget-reserve")?, amount("budget-paid-today")?);
            let owner = available(p)?;
            (owner.granted.contains(&Permission::ReadFinance)
                && owner.granted.contains(&Permission::PublishFacts))
            .then_some(pair)
        });
        match (providers.next(), providers.next()) {
            (Some(pair), None) => pair,
            _ => (0, 0),
        }
    })
}

fn facts_for(scope: Option<&Scope>) -> Vec<(String, String, Fact)> {
    let mut out = Vec::new();
    cache().with(|c| {
        for slot in [Slot::TodayCards, Slot::ReviewSections] {
            for entry in c.0.iter().filter(|p| {
                p.slot == slot && !p.pending && !p.failed && scope.is_none_or(|s| s == &p.scope)
            }) {
                if let Some(owner) = available(entry) {
                    for f in &entry.facts {
                        out.retain(|(id, _, old): &(String, String, Fact)| {
                            id != &entry.owner || old.id != f.id
                        });
                        out.push((
                            entry.owner.clone(),
                            owner.manifest().name.clone(),
                            f.clone(),
                        ));
                    }
                }
            }
        }
    });
    out
}
pub fn facts() -> Vec<(String, String, Fact)> {
    facts_for(None)
}
pub fn facts_for_period(from: Day, to: Day) -> Vec<(String, String, Fact)> {
    let scope = Scope::Review {
        from: from.to_string(),
        to: to.to_string(),
    };
    request_slot(Slot::ReviewSections, scope.clone(), None);
    facts_for(Some(&scope))
}
#[derive(Clone, PartialEq)]
pub(crate) struct ReadingFactState {
    owner: String,
    revision: (u64, u64),
    scope: Scope,
    pending: bool,
    facts: Vec<Fact>,
}
pub(crate) fn reading_fact_state() -> Vec<ReadingFactState> {
    cache().with(|c| {
        c.0.iter()
            .filter(|p| p.slot == Slot::ReviewSections)
            .map(|p| ReadingFactState {
                owner: p.owner.clone(),
                revision: p.revision,
                scope: p.scope.clone(),
                pending: p.pending,
                facts: p.facts.clone(),
            })
            .collect()
    })
}
pub fn review_pending(from: Day, to: Day) -> bool {
    let scope = Scope::Review {
        from: from.to_string(),
        to: to.to_string(),
    };
    request_slot(Slot::ReviewSections, scope.clone(), None);
    cache().with(|c| {
        c.0.iter().any(|p| {
            p.pending
                && p.slot == Slot::ReviewSections
                && p.scope == scope
                && available(p).is_some()
        })
    })
}
#[derive(Default)]
pub(crate) struct Suggestions {
    pub published: Vec<(String, String, Suggestion)>,
    pub cash: Vec<cash_flow::Notice>,
}

pub(crate) fn suggestions() -> Suggestions {
    global::<Activity>().with(|_| ());
    let Ok(mut hidden) = with_db(|c| {
        let mut q = c.prepare("SELECT ext,key FROM ext_dismissals")?;
        q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<HashSet<_>>>()
    }) else {
        return Suggestions::default();
    };
    let cash = cash_flow::visible_notices(&mut hidden);
    let published = cache().with(|c| {
        c.0.iter()
            .filter(|p| p.slot == Slot::TodaySuggestions && !p.failed)
            .filter_map(|p| available(p).map(|owner| (p, owner)))
            .flat_map(|(p, owner)| {
                p.suggestions
                    .iter()
                    .filter(|s| !hidden.contains(&(p.owner.clone(), s.key.clone())))
                    .map(move |s| (p.owner.clone(), owner.manifest().name.clone(), s.clone()))
            })
            .collect()
    });
    Suggestions { published, cash }
}
pub fn dismiss_suggestion(id: &str, key: &str) -> Result<(), String> {
    let (_, _, item) = untracked(suggestions)
        .published
        .into_iter()
        .find(|(owner, _, item)| owner == id && item.key == key)
        .ok_or("Suggestion is no longer available")?;
    let mut keys = item.covers;
    keys.push(item.key);
    dismiss(&[(id, &keys)])
}

pub(crate) fn dismiss(groups: &[(&str, &[String])]) -> Result<(), String> {
    with_db(|c| {
        let tx = c.unchecked_transaction()?;
        for &(id, keys) in groups {
            for occurrence in keys {
                tx.execute(
                    "INSERT OR REPLACE INTO ext_dismissals VALUES(?1,?2,?3)",
                    rusqlite::params![id, occurrence, clock::now_ms()],
                )?;
            }
            tx.execute("DELETE FROM ext_dismissals WHERE ext=?1 AND rowid NOT IN (SELECT rowid FROM ext_dismissals WHERE ext=?1 ORDER BY rowid DESC LIMIT 128)",[id])?;
            append_audit(&tx, id, "suggestion-dismissed")?;
        }
        tx.commit()
    })?;
    audit_changed();
    Ok(())
}
