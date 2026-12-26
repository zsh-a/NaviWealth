//! Shared, inert edits. Only the owner of a live approval can commit them.
//! The caller's receipt and all selected changes share a transaction.
use crate::{
    features::{
        assistant::copy,
        dining,
        finance::ledger as finance,
        health::{favorites, meals, weights},
        import::statement_import,
        records::attachments,
        reminders,
        review::notes,
        settings::preferences,
    },
    infrastructure::clock,
};
use navi_finance::{
    account::{Account, AccountKind, AccountPurpose},
    journal::{self, Source, Transaction},
    money, repository,
};
use navi_health::{favorite::Favorite, meal::Day};
mod accounts;
mod assets;
mod favorite;
pub(crate) mod imports;
use accounts::Archive;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
mod registry;
mod removals;
pub(crate) mod trackers;
pub(crate) use registry::{actions, definitions};
mod options;
mod records;
pub(crate) use options::{Setting, read_settings};
pub use records::Patch;
use records::{Change, Snapshot};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub rows: Vec<Change>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub follow_up: Vec<super::Shortcut>,
    pub receipt: EditState,
}

/// The receipt is the state. Directory and task queries read this exact tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum EditState {
    Pending,
    #[serde(rename = "dismissed")]
    Discarded,
    #[serde(rename = "completed")]
    Applied {
        selected: Vec<String>,
    },
    Undone {
        selected: Vec<String>,
        at_ms: i64,
    },
}

impl EditState {
    pub fn selected(&self) -> Option<&[String]> {
        match self {
            Self::Pending => None,
            Self::Discarded => Some(&[]),
            Self::Applied { selected } | Self::Undone { selected, .. } => Some(selected),
        }
    }
}
fn expense(t: &Transaction) -> Option<&Account> {
    if t.postings.len() != 2
        || matches!(t.source, Source::Investment { .. } | Source::BalanceCheck)
        || t.own_postings().count() != 1
    {
        return None;
    }
    t.postings
        .iter()
        .find(|p| p.account.kind() == AccountKind::Expenses)
        .map(|p| &p.account)
}
/// Constructed only from an owner's selection. Capture the reminder context
/// before borrowing SQLite; publish mirrors only after the receipt commits.
pub(crate) struct Selection {
    updates: Vec<(Snapshot, Snapshot)>,
    undo: bool,
    reminder_data: Option<reminders::Data>,
}

impl Selection {
    pub fn is_empty(&self) -> bool {
        self.updates.is_empty()
    }

