//! Confirmed ledger writes. All postings, metadata and newly used accounts
//! commit together; reads reject malformed journals instead of dropping rows.

use navi_storage::{TablePolicy, TableSpec};
use std::collections::{BTreeMap, HashSet};

pub mod opening;
mod purposes;
pub use purposes::{account_purposes, create_if_new_with_purpose, set_account_purpose};

use navi_storage::sqlite::{self, Connection, params};

use crate::{
    account::{Account, AccountKind, defaults},
    import::Rules,
    journal::{Posting, Source, Transaction},
};

/// Parents before children, for atomic backup replacement.
pub const TABLES: &[TableSpec] = &[
    TableSpec {
        name: "finance_daily_bars",
        policy: TablePolicy::ReplaceCache(
            "revision,market,symbol,currency,provider,day,open,high,low,close,volume,fetched_at,received_at",
        ),
    },
    TableSpec::portable(
        "finance_price_audit",
        "id,kind,item_key,day,body,received_at",
    ),
    TableSpec::portable("finance_valuation_snapshots", "id,day,captured_at,body"),
    TableSpec::portable("finance_fx_rates", "currency,day,rate,source"),
    TableSpec::portable("finance_budget", "id,monthly_minor"),
    TableSpec::portable("finance_accounts", "name,purpose,reference"),
    TableSpec::portable("finance_archived_accounts", "account"),
    TableSpec::portable("finance_account_plans", "account, funding, terms"),
    TableSpec::portable(
        "finance_transactions",
        "id, at, payee, note, source, source_provider, source_id, expense_type, category_corrected, original_at, time_unknown",
    ),
    TableSpec::portable(
        "finance_postings",
        "transaction_id, position, account, amount",
    ),
    TableSpec::portable(
        "finance_receipt_links",
        "transaction_id,provider,reference,body",
    ),
    TableSpec::portable(
        "finance_payment_proofs",
        "transaction_id,channel,mode,method,posted",
    ),
    TableSpec::portable("finance_receipt_duplicates", "day,hits"),
    TableSpec::portable("finance_refunds", "refund_id,purchase_id"),
    TableSpec::portable("finance_mapping_rules", "kind, provider, pattern, account"),
    TableSpec::portable(
        "finance_import_drafts",
        "singleton, body, needs_review, source_key",
    ),
    TableSpec::portable("finance_import_edits", "singleton,decisions"),
    TableSpec::portable(
        "finance_reconciliations",
        "id,provider,account,first_day,last_day,checked,body",
    ),
    TableSpec::portable(
        "finance_receipt_queue",
        "ordinal,provider,reference,body,trace_id,origin,image,ocr_flags",
    ),
    TableSpec::portable(
        "finance_balance_checks",
        "id, account, day, actual, checked_at",
    ),
    TableSpec::portable("finance_securities", "id,name,name_key,account"),
    TableSpec::portable(
        "finance_trades",
        "id,security,at,kind,quantity,price,amount,fee,cash",
    ),
    TableSpec::portable("finance_quotes", "security,day,price"),
    TableSpec::portable(
        "finance_security_bindings",
        "security,market,symbol,currency",
    ),
    TableSpec {
        name: "finance_market_quotes",
        policy: TablePolicy::ReplaceCache(
            "security,symbol,currency,provider,price,observed_at,fetched_at,previous_close_only,day",
        ),
    },
    TableSpec {
        name: "device_receipt_routes",
        policy: TablePolicy::ClearDevice("trace_id, transaction_id"),
    },
    TableSpec {
        name: "securities_catalog",
        policy: TablePolicy::KeepCache,
    },
];

/// Archive membership only affects future selection. The account and all of
/// its history remain available to balances, reports, replay and Undo.
pub fn archived_accounts(connection: &Connection) -> Result<Vec<Account>, Error> {
    let mut query = connection.prepare(
        "SELECT x.account, a.name FROM finance_archived_accounts x
         LEFT JOIN finance_accounts a ON a.name=x.account ORDER BY x.account",
    )?;
    let mut archived = Vec::new();
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let value = account(&row.get::<_, String>(0)?)?;
        if !value.is_cash()
            || row.get::<_, Option<String>>(1)?.is_none()
            || archived.last() == Some(&value)
        {
            return Err(Error::Invalid("archived account"));
        }
        archived.push(value);
    }
    Ok(archived)
}

pub fn set_account_archived(
    connection: &Connection,
    own: &Account,
    archived: bool,
) -> Result<Option<crate::import::store::Draft>, Error> {
    let tx = connection.unchecked_transaction()?;
    let changed_review = set_account_archived_in(&tx, own, archived)?;
    tx.commit()?;
    Ok(changed_review)
}

