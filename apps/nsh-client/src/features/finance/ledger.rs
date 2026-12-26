//! Thin reactive adapter over finance's confirmed ledger repository.
//! SQLite commits before a signal changes. Failure never looks like a save.

use crate::features::records::attachments;
use navi_finance::{
    account::{Account, AccountPurpose},
    journal::Transaction,
    plans::{self, Plan, Plans},
    repository,
};
use nsh_core::prelude::*;
use std::{
    collections::BTreeMap,
    sync::Arc,
    time::{Duration, Instant},
};

use crate::{
    features::dining,
    infrastructure::{database as db, diagnostics},
};

pub fn refund_links(id: &str) -> Result<Vec<(String, String)>, String> {
    db::with(|c| navi_finance::import::refunds::links(c, id))
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())
}

pub fn payment_proof(
    id: &str,
) -> Result<Option<navi_finance::import::receipts::proof::Proof>, String> {
    db::with(|c| navi_finance::import::receipts::proof::get(c, id))
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())
}

pub fn linked_receipts(id: &str) -> Result<Vec<navi_finance::statement::Report>, String> {
    db::with(|c| navi_finance::import::receipts::linked(c, id))
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())
}

// Each slice publishes its own immutable snapshot. Readers share the rows;
// writers use Arc::make_mut only when a committed change touches that slice.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct Ledger {
    budget: Option<i64>,
    transactions: Arc<Vec<Transaction>>,
    accounts: Arc<Vec<Account>>,
    archived: Arc<Vec<Account>>,
    purposes: Arc<BTreeMap<Account, AccountPurpose>>,
    plans: Arc<Plans>,
    checks: Arc<Vec<repository::BalanceCheck>>,
    holdings: Arc<navi_finance::holdings::Book>,
    rates: Arc<Vec<navi_finance::currency::FxRate>>,
}
macro_rules! slice {
    ($name:ident, $ty:ty, $snapshot:ident) => {
        #[derive(Clone, Default)]
        struct $name(Arc<$ty>);
        pub fn $snapshot() -> Arc<$ty> {
            global::<$name>().with(|s| s.0.clone())
        }
    };
}
slice!(Transactions, Vec<Transaction>, transactions_snapshot);
slice!(Accounts, Vec<Account>, accounts_snapshot);
#[derive(Clone, Default)]
struct AccountReferences(std::cell::OnceCell<Result<BTreeMap<Account, String>, String>>);
slice!(ArchivedAccounts, Vec<Account>, archived_accounts);
slice!(Purposes, BTreeMap<Account,AccountPurpose>, purposes_snapshot);
slice!(AccountPlans, Plans, plans_snapshot);
slice!(Checks, Vec<repository::BalanceCheck>, checks_snapshot);
slice!(Holdings, navi_finance::holdings::Book, holdings_snapshot);
slice!(Rates, Vec<navi_finance::currency::FxRate>, rates_snapshot);

#[derive(Clone, Default, PartialEq)]
struct Budget(Option<i64>);

pub fn monthly_budget() -> Option<i64> {
    global::<Budget>().with(|b| b.0)
}

pub(crate) fn publish_budget(value: Option<i64>) {
    if untracked(monthly_budget) != value {
        global::<Budget>().set(Budget(value));
    }
}

pub(crate) fn write_budget(
    tx: &rusqlite::Transaction<'_>,
    value: Option<i64>,
) -> Result<(), String> {
    use crate::features::goals::{Native, sync_native};
    let before = repository::monthly_budget(tx).map_err(|e| e.to_string())?;
    repository::set_monthly_budget(tx, value).map_err(|e| e.to_string())?;
    sync_native(tx, Native::Budget, before, value)
}

pub fn set_monthly_budget(value: Option<i64>) -> Result<(), String> {
    db::with(|c| -> Result<(), String> {
        let tx = c.unchecked_transaction().map_err(|e| e.to_string())?;
        write_budget(&tx, value)?;
        tx.commit().map_err(|e| e.to_string())
    })
    .and_then(Result::ok)
    .ok_or_else(|| crate::i18n::s().error_transaction_storage.to_owned())?;
    publish_budget(value);
    Ok(())
}

fn snapshot() -> Ledger {
    untracked(|| Ledger {
        budget: monthly_budget(),
        transactions: transactions_snapshot(),
        accounts: accounts_snapshot(),
        archived: archived_accounts(),
        purposes: purposes_snapshot(),
        plans: plans_snapshot(),
        checks: checks_snapshot(),
        holdings: holdings_snapshot(),
        rates: rates_snapshot(),
    })
}
fn publish(next: Ledger) {
    // global() deliberately notifies on every write. Compare before writing,
    // and batch so a trade/rename/restore is observed as one committed snapshot.
    macro_rules! write {
        ($slice:ident, $field:ident) => {
            let signal = global::<$slice>();
            if signal
                .with_untracked(|old| !Arc::ptr_eq(&old.0, &next.$field) && *old.0 != *next.$field)
            {
                signal.set($slice(next.$field));
            }
        };
    }
    batch(|| {
        publish_budget(next.budget);
        write!(Transactions, transactions);
        // Loading a backup can replace references even when every display
        // name is unchanged. Ordinary journal edits reuse the same Arc.
        if global::<Accounts>().with_untracked(|old| !Arc::ptr_eq(&old.0, &next.accounts)) {
            global::<AccountReferences>().set(AccountReferences::default());
        }
        write!(Accounts, accounts);
        write!(ArchivedAccounts, archived);
        write!(Purposes, purposes);
        write!(AccountPlans, plans);
        write!(Checks, checks);
        write!(Holdings, holdings);
        write!(Rates, rates);
    });
}
fn update(f: impl FnOnce(&mut Ledger)) {
    let mut next = snapshot();
    f(&mut next);
    publish(next);
}

fn observe_slow(reason: &'static str, started: Instant) {
    let elapsed = started.elapsed();
    if elapsed > Duration::from_millis(100) {
        diagnostics::observe("database", "success", reason, Some(elapsed));
    }
}

pub fn load() -> Result<(), String> {
    let started = Instant::now();
    let publish = db::with(read_ledger).ok_or("the database is not open")??;
    publish();
    observe_slow("database.finance_load_slow", started);
    Ok(())
}

/// Prepared on a storage worker during application boot. All repository
/// validation occurs before the mirror is published.
pub(crate) fn read_ledger(c: &rusqlite::Connection) -> Result<impl FnOnce() + use<>, String> {
    read_snapshot(c, true)
}