    pub fn commit(
        self,
        c: &rusqlite::Connection,
        now: i64,
        verify: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<(), String>,
        receipt: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<(), String>,
    ) -> Result<Box<dyn FnOnce()>, String> {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        verify(&tx)?;
        let logged = save_updates(
            &tx,
            &self.updates,
            now,
            self.undo,
            self.reminder_data.as_ref(),
        )?;
        let structural = self.updates.iter().any(|(a, b)| {
            matches!(
                a,
                Snapshot::Asset(_)
                    | Snapshot::Absent(_)
                    | Snapshot::NewAccount(_)
                    | Snapshot::Archive(_)
                    | Snapshot::Purpose(..)
            ) || matches!(b, Snapshot::Absent(_))
        });
        let ledger = structural
            .then(|| finance::project_ledger(&tx))
            .transpose()?;
        let imports = self
            .updates
            .iter()
            .any(|(a, _)| {
                matches!(a, Snapshot::Import(_))
                    || matches!(a,Snapshot::Archive(old) if old.clears_rules())
            })
            .then(|| statement_import::read_snapshot(&tx))
            .transpose()?;
        let saved_meals = self
            .updates
            .iter()
            .any(|(before, _)| before.is_favorite())
            .then(|| favorites::read_snapshot(&tx))
            .transpose()?;
        receipt(&tx)?;
        tx.commit().map_err(|_| "assistant_storage")?;
        Ok(Box::new(move || {
            if let Some(publish_ledger) = ledger {
                publish_ledger();
            }
            if let Some(refresh) = imports {
                refresh();
            }
            if let Some(refresh) = saved_meals {
                refresh();
            }
            publish(self.updates, structural);
            for record in logged {
                crate::extension_host::storage::events::publish_log(&record, self.undo);
            }
        }))
    }
}
impl Edit {
    pub fn refresh_references(&mut self) -> Result<(), String> {
        assets::refresh_references(&mut self.rows)
    }
    pub fn prevents_undo(&self, selected: &[String]) -> bool {
        self.rows.iter().any(|row| {
            selected.contains(&row.key())
                && (matches!(&row.before,Snapshot::Import(state) if state.in_draft())
                    || matches!(row.patch, Patch::CreateAccount { .. })
                    || matches!(&row.before,Snapshot::Asset(old) if old.irreversible())
                    || matches!(&row.before,Snapshot::Archive(old) if old.clears_rules()))
        })
    }
    pub fn same_request(&self, other: &Self) -> bool {
        self.receipt == other.receipt
            && self.follow_up == other.follow_up
            && self.rows.len() == other.rows.len()
            && self
                .rows
                .iter()
                .zip(&other.rows)
                .all(|(a, b)| a == b || a.duplicates_create(b))
    }
    pub fn valid(&self) -> bool {
        (1..=MAX_EDITS).contains(&self.rows.len())
            && self.rows.len() + self.follow_up.len() <= MAX_EDITS
            && (self.follow_up.is_empty() || super::valid(&self.follow_up))
            && self.rows.iter().enumerate().all(|(i, row)| {
                row.pair().is_ok()
                    && self.rows[..i]
                        .iter()
                        .all(|a| a.key() != row.key() && !a.duplicates_create(row))
            })
            && !matches!(self.receipt, EditState::Undone { at_ms, .. } if at_ms < 0)
            && match &self.receipt {
                EditState::Pending | EditState::Discarded => true,
                EditState::Applied { selected } | EditState::Undone { selected, .. } => {
                    !selected.is_empty()
                        && selected.len() <= self.rows.len()
                        && selected.iter().enumerate().all(|(i, id)| {
                            !selected[..i].contains(id) && self.rows.iter().any(|r| r.key() == *id)
                        })
                }
            }
    }

    pub(crate) fn replacements(&self, chosen: &[String], undo: bool) -> Result<Selection, String> {
        if !matches!(
            (&self.receipt, undo),
            (EditState::Pending, false) | (EditState::Applied { .. }, true)
        ) || !self.valid()
        {
            return Err("invalid_edit".into());
        }
        let mut result = Vec::new();
        for row in &self.rows {
            if chosen.contains(&row.key()) {
                let (before, after) = row.pair()?;
                result.push(if undo {
                    (after, before)
                } else {
                    (before, after)
                });
            }
        }
        if result.len() != chosen.len() {
            return Err("invalid_selection".into());
        }
        if !undo {
            for row in &self.rows {
                if chosen.contains(&row.key()) {
                    continue;
                }
                if let Snapshot::Asset(old) = &row.before
                    && let assets::State::Security { id, value: None } = old.as_ref()
                    && result.iter().any(|(_, after)| match after {
                        Snapshot::Asset(state) => state.needs().is_some_and(|sec| sec.id == *id),
                        _ => false,
                    })
                {
                    return Err(copy(
                        "Select the new holding first.",
                        "请先勾选依赖的新持仓。",
                    ));
                }
                let Snapshot::NewAccount(account) = &row.before else {
                    continue;
                };
                let required = result.iter().any(|(_, after)| match after {
                    Snapshot::Asset(v) => v.uses(account),
                    Snapshot::Import(state) => matches!(state.as_ref(),imports::State::Rule{mapping,..} if mapping.account.as_ref()==Some(account)),
                    Snapshot::Transaction(t) => t.own_postings().any(|p| p.account == *account),
                    _ => false,
                });
                if required {
                    return Err(copy(
                        "Select the new account this change uses.",
                        "请勾选这项修改需要的新账户。",
                    ));
                }
            }
        }
        // Dependent rows check the original holding name. Apply renames
        // last, and restore the original name first when undoing the plan.
        result.sort_by_key(|(a,b)|matches!(
            if undo {b} else {a},
            Snapshot::Asset(state) if matches!(state.as_ref(),assets::State::Security{value:Some(_),..})
        ));
        if undo {
            // Reverse dependent moves, e.g. moving two weights back one day.
            result.reverse();
        }
        let reminder_data = result
            .iter()
            .any(|(s, _)| matches!(s, Snapshot::Reminder(_)))
            .then(reminders::Data::capture);
        Ok(Selection {
            updates: result,
            undo,
            reminder_data,
        })
    }
}