/// Archive and update the pending import in the caller's receipt transaction.
pub fn set_account_archived_in(
    tx: &sqlite::Transaction<'_>,
    own: &Account,
    archived: bool,
) -> Result<Option<crate::import::store::Draft>, Error> {
    if !own.is_cash() || !accounts(tx)?.contains(own) {
        return Err(Error::Invalid("expected an existing own account"));
    }
    let changed_review = if archived {
        tx.execute("INSERT INTO finance_archived_accounts(account) VALUES (?1) ON CONFLICT(account) DO NOTHING", [own.as_str()])?;
        tx.execute(
            "DELETE FROM finance_mapping_rules WHERE account=?1",
            [own.as_str()],
        )?;
        crate::import::store::archive_account(tx, own)?
    } else {
        tx.execute(
            "DELETE FROM finance_archived_accounts WHERE account=?1",
            [own.as_str()],
        )?;
        None
    };

    Ok(changed_review)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BalanceCheck {
    pub id: String,
    pub account: Account,
    pub day: jiff::civil::Date,
    pub actual: i64,
    pub checked_at: jiff::civil::DateTime,
}

/// The exact committed records kept for Undo. Accounts remain in the ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedTransaction {
    pub entry: Transaction,
    pub balance_check: Option<BalanceCheck>,
    pub proof: Option<crate::import::receipts::proof::Proof>,
    pub linked_receipts: Vec<crate::statement::Report>,
    pub refunds: Vec<(String, String)>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Sql(#[from] sqlite::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Journal(#[from] crate::journal::JournalError),
    #[error("invalid ledger: {0}")]
    Invalid(&'static str),
    #[error("transaction no longer exists")]
    Missing,
    #[error("the record changed; review it again")]
    RecordChanged,
    #[error("an account with this name already exists")]
    AccountExists,
    #[error("the account balance changed; review the new difference")]
    BalanceChanged,
}

/// The one monthly CNY limit, in minor units. No row means no limit.
pub const BUDGET_RANGE: std::ops::RangeInclusive<i64> = 1..=10_000_000_000;

pub fn valid_budget(minor: i64) -> bool {
    BUDGET_RANGE.contains(&minor)
}

pub fn monthly_budget(connection: &Connection) -> Result<Option<i64>, Error> {
    use sqlite::OptionalExtension;
    let amount = connection
        .query_row(
            "SELECT monthly_minor FROM finance_budget WHERE id=1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if amount.is_some_and(|v| !valid_budget(v)) {
        return Err(Error::Invalid("monthly budget"));
    }
    Ok(amount)
}

/// May run inside the transaction that also consumes the proposal.
pub fn set_monthly_budget(connection: &Connection, amount: Option<i64>) -> Result<(), Error> {
    if let Some(value) = amount {
        if !valid_budget(value) {
            return Err(Error::Invalid("monthly budget"));
        }
        connection.execute("INSERT INTO finance_budget(id,monthly_minor) VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET monthly_minor=excluded.monthly_minor", [value])?;
    } else {
        connection.execute("DELETE FROM finance_budget", [])?;
    }
    Ok(())
}

pub fn create_account(connection: &Connection, own: &Account) -> Result<(), Error> {
    if !own.is_cash() {
        return Err(Error::Invalid("own account required"));
    }
    if accounts(connection)?.contains(own) {
        return Err(Error::AccountExists);
    }
    connection.execute(
        "INSERT INTO finance_accounts(name) VALUES (?1)",
        [own.as_str()],
    )?;
    Ok(())
}

pub fn balance_checks(connection: &Connection) -> Result<Vec<BalanceCheck>, Error> {
    let known = accounts(connection)?;
    let mut query = connection.prepare("SELECT id, account, day, actual, checked_at FROM finance_balance_checks ORDER BY checked_at, id")?;
    let rows = query.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, String>(4)?,
        ))
    })?;
    rows.map(|r| {
        let (id, name, day, actual, at) = r?;
        let own = account(&name)?;
        if id.trim().is_empty() || !own.is_cash() || !known.contains(&own) {
            return Err(Error::Invalid("balance check"));
        }
        Ok(BalanceCheck {
            id,
            account: own,
            day: day.parse().map_err(|_| Error::Invalid("balance date"))?,
            actual,
            checked_at: at.parse().map_err(|_| Error::Invalid("check time"))?,
        })
    })
    .collect()
}

/// The expected balance is the one the owner saw. A concurrent write requires
/// a new preview, never a different adjustment hidden behind the same button.
pub fn confirm_balance(
    connection: &Connection,
    check: &BalanceCheck,
    expected: i64,
) -> Result<Option<Transaction>, Error> {
    let tx = connection.unchecked_transaction()?;
    let adjustment = confirm_balance_in_transaction(&tx, check, expected)?;
    tx.commit()?;
    Ok(adjustment)
}

/// Checks the ledger including preceding records in the same batch.
pub fn confirm_balance_in_transaction(
    tx: &sqlite::Transaction<'_>,
    check: &BalanceCheck,
    expected: i64,
) -> Result<Option<Transaction>, Error> {
    confirm_balance_against(tx, check, expected, &transactions(tx)?)
}

fn confirm_balance_against(
    tx: &sqlite::Transaction<'_>,
    check: &BalanceCheck,
    expected: i64,
    entries: &[Transaction],
) -> Result<Option<Transaction>, Error> {
    if check.id.trim().is_empty() || !check.account.is_cash() || check.day > check.checked_at.date()
    {
        return Err(Error::Invalid("balance check"));
    }
    if !accounts(tx)?.contains(&check.account) {
        return Err(Error::Missing);
    }
    if archived_accounts(tx)?.contains(&check.account) {
        return Err(Error::Invalid("archived account"));
    }
    let book = crate::journal::balance_on_checked(entries, &check.account, check.day)
        .map_err(|_| Error::Invalid("balance overflow"))?;
    if book != expected {
        return Err(Error::BalanceChanged);
    }
    let difference = check
        .actual
        .checked_sub(book)
        .ok_or(Error::Invalid("balance overflow"))?;
    let has_history = entries
        .iter()
        .any(|t| t.at.date() <= check.day && t.postings.iter().any(|p| p.account == check.account));
    let entry = crate::journal::Entry {
        id: check.id.clone(),
        at: check.day.at(23, 59, 59, 999_999_999),
        payee: String::new(),
        note: String::new(),
        source: Source::BalanceCheck,
    };
    let adjustment = if difference == 0 {
        None
    } else if has_history {
        Some(crate::journal::adjustment(
            entry,
            &check.account,
            difference,
        )?)
    } else {
        Some(crate::journal::opening(entry, &check.account, difference)?)
    };
    // Insert first: replaying a confirmation cannot overwrite its posting.
    tx.execute("INSERT INTO finance_balance_checks(id,account,day,actual,checked_at) VALUES(?1,?2,?3,?4,?5)", params![check.id,check.account.as_str(),check.day.to_string(),check.actual,check.checked_at.to_string()])?;
    if let Some(t) = &adjustment {
        save_in_transaction(tx, t)?;
    }
    Ok(adjustment)
}

/// Called inside the app's transaction, which also renames its draft references.
pub fn rename_account(
    tx: &sqlite::Transaction<'_>,
    old: &Account,
    new: &Account,
) -> Result<(), Error> {
    if !old.is_cash()
        || !new.is_cash()
        || old.kind() != new.kind()
        || old.currency() != new.currency()
    {
        return Err(Error::Invalid("account type cannot change"));
    }
    if old == new {
        return Ok(());
    }
    let known = accounts(tx)?;
    if !known.contains(old) {
        return Err(Error::Missing);
    }
    if known.contains(new) {
        return Err(Error::AccountExists);
    }
    let reference: String = tx.query_row(
        "SELECT reference FROM finance_accounts WHERE name=?1",
        [old.as_str()],
        |r| r.get(0),
    )?;
    keep_account(tx, new)?;
    tx.execute("UPDATE finance_accounts SET purpose=(SELECT purpose FROM finance_accounts WHERE name=?1) WHERE name=?2", params![old.as_str(), new.as_str()])?;
    tx.execute(
        "UPDATE finance_archived_accounts SET account=?1 WHERE account=?2",
        params![new.as_str(), old.as_str()],
    )?;
    for (table, column) in [
        ("finance_account_plans", "account"),
        ("finance_account_plans", "funding"),
        ("finance_postings", "account"),
        ("finance_mapping_rules", "account"),
        ("finance_balance_checks", "account"),
        ("finance_reconciliations", "account"),
        ("finance_trades", "cash"),
    ] {
        tx.execute(
            &format!("UPDATE {table} SET {column}=?1 WHERE {column}=?2"),
            params![new.as_str(), old.as_str()],
        )?;
    }
    crate::import::store::rename_account(tx, old, new)?;
    tx.execute("DELETE FROM finance_accounts WHERE name=?1", [old.as_str()])?;
    tx.execute(
        "UPDATE finance_accounts SET reference=?1 WHERE name=?2",
        params![reference, new.as_str()],
    )?;
    Ok(())
}

