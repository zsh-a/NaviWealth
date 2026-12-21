//! Immutable native Review inputs. The extension receives only typed summaries;
//! the existing domain calculations own comparison windows and every total.
use crate::{
    features::{
        finance::ledger as finance,
        health::{meals, wearable, weights},
        review::{notes, review_facts::change_label},
        settings::preferences as settings,
    },
    i18n::s,
    infrastructure::clock,
};
use navi_extensions::{
    Manifest, Page, PageRequest, Query, ReviewCashBucket, ReviewCashFlow, ReviewCategory,
    ReviewContributions, ReviewCurrency, ReviewDay, ReviewEventQuery, ReviewFinance,
    ReviewFinanceDetail, ReviewFinanceDetailKind, ReviewFinanceDetailStatus, ReviewFinanceRow,
    ReviewFinanceTarget, ReviewFlow, ReviewHealth, ReviewHealthStats, ReviewNetWorth, ReviewNote,
    ReviewNotes, ReviewNutrition, ReviewPeriod, ReviewRecovery, ReviewSection,
    ReviewSelectedSpending, ReviewSelection, ReviewSpan, ReviewSummary,
};
use navi_finance::{
    account::{Account, AccountKind},
    attribution::{self, Outcome},
    currency::{Currency, FxRate},
    holdings::Book,
    journal::{Source, Transaction},
    review::{self as finance_review, FlowKind, FlowTotals},
};
use navi_health::{
    meal::{Day, DaySummary},
    recognition::Lang,
    review::{self as health_review, Period, WeekStart},
    wearable::WearableDay,
    weight::records::Weight,
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, Weak},
};

mod body;
mod event_detail;
mod reading;
use body::BodySnapshot;
pub(super) use body::body_target;
use event_detail::EventSnapshot;
pub(super) use event_detail::event_target;
use reading::ReadingSnapshot;
pub(super) use reading::reading_target;

#[derive(Clone, PartialEq)]
pub(in crate::extension_host) struct ReviewSnapshot {
    today: Day,
    week_start: WeekStart,
    lang: Lang,
    dining: Option<crate::features::dining::report::Snapshot>,
    finance: Option<FinanceSnapshot>,
    finance_details: bool,
    health: Option<HealthSnapshot>,
    events: Option<EventSnapshot>,
    notes: Option<Vec<(Day, String)>>,
    reading: Option<ReadingSnapshot>,
}
#[derive(Clone, PartialEq)]
struct FinanceSnapshot {
    entries: Arc<Vec<Transaction>>,
    book: Arc<Book>,
    rates: Arc<Vec<FxRate>>,
    budget: Option<i64>,
}
#[derive(Clone, PartialEq)]
struct HealthSnapshot {
    meals: Vec<(Day, DaySummary)>,
    weights: Arc<Vec<Weight>>,
    garmin: Vec<(Day, WearableDay)>,
    connected: bool,
    coverage: wearable::ReviewCoverage,
    goal: Option<f64>,
    body: Option<BodySnapshot>,
}

