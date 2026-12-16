//! Stable vocabulary only. Recent records, favorite meals and holdings are
//! requested through read_records rather than attached to every message.
use crate::{features::finance::ledger as finance, infrastructure::clock};
use navi_finance::{
    account::{AccountKind, defaults},
    currency::Currency,
};
use serde_json::{Value, json};

pub fn clock_context() -> Value {
    let now = clock::zoned(clock::now_ms()).datetime();
    json!({"local_date": now.date().to_string(), "local_time": now.time().to_string()})
}

pub fn for_request() -> Value {
    let mut context = clock_context();
    let active = finance::active_accounts();
    context["known_accounts"] = json!(
        active
            .iter()
            .filter(|a| a.is_cash())
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    );
    context["settlement_accounts"] = json!(
        active
            .iter()
            .filter(|a| a.can_settle(a.currency(), finance::account_purpose(a)))
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    );
    context["known_categories"] = json!(
        Currency::ALL
            .into_iter()
            .flat_map(|currency| defaults::all()
                .into_iter()
                .filter(|a| matches!(a.kind(), AccountKind::Expenses | AccountKind::Income))
                .map(move |a| a.in_currency(currency).to_string()))
            .collect::<Vec<_>>()
    );
    context
}
