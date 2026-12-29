//! Native foreground event sources. Only an occurrence's typed metadata enters
//! the bus, while the host retains a separate current-receipt predicate.
use std::{cell::RefCell, rc::Rc};

use navi_extensions::{
    ClosedPeriod, ConfirmedRecordKind, ForegroundEventPayload, ForegroundPage, HoldingChange,
};
use nsh_core::prelude::*;
use rusqlite::OptionalExtension;

use crate::{
    extension_host::{bridge::native_pages, clock, runtime::foreground},
    shell::{
        nav,
        nav::{Route, Tab},
    },
};
use navi_health::meal::Day;

pub(crate) fn records(
    kinds: Vec<ConfirmedRecordKind>,
    count: usize,
    guard: impl Fn() -> bool + 'static,
) {
    let mut unique = Vec::new();
    for kind in kinds {
        if !unique.contains(&kind) {
            unique.push(kind);
        }
    }
    let Ok(count) = u16::try_from(count) else {
        return;
    };
    if count == 0 {
        return;
    }
    foreground::emit(
        ForegroundEventPayload::RecordConfirmed {
            kinds: unique,
            count,
        },
        guard,
    );
}

pub(crate) fn record(kind: ConfirmedRecordKind, guard: impl Fn() -> bool + 'static) {
    records(vec![kind], 1, guard);
}

pub(crate) fn imported(receipt: &navi_finance::import::store::Receipt) {
    let entries = receipt.entries().to_vec();
    let Ok(count) = u32::try_from(entries.len()) else {
        return;
    };
    if count == 0 {
        return;
    }
    foreground::emit(
        ForegroundEventPayload::ImportCommitted { count },
        move || {
            let current = crate::features::finance::ledger::transactions_snapshot();
            let by_id = current
                .iter()
                .map(|row| (row.id.as_str(), row))
                .collect::<std::collections::HashMap<_, _>>();
            entries
                .iter()
                .all(|row| by_id.get(row.id.as_str()).copied() == Some(row))
        },
    );
}

pub(crate) fn holding(action: HoldingChange, guard: impl Fn() -> bool + 'static) {
    foreground::emit(ForegroundEventPayload::HoldingUpdated { action }, guard);
}

fn current_page() -> (String, ForegroundPage) {
    if let Some(route) = nav::open().last() {
        let page = match route {
            Route::Assistant | Route::LocalAnalysis | Route::Commands | Route::SavedMemories(_) => {
                ForegroundPage::Assistant
            }
            Route::Settings
            | Route::BodyProfile
            | Route::ModelSettings
            | Route::ModelProfileEdit(_)
            | Route::AppearanceSettings
            | Route::UpdateSettings
            | Route::IntegrationCredentials(_)
            | Route::BackupSettings
            | Route::BackupCloud
            | Route::BackupHistory(_)
            | Route::BackupEncryption
            | Route::BackupWebDav
            | Route::ManageStorage
            | Route::PhotoLibrary { .. }
            | Route::AutoCaptureSettings
            | Route::PaymentRules { .. }
            | Route::PaymentRule { .. }
            | Route::Diagnostics(_)
            | Route::DiagnosticTrace(_) => ForegroundPage::Settings,
            Route::Extensions
            | Route::ExtensionStore(_)
            | Route::ExtensionDetail(_)
            | Route::ExtensionPage(_)
            | Route::ExtensionFeature { .. }
            | Route::ExtensionProposal { .. } => ForegroundPage::Extension,
            _ => ForegroundPage::Detail,
        };
        // The route identity is used only for local navigation deduplication.
        // Never disclose its record, account, provider or parameter values.
        (route.key(), page)
    } else {
        let page = match nav::tab() {
            Tab::Today => ForegroundPage::Today,
            Tab::Records => ForegroundPage::Records,
            Tab::Assets => ForegroundPage::Assets,
            Tab::Review => ForegroundPage::Review,
        };
        (format!("tab:{page:?}"), page)
    }
}

fn period_start(day: Day, period: ClosedPeriod) -> Day {
    match period {
        ClosedPeriod::Week => day.plus_days(-i32::from(day.0.weekday().to_monday_zero_offset())),
        ClosedPeriod::Month => Day(day.0.first_of_month()),
    }
}

/// This local cursor is intentionally not a restored business table. Advance
/// it atomically before delivery; a restart cannot replay a closed period.
fn closed_periods(previous: Day, today: Day) -> Vec<ForegroundEventPayload> {
    if today <= previous {
        return Vec::new();
    }
    [ClosedPeriod::Week, ClosedPeriod::Month]
        .into_iter()
        .filter_map(|period| {
            let start = period_start(today, period);
            if start <= period_start(previous, period) {
                return None;
            }
            let to = start.plus_days(-1);
            Some(ForegroundEventPayload::PeriodClosed {
                period,
                from: period_start(to, period).to_string(),
                to: to.to_string(),
            })
        })
        .collect()
}