pub(crate) fn account(text: &str) -> Result<Account, Error> {
    let account = Account::parse(text).map_err(|_| Error::Invalid("account"))?;
    if account.as_str() != text {
        return Err(Error::Invalid("noncanonical account"));
    }
    Ok(account)
}

fn keep_account(connection: &Connection, account: &Account) -> Result<(), Error> {
    connection
        .prepare_cached(
            "INSERT INTO finance_accounts (name) VALUES (?1) ON CONFLICT(name) DO NOTHING",
        )?
        .execute([account.as_str()])?;
    Ok(())
}

pub fn ensure_defaults(connection: &Connection) -> Result<(), Error> {
    let tx = connection.unchecked_transaction()?;
    for account in defaults::all() {
        keep_account(&tx, &account)?;
    }
    tx.commit()?;
    Ok(())
}

/// Stable keys for renamed or reissued accounts. All other accounts are
/// identified by their own canonical name.
pub fn account_references(connection: &Connection) -> Result<BTreeMap<Account, String>, Error> {
    let mut q = connection.prepare_cached(
        "SELECT name,reference FROM finance_accounts WHERE reference IS NOT name",
    )?;
    let mut changed = BTreeMap::new();
    for row in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (name, reference) = row?;
        let own = account(&name)?;
        let valid = if let Some(key) = reference.strip_prefix('@') {
            key.len() == 32 && key.bytes().all(|c| c.is_ascii_hexdigit())
        } else {
            let origin = account(&reference)?;
            own.is_cash()
                && origin.is_cash()
                && origin.kind() == own.kind()
                && origin.currency() == own.currency()
        };
        if !valid {
            return Err(Error::Invalid("invalid account reference"));
        }
        changed.insert(own, reference);
    }
    Ok(changed)
}

pub fn accounts(connection: &Connection) -> Result<Vec<Account>, Error> {
    let mut query = connection.prepare("SELECT name FROM finance_accounts ORDER BY name")?;
    let mut seen = HashSet::new();
    let mut accounts = Vec::new();
    for row in query.query_map([], |r| r.get::<_, String>(0))? {
        let value = account(&row?)?;
        if !seen.insert(value.clone()) {
            return Err(Error::Invalid("duplicate account"));
        }
        accounts.push(value);
    }
    Ok(accounts)
}

fn validate_entry(entry: &Transaction) -> Result<(), Error> {
    entry.validate()?;
    let mut expenses = entry
        .postings
        .iter()
        .filter(|p| p.account.kind() == crate::account::AccountKind::Expenses)
        .peekable();
    if (entry.category_corrected && expenses.peek().is_none())
        || (entry.expense_type != crate::journal::ExpenseType::Routine
            && !expenses.any(|p| p.amount > 0))
    {
        return Err(Error::Invalid("invalid spending labels"));
    }
    if entry.id.trim().is_empty() || entry.id.chars().any(char::is_control) {
        return Err(Error::Invalid("transaction id"));
    }
    if let Source::Statement { provider, id } = &entry.source
        && (provider.trim().is_empty() || id.trim().is_empty())
    {
        return Err(Error::Invalid("statement identity"));
    }
    if let Source::Extension { id, version } = &entry.source
        && (id.is_empty()
            || id.len() > 40
            || !id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || version.is_empty()
            || version.len() > 40
            || !version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+')))
    {
        return Err(Error::Invalid("extension source"));
    }
    Ok(())
}

/// Validates before touching SQLite. Editing replaces the postings as one unit.
pub fn save(connection: &Connection, entry: &Transaction) -> Result<(), Error> {
    let tx = connection.unchecked_transaction()?;
    save_in_transaction(&tx, entry)?;
    tx.commit()?;
    Ok(())
}

/// Saving the correction and remembering the exact name are one decision.
pub fn save_with_merchant_rule(
    c: &Connection,
    entry: &Transaction,
    expected: Option<&Account>,
) -> Result<crate::import::audit::MappingChange, Error> {
    use crate::account::AccountKind;
    use crate::import::audit::MappingChange;
    let tx = c.unchecked_transaction()?;
    if tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM finance_import_drafts)",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        return Ok(MappingChange::Reviewing);
    }
    let mut rules = rules(&tx)?;
    if rules.payees.get(&entry.payee) != expected
        || !tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM finance_transactions WHERE id=?1 AND payee=?2)",
            params![entry.id, entry.payee],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Ok(MappingChange::Stale);
    }
    let mut expenses = entry
        .postings
        .iter()
        .filter(|p| p.account.kind() == AccountKind::Expenses && p.amount > 0);
    let Some(posting) = expenses.next() else {
        return Err(Error::Invalid("expected a purchase"));
    };
    if expenses.next().is_some() || entry.payee.trim().is_empty() || !entry.category_corrected {
        return Err(Error::Invalid("expected one merchant correction"));
    }
    rules.remember_payee(&entry.payee, posting.account.clone());
    save_in_transaction(&tx, entry)?;
    save_rules_in_transaction(&tx, &rules)?;
    tx.commit()?;
    Ok(MappingChange::Saved)
}

/// Joins the host's draft-confirmation transaction so the ledger write and
/// removal of its draft either both happen or neither does.
pub fn save_in_transaction(tx: &sqlite::Transaction<'_>, entry: &Transaction) -> Result<(), Error> {
    save_entries_in_transaction(tx, [entry])
}

/// The set of archived accounts cannot change while a confirmed batch is written.
pub(crate) fn save_entries_in_transaction<'a>(
    tx: &sqlite::Transaction<'_>,
    entries: impl IntoIterator<Item = &'a Transaction>,
) -> Result<(), Error> {
    let archived = archived_accounts(tx)?;
    for entry in entries {
        require_regular_entry(entry)?;
        for posting in entry
            .own_postings()
            .filter(|p| archived.contains(&p.account))
        {
            // Allow an existing entry to keep its original, now archived account.
            let was_used: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM finance_postings
                 WHERE transaction_id=?1 AND account=?2)",
                params![entry.id, posting.account.as_str()],
                |r| r.get(0),
            )?;
            if !was_used {
                return Err(Error::Invalid("archived account"));
            }
        }
        write_entry(tx, entry)?;
    }
    Ok(())
}

