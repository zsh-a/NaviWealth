//! Finance operations inside the host's mixed capture transaction.
use super::{BalanceCheck, balance_checks, delete_entry_rows, transactions};
use crate::{
    account::Account,
    catalog::{self, SecurityBinding},
    holdings::{self, Security},
    journal::Transaction,
};
use navi_storage::sqlite::{self, Transaction as SqlTransaction};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("record identity already exists")]
    Occupied,
    #[error("ledger entry changed")]
    EntryChanged,
    #[error("balance check changed")]
    CheckChanged,
    #[error("holding changed")]
    HoldingChanged,
    #[error(transparent)]
    Sql(#[from] sqlite::Error),
    #[error(transparent)]
    Ledger(#[from] super::Error),
    #[error(transparent)]
    Holding(#[from] holdings::Error),
    #[error(transparent)]
    Binding(#[from] catalog::Error),
}

pub fn require_vacant(tx: &SqlTransaction<'_>, id: &str) -> Result<(), Error> {
    if super::record_id_occupied(tx, id)? {
        return Err(Error::Occupied);
    }
    Ok(())
}

pub fn undo_entry(tx: &SqlTransaction<'_>, entry: &Transaction) -> Result<(), Error> {
    if !transactions(tx)?.contains(entry) {
        return Err(Error::EntryChanged);
    }
    delete_entry_rows(tx, &entry.id)?;
    Ok(())
}

pub fn undo_balance(
    tx: &SqlTransaction<'_>,
    check: &BalanceCheck,
    adjustment: Option<&Transaction>,
) -> Result<(), Error> {
    if !balance_checks(tx)?.contains(check) {
        return Err(Error::CheckChanged);
    }
    if let Some(entry) = adjustment {
        undo_entry(tx, entry)?;
    }
    tx.execute(
        "DELETE FROM finance_balance_checks WHERE id=?1",
        [&check.id],
    )?;
    Ok(())
}

pub fn undo_created_accounts(
    tx: &SqlTransaction<'_>,
    securities: &[(Security, SecurityBinding)],
    accounts: &[Account],
) -> Result<(), Error> {
    for (security, binding) in securities {
        let has_price_audit: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM finance_price_audit WHERE kind!='fx_rate' AND item_key=?1)",
            [&security.id],
            |row| row.get(0),
        )?;
        if has_price_audit
            || !holdings::store::load(tx)?.securities.contains(security)
            || !catalog::bindings(tx)?.contains(binding)
        {
            return Err(Error::HoldingChanged);
        }
        tx.execute(
            "DELETE FROM finance_security_bindings WHERE security=?1",
            [&security.id],
        )?;
        tx.execute("DELETE FROM finance_securities WHERE id=?1", [&security.id])?;
    }
    for account in accounts {
        tx.execute(
            "DELETE FROM finance_accounts WHERE name=?1",
            [account.as_str()],
        )?;
    }
    Ok(())
}