fn advance_cursor(
    c: &rusqlite::Connection,
    today: Day,
) -> rusqlite::Result<Vec<ForegroundEventPayload>> {
    let tx = c.unchecked_transaction()?;
    let day: Option<String> = tx
        .query_row("SELECT day FROM ext_event_clock WHERE id=1", [], |r| {
            r.get(0)
        })
        .optional()?;
    let previous = day
        .map(|value| {
            value
                .parse::<Day>()
                .map_err(|_| rusqlite::Error::InvalidQuery)
        })
        .transpose()?;
    if previous.is_none_or(|day| today > day) {
        tx.execute("INSERT INTO ext_event_clock VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET day=excluded.day", [today.to_string()])?;
    }
    tx.commit()?;
    Ok(previous
        .map(|day| closed_periods(day, today))
        .unwrap_or_default())
}

fn observe_periods(today: Day) {
    if let Some(Ok(events)) = crate::extension_host::db::with(|c| advance_cursor(c, today)) {
        for payload in events {
            // A closed calendar interval remains the observed occurrence for
            // this foreground session; it does not assert current totals.
            foreground::emit(payload, || true);
        }
    }
}

/// Call once at the root, after the registry starts loading. Track lifecycle
/// and semantic navigation, not renders or extension-generated view updates.
/// A new package installed mid-session never receives the earlier event.
pub(in crate::extension_host) fn observe() {
    foreground::watch();
    let seen = Rc::new(RefCell::new(None::<String>));
    effect(move || {
        let active = lifecycle() == nsh_core::platform::Lifecycle::Active;
        if !active {
            foreground::set_active(false);
            seen.borrow_mut().take();
            return;
        }
        let (key, page) = current_page();
        let first = seen.borrow().is_none();
        if !native_pages::handlers_ready() {
            return;
        }
        foreground::set_active(true);
        if first {
            // Do not track the clock as an independent scheduling trigger.
            // Only a real entry into the foreground evaluates closures.
            untracked(|| {
                foreground::emit(ForegroundEventPayload::AppForeground {}, || true);
                observe_periods(clock::today());
            });
        }
        if seen.borrow().as_ref() != Some(&key) {
            *seen.borrow_mut() = Some(key);
            untracked(|| foreground::emit(ForegroundEventPayload::PageOpened { page }, || true));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_persists_closed_boundaries_before_delivery_without_backlog() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cursor.sqlite");
        let day = |s: &str| s.parse::<Day>().unwrap();
        let mut c = rusqlite::Connection::open(&path).unwrap();
        crate::infrastructure::database::migrate(&mut c).unwrap();
        assert!(advance_cursor(&c, day("2026-11-29")).unwrap().is_empty());
        let closed = advance_cursor(&c, day("2026-12-07")).unwrap();
        assert_eq!(closed.len(), 2);
        drop(c);
        let c = rusqlite::Connection::open(&path).unwrap();
        assert!(advance_cursor(&c, day("2026-12-07")).unwrap().is_empty());
        assert!(advance_cursor(&c, day("2026-11-30")).unwrap().is_empty());
        assert!(advance_cursor(&c, day("2026-12-08")).unwrap().is_empty());
        assert_eq!(advance_cursor(&c, day("2026-12-14")).unwrap().len(), 1);
    }

    #[test]
    fn completed_periods_are_recent_only_and_never_replayed_on_same_or_earlier_day() {
        let day = |s: &str| s.parse::<Day>().unwrap();
        let closed = closed_periods(day("2026-11-29"), day("2026-12-07"));
        assert_eq!(
            closed,
            vec![
                ForegroundEventPayload::PeriodClosed {
                    period: ClosedPeriod::Week,
                    from: "2026-11-30".into(),
                    to: "2026-12-06".into()
                },
                ForegroundEventPayload::PeriodClosed {
                    period: ClosedPeriod::Month,
                    from: "2026-11-01".into(),
                    to: "2026-11-30".into()
                },
            ]
        );
        assert!(closed_periods(day("2026-12-07"), day("2026-12-07")).is_empty());
        assert!(closed_periods(day("2026-12-07"), day("2026-12-06")).is_empty());
        assert!(closed_periods(day("2026-12-07"), day("2026-12-08")).is_empty());
    }
}
