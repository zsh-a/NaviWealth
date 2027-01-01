//! From statement rows to balanced transactions for the owner to confirm.
//! A row's payment method names one of the owner's accounts (asked once,
//! then remembered per provider); its payee or the statement's category
//! picks the expense or income account. Each candidate is new, a duplicate
//! (its provider id is already in the journal or earlier in the statement)
//! or a possible duplicate (the same amount on the same account within a
//! day, or near-simultaneous wallet and bank evidence). Nothing is kept
//! here; the client keeps what is confirmed.

pub mod audit;
mod payment_match;
pub mod receipts;
pub mod refunds;
pub mod store;
use crate::currency::Currency;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use jiff::civil::{Date, DateTime};
use serde::{Deserialize, Serialize};

use crate::{
    account::{Account, AccountKind, defaults},
    journal::{self, Entry, Source, Transaction},
    statement::{Kind, Provider, Report, Row},
};

/// What the owner taught the import.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Rules {
    /// `provider key → payment method → own account`.
    pub methods: BTreeMap<String, BTreeMap<String, Account>>,
    /// `payee → expense or income account`, across providers.
    pub payees: BTreeMap<String, Account>,
}

impl Rules {
    pub fn exact_mapping(&self, provider: Option<&str>, name: &str) -> Option<&Account> {
        match provider {
            Some(key) => self.methods.get(key)?.get(name),
            None => self.payees.get(name),
        }
    }

    pub fn set_mapping(
        &mut self,
        provider: Option<&str>,
        name: &str,
        replacement: Option<Account>,
    ) {
        match (provider, replacement) {
            (Some(p), Some(account)) => {
                self.methods
                    .entry(p.to_owned())
                    .or_default()
                    .insert(name.to_owned(), account);
            }
            (Some(p), None) => {
                self.forget_method(p, name);
            }
            (None, Some(category)) => self.remember_payee(name, category),
            (None, None) => {
                self.payees.remove(name);
            }
        }
    }

    /// Remembers that `method` on `provider`'s statements is `account`.
    pub fn remember_method(&mut self, provider: Provider, method: &str, account: Account) {
        if account.is_cash() {
            self.set_mapping(Some(provider.key()), method, Some(account));
        }
    }

    /// Remembers `payee`'s category.
    pub fn remember_payee(&mut self, payee: &str, account: Account) {
        if matches!(account.kind(), AccountKind::Expenses | AccountKind::Income) {
            self.payees.insert(payee.to_owned(), account);
        }
    }

    /// Forgets one remembered payment-method mapping. Returns whether a rule existed.
    pub fn forget_method(&mut self, provider_key: &str, method: &str) -> bool {
        let Some(methods) = self.methods.get_mut(provider_key) else {
            return false;
        };
        let removed = methods.remove(method).is_some();
        if methods.is_empty() {
            self.methods.remove(provider_key);
        }
        removed
    }

    /// All `(provider_key, method)` pairs currently mapped to `account`.
    pub fn methods_for_account(&self, account: &Account) -> Vec<(String, String)> {
        let mut pairs = Vec::new();
        for (provider, methods) in &self.methods {
            for (method, mapped) in methods {
                if mapped == account {
                    pairs.push((provider.clone(), method.clone()));
                }
            }
        }
        pairs
    }

    /// Resolves `method` for `provider`: prefers an exact mapping on `provider`,
    /// then falls back to one unambiguous card, including a different spelling
    /// of a known bank's name in a receipt and a statement.
    pub fn resolve_method(&self, provider: &Provider, method: &str) -> Option<Account> {
        if let Some(exact) = self.exact_mapping(Some(provider.key()), method) {
            return Some(exact.clone());
        }
        let target = card_signature(method)?;
        let mut matched: Option<&Account> = None;
        let bank = sms_bank(method);
        for (other_provider, methods) in &self.methods {
            for (other_method, account) in methods {
                let Some(candidate) = card_signature(other_method) else {
                    continue;
                };
                if !candidate.matches(target) {
                    continue;
                }
                // Same-provider spelling variants and SMS evidence require
                // an explicit, matching bank and card type.
                let other_bank = sms_bank(other_method);
                if bank.zip(other_bank).is_some_and(|(a, b)| a != b)
                    || ((other_provider == provider.key()
                        || provider.key() == "bank-sms"
                        || other_provider == "bank-sms")
                        && (bank.is_none()
                            || bank != other_bank
                            || target.kind == CardKind::Unknown
                            || candidate.kind != target.kind))
                {
                    continue;
                }
                if matched.is_some_and(|prev| prev != account) {
                    return None;
                }
                matched = Some(account);
            }
        }
        matched.cloned()
    }

    fn own(&self, provider: &Provider, method: &str) -> Option<Account> {
        self.resolve_method(provider, method)
    }
}