/// A live database already has its defaults. Do not open another transaction
/// while projecting a batch that is still subject to receipt validation.
pub(crate) fn project_ledger(
    tx: &rusqlite::Transaction<'_>,
) -> Result<impl FnOnce() + use<>, String> {
    read_snapshot(tx, false)
}

fn read_snapshot(
    c: &rusqlite::Connection,
    initialize: bool,
) -> Result<impl FnOnce() + use<>, String> {
    let (loaded, quotes) = (|| -> Result<_, repository::Error> {
        // Validate first: opening a damaged journal must not mutate it.
        let (entries, book) = repository::validated_ledger(c)?;
        if initialize {
            repository::ensure_defaults(c)?;
        }
        let quotes = navi_finance::market::load(c)
            .map_err(|_| repository::Error::Invalid("market quotes"))?;
        Ok((
            Ledger {
                budget: repository::monthly_budget(c)?,
                rates: navi_finance::currency::rates(c)
                    .map_err(|_| repository::Error::Invalid("exchange rates"))?
                    .into(),
                transactions: entries.into(),
                accounts: repository::accounts(c)?.into(),
                archived: repository::archived_accounts(c)?.into(),
                purposes: repository::account_purposes(c)?.into(),
                plans: plans::load(c)?.into(),
                checks: repository::balance_checks(c)?.into(),
                holdings: navi_finance::market::valued_book_with_quotes(c, book, &quotes)
                    .map_err(|_| repository::Error::Invalid("market quotes"))?
                    .into(),
            },
            quotes,
        ))
    })()
    .map_err(|error| {
        log::error!("finance: cannot load ledger: {error}");
        error.to_string()
    })?;
    Ok(move || {
        batch(|| {
            publish(loaded);
            super::market::publish_loaded(quotes);
        })
    })
}

/// Publish only the two ledger slices affected by prices and FX.
pub(crate) fn publish_prices(
    book: navi_finance::holdings::Book,
    rates: Vec<navi_finance::currency::FxRate>,
) {
    update(|ledger| {
        ledger.holdings = book.into();
        ledger.rates = rates.into();
    });
}

/// Ledger snapshots are ordered by (time, id) on load and after edits.
/// An inclusive calendar interval maps to a half-open range of row indexes.
pub(crate) fn transaction_range(
    rows: &[Transaction],
    first: jiff::civil::Date,
    last: jiff::civil::Date,
) -> std::ops::Range<usize> {
    let start = rows.partition_point(|row| row.at.date() < first);
    let end = rows.partition_point(|row| row.at.date() <= last);
    start..end.max(start)
}

pub fn account_purpose(own: &Account) -> Option<AccountPurpose> {
    purposes_snapshot().get(own).copied()
}

/// Keep the account mirror as the invalidation boundary, not every journal update.
pub(crate) fn account_references() -> Result<BTreeMap<Account, String>, String> {
    global::<AccountReferences>().with(|index| {
        index
            .0
            .get_or_init(|| {
                db::with(repository::account_references)
                    .ok_or("database unavailable")?
                    .map_err(|error| error.to_string())
            })
            .clone()
    })
}

pub fn active_accounts() -> Vec<Account> {
    let archived = archived_accounts();
    accounts_snapshot()
        .iter()
        .filter(|a| archived.binary_search(a).is_err())
        .cloned()
        .collect()
}

pub fn set_account_archived(own: &Account, archived: bool) -> Result<(), repository::Error> {
    let changed_review = db::with(|c| repository::set_account_archived(c, own, archived))
        .ok_or(repository::Error::Invalid("database unavailable"))??;
    batch(|| {
        update(|s| {
            let accounts = Arc::make_mut(&mut s.archived);
            match (accounts.binary_search(own), archived) {
                (Err(i), true) => accounts.insert(i, own.clone()),
                (Ok(i), false) => {
                    accounts.remove(i);
                }
                _ => {}
            }
        });
        if let Some(draft) = changed_review {
            crate::features::import::statement_import::publish_review(draft);
        }
    });
    Ok(())
}

pub(crate) fn store_rates(rates: &[navi_finance::currency::FxRate]) -> Result<usize, String> {
    let changed = db::with(|c| navi_finance::currency::save_rates(c, rates))
        .ok_or("database unavailable")?
        .map_err(|error| error.to_string())?;
    if changed > 0 {
        crate::features::finance::history::invalidate();
    }
    Ok(changed)
}

fn reflect(saved: navi_finance::holdings::store::Saved) {
    let started = Instant::now();
    let book = db::with(|c| navi_finance::market::valued_book(c, saved.book.clone()))
        .and_then(Result::ok)
        .unwrap_or(saved.book);
    batch(|| {
        update(|s| {
            s.holdings = book.into();
            s.transactions = saved.entries.into();
            s.accounts = saved.accounts.into();
        });
        crate::features::finance::market::provenance_changed();
    });
    observe_slow("database.finance_reflect_slow", started);
}

/// Capture and import receipts identify exactly which finance slices changed.
/// Plain spending and balance checks update their rows without re-reading the
/// journal. Trade replay can rewrite historic postings and quotes; read only
/// those authoritative slices (never the unrelated health or FX stores).
#[derive(Default)]
pub(crate) struct LedgerChanges {
    pub entries: Vec<Transaction>,
    pub checks: Vec<repository::BalanceCheck>,
    pub accounts: Vec<Account>,
    pub trades: bool,
    pub quotes: bool,
}