fn require_regular_entry(entry: &Transaction) -> Result<(), Error> {
    if matches!(entry.source, Source::Investment { .. })
        || entry.id.starts_with("trade:")
        || entry.postings.iter().any(|p| p.account.is_holding())
    {
        return Err(Error::Invalid(
            "investment entries must be changed through trades",
        ));
    }
    Ok(())
}

pub(crate) fn save_investment(
    tx: &sqlite::Transaction<'_>,
    entry: &Transaction,
) -> Result<(), Error> {
    if !matches!(&entry.source,Source::Investment {trade_id} if entry.id == format!("trade:{trade_id}"))
    {
        return Err(Error::Invalid("investment identity"));
    }
    write_entry(tx, entry)
}

fn write_entry(tx: &sqlite::Transaction<'_>, entry: &Transaction) -> Result<(), Error> {
    validate_entry(entry)?;
    for posting in &entry.postings {
        keep_account(tx, &posting.account)?;
    }
    let (provider, source_id) = match &entry.source {
        Source::Statement { provider, id } => (Some(provider.as_str()), Some(id.as_str())),
        _ => (None, None),
    };
    let expense_type = match entry.expense_type {
        crate::journal::ExpenseType::Routine => "routine",
        crate::journal::ExpenseType::Fixed => "fixed",
        crate::journal::ExpenseType::OneOff => "one_off",
    };
    tx.prepare_cached(
        "INSERT INTO finance_transactions (id, at, payee, note, source, source_provider,
         source_id, expense_type, category_corrected, original_at, time_unknown)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(id) DO UPDATE SET original_at=excluded.original_at, time_unknown=excluded.time_unknown, expense_type=excluded.expense_type,
         category_corrected=excluded.category_corrected, at=excluded.at, payee=excluded.payee,
         note=excluded.note, source=excluded.source, source_provider=excluded.source_provider,
         source_id=excluded.source_id",
    )?
    .execute(params![
        entry.id,
        entry.at.to_string(),
        entry.payee,
        entry.note,
        serde_json::to_string(&entry.source)?,
        provider,
        source_id,
        expense_type,
        entry.category_corrected, entry.original_at.map(|v|v.to_string()),entry.time_unknown
    ])?;
    let replaced = tx
        .prepare_cached("DELETE FROM finance_postings WHERE transaction_id=?1")?
        .execute([&entry.id])?
        > 0;
    let mut insert = tx.prepare_cached(
        "INSERT INTO finance_postings (transaction_id, position, account, amount) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for (position, posting) in entry.postings.iter().enumerate() {
        insert.execute(params![
            entry.id,
            position as i64,
            posting.account.as_str(),
            posting.amount
        ])?;
    }
    if replaced && !crate::import::refunds::links(tx, &entry.id)?.is_empty() {
        crate::import::refunds::validate(tx, &transactions(tx)?)?;
    }
    Ok(())
}

/// Reads every entry, ordered by its civil date/time. No bad row is skipped.
pub fn transactions(connection: &Connection) -> Result<Vec<Transaction>, Error> {
    let known: HashSet<Account> = accounts(connection)?.into_iter().collect();
    let mut postings: BTreeMap<String, Vec<Posting>> = BTreeMap::new();
    let mut query = connection.prepare("SELECT transaction_id, position, account, amount FROM finance_postings ORDER BY transaction_id, position")?;
    let rows = query.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, i64>(3)?,
        ))
    })?;
    for row in rows {
        let (id, position, name, amount) = row?;
        let account = account(&name)?;
        if !known.contains(&account) {
            return Err(Error::Invalid("missing posting account"));
        }
        let list = postings.entry(id).or_default();
        if position != list.len() as i64 {
            return Err(Error::Invalid("posting order"));
        }
        list.push(Posting { account, amount });
    }
    let mut query = connection.prepare("SELECT id, at, payee, note, source, source_provider, source_id, expense_type, category_corrected, original_at, time_unknown FROM finance_transactions ORDER BY at, id")?;
    let rows = query.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, Option<String>>(6)?,
            r.get::<_, String>(7)?,
            r.get::<_, bool>(8)?,
            r.get::<_, Option<String>>(9)?,
            r.get::<_, bool>(10)?,
        ))
    })?;
    let mut result = Vec::new();
    let mut identities = HashSet::new();
    for row in rows {
        let (
            id,
            at,
            payee,
            note,
            source,
            provider,
            source_id,
            expense_type,
            category_corrected,
            original_at,
            time_unknown,
        ) = row?;
        let source: Source = serde_json::from_str(&source)?;
        match &source {
            Source::Statement { provider: p, id: i } => {
                if provider.as_ref() != Some(p)
                    || source_id.as_ref() != Some(i)
                    || !identities.insert((p.clone(), i.clone()))
                {
                    return Err(Error::Invalid("statement identity mismatch or duplicate"));
                }
            }
            _ if provider.is_some() || source_id.is_some() => {
                return Err(Error::Invalid("unexpected statement identity"));
            }
            _ => {}
        }
        let entry = Transaction {
            original_at: original_at
                .map(|s| s.parse())
                .transpose()
                .map_err(|_| Error::Invalid("invalid original time"))?,
            time_unknown,
            expense_type: match expense_type.as_str() {
                "routine" => crate::journal::ExpenseType::Routine,
                "fixed" => crate::journal::ExpenseType::Fixed,
                "one_off" => crate::journal::ExpenseType::OneOff,
                _ => return Err(Error::Invalid("expense type")),
            },
            category_corrected,
            postings: postings.remove(&id).unwrap_or_default(),
            id,
            at: at.parse().map_err(|_| Error::Invalid("transaction date"))?,
            payee,
            note,
            source,
        };
        validate_entry(&entry)?;
        result.push(entry);
    }
    if !postings.is_empty() {
        return Err(Error::Invalid("orphan postings"));
    }
    Ok(result)
}

pub fn remove(connection: &Connection, id: &str) -> Result<Transaction, Error> {
    Ok(remove_matching(connection, id, None)?.entry)
}

/// Deletes only the snapshot the owner confirmed, including its observation.
pub fn remove_confirmed(
    connection: &Connection,
    expected: &Transaction,
) -> Result<RemovedTransaction, Error> {
    remove_matching(connection, &expected.id, Some(expected))
}

fn remove_matching(
    connection: &Connection,
    id: &str,
    expected: Option<&Transaction>,
) -> Result<RemovedTransaction, Error> {
    let tx = connection.unchecked_transaction()?;
    let removed = remove_in_transaction(&tx, id, expected)?;
    tx.commit()?;
    Ok(removed)
}

