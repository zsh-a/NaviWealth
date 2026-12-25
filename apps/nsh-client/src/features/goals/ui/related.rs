//! Display only goals whose *current period* actually contains this record.
//! Resolve links on demand in More, not while opening a record sheet.
use super::*;
use crate::{
    features::{dining, finance::ledger, metrics::Domain},
    infrastructure::database as db,
    shell::{
        components::detail_kit,
        presentation::{self, Detail, Link},
    },
};
use navi_finance::{account::AccountKind, journal::Transaction};
use navi_health::meal::Day;

fn covers(g: &Goal, day: Day) -> bool {
    let today = clock::today();
    g.plan.active(today)
        && g.span(today, s().week_start())
            .is_some_and(|span| span.contains(day))
}

fn payment(g: &Goal, entry: &Transaction, delivery: bool) -> bool {
    let spec = &g.plan.spec;
    entry
        .purchase()
        .is_some_and(|(currency, _)| Some(currency) == spec.currency)
        && match spec.metric {
            Metric::DeliveryCost => delivery,
            Metric::PersonalCost | Metric::CostPerMeal => spec
                .onsite_merchant
                .as_ref()
                .is_none_or(|payee| !delivery && entry.payee.trim() == payee),
            Metric::Coverage => true,
            _ => false,
        }
}

fn matches(
    g: &Goal,
    day: Day,
    entry: Option<&Transaction>,
    bill: Option<&dining::Bill>,
    meal: bool,
) -> bool {
    let spec = &g.plan.spec;
    match spec.metric.domain() {
        Domain::Meal => meal && covers(g, day),
        Domain::Money => entry.is_some_and(|t| {
            covers(g, Day(t.at.date()))
                && t.postings.iter().any(|p| {
                    Some(p.account.currency()) == spec.currency
                        && spec
                            .expense_category
                            .as_ref()
                            .is_none_or(|a| &p.account == a)
                        && match p.account.kind() {
                            AccountKind::Expenses => {
                                matches!(spec.metric, Metric::Spending | Metric::Savings)
                            }
                            AccountKind::Income => {
                                matches!(spec.metric, Metric::Income | Metric::Savings)
                            }
                            _ => false,
                        }
                })
        }),
        Domain::Dining if meal && spec.metric == Metric::Coverage => covers(g, day),
        Domain::Dining => bill.is_some_and(|b| {
            entry.is_some_and(|t| payment(g, t, b.delivery))
                && if meal {
                    covers(g, day)
                } else {
                    b.meals.iter().any(|id| {
                        crate::features::health::meals::get(id).is_some_and(|m| covers(g, m.day))
                    })
                }
        }),
        _ => false,
    }
}

pub(crate) fn menu(
    source: Detail,
    day: Day,
    close: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    dynamic(move || {
        let goals = all().ok()?;
        if goals.is_empty() {
            return None;
        }
        dining::observe_changes();
        let bill = db::with(|c| match &source {
            Detail::Meal(id) => dining::for_meal(c, id),
            Detail::Transaction(id) => dining::for_payment(c, id),
        })?
        .ok()?;
        let entries = ledger::transactions_snapshot();
        let id = match &source {
            Detail::Meal(_) => bill.as_ref().map(|b| &b.payment),
            Detail::Transaction(id) => Some(id),
        };
        let entry = id.and_then(|id| entries.iter().find(|t| &t.id == id));
        let meal = matches!(source, Detail::Meal(_));
        let rows = goals
            .into_iter()
            .filter(|g| matches(g, day, entry, bill.as_ref(), meal));
        Some(view().children(rows.map(|goal| {
            let original = source.clone();
            let label = format!("{} · {}", goal.plan.label(), goal.plan.condition());
            detail_kit::menu_row(
                Btn::ghost()
                    .icon(Icon::Target)
                    .label(move || label.clone().into()),
                move || {
                    presentation::follow(
                        original.clone(),
                        Link::Page(Route::Goals(Some(goal.id.clone()))),
                        close,
                    );
                },
            )
            .test_id("record-goal")
        })))
    })
}