fn sms_bank(method: &str) -> Option<usize> {
    let short = ["招行", "建行", "工行", "中行", "农行"];
    let mut matches = crate::statement::SMS_BANKS
        .iter()
        .zip(short)
        .enumerate()
        .filter(|(_, (full, short))| method.contains(*full) || method.contains(short))
        .map(|(index, _)| index);
    let bank = matches.next()?;
    matches.next().is_none().then_some(bank)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CardKind {
    Credit,
    Debit,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CardSignature {
    kind: CardKind,
    last4: [u8; 4],
}

impl CardSignature {
    fn matches(self, other: Self) -> bool {
        self.last4 == other.last4
            && (self.kind == other.kind
                || self.kind == CardKind::Unknown
                || other.kind == CardKind::Unknown)
    }
}

/// Extracts a bank-card signature (card kind + 4-digit suffix such as `(8803)`
/// or `尾号8803`). Generic wallet labels (`余额`, `零钱`) return `None` so they
/// never cross-match across providers.
fn card_signature(method: &str) -> Option<CardSignature> {
    let bytes = method.as_bytes();
    let mut last4: Option<[u8; 4]> = None;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i - start == 4 {
                if last4.is_some() {
                    return None;
                }
                last4 = Some([
                    bytes[start],
                    bytes[start + 1],
                    bytes[start + 2],
                    bytes[start + 3],
                ]);
            }
        } else {
            i += 1;
        }
    }
    let last4 = last4?;
    let kind = if method.contains("信用卡") || method.contains("贷记卡") {
        CardKind::Credit
    } else if method.contains("储蓄卡") || method.contains("借记卡") {
        CardKind::Debit
    } else {
        CardKind::Unknown
    };
    Some(CardSignature { kind, last4 })
}

// Normalize typography only for suggestions. Keep branch names, digits,
// punctuation and word boundaries. Never use this key for posting or identity.
pub fn merchant_key(name: &str) -> impl Iterator<Item = char> {
    name.split_whitespace().flat_map(|word| {
        word.chars()
            .map(|ch| match ch {
                '！'..='～' => char::from_u32(ch as u32 - 0xfee0)
                    .unwrap()
                    .to_ascii_lowercase(),
                _ => ch.to_ascii_lowercase(),
            })
            .chain(std::iter::once(' '))
    })
}

#[derive(Debug, PartialEq)]
pub struct CategorySuggestion {
    pub account: Account,
    pub purchases: usize,
    pub payment: Option<Account>,
    pub includes_variants: bool,
}

/// Repeated, consistent posted purchases can suggest a rule in the editor.
/// This is deliberately not part of category_of or automatic eligibility.
pub fn suggested_category(journal: &[Transaction], row: &Row) -> Option<CategorySuggestion> {
    let payee = row.payee.as_deref().filter(|p| !p.trim().is_empty())?;
    if row.kind != Kind::Expense {
        return None;
    }
    let mut previous = None;
    let mut count = 0;
    let key: String = merchant_key(payee).collect();
    let mut includes_variants = false;
    let mut payment = None;
    let mut consistent = true;
    for entry in journal
        .iter()
        .filter(|t| t.payee == payee || merchant_key(&t.payee).eq(key.chars()))
    {
        let mut expenses = entry.postings.iter().filter(|p| {
            p.account.kind() == AccountKind::Expenses
                && p.amount > 0
                && p.account.currency().code() == row.currency
        });
        let Some(expense) = expenses.next() else {
            continue;
        };
        if expenses.next().is_some() || previous.is_some_and(|a| a != &expense.account) {
            return None;
        }
        let mut own = entry.own_postings();
        if let Some(source) = own.next()
            && own.next().is_none()
            && source.amount == -expense.amount
            && source.account.currency() == expense.account.currency()
            && payment.is_none_or(|a| a == &source.account)
        {
            payment = Some(&source.account);
        } else {
            consistent = false;
        }
        includes_variants |= entry.payee != payee;
        previous = Some(&expense.account);
        count += 1;
    }
    let account = previous?;
    (count >= 2 && *account != defaults::other_expense().in_currency(account.currency())).then(
        || CategorySuggestion {
            account: account.clone(),
            purchases: count,
            payment: payment.filter(|_| consistent).cloned(),
            includes_variants,
        },
    )
}

/// The payment method a row is matched by: what the statement says, or
/// the provider's name when it says nothing.
pub fn method_of(provider: &Provider, row: &Row) -> String {
    row.payment_method
        .clone()
        .unwrap_or_else(|| provider.key().to_owned())
}

/// Only an owner-confirmed merchant rule with a compatible direction.
pub fn remembered_category(rules: &Rules, row: &Row) -> Option<Account> {
    row.payee
        .as_ref()
        .and_then(|payee| rules.payees.get(payee))
        .filter(|a| {
            a.kind()
                == match row.kind {
                    Kind::Income => AccountKind::Income,
                    _ => AccountKind::Expenses,
                }
        })
        .map(|account| account.in_currency(Currency::parse(&row.currency).unwrap_or_default()))
}

