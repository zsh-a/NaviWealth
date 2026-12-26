//! Read-only Review calculations for the assistant. Totals use complete local
//! snapshots; only the explanatory category/holding lists are bounded.
use crate::features::metrics::{self, ComparedFlow, Span, Spans, shift};

use navi_finance::{
    attribution::{self, Outcome},
    currency::{self, Currency, FxRate},
    holdings::Book,
    journal::Transaction,
    review::FlowKind,
};
use navi_health::{
    meal::{Day, DaySummary},
    review,
    wearable::WearableDay,
    weight::records::{self as weight, Weight},
};
use serde_json::{Value, json};

use crate::{
    features::{
        finance::{
            ledger as finance,
            market::{PriceSource, PriceSources},
        },
        health::{meals, wearable, weights},
    },
    infrastructure::clock,
};

const DETAIL_LIMIT: usize = 20;
const OUTPUT_LIMIT: usize = 48_000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Summary {
    Finances,
    Health,
}
impl Summary {
    pub(super) fn parameters(self) -> Value {
        let mut properties = metrics::period_properties();
        if self == Self::Finances {
            properties["use_selection"] = json!({"type":"boolean","description":"Use true for the current message’s selected asset object, dates and currency. Do not supply date ranges."});
            properties["expense_change"] = json!({
                "type":"object","additionalProperties":false,"required":["day","name","delta"],
                "description":"Read-only what-if for a selected forecast only. First read use_selection=true. On explicit request only, adjust one listed fixed expense (not income or debt) for one occurrence. Keep use_selection=true.",
                "properties":{
                    "day":{"type":"string","description":"Exact listed occurrence date YYYY-MM-DD."},
                    "name":{"type":"string","maxLength":80,"description":"Exact listed expense name."},
                    "delta":{"type":"string","description":"Signed change to the expense in major currency. To reduce rent by 500 use -500.00. To increase by 100 use 100.00."}
                }
            });
        }
        if self == Self::Health {
            properties["dining_currency"] = json!({"type":"string","enum":["CNY","USD","HKD"],"description":"For meal costs, habits and deliveries. Only owner-linked shares by meal date. One native currency; no FX conversion."});
        }
        json!({"type":"object","additionalProperties":false,"properties":properties})
    }

    pub(crate) fn execute(self, session: Option<&str>, args: &Value) -> Result<Value, String> {
        if self == Self::Finances
            && let Some(id) = session
            && let Some(facts) = super::studio::selected_assets(id, args)?
        {
            return if facts.to_string().len() <= OUTPUT_LIMIT {
                Ok(facts)
            } else {
                Err("analysis_output_limit".into())
            };
        }
        let mut range = args.clone();
        let dining = if self == Self::Health {
            range
                .as_object_mut()
                .and_then(|o| o.remove("dining_currency"))
                .map(|v| {
                    v.as_str()
                        .and_then(Currency::parse)
                        .ok_or("invalid_tool_arguments")
                })
                .transpose()?
        } else {
            None
        };
        let spans = Spans::parse(&range, clock::today(), crate::i18n::s().week_start())?;
        let mut intake = None;
        let mut result = if self == Self::Finances {
            finances(
                &finance::transactions_snapshot(),
                &finance::holdings_snapshot(),
                &finance::rates_snapshot(),
                spans,
                Some(&PriceSources::current()),
            )?
        } else {
            let weights = weights::snapshot();
            let bounds = wearable::coverage_bounds();
            let observations = wearable::snapshot();
            let measured = |day| observations.get(&day).cloned();
            let (current, now) = health(spans.current, &weights, meals::summary, measured);
            let (previous, prior) = health(spans.previous, &weights, meals::summary, measured);
            intake = Some([now, prior]);
            json!({
                "source":"confirmed local meals, weights and imported Garmin observations; navi-health Review calculations",
                "current":current,
                "previous":previous,
                "comparison_basis":spans.basis,
                "garmin_coverage":{
                    "connected":wearable::connected(),
                    "earliest_day":bounds.map(|(d, _)| d),
                    "latest_day":bounds.map(|(_, d)| d),
                    "covered_spans":wearable::synced_spans(),
                    "current_range_covered":wearable::is_range_covered(spans.current.from, spans.current.to),
                    "previous_range_covered":wearable::is_range_covered(spans.previous.from, spans.previous.to)
                },
                "missing_data":"Unlogged days are unknown, not zero. three_meal_days have breakfast, lunch and dinner logged, not proof of complete intake. average_per_logged_day includes partial logs. Only compare average_per_three_meal_day when both periods have three meals logged every day. Garmin days outside covered_spans are unsynced, not proof of no measurement. Weight trends require at least three measurements in each trailing seven-day window."
            })
        };
        if let Some(currency) = dining {
            let snapshot = crate::features::dining::report::Snapshot::capture(
                spans.previous.from,
                spans.current.to,
            )
            .map_err(|_| "analysis_unavailable")?;
            let mut linked = snapshot.review(
                (spans.current.from, spans.current.to),
                (spans.previous.from, spans.previous.to),
                currency,
            );
            let omitted = linked.as_mut().map_or(0, |report| {
                let extra = report.days.len().saturating_sub(31);
                report.days.drain(..extra);
                extra
            });
            result["dining"] = json!({"currency":currency,"periods":linked,"earlier_days_omitted":omitted,
              "slots":["breakfast","lunch","dinner","snack"],
              "basis":"Owner-linked meals only. Gross purchase divided by diners, then linked meals, assigned to meal day. Delivery is owner-marked. Counts are meals not payments. Compare coverage first. Missing links are unknown, not free meals. Descriptive, not causal."});
        }
        if result.to_string().len() > OUTPUT_LIMIT {
            return Err("analysis_output_limit".into());
        }
        if let Some(id) = session.filter(|_| dining.is_none()) {
            super::studio::overview(id, spans, intake)?;
        }
        Ok(result)
    }
}

