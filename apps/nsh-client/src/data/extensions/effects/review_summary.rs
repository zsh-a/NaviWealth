//! Immutable native Review inputs. The extension receives only typed summaries;
//! the existing domain calculations own comparison windows and every total.
use crate::{
    data::{clock, finance, garmin, meals, notes, settings, weights},
    domain::{
        meal::{Day, DaySummary},
        recognition::Lang,
    },
    i18n::s,
};
use navi_extensions::{
    Manifest, ReviewCashBucket, ReviewCashFlow, ReviewCategory, ReviewContributions,
    ReviewCurrency, ReviewDay, ReviewEvent, ReviewEvents, ReviewFinance, ReviewFlow, ReviewHealth,
    ReviewHealthStats, ReviewNetWorth, ReviewNote, ReviewNotes, ReviewNutrition, ReviewPeriod,
    ReviewRecovery, ReviewSection, ReviewSelection, ReviewSpan, ReviewSummary,
};
use navi_finance::{
    account::Account,
    attribution::{self, Outcome},
    currency::{Currency, FxRate},
    holdings::Book,
    journal::Transaction,
    review as finance_review,
};
use navi_health::{
    garmin::GarminDay,
    review::{self as health_review, Period, WeekStart},
    weight::records::Weight,
};
use std::{collections::BTreeMap, rc::Rc};

use super::super::events;

#[derive(Clone, PartialEq)]
pub(in crate::data::extensions) struct ReviewSnapshot {
    today: Day,
    week_start: WeekStart,
    lang: Lang,
    finance: Option<FinanceSnapshot>,
    health: Option<HealthSnapshot>,
    events: Option<events::ReviewSnapshot>,
    notes: Option<Vec<(Day, String)>>,
}
#[derive(Clone, PartialEq)]
struct FinanceSnapshot {
    entries: Rc<Vec<Transaction>>,
    book: Rc<Book>,
    rates: Rc<Vec<FxRate>>,
    budget: Option<i64>,
}
#[derive(Clone, PartialEq)]
struct HealthSnapshot {
    meals: Vec<(Day, DaySummary)>,
    weights: Vec<Weight>,
    garmin: Vec<(Day, GarminDay)>,
    connected: bool,
    coverage: garmin::ReviewCoverage,
    goal: Option<f64>,
}

pub(in crate::data::extensions) fn snapshot(manifest: &Manifest) -> Option<ReviewSnapshot> {
    let spec = manifest.inputs.review.as_ref()?;
    let today = clock::today();
    let strings = s();
    let week_start = strings.week_start();
    // Even the earliest allowed week and its predecessor fit inside the
    // corresponding monthly history. Weight trends require full history.
    let earliest = health_review::period_days_starting(
        Period::Month,
        today,
        i32::from(spec.max_back) + 1,
        week_start,
    )[0];
    let includes = |section| spec.sections.contains(&section);
    Some(ReviewSnapshot {
        today,
        week_start,
        lang: strings.lang,
        finance: includes(ReviewSection::Finance).then(|| FinanceSnapshot {
            entries: finance::transactions_snapshot(),
            book: finance::holdings_snapshot(),
            rates: finance::rates_snapshot(),
            budget: settings::monthly_budget(),
        }),
        health: includes(ReviewSection::Health).then(|| HealthSnapshot {
            meals: meals::summaries_between(earliest, today),
            weights: weights::all(),
            garmin: garmin::between(earliest, today),
            connected: garmin::connected(),
            coverage: garmin::review_coverage(),
            goal: settings::goal(),
        }),
        events: includes(ReviewSection::Events).then(events::review_snapshot),
        notes: includes(ReviewSection::Notes).then(|| notes::between(earliest, today)),
    })
}

fn span(from: Day, to: Day) -> ReviewSpan {
    ReviewSpan {
        from: from.to_string(),
        to: to.to_string(),
    }
}

fn selection_period(selection: ReviewSelection) -> Period {
    match selection.period {
        ReviewPeriod::Week => Period::Week,
        ReviewPeriod::Month => Period::Month,
    }
}

fn selection_days(selection: ReviewSelection, today: Day, week_start: WeekStart) -> Vec<Day> {
    health_review::period_days_starting(
        selection_period(selection),
        today,
        i32::from(selection.back),
        week_start,
    )
}