/// Prefer the remembered category, then the statement hint, then Other.
pub fn category_of(rules: &Rules, row: &Row) -> Account {
    if let Some(account) = remembered_category(rules, row) {
        return account;
    }
    let category = match (row.kind, row.category_hint.as_deref()) {
        (Kind::Income, Some("salary")) => defaults::income("工资"),
        (Kind::Income, _) => defaults::other_income(),
        (_, Some(hint)) => defaults::expense(match hint {
            "dining" | "coffee" => "餐饮",
            "groceries" => "买菜日用",
            "housing" | "utilities" => "居住",
            "shopping" => "购物",
            "entertainment" => "娱乐",
            "transport" => "交通",
            _ => "其他",
        }),
        (_, None) => defaults::other_expense(),
    };
    category.in_currency(Currency::parse(&row.currency).unwrap_or_default())
}

/// Where a candidate stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    New,
    /// Its provider id is already kept, or appeared earlier in the file.
    Duplicate,
    /// An identifier is already in use for a different signed amount or currency.
    Conflict,
    /// Something like it is kept: shown, but not selected.
    PossibleDuplicate,
    /// Its payment method is not mapped to an account yet.
    NeedsAccount,
    /// Requires an explicit local direction or counter-account.
    NeedsAttention,
}

/// Positions refer to the journal and report frozen for this review.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExactMatch {
    Journal(usize),
    File(usize),
}

/// One row, ready for review.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub row: Row,
    /// The id it is kept under, stable across imports of the same file.
    pub id: String,
    pub method: String,
    pub status: Status,
    pub exact: Option<ExactMatch>,
    pub category: Account,
    /// The balanced transaction, once its own account is known.
    pub transaction: Option<Transaction>,
}

impl Candidate {
    /// Whether the review page selects it at first.
    pub fn selected(&self) -> bool {
        self.status == Status::New
    }
}

/// A statement id for rows without one: their day, amount, method and
/// description, numbered when a statement repeats them.
fn fingerprint(row: &Row, method: &str, seen: &mut HashMap<String, usize>) -> String {
    let base = format!("{}|{}|{}|{}", row.at, row.amount, method, row.description);
    let n = seen.entry(base.clone()).or_insert(0);
    *n += 1;
    format!("fp:{base}#{n}")
}

/// The candidates of `report` against the kept `journal`.
pub fn prepare(report: &Report, rules: &Rules, journal: &[Transaction]) -> Vec<Candidate> {
    let mut rows = prepare_indexed(report, rules, &DuplicateIndex::new(journal));
    mark_possible_observation_batch_duplicates(&report.provider, &mut rows);
    rows
}

/// Index the committed journal once for a complete import review. Exact
/// identities and the existing account/amount/adjacent-day predicate stay
/// independent; reviewing thousands of rows no longer scans the whole ledger
/// once or twice per candidate.
struct DuplicateIndex<'a> {
    payments: payment_match::Index,
    journal: &'a [Transaction],
    ids: HashMap<&'a str, usize>,
    references: HashMap<(&'a str, &'a str), usize>,
    postings: HashMap<&'a Account, HashMap<i64, HashSet<Date>>>,
}

impl<'a> DuplicateIndex<'a> {
    fn new(journal: &'a [Transaction]) -> Self {
        let mut index = Self {
            payments: payment_match::Index::default(),
            journal,
            ids: HashMap::new(),
            references: HashMap::new(),
            postings: HashMap::new(),
        };
        for (i, entry) in journal.iter().enumerate() {
            index.payments.add(i, entry);
            index.ids.insert(entry.id.as_str(), i);
            if let Source::Statement { provider, id } = &entry.source {
                index.references.insert((provider.as_str(), id.as_str()), i);
            }
            for posting in entry.own_postings() {
                index
                    .postings
                    .entry(&posting.account)
                    .or_default()
                    .entry(posting.amount)
                    .or_default()
                    .insert(entry.at.date());
            }
        }
        index
    }

    fn exact(&self, provider: &str, id: &str) -> Option<usize> {
        self.references
            .get(&(provider, id))
            .or_else(|| self.ids.get(format!("{provider}:{id}").as_str()))
            .copied()
    }

    fn possible(&self, candidate: &Transaction) -> bool {
        let day = candidate.at.date();
        let previous = day.yesterday().ok();
        let next = day.tomorrow().ok();
        self.payments.possible(candidate, None)
            || candidate.own_postings().any(|posting| {
                let Some(days) = self
                    .postings
                    .get(&posting.account)
                    .and_then(|amounts| amounts.get(&posting.amount))
                else {
                    return false;
                };
                // Preserve within_a_day's civil-date boundary behavior.
                previous.is_some_and(|day| days.contains(&day))
                    || next.is_some() && days.contains(&day)
                    || next.is_some_and(|day| days.contains(&day))
            })
    }
}

