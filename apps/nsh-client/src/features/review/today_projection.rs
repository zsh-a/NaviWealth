//! Shared Today and exact-day body projections; presentation stays in the UI.
use crate::features::{
    health::{body_metrics, measurements, weights},
    settings::preferences as settings,
};
use navi_extensions::TodayMeal;
use navi_health::{
    meal::{Day, MealSlot},
    weight::records::Weight,
};

pub(crate) fn first_use() -> bool {
    !crate::features::records::record_projection::has_records()
        && !crate::features::health::wearable::connected()
}

/// Complete native-currency spending, including observed net-zero categories.
pub(crate) fn today_spending(
    entries: &[navi_finance::journal::Transaction],
    day: Day,
) -> (u32, Vec<navi_extensions::RecordDaySpending>) {
    use navi_finance::{
        currency::Currency,
        review::{FlowKind, flow_in},
    };
    let start = entries.partition_point(|entry| entry.at.date() < day.0);
    let end = entries.partition_point(|entry| entry.at.date() <= day.0);
    let entries = &entries[start..end];
    // A split transaction can include expenses in more than one currency.
    // Count each entry once, independently of its number of postings.
    let count = entries
        .iter()
        .filter(|entry| {
            entry
                .postings
                .iter()
                .any(|p| p.account.kind() == navi_finance::account::AccountKind::Expenses)
        })
        .count();
    let spending = Currency::ALL
        .into_iter()
        .filter_map(|currency| {
            let spending = flow_in(entries, day.0, day.0, currency, FlowKind::Spending);
            (spending.records > 0).then(|| navi_extensions::RecordDaySpending {
                currency: currency.code().into(),
                minor: spending.total.to_string(),
            })
        })
        .collect();
    (u32::try_from(count).unwrap_or(u32::MAX), spending)
}

/// The optional monthly CNY budget's even pace for `day`: what the month has
/// left before today, spread over the days left including today.
pub(crate) fn budget_pace(
    entries: &[navi_finance::journal::Transaction],
    day: Day,
    monthly: Option<i64>,
    (reserved, paid_today): (i128, i128),
) -> Option<navi_extensions::TodayBudget> {
    use navi_finance::{
        currency::Currency,
        review::{FlowKind, flow_in},
    };
    let monthly = monthly?;
    let first = day.0.first_of_month();
    let spent_before = if day.0 > first {
        let yesterday = day.plus_days(-1).0;
        let start = entries.partition_point(|entry| entry.at.date() < first);
        let end = entries.partition_point(|entry| entry.at.date() <= yesterday);
        flow_in(
            &entries[start..end],
            first,
            yesterday,
            Currency::CNY,
            FlowKind::Spending,
        )
        .total
    } else {
        0
    };
    let days_left = u32::try_from(day.0.days_in_month() - day.0.day() + 1).ok()?;
    // A forecast may never excuse more than actual gross CNY expenses.
    let paid_today = if paid_today > 0 {
        let start = entries.partition_point(|t| t.at.date() < day.0);
        let gross = entries[start..]
            .iter()
            .take_while(|t| t.at.date() == day.0)
            .flat_map(|t| &t.postings)
            .filter(|p| {
                p.account.kind() == navi_finance::account::AccountKind::Expenses
                    && p.account.currency() == Currency::CNY
                    && p.amount > 0
            })
            .map(|p| i128::from(p.amount))
            .sum::<i128>();
        paid_today.min(gross)
    } else {
        0
    };
    navi_extensions::TodayBudget::pace(
        i128::from(monthly),
        spent_before,
        days_left,
        reserved,
        paid_today,
    )
}