/// Join a host receipt transaction, but never discard associated evidence
/// that the review and its inverse cannot represent.
pub fn remove_plain_in_transaction(
    tx: &sqlite::Transaction<'_>,
    expected: &Transaction,
) -> Result<(), Error> {
    let id = &expected.id;
    if !matches!(expected.source, Source::Manual)
        || balance_checks(tx)?.iter().any(|c| &c.id == id)
        || !crate::import::refunds::links(tx, id)?.is_empty()
        || crate::import::receipts::proof::get(tx, id)?.is_some()
        || !crate::import::receipts::linked(tx, id)?.is_empty()
    {
        return Err(Error::RecordChanged);
    }
    remove_in_transaction(tx, id, Some(expected))?;
    Ok(())
}

fn remove_in_transaction(
    tx: &sqlite::Transaction<'_>,
    id: &str,
    expected: Option<&Transaction>,
) -> Result<RemovedTransaction, Error> {
    let entry = transactions(tx)?
        .into_iter()
        .find(|t| t.id == id)
        .ok_or(Error::Missing)?;
    if expected.is_some_and(|expected| expected != &entry) {
        return Err(Error::RecordChanged);
    }
    require_regular_entry(&entry)?;
    let balance_check = balance_checks(tx)?.into_iter().find(|c| c.id == id);
    let refunds = crate::import::refunds::links(tx, id)?;
    tx.execute(
        "DELETE FROM finance_refunds WHERE refund_id=?1 OR purchase_id=?1",
        [id],
    )?;
    let proof = crate::import::receipts::proof::get(tx, id)?;
    tx.execute(
        "DELETE FROM finance_payment_proofs WHERE transaction_id=?1",
        [id],
    )?;
    let linked_receipts = crate::import::receipts::linked(tx, id)?;
    if !linked_receipts.is_empty() {
        tx.execute(
            "DELETE FROM finance_receipt_links WHERE transaction_id=?1",
            [id],
        )?;
    }
    // Explicit deletion also works for test/host connections without FK enforcement.
    tx.execute("DELETE FROM finance_postings WHERE transaction_id=?1", [id])?;
    tx.execute("DELETE FROM finance_transactions WHERE id=?1", [id])?;
    tx.execute("DELETE FROM finance_balance_checks WHERE id=?1", [id])?;

    Ok(RemovedTransaction {
        entry,
        balance_check,
        proof,
        linked_receipts,
        refunds,
    })
}

/// Undo joins one transaction and never replaces a reused identity or recreates
/// an account whose name changed after deletion.
pub fn restore_removed(connection: &Connection, removed: &RemovedTransaction) -> Result<(), Error> {
    let tx = connection.unchecked_transaction()?;
    restore_in_transaction(&tx, removed)?;
    tx.commit()?;
    Ok(())
}

/// Restore in a host transaction that also restores dependent record links.
pub fn restore_in_transaction(
    tx: &sqlite::Transaction<'_>,
    removed: &RemovedTransaction,
) -> Result<(), Error> {
    let entry = &removed.entry;
    require_regular_entry(entry)?;
    validate_entry(entry)?;
    let occupied: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM finance_transactions WHERE id=?1)
             OR EXISTS(SELECT 1 FROM finance_balance_checks WHERE id=?1)",
        [&entry.id],
        |r| r.get(0),
    )?;
    if occupied {
        return Err(Error::RecordChanged);
    }
    if let Source::Statement { provider, id } = &entry.source {
        let occupied: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM finance_transactions WHERE source_provider=?1 AND source_id=?2)",
            params![provider, id],
            |r| r.get(0),
        )?;
        if occupied {
            return Err(Error::RecordChanged);
        }
    }
    let known: HashSet<_> = accounts(tx)?.into_iter().collect();
    if entry.postings.iter().any(|p| !known.contains(&p.account)) {
        return Err(Error::RecordChanged);
    }
    if let Some(check) = &removed.balance_check {
        if check.id != entry.id || !check.account.is_cash() || check.day > check.checked_at.date() {
            return Err(Error::Invalid("balance check"));
        }
        if !known.contains(&check.account) {
            return Err(Error::RecordChanged);
        }
    }
    // Undo restores the exact original accounts even if they are now archived.
    write_entry(tx, entry)?;
    if let Some(proof) = &removed.proof {
        proof.insert(tx, &entry.id)?;
    }
    if !removed.refunds.is_empty() {
        for (refund, purchase) in &removed.refunds {
            if refund != &entry.id && purchase != &entry.id {
                return Err(Error::RecordChanged);
            }
            crate::import::refunds::insert(tx, refund, purchase)?;
        }
        crate::import::refunds::validate(tx, &transactions(tx)?)?;
    }
    for receipt in &removed.linked_receipts {
        crate::import::receipts::group::link(tx, &entry.id, receipt)?;
    }
    if let Some(check) = &removed.balance_check {
        tx.execute("INSERT INTO finance_balance_checks(id,account,day,actual,checked_at) VALUES(?1,?2,?3,?4,?5)", params![check.id,check.account.as_str(),check.day.to_string(),check.actual,check.checked_at.to_string()])?;
    }
    Ok(())
}

pub fn rules(connection: &Connection) -> Result<Rules, Error> {
    let known: HashSet<Account> = accounts(connection)?.into_iter().collect();
    let archived = archived_accounts(connection)?;
    let mut result = Rules::default();
    let mut seen = HashSet::new();
    let mut query =
        connection.prepare("SELECT kind, provider, pattern, account FROM finance_mapping_rules")?;
    let rows = query.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
        ))
    })?;
    for row in rows {
        let (kind, provider, pattern, name) = row?;
        let account = account(&name)?;
        if !known.contains(&account)
            || archived.contains(&account)
            || !seen.insert((kind.clone(), provider.clone(), pattern.clone()))
        {
            return Err(Error::Invalid("mapping account or duplicate"));
        }
        match kind.as_str() {
            "method" if account.is_cash() && !provider.is_empty() => {
                result
                    .methods
                    .entry(provider)
                    .or_default()
                    .insert(pattern, account);
            }
            "payee"
                if provider.is_empty()
                    && matches!(account.kind(), AccountKind::Expenses | AccountKind::Income) =>
            {
                result.payees.insert(pattern, account);
            }
            _ => return Err(Error::Invalid("mapping kind")),
        }
    }
    Ok(result)
}

/// Replaces the confirmed mapping rules in one transaction.
pub fn save_rules(connection: &Connection, rules: &Rules) -> Result<(), Error> {
    let tx = connection.unchecked_transaction()?;
    save_rules_in_transaction(&tx, rules)?;
    tx.commit()?;
    Ok(())
}