fn prepare_indexed(report: &Report, rules: &Rules, index: &DuplicateIndex<'_>) -> Vec<Candidate> {
    let provider = &report.provider;
    // A conflicting later line must also block the first occurrence. Never
    // pick a winner based on the order of rows in the file.
    let mut seen = HashMap::new();
    let identities: Vec<_> = report
        .rows
        .iter()
        .map(|row| {
            let method = method_of(provider, row);
            let id = row
                .reference
                .clone()
                .unwrap_or_else(|| fingerprint(row, &method, &mut seen));
            (method, id)
        })
        .collect();
    let mut in_file = HashMap::new();
    let mut conflicts = HashMap::new();
    let mut first_indices = Vec::with_capacity(identities.len());
    for (i, (_, id)) in identities.iter().enumerate() {
        let first = *in_file.entry(id).or_insert(i);
        first_indices.push(first);
        let prior = &report.rows[first];
        let row = &report.rows[i];
        if prior.amount != row.amount || prior.currency != row.currency {
            conflicts.insert(first, i);
        }
    }
    report
        .rows
        .iter()
        .zip(identities)
        .enumerate()
        .map(|(i, (row, (method, id)))| {
            let first = first_indices[i];
            let category = category_of(rules, row);
            let own = rules.own(provider, &method);
            let transaction = own
                .as_ref()
                .and_then(|own| transaction(provider, row, &id, own, &category));
            let (exact, conflict) = if let Some(j) = index.exact(provider.key(), &id) {
                let same = index.journal[j]
                    .own_postings()
                    .any(|p| p.amount == row.amount && p.account.currency().code() == row.currency);
                (Some(ExactMatch::Journal(j)), !same)
            } else if let Some(&other) = conflicts.get(&first) {
                let peer = if row.amount == report.rows[first].amount
                    && row.currency == report.rows[first].currency
                {
                    other
                } else {
                    first
                };
                (Some(ExactMatch::File(peer)), true)
            } else {
                ((first != i).then_some(ExactMatch::File(first)), false)
            };
            let status = if conflict {
                Status::Conflict
            } else if exact.is_some() {
                Status::Duplicate
            } else if Currency::parse(&row.currency).is_none()
                || own
                    .as_ref()
                    .is_some_and(|a| a.currency().code() != row.currency)
                || matches!(
                    row.kind,
                    Kind::TransferIn | Kind::TransferOut | Kind::NeedsDirection
                )
            {
                Status::NeedsAttention
            } else if own.is_none() {
                Status::NeedsAccount
            } else if transaction.as_ref().is_some_and(|t| index.possible(t)) {
                Status::PossibleDuplicate
            } else {
                Status::New
            };
            Candidate {
                row: row.clone(),
                id,
                method,
                status,
                exact,
                category,
                transaction,
            }
        })
        .collect()
}

/// Local SMS/payment notification identities distinguish observations, not
/// transactions. Preserve separate rows while requiring explicit selection
/// when their mapped postings overlap in the same review batch.
pub(super) fn mark_possible_observation_batch_duplicates(
    provider: &Provider,
    rows: &mut [Candidate],
) {
    let bank_sms = provider.key() == "bank-sms";
    if !bank_sms
        && !rows.iter().any(|row| {
            row.row.is_payment_notice() || receipts::is_observation(provider.key(), &row.id)
        })
    {
        return;
    }
    let mut seen: HashMap<_, Vec<usize>> = HashMap::new();
    let mut ambiguous = HashSet::new();
    let mut payments = payment_match::Index::default();
    for (i, c) in rows.iter().enumerate() {
        if !matches!(c.status, Status::New | Status::PossibleDuplicate) {
            continue;
        }
        if let Some(t) = &c.transaction {
            payments.add(i, t);
            for p in t.own_postings() {
                let members = seen
                    .entry((p.account.clone(), p.amount, t.at.date()))
                    .or_default();
                if members.last() != Some(&i) {
                    members.push(i);
                }
            }
        }
    }
    for ((account, amount, day), members) in &seen {
        if bank_sms {
            if members.len() > 1 {
                ambiguous.extend(members.iter().copied());
            }
            continue;
        }
        // Notification delivery can happen across midnight from the payment.
        // Use the same adjacent-day window as committed duplicate review.
        if !members.iter().any(|&i| rows[i].row.is_payment_notice()) {
            continue;
        }
        for match_day in [day.yesterday().ok(), Some(*day), day.tomorrow().ok()]
            .into_iter()
            .flatten()
        {
            if let Some(other) = seen.get(&(account.clone(), *amount, match_day))
                && (match_day != *day || members.len() > 1)
            {
                ambiguous.extend(members.iter().copied());
                ambiguous.extend(other.iter().copied());
            }
        }
    }
    for (i, row) in rows.iter_mut().enumerate() {
        if row.status == Status::New
            && (ambiguous.contains(&i)
                || row
                    .transaction
                    .as_ref()
                    .is_some_and(|t| payments.possible(t, Some(i))))
        {
            row.status = Status::PossibleDuplicate;
        }
    }
}

