//! Personal goals are independent of the originating conversation. Only the
//! owner can turn a proposal into a new, effective-dated revision.
mod model;
mod store;
pub(crate) mod tools;
pub(crate) mod ui;
pub(crate) use model::{Cycle, Goal, Kind, Native, Plan, Progress, State};
use navi_health::meal::Day;
pub(crate) use store::{Change, STORE, all, apply, changed, history, manual, prepare, sync_native};

/// Revisions are newest first. A pause supersedes older active versions.
pub(crate) fn daily_on(versions: &[Goal], day: Day) -> Option<&Goal> {
    versions
        .iter()
        .find(|g| g.effective.is_none_or(|d| d <= day))
        .filter(|g| g.plan.cycle == Cycle::Day && g.plan.active(day))
}

/// Evaluate each closed day with the revision then in force. A missing day
/// (including a period before the first revision) is not a failed goal.
pub(crate) fn completed_days(versions: &[Goal], today: Day, days: i32) -> (usize, usize) {
    let mut known = 0;
    let mut met = 0;
    for offset in 1..=days {
        let day = today.plus_days(-offset);
        if let Some(goal) = daily_on(versions, day)
            && let Some(result) = goal.progress(day).and_then(|p| p.met)
        {
            known += 1;
            met += usize::from(result);
        }
    }
    (met, known)
}