pub(super) fn selected_days(selection: ReviewSelection) -> Vec<Day> {
    selection_days(selection, clock::today(), s().week_start())
}

impl ReviewSnapshot {
    pub(super) fn summary(&self, selection: ReviewSelection) -> ReviewSummary {
        let period = selection_period(selection);
        let back = i32::from(selection.back);
        let days = selection_days(selection, self.today, self.week_start);
        let previous_days =
            health_review::period_days_starting(period, self.today, back + 1, self.week_start);
        let (from, to) = (days[0], days[days.len() - 1]);
        let (previous_from, previous_to) =
            (previous_days[0], previous_days[previous_days.len() - 1]);
        let full_end = match period {
            Period::Week => from.plus_days(6),
            Period::Month => Day(from.0.last_of_month()),
        };
        let comparable_to = Day(finance_review::comparison_end(
            from.0,
            full_end.0,
            previous_from.0,
            previous_to.0,
            self.today.0,
        ));
        ReviewSummary {
            selection,
            current: span(from, to),
            previous: span(previous_from, comparable_to),
            previous_full: span(previous_from, previous_to),
            finance: self.finance.as_ref().map(|snapshot| {
                snapshot.summary(
                    selection,
                    (from, to),
                    (previous_from, comparable_to),
                    self.lang,
                )
            }),
            health: self.health.as_ref().map(|snapshot| {
                let (current, daily) = snapshot.stats(&days);
                let (previous, _) = snapshot.stats(&previous_days);
                ReviewHealth {
                    current,
                    previous,
                    daily,
                    garmin_connected: snapshot.connected,
                    goal_kcal: snapshot.goal,
                    garmin_covered: snapshot.coverage.covers(from, to, self.today),
                }
            }),
            events: self.events.as_ref().map(|snapshot| {
                let mut stats: Vec<_> = snapshot
                    .stats(from, to, previous_from, previous_to, period == Period::Week)
                    .into_iter()
                    .filter(|stat| {
                        (stat.mounted.kind.pinned && !stat.mounted.archived)
                            || stat.current != 0
                            || stat.previous != 0
                    })
                    .collect();
                stats.sort_by(|a, b| a.mounted.extension_id.cmp(&b.mounted.extension_id));
                ReviewEvents {
                    total: count(stats.len()),
                    items: stats
                        .into_iter()
                        .take(24)
                        .map(|stat| {
                            let unit = stat.unit_label_for(self.lang);
                            ReviewEvent {
                                owner: stat.mounted.extension_id,
                                owner_name: stat.mounted.extension_name,
                                name: stat.mounted.kind.name,
                                kind: stat.mounted.kind.id,
                                unit,
                                current: stat.current.to_string(),
                                previous: stat.previous.to_string(),
                                daily: stat
                                    .daily
                                    .into_iter()
                                    .flatten()
                                    .map(|value| value.to_string())
                                    .collect(),
                            }
                        })
                        .collect(),
                }
            }),
            notes: self.notes.as_ref().map(|notes| ReviewNotes {
                items: notes
                    .iter()
                    .filter(|(day, _)| (from..=to).contains(day))
                    .map(|(day, text)| ReviewNote {
                        day: day.to_string(),
                        text: text.clone(),
                    })
                    .collect(),
            }),
        }
    }
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

pub(super) fn currency(value: ReviewCurrency) -> Currency {
    match value {
        ReviewCurrency::Cny => Currency::CNY,
        ReviewCurrency::Hkd => Currency::HKD,
        ReviewCurrency::Usd => Currency::USD,
    }
}
fn review_currency(value: Currency) -> ReviewCurrency {
    match value {
        Currency::CNY => ReviewCurrency::Cny,
        Currency::HKD => ReviewCurrency::Hkd,
        Currency::USD => ReviewCurrency::Usd,
    }
}

type Categories = Vec<(String, i64)>;
fn flow(current: (i64, usize, Categories), previous: (i64, usize, Categories)) -> ReviewFlow {
    let (current_minor, current_records, current_categories) = current;
    let (previous_minor, previous_records, previous_categories) = previous;
    let current_amounts: BTreeMap<_, _> = current_categories.iter().cloned().collect();
    let previous_amounts: BTreeMap<_, _> = previous_categories.iter().cloned().collect();
    // Current native ranking first, followed by categories present only in
    // the comparable period; absent category amounts really are zero.
    let keys = current_categories.iter().map(|(name, _)| name).chain(
        previous_categories
            .iter()
            .map(|(name, _)| name)
            .filter(|name| !current_amounts.contains_key(*name)),
    );
    let category_count = count(keys.clone().count());
    let categories = keys
        .take(12)
        .map(|name| ReviewCategory {
            account: name.clone(),
            name: Account::parse(name)
                .map_or_else(|_| name.clone(), |account| account.name().to_owned()),
            current_minor: current_amounts.get(name).copied().unwrap_or(0).to_string(),
            previous_minor: previous_amounts.get(name).copied().unwrap_or(0).to_string(),
        })
        .collect();
    ReviewFlow {
        current_minor: current_minor.to_string(),
        current_records: count(current_records),
        previous_minor: previous_minor.to_string(),
        previous_records: count(previous_records),
        category_count,
        categories,
    }
}

/// Keep the native ranking, grouping only the tail. Each bucket has its
/// exact minor amount and underlying category count.
fn cash_buckets(categories: &[(String, i64)], cap: usize, lang: Lang) -> Vec<ReviewCashBucket> {
    let individual = if categories.len() > cap {
        cap - 1
    } else {
        categories.len()
    };
    let mut buckets: Vec<_> = categories[..individual]
        .iter()
        .map(|(name, minor)| {
            let label = Account::parse(name).map_or_else(
                |_| name.clone(),
                |account| crate::pages::finance::rows::category_label_for(&account, lang),
            );
            ReviewCashBucket {
                label,
                minor: minor.to_string(),
                count: 1,
            }
        })
        .collect();
    let rest = &categories[individual..];
    if !rest.is_empty() {
        // The domain already checked the full nonnegative side's i64 total.
        let amount = rest
            .iter()
            .map(|(_, minor)| i128::from(*minor))
            .sum::<i128>();
        buckets.push(ReviewCashBucket {
            label: if lang == Lang::Zh { "其他" } else { "Other" }.into(),
            minor: amount.to_string(),
            count: count(rest.len()),
        });
    }
    buckets
}

fn project_cash_flow(
    result: Result<finance_review::CashFlow, finance_review::CashFlowOverflow>,
    lang: Lang,
) -> ReviewCashFlow {
    let Ok(flow) = result else {
        return ReviewCashFlow::Unavailable;
    };
    if flow.is_empty() {
        return ReviewCashFlow::Empty;
    }
    let sources = flow
        .sources
        .iter()
        .map(|(_, amount)| i128::from(*amount))
        .sum::<i128>();
    let uses = flow
        .uses
        .iter()
        .map(|(_, amount)| i128::from(*amount))
        .sum::<i128>();
    let total = sources + i128::from(flow.drawn);
    if total != uses + i128::from(flow.buys) + i128::from(flow.kept)
        || i64::try_from(total).is_err()
    {
        return ReviewCashFlow::Unavailable;
    }
    ReviewCashFlow::Complete {
        total_minor: total.to_string(),
        source_minor: sources.to_string(),
        buys_minor: flow.buys.to_string(),
        kept_minor: flow.kept.to_string(),
        drawn_minor: flow.drawn.to_string(),
        source_count: count(flow.sources.len()),
        use_count: count(flow.uses.len()),
        sources: cash_buckets(&flow.sources, 5, lang),
        uses: cash_buckets(&flow.uses, 4, lang),
    }
}

impl FinanceSnapshot {
    fn summary(
        &self,
        selection: ReviewSelection,
        current: (Day, Day),
        previous: (Day, Day),
        lang: Lang,
    ) -> ReviewFinance {
        let selected = currency(selection.currency);
        let (from, to) = current;
        let spending = |(from, to): (Day, Day)| {
            let spending = finance_review::spending_in(&self.entries, from.0, to.0, selected);
            (spending.total, spending.records, spending.categories)
        };
        let income = |(from, to): (Day, Day)| {
            let income = finance_review::income_in(&self.entries, from.0, to.0, selected);
            (income.total, income.records, income.categories)
        };
        ReviewFinance {
            spending: flow(spending(current), spending(previous)),
            income: flow(income(current), income(previous)),
            budget_minor: (selection.period == ReviewPeriod::Month && selected == Currency::CNY)
                .then_some(self.budget)
                .flatten()
                .map(|budget| budget.to_string()),
            net_worth: self.net_worth(current),
            cash_flow: (selection.period == ReviewPeriod::Month).then(|| {
                project_cash_flow(
                    finance_review::cash_flow(&self.entries, from.0, to.0, selected),
                    lang,
                )
            }),
        }
    }
    fn net_worth(&self, (from, to): (Day, Day)) -> ReviewNetWorth {
        if self.entries.is_empty() {
            return ReviewNetWorth::NoRecords;
        }
        match attribution::attribute(
            &self.book,
            &self.entries,
            &self.rates,
            from.plus_days(-1).0,
            to.0,
        ) {
            Ok(Outcome::Complete(a)) => ReviewNetWorth::Complete {
                start_minor: a.start.to_string(),
                end_minor: a.end.to_string(),
                change_minor: a.change().to_string(),
                contributions: ReviewContributions {
                    income_minor: a.income.to_string(),
                    spending_minor: a.spending.to_string(),
                    investment_minor: a.investment.to_string(),
                    openings_minor: a.openings.to_string(),
                    adjustments_minor: a.adjustments.to_string(),
                    exchange_minor: a.exchange.to_string(),
                },
            },
            Ok(Outcome::Missing(currencies)) => ReviewNetWorth::MissingRates {
                currencies: currencies.into_iter().map(review_currency).collect(),
            },
            Err(error) => {
                log::warn!("review: no net worth attribution: {error}");
                ReviewNetWorth::Unavailable
            }
        }
    }
}

impl HealthSnapshot {
    fn stats(&self, days: &[Day]) -> (ReviewHealthStats, Vec<ReviewDay>) {
        let first = days[0];
        let last = days[days.len() - 1];
        let summaries: Vec<_> = days
            .iter()
            .map(|day| {
                self.meals
                    .binary_search_by_key(day, |(d, _)| *d)
                    .ok()
                    .map_or_else(DaySummary::default, |i| self.meals[i].1)
            })
            .collect();
        let intake = health_review::intake(&summaries);
        let weight_by_day = |day: Day| {
            self.weights
                .binary_search_by_key(&day, |w| w.day)
                .ok()
                .map(|i| self.weights[i].kg)
        };
        let daily: Vec<_> = days
            .iter()
            .zip(intake.kcal)
            .map(|(&day, kcal)| ReviewDay {
                day: day.to_string(),
                kcal,
                weight_kg: weight_by_day(day),
            })
            .collect();
        let garmin: Vec<_> = self
            .garmin
            .iter()
            .filter(|(day, _)| (first..=last).contains(day))
            .map(|(_, data)| data.clone())
            .collect();
        let r = health_review::recovery(&garmin);
        let stats = ReviewHealthStats {
            logged_days: count(intake.logged_days),
            average: intake.average.map(|n| ReviewNutrition {
                kcal: n.kcal,
                protein_g: n.protein,
                carbs_g: n.carbs,
                fat_g: n.fat,
            }),
            weight_days: count(daily.iter().filter(|day| day.weight_kg.is_some()).count()),
            weight_change_kg: health_review::weight_change(&self.weights, first, last),
            recovery: ReviewRecovery {
                measured_days: count(r.days),
                sleep_seconds: r.sleep_seconds,
                sleep_score: r.sleep_score,
                resting_hr: r.resting_hr,
                hrv_ms: r.hrv_ms,
                body_battery_high: r.body_battery_high,
                steps: r.steps,
                stress_avg: r.stress_avg,
                burned_kcal: r.burned_kcal,
                burned_days: count(r.burned_days),
            },
        };
        (stats, daily)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_finance::journal::{self, Entry, Source};
    use navi_health::nutrition::Nutrients;

    fn day(text: &str) -> Day {
        text.parse().unwrap()
    }

    fn entry(id: &str, date: &str) -> Entry {
        Entry {
            id: id.into(),
            at: day(date).0.at(12, 0, 0, 0),
            payee: "Fixture".into(),
            note: String::new(),
            source: Source::Manual,
        }
    }

    #[test]
    fn review_summary_matches_native_elapsed_finance_and_full_health_periods() {
        let manifest = Manifest::parse(r#"{"id":"review-test","name":"Review","version":"1","api":"2","slots":["extension-page"],"permissions":["read-review"],"inputs":{"review":{"max_back":12,"sections":["finance","health","notes"]}}}"#).unwrap();
        let cash = Account::parse("资产:现金").unwrap();
        let food = Account::parse("支出:餐饮").unwrap();
        let travel = Account::parse("支出:交通").unwrap();
        let entries = vec![
            journal::spend(entry("current", "2026-12-01"), &cash, &food, 12_345).unwrap(),
            journal::spend(entry("prior", "2026-11-02"), &cash, &travel, 1_000).unwrap(),
            journal::spend(entry("prior-late", "2026-11-15"), &cash, &food, 10_000).unwrap(),
        ];
        let snapshot = ReviewSnapshot {
            today: day("2026-12-03"),
            week_start: WeekStart::Monday,
            lang: Lang::En,
            finance: Some(FinanceSnapshot {
                entries: Rc::new(entries),
                book: Rc::default(),
                rates: Rc::default(),
                budget: Some(300_000),
            }),
            health: Some(HealthSnapshot {
                meals: vec![
                    (
                        day("2026-11-15"),
                        DaySummary {
                            total: Nutrients::new(900.0, 50.0, 100.0, 20.0),
                            meals: 1,
                        },
                    ),
                    (
                        day("2026-12-02"),
                        DaySummary {
                            total: Nutrients::new(500.0, 20.0, 50.0, 10.0),
                            meals: 1,
                        },
                    ),
                ],
                weights: vec![
                    Weight {
                        day: day("2026-11-15"),
                        kg: 72.0,
                        logged_at_ms: 1,
                    },
                    Weight {
                        day: day("2026-12-03"),
                        kg: 71.0,
                        logged_at_ms: 2,
                    },
                ],
                garmin: vec![(
                    day("2026-11-15"),
                    GarminDay {
                        steps: Some(1234),
                        ..Default::default()
                    },
                )],
                connected: false,
                coverage: garmin::ReviewCoverage::default(),
                goal: Some(1800.0),
            }),
            events: None,
            notes: Some(vec![
                (day("2026-11-20"), "Prior only".into()),
                (day("2026-12-03"), "Current note ☀".into()),
            ]),
        };
        let selection = ReviewSelection {
            period: ReviewPeriod::Month,
            back: 0,
            currency: ReviewCurrency::Cny,
        };
        let summary = snapshot.summary(selection);
        summary.check(&manifest, "2026-12-03").unwrap();
        assert_eq!(summary.current, span(day("2026-12-01"), day("2026-12-03")));
        assert_eq!(summary.previous, span(day("2026-11-01"), day("2026-11-03")));
        assert_eq!(
            summary.previous_full,
            span(day("2026-11-01"), day("2026-11-30"))
        );
        let f = summary.finance.unwrap();
        assert_eq!(f.spending.current_minor, "12345");
        assert_eq!(f.spending.previous_minor, "1000");
        assert_eq!(
            (f.spending.current_records, f.spending.previous_records),
            (1, 1)
        );
        assert_eq!(f.spending.category_count, 2);
        assert_eq!(f.spending.categories[0].name, "餐饮");
        assert_eq!(f.spending.categories[0].account, "支出:餐饮");
        assert!(
            matches!(f.cash_flow, Some(ReviewCashFlow::Complete {drawn_minor,..}) if drawn_minor == "12345")
        );
        assert_eq!(f.spending.categories[1].previous_minor, "1000");
        assert_eq!(f.budget_minor.as_deref(), Some("300000"));
        assert!(
            matches!(f.net_worth,ReviewNetWorth::Complete {change_minor,..} if change_minor == "-12345")
        );
        let h = summary.health.unwrap();
        assert_eq!((h.current.logged_days, h.previous.logged_days), (1, 1));
        assert_eq!(h.previous.average.unwrap().kcal, 900.0);
        assert_eq!(h.previous.recovery.steps, Some(1234.0));
        assert_eq!(h.daily[0].kcal, None);
        assert_eq!(h.daily[1].kcal, Some(500.0));
        assert_eq!(h.daily[2].weight_kg, Some(71.0));
        assert_eq!(h.current.recovery.measured_days, 0);
        assert_eq!(h.goal_kcal, Some(1800.0));
        assert!(!h.garmin_covered);
        assert_eq!(summary.notes.unwrap().items[0].text, "Current note ☀");
        assert!(summary.events.is_none());
        let usd = snapshot.summary(ReviewSelection {
            currency: ReviewCurrency::Usd,
            ..selection
        });
        let f = usd.finance.unwrap();
        assert_eq!(f.spending.current_minor, "0");
        assert_eq!(f.spending.category_count, 0);
        assert_eq!(f.budget_minor, None);
    }

    #[test]
    fn review_cash_flow_groups_exact_category_tail_and_kept_or_drawn() {
        use navi_finance::journal::Posting;
        let cash = Account::parse("资产:Cash").unwrap();
        let row = |id: &str, category: Account, amount: i64, source: Source| {
            let base = entry(id, "2026-12-01");
            Transaction {
                id: base.id,
                at: base.at,
                payee: base.payee,
                note: base.note,
                source,
                postings: vec![
                    Posting {
                        account: category,
                        amount,
                    },
                    Posting {
                        account: cash.clone(),
                        amount: -amount,
                    },
                ],
            }
        };
        let manual = |id: &str, category: &str, amount: i64| {
            row(
                id,
                Account::parse(category).unwrap(),
                amount,
                Source::Manual,
            )
        };
        let holding = Account::parse(&format!(
            "资产:{}fund",
            navi_finance::holdings::ACCOUNT_PREFIX
        ))
        .unwrap();
        let mut rows = vec![
            manual("salary", "收入:Salary", -10000),
            manual("bonus1", "收入:Bonus1", -400),
            manual("bonus2", "收入:Bonus2", -300),
            manual("bonus3", "收入:Bonus3", -200),
            manual("bonus4", "收入:Bonus4", -100),
            manual("refund", "支出:Refund", -500),
            manual("food", "支出:Food", 3000),
            manual("travel", "支出:Travel", 1000),
            manual("reversal", "收入:Reversal", 500),
            manual("shop", "支出:Shop", 200),
            manual("misc", "支出:Misc", 100),
            row(
                "buy",
                holding,
                4000,
                Source::Investment {
                    trade_id: "fixture".into(),
                },
            ),
            manual("transfer", "资产:Other wallet", 2000),
        ];
        let project = |rows: &[Transaction]| {
            project_cash_flow(
                finance_review::cash_flow(
                    rows,
                    day("2026-12-01").0,
                    day("2026-12-03").0,
                    Currency::CNY,
                ),
                Lang::En,
            )
        };
        let ReviewCashFlow::Complete {
            total_minor,
            source_minor,
            buys_minor,
            kept_minor,
            drawn_minor,
            source_count,
            use_count,
            sources,
            uses,
        } = project(&rows)
        else {
            panic!("expected complete flow")
        };
        assert_eq!(
            (
                &*total_minor,
                &*source_minor,
                &*buys_minor,
                &*kept_minor,
                &*drawn_minor
            ),
            ("11500", "11500", "4000", "2700", "0")
        );
        assert_eq!((source_count, use_count), (6, 5));
        assert_eq!((sources.len(), uses.len()), (5, 4));
        assert_eq!(
            (
                sources[4].label.as_str(),
                sources[4].minor.as_str(),
                sources[4].count
            ),
            ("Other", "300", 2)
        );
        assert_eq!(
            (
                uses[3].label.as_str(),
                uses[3].minor.as_str(),
                uses[3].count
            ),
            ("Other", "300", 2)
        );
        assert!(sources.iter().any(|bucket| bucket.label == "Refund"));
        assert!(uses.iter().any(|bucket| bucket.label == "Reversal"));
        assert!(matches!(project(&rows[12..]), ReviewCashFlow::Empty));
        rows.push(manual("more", "支出:Food", 5000));
        assert!(
            matches!(project(&rows), ReviewCashFlow::Complete {total_minor,kept_minor,drawn_minor,..}
            if total_minor == "13800" && kept_minor == "0" && drawn_minor == "2300")
        );
        let overflow = [
            manual("huge", "收入:Salary", -i64::MAX),
            manual("extra", "收入:Salary", -1),
        ];
        assert!(matches!(project(&overflow), ReviewCashFlow::Unavailable));
    }
}