impl LedgerChanges {
    pub fn reflect(self, adding: bool) -> bool {
        if self.entries.is_empty()
            && self.checks.is_empty()
            && self.accounts.is_empty()
            && !self.trades
            && !self.quotes
        {
            return true;
        }
        let read = db::with(|c| -> Result<_, String> {
            let replayed = self
                .trades
                .then(|| repository::transactions(c))
                .transpose()
                .map_err(|e| e.to_string())?;
            let book = (self.trades || self.quotes)
                .then(|| {
                    let book = navi_finance::holdings::store::load(c).map_err(|e| e.to_string())?;
                    navi_finance::market::valued_book(c, book).map_err(|e| e.to_string())
                })
                .transpose()?;
            let purposes = (!self.accounts.is_empty())
                .then(|| repository::account_purposes(c))
                .transpose()
                .map_err(|e| e.to_string())?;
            Ok((replayed, book, purposes))
        });
        let Some(Ok((replayed, book, purposes))) = read else {
            log::error!("finance: committed batch slices could not refresh");
            return false;
        };
        batch(|| {
            update(|ledger| {
                if let Some(entries) = replayed {
                    ledger.transactions = entries.into();
                } else if !self.entries.is_empty() {
                    let ids: std::collections::HashSet<_> =
                        self.entries.iter().map(|t| t.id.as_str()).collect();
                    let rows = Arc::make_mut(&mut ledger.transactions);
                    rows.retain(|t| !ids.contains(t.id.as_str()));
                    if adding {
                        rows.extend(self.entries);
                        rows.sort_by(|a, b| a.at.cmp(&b.at).then(a.id.cmp(&b.id)));
                    }
                }
                if !self.checks.is_empty() {
                    let ids: std::collections::HashSet<_> =
                        self.checks.iter().map(|c| c.id.as_str()).collect();
                    let rows = Arc::make_mut(&mut ledger.checks);
                    rows.retain(|c| !ids.contains(c.id.as_str()));
                    if adding {
                        rows.extend(self.checks);
                        rows.sort_by(|a, b| a.checked_at.cmp(&b.checked_at).then(a.id.cmp(&b.id)));
                    }
                }
                if !self.accounts.is_empty() {
                    if !adding {
                        Arc::make_mut(&mut ledger.archived).retain(|a| !self.accounts.contains(a));
                    }
                    let rows = Arc::make_mut(&mut ledger.accounts);
                    rows.retain(|a| !self.accounts.contains(a));
                    if adding {
                        rows.extend(self.accounts);
                        rows.sort();
                    }
                }
                if let Some(purposes) = purposes {
                    ledger.purposes = purposes.into();
                }
                if let Some(book) = book {
                    ledger.holdings = book.into();
                }
            });
            if self.trades || self.quotes {
                crate::features::finance::market::provenance_changed();
            }
        });
        true
    }
}
/// Imports can create account definitions, while Undo retains those definitions.
pub(crate) fn reflect_import(entries: &[Transaction], adding: bool) -> bool {
    let accounts = if adding {
        let Some(Ok(accounts)) = db::with(repository::accounts) else {
            log::error!("finance: committed import accounts could not refresh");
            return false;
        };
        let previous = untracked(accounts_snapshot);
        accounts
            .into_iter()
            .filter(|account| !previous.contains(account))
            .collect()
    } else {
        Vec::new()
    };
    LedgerChanges {
        entries: entries.to_vec(),
        accounts,
        ..Default::default()
    }
    .reflect(adding)
}

/// Record a trade without changing an existing security's quote binding.
pub fn add_trade(
    security: Option<&navi_finance::holdings::Security>,
    trade: &navi_finance::holdings::Trade,
) -> Result<(), navi_finance::holdings::Error> {
    add_trade_bound(security, trade, None)
}

/// A new listing is first materialized in the same transaction as its trade.
pub fn add_trade_bound(
    security: Option<&navi_finance::holdings::Security>,
    trade: &navi_finance::holdings::Trade,
    binding: Option<&navi_finance::catalog::SecurityBinding>,
) -> Result<(), navi_finance::holdings::Error> {
    let saved = db::with(|c| {
        navi_finance::holdings::store::add_trade_bound(
            c,
            security,
            trade,
            crate::infrastructure::clock::today().0,
            binding,
        )
    })
    .ok_or(navi_finance::holdings::Error::Invalid)??;
    reflect(saved);
    if let Some(binding) = binding {
        super::history::binding_changed(&binding.security);
        super::catalog::watchlist_changed();
    }
    {
        let expected = trade.clone();
        crate::extension_host::runtime::emissions::holding(
            navi_extensions::HoldingChange::Add,
            move || holdings_snapshot().trades.contains(&expected),
        );
    }
    Ok(())
}
pub fn remove_trade(id: &str) -> Result<Vec<String>, navi_finance::holdings::Error> {
    let (saved, files) = db::with(|c| -> Result<_, navi_finance::holdings::Error> {
        let tx = c.unchecked_transaction()?;
        let files = attachments::read(&tx, "transaction", &format!("trade:{id}"))?;
        let saved = navi_finance::holdings::store::remove_trade_in_transaction(&tx, id)?;
        tx.commit()?;
        Ok((saved, files))
    })
    .ok_or(navi_finance::holdings::Error::Invalid)??;
    reflect(saved);
    {
        let id = id.to_owned();
        crate::extension_host::runtime::emissions::holding(
            navi_extensions::HoldingChange::Delete,
            move || {
                !holdings_snapshot()
                    .trades
                    .iter()
                    .any(|trade| trade.id == id)
            },
        );
    }
    Ok(files)
}
pub fn update_trade(
    trade: &navi_finance::holdings::Trade,
) -> Result<(), navi_finance::holdings::Error> {
    let saved = db::with(|c| {
        navi_finance::holdings::store::update_trade(
            c,
            trade,
            crate::infrastructure::clock::today().0,
        )
    })
    .ok_or(navi_finance::holdings::Error::Invalid)??;
    reflect(saved);
    {
        let expected = trade.clone();
        crate::extension_host::runtime::emissions::holding(
            navi_extensions::HoldingChange::Edit,
            move || holdings_snapshot().trades.contains(&expected),
        );
    }
    Ok(())
}
pub fn restore_trade(
    trade: &navi_finance::holdings::Trade,
    files: &[String],
) -> Result<(), navi_finance::holdings::Error> {
    let saved = db::with(|c| -> Result<_, navi_finance::holdings::Error> {
        let tx = c.unchecked_transaction()?;
        let saved = navi_finance::holdings::store::restore_trade_in_transaction(
            &tx,
            trade,
            crate::infrastructure::clock::today().0,
        )?;
        attachments::replace(&tx, "transaction", &format!("trade:{}", trade.id), files)?;
        tx.commit()?;
        Ok(saved)
    })
    .ok_or(navi_finance::holdings::Error::Invalid)??;
    reflect(saved);
    Ok(())
}
pub fn rename_security(id: &str, name: &str) -> Result<(), navi_finance::holdings::Error> {
    let saved = db::with(|c| navi_finance::holdings::store::rename_security(c, id, name))
        .ok_or(navi_finance::holdings::Error::Invalid)??;
    reflect(saved);
    if let Some(expected) = holdings_snapshot()
        .securities
        .iter()
        .find(|s| s.id == id)
        .cloned()
    {
        crate::extension_host::runtime::emissions::holding(
            navi_extensions::HoldingChange::Edit,
            move || holdings_snapshot().securities.contains(&expected),
        );
    }
    Ok(())
}
pub fn set_quote(
    quote: &navi_finance::holdings::Quote,
) -> Result<(), navi_finance::holdings::Error> {
    let saved = db::with(|c| {
        navi_finance::holdings::store::set_quote(c, quote, crate::infrastructure::clock::today().0)
    })
    .ok_or(navi_finance::holdings::Error::Invalid)??;
    reflect(saved);
    {
        let expected = quote.clone();
        crate::extension_host::runtime::emissions::record(
            navi_extensions::ConfirmedRecordKind::Price,
            move || manual_quotes_for(&expected.security).contains(&expected),
        );
    }
    Ok(())
}
pub fn remove_quote(
    quote: &navi_finance::holdings::Quote,
) -> Result<(), navi_finance::holdings::Error> {
    let saved = db::with(|c| navi_finance::holdings::store::remove_quote(c, quote))
        .ok_or(navi_finance::holdings::Error::Invalid)??;
    reflect(saved);
    Ok(())
}
pub fn manual_quotes_for(security: &str) -> Vec<navi_finance::holdings::Quote> {
    let book = holdings_snapshot();
    db::with(|c| navi_finance::holdings::store::manual_quotes(c, &book.securities))
        .and_then(Result::ok)
        .unwrap_or_default()
        .into_iter()
        .filter(|q| q.security == security)
        .collect()
}