pub const MAX_EDITS: usize = 50;

/// Freeze exact local matches instead of asking the model to enumerate pages.
pub fn expense_batch(args: &Value) -> Result<(Option<Edit>, usize), String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Selection {
        from: Day,
        to: Day,
        payees: Vec<String>,
        from_account: Option<Account>,
        category: Option<Account>,
        account: Option<Account>,
    }
    let query: Selection = serde_json::from_value(args.clone()).map_err(|_| "invalid_selection")?;
    if query.from > query.to
        || !(1..=20).contains(&query.payees.len())
        || query.payees.iter().any(|p| p.trim().is_empty())
        || (query.category.is_none() && query.account.is_none())
    {
        return Err("invalid_selection".into());
    }
    let mut changes = Vec::new();
    let mut unchanged = 0;
    for entry in finance::transactions_snapshot().iter() {
        if !(query.from..=query.to).contains(&Day(entry.at.date()))
            || !query.payees.contains(&entry.payee)
        {
            continue;
        }
        let Some(category) = expense(entry) else {
            continue;
        };
        let own = &entry
            .own_postings()
            .next()
            .ok_or("invalid_payment")?
            .account;
        if query.from_account.as_ref().is_some_and(|a| a != own) {
            continue;
        }
        if query.category.as_ref().is_none_or(|a| a == category)
            && query.account.as_ref().is_none_or(|a| a == own)
        {
            unchanged += 1;
            continue;
        }
        if changes.len() == MAX_EDITS {
            return Err("too_many_matches_narrow_dates".into());
        }
        changes.push(Change {
            before: Snapshot::Transaction(entry.clone()),
            patch: Patch::Transaction {
                id: entry.id.clone(),
                category: query.category.clone(),
                account: query.account.clone(),
                other_account: None,
                amount: None,
                day: None,
                time: None,
                payee: None,
                note: None,
                parts: None,
            },
        });
    }
    if changes.is_empty() {
        return Ok((None, unchanged));
    }
    Ok((Some(prepare(changes, Vec::new())?), unchanged))
}
pub fn record_changes(args: &Value) -> Result<Edit, String> {
    let changes = args["changes"]
        .as_array()
        .filter(|rows| (1..=MAX_EDITS).contains(&rows.len()))
        .ok_or("invalid_selection")?;
    let rows = changes
        .iter()
        .map(|input| {
            let patch: Patch =
                serde_json::from_value(input.clone()).map_err(|_| "invalid_tool_arguments")?;
            if !patch.is_record() {
                return Err("invalid_tool_arguments".into());
            }
            patch.resolve()
        })
        .collect::<Result<Vec<_>, String>>()?;
    prepare(rows, Vec::new())
}

fn check_allocation(entry: &Transaction, accounts: &[Account], linked: bool) -> Result<(), String> {
    if entry.own_postings().any(|p| !accounts.contains(&p.account)) {
        return Err("invalid_payment".into());
    }
    if linked && entry.purchase().is_none() {
        return Err("linked_payment_split".into());
    }
    if entry
        .postings
        .iter()
        .any(|p| p.account.kind() == AccountKind::Expenses && !accounts.contains(&p.account))
    {
        return Err("unknown_category".into());
    }
    Ok(())
}