/// Today intentionally shows at most two short draft teasers, across all
/// pending drafts. Normalize controls to spaces before exposing the same
/// single-line labels in either Today surface.
pub(crate) fn pending_summary() -> (usize, Vec<String>) {
    crate::features::capture::workflow::project(|drafts| {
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

#[derive(Clone, PartialEq)]
pub(crate) struct Snapshot {
    pub(crate) weight: Weight,
    pub(crate) metrics: Option<navi_health::bodycomp::BodyMetrics>,
    pub(crate) measurement: Option<navi_health::measurement::Measurement>,
    pub(crate) bmi: Option<f64>,
}

/// Join only on the kept weight's day. A newer manual weight must never
/// borrow composition from an older measurement. Provenance freezes BMI's
/// height; manual weights use the current profile.
fn snapshot(day: Day) -> Option<Snapshot> {
    let weight = weights::latest_until(day)?;
    snapshot_for(weight)
}

pub(crate) fn snapshot_for(weight: Weight) -> Option<Snapshot> {
    // Read the mirror to track replacements, but trust frozen composition
    // only after its evidence validates against both persisted records.
    let saved = body_metrics::on(weight.day).map(|entry| entry.metrics);
    let (metrics, measurement) = match measurements::evidence_on(weight.day) {
        measurements::MeasurementEvidence::Unattributed => (saved, None),
        measurements::MeasurementEvidence::Confirmed(m) => (m.metrics.clone(), Some(m)),
        measurements::MeasurementEvidence::Rejected => (None, None),
    };
    let bmi = measurement.as_ref().map_or_else(
        || settings::height_cm().and_then(|h| navi_health::bodycomp::bmi(weight.kg, h)),
        |m| m.summary().bmi,
    );
    Some(Snapshot {
        weight,
        metrics,
        measurement,
        bmi,
    })
}

/// Exact latest kept record for the native Today body action.
pub(crate) fn latest_body_day(day: Day) -> Option<Day> {
    weights::latest_until(day).map(|weight| weight.day)
}

/// Use the same exact-day evidence join as the native body card. No older
/// composition or current profile can replace a confirmed scale estimate.
pub(crate) fn today_body(day: Day) -> Option<navi_extensions::TodayBody> {
    let data = snapshot(day)?;
    Some(navi_extensions::TodayBody {
        day: data.weight.day.to_string(),
        kg: data.weight.kg,
        weekly_change_kg: weights::weekly_change(data.weight),
        bmi: data.bmi,
        body_fat_percent: data
            .metrics
            .as_ref()
            .map(|metrics| metrics.body_fat_percent),
    })
}

/// Only a habit makes an absence worth mentioning: three of the last seven days.
pub(crate) fn missing_meal(
    now: jiff::civil::Time,
    logged: impl Fn(i32, MealSlot) -> bool,
) -> Option<TodayMeal> {
    [
        (21, 30, MealSlot::Dinner, TodayMeal::Dinner),
        (14, 30, MealSlot::Lunch, TodayMeal::Lunch),
        (10, 30, MealSlot::Breakfast, TodayMeal::Breakfast),
    ]
    .into_iter()
    .filter(|(hour, minute, ..)| (now.hour(), now.minute()) >= (*hour, *minute))
    .find(|(_, _, slot, _)| !logged(0, *slot) && (1..=7).filter(|n| logged(*n, *slot)).count() >= 3)
    .map(|(.., meal)| meal)
}

pub(crate) struct MealGap {
    pub meal: TodayMeal,
    pub recorded: usize,
}

pub(crate) fn meal_gap(day: Day) -> Option<MealGap> {
    use crate::features::{
        capture::{model::Record, workflow},
        health::meals,
    };
    let log = meals::summaries_snapshot();
    let logged = |ago, slot| {
        log.get(&day.plus_days(-ago))
            .is_some_and(|item| item.coverage.recorded(slot))
    };
    let meal = missing_meal(clock_time(), logged)?;
    let slot = match meal {
        TodayMeal::Breakfast => MealSlot::Breakfast,
        TodayMeal::Lunch => MealSlot::Lunch,
        TodayMeal::Dinner => MealSlot::Dinner,
    };
    if workflow::project(|drafts| {
        drafts.iter().any(|d| {
            d.records
                .iter()
                .any(|r| matches!(r,Record::Meal{slot:s,day:d,..} if *s==slot && *d==day))
        })
    }) {
        return None;
    }
    Some(MealGap {
        meal,
        recorded: (1..=7).filter(|ago| logged(*ago, slot)).count(),
    })
}

fn clock_time() -> jiff::civil::Time {
    use crate::infrastructure::clock;
    clock::zoned(clock::foreground_ms()).time()
}