fn finances(
    entries: &[Transaction],
    book: &Book,
    rates: &[FxRate],
    spans: Spans,
    price_sources: Option<&PriceSources>,
) -> Result<Value, String> {
    let currencies: Vec<_> = Currency::ALL
        .into_iter()
        .map(|currency| {
            let compare = |kind| {
                flow(ComparedFlow::new(
                    entries,
                    currency,
                    spans.current,
                    spans.previous,
                    kind,
                ))
            };
            json!({
                "currency":currency.code(),
                "spending": compare(FlowKind::Spending),
                "income": compare(FlowKind::Income)
            })
        })
        .collect();
    Ok(json!({
        "source":"complete confirmed local journal; navi-finance Review and attribution calculations",
        "current":spans.current.json(),"previous":spans.previous.json(),"comparison_basis":spans.basis,
        "currencies":currencies,
        "net_worth":net_worth(entries, book, currency::Reporting::cny(rates), Span{from:shift(spans.current.from,-1)?,to:spans.current.to}, price_sources)?,
        "money_format":"exact integer minor units as strings; native currency totals are never added across currencies",
        "interpretation":"Totals describe recorded postings, not proof that all activity was recorded. Refunds reduce spending; income reversals reduce income. Category changes explain recorded differences, not their real-world cause. Income/spending account totals can include investment postings; net-worth attribution puts investment effects in its investment contribution."
    }))
}

fn flow(pair: ComparedFlow) -> Value {
    let mut categories = pair.categories();
    let category_count = categories.len();
    categories.sort_by(|a, b| {
        b.change()
            .abs()
            .cmp(&a.change().abs())
            .then(a.account.cmp(&b.account))
    });
    let categories: Vec<_> = categories.into_iter().take(DETAIL_LIMIT).map(|row| json!({
        "account":row.account, "current_minor_units":row.current.unwrap_or_default().to_string(),
        "previous_minor_units":row.previous.unwrap_or_default().to_string(),
        "current_present":row.current.is_some(), "previous_present":row.previous.is_some(),
        "change_minor_units":row.change().to_string()
    })).collect();
    json!({
        "current_minor_units":pair.current.total.to_string(),"current_records":pair.current.records,
        "previous_minor_units":pair.previous.total.to_string(),"previous_records":pair.previous.records,
        "change_minor_units":pair.change().map(|n| n.to_string()),
        "comparison_available":pair.change().is_some(),
        "categories":categories,"category_count":category_count,"omitted_categories":category_count.saturating_sub(DETAIL_LIMIT),
        "detail_order":"largest absolute recorded category change first; missing category postings mean recorded zero, not proof of no activity"
    })
}