fn prepare(rows: Vec<Change>, follow_up: Vec<super::Shortcut>) -> Result<Edit, String> {
    let mut accounts = finance::accounts_snapshot();
    let mut archived = finance::archived_accounts();
    for row in &rows {
        match row.pair()? {
            (_, Snapshot::Archive(next)) => {
                if next.archived {
                    Arc::make_mut(&mut archived).push(next.account);
                } else {
                    Arc::make_mut(&mut archived).retain(|a| a != &next.account);
                }
            }
            (_, Snapshot::Account(account, _)) => {
                if accounts.contains(&account) {
                    return Err("account_exists".into());
                }
                Arc::make_mut(&mut accounts).push(account);
            }
            (Snapshot::Absent(_), Snapshot::Transaction(next)) => {
                if next.own_postings().any(|p| archived.contains(&p.account)) {
                    return Err("archived_account".into());
                }
                check_allocation(&next, &accounts, false)?;
            }
            (Snapshot::Transaction(old), Snapshot::Absent(_)) if dining::is_linked(&old.id) => {
                return Err("linked_payment".into());
            }
            (Snapshot::Transaction(old), Snapshot::Transaction(next)) => {
                if next.own_postings().any(|p| {
                    archived.contains(&p.account)
                        && !old
                            .own_postings()
                            .any(|previous| previous.account == p.account)
                }) {
                    return Err("archived_account".into());
                }
                check_allocation(&next, &accounts, dining::is_linked(&next.id))?;
            }
            _ => {}
        }
    }
    let edit = Edit {
        rows,
        follow_up,
        receipt: EditState::Pending,
    };
    if !edit.valid() {
        return Err("invalid_record_change".into());
    }
    Ok(edit)
}
pub(crate) fn change_error(code: &str) -> String {
    match code {
        "invalid_tracker_value" => copy(
            "Enter a whole number: 1–5 for ratings, 1–1440 for minutes or 1–1000000 for quantities.",
            "请输入整数：评分 1–5，分钟 1–1440，数量 1–1000000。",
        ),
        "invalid_units" => copy(
            "Use a decimal with up to six places.",
            "请输入最多六位小数。",
        ),
        "invalid_trade" => copy(
            "Check the trade, settlement account and fees.",
            "请检查交易类型、结算账户和手续费。",
        ),
        "invalid_rate" => copy("Enter a positive exchange rate.", "请输入大于零的汇率。"),
        "invalid_payment" => copy(
            "Choose distinct, existing accounts in the original currency.",
            "请选择原币种下不同的已有账户。",
        ),
        "invalid_portion" => copy("Check the food and portion in grams.", "请核对食物与克数。"),
        "invalid_weight" => copy(
            "Enter 20–400 kg with up to one decimal.",
            "体重应为 20–400 千克，最多一位小数。",
        ),
        "invalid_amount" => copy(
            "Enter a positive amount with up to two decimals.",
            "请输入正数金额，最多两位小数。",
        ),
        "invalid_day" => copy("Use YYYY-MM-DD for the date.", "请按 YYYY-MM-DD 填写日期。"),
        "invalid_time" => copy("Use HH:MM for the time.", "请按 HH:MM 填写时间。"),
        "unknown_category" | "invalid_category" => copy(
            "Choose an existing expense category.",
            "请选择已有的支出分类。",
        ),
        "invalid_allocation" => copy(
            "Use different categories and positive amounts that add up to the payment.",
            "请使用不同的支出分类，金额须为正且合计等于原付款。",
        ),
        "linked_payment_split" => copy(
            "A linked meal payment cannot be split.",
            "已关联饮食的付款不能拆分。",
        ),
        "unchanged_record" => copy("Deselect unchanged records.", "请取消勾选没有变化的记录。"),
        _ => copy(
            "Check the edited fields and try again.",
            "请检查修改内容后重试。",
        ),
    }
}

