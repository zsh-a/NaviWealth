//! Today projection helpers and native health detail/edit workflows.

mod body;
mod meal_labels;
mod wearable;
mod weight;

pub use body::body_overview;
#[cfg(feature = "extensions")]
pub(crate) use body::request_delete as request_weight_delete;
#[cfg(feature = "extensions")]
pub(crate) use body::{latest_body_day, log_weight, today_body};
pub use meal_labels::{meal_title, slot_name};
pub use wearable::wearable_sheet;
pub use weight::weight_editor;

use crate::{data::finance, domain::meal::Day, i18n::s};

pub(crate) fn first_use() -> bool {
    !super::records::has_records() && !crate::data::wearable::connected()
}

/// Complete native-currency spending, including observed net-zero categories.
pub(crate) fn today_spending(day: Day) -> Vec<(i128, navi_finance::currency::Currency)> {
    use navi_finance::{
        currency::Currency,
        review::{FlowKind, flow_in},
    };
    let entries = finance::transactions_snapshot();
    let start = entries.partition_point(|entry| entry.at.date() < day.0);
    let end = entries.partition_point(|entry| entry.at.date() <= day.0);
    let entries = &entries[start..end];
    Currency::ALL
        .into_iter()
        .filter_map(|currency| {
            let spending = flow_in(entries, day.0, day.0, currency, FlowKind::Spending);
            (spending.records > 0).then_some((spending.total, currency))
        })
        .collect()
}

/// Today intentionally shows at most two short draft teasers, across all
/// pending drafts. Normalize controls to spaces before exposing the same
/// single-line labels in either Today surface.
pub(crate) fn pending_summary() -> (usize, Vec<String>) {
    crate::data::capture::project(|drafts| {
        let names = drafts
            .iter()
            .filter_map(|draft| {
                let name: String = draft
                    .input
                    .trim()
                    .chars()
                    .take(14)
                    .map(|c| if c.is_control() { ' ' } else { c })
                    .collect();
                let name = name.trim();
                (!name.is_empty()).then(|| name.to_owned())
            })
            .take(2)
            .collect();
        (drafts.len(), names)
    })
}

fn last_week(day: crate::domain::meal::Day) -> Vec<crate::domain::meal::Day> {
    crate::domain::review::period_days_starting(
        crate::domain::review::Period::Week,
        day,
        1,
        s().week_start(),
    )
}

/// The last completed locale week is ready for its first native reading.
/// This is a read-only status check (never starts a model or warms the cache).
pub(crate) fn review_ready(day: crate::domain::meal::Day, account_ready: bool) -> bool {
    if !account_ready {
        return false;
    }
    let days = last_week(day);
    let key = super::review_reading::key(crate::domain::review::Period::Week, &days);
    matches!(
        crate::data::review_reading::peek_status(&key),
        crate::data::review_reading::Status::Idle
    )
}