pub(super) fn net_worth(
    entries: &[Transaction],
    book: &Book,
    report: currency::Reporting<'_>,
    span: Span,
    price_sources: Option<&PriceSources>,
) -> Result<Value, String> {
    let start = span.from;
    let rates = report.rates;
    if !entries.iter().any(|t| t.at.date() <= span.to.0) {
        return Ok(json!({"status":"no_records","start_close":start,"end_close":span.to}));
    }
    let outcome = attribution::attribute_in(book, entries, report, start.0, span.to.0)
        .map_err(|_| "analysis_unavailable")?;
    let mut result = match outcome {
        Outcome::Missing(missing) => {
            json!({"status":"missing_rates","missing_currencies":missing.iter().map(|c|c.code()).collect::<Vec<_>>()})
        }
        Outcome::Complete(a) => json!({
            "status":"complete","currency":report.unit,"start_minor_units":a.start.to_string(),"end_minor_units":a.end.to_string(),"change_minor_units":a.change().to_string(),
            "contributions_minor_units":{"income":a.income.to_string(),"spending":a.spending.to_string(),"investment":a.investment.to_string(),"openings":a.openings.to_string(),"adjustments":a.adjustments.to_string(),"exchange":a.exchange.to_string()},
            "investment_by_security":a.holdings.iter().take(DETAIL_LIMIT).map(|(id,amount)|json!({"security":id,"contribution_minor_units":amount.to_string()})).collect::<Vec<_>>(),
            "omitted_holdings":a.holdings.len().saturating_sub(DETAIL_LIMIT)
        }),
    };
    result["securities_performance"] = json!(navi_finance::performance::calculate_in(
        book, report, start.0, span.to.0
    ));
    result["performance_basis"] = json!(
        "Securities only, dated FX in reporting currency, buys at day start, distributions/sales at close. Rates in tenths of a percent. XIRR annualized when unambiguous. Comparisons are unadjusted price changes including FX. Null means no exposure or insufficient data."
    );
    result["start_close"] = json!(start);
    result["end_close"] = json!(span.to);
    result["valuation_basis"] = json!(
        "Local effective dated prices and rates at each close; holdings without a price use cost. These are recalculated values, not immutable historical snapshots. Contributions sum exactly; spending is normally negative."
    );
    result["rates"] = json!([start, span.to].into_iter().map(|day| json!({
        "as_of":day,"observations":Currency::ALL.into_iter().filter(|c|*c != Currency::CNY).map(|currency| {
            let rate = currency::rate_in(rates, currency, day.0);
            json!({"currency":currency.code(),"day":rate.as_ref().map(|r|r.day.to_string()),"cny_millionths":rate.as_ref().map(|r|r.rate.to_string()),"source":rate.as_ref().map(|r|r.source.as_str())})
        }).collect::<Vec<_>>()
    })).collect::<Vec<_>>());
    let mut prices = Vec::new();
    for day in [start, span.to] {
        let mut active = Vec::new();
        let mut fallback = 0;
        let mut count = 0usize;
        for security in &book.securities {
            let position = book
                .position(security, day.0)
                .map_err(|_| "analysis_unavailable")?;
            if position.quantity == 0 {
                continue;
            }
            count += 1;
            fallback += usize::from(position.value.is_none());
            if active.len() < DETAIL_LIMIT {
                active.push(json!({"security":security.id,"quote_day":position.quote.as_ref().map(|q|q.day.to_string()),"cost_fallback":position.value.is_none(),"source":price_source_json(position.quote.as_ref().and_then(|q|price_sources.and_then(|s|s.source(q))))}));
            }
        }
        prices.push(json!({"as_of":day,"active_holdings":count,"cost_fallback_count":fallback,"prices":active,"omitted_holdings":count.saturating_sub(DETAIL_LIMIT)}));
    }
    result["price_basis"] = json!(prices);
    Ok(result)
}