fn save_updates(
    tx: &rusqlite::Transaction<'_>,
    updates: &[(Snapshot, Snapshot)],
    now: i64,
    undo: bool,
    data: Option<&reminders::Data>,
) -> Result<Vec<crate::extension_host::EventRecord>, String> {
    let mut logged = Vec::new();
    let conflict = || {
        copy(
            "A record changed. Nothing was updated.",
            "有记录已变更，本次没有修改任何记录。",
        )
    };
    let storage = |_| copy("Could not update records.", "记录修改失败。");
    let mut ledger = None;
    let mut saved_meals = None;
    for (before, after) in updates {
        match (before, after) {
            (Snapshot::Original(old), Snapshot::Removed) => old.apply(tx, false)?,
            (Snapshot::Removed, Snapshot::Original(old)) => old.apply(tx, true)?,
            (Snapshot::Tracker(_), Snapshot::Tracked(event))
            | (Snapshot::Tracked(event), Snapshot::Tracker(_)) => {
                logged.push(crate::extension_host::storage::events::apply_log(
                    tx, event, undo,
                )?);
            }
            (Snapshot::Import(_), Snapshot::Import(_)) => {}
            (Snapshot::Asset(old), Snapshot::Asset(next)) => {
                assets::apply(tx, old, next, undo)?;
                ledger = None;
            }
            (Snapshot::Archive(old), Snapshot::Archive(next)) => {
                if Archive::read(tx, &old.account)? != **old {
                    return Err(copy(
                        "The account or import choices changed. Review again.",
                        "账户或导入选项已变化，请重新核对。",
                    ));
                }
                repository::set_account_archived_in(tx, &old.account, next.archived)
                    .map_err(storage)?;
            }
            (Snapshot::Purpose(account, original), Snapshot::Purpose(_, purpose)) => {
                if !repository::accounts(tx).map_err(storage)?.contains(account)
                    || repository::account_purposes(tx)
                        .map_err(storage)?
                        .get(account)
                        .copied()
                        != *original
                {
                    return Err(conflict());
                }
                repository::set_account_purpose(tx, account, *purpose).map_err(storage)?;
            }
            (row, _) if row.is_favorite() => {
                if saved_meals.is_none() {
                    saved_meals =
                        Some(navi_health::store::favorites(tx).map_err(|_| "assistant_storage")?);
                }
                favorite::apply(
                    tx,
                    saved_meals.as_mut().ok_or("assistant_storage")?,
                    row,
                    after,
                )?;
            }
            (Snapshot::NewAccount(_), Snapshot::Account(account, purpose)) => {
                if !repository::create_if_new_with_purpose(tx, account, *purpose)
                    .map_err(storage)?
                {
                    return Err(conflict());
                }
                ledger = None;
            }
            (Snapshot::Transaction(t), Snapshot::Absent(_)) => {
                if dining::for_payment(tx, &t.id)
                    .map_err(|_| "assistant_storage")?
                    .is_some()
                    || !attachments::read(tx, "transaction", &t.id)
                        .map_err(|_| "assistant_storage")?
                        .is_empty()
                {
                    return Err(copy(
                        "Review linked records in the transaction screen.",
                        "请在交易详情中核对关联记录。",
                    ));
                }
                repository::remove_plain_in_transaction(tx, t).map_err(|_| conflict())?;
            }
            (Snapshot::Absent(_), Snapshot::Transaction(t)) => {
                let archived = repository::archived_accounts(tx).map_err(storage)?;
                if !undo && t.own_postings().any(|p| archived.contains(&p.account)) {
                    return Err(conflict());
                }
                repository::restore_in_transaction(
                    tx,
                    &repository::RemovedTransaction {
                        entry: t.clone(),
                        balance_check: None,
                        proof: None,
                        linked_receipts: vec![],
                        refunds: vec![],
                    },
                )
                .map_err(|_| conflict())?;
            }
            (Snapshot::Setting { key, value: old }, Snapshot::Setting { value, .. }) => {
                key.save(tx, old, value)?
            }
            (Snapshot::Reminder(old), Snapshot::Reminder(next)) => {
                reminders::apply_change(tx, old, next, data.ok_or("missing_data")?, false)?
            }
            (Snapshot::Transaction(original), Snapshot::Transaction(next)) => {
                if ledger.is_none() {
                    ledger = Some((
                        repository::transactions(tx).map_err(storage)?,
                        repository::accounts(tx).map_err(storage)?,
                    ));
                }
                let (entries, accounts) = ledger.as_ref().ok_or("assistant_storage")?;
                if !entries.contains(original) {
                    return Err(conflict());
                }
                let linked = dining::for_payment(tx, &next.id)
                    .map_err(|_| "assistant_storage")?
                    .is_some();
                check_allocation(next, accounts, linked).map_err(|code| change_error(&code))?;
                repository::save_in_transaction(tx, next).map_err(storage)?;
            }
            (Snapshot::Weight(original), Snapshot::Weight(next)) => {
                weights::correct_manual(tx, original, next)?;
            }
            (Snapshot::Meal(original), Snapshot::Meal(next)) => {
                if navi_health::store::meal(tx, &original.id)
                    .map_err(|_| "assistant_storage")?
                    .as_ref()
                    != Some(original)
                {
                    return Err(conflict());
                }
                navi_health::store::save_meal(tx, next).map_err(|_| "assistant_storage")?;
            }
            (
                Snapshot::Note {
                    day,
                    text: original,
                },
                Snapshot::Note { text: next, .. },
            ) => {
                let written = notes::rewrite(tx, *day, (original, next), now)
                    .map_err(|_| "assistant_storage")?;
                if !written {
                    return Err(conflict());
                }
            }
            _ => return Err("invalid_edit".into()),
        }
    }
    if updates
        .iter()
        .any(|(a, _)| matches!(a, Snapshot::Import(_)))
    {
        imports::apply(tx, updates)?;
    }
    Ok(logged)
}