pub fn set_plan(own: &Account, plan: Option<Plan>) -> Result<(), repository::Error> {
    db::with(|c| plans::save(c, own, plan.as_ref()))
        .ok_or(repository::Error::Invalid("database unavailable"))??;
    update(|next| {
        let all = Arc::make_mut(&mut next.plans);
        if let Some(plan) = plan {
            all.insert(own.clone(), plan);
        } else {
            all.remove(own);
        }
    });
    Ok(())
}

pub fn record_repayment(
    from: &Account,
    to: &Account,
    principal: i64,
    interest: i64,
    payee: String,
) -> Result<Transaction, repository::Error> {
    let now = crate::infrastructure::clock::now_ms();
    let entry = navi_finance::journal::repay(
        navi_finance::journal::Entry {
            id: format!("transfer:{now}:{}", std::process::id()),
            at: crate::infrastructure::clock::zoned(now).datetime(),
            payee,
            note: String::new(),
            source: navi_finance::journal::Source::Manual,
        },
        from,
        to,
        principal,
        interest,
    )?;
    db::with(|c| -> Result<(), repository::Error> {
        let tx = c.unchecked_transaction()?;
        repository::save_in_transaction(&tx, &entry)?;
        tx.commit()?;
        Ok(())
    })
    .ok_or(repository::Error::Invalid("database unavailable"))??;
    let mut changes = crate::app::changes::ChangeSet::default();
    changes.finance.entries.push(entry.clone());
    changes.publish(crate::app::changes::Operation::Add);
    {
        let expected_id = entry.id.clone();
        crate::extension_host::runtime::emissions::record(
            navi_extensions::ConfirmedRecordKind::Transaction,
            move || {
                transactions_snapshot()
                    .iter()
                    .any(|item| item.id == expected_id)
            },
        );
    }
    Ok(entry)
}

pub fn create_account_with_purpose(
    own: Account,
    purpose: AccountPurpose,
    opening: Option<repository::BalanceCheck>,
) -> Result<(), repository::Error> {
    let entry = db::with(|c| -> Result<Option<Transaction>, repository::Error> {
        let tx = c.unchecked_transaction()?;
        repository::create_account(&tx, &own)?;
        repository::set_account_purpose(&tx, &own, Some(purpose))?;
        let entry = match &opening {
            Some(check) => repository::opening::confirm(&tx, check)?,
            None => None,
        };
        tx.commit()?;
        Ok(entry)
    })
    .ok_or(repository::Error::Invalid("database unavailable"))??;
    update(|s| {
        Arc::make_mut(&mut s.accounts).push(own.clone());
        Arc::make_mut(&mut s.accounts).sort();
        Arc::make_mut(&mut s.purposes).insert(own, purpose);
        if let Some(check) = opening {
            publish_check(s, check, entry);
        }
    });
    Ok(())
}

#[cfg(any(test, not(any(target_os = "android", target_os = "ios"))))]
pub fn create_account(own: Account) -> Result<(), repository::Error> {
    db::with(|c| repository::create_account(c, &own))
        .ok_or(repository::Error::Invalid("database unavailable"))??;
    update(|s| {
        Arc::make_mut(&mut s.accounts).push(own);
        Arc::make_mut(&mut s.accounts).sort();
    });
    Ok(())
}

fn publish_check(ledger: &mut Ledger, check: repository::BalanceCheck, entry: Option<Transaction>) {
    let checks = Arc::make_mut(&mut ledger.checks);
    checks.push(check);
    checks.sort_by(|a, b| a.checked_at.cmp(&b.checked_at).then(a.id.cmp(&b.id)));
    if let Some(entry) = entry {
        let entries = Arc::make_mut(&mut ledger.transactions);
        entries.push(entry);
        entries.sort_by(|a, b| a.at.cmp(&b.at).then(a.id.cmp(&b.id)));
    }
}

pub fn confirm_opening(check: repository::BalanceCheck) -> Result<(), repository::Error> {
    let entry = db::with(|c| -> Result<_, repository::Error> {
        let tx = c.unchecked_transaction()?;
        let entry = repository::opening::confirm(&tx, &check)?;
        tx.commit()?;
        Ok(entry)
    })
    .ok_or(repository::Error::Invalid("database unavailable"))??;
    let expected = (check.clone(), entry.clone());
    update(|s| publish_check(s, check, entry));
    crate::extension_host::runtime::emissions::record(
        navi_extensions::ConfirmedRecordKind::Balance,
        move || {
            checks_snapshot().contains(&expected.0)
                && expected
                    .1
                    .as_ref()
                    .is_none_or(|entry| transactions_snapshot().contains(entry))
        },
    );
    Ok(())
}

pub fn confirm_balance(
    check: repository::BalanceCheck,
    expected: i64,
) -> Result<(), repository::Error> {
    let entry = db::with(|c| repository::confirm_balance(c, &check, expected))
        .ok_or(repository::Error::Invalid("database unavailable"))??;
    let expected = (check.clone(), entry.clone());
    update(|s| publish_check(s, check, entry));
    crate::extension_host::runtime::emissions::record(
        navi_extensions::ConfirmedRecordKind::Balance,
        move || {
            checks_snapshot().contains(&expected.0)
                && expected
                    .1
                    .as_ref()
                    .is_none_or(|entry| transactions_snapshot().contains(entry))
        },
    );
    Ok(())
}

pub(crate) fn mapping_rules() -> Result<navi_finance::import::Rules, repository::Error> {
    db::with(repository::rules).ok_or(repository::Error::Invalid("database unavailable"))?
}

pub(crate) use navi_finance::import::audit::MappingChange;