pub fn save_rules_in_transaction(tx: &sqlite::Transaction<'_>, rules: &Rules) -> Result<(), Error> {
    let archived = archived_accounts(tx)?;
    tx.execute("DELETE FROM finance_mapping_rules", [])?;
    for (provider, methods) in &rules.methods {
        for (pattern, account) in methods {
            if provider.is_empty() || !account.is_cash() || archived.contains(account) {
                return Err(Error::Invalid("payment method account"));
            }
            keep_account(tx, account)?;
            tx.execute(
                "INSERT INTO finance_mapping_rules VALUES ('method', ?1, ?2, ?3)",
                params![provider, pattern, account.as_str()],
            )?;
        }
    }
    for (payee, account) in &rules.payees {
        if !matches!(account.kind(), AccountKind::Expenses | AccountKind::Income) {
            return Err(Error::Invalid("payee category"));
        }
        keep_account(tx, account)?;
        tx.execute(
            "INSERT INTO finance_mapping_rules VALUES ('payee', '', ?1, ?2)",
            params![payee, account.as_str()],
        )?;
    }
    Ok(())
}

/// Validates imported databases independently of their declared constraints.
pub fn validate(connection: &Connection) -> Result<(), Error> {
    validated_ledger(connection)?;
    // Reconciliation snapshots are not ledger inputs. Validate all on restore,
    // and only the requested pages when browsing the local history.
    crate::import::audit::history::validate(connection)
}