fn publish(updates: Vec<(Snapshot, Snapshot)>, structural: bool) {
    let mut refresh = false;
    let mut settings = Vec::new();
    let mut changes = crate::app::changes::ChangeSet::default();
    for (original, next) in updates {
        match next {
            Snapshot::Logged(_, meal) => meals::reflect(*meal),
            Snapshot::LogSource { meal_id, .. } => meals::forget(&meal_id),
            Snapshot::Original(old) => old.publish(true),
            Snapshot::Removed => {
                if let Snapshot::Original(old) = original {
                    old.publish(false);
                }
            }
            Snapshot::Tracker(_) | Snapshot::Tracked(_) | Snapshot::Import(_) => {}
            Snapshot::Asset(next) => {
                if let Snapshot::Asset(old) = original {
                    assets::publish(*old, *next);
                }
            }
            Snapshot::Reminder(_) => refresh = true,
            Snapshot::Setting {
                key: Setting::Budget,
                value,
            } => finance::publish_budget(options::budget(&value).expect("validated budget")),
            Snapshot::Setting { key, value } => settings.push((key, value)),
            Snapshot::Transaction(t) if !structural => changes.finance.entries.push(t),
            Snapshot::Transaction(_)
            | Snapshot::Archive(_)
            | Snapshot::Purpose(..)
            | Snapshot::FavoriteSource { .. }
            | Snapshot::Favorite(_)
            | Snapshot::RemovedFavorite(_)
            | Snapshot::NewAccount(_)
            | Snapshot::Account(..)
            | Snapshot::Absent(_) => {}
            Snapshot::Meal(meal) => changes.meals.push(meal),
            Snapshot::Weight(w) => {
                if let Snapshot::Weight(old) = original
                    && old.day != w.day
                {
                    changes.weight_days.insert(old.day);
                }
                changes.weight_days.insert(w.day);
            }
            Snapshot::Note { day, text } => changes.notes.push((day, text)),
        }
    }
    if !settings.is_empty() {
        preferences::publish_edits(|s| {
            for (key, value) in settings {
                key.assign(s, &value).expect("validated setting");
            }
        });
    }
    changes.publish(crate::app::changes::Operation::Edit);
    if refresh {
        reminders::changed();
    }
}