pub(crate) fn apply_recommendations(
    selected: &[navi_finance::import::audit::Recommendation],
) -> Result<MappingChange, repository::Error> {
    let today = crate::infrastructure::clock::today();
    db::with(|c| {
        navi_finance::import::audit::apply_recommendations(
            c,
            selected,
            today.plus_days(-29).0..=today.0,
        )
    })
    .ok_or(repository::Error::Invalid("database unavailable"))?
}

pub(crate) fn method_entries(
    provider: &str,
    name: &str,
) -> Result<std::collections::HashSet<String>, repository::Error> {
    db::with(|c| navi_finance::import::receipts::proof::method_entries(c, provider, name))
        .ok_or(repository::Error::Invalid("database unavailable"))?
}

/// Change only the reviewed binding. Never overwrite a rule edited since this page opened.
pub(crate) fn change_mapping(
    provider: Option<&str>,
    name: &str,
    expected: &Account,
    replacement: Option<Account>,
) -> Result<MappingChange, repository::Error> {
    db::with(|c| {
        if c.query_row(
            "SELECT EXISTS(SELECT 1 FROM finance_import_drafts)",
            [],
            |r| r.get::<_, bool>(0),
        )? {
            return Ok(MappingChange::Reviewing);
        }
        let mut rules = repository::rules(c)?;
        let current = match provider {
            Some(p) => rules.methods.get(p).and_then(|m| m.get(name)),
            None => rules.payees.get(name),
        };
        if current != Some(expected) {
            return Ok(MappingChange::Stale);
        }
        match (provider, replacement) {
            (Some(p), Some(account)) => {
                rules
                    .methods
                    .entry(p.to_owned())
                    .or_default()
                    .insert(name.to_owned(), account);
            }
            (Some(p), None) => {
                rules.forget_method(p, name);
            }
            (None, Some(category)) => rules.remember_payee(name, category),
            (None, None) => {
                rules.payees.remove(name);
            }
        }
        repository::save_rules(c, &rules)?;
        Ok(MappingChange::Saved)
    })
    .ok_or(repository::Error::Invalid("database unavailable"))?
}

pub fn payment_methods_for_account(account: &Account) -> Vec<(String, String)> {
    db::with(|c| repository::rules(c).ok())
        .flatten()
        .map(|rules| rules.methods_for_account(account))
        .unwrap_or_default()
}

pub fn edit_account(
    old: &Account,
    new: &Account,
    purpose: Option<AccountPurpose>,
) -> Result<(), repository::Error> {
    use crate::features::capture::model::{Record, Status};
    if old == new {
        db::with(|c| repository::set_account_purpose(c, old, purpose))
            .ok_or(repository::Error::Invalid("database unavailable"))??;
        update(|s| replace_purpose(s, old, new, purpose));
        return Ok(());
    }
    // A running response holds its own account context. Keep that context
    // stable until it finishes rather than reviving the old name afterward.
    if crate::features::capture::workflow::all()
        .iter()
        .any(|d| d.status == Status::Analyzing)
    {
        return Err(repository::Error::Invalid("recognition running"));
    }
    let mut drafts = crate::features::capture::workflow::all();
    for d in &mut drafts {
        for r in &mut d.records {
            match r {
                Record::Money { draft, .. } => {
                    for a in [&mut draft.account, &mut draft.other_account] {
                        if a.as_ref() == Some(old) {
                            *a = Some(new.clone())
                        }
                    }
                }
                Record::Trade { cash, .. } if cash.as_ref() == Some(old) => {
                    *cash = Some(new.clone())
                }
                Record::Balance { account, .. } if account == old => *account = new.clone(),
                _ => {}
            }
        }
    }
    db::with(|c| -> Result<(), repository::Error> {
        let tx = c.unchecked_transaction()?;
        repository::rename_account(&tx, old, new)?;
        crate::features::reminders::rename_account(&tx, old, new)?;
        repository::set_account_purpose(&tx, new, purpose)?;
        for d in &drafts {
            tx.execute(
                "UPDATE capture_drafts SET body=?1 WHERE id=?2",
                rusqlite::params![serde_json::to_string(d)?, d.id],
            )?;
        }
        tx.commit()?;
        Ok(())
    })
    .ok_or(repository::Error::Invalid("database unavailable"))??;
    update(|s| {
        replace_purpose(s, old, new, purpose);
        let plans = Arc::make_mut(&mut s.plans);
        if let Some(plan) = plans.remove(old) {
            plans.insert(new.clone(), plan);
        }
        for plan in plans.values_mut() {
            if plan.funding.as_ref() == Some(old) {
                plan.funding = Some(new.clone());
            }
        }
        for a in Arc::make_mut(&mut s.accounts) {
            if a == old {
                *a = new.clone();
            }
        }
        Arc::make_mut(&mut s.accounts).sort();
        if let Ok(i) = s.archived.binary_search(old) {
            let archived = Arc::make_mut(&mut s.archived);
            archived[i] = new.clone();
            archived.sort();
        }
        for t in Arc::make_mut(&mut s.transactions) {
            for p in &mut t.postings {
                if &p.account == old {
                    p.account = new.clone();
                }
            }
        }
        for check in Arc::make_mut(&mut s.checks) {
            if &check.account == old {
                check.account = new.clone();
            }
        }
        for trade in &mut Arc::make_mut(&mut s.holdings).trades {
            if trade.cash.as_ref() == Some(old) {
                trade.cash = Some(new.clone());
            }
        }
    });
    crate::features::capture::workflow::replace_mirror(drafts);
    // The repository renames references inside an unfinished statement review.
    // The durable rename already succeeded; reload its UI mirror separately.
    if let Err(error) = crate::features::import::statement_import::load() {
        log::error!("finance: cannot reload import after account rename: {error}");
    }
    let mut defaults = crate::features::settings::preferences::current().ledger;
    for a in [&mut defaults.own, &mut defaults.other] {
        if a.as_deref() == Some(old.as_str()) {
            *a = Some(new.to_string());
        }
    }
    crate::features::settings::preferences::edit_or_notify(|s| s.ledger = defaults);
    Ok(())
}

fn replace_purpose(
    ledger: &mut Ledger,
    old: &Account,
    new: &Account,
    purpose: Option<AccountPurpose>,
) {
    let purposes = Arc::make_mut(&mut ledger.purposes);
    purposes.remove(old);
    if let Some(value) = purpose {
        purposes.insert(new.clone(), value);
    }
}