/// The balanced transaction of `row` paid through `own`.
pub fn transaction(
    provider: &Provider,
    row: &Row,
    id: &str,
    own: &Account,
    category: &Account,
) -> Option<Transaction> {
    if own.currency().code() != row.currency || category.currency() != own.currency() {
        return None;
    }
    let entry = Entry {
        id: format!("{}:{id}", provider.key()),
        at: row.at,
        payee: row.payee.clone().unwrap_or_default(),
        note: row.item.clone().unwrap_or_else(|| {
            if provider.key() == "bank-sms" && row.payee.is_none() {
                row.description.clone()
            } else {
                String::new()
            }
        }),
        source: Source::Statement {
            provider: provider.key().to_owned(),
            id: id.to_owned(),
        },
    };
    let amount = row.amount.checked_abs()?;
    match row.kind {
        Kind::Expense => journal::spend(entry, own, category, amount).ok(),
        Kind::Income => journal::receive(entry, own, category, amount).ok(),
        Kind::Refund => {
            let mut t = journal::spend(entry, own, category, amount).ok()?;
            for p in &mut t.postings {
                p.amount = -p.amount;
            }
            Some(t)
        }
        _ => None,
    }
}

/// The kept records behind a possible duplicate, using the same predicate as
/// the review. A candidate may match more than one record.
pub fn matching_kept<'a>(
    candidate: &'a Transaction,
    journal: &'a [Transaction],
) -> impl Iterator<Item = &'a Transaction> {
    journal
        .iter()
        .filter(move |kept| possible_match(candidate, kept))
}

pub fn possible_match(candidate: &Transaction, other: &Transaction) -> bool {
    payment_match::related(candidate, other)
        || within_a_day(other.at, candidate.at) && same_posting(candidate, other)
}

/// A review hint only: equal and opposite simple legs on different accounts.
/// Refunds, split categories and already balanced transfers are not candidates.
pub fn possible_transfer(a: &Transaction, b: &Transaction) -> bool {
    fn leg(t: &Transaction) -> Option<(&Account, i64)> {
        if t.time_unknown
            || t.postings.len() != 2
            || matches!(t.source, Source::Investment { .. } | Source::BalanceCheck)
        {
            return None;
        }
        let own = t.own_postings().next()?;
        let kind = if own.amount < 0 {
            AccountKind::Expenses
        } else {
            AccountKind::Income
        };
        t.postings
            .iter()
            .any(|p| p.account.kind() == kind)
            .then_some((&own.account, own.amount))
    }
    let (start, end) = payment_match::window(a.at);
    if b.at < start || b.at > end {
        return false;
    }
    let (Some((left, out)), Some((right, incoming))) = (leg(a), leg(b)) else {
        return false;
    };
    left != right
        && left.currency() == right.currency()
        && out != 0
        && out.checked_neg() == Some(incoming)
}

pub fn same_posting(candidate: &Transaction, other: &Transaction) -> bool {
    candidate.own_postings().any(|posting| {
        other
            .own_postings()
            .any(|p| p.account == posting.account && p.amount == posting.amount)
    })
}

/// The exact totals of selected, balanced transactions. Refunds reduce
/// spending and transfers contribute neither income nor spending.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    pub count: usize,
    pub amounts: BTreeMap<Currency, Totals>,
    pub accounts: BTreeSet<Account>,
    pub transfers: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Totals {
    pub spending: i128,
    pub income: i128,
}

impl Summary {
    pub fn from_entries<'a>(entries: impl IntoIterator<Item = &'a Transaction>) -> Self {
        let mut result = Self::default();
        for entry in entries {
            result.count += 1;
            let mut transfer = true;
            for p in &entry.postings {
                let totals = result.amounts.entry(p.account.currency()).or_default();
                match p.account.kind() {
                    AccountKind::Expenses => {
                        totals.spending += i128::from(p.amount);
                        transfer = false;
                    }
                    AccountKind::Income => {
                        totals.income -= i128::from(p.amount);
                        transfer = false;
                    }
                    _ if p.account.is_cash() => {
                        result.accounts.insert(p.account.clone());
                    }
                    _ => {}
                }
            }
            result.transfers += usize::from(transfer);
        }
        result
    }
}

