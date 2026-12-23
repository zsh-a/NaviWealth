//! Verify frozen observations before a write. Notify subscribers only after commit.
use super::*;
use crate::features::finance::{history, market};
use navi_finance::holdings::store;

fn trade_error(e: holdings::Error) -> String {
    crate::features::finance::ui::holdings::failure(&e).into()
}

pub(crate) fn apply(
    tx: &rusqlite::Transaction<'_>,
    old: &State,
    next: &State,
    undo: bool,
) -> Result<(), String> {
    let today = clock::today().0;
    if let Some(sec) = old.needs()
        && !store::load(tx)
            .map_err(trade_error)?
            .securities
            .contains(sec)
    {
        return Err(missing());
    }
    match (old, next) {
        (
            State::Journal {
                security,
                id,
                day,
                price,
                text,
            },
            State::Journal { text: new, .. },
        ) => {
            let note = |body: &String| research::Note {
                id: id.clone(),
                security: security.id.clone(),
                day: day.to_string(),
                price: *price,
                body: body.clone(),
            };
            if research::notes(tx, &security.id)
                .map_err(|_| missing())?
                .into_iter()
                .find(|n| n.id == *id)
                != text.as_ref().map(note)
            {
                return Err(missing());
            }
            let changed = match (text, new) {
                (None, Some(body)) => research::insert_note(tx, &note(body)).map(|()| true),
                (Some(_), Some(body)) => research::edit_note(tx, id, body),
                (Some(_), None) => research::remove_note(tx, id),
                _ => return Err(missing()),
            };
            if !changed.map_err(|_| missing())? {
                return Err(missing());
            }
        }
        (State::Security { value: None, .. }, State::Security { value: Some(s), .. }) => {
            store::insert_security(tx, s).map_err(trade_error)?
        }
        (
            State::Security {
                value: Some(old), ..
            },
            State::Security { value: Some(s), .. },
        ) => {
            if !store::load(tx)
                .map_err(trade_error)?
                .securities
                .contains(old)
            {
                return Err(missing());
            }
            store::rename_security_in(tx, &old.id, &s.name).map_err(trade_error)?;
        }
        (State::Listing { security, .. }, State::Listing { binding, .. }) => {
            if listing(tx, security)? != *old {
                return Err(missing());
            }
            if let Some(b) = binding {
                catalog::bind(tx, b).map_err(|_| missing())?;
            } else {
                catalog::unbind(tx, &security.id).map_err(|_| missing())?;
            }
        }
        (State::Watch { security, follow }, State::Watch { follow: new, .. }) => {
            if research::watched(tx)
                .map_err(|_| missing())?
                .contains(&security.id)
                != *follow
            {
                return Err(missing());
            }
            if *new {
                research::watch(tx, &security.id).map_err(|_| missing())?;
            } else {
                research::unwatch(tx, &security.id).map_err(|_| missing())?;
            }
        }
        (State::Trade { id, value, .. }, State::Trade { value: new, .. }) => {
            if store::load(tx)
                .map_err(trade_error)?
                .trades
                .iter()
                .find(|t| t.id == *id)
                != value.as_ref()
            {
                return Err(missing());
            }
            match (value, new) {
                (None, Some(t)) if undo => store::restore_trade_in_transaction(tx, t, today),
                (None, Some(t)) => store::add_trade_in_transaction(tx, None, t, today, None),
                (Some(_), Some(t)) => store::update_trade_in_transaction(tx, t, today),
                (Some(_), None) => {
                    if !attachments::read(tx, "transaction", &format!("trade:{id}"))
                        .map_err(|_| missing())?
                        .is_empty()
                    {
                        return Err(copy(
                            "Remove this trade from its detail page to review photos.",
                            "请在交易详情中核对照片后删除。",
                        ));
                    }
                    store::remove_trade_in_transaction(tx, id)
                }
                _ => return Err(missing()),
            }
            .map_err(trade_error)?;
        }
        (
            State::Price {
                security,
                day,
                value,
            },
            State::Price { value: new, .. },
        ) => {
            let book = store::load(tx).map_err(trade_error)?;
            if book
                .quotes
                .iter()
                .find(|q| q.security == security.id && q.day == day.0)
                .map(|q| q.price)
                != *value
            {
                return Err(missing());
            }
            let quote = Quote {
                security: security.id.clone(),
                day: day.0,
                price: new.or(*value).ok_or_else(missing)?,
            };
            if new.is_some() {
                store::set_quote_in_transaction(tx, &quote, today).map_err(trade_error)?;
            } else {
                store::retract_quote(tx, &quote).map_err(trade_error)?;
            }
        }
        (
            State::Rate {
                currency,
                day,
                value,
            },
            State::Rate {
                value: Some(rate), ..
            },
        ) => {
            if currency::rates(tx)
                .map_err(|_| missing())?
                .iter()
                .find(|r| r.currency == *currency && r.day == day.0)
                != value.as_ref()
                || rate.day > today
            {
                return Err(missing());
            }
            currency::save_rates_in(tx, std::slice::from_ref(rate)).map_err(|_| missing())?;
        }
        (
            State::Balance {
                account,
                day,
                book,
                id,
                opening,
                ..
            },
            State::Balance {
                actual: Some(actual),
                ..
            },
        ) => {
            let check = repository::BalanceCheck {
                id: id.clone(),
                account: account.clone(),
                day: day.0,
                actual: *actual,
                checked_at: clock::zoned(clock::now_ms()).datetime(),
            };
            if *opening {
                repository::opening::confirm(tx, &check)
            } else {
                repository::confirm_balance_in_transaction(tx, &check, *book)
            }
            .map_err(|_| {
                copy(
                    "Check the account, day and book balance.",
                    "请核对账户、日期和账面余额。",
                )
            })?;
        }
        _ => return Err(missing()),
    }
    Ok(())
}

pub(crate) fn publish(old: State, next: State) {
    use crate::extension_host::runtime::emissions;
    use navi_extensions::HoldingChange;
    match next {
        State::Listing { security, .. } => {
            history::binding_changed(&security.id);
            listings::watchlist_changed();
            market::provenance_changed();
        }
        State::Watch { .. } => listings::watchlist_changed(),
        State::Trade { id, value, .. } => {
            let kind = match (&old, &value) {
                (_, None) => HoldingChange::Delete,
                (State::Trade { value: None, .. }, _) => HoldingChange::Add,
                _ => HoldingChange::Edit,
            };
            emissions::holding(kind, move || {
                finance::holdings_snapshot()
                    .trades
                    .iter()
                    .find(|t| t.id == id)
                    == value.as_ref()
            });
        }
        State::Security {
            value: Some(sec), ..
        } => {
            let kind = if matches!(old, State::Security { value: None, .. }) {
                HoldingChange::Add
            } else {
                HoldingChange::Edit
            };
            emissions::holding(kind, move || {
                finance::holdings_snapshot().securities.contains(&sec)
            });
        }
        State::Price {
            security,
            day,
            value,
        } => {
            market::provenance_changed();
            if let Some(price) = value {
                let quote = Quote {
                    security: security.id,
                    day: day.0,
                    price,
                };
                emissions::record(navi_extensions::ConfirmedRecordKind::Price, move || {
                    finance::manual_quotes_for(&quote.security).contains(&quote)
                });
            }
        }
        State::Rate { .. } => history::invalidate(),
        _ => {}
    }
}