/// Keep the same chronological order as a reload after date corrections.
pub(crate) fn publish_edits(updates: Vec<Transaction>) {
    update(|ledger| {
        let rows = Arc::make_mut(&mut ledger.transactions);
        for entry in rows.iter_mut() {
            if let Some(next) = updates.iter().find(|next| next.id == entry.id) {
                entry.clone_from(next);
            }
        }
        rows.sort_by(|a, b| a.at.cmp(&b.at).then(a.id.cmp(&b.id)));
    });
    crate::extension_host::runtime::emissions::record(
        navi_extensions::ConfirmedRecordKind::Transaction,
        move || updates.iter().all(|t| transactions_snapshot().contains(t)),
    );
}

pub fn save(entry: Transaction) -> Result<(), String> {
    let started = Instant::now();
    db::with(|c| repository::save(c, &entry))
        .ok_or("the database is not open")?
        .map_err(|error| {
            log::error!("finance: save failed: {error}");
            error.to_string()
        })?;
    publish_saved(entry, started);
    Ok(())
}

pub(crate) fn correct_and_remember(
    entry: Transaction,
    expected: Option<&Account>,
) -> Result<MappingChange, repository::Error> {
    let started = Instant::now();
    let outcome = db::with(|c| repository::save_with_merchant_rule(c, &entry, expected))
        .ok_or(repository::Error::Invalid("database unavailable"))??;
    if outcome == MappingChange::Saved {
        publish_saved(entry, started)
    }
    Ok(outcome)
}

fn publish_saved(entry: Transaction, started: Instant) {
    let expected = entry.clone();
    // Derive the mirror from the committed mutation; a second database read
    // cannot make a successful commit appear to have failed.
    update(|s| {
        let mut added = false;
        for p in &entry.postings {
            if !s.accounts.contains(&p.account) {
                Arc::make_mut(&mut s.accounts).push(p.account.clone());
                added = true;
            }
        }
        if added {
            Arc::make_mut(&mut s.accounts).sort();
        }
        Arc::make_mut(&mut s.transactions).retain(|t| t.id != entry.id);
        Arc::make_mut(&mut s.transactions).push(entry);
        Arc::make_mut(&mut s.transactions).sort_by(|a, b| a.at.cmp(&b.at).then(a.id.cmp(&b.id)));
    });
    crate::extension_host::runtime::emissions::record(
        navi_extensions::ConfirmedRecordKind::Transaction,
        move || transactions_snapshot().contains(&expected),
    );
    observe_slow("database.finance_save_slow", started);
}

#[derive(Debug)]
pub enum RemovalError {
    Missing,
    Changed,
    Unavailable,
}

fn removal_result<T>(
    result: Option<Result<T, repository::Error>>,
    operation: &str,
) -> Result<T, RemovalError> {
    match result {
        Some(Ok(value)) => Ok(value),
        Some(Err(error)) => {
            log::error!("finance: {operation} failed: {error}");
            Err(match error {
                repository::Error::Missing => RemovalError::Missing,
                repository::Error::RecordChanged => RemovalError::Changed,
                _ => RemovalError::Unavailable,
            })
        }
        None => {
            log::error!("finance: {operation} failed: the database is not open");
            Err(RemovalError::Unavailable)
        }
    }
}

#[derive(Clone)]
pub struct RemovedTransaction {
    files: Vec<String>,
    pub record: repository::RemovedTransaction,
    bill: Option<dining::Bill>,
}

pub fn remove(expected: &Transaction) -> Result<RemovedTransaction, RemovalError> {
    let removed = removal_result(
        db::with(|c| {
            let bill = dining::for_payment(c, &expected.id)?;
            let files = attachments::read(c, "transaction", &expected.id)?;
            let record = repository::remove_confirmed(c, expected)?;
            Ok(RemovedTransaction {
                record,
                bill,
                files,
            })
        }),
        "deletion",
    )?;
    update(|s| {
        Arc::make_mut(&mut s.transactions).retain(|t| t.id != removed.record.entry.id);
        Arc::make_mut(&mut s.checks).retain(|c| c.id != removed.record.entry.id);
    });
    Ok(removed)
}