fn within_a_day(a: DateTime, b: DateTime) -> bool {
    let (a, b) = (a.date(), b.date());
    let (early, late) = if a <= b { (a, b) } else { (b, a) };
    early.tomorrow().is_ok_and(|next| late <= next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::statement::{self, CanonicalSource, fixtures};

    fn alipay_report() -> Report {
        let mut lunch = fixtures::row(
            4,
            "2026-07-10T12:30:01",
            "示例餐厅",
            -3150,
            Kind::Expense,
            "余额",
        );
        lunch.category_hint = Some("dining".into());
        lunch.reference = Some("trade-1".into());
        let mut shop = fixtures::row(
            7,
            "2026-07-07T19:00:00",
            "示例超市",
            -2880,
            Kind::Expense,
            "银行卡",
        );
        shop.category_hint = Some("groceries".into());
        shop.reference = Some("trade-4".into());
        fixtures::report(CanonicalSource::Alipay, vec![lunch, shop])
    }

    fn cmb_report() -> Report {
        let rows = [
            (4, "2026-06-20", "示例便利店", -2580),
            (5, "2026-06-25", "EXAMPLE STORE", -9120),
            (6, "2026-07-02", "示例餐厅", -6800),
            (8, "2026-07-08", "示例书店", -4560),
            (9, "2026-07-10", "SAMPLE MARKET", -14550),
        ]
        .into_iter()
        .map(|(line, date, name, amount)| {
            fixtures::row(
                line,
                date,
                name,
                amount,
                Kind::Expense,
                "招商银行信用卡(1234)",
            )
        })
        .collect();
        fixtures::report(CanonicalSource::CmbCredit, rows)
    }

    fn acct(full: &str) -> Account {
        Account::parse(full).unwrap()
    }

    #[test]
    fn indexed_review_matches_duplicate_evidence_across_a_large_journal() {
        let report = alipay_report();
        let mut rules = Rules::default();
        rules.remember_method(Provider::Alipay, "余额", acct("资产:钱包"));
        let template = prepare(&report, &rules, &[])
            .into_iter()
            .find_map(|row| row.transaction)
            .unwrap();
        let mut journal = (0..2048)
            .map(|i| {
                let mut tx = template.clone();
                tx.source = Source::Manual;
                tx.id = format!("kept-{i}");
                tx.at = jiff::civil::date(2026, 7, (i % 28 + 1) as i8).at(12, 0, 0, 0);
                for posting in &mut tx.postings {
                    posting.amount = posting.amount.signum() * (i64::from(i) + 1);
                }
                tx
            })
            .collect::<Vec<_>>();
        let mut boundary = template.clone();
        boundary.at = Date::MAX.at(12, 0, 0, 0);
        journal.push(boundary.clone());
        let index = DuplicateIndex::new(&journal);
        for tx in journal.iter().step_by(11) {
            for day in [
                tx.at.date().yesterday().ok(),
                Some(tx.at.date()),
                tx.at.date().tomorrow().ok(),
            ]
            .into_iter()
            .flatten()
            {
                let mut candidate = tx.clone();
                candidate.at = day.at(1, 0, 0, 0);
                assert_eq!(
                    index.possible(&candidate),
                    matching_kept(&candidate, &journal).next().is_some()
                );
            }
        }
        assert_eq!(
            index.possible(&boundary),
            matching_kept(&boundary, &journal).next().is_some()
        );
        assert_eq!(index.exact(report.provider.key(), &template.id).is_some(), journal.iter().any(|t|
            t.id == format!("{}:{}", report.provider.key(), template.id)
                || matches!(&t.source, Source::Statement { provider, id } if provider == report.provider.key() && id == &template.id)
        ));
    }

    #[test]
    fn foreign_rows_require_matching_accounts_and_categories() {
        let mut report = alipay_report();
        report.rows[0].currency = "USD".into();
        let mut rules = Rules::default();
        rules.remember_method(Provider::Alipay, "余额", acct("资产:人民币"));
        let mismatch = prepare(&report, &rules, &[]);
        assert_eq!(mismatch[0].status, Status::NeedsAttention);
        assert!(mismatch[0].transaction.is_none());
        rules.remember_method(Provider::Alipay, "余额", acct("资产/USD:美元"));
        let matched = prepare(&report, &rules, &[]);
        assert_eq!(matched[0].status, Status::New);
        assert_eq!(matched[0].category.currency(), Currency::USD);
        assert!(matched[0].transaction.as_ref().unwrap().validate().is_ok());
    }

    #[test]
    fn methods_are_asked_once_and_categories_follow_rules_then_hints() {
        let report = alipay_report();
        let mut rules = Rules::default();
        let first = prepare(&report, &rules, &[]);
        assert!(
            first
                .iter()
                .all(|c| c.status == Status::NeedsAccount && c.transaction.is_none())
        );
        assert_eq!(first[0].method, "余额");
        assert_eq!(first[0].category, defaults::expense("餐饮"));
        assert_eq!(first[1].category, defaults::expense("买菜日用"));

        rules.remember_method(Provider::Alipay, "余额", acct("资产:支付宝余额"));
        rules.remember_method(Provider::Alipay, "银行卡", acct("资产:招行储蓄卡"));
        rules.remember_method(Provider::Alipay, "无效", defaults::other_expense());
        rules.remember_payee("示例超市", defaults::expense("购物"));
        let ready = prepare(&report, &rules, &[]);
        assert!(
            ready
                .iter()
                .all(|c| c.status == Status::New && c.selected())
        );
        let t = ready[0].transaction.as_ref().unwrap();
        assert_eq!(t.validate(), Ok(()));
        assert_eq!(t.amount_in(&acct("资产:支付宝余额")), -3150);
        assert_eq!(t.amount_in(&defaults::expense("餐饮")), 3150);
        assert_eq!(t.payee, "示例餐厅");
        assert_eq!(t.id, "alipay:trade-1");
        assert_eq!(ready[1].category, defaults::expense("购物"));
        assert!(
            !rules.methods["alipay"].contains_key("无效"),
            "only own accounts"
        );
    }

    #[test]
    fn transfer_hints_require_distinct_accounts_and_known_opposite_legs() {
        let entry = |id: &str| Entry {
            id: id.into(),
            at: "2026-07-02T10:00:00".parse().unwrap(),
            payee: String::new(),
            note: String::new(),
            source: Source::Manual,
        };
        let bank = acct("资产:银行卡");
        let cash = acct("资产:零钱");
        let outgoing =
            journal::spend(entry("out"), &bank, &defaults::other_expense(), 2000).unwrap();
        let mut incoming =
            journal::receive(entry("in"), &cash, &defaults::other_income(), 2000).unwrap();
        assert!(possible_transfer(&outgoing, &incoming));
        assert!(possible_transfer(&incoming, &outgoing));
        let same = journal::receive(entry("same"), &bank, &defaults::other_income(), 2000).unwrap();
        assert!(!possible_transfer(&same, &outgoing));
        let mut refund =
            journal::spend(entry("refund"), &cash, &defaults::other_expense(), 2000).unwrap();
        for posting in &mut refund.postings {
            posting.amount = -posting.amount;
        }
        assert!(!possible_transfer(&outgoing, &refund));
        incoming.time_unknown = true;
        assert!(!possible_transfer(&outgoing, &incoming));
        incoming.time_unknown = false;
        incoming.at = "2026-07-02T10:02:01".parse().unwrap();
        assert!(!possible_transfer(&outgoing, &incoming));
    }

    #[test]
    fn totals_use_native_postings_refunds_and_transfers() {
        let own = acct("资产:银行卡");
        let usd = acct("资产/USD:美元账户");
        let usd_cat = defaults::other_income().in_currency(Currency::USD);
        let entry = |id: &str| Entry {
            id: id.into(),
            at: "2026-07-02T10:00:00".parse().unwrap(),
            payee: String::new(),
            note: String::new(),
            source: Source::Manual,
        };
        let spend = journal::spend(entry("buy"), &own, &defaults::other_expense(), 3150).unwrap();
        let mut refund =
            journal::spend(entry("refund"), &own, &defaults::other_expense(), 1000).unwrap();
        for posting in &mut refund.postings {
            posting.amount = -posting.amount;
        }
        let income = journal::receive(entry("usd"), &usd, &usd_cat, 101).unwrap();
        let transfer = journal::transfer(entry("move"), &own, &acct("资产:零钱"), 9900).unwrap();
        let summary = Summary::from_entries([&spend, &refund, &income, &transfer]);
        assert_eq!(summary.count, 4);
        assert_eq!(summary.transfers, 1);
        assert_eq!(
            summary.amounts[&Currency::CNY],
            Totals {
                spending: 2150,
                income: 0
            }
        );
        assert_eq!(
            summary.amounts[&Currency::USD],
            Totals {
                spending: 0,
                income: 101
            }
        );
        assert_eq!(summary.accounts.len(), 3);
    }

    #[test]
    fn importing_the_same_statement_twice_adds_nothing() {
        let mut rules = Rules::default();
        rules.remember_method(
            Provider::CmbCreditCard,
            "招商银行信用卡(1234)",
            acct("负债:招行信用卡"),
        );
        let report = cmb_report();
        let first = prepare(&report, &rules, &[]);
        assert_eq!(first.len(), 5);
        assert!(first.iter().all(|c| c.status == Status::New));
        let kept: Vec<Transaction> = first.into_iter().filter_map(|c| c.transaction).collect();
        let again = prepare(&report, &rules, &kept);
        assert!(
            again
                .iter()
                .all(|c| c.status == Status::Duplicate && !c.selected())
        );
    }

    #[test]
    fn a_card_purchase_on_two_statements_is_a_possible_duplicate() {
        // Alipay paid 68.00 by the CMB card on 07-02; the card's statement
        // has the same purchase dated the same day.
        let alipay = fixtures::report(
            CanonicalSource::Alipay,
            vec![fixtures::row(
                3,
                "2026-07-02T19:30:00",
                "示例餐厅",
                -6800,
                Kind::Expense,
                "招商银行信用卡(1234)",
            )],
        );
        let card = acct("负债:招行信用卡");
        let mut rules = Rules::default();
        rules.remember_method(Provider::Alipay, "招商银行信用卡(1234)", card.clone());
        rules.remember_method(Provider::CmbCreditCard, "招商银行信用卡(1234)", card);
        let kept: Vec<Transaction> = prepare(&alipay, &rules, &[])
            .into_iter()
            .filter_map(|c| c.transaction)
            .collect();
        assert_eq!(kept.len(), 1);
        let from_card = prepare(&cmb_report(), &rules, &kept);
        let dinner = from_card
            .iter()
            .find(|c| c.row.description == "示例餐厅")
            .unwrap();
        assert_eq!(dinner.status, Status::PossibleDuplicate);
        assert!(!dinner.selected());
        assert_eq!(
            from_card.iter().filter(|c| c.status == Status::New).count(),
            4
        );
    }

    #[test]
    fn repeated_lines_without_ids_stay_distinct_and_dates_compare_by_day() {
        let repeated = fixtures::report(
            CanonicalSource::CmbCredit,
            (3..=4)
                .map(|line| {
                    fixtures::row(
                        line,
                        "2026-07-02",
                        "示例餐厅",
                        -6800,
                        Kind::Expense,
                        "招商银行信用卡(1234)",
                    )
                })
                .collect(),
        );
        let mut rules = Rules::default();
        rules.remember_method(
            Provider::CmbCreditCard,
            "招商银行信用卡(1234)",
            acct("负债:招行信用卡"),
        );
        let candidates = prepare(&repeated, &rules, &[]);
        assert_eq!(candidates.len(), 2);
        assert_ne!(candidates[0].id, candidates[1].id);
        assert!(candidates.iter().all(|c| c.status == Status::New));
        let at = |d: i8| jiff::civil::date(2026, 7, d).at(23, 0, 0, 0);
        assert!(within_a_day(at(1), at(2)) && within_a_day(at(2), at(1)));
        assert!(!within_a_day(at(1), at(3)));
    }

    #[test]
    fn resolves_same_bank_card_across_providers_without_matching_wallets_or_ambiguity() {
        let card = acct("负债:招行信用卡");
        let debit = acct("资产:招行储蓄卡");
        let wallet = acct("资产:支付宝余额");
        let mut rules = Rules::default();
        rules.remember_method(Provider::Alipay, "招商银行信用卡(8803)", card.clone());
        rules.remember_method(Provider::Alipay, "余额", wallet.clone());
        assert_eq!(
            rules.resolve_method(&Provider::Alipay, "招行信用卡（8803）"),
            Some(card.clone())
        );
        assert_eq!(
            rules.resolve_method(&Provider::WechatPay, "工行信用卡(8803)"),
            None
        );
        assert_eq!(
            rules.resolve_method(&Provider::Alipay, "招行信用卡(1234/8803)"),
            None
        );

        // Same card (4-digit suffix + compatible kind) resolves cleanly on WeChat.
        assert_eq!(
            rules.resolve_method(&Provider::WechatPay, "招商银行信用卡(8803)"),
            Some(card.clone())
        );
        assert_eq!(
            rules.resolve_method(&Provider::WechatPay, "招行信用卡（8803）"),
            Some(card.clone())
        );
        // Different card kind (debit vs credit) with same last 4 does NOT cross-match.
        assert_eq!(
            rules.resolve_method(&Provider::WechatPay, "招商银行储蓄卡(8803)"),
            None
        );
        // Generic wallets never cross-match across providers.
        assert_eq!(rules.resolve_method(&Provider::WechatPay, "余额"), None);

        // Ambiguous last-4 across two distinct accounts returns None.
        rules.remember_method(Provider::CmbCreditCard, "另一张信用卡(8803)", debit.clone());
        assert_eq!(
            rules.resolve_method(&Provider::WechatPay, "招商银行信用卡(8803)"),
            None
        );

        // Account bindings query & forget_method.
        assert_eq!(
            rules.methods_for_account(&card),
            vec![("alipay".into(), "招商银行信用卡(8803)".into())]
        );
        assert!(rules.forget_method("alipay", "招商银行信用卡(8803)"));
        assert!(rules.methods_for_account(&card).is_empty());
        assert!(!rules.forget_method("alipay", "招商银行信用卡(8803)"));
    }

    #[test]
    fn sms_mapping_requires_a_matching_bank_when_crossing_provider_namespaces() {
        let sms = Provider::Extension(
            statement::ExtensionProvider::canonical(
                "statement-importers",
                "Statements".into(),
                "1.2.0".into(),
                statement::CanonicalSource::BankSms,
            )
            .unwrap(),
        );
        let card = acct("负债:招行信用卡");
        let other = acct("负债:工行信用卡");
        let mut rules = Rules::default();
        rules.remember_method(Provider::WechatPay, "工行信用卡(1234)", other);
        rules.remember_method(Provider::Alipay, "信用卡(1234)", card.clone());
        assert_eq!(rules.resolve_method(&sms, "招商银行信用卡(1234)"), None);
        rules.remember_method(Provider::Alipay, "招行信用卡(1234)", card.clone());
        assert_eq!(
            rules.resolve_method(&sms, "招商银行信用卡(1234)"),
            Some(card.clone())
        );

        let mut sms_only = Rules::default();
        sms_only.remember_method(sms, "招商银行信用卡(1234)", card.clone());
        assert_eq!(
            sms_only.resolve_method(&Provider::WechatPay, "工行信用卡(1234)"),
            None
        );
        assert_eq!(
            sms_only.resolve_method(&Provider::WechatPay, "信用卡(1234)"),
            None
        );
        assert_eq!(
            sms_only.resolve_method(&Provider::WechatPay, "招商银行(1234)"),
            None
        );
        assert_eq!(
            sms_only.resolve_method(&Provider::WechatPay, "招行信用卡(1234)"),
            Some(card)
        );
    }
}