/// A direct native query knows its selected period and requested projection
/// up front. Read just those sections rather than constructing every Review
/// capability across the entire declared history on each interaction.
pub(super) async fn snapshot_for(
    manifest: &Manifest,
    query: &Query,
) -> Result<ReviewSnapshot, String> {
    let spec = manifest
        .inputs
        .review
        .as_ref()
        .ok_or("review snapshot not available")?;
    let today = clock::today();
    let strings = s();
    let week_start = strings.week_start();
    let selection = match query {
        Query::ReviewSummary { selection }
        | Query::ReviewBodyDetail { selection, .. }
        | Query::ReviewFinanceDetail { selection, .. }
        | Query::ReviewEventDetail { selection, .. }
        | Query::ReviewReading { selection, .. } => *selection,
        _ => return Err("expected a review query".into()),
    };
    let periods = Periods::new(selection, today, week_start);
    let (earliest, latest) = (periods.previous_full.0, periods.current.1.min(today));
    let includes = |section| {
        spec.sections.contains(&section)
            && match query {
                Query::ReviewSummary { .. } => true,
                Query::ReviewFinanceDetail { .. } => section == ReviewSection::Finance,
                Query::ReviewBodyDetail { .. } => section == ReviewSection::Health,
                Query::ReviewEventDetail { detail, .. } => {
                    section == ReviewSection::Events
                        || (section == ReviewSection::Health
                            && matches!(detail, ReviewEventQuery::SleepAssociation { .. }))
                }
                _ => false,
            }
    };
    let body_details = spec.health_details && matches!(query, Query::ReviewBodyDetail { .. });
    let reading = if spec.reading_details && matches!(query, Query::ReviewReading { .. }) {
        Some(ReadingSnapshot::current(selection, &periods).await?)
    } else {
        None
    };
    Ok(ReviewSnapshot {
        today,
        week_start,
        lang: strings.lang,
        dining: (includes(ReviewSection::Finance)
            && includes(ReviewSection::Health)
            && spec.finance_details
            && spec.health_details)
            .then(|| crate::features::dining::report::Snapshot::capture(earliest, latest))
            .transpose()?,
        finance: includes(ReviewSection::Finance).then(FinanceSnapshot::current),
        finance_details: spec.finance_details,
        health: includes(ReviewSection::Health).then(|| HealthSnapshot {
            meals: meals::summaries_between(earliest, latest),
            weights: weights::snapshot(),
            garmin: wearable::between(earliest, latest),
            connected: wearable::connected(),
            coverage: wearable::review_coverage(),
            goal: settings::goal(),
            body: body_details.then(|| BodySnapshot::current(earliest, latest)),
        }),
        events: includes(ReviewSection::Events)
            .then(|| EventSnapshot::current(spec.event_details, spec.event_associations)),
        notes: includes(ReviewSection::Notes).then(|| notes::between(earliest, latest)),
        reading,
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

/// All Review consumers use these same locale/calendar spans.
struct Periods {
    days: Vec<Day>,
    previous_days: Vec<Day>,
    current: (Day, Day),
    previous: (Day, Day),
    previous_full: (Day, Day),
}
impl Periods {
    fn new(selection: ReviewSelection, today: Day, week_start: WeekStart) -> Self {
        let period = selection_period(selection);
        let days = selection_days(selection, today, week_start);
        let previous_days = health_review::period_days_starting(
            period,
            today,
            i32::from(selection.back) + 1,
            week_start,
        );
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
            today.0,
        ));
        Self {
            days,
            previous_days,
            current: (from, to),
            previous: (previous_from, comparable_to),
            previous_full: (previous_from, previous_to),
        }
    }
}

/// Keep only the latest immutable finance projection. Health and note
/// revisions cannot force its journal/valuation calculation to repeat.
struct FinanceSummaryCache {
    entries: Weak<Vec<Transaction>>,
    book: Weak<Book>,
    rates: Weak<Vec<FxRate>>,
    budget: Option<i64>,
    selection: ReviewSelection,
    current: (Day, Day),
    previous: (Day, Day),
    lang: Lang,
    value: Arc<ReviewFinance>,
}
impl FinanceSummaryCache {
    fn matches(
        &self,
        source: &FinanceSnapshot,
        selection: ReviewSelection,
        current: (Day, Day),
        previous: (Day, Day),
        lang: Lang,
    ) -> bool {
        Weak::ptr_eq(&self.entries, &Arc::downgrade(&source.entries))
            && Weak::ptr_eq(&self.book, &Arc::downgrade(&source.book))
            && Weak::ptr_eq(&self.rates, &Arc::downgrade(&source.rates))
            && self.budget == source.budget
            && self.selection == selection
            && self.current == current
            && self.previous == previous
            && self.lang == lang
    }

    fn new(
        source: &FinanceSnapshot,
        selection: ReviewSelection,
        current: (Day, Day),
        previous: (Day, Day),
        lang: Lang,
        value: Arc<ReviewFinance>,
    ) -> Self {
        Self {
            entries: Arc::downgrade(&source.entries),
            book: Arc::downgrade(&source.book),
            rates: Arc::downgrade(&source.rates),
            budget: source.budget,
            selection,
            current,
            previous,
            lang,
            value,
        }
    }
}

static FINANCE_SUMMARY: Mutex<Option<FinanceSummaryCache>> = Mutex::new(None);

impl FinanceSnapshot {
    fn cached_summary(
        &self,
        selection: ReviewSelection,
        current: (Day, Day),
        previous: (Day, Day),
        lang: Lang,
    ) -> Arc<ReviewFinance> {
        if let Some(hit) = FINANCE_SUMMARY
            .lock()
            .expect("finance projection cache")
            .as_ref()
            .filter(|entry| entry.matches(self, selection, current, previous, lang))
        {
            return hit.value.clone();
        }
        let value = Arc::new(self.summary(selection, current, previous, lang));
        *FINANCE_SUMMARY.lock().expect("finance projection cache") = Some(
            FinanceSummaryCache::new(self, selection, current, previous, lang, value.clone()),
        );
        value
    }
}

impl ReviewSnapshot {
    pub(in crate::extension_host) fn summary(&self, selection: ReviewSelection) -> ReviewSummary {
        let periods = Periods::new(selection, self.today, self.week_start);
        let (from, to) = periods.current;
        let (previous_from, comparable_to) = periods.previous;
        let (_, previous_to) = periods.previous_full;
        ReviewSummary {
            selection,
            dining: self.dining.as_ref().and_then(|d| {
                d.review(
                    periods.current,
                    periods.previous,
                    currency(selection.currency),
                )
            }),
            current: span(from, to),
            previous: span(previous_from, comparable_to),
            previous_full: span(previous_from, previous_to),
            finance: self.finance.as_ref().map(|snapshot| {
                (*snapshot.cached_summary(
                    selection,
                    (from, to),
                    (previous_from, comparable_to),
                    self.lang,
                ))
                .clone()
            }),
            health: self.health.as_ref().map(|snapshot| {
                let length = periods
                    .previous_days
                    .partition_point(|day| *day <= comparable_to);
                snapshot.summary(&periods.days, &periods.previous_days[..length], self.today)
            }),
            events: self
                .events
                .as_ref()
                .map(|snapshot| snapshot.summary(selection, &periods, self.lang)),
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

    pub(super) fn finance_detail(
        &self,
        selection: ReviewSelection,
        kind: ReviewFinanceDetailKind,
        category: Option<&str>,
        page: &PageRequest,
    ) -> Result<ReviewFinanceDetail, String> {
        page.check()?;
        if !self.finance_details {
            return Err("review finance details are not declared".into());
        }
        let finance = self
            .finance
            .as_ref()
            .ok_or("review finance not available")?;
        let periods = Periods::new(selection, self.today, self.week_start);
        let category_account = category
            .map(|value| {
                let account =
                    Account::parse(value).map_err(|_| "invalid selected spending category")?;
                if kind != ReviewFinanceDetailKind::SelectedSpendingRecords
                    || account.kind() != AccountKind::Expenses
                    || account.currency() != currency(selection.currency)
                    || account.as_str() != value
                {
                    return Err("invalid selected spending category");
                }
                Ok(account)
            })
            .transpose()?;
        let (status, rows) = finance.detail_rows(selection, &periods, kind, category, self.lang);
        let selected_spending =
            (kind == ReviewFinanceDetailKind::SelectedSpendingRecords).then(|| {
                let total_minor = rows
                    .iter()
                    .map(|row| match row {
                        ReviewFinanceRow::Transaction { minor, .. } => {
                            minor.parse::<i128>().expect("exact spending amount")
                        }
                        _ => unreachable!("selected spending consists of transactions"),
                    })
                    .sum::<i128>()
                    .to_string();
                ReviewSelectedSpending {
                    category: category.map(str::to_owned),
                    name: category_account.as_ref().map(|account| {
                        crate::features::records::record_labels::category_label_for(
                            account, self.lang,
                        )
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(160)
                        .collect()
                    }),
                    total_minor,
                }
            });
        let total = u32::try_from(rows.len()).map_err(|_| "too many Review finance detail rows")?;
        let items = rows
            .into_iter()
            .skip(page.offset as usize)
            .take(usize::from(page.limit))
            .collect();
        Ok(ReviewFinanceDetail {
            selection,
            kind,
            status,
            selected_spending,
            current: span(periods.current.0, periods.current.1),
            previous: span(periods.previous.0, periods.previous.1),
            previous_full: span(periods.previous_full.0, periods.previous_full.1),
            page: Page {
                offset: page.offset,
                limit: page.limit,
                total,
                items,
            },
        })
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

struct ComparedCategory {
    account: String,
    current: Option<i128>,
    previous: Option<i128>,
}
impl ComparedCategory {
    fn summary(&self) -> ReviewCategory {
        ReviewCategory {
            name: self.name(),
            account: self.account.clone(),
            current_minor: self.current.unwrap_or(0).to_string(),
            previous_minor: self.previous.unwrap_or(0).to_string(),
            current_present: self.current.is_some(),
            previous_present: self.previous.is_some(),
        }
    }

    fn name(&self) -> String {
        Account::parse(&self.account).map_or_else(
            |_| self.account.clone(),
            |account| account.name().to_owned(),
        )
    }
}

struct ComparedFlow {
    current: FlowTotals,
    previous: FlowTotals,
}
impl ComparedFlow {
    fn categories(&self) -> Vec<ComparedCategory> {
        let current: BTreeMap<_, _> = self
            .current
            .categories
            .iter()
            .map(|(name, amount)| (name, *amount))
            .collect();
        let previous: BTreeMap<_, _> = self
            .previous
            .categories
            .iter()
            .map(|(name, amount)| (name, *amount))
            .collect();
        // Preserve native ordering; prior-only categories follow current
        // categories, including observed net-zero amounts.
        self.current
            .categories
            .iter()
            .map(|(name, _)| name)
            .chain(
                self.previous
                    .categories
                    .iter()
                    .map(|(name, _)| name)
                    .filter(|name| !current.contains_key(name)),
            )
            .map(|name| ComparedCategory {
                account: name.clone(),
                current: current.get(name).copied(),
                previous: previous.get(name).copied(),
            })
            .collect()
    }
    fn summary(&self, lang: Lang) -> ReviewFlow {
        let categories = self.categories();
        let category_count = count(categories.len());
        // Keep the first category in native order on equal increases.
        let largest_increase = categories
            .iter()
            .rev()
            .filter_map(|category| {
                let (now, before) = (category.current?, category.previous?);
                (now > before).then(|| (now.abs_diff(before), category))
            })
            .max_by_key(|(increase, _)| *increase)
            .map(|(_, category)| category.summary());
        let categories = categories
            .iter()
            .take(12)
            .map(ComparedCategory::summary)
            .collect();
        ReviewFlow {
            current_minor: self.current.total.to_string(),
            current_records: count(self.current.records),
            previous_minor: self.previous.total.to_string(),
            previous_records: count(self.previous.records),
            change_label: if self.current.records > 0 {
                change_label(self.current.total, self.previous.total, lang)
            } else {
                None
            },
            category_count,
            categories,
            largest_increase,
        }
    }
    fn rows(&self) -> Vec<ReviewFinanceRow> {
        self.categories()
            .into_iter()
            .map(|category| ReviewFinanceRow::Category {
                name: category.name(),
                account: category.account,
                current_minor: category.current.unwrap_or(0).to_string(),
                previous_minor: category.previous.unwrap_or(0).to_string(),
                current_present: category.current.is_some(),
                previous_present: category.previous.is_some(),
            })
            .collect()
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
                |account| {
                    crate::features::records::record_labels::category_label_for(&account, lang)
                },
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
    fn current() -> Self {
        Self {
            entries: finance::transactions_snapshot(),
            book: finance::holdings_snapshot(),
            rates: finance::rates_snapshot(),
            budget: finance::monthly_budget(),
        }
    }

    fn compared_flow(
        &self,
        selected: Currency,
        current: (Day, Day),
        previous: (Day, Day),
        kind: FlowKind,
    ) -> ComparedFlow {
        let flow = |(from, to): (Day, Day)| {
            finance_review::flow_in(&self.entries, from.0, to.0, selected, kind)
        };
        ComparedFlow {
            current: flow(current),
            previous: flow(previous),
        }
    }

    fn drivers(
        &self,
        (from, to): (Day, Day),
        (start, end): (Day, Day),
        selected: Currency,
        lang: Lang,
    ) -> navi_extensions::ReviewDrivers {
        use finance_review::mix::{Mix, period};
        use navi_extensions::{ReviewDriver, ReviewDrivers, ReviewMix};
        let mix = |m: &Mix| ReviewMix {
            purchases: count(m.purchases),
            routine_minor: m.routine.to_string(),
            fixed_minor: m.fixed.to_string(),
            one_off_minor: m.one_off.to_string(),
            refunds_minor: m.refunds.to_string(),
        };
        let now = period(&self.entries, from.0..=to.0, selected);
        let prior = period(&self.entries, start.0..=end.0, selected);
        let (merchants, amount) = now.new_merchants(&prior);
        ReviewDrivers {
            current: mix(&now.total),
            previous: mix(&prior.total),
            new_merchants: count(merchants),
            new_merchant_minor: amount.to_string(),
            leading: now.driver(&prior).map(|(name, a, b)| {
                let account = Account::parse(name).expect("expense account from journal");
                ReviewDriver {
                    account: name.into(),
                    name: crate::features::records::record_labels::category_label_for(
                        &account, lang,
                    )
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(160)
                    .collect(),
                    current: mix(a),
                    previous: mix(b),
                }
            }),
        }
    }

    fn summary(
        &self,
        selection: ReviewSelection,
        current: (Day, Day),
        previous: (Day, Day),
        lang: Lang,
    ) -> ReviewFinance {
        let selected = currency(selection.currency);
        let (from, to) = current;
        // Each day uses the same flow rules as the period total, so the
        // series always adds up to it exactly.
        let mut spending_daily = Vec::new();
        let mut day = from;
        while day <= to {
            let flow =
                finance_review::flow_in(&self.entries, day.0, day.0, selected, FlowKind::Spending);
            spending_daily.push(navi_extensions::ReviewFlowDay {
                day: day.to_string(),
                minor: (flow.records > 0).then(|| flow.total.to_string()),
            });
            day = day.plus_days(1);
        }
        ReviewFinance {
            drivers: self.drivers(current, previous, selected, lang),
            spending: self
                .compared_flow(selected, current, previous, FlowKind::Spending)
                .summary(lang),
            spending_daily,
            income: self
                .compared_flow(selected, current, previous, FlowKind::Income)
                .summary(lang),
            budget_minor: (selection.period == ReviewPeriod::Month && selected == Currency::CNY)
                .then_some(self.budget)
                .flatten()
                .map(|budget| budget.to_string()),
            net_worth: self.net_worth(current, lang),
            cash_flow: (selection.period == ReviewPeriod::Month).then(|| {
                project_cash_flow(
                    finance_review::cash_flow(&self.entries, from.0, to.0, selected),
                    lang,
                )
            }),
        }
    }
    fn attribution(
        &self,
        (from, to): (Day, Day),
    ) -> Result<Option<Outcome>, navi_finance::holdings::Error> {
        if self.entries.is_empty() {
            return Ok(None);
        }
        attribution::attribute(
            &self.book,
            &self.entries,
            &self.rates,
            from.plus_days(-1).0,
            to.0,
        )
        .map(Some)
    }

    fn net_worth(&self, current: (Day, Day), lang: Lang) -> ReviewNetWorth {
        match self.attribution(current) {
            Ok(None) => ReviewNetWorth::NoRecords,
            Ok(Some(Outcome::Complete(a))) => ReviewNetWorth::Complete {
                start_minor: a.start.to_string(),
                end_minor: a.end.to_string(),
                change_minor: a.change().to_string(),
                change_label: change_label(a.end.into(), a.start.into(), lang),
                contributions: Box::new(ReviewContributions {
                    income_minor: a.income.to_string(),
                    spending_minor: a.spending.to_string(),
                    investment_minor: a.investment.to_string(),
                    openings_minor: a.openings.to_string(),
                    adjustments_minor: a.adjustments.to_string(),
                    exchange_minor: a.exchange.to_string(),
                }),
            },
            Ok(Some(Outcome::Missing(currencies))) => ReviewNetWorth::MissingRates {
                currencies: currencies.into_iter().map(review_currency).collect(),
            },
            Err(error) => {
                log::warn!("review: no net worth attribution: {error}");
                ReviewNetWorth::Unavailable
            }
        }
    }
}

/// Amounts in attribution details are CNY contributions. Ordinary income
/// rows carry their own native currencies instead: the attribution converts
/// the aggregate, so individual FX conversions cannot reproduce its total.
fn transaction_title(row: &Transaction, fallback: &str) -> String {
    let label: String = row
        .payee
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(160)
        .collect();
    if label.trim().is_empty() {
        fallback.to_owned()
    } else {
        label
    }
}

impl FinanceSnapshot {
    fn flow_records(
        &self,
        (from, to): (Day, Day),
        kind: FlowKind,
        lang: Lang,
    ) -> Vec<ReviewFinanceRow> {
        let (account_kind, sign) = match kind {
            FlowKind::Income => (AccountKind::Income, -1),
            FlowKind::Spending => (AccountKind::Expenses, 1),
        };
        let mut entries: Vec<_> = self
            .entries
            .iter()
            .filter(|row| {
                (from.0..=to.0).contains(&row.at.date())
                    && !matches!(row.source, Source::Investment { .. })
            })
            .collect();
        entries.sort_by(|a, b| b.at.cmp(&a.at).then(a.id.cmp(&b.id)));
        let mut rows = Vec::new();
        for entry in entries {
            for currency in Currency::ALL {
                let mut postings = entry.postings.iter().filter(|posting| {
                    posting.account.kind() == account_kind && posting.account.currency() == currency
                });
                let Some(first) = postings.next() else {
                    continue;
                };
                let amount = sign
                    * (i128::from(first.amount)
                        + postings
                            .map(|posting| i128::from(posting.amount))
                            .sum::<i128>());
                if amount == 0 {
                    continue;
                }
                let fallback = crate::features::records::record_labels::category_label_for(
                    &first.account,
                    lang,
                );
                let title = transaction_title(entry, &fallback);
                rows.push(ReviewFinanceRow::Transaction {
                    spending_type: None,
                    new_merchant: false,
                    id: entry.id.clone(),
                    day: entry.at.date().to_string(),
                    title,
                    minor: amount.to_string(),
                    currency: review_currency(currency),
                });
            }
        }
        rows
    }

    /// Preserve the native spending detail's selected currency and exact category.
    /// Unlike attribution's ordinary flow records, include every matching expense
    /// posting (including investment-sourced entries and zero net postings).
    fn selected_spending_rows(
        &self,
        (start, end): (Day, Day),
        (from, to): (Day, Day),
        selected: ReviewCurrency,
        category: Option<&str>,
        lang: Lang,
    ) -> Vec<ReviewFinanceRow> {
        use navi_extensions::ReviewSpendingType as Kind;
        use navi_finance::journal::ExpenseType;
        let requested = currency(selected);
        let prior = finance_review::mix::period(&self.entries, start.0..=end.0, requested);
        finance_review::transactions_in(&self.entries, from.0, to.0, category, requested)
            .into_iter()
            .map(|entry| {
                let mut postings = entry.postings.iter().filter(|posting| {
                    posting.account.kind() == AccountKind::Expenses
                        && posting.account.currency() == requested
                        && category.is_none_or(|value| posting.account.as_str() == value)
                });
                let first = postings.next().expect("matched expense posting");
                let minor = i128::from(first.amount)
                    + postings
                        .map(|posting| i128::from(posting.amount))
                        .sum::<i128>();
                let fallback = crate::features::records::record_labels::category_label_for(
                    &first.account,
                    lang,
                );
                ReviewFinanceRow::Transaction {
                    title: transaction_title(&entry, &fallback),
                    new_merchant: !prior.categories.is_empty()
                        && minor > 0
                        && !entry.payee.trim().is_empty()
                        && !prior.merchants.contains_key(entry.payee.as_str()),
                    spending_type: Some(if minor < 0 {
                        Kind::Refund
                    } else {
                        match entry.expense_type {
                            ExpenseType::Routine => Kind::Routine,
                            ExpenseType::Fixed => Kind::Fixed,
                            ExpenseType::OneOff => Kind::OneOff,
                        }
                    }),
                    id: entry.id,
                    day: entry.at.date().to_string(),
                    minor: minor.to_string(),
                    currency: selected,
                }
            })
            .collect()
    }

    fn detail_rows(
        &self,
        selection: ReviewSelection,
        periods: &Periods,
        kind: ReviewFinanceDetailKind,
        category: Option<&str>,
        lang: Lang,
    ) -> (ReviewFinanceDetailStatus, Vec<ReviewFinanceRow>) {
        use ReviewFinanceDetailKind as Kind;
        use ReviewFinanceDetailStatus as Status;
        match kind {
            Kind::SpendingCategories | Kind::IncomeCategories => {
                let flow_kind = if kind == Kind::SpendingCategories {
                    FlowKind::Spending
                } else {
                    FlowKind::Income
                };
                return (
                    Status::Complete,
                    self.compared_flow(
                        currency(selection.currency),
                        periods.current,
                        periods.previous,
                        flow_kind,
                    )
                    .rows(),
                );
            }
            Kind::IncomeRecords | Kind::SpendingRecords => {
                let flow_kind = if kind == Kind::IncomeRecords {
                    FlowKind::Income
                } else {
                    FlowKind::Spending
                };
                return (
                    Status::Complete,
                    self.flow_records(periods.current, flow_kind, lang),
                );
            }
            Kind::SelectedSpendingRecords => {
                return (
                    Status::Complete,
                    self.selected_spending_rows(
                        periods.previous,
                        periods.current,
                        selection.currency,
                        category,
                        lang,
                    ),
                );
            }
            Kind::Investment | Kind::Openings | Kind::Adjustments => {}
        }
        let attribution = match self.attribution(periods.current) {
            Ok(Some(Outcome::Complete(attribution))) => attribution,
            Ok(Some(Outcome::Missing(_))) => return (Status::MissingRates, Vec::new()),
            Ok(None) => return (Status::NoRecords, Vec::new()),
            Err(error) => {
                log::warn!("review: no net worth attribution: {error}");
                return (Status::Unavailable, Vec::new());
            }
        };
        let strings = crate::i18n::strings(lang);
        let rows = match kind {
            Kind::Investment => attribution
                .holdings
                .into_iter()
                .map(|(id, minor)| {
                    let security = self
                        .book
                        .securities
                        .iter()
                        .find(|security| security.id == id);
                    ReviewFinanceRow::Holding {
                        id: security.map(|security| security.id.clone()),
                        name: security.map_or_else(
                            || strings.net_worth_other_investments().to_owned(),
                            |security| security.name.clone(),
                        ),
                        minor: minor.to_string(),
                    }
                })
                .collect(),
            Kind::Openings | Kind::Adjustments => {
                let (part, fallback) = if kind == Kind::Openings {
                    (attribution::Part::Openings, strings.opening_balance)
                } else {
                    (attribution::Part::Adjustments, strings.balance_adjustment)
                };
                let entries: BTreeMap<_, _> = self
                    .entries
                    .iter()
                    .map(|entry| (entry.id.as_str(), entry))
                    .collect();
                attribution
                    .corrections
                    .into_iter()
                    .filter(|correction| correction.part == part)
                    .map(|correction| {
                        let title = entries.get(correction.transaction.as_str()).map_or_else(
                            || fallback.to_owned(),
                            |entry| transaction_title(entry, fallback),
                        );
                        ReviewFinanceRow::Transaction {
                            spending_type: None,
                            new_merchant: false,
                            id: correction.transaction,
                            day: correction.day.to_string(),
                            title,
                            minor: correction.amount.to_string(),
                            currency: ReviewCurrency::Cny,
                        }
                    })
                    .collect()
            }
            _ => unreachable!("only attribution detail kinds remain"),
        };
        (Status::Complete, rows)
    }

    fn target_available(
        &self,
        selection: ReviewSelection,
        periods: &Periods,
        target: &ReviewFinanceTarget,
        lang: Lang,
    ) -> bool {
        use ReviewFinanceDetailKind as Kind;
        use ReviewFinanceTarget as Target;
        match target {
            Target::SpendingDay { day } => day.parse::<Day>().is_ok_and(|date| {
                let (from, to) = periods.current;
                (from..=to).contains(&date)
                    && finance_review::flow_in(
                        &self.entries,
                        date.0,
                        date.0,
                        currency(selection.currency),
                        FlowKind::Spending,
                    )
                    .records
                        > 0
            }),
            Target::Budget => {
                selection.period == ReviewPeriod::Month && selection.currency == ReviewCurrency::Cny
            }
            Target::Trend => matches!(
                self.attribution(periods.current),
                Ok(Some(Outcome::Complete(_)))
            ),
            Target::ExchangeRate {
                currency: requested,
            } => {
                matches!(self.attribution(periods.current),Ok(Some(Outcome::Missing(missing))) if missing.contains(&currency(*requested)))
            }
            Target::Holding { id } => {
                self.book
                    .securities
                    .iter()
                    .any(|security| security.id == *id)
                    && matches!(self.attribution(periods.current),Ok(Some(Outcome::Complete(attribution))) if attribution.holdings.iter().any(|(holding,_)|holding == id))
            }
            Target::Transaction {
                kind,
                id,
                day,
                currency,
            } => {
                if !matches!(
                    kind,
                    Kind::Openings
                        | Kind::Adjustments
                        | Kind::IncomeRecords
                        | Kind::SpendingRecords
                        | Kind::SelectedSpendingRecords
                ) {
                    return false;
                }
                let (status, rows) = self.detail_rows(selection, periods, *kind, None, lang);
                status == ReviewFinanceDetailStatus::Complete && rows.into_iter().any(|row| matches!(row,ReviewFinanceRow::Transaction{id:row_id,day:row_day,currency:row_currency,..} if row_id == *id && row_day == *day && row_currency == *currency))
            }
        }
    }
}

pub(super) fn finance_target(
    manifest: &Manifest,
    selection: ReviewSelection,
    target: &ReviewFinanceTarget,
) -> Result<(), String> {
    let spec = manifest
        .inputs
        .review
        .as_ref()
        .ok_or("review finance details are not declared")?;
    spec.check_selection(&selection)?;
    spec.check_finance_details()?;
    let strings = s();
    let periods = Periods::new(selection, clock::today(), strings.week_start());
    if !FinanceSnapshot::current().target_available(selection, &periods, target, strings.lang) {
        return Err("review finance target is no longer available".into());
    }
    Ok(())
}

impl HealthSnapshot {
    fn summary(&self, days: &[Day], previous_days: &[Day], today: Day) -> ReviewHealth {
        let (current, daily) = self.stats(days);
        let (previous, _) = self.stats(previous_days);
        ReviewHealth {
            current,
            previous,
            daily,
            garmin_connected: self.connected,
            goal_kcal: self.goal,
            garmin_covered: self.coverage.covers(days[0], days[days.len() - 1], today),
        }
    }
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
            .zip(&summaries)
            .map(|((&day, kcal), summary)| ReviewDay {
                three_meals: summary.coverage.three_meals(),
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
        let nutrition = |n: navi_health::nutrition::Nutrients| ReviewNutrition {
            kcal: n.kcal,
            protein_g: n.protein,
            carbs_g: n.carbs,
            fat_g: n.fat,
        };
        let stats = ReviewHealthStats {
            logged_days: count(intake.logged_days),
            three_meal_days: count(intake.three_meal_days),
            three_meal_average: intake.three_meal_average.map(nutrition),
            logged_average: intake.logged_average.map(nutrition),
            weight_days: count(daily.iter().filter(|day| day.weight_kg.is_some()).count()),
            weight_change_kg: {
                let start = self
                    .weights
                    .partition_point(|w| w.day < first.plus_days(-6));
                let end = self.weights.partition_point(|w| w.day <= last);
                health_review::weight_change(&self.weights[start..end], first, last)
            },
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
    fn review_summary_compares_the_same_elapsed_days_for_finance_and_health() {
        let manifest = Manifest::parse(r#"{"id":"review-test","name":"Review","version":"1.0.0","api":"4","slots":["extension-page"],"permissions":["read-review"],"inputs":{"review":{"max_back":12,"sections":["finance","health","notes"]}}}"#).unwrap();
        let cash = Account::parse("资产:现金").unwrap();
        let food = Account::parse("支出:餐饮").unwrap();
        let travel = Account::parse("支出:交通").unwrap();
        let entries = vec![
            journal::spend(entry("current", "2026-12-01"), &cash, &food, 12_345).unwrap(),
            journal::spend(entry("prior", "2026-11-02"), &cash, &travel, 1_000).unwrap(),
            journal::spend(entry("prior-late", "2026-11-15"), &cash, &food, 10_000).unwrap(),
        ];
        let snapshot = ReviewSnapshot {
            dining: None,
            today: day("2026-12-03"),
            week_start: WeekStart::Monday,
            lang: Lang::En,
            reading: None,
            finance_details: true,
            finance: Some(FinanceSnapshot {
                entries: Arc::new(entries),
                book: Arc::default(),
                rates: Arc::default(),
                budget: Some(300_000),
            }),
            health: Some(HealthSnapshot {
                meals: vec![
                    (
                        day("2026-11-02"),
                        DaySummary {
                            coverage: {
                                use navi_health::meal::{MealCoverage, MealSlot, Occurrence};
                                let mut coverage = MealCoverage::default();
                                for slot in [MealSlot::Breakfast, MealSlot::Lunch, MealSlot::Dinner]
                                {
                                    coverage.record(slot, Occurrence::Unknown);
                                }
                                coverage
                            },
                            total: Nutrients::new(350.0, 10.0, 30.0, 5.0),
                            meals: 3,
                        },
                    ),
                    (
                        day("2026-11-15"),
                        DaySummary {
                            coverage: Default::default(),
                            total: Nutrients::new(900.0, 50.0, 100.0, 20.0),
                            meals: 1,
                        },
                    ),
                    (
                        day("2026-12-02"),
                        DaySummary {
                            coverage: Default::default(),
                            total: Nutrients::new(500.0, 20.0, 50.0, 10.0),
                            meals: 1,
                        },
                    ),
                ],
                weights: Arc::new(vec![
                    Weight {
                        day: day("2026-11-15"),
                        kg: 72.0,
                        occurrence: Default::default(),
                        logged_at_ms: 1,
                    },
                    Weight {
                        day: day("2026-12-03"),
                        kg: 71.0,
                        occurrence: Default::default(),
                        logged_at_ms: 2,
                    },
                ]),
                garmin: vec![(
                    day("2026-11-15"),
                    WearableDay {
                        steps: Some(1234),
                        ..Default::default()
                    },
                )],
                connected: false,
                coverage: wearable::ReviewCoverage::default(),
                goal: Some(1800.0),
                body: None,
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
        assert_eq!(f.spending.change_label.as_deref(), Some("1134.5% more"));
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
        assert_eq!(h.previous.three_meal_average.unwrap().kcal, 350.0);
        assert!(h.current.three_meal_average.is_none());
        assert_eq!(h.current.logged_average.unwrap().kcal, 500.0);
        assert_eq!(h.previous.recovery.steps, None);
        assert_eq!(h.previous.weight_days, 0);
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
                expense_type: Default::default(),
                category_corrected: false,
                original_at: None,
                time_unknown: false,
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

    fn finance_fixture(
        entries: Vec<Transaction>,
        rates: Vec<FxRate>,
    ) -> (Manifest, ReviewSnapshot, ReviewSelection) {
        let manifest = Manifest::parse(r#"{"id":"finance-detail","name":"Finance detail","version":"1.0.0","api":"4","slots":["extension-page"],"permissions":["read-review"],"inputs":{"review":{"max_back":12,"sections":["finance"],"finance_details":true}}}"#).unwrap();
        let snapshot = ReviewSnapshot {
            dining: None,
            today: day("2026-12-03"),
            week_start: WeekStart::Monday,
            lang: Lang::En,
            reading: None,
            finance_details: true,
            finance: Some(FinanceSnapshot {
                entries: Arc::new(entries),
                book: Arc::default(),
                rates: Arc::new(rates),
                budget: None,
            }),
            health: None,
            events: None,
            notes: None,
        };
        let selection = ReviewSelection {
            period: ReviewPeriod::Month,
            back: 0,
            currency: ReviewCurrency::Cny,
        };
        (manifest, snapshot, selection)
    }

    #[test]
    fn review_finance_cache_identity_is_independent_of_health_and_rejects_changed_sources() {
        let (_, snapshot, selection) = finance_fixture(Vec::new(), Vec::new());
        let finance = snapshot.finance.unwrap();
        let periods = Periods::new(selection, snapshot.today, snapshot.week_start);
        let cache = FinanceSummaryCache::new(
            &finance,
            selection,
            periods.current,
            periods.previous,
            Lang::En,
            Arc::new(finance.summary(selection, periods.current, periods.previous, Lang::En)),
        );
        let matches = |source: &FinanceSnapshot, lang| {
            cache.matches(source, selection, periods.current, periods.previous, lang)
        };
        assert!(matches(&finance.clone(), Lang::En));
        assert!(!matches(&finance, Lang::Zh));
        let mut altered = finance.clone();
        altered.budget = Some(100);
        assert!(!matches(&altered, Lang::En));
        altered = finance.clone();
        altered.entries = Arc::new(Vec::new());
        assert!(!matches(&altered, Lang::En));
        altered = finance.clone();
        altered.rates = Arc::new(Vec::new());
        assert!(!matches(&altered, Lang::En));
        assert!(!cache.matches(
            &finance,
            selection,
            (periods.current.0, periods.current.1.plus_days(1)),
            periods.previous,
            Lang::En
        ));
    }

    #[test]
    fn daily_spending_keeps_offsetting_transactions_distinct_from_absence() {
        let cash = Account::parse("资产:Cash").unwrap();
        let meals = Account::parse("支出:Meals").unwrap();
        let spend = |id| journal::spend(entry(id, "2026-12-02"), &cash, &meals, 700).unwrap();
        let mut refund = spend("refund");
        for posting in &mut refund.postings {
            posting.amount = -posting.amount;
        }
        let (manifest, snapshot, selection) = finance_fixture(vec![spend("meal"), refund], vec![]);
        let mut summary = snapshot.summary(selection);
        summary.check(&manifest, "2026-12-03").unwrap();
        let finance = summary.finance.as_mut().unwrap();
        assert_eq!(finance.spending.current_records, 2);
        assert_eq!(
            finance
                .spending_daily
                .iter()
                .map(|d| d.minor.as_deref())
                .collect::<Vec<_>>(),
            [None, Some("0"), None]
        );
        // A net-zero day still has records. Check the current currency and
        // exact period again on navigation, not the chart's displayed amount.
        let available = |day: &str, currency| {
            let selected = ReviewSelection {
                currency,
                ..selection
            };
            snapshot.finance.as_ref().unwrap().target_available(
                selected,
                &Periods::new(selected, snapshot.today, snapshot.week_start),
                &ReviewFinanceTarget::SpendingDay { day: day.into() },
                Lang::En,
            )
        };
        assert!(available("2026-12-02", ReviewCurrency::Cny));
        assert!(!available("2026-12-01", ReviewCurrency::Cny));
        assert!(!available("2026-12-02", ReviewCurrency::Usd));
        finance.spending_daily[1].minor = None;
        assert!(summary.check(&manifest, "2026-12-03").is_err());
    }

    #[test]
    fn finance_detail_pages_include_zero_and_prior_only_categories_with_exact_wide_amounts() {
        let cash = Account::parse("资产:Cash").unwrap();
        let spend = |id: &str, date: &str, name: &str, amount: i64| {
            let category = Account::parse(&format!("支出:{name}")).unwrap();
            // Reflect refunds through the same debit/credit postings.
            let mut transaction =
                journal::spend(entry(id, date), &cash, &category, amount.abs()).unwrap();
            if amount < 0 {
                for posting in &mut transaction.postings {
                    posting.amount = -posting.amount;
                }
            }
            transaction
        };
        let mut entries = (1..=18)
            .map(|index| {
                spend(
                    &format!("spend-{index}"),
                    "2026-12-01",
                    &format!("Category {index}"),
                    index,
                )
            })
            .collect::<Vec<_>>();
        entries.extend([
            spend("zero-debit", "2026-12-01", "Zero", 7),
            spend("zero-refund", "2026-12-02", "Zero", -7),
            spend("prior", "2026-11-02", "Prior", 13),
            spend("earlier-small", "2026-11-02", "Category 6", 1),
            spend("prior-after-comparison", "2026-11-20", "Excluded", 100),
            spend("huge", "2026-12-01", "Wide", i64::MAX),
            spend("extra", "2026-12-02", "Wide", 1),
        ]);
        let (manifest, snapshot, selection) = finance_fixture(entries, Vec::new());
        let summary = snapshot.summary(selection);
        summary.check(&manifest, "2026-12-03").unwrap();
        let finance = summary.finance.unwrap();
        // One exact day per current day, adding up to the period total.
        let days: Vec<_> = finance
            .spending_daily
            .iter()
            .map(|d| d.day.as_str())
            .collect();
        assert_eq!(days.first(), Some(&summary.current.from.as_str()));
        assert_eq!(days.last(), Some(&summary.current.to.as_str()));
        let sum: i128 = finance
            .spending_daily
            .iter()
            .filter_map(|d| d.minor.as_deref())
            .map(|minor| minor.parse::<i128>().unwrap())
            .sum();
        assert_eq!(sum.to_string(), finance.spending.current_minor);
        let spending = finance.spending;
        assert_eq!(
            spending.current_minor,
            (i128::from(i64::MAX) + 1 + (1..=18).sum::<i128>()).to_string()
        );
        assert_eq!(spending.categories[0].name, "Wide");
        assert!(spending.categories[0].current_present);
        assert!(!spending.categories[0].previous_present);
        assert!(!spending.categories.iter().any(|c| c.name == "Category 6"));
        assert_eq!(
            spending.largest_increase.as_ref().unwrap().name,
            "Category 6"
        );
        assert_eq!(
            spending.categories[0].current_minor,
            (i128::from(i64::MAX) + 1).to_string()
        );
        let detail = |offset| {
            let detail = snapshot
                .finance_detail(
                    selection,
                    ReviewFinanceDetailKind::SpendingCategories,
                    None,
                    &PageRequest { offset, limit: 16 },
                )
                .unwrap();
            detail.check(&manifest, "2026-12-03").unwrap();
            detail
        };
        let first = detail(0);
        let second = detail(16);
        assert_eq!((first.page.total, second.page.total), (21, 21));
        assert_eq!((first.page.items.len(), second.page.items.len()), (16, 5));
        assert!(detail(32).page.items.is_empty());
        assert!(
            matches!(&first.page.items[0],ReviewFinanceRow::Category{account,current_minor,..}
            if account=="支出:Wide" && current_minor==&spending.categories[0].current_minor)
        );
        assert!(
            matches!(&second.page.items[3],ReviewFinanceRow::Category{account,current_minor,current_present,previous_present,..}
            if account=="支出:Zero" && current_minor=="0" && *current_present && !previous_present)
        );
        assert!(
            matches!(&second.page.items[4],ReviewFinanceRow::Category{account,previous_minor,current_present,previous_present,..}
            if account=="支出:Prior" && previous_minor=="13" && !current_present && *previous_present)
        );
        assert_eq!(first.previous, span(day("2026-11-01"), day("2026-11-03")));
    }

    #[test]
    fn finance_detail_native_income_and_attribution_targets_recheck_exact_rows() {
        use ReviewFinanceDetailKind as Kind;
        use ReviewFinanceDetailStatus as Status;
        use ReviewFinanceTarget as Target;
        use navi_finance::journal::Posting;
        let account = |kind, name, currency| Account::new_in(kind, name, currency).unwrap();
        let cash = account(AccountKind::Assets, "Cash", Currency::CNY);
        let usd_cash = account(AccountKind::Assets, "US cash", Currency::USD);
        let salary = account(AccountKind::Income, "Salary", Currency::CNY);
        let usd_salary = account(AccountKind::Income, "Consulting", Currency::USD);
        let posting = |account, amount| Posting { account, amount };
        let row = |id: &str, date: &str, source, postings| Transaction {
            expense_type: Default::default(),
            category_corrected: false,
            original_at: None,
            time_unknown: false,
            id: id.into(),
            at: day(date).0.at(12, 0, 0, 0),
            payee: String::new(),
            note: String::new(),
            source,
            postings,
        };
        let entries = vec![
            row(
                "split",
                "2026-12-02",
                Source::Manual,
                vec![
                    posting(cash.clone(), 180),
                    posting(salary.clone(), -200),
                    posting(salary.clone(), 20),
                    posting(usd_cash.clone(), 100),
                    posting(usd_salary.clone(), -100),
                ],
            ),
            row(
                "investment",
                "2026-12-03",
                Source::Investment {
                    trade_id: "unknown".into(),
                },
                vec![posting(cash.clone(), 40), posting(salary.clone(), -40)],
            ),
            row(
                "wide-income",
                "2026-12-01",
                Source::Manual,
                vec![
                    posting(cash.clone(), i64::MAX),
                    posting(salary.clone(), -i64::MAX),
                    posting(cash.clone(), 1),
                    posting(salary.clone(), -1),
                ],
            ),
        ];
        for entry in &entries {
            entry.validate().unwrap();
        }
        let (manifest, mut snapshot, selection) = finance_fixture(entries, Vec::new());
        let page = PageRequest {
            offset: 0,
            limit: 16,
        };
        let result = snapshot
            .finance_detail(selection, Kind::IncomeRecords, None, &page)
            .unwrap();
        result.check(&manifest, "2026-12-03").unwrap();
        assert_eq!(result.status, Status::Complete);
        assert_eq!(result.page.total, 3);
        assert!(
            matches!(&result.page.items[0],ReviewFinanceRow::Transaction{id,minor,currency:ReviewCurrency::Cny,..}
            if id=="split" && minor=="180")
        );
        assert!(
            matches!(&result.page.items[1],ReviewFinanceRow::Transaction{id,minor,currency:ReviewCurrency::Usd,..}
            if id=="split" && minor=="100")
        );
        assert!(
            matches!(&result.page.items[2],ReviewFinanceRow::Transaction{id,minor,..}
            if id=="wide-income" && minor==&(i128::from(i64::MAX)+1).to_string())
        );
        let finance = snapshot.finance.as_mut().unwrap();
        let periods = Periods::new(selection, snapshot.today, snapshot.week_start);
        let target = |kind, id: &str, date: &str, currency| Target::Transaction {
            kind,
            id: id.into(),
            day: date.into(),
            currency,
        };
        assert!(finance.target_available(
            selection,
            &periods,
            &target(
                Kind::IncomeRecords,
                "split",
                "2026-12-02",
                ReviewCurrency::Usd
            ),
            Lang::En
        ));
        assert!(!finance.target_available(
            selection,
            &periods,
            &target(
                Kind::IncomeRecords,
                "split",
                "2026-12-01",
                ReviewCurrency::Usd
            ),
            Lang::En
        ));
        assert!(!finance.target_available(
            selection,
            &periods,
            &target(
                Kind::IncomeRecords,
                "split",
                "2026-12-02",
                ReviewCurrency::Hkd
            ),
            Lang::En
        ));
        assert!(!finance.target_available(
            selection,
            &periods,
            &target(
                Kind::IncomeRecords,
                "investment",
                "2026-12-03",
                ReviewCurrency::Cny
            ),
            Lang::En
        ));

        // A new immutable snapshot of the current native rows invalidates an
        // old accepted identity after the owner removes the income transaction.
        Arc::make_mut(&mut finance.entries).retain(|entry| entry.id != "split");
        assert!(!finance.target_available(
            selection,
            &periods,
            &target(
                Kind::IncomeRecords,
                "split",
                "2026-12-02",
                ReviewCurrency::Usd
            ),
            Lang::En
        ));

        // With representable foreign income but no dated rate, attribution
        // exposes no partial rows and only the genuinely missing-rate target.
        finance.entries = Arc::new(vec![
            journal::receive(entry("foreign", "2026-12-01"), &usd_cash, &usd_salary, 300).unwrap(),
        ]);
        assert!(finance.target_available(
            selection,
            &periods,
            &Target::ExchangeRate {
                currency: ReviewCurrency::Usd
            },
            Lang::En
        ));
        assert!(!finance.target_available(
            selection,
            &periods,
            &Target::ExchangeRate {
                currency: ReviewCurrency::Hkd
            },
            Lang::En
        ));
        assert!(!finance.target_available(selection, &periods, &Target::Trend, Lang::En));
        assert_eq!(
            finance.detail_rows(selection, &periods, Kind::Investment, None, Lang::En),
            (Status::MissingRates, Vec::new())
        );
        finance.rates = Arc::new(vec![FxRate {
            currency: Currency::USD,
            day: day("2026-11-30").0,
            rate: 7_000_000,
            source: "manual".into(),
        }]);
        Arc::make_mut(&mut finance.entries)
            .push(journal::opening(entry("opening", "2026-12-02"), &usd_cash, 100).unwrap());
        let (status, rows) =
            finance.detail_rows(selection, &periods, Kind::Openings, None, Lang::En);
        assert_eq!(status, Status::Complete);
        assert!(
            matches!(&rows[0],ReviewFinanceRow::Transaction{id,minor,currency:ReviewCurrency::Cny,..} if id=="opening" && minor=="700")
        );
        assert!(finance.target_available(selection, &periods, &Target::Trend, Lang::En));
        assert!(!finance.target_available(
            selection,
            &periods,
            &Target::ExchangeRate {
                currency: ReviewCurrency::Usd
            },
            Lang::En
        ));
        assert!(finance.target_available(
            selection,
            &periods,
            &target(Kind::Openings, "opening", "2026-12-02", ReviewCurrency::Cny),
            Lang::En
        ));
        assert!(!finance.target_available(
            selection,
            &periods,
            &target(Kind::Openings, "opening", "2026-12-02", ReviewCurrency::Usd),
            Lang::En
        ));
    }

    #[test]
    fn finance_detail_native_expense_records_are_not_selected_currency_subset() {
        use ReviewFinanceDetailKind as Kind;
        use navi_finance::journal::Posting;
        let account = |kind, name, currency| Account::new_in(kind, name, currency).unwrap();
        let bank = account(AccountKind::Assets, "Cash", Currency::CNY);
        let food = account(AccountKind::Expenses, "Food", Currency::CNY);
        let foreign_bank = account(AccountKind::Assets, "US cash", Currency::USD);
        let travel = account(AccountKind::Expenses, "Travel", Currency::USD);
        let posting = |account, amount| Posting { account, amount };
        let row = |id: &str, date: &str, source, postings| Transaction {
            expense_type: Default::default(),
            category_corrected: false,
            original_at: None,
            time_unknown: false,
            id: id.into(),
            at: day(date).0.at(12, 0, 0, 0),
            payee: String::new(),
            note: String::new(),
            source,
            postings,
        };
        let food_key = food.as_str().to_owned();
        let travel_key = travel.as_str().to_owned();
        let entries = vec![
            row(
                "mixed",
                "2026-12-02",
                Source::Manual,
                vec![
                    posting(bank.clone(), -100),
                    posting(food.clone(), 100),
                    posting(foreign_bank.clone(), -300),
                    posting(travel.clone(), 300),
                ],
            ),
            row(
                "refund",
                "2026-12-01",
                Source::Manual,
                vec![
                    posting(foreign_bank.clone(), 20),
                    posting(travel.clone(), -20),
                ],
            ),
            row(
                "zero",
                "2026-12-03",
                Source::Manual,
                vec![posting(food.clone(), 10), posting(food.clone(), -10)],
            ),
            row(
                "investment",
                "2026-12-03",
                Source::Investment {
                    trade_id: "unknown".into(),
                },
                vec![posting(bank, -7), posting(food, 7)],
            ),
        ];
        for entry in &entries {
            entry.validate().unwrap();
        }
        let (manifest, snapshot, selection) = finance_fixture(entries, Vec::new());
        let detail = snapshot
            .finance_detail(
                selection,
                Kind::SpendingRecords,
                None,
                &PageRequest {
                    offset: 0,
                    limit: 16,
                },
            )
            .unwrap();
        detail.check(&manifest, "2026-12-03").unwrap();
        assert_eq!(detail.page.total, 3);
        assert!(
            matches!(&detail.page.items[0],ReviewFinanceRow::Transaction{id,minor,currency:ReviewCurrency::Cny,..} if id=="mixed" && minor=="100")
        );
        assert!(
            matches!(&detail.page.items[1],ReviewFinanceRow::Transaction{id,minor,currency:ReviewCurrency::Usd,..} if id=="mixed" && minor=="300")
        );
        assert!(
            matches!(&detail.page.items[2],ReviewFinanceRow::Transaction{id,minor,currency:ReviewCurrency::Usd,..} if id=="refund" && minor=="-20")
        );
        let filtered = snapshot
            .finance_detail(
                selection,
                Kind::SelectedSpendingRecords,
                Some(&food_key),
                &PageRequest {
                    offset: 0,
                    limit: 1,
                },
            )
            .unwrap();
        filtered.check(&manifest, "2026-12-03").unwrap();
        assert_eq!(filtered.page.total, 3);
        assert_eq!(filtered.page.items.len(), 1);
        assert_eq!(
            filtered.selected_spending.unwrap(),
            ReviewSelectedSpending {
                category: Some(food_key),
                name: Some("Food".into()),
                total_minor: "107".into(),
            },
        );
        assert!(
            matches!(&filtered.page.items[0],ReviewFinanceRow::Transaction{id,minor,currency:ReviewCurrency::Cny,..} if id=="investment" && minor=="7")
        );
        assert!(
            snapshot
                .finance_detail(
                    selection,
                    Kind::SelectedSpendingRecords,
                    Some(&travel_key),
                    &PageRequest {
                        offset: 0,
                        limit: 1
                    }
                )
                .is_err()
        );
        let usd = snapshot
            .finance_detail(
                ReviewSelection {
                    currency: ReviewCurrency::Usd,
                    ..selection
                },
                Kind::SelectedSpendingRecords,
                None,
                &PageRequest {
                    offset: 1,
                    limit: 1,
                },
            )
            .unwrap();
        usd.check(&manifest, "2026-12-03").unwrap();
        assert_eq!(usd.page.total, 2);
        assert_eq!(usd.selected_spending.unwrap().total_minor, "280");
        assert!(
            matches!(&usd.page.items[0],ReviewFinanceRow::Transaction{id,minor,currency:ReviewCurrency::Usd,..} if id=="refund" && minor=="-20")
        );
        let finance = snapshot.finance.as_ref().unwrap();
        let periods = Periods::new(selection, snapshot.today, snapshot.week_start);
        let target = ReviewFinanceTarget::Transaction {
            kind: Kind::SpendingRecords,
            id: "refund".into(),
            day: "2026-12-01".into(),
            currency: ReviewCurrency::Usd,
        };
        assert!(finance.target_available(selection, &periods, &target, Lang::En));
    }
}