pub fn restore_removed(removed: &RemovedTransaction) -> Result<(), RemovalError> {
    removal_result(
        db::with(|c| {
            let tx = c.unchecked_transaction()?;
            repository::restore_in_transaction(&tx, &removed.record)?;
            attachments::replace(&tx, "transaction", &removed.record.entry.id, &removed.files)?;
            if let Some(bill) = &removed.bill {
                bill.restore(&tx, None)
                    .map_err(|_| repository::Error::RecordChanged)?;
            }
            tx.commit()?;
            Ok(())
        }),
        "Undo",
    )?;
    update(|s| {
        Arc::make_mut(&mut s.transactions).push(removed.record.entry.clone());
        Arc::make_mut(&mut s.transactions).sort_by(|a, b| a.at.cmp(&b.at).then(a.id.cmp(&b.id)));
        if let Some(check) = &removed.record.balance_check {
            Arc::make_mut(&mut s.checks).push(check.clone());
            Arc::make_mut(&mut s.checks)
                .sort_by(|a, b| a.checked_at.cmp(&b.checked_at).then(a.id.cmp(&b.id)));
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    fn assert_mirrors_match_disk() {
        db::with(|c| {
            assert_eq!(
                *transactions_snapshot(),
                repository::transactions(c).unwrap()
            );
            assert_eq!(*checks_snapshot(), repository::balance_checks(c).unwrap());
            assert_eq!(*accounts_snapshot(), repository::accounts(c).unwrap());
            assert_eq!(
                *purposes_snapshot(),
                repository::account_purposes(c).unwrap()
            );
        })
        .unwrap();
    }

    #[component]
    fn AccountPurposeProbe() -> impl IntoElement {
        use navi_finance::{
            account::defaults,
            journal::{self, Entry, Source},
        };
        let done = signal(false);
        view().child(text(move || if done.get() { "saved" } else { "ready" }))
            .child(text("exercise account purposes").on_press(move || {
                db::open().unwrap();
                load().unwrap();
                let own = Account::parse("资产:钱包").unwrap();
                let day = jiff::civil::date(2026,11,14);
                // Accounts now enter through a confirmed proposal. Seed the typed account,
                // then check the real opening action on an existing account.
                db::with(|c| {
                    let tx = c.unchecked_transaction().unwrap();
                    assert!(repository::create_if_new_with_purpose(&tx, &own, AccountPurpose::Wallet).unwrap());
                    tx.commit().unwrap();
                }).unwrap();
                load().unwrap();
                let check = repository::BalanceCheck { id: "opening".into(), account: own.clone(), actual: 900, day, checked_at: day.at(11,0,0,0) };
                db::with(|c| c.execute_batch("CREATE TRIGGER fail_opening BEFORE INSERT ON finance_balance_checks BEGIN SELECT RAISE(ABORT,'full'); END;")).unwrap().unwrap();
                assert!(confirm_opening(check.clone()).is_err());
                assert!(accounts_snapshot().contains(&own));
                assert!(checks_snapshot().is_empty());
                assert!(transactions_snapshot().is_empty());
                assert_mirrors_match_disk();
                db::with(|c| c.execute_batch("DROP TRIGGER fail_opening")).unwrap().unwrap();
                confirm_opening(check).unwrap();
                assert_eq!(account_purpose(&own), Some(AccountPurpose::Wallet));
                db::with(|c| c.execute(
                    r#"INSERT INTO reminders VALUES('r','{"when":{"kind":"change"},"condition":{"kind":"compare","op":"lt","than":"1","value":{"source":"balance","account":"资产:钱包"}}}','on',NULL,NULL,0,1)"#,
                    [],
                )).unwrap().unwrap();
                let new = Account::parse("资产:储蓄卡").unwrap();
                assert!(edit_account(&own, &new, Some(AccountPurpose::Loan)).is_err());
                assert!(accounts_snapshot().contains(&own));
                assert_mirrors_match_disk();
                edit_account(&own, &new, Some(AccountPurpose::Bank)).unwrap();
                let metric = db::with(|c| c.query_row(
                    "SELECT json_extract(rule,'$.condition.value.account') FROM reminders", [], |r| r.get::<_, String>(0)
                )).unwrap().unwrap();
                assert_eq!(metric, "资产:储蓄卡");
                let card = Account::parse("负债:信用卡").unwrap();
                let expense = journal::spend(Entry { id:"expense".into(), at:day.at(18,0,0,0), payee:String::new(), note:String::new(), source:Source::Manual }, &card, &defaults::other_expense(), 200).unwrap();
                db::with(|c| c.execute_batch("CREATE TRIGGER fail_write BEFORE INSERT ON finance_postings BEGIN SELECT RAISE(ABORT,'full'); END;")).unwrap().unwrap();
                assert!(save(expense.clone()).is_err());
                assert!(!accounts_snapshot().contains(&card));
                assert_mirrors_match_disk();
                db::with(|c| c.execute_batch("DROP TRIGGER fail_write")).unwrap().unwrap();
                save(expense).unwrap();
                assert!(accounts_snapshot().contains(&card));
                load().unwrap();
                assert_eq!(account_purpose(&new), Some(AccountPurpose::Bank));
                assert_mirrors_match_disk();
                done.set(true);
            }))
    }

    #[test]
    fn purposes_commit_atomically_with_opening_rename_and_postings() {
        let mut app =
            Headless::start(EngineConfig::new(Root::of::<AccountPurposeProbe>())).unwrap();
        app.wait_for("ready").unwrap();
        app.press("exercise account purposes").unwrap();
        app.wait_for("saved").unwrap();
    }

    #[test]
    fn removal_errors_preserve_missing_changed_and_unavailable_distinctions() {
        assert!(matches!(
            removal_result::<()>(Some(Err(repository::Error::Missing)), "test"),
            Err(RemovalError::Missing)
        ));
        assert!(matches!(
            removal_result::<()>(Some(Err(repository::Error::RecordChanged)), "test"),
            Err(RemovalError::Changed)
        ));
        assert!(matches!(
            removal_result::<()>(Some(Err(repository::Error::Invalid("test"))), "test"),
            Err(RemovalError::Unavailable)
        ));
        assert!(matches!(
            removal_result::<()>(None, "test"),
            Err(RemovalError::Unavailable)
        ));
    }

    #[component]
    fn RemovalProbe() -> impl IntoElement {
        let done = signal(false);
        view()
            .child(text(move || if done.get() { "done" } else { "ready" }))
            .child(text("exercise removal").on_press(move || {
                let day = jiff::civil::date(2026, 11, 14);
                let own = Account::parse("资产:Cash").unwrap();
                let ordinary = navi_finance::journal::spend(
                    navi_finance::journal::Entry {
                        id: "ordinary".into(),
                        at: day.at(12, 0, 0, 0),
                        payee: "Lunch".into(),
                        note: String::new(),
                        source: navi_finance::journal::Source::Manual,
                    },
                    &own,
                    &navi_finance::account::defaults::expense("餐饮"),
                    3151,
                )
                .unwrap();
                let unavailable = RemovedTransaction{files:vec![],bill:None,record:repository::RemovedTransaction {
                    proof: None,
                    entry: ordinary.clone(),
                    balance_check: None,
                    linked_receipts: Vec::new(),
                    refunds: Vec::new(),
                }};
                assert!(matches!(remove(&ordinary), Err(RemovalError::Unavailable)));
                assert!(matches!(
                    restore_removed(&unavailable),
                    Err(RemovalError::Unavailable)
                ));
                assert!(transactions_snapshot().is_empty());
                assert!(checks_snapshot().is_empty());

                db::open().unwrap();
                load().unwrap();
                create_account(own.clone()).unwrap();
                let check = repository::BalanceCheck {
                    id: "m".into(),
                    account: own,
                    day,
                    actual: 10_001,
                    checked_at: day.at(23, 59, 59, 0),
                };
                confirm_balance(check.clone(), 0).unwrap();
                // Ties sort by id, even when confirmations arrive out of order.
                for id in ["z", "a"] {
                    confirm_balance(
                        repository::BalanceCheck {
                            id: id.into(),
                            ..check.clone()
                        },
                        check.actual,
                    )
                    .unwrap();
                }
                save(ordinary.clone()).unwrap();
                assert_mirrors_match_disk();
                let original = snapshot();
                let opening = transactions_snapshot().iter().find(|t| t.id == "m").cloned().unwrap();
                let mut stale = ordinary.clone();
                stale.note = "stale snapshot".into();
                assert!(matches!(remove(&stale), Err(RemovalError::Changed)));
                assert!(snapshot() == original);

                db::with(|c| c.execute_batch("CREATE TRIGGER fail_delete_check BEFORE DELETE ON finance_balance_checks BEGIN SELECT RAISE(ABORT,'full disk'); END;")).unwrap().unwrap();
                assert!(matches!(remove(&opening), Err(RemovalError::Unavailable)));
                assert!(snapshot() == original);
                assert_mirrors_match_disk();
                db::with(|c| c.execute_batch("DROP TRIGGER fail_delete_check")).unwrap().unwrap();
                let removed = remove(&opening).unwrap();
                assert_eq!(removed.record.balance_check, Some(check));
                assert_mirrors_match_disk();
                let deleted = snapshot();
                db::with(|c| c.execute_batch("CREATE TRIGGER fail_insert_check BEFORE INSERT ON finance_balance_checks BEGIN SELECT RAISE(ABORT,'full disk'); END;")).unwrap().unwrap();
                assert!(matches!(restore_removed(&removed), Err(RemovalError::Unavailable)));
                assert!(snapshot() == deleted);
                assert_mirrors_match_disk();
                db::with(|c| c.execute_batch("DROP TRIGGER fail_insert_check")).unwrap().unwrap();
                restore_removed(&removed).unwrap();
                assert!(snapshot() == original);
                assert_mirrors_match_disk();
                assert!(matches!(restore_removed(&removed), Err(RemovalError::Changed)));
                assert!(snapshot() == original);

                let removed = remove(&ordinary).unwrap();
                assert!(matches!(remove(&ordinary), Err(RemovalError::Missing)));
                assert_mirrors_match_disk();
                restore_removed(&removed).unwrap();
                assert!(snapshot() == original);
                assert_mirrors_match_disk();
                let removed = remove(&ordinary).unwrap();
                let mut newer = ordinary;
                newer.note = "newer record".into();
                save(newer).unwrap();
                let before_conflict = snapshot();
                assert!(matches!(restore_removed(&removed), Err(RemovalError::Changed)));
                assert!(snapshot() == before_conflict);
                assert_mirrors_match_disk();
                done.set(true);
            }))
    }

    #[test]
    fn removal_and_undo_publish_only_committed_sorted_transactions_and_checks() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<RemovalProbe>())).unwrap();
        app.wait_for("ready").unwrap();
        app.press("exercise removal").unwrap();
        app.wait_for("done").unwrap();
    }

    #[component]
    fn PriceReloadProbe() -> impl IntoElement {
        use navi_finance::holdings::{self, Kind, Quote, Security, Trade, store};
        let done = signal(false);
        view()
            .child(text(move || if done.get() { "done" } else { "ready" }))
            .child(text("check price reload").on_press(move || {
                db::open().unwrap();
                load().unwrap();
                let day = crate::infrastructure::clock::today().0;
                let security = Security::new("fund", "Fund").unwrap();
                add_trade(
                    Some(&security),
                    &Trade {
                        id: "opening".into(),
                        security: security.id.clone(),
                        at: day.at(0, 0, 0, 0),
                        kind: Kind::Opening,
                        quantity: holdings::SCALE,
                        price: 2 * holdings::SCALE,
                        amount: 0,
                        fee: 0,
                        cash: None,
                    },
                )
                .unwrap();
                let original = snapshot();
                db::with(|c| {
                    store::set_quote(
                        c,
                        &Quote {
                            security: security.id,
                            day,
                            price: 5 * holdings::SCALE,
                        },
                        day,
                    )
                    .unwrap();
                    // A price-only read must not touch snapshot history or the journal.
                    c.execute_batch(
                        "ALTER TABLE finance_valuation_snapshots RENAME TO hidden_snapshots;
                                 ALTER TABLE finance_postings RENAME TO hidden_postings;
                                 ALTER TABLE finance_trades RENAME TO hidden_trades;",
                    )
                    .unwrap();
                })
                .unwrap();
                crate::features::finance::market::reload_prices().unwrap();
                let next = snapshot();
                assert!(Arc::ptr_eq(&original.transactions, &next.transactions));
                assert!(Arc::ptr_eq(&original.accounts, &next.accounts));
                assert!(Arc::ptr_eq(&original.checks, &next.checks));
                assert_eq!(
                    next.holdings
                        .overview_with_rates(&next.transactions, day, &next.rates)
                        .unwrap()
                        .snapshot
                        .net,
                    500
                );
                done.set(true);
            }))
    }
    #[test]
    fn price_only_reload_updates_net_without_reading_or_publishing_the_journal() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<PriceReloadProbe>())).unwrap();
        app.wait_for("ready").unwrap();
        app.press("check price reload").unwrap();
        app.wait_for("done").unwrap();
    }

    #[component]
    fn SliceProbe() -> impl IntoElement {
        let runs = signal([0usize; 6]);
        effect(move || {
            let _ = accounts_snapshot();
            runs.update(|r| r[0] += 1);
        });
        effect(move || {
            let _ = transactions_snapshot();
            runs.update(|r| r[1] += 1);
        });
        effect(move || {
            let _ = checks_snapshot();
            runs.update(|r| r[2] += 1);
        });
        effect(move || {
            let _ = holdings_snapshot();
            runs.update(|r| r[3] += 1);
        });
        effect(move || {
            let _ = rates_snapshot();
            runs.update(|r| r[4] += 1);
        });
        effect(move || {
            let accounts = accounts_snapshot();
            let entries = transactions_snapshot();
            assert_eq!(
                accounts.len(),
                entries.len(),
                "a subscriber observed a mixed snapshot"
            );
            runs.update(|r| r[5] += 1);
        });
        view()
            .child(text(move || format!("runs {:?}", runs.get())))
            .child(text("same").on_press(|| publish(snapshot())))
            .child(text("rate").on_press(|| {
                update(|s| {
                    s.rates = vec![navi_finance::currency::FxRate {
                        currency: navi_finance::currency::Currency::USD,
                        day: jiff::civil::date(2026, 11, 15),
                        rate: 7_000_000,
                        source: "manual".into(),
                    }]
                    .into();
                })
            }))
            .child(text("pair").on_press(|| {
                update(|s| {
                    let own = Account::parse("资产:Cash").unwrap();
                    let entry = navi_finance::journal::opening(
                        navi_finance::journal::Entry {
                            id: "one".into(),
                            at: jiff::civil::date(2026, 11, 15).at(12, 0, 0, 0),
                            payee: String::new(),
                            note: String::new(),
                            source: navi_finance::journal::Source::Manual,
                        },
                        &own,
                        100,
                    )
                    .unwrap();
                    s.accounts = vec![own].into();
                    s.transactions = vec![entry].into();
                })
            }))
    }
    #[test]
    fn equal_and_unrelated_slices_do_not_notify_and_multi_slice_publish_is_atomic() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<SliceProbe>())).unwrap();
        app.wait_for("runs [1, 1, 1, 1, 1, 1]").unwrap();
        app.press("same").unwrap();
        app.wait_for("runs [1, 1, 1, 1, 1, 1]").unwrap();
        app.press("rate").unwrap();
        app.wait_for("runs [1, 1, 1, 1, 2, 1]").unwrap();
        // Equal values in a different allocation also do not notify.
        app.press("rate").unwrap();
        app.wait_for("runs [1, 1, 1, 1, 2, 1]").unwrap();
        app.press("pair").unwrap();
        app.wait_for("runs [2, 2, 1, 1, 2, 2]").unwrap();
    }
}