fn price_source_json(source: Option<PriceSource>) -> Value {
    match source {
        Some(PriceSource::Manual) => json!({"kind":"manual"}),
        Some(PriceSource::Close(provider)) => json!({"kind":"daily_close","provider":provider}),
        Some(PriceSource::Sampled {
            observed_at,
            previous_close,
        }) => {
            json!({"kind":"sampled","observed_at":observed_at.to_string(),"previous_close_only":previous_close})
        }
        None => json!({"kind":"unknown"}),
    }
}

fn health(
    span: Span,
    weights: &[Weight],
    summary: impl Fn(Day) -> DaySummary,
    garmin_on: impl Fn(Day) -> Option<WearableDay>,
) -> (Value, review::Intake) {
    let days: Vec<_> = (0..span.days())
        .map(|offset| span.from.plus_days(offset))
        .collect();
    let summaries: Vec<_> = days.iter().copied().map(summary).collect();
    let intake = review::intake(&summaries);
    let measured: Vec<_> = days.iter().copied().filter_map(garmin_on).collect();
    let recovery = review::recovery(&measured);
    let recorded_weights = weights.iter().filter(|w| span.contains(w.day)).count();
    let nutrition = |n: navi_health::nutrition::Nutrients| {
        json!({
            "kcal": n.kcal, "protein_g": n.protein, "carbs_g": n.carbs, "fat_g": n.fat
        })
    };
    let facts = json!({
        "range":span.json(),
        "nutrition":{
            "logged_days": intake.logged_days,
            "unknown_days": span.days() as usize-intake.logged_days,
            "meal_records": summaries.iter().map(|s|s.meals).sum::<usize>(),
            "three_meal_days": intake.three_meal_days,
            "partial_days": intake.logged_days-intake.three_meal_days,
            "average_per_three_meal_day": intake.three_meal_average.map(nutrition),
            "average_per_logged_day": intake.logged_average.map(nutrition)
        },
        "weight":{"recorded_days":recorded_weights,"start_trend_kg":weight::trend_weight(weights,span.from),"end_trend_kg":weight::trend_weight(weights,span.to),"trend_change_kg":review::weight_change(weights,span.from,span.to),"basis":"trailing seven-day means at each endpoint, including measurements before the requested range"},
        "garmin":{
            "measured_days":recovery.days,
            "average_sleep_seconds":recovery.sleep_seconds,
            "average_sleep_score":recovery.sleep_score,
            "average_resting_hr_bpm":recovery.resting_hr,
            "average_hrv_ms":recovery.hrv_ms,
            "average_body_battery_high":recovery.body_battery_high,
            "average_steps":recovery.steps,
            "average_stress_avg":recovery.stress_avg,
            "average_burned_kcal":recovery.burned_kcal,
            "burned_days":recovery.burned_days,
            "basis":"each metric averages only days with that metric"
        }
    });
    (facts, intake)
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_finance::{
        account::{Account, AccountKind},
        journal::{Posting, Source},
    };
    use navi_health::nutrition::Nutrients;
    use navi_health::review::WeekStart;

    fn day(value: &str) -> Day {
        value.parse().unwrap()
    }
    fn spans(args: Value, today: &str) -> Spans {
        Spans::parse(&args, day(today), WeekStart::Monday).unwrap()
    }
    fn entry(id: usize, date: &str, currency: Currency, amount: i64) -> Transaction {
        Transaction {
            expense_type: Default::default(),
            category_corrected: false,
            original_at: None,
            time_unknown: false,
            id: format!("e{id}"),
            at: format!("{date}T12:00:00").parse().unwrap(),
            payee: String::new(),
            note: String::new(),
            source: Source::Manual,
            postings: vec![
                Posting {
                    account: Account::new_in(AccountKind::Expenses, "Food", currency).unwrap(),
                    amount,
                },
                Posting {
                    account: Account::new_in(AccountKind::Assets, "Cash", currency).unwrap(),
                    amount: -amount,
                },
            ],
        }
    }

    #[test]
    fn calendar_comparisons_match_review_partial_and_completed_months_and_locale_weeks() {
        let current = spans(json!({}), "2026-11-15");
        assert_eq!(
            current.current,
            Span {
                from: day("2026-11-01"),
                to: day("2026-11-15")
            }
        );
        assert_eq!(
            current.previous,
            Span {
                from: day("2026-10-01"),
                to: day("2026-10-15")
            }
        );
        let completed = spans(json!({"period":"month","back":1}), "2024-03-10");
        assert_eq!(completed.current.days(), 29);
        assert_eq!(completed.previous.days(), 31);
        let sunday = Spans::parse(
            &json!({"period":"week"}),
            day("2026-11-10"),
            WeekStart::Sunday,
        )
        .unwrap();
        assert_eq!(
            sunday.current,
            Span {
                from: day("2026-11-08"),
                to: day("2026-11-10")
            }
        );
        assert_eq!(
            sunday.previous,
            Span {
                from: day("2026-11-01"),
                to: day("2026-11-03")
            }
        );
    }

    #[test]
    fn explicit_spans_are_bounded_and_never_silently_ignore_conflicting_arguments() {
        let valid = spans(json!({"from":"2024-01-01","to":"2024-12-31"}), "2026-11-27");
        assert_eq!(valid.current.days(), 366);
        assert_eq!(
            spans(json!({"from":"2023-01-01","to":"2025-01-01"}), "2026-11-27")
                .current
                .days(),
            732
        );
        assert_eq!(valid.previous.to, day("2023-12-31"));
        for args in [
            json!({"from":"2010-01-01","to":"2025-01-01"}),
            json!({"from":"2026-11-28","to":"2026-11-28"}),
            json!({"from":"2026-11-01"}),
            json!({"from":"2026-11-01","to":"2026-11-02","period":"month"}),
            json!({"from":"2026-11-01","to":"2026-11-02","back":0}),
            json!({"back":-1}),
            json!({"back":121}),
            json!({"back":0.5}),
            json!({"period":null}),
            json!({"offset":10}),
        ] {
            assert!(
                Spans::parse(&args, day("2026-11-27"), WeekStart::Monday).is_err(),
                "{args}"
            );
        }
    }

    #[test]
    fn finance_totals_include_more_than_fifty_rows_and_refunds_without_mixing_currencies() {
        let range = spans(json!({"period":"month"}), "2026-11-27");
        let mut entries: Vec<_> = (0..75)
            .map(|id| entry(id, "2026-11-15", Currency::CNY, 101))
            .collect();
        entries.push(entry(75, "2026-11-15", Currency::CNY, -100));
        entries.push(entry(76, "2026-10-27", Currency::CNY, 300));
        entries.push(entry(77, "2026-10-28", Currency::CNY, 9000)); // outside matched previous span
        entries.push(entry(78, "2026-11-15", Currency::USD, 500));
        entries.push(entry(79, "2026-11-28", Currency::CNY, 8000)); // future relative to the request
        let result = finances(&entries, &Book::default(), &[], range, None).unwrap();
        assert_eq!(
            result["currencies"][0]["spending"]["current_minor_units"],
            "7475"
        );
        assert_eq!(result["currencies"][0]["spending"]["current_records"], 76);
        assert_eq!(
            result["currencies"][0]["spending"]["previous_minor_units"],
            "300"
        );
        assert_eq!(
            result["currencies"][0]["spending"]["change_minor_units"],
            "7175"
        );
        assert_eq!(
            result["currencies"][2]["spending"]["current_minor_units"],
            "500"
        );
        assert_eq!(
            result["currencies"][2]["spending"]["change_minor_units"],
            Value::Null
        );
        assert_eq!(result["net_worth"]["status"], "missing_rates");
        assert_eq!(result["net_worth"]["missing_currencies"], json!(["USD"]));
        assert!(result["net_worth"].get("change_minor_units").is_none());
    }

    #[test]
    fn agent_flow_preserves_wide_sums_and_distinguishes_absence_from_zero() {
        let range = spans(json!({"from":"2026-11-02","to":"2026-11-02"}), "2026-11-02");
        let mut entries = vec![
            entry(0, "2026-11-02", Currency::CNY, i64::MAX),
            entry(1, "2026-11-02", Currency::CNY, 1),
        ];
        let read = |rows: &[Transaction]| {
            flow(ComparedFlow::new(
                rows,
                Currency::CNY,
                range.current,
                range.previous,
                FlowKind::Spending,
            ))
        };
        let result = read(&entries);
        assert_eq!(result["current_minor_units"], "9223372036854775808");
        assert_eq!(result["categories"][0]["previous_present"], false);
        assert!(result["change_minor_units"].is_null());
        entries.push(entry(2, "2026-11-01", Currency::CNY, 25));
        entries.push(entry(3, "2026-11-01", Currency::CNY, -25));
        let result = read(&entries);
        assert_eq!(result["categories"][0]["previous_present"], true);
        assert_eq!(result["change_minor_units"], "9223372036854775808");
    }

    #[test]
    fn net_worth_contributions_match_review_and_names_are_only_bounded_in_details() {
        let range = spans(json!({"from":"2026-11-01","to":"2026-11-02"}), "2026-11-27");
        let entries = vec![entry(0, "2026-11-01", Currency::CNY, 3500)];
        let result = finances(&entries, &Book::default(), &[], range, None).unwrap();
        assert_eq!(result["net_worth"]["status"], "complete");
        assert_eq!(result["net_worth"]["start_close"], "2026-10-31");
        assert_eq!(result["net_worth"]["change_minor_units"], "-3500");
        assert_eq!(
            result["net_worth"]["contributions_minor_units"]["spending"],
            "-3500"
        );
        let categories: Vec<_> = (0..30).map(|n| (format!("category{n}"), 100)).collect();
        use navi_finance::review::FlowTotals;
        let result = flow(ComparedFlow {
            current: FlowTotals {
                total: 3000,
                records: 30,
                categories,
            },
            previous: FlowTotals {
                total: 0,
                records: 0,
                categories: vec![],
            },
        });
        assert_eq!(result["current_minor_units"], "3000");
        assert_eq!(result["categories"].as_array().unwrap().len(), DETAIL_LIMIT);
        assert_eq!(result["omitted_categories"], 10);
    }

    #[test]
    fn health_averages_exclude_missing_days_and_weight_uses_pre_period_history() {
        let span = Span {
            from: day("2026-11-01"),
            to: day("2026-11-14"),
        };
        let first = day("2026-10-26");
        let weights: Vec<_> = (0..20)
            .map(|d| Weight {
                day: first.plus_days(d),
                kg: 80.0 - f64::from(d) * 0.1,
                occurrence: Default::default(),
                logged_at_ms: 0,
            })
            .collect();
        let (result, _) = health(
            span,
            &weights,
            |day| {
                if day == span.from {
                    DaySummary {
                        coverage: Default::default(),
                        meals: 2,
                        total: Nutrients::new(1800.0, 90.0, 200.0, 60.0),
                    }
                } else {
                    DaySummary::default()
                }
            },
            |day| {
                (day == span.to).then(|| WearableDay {
                    steps: Some(5000),
                    body_battery_high: Some(88),
                    stress_avg: Some(24),
                    burned_kcal: Some(2150),
                    ..Default::default()
                })
            },
        );
        assert_eq!(result["nutrition"]["logged_days"], 1);
        assert_eq!(result["nutrition"]["unknown_days"], 13);
        assert_eq!(
            result["nutrition"]["average_per_logged_day"]["kcal"],
            1800.0
        );
        assert_eq!(result["weight"]["trend_change_kg"], -1.3);
        assert_eq!(result["garmin"]["average_steps"], 5000.0);
        assert_eq!(result["garmin"]["average_body_battery_high"], 88.0);
        assert_eq!(result["garmin"]["average_stress_avg"], 24.0);
        assert_eq!(result["garmin"]["average_burned_kcal"], 2150.0);
        assert_eq!(result["garmin"]["burned_days"], 1);
        assert_eq!(result["garmin"]["average_resting_hr_bpm"], Value::Null);
        let (empty, _) = health(span, &[], |_| DaySummary::default(), |_| None);
        assert_eq!(empty["nutrition"]["average_per_logged_day"], Value::Null);
        assert_eq!(empty["weight"]["trend_change_kg"], Value::Null);
    }
}