/// Full integrity validation with the exact checked ledger rows returned to
/// the caller. Opening the app must not repeatedly scan and decode postings.
pub fn validated_ledger(
    connection: &Connection,
) -> Result<(Vec<Transaction>, crate::holdings::Book), Error> {
    let entries = transactions(connection)?;
    account_purposes(connection)?;
    account_references(connection)?;
    crate::plans::load(connection)?;
    crate::currency::validate(connection).map_err(|_| Error::Invalid("exchange rate"))?;
    crate::history::validate(connection).map_err(|_| Error::Invalid("price history"))?;
    crate::valuation::validate(connection).map_err(|_| Error::Invalid("valuation snapshots"))?;
    rules(connection)?;
    crate::import::store::validate(connection)?;
    crate::import::receipts::validate(connection)?;
    crate::import::refunds::validate(connection, &entries)?;
    crate::catalog::validate(connection).map_err(|_| Error::Invalid("security binding"))?;
    balance_checks(connection)?;
    crate::market::validate(connection).map_err(|_| Error::Invalid("market quote"))?;
    let book = crate::holdings::store::load(connection)
        .map_err(|_| Error::Invalid("holdings do not match the journal"))?;
    crate::holdings::store::validate_loaded(&book, &accounts(connection)?, &entries)
        .map_err(|_| Error::Invalid("holdings do not match the journal"))?;
    Ok((entries, book))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::{self, Entry};

    fn entry(id: &str, amount: i64) -> Transaction {
        journal::spend(
            Entry {
                id: id.into(),
                at: jiff::civil::date(2026, 11, 14).at(12, 30, 0, 0),
                payee: "Lunch".into(),
                note: String::new(),
                source: Source::Manual,
            },
            &Account::parse("资产:现金").unwrap(),
            &defaults::expense("餐饮"),
            amount,
        )
        .unwrap()
    }

    fn removal_db() -> Connection {
        navi_storage::memory(&[crate::SCHEMA]).unwrap()
    }

    #[test]
    fn repeated_renames_and_name_reuse_do_not_reassign_references() {
        let db = removal_db();
        let first = Account::parse("资产:工资卡").unwrap();
        let second = Account::parse("资产:日常卡").unwrap();
        let third = Account::parse("资产:生活费").unwrap();
        create_account(&db, &first).unwrap();
        let tx = db.unchecked_transaction().unwrap();
        rename_account(&tx, &first, &second).unwrap();
        rename_account(&tx, &second, &third).unwrap();
        tx.commit().unwrap();
        create_account(&db, &first).unwrap();
        let refs = account_references(&db).unwrap();
        assert_eq!(refs[&third], first.as_str());
        assert!(refs[&first].starts_with('@'));
        let tx = db.unchecked_transaction().unwrap();
        rename_account(&tx, &first, &second).unwrap();
        tx.rollback().unwrap();
        assert_eq!(account_references(&db).unwrap(), refs);
    }

    fn check(id: &str, actual: i64) -> BalanceCheck {
        BalanceCheck {
            id: id.into(),
            account: Account::parse("资产:现金").unwrap(),
            day: jiff::civil::date(2026, 11, 14),
            actual,
            checked_at: jiff::civil::date(2026, 11, 15).at(8, 0, 0, 0),
        }
    }

    fn ledger_snapshot(db: &Connection) -> (Vec<Transaction>, Vec<BalanceCheck>, Vec<Account>) {
        (
            transactions(db).unwrap(),
            balance_checks(db).unwrap(),
            accounts(db).unwrap(),
        )
    }

    #[test]
    fn balance_confirmation_rejects_an_unrepresentable_book_without_writing_receipt() {
        let db = removal_db();
        save(&db, &entry("max", i64::MAX)).unwrap();
        save(&db, &entry("extra", 2)).unwrap();
        let before = ledger_snapshot(&db);
        let observed = check("bad-check", i64::MIN);
        assert!(matches!(
            confirm_balance(&db, &observed, i64::MIN),
            Err(Error::Invalid("balance overflow"))
        ));
        assert_eq!(ledger_snapshot(&db), before);
    }

    #[test]
    fn stale_rules_never_partially_save_a_correction() {
        use crate::import::audit::MappingChange;
        let db = removal_db();
        let buy = entry("a", 2000);
        save(&db, &buy).unwrap();
        let mut changed = buy.clone();
        changed.expense_type = journal::ExpenseType::OneOff;
        changed.category_corrected = true;
        let shop = defaults::expense("购物");
        changed
            .postings
            .iter_mut()
            .find(|p| p.amount > 0)
            .unwrap()
            .account = shop.clone();
        assert_eq!(
            save_with_merchant_rule(&db, &changed, Some(&shop)).unwrap(),
            MappingChange::Stale
        );
        assert_eq!(transactions(&db).unwrap(), [buy]);
        assert_eq!(
            save_with_merchant_rule(&db, &changed, None).unwrap(),
            MappingChange::Saved
        );
        assert_eq!(transactions(&db).unwrap(), [changed]);
        assert_eq!(rules(&db).unwrap().payees["Lunch"], shop);
    }

    #[test]
    fn regular_removal_and_undo_preserve_exact_postings_and_source_metadata() {
        for source in [
            Source::Manual,
            Source::Statement {
                provider: "alipay".into(),
                id: "reference-123".into(),
            },
            Source::Recognition {
                model: "owner-model".into(),
                prompt_version: "v1".into(),
            },
        ] {
            let db = removal_db();
            let mut original = entry("one", 3151);
            original.source = source;
            original.note = "original note".into();
            save(&db, &original).unwrap();
            save(&db, &entry("two", 5)).unwrap();
            let before = ledger_snapshot(&db);
            let removed = remove_confirmed(&db, &original).unwrap();
            assert_eq!(removed.entry, original);
            assert_eq!(removed.balance_check, None);
            assert_eq!(transactions(&db).unwrap(), [entry("two", 5)]);
            assert_eq!(accounts(&db).unwrap(), before.2);
            restore_removed(&db, &removed).unwrap();
            assert_eq!(ledger_snapshot(&db), before);
        }
    }

    #[test]
    fn opening_and_adjustment_removal_and_undo_restore_the_original_observation() {
        for with_history in [false, true] {
            let db = removal_db();
            let original_check = check("balance", 10_001);
            create_account(&db, &original_check.account).unwrap();
            let expected = if with_history {
                save(&db, &entry("spend", 3151)).unwrap();
                -3151
            } else {
                0
            };
            let original = confirm_balance(&db, &original_check, expected)
                .unwrap()
                .unwrap();
            assert!(original.postings.iter().any(|p| p.account
                == if with_history {
                    defaults::adjustment()
                } else {
                    defaults::opening()
                }));
            let other_check = check("zero-difference", original_check.actual);
            assert_eq!(
                confirm_balance(&db, &other_check, original_check.actual).unwrap(),
                None
            );
            let before = ledger_snapshot(&db);
            let removed = remove_confirmed(&db, &original).unwrap();
            assert_eq!(removed.entry, original);
            assert_eq!(removed.balance_check, Some(original_check));
            assert_eq!(
                balance_checks(&db).unwrap().as_slice(),
                std::slice::from_ref(&other_check)
            );
            assert!(!transactions(&db).unwrap().contains(&original));
            restore_removed(&db, &removed).unwrap();
            assert_eq!(ledger_snapshot(&db), before);
            // The original public deletion API also removes its check atomically.
            assert_eq!(remove(&db, &original.id).unwrap(), original);
            assert_eq!(balance_checks(&db).unwrap(), [other_check]);
        }
    }

    #[test]
    fn balance_check_write_failures_roll_back_the_entire_delete_or_undo() {
        let db = removal_db();
        let observation = check("balance", 10_001);
        create_account(&db, &observation.account).unwrap();
        let original = confirm_balance(&db, &observation, 0).unwrap().unwrap();
        let before = ledger_snapshot(&db);
        db.execute_batch("CREATE TRIGGER fail_delete_check BEFORE DELETE ON finance_balance_checks BEGIN SELECT RAISE(ABORT, 'simulated full disk'); END;").unwrap();
        assert!(matches!(
            remove_confirmed(&db, &original),
            Err(Error::Sql(_))
        ));
        assert_eq!(ledger_snapshot(&db), before);
        assert!(matches!(remove(&db, &original.id), Err(Error::Sql(_))));
        assert_eq!(ledger_snapshot(&db), before);
        db.execute_batch("DROP TRIGGER fail_delete_check").unwrap();
        let removed = remove_confirmed(&db, &original).unwrap();
        let after = ledger_snapshot(&db);
        db.execute_batch("CREATE TRIGGER fail_insert_check BEFORE INSERT ON finance_balance_checks BEGIN SELECT RAISE(ABORT, 'simulated full disk'); END;").unwrap();
        assert!(matches!(restore_removed(&db, &removed), Err(Error::Sql(_))));
        assert_eq!(ledger_snapshot(&db), after);
        db.execute_batch("DROP TRIGGER fail_insert_check").unwrap();
        restore_removed(&db, &removed).unwrap();
        assert_eq!(ledger_snapshot(&db), before);
    }

    #[test]
    fn stale_deletion_and_reused_entry_or_statement_identities_are_refused() {
        let db = removal_db();
        let original = entry("one", 3151);
        save(&db, &original).unwrap();
        // Even metadata-only edits invalidate the confirmed snapshot.
        let mut newer = original.clone();
        newer.note = "edited".into();
        save(&db, &newer).unwrap();
        let before = ledger_snapshot(&db);
        assert!(matches!(
            remove_confirmed(&db, &original),
            Err(Error::RecordChanged)
        ));
        assert_eq!(ledger_snapshot(&db), before);
        let removed = remove_confirmed(&db, &newer).unwrap();
        assert!(matches!(remove_confirmed(&db, &newer), Err(Error::Missing)));
        save(&db, &original).unwrap();
        let before = ledger_snapshot(&db);
        assert!(matches!(
            restore_removed(&db, &removed),
            Err(Error::RecordChanged)
        ));
        assert_eq!(ledger_snapshot(&db), before);

        let mut statement = entry("statement", 500);
        statement.source = Source::Statement {
            provider: "alipay".into(),
            id: "same-reference".into(),
        };
        save(&db, &statement).unwrap();
        let removed = remove_confirmed(&db, &statement).unwrap();
        statement.id = "reimported".into();
        save(&db, &statement).unwrap();
        let before = ledger_snapshot(&db);
        assert!(matches!(
            restore_removed(&db, &removed),
            Err(Error::RecordChanged)
        ));
        assert_eq!(ledger_snapshot(&db), before);
    }

    #[test]
    fn undo_refuses_reused_check_ids_even_when_the_deleted_entry_had_no_check() {
        for had_check in [false, true] {
            let db = removal_db();
            let observation = check("same-id", 10_001);
            create_account(&db, &observation.account).unwrap();
            let original = if had_check {
                confirm_balance(&db, &observation, 0).unwrap().unwrap()
            } else {
                let original = entry("same-id", 100);
                save(&db, &original).unwrap();
                original
            };
            let removed = remove_confirmed(&db, &original).unwrap();
            let replacement = check("same-id", 0);
            assert_eq!(confirm_balance(&db, &replacement, 0).unwrap(), None);
            let before = ledger_snapshot(&db);
            assert!(matches!(
                restore_removed(&db, &removed),
                Err(Error::RecordChanged)
            ));
            assert_eq!(ledger_snapshot(&db), before);
        }
    }

    #[test]
    fn undo_never_resurrects_an_account_renamed_after_deletion() {
        for had_check in [false, true] {
            let db = removal_db();
            let observation = check("balance", 10_001);
            create_account(&db, &observation.account).unwrap();
            let original = if had_check {
                confirm_balance(&db, &observation, 0).unwrap().unwrap()
            } else {
                let original = entry("one", 3151);
                save(&db, &original).unwrap();
                original
            };
            let removed = remove_confirmed(&db, &original).unwrap();
            let renamed = Account::parse("资产:改名现金").unwrap();
            let tx = db.unchecked_transaction().unwrap();
            rename_account(&tx, &observation.account, &renamed).unwrap();
            tx.commit().unwrap();
            let before = ledger_snapshot(&db);
            assert!(matches!(
                restore_removed(&db, &removed),
                Err(Error::RecordChanged)
            ));
            assert_eq!(ledger_snapshot(&db), before);
            assert!(!accounts(&db).unwrap().contains(&observation.account));
        }
    }

    #[test]
    fn ledger_delete_and_undo_cannot_bypass_holdings() {
        use crate::holdings::{self, Kind, Security, Trade, store};
        let db = removal_db();
        let security = Security::new("etf", "ETF").unwrap();
        let today = jiff::civil::date(2026, 11, 15);
        let trade = Trade {
            id: "opening".into(),
            security: security.id.clone(),
            at: today.at(12, 0, 0, 0),
            kind: Kind::Opening,
            quantity: holdings::parse_units("10").unwrap(),
            price: holdings::parse_units("2").unwrap(),
            amount: 0,
            fee: 0,
            cash: None,
        };
        store::add_trade(&db, Some(&security), &trade, today).unwrap();
        let original = transactions(&db).unwrap().pop().unwrap();
        let before = ledger_snapshot(&db);
        assert!(matches!(remove(&db, &original.id), Err(Error::Invalid(_))));
        assert!(matches!(
            remove_confirmed(&db, &original),
            Err(Error::Invalid(_))
        ));
        assert_eq!(ledger_snapshot(&db), before);
        store::validate(&db).unwrap();
        store::remove_trade(&db, &trade.id).unwrap();
        let after = ledger_snapshot(&db);
        let removed = RemovedTransaction {
            proof: None,
            entry: original,
            balance_check: None,
            linked_receipts: Vec::new(),
            refunds: Vec::new(),
        };
        assert!(matches!(
            restore_removed(&db, &removed),
            Err(Error::Invalid(_))
        ));
        // Neither a disguised source nor a changed id can bypass the guard.
        let mut disguised = removed.clone();
        disguised.entry.source = Source::Manual;
        assert!(matches!(
            restore_removed(&db, &disguised),
            Err(Error::Invalid(_))
        ));
        disguised.entry.id = "ordinary".into();
        assert!(matches!(
            restore_removed(&db, &disguised),
            Err(Error::Invalid(_))
        ));
        assert_eq!(ledger_snapshot(&db), after);
        store::validate(&db).unwrap();
    }

    #[test]
    fn saves_edits_and_deletes_survive_reopen_with_exact_minor_units() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger.sqlite");
        let db = navi_storage::open(&path, &[crate::SCHEMA]).unwrap();
        ensure_defaults(&db).unwrap();
        save(&db, &entry("one", 3151)).unwrap();
        save(&db, &entry("two", 1)).unwrap();
        save(&db, &entry("one", 9999)).unwrap();
        drop(db);
        let db = navi_storage::open(&path, &[crate::SCHEMA]).unwrap();
        let rows = transactions(&db).unwrap();
        assert_eq!(rows, [entry("one", 9999), entry("two", 1)]);
        assert_eq!(journal::balances(&rows)[&defaults::expense("餐饮")], 10000);
        assert_eq!(remove(&db, "one").unwrap(), entry("one", 9999));
        assert_eq!(transactions(&db).unwrap(), [entry("two", 1)]);
        assert_eq!(
            db.query_row("SELECT count(*) FROM finance_postings", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            2
        );
    }

    #[test]
    fn invalid_or_failed_edits_leave_original_postings_and_accounts_intact() {
        let db = navi_storage::memory(&[crate::SCHEMA]).unwrap();
        save(&db, &entry("one", 3150)).unwrap();
        let mut invalid = entry("one", 5000);
        invalid.postings[0].amount = 5001;
        assert!(save(&db, &invalid).is_err());
        db.execute_batch("CREATE TRIGGER fail_second BEFORE INSERT ON finance_postings WHEN NEW.position = 1 BEGIN SELECT RAISE(ABORT, 'simulated full disk'); END;").unwrap();
        let mut changed = entry("one", 5000);
        changed.postings[1].account = Account::parse("资产:新卡").unwrap();
        assert!(save(&db, &changed).is_err());
        assert_eq!(transactions(&db).unwrap(), [entry("one", 3150)]);
        assert!(!accounts(&db).unwrap().iter().any(|a| a.name() == "新卡"));
    }

    #[test]
    fn statement_identity_is_unique_across_transaction_ids_and_rules_round_trip() {
        let db = navi_storage::memory(&[crate::SCHEMA]).unwrap();
        let mut one = entry("one", 3150);
        one.source = Source::Statement {
            provider: "alipay".into(),
            id: "ref1".into(),
        };
        save(&db, &one).unwrap();
        let mut duplicate = one.clone();
        duplicate.id = "two".into();
        assert!(save(&db, &duplicate).is_err());
        assert_eq!(transactions(&db).unwrap(), [one]);
        let mut mapping = Rules::default();
        mapping.remember_method(
            crate::statement::Provider::Alipay,
            "余额",
            Account::parse("资产:支付宝余额").unwrap(),
        );
        mapping.remember_payee("Lunch", defaults::expense("餐饮"));
        save_rules(&db, &mapping).unwrap();
        assert_eq!(rules(&db).unwrap(), mapping);
        let mut invalid = mapping.clone();
        invalid
            .payees
            .insert("Bad".into(), Account::parse("资产:现金").unwrap());
        assert!(save_rules(&db, &invalid).is_err());
        assert_eq!(rules(&db).unwrap(), mapping);
    }

    #[test]
    fn malformed_balances_references_and_source_metadata_are_rejected() {
        let db = navi_storage::memory(&[crate::SCHEMA]).unwrap();
        save(&db, &entry("one", 3150)).unwrap();
        db.execute(
            "UPDATE finance_postings SET amount=3149 WHERE position=0",
            [],
        )
        .unwrap();
        assert!(validate(&db).is_err());
        save(&db, &entry("one", 3150)).unwrap();
        db.execute_batch(
            "PRAGMA foreign_keys=OFF; DELETE FROM finance_accounts WHERE name='资产:现金';",
        )
        .unwrap();
        assert!(validate(&db).is_err());
        save(&db, &entry("one", 3150)).unwrap();
        db.execute(
            "UPDATE finance_transactions SET source_provider='alipay', source_id='fake'",
            [],
        )
        .unwrap();
        assert!(validate(&db).is_err());
    }
}
