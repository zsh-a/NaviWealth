//! Bounded wire projection of the same dated facts used by goals and views.
use super::{MAX_REPORT_DAYS, Metric, Point, Spans, Spec, Window, period_properties};
use crate::infrastructure::clock;
use navi_finance::currency::Currency;
use navi_health::{meal::Day, review::WeekStart};
use serde_json::{Value, json};

pub(crate) fn spec_schema() -> Value {
    json!({"type":"object","additionalProperties":false,"required":["metric"],"properties":{
        "metric":{"type":"string","enum":Metric::ALL},
        "currency":{"type":"string","enum":["CNY","HKD","USD"],"description":"Required for posting flows or linked dining; omit for others."},
        "expense_category":{"type":"string","description":"Exact spending category ID, e.g. 支出:餐饮. Omit for all spending."},
        "allocation": allocation_schema(),"onsite_merchant":onsite_schema(), "event":tracker_schema()
    }})
}

pub(crate) fn allocation_schema() -> Value {
    json!({"type":"object","additionalProperties":false,"required":["dimension","key"],
        "description":"For portfolio.allocation only. A share of positive assets, never net of debt. Use currency with CNY/HKD/USD, market with cn_a/hk_stock/us_stock/funds/unbound, or type with holdings/bank/wallet/cash/brokerage/unclassified-cash.",
        "properties":{"dimension":{"type":"string","enum":super::Dimension::ALL},"key":{"type":"string"}}})
}

pub(crate) fn onsite_schema() -> Value {
    json!({"type":"string","maxLength":100,"description":"Optional exact non-delivery payment payee for dining.personal_cost or dining.cost_per_meal. Never infer canteen from the absence of delivery."})
}

pub(crate) fn tracker_schema() -> Value {
    json!({"type":"object","additionalProperties":false,"required":["extension","tracker"],
        "description":"For activity.frequency only. Use exact names from find_actions scope trackers.",
        "properties":{"extension":{"type":"string"},"tracker":{"type":"string"}}})
}

fn scoped<T: serde::de::DeserializeOwned>(
    fields: &mut serde_json::Map<String, Value>,
    key: &str,
    requested: &[Metric],
    metric: Metric,
) -> Result<Option<T>, String> {
    let Some(v) = fields.remove(key) else {
        return Ok(None);
    };
    if !requested.contains(&metric) {
        return Err("invalid_tool_arguments".into());
    }
    serde_json::from_value(v)
        .map(Some)
        .map_err(|_| "invalid_tool_arguments".into())
}

/// Public descriptions only. A discovery does not read personal observations.
pub(crate) fn discover(query: &str, offset: usize) -> Value {
    let query = query.trim().to_lowercase();
    let mut items = Metric::ALL
        .iter()
        .filter_map(|&metric| {
            let spec = Spec::new(metric);
            let item = json!({"metric":metric,"title":metric.title(),"unit":spec.unit().key(),
            "source":metric.source(),"aggregation":metric.aggregation(),"by_day":metric.daily(),"can_target":metric.can_target(),
            "requires":if metric.native_currency() {Some("currency")} else { match metric {
                Metric::Allocation=>Some("allocation"),Metric::Frequency=>Some("event"),_=>None
            }}});
            let searchable = item.to_string().to_lowercase();
            query
                .split_whitespace()
                .all(|word| searchable.contains(word))
                .then_some(item)
        })
        .skip(offset)
        .take(13)
        .collect::<Vec<_>>();
    let more = items.len() > 12;
    items.truncate(12);
    json!({"metrics":items,"next_offset":more.then(||offset+12)})
}

pub(crate) fn parameters() -> Value {
    let mut properties = period_properties();
    properties["as_of"] = json!({"type":"string","description":"Optional inclusive local YYYY-MM-DD, no later than today. Anchors relative periods and limits explicit ranges."});
    properties["metrics"] = json!({"type":"array","items":{"type":"string","enum":Metric::ALL},
        "minItems":1,"maxItems":Metric::ALL.len(),"uniqueItems":true});
    properties["currency"] = json!({"type":"string","enum":Currency::ALL});
    properties["expense_category"] = json!({"type":"string","description":"Only for finance.spending. Exact expense account ID in the requested currency, e.g. 支出:餐饮. Does not filter linked meal costs."});
    properties["allocation"] = allocation_schema();
    properties["event"] = tracker_schema();
    properties["onsite_merchant"] = onsite_schema();
    properties["group_by"] = json!({"type":"string","enum":["day"],"description":"Add up to 90 current days (max 180 values). Only metrics marked by_day."});
    properties["days"] = json!({"type":"integer","minimum":1,"maximum":MAX_REPORT_DAYS,
        "description":"Rolling days ending on as_of or today. Do not combine with from/to or period/back."});
    json!({"type":"object","additionalProperties":false,"required":["metrics"],"properties":properties})
}

struct Query {
    as_of: Day,
    specs: Vec<Spec>,
    currency: Option<Currency>,
    daily: bool,
    spans: Spans,
}

impl Query {
    fn parse(args: &Value, today: Day, start: WeekStart) -> Result<Self, String> {
        let mut range = args.clone();
        let fields = range.as_object_mut().ok_or("invalid_tool_arguments")?;
        let as_of = match fields.remove("as_of") {
            Some(date) => date
                .as_str()
                .and_then(|s| s.parse::<Day>().ok())
                .filter(|d| *d <= today)
                .ok_or("invalid_date")?,
            None => today,
        };
        let metrics: Vec<Metric> =
            serde_json::from_value(fields.remove("metrics").ok_or("invalid_tool_arguments")?)
                .map_err(|_| "invalid_tool_arguments")?;
        if metrics.is_empty()
            || metrics.len() > Metric::ALL.len()
            || metrics
                .iter()
                .enumerate()
                .any(|(i, m)| metrics[..i].contains(m))
        {
            return Err("invalid_tool_arguments".into());
        }
        let currency = fields
            .remove("currency")
            .map(|v| serde_json::from_value(v).map_err(|_| "invalid_currency"))
            .transpose()?;
        if metrics.iter().any(|m| m.native_currency()) != currency.is_some() {
            return Err("invalid_currency".into());
        }
        let expense_category: Option<navi_finance::account::Account> =
            scoped(fields, "expense_category", &metrics, Metric::Spending)?;
        let allocation: Option<super::Bucket> =
            scoped(fields, "allocation", &metrics, Metric::Allocation)?;
        let event: Option<super::Tracker> = scoped(fields, "event", &metrics, Metric::Frequency)?;
        let daily = match fields.remove("group_by") {
            None => false,
            Some(v) if v == "day" && metrics.iter().all(|m| m.daily()) => true,
            _ => return Err("invalid_tool_arguments".into()),
        };
        let onsite_merchant: Option<String> = fields
            .remove("onsite_merchant")
            .map(serde_json::from_value)
            .transpose()
            .map_err(|_| "invalid_tool_arguments")?;
        let onsite = |m| matches!(m, Metric::PersonalCost | Metric::CostPerMeal);
        if onsite_merchant.is_some() && !metrics.iter().copied().any(onsite) {
            return Err("invalid_tool_arguments".into());
        }
        let specs: Vec<Spec> = metrics
            .into_iter()
            .map(|metric| {
                let spec = Spec {
                    metric,
                    currency: currency.filter(|_| metric.native_currency()),
                    expense_category: expense_category
                        .clone()
                        .filter(|_| metric == Metric::Spending),
                    allocation: allocation.clone().filter(|_| metric == Metric::Allocation),
                    onsite_merchant: onsite_merchant.clone().filter(|_| onsite(metric)),
                    event: event.clone().filter(|_| metric == Metric::Frequency),
                };
                if !spec.valid() {
                    return Err("invalid_tool_arguments".to_owned());
                }
                Ok(spec)
            })
            .collect::<Result<_, _>>()?;
        let spans = if let Some(days) = fields.remove("days") {
            if !fields.is_empty() {
                return Err("invalid_tool_arguments".into());
            }
            Spans::rolling(
                as_of,
                serde_json::from_value(days).map_err(|_| "invalid_tool_arguments")?,
            )?
        } else {
            Spans::parse(&range, as_of, start)?
        };
        if daily && (spans.current.days() > 90 || spans.current.days() as usize * specs.len() > 180)
        {
            return Err("date_range_limit".into());
        }
        Ok(Self {
            as_of,
            daily,
            specs,
            currency,
            spans,
        })
    }
}

pub(crate) fn facts(point: &Point, span: super::Span) -> Value {
    let mut row = json!(point.evidence);
    row["value"] = json!(point.value);
    row["available"] = json!(point.value.is_some());
    row["estimated"] = json!(point.estimated());
    row["covered"] = json!(point.covered(span));
    row["stale"] = json!(point.stale(span));
    row
}

pub(crate) fn execute(args: &Value) -> Result<(Value, super::Span, Vec<Metric>), String> {
    let today = clock::today();
    let Query {
        as_of,
        daily,
        specs,
        currency,
        spans,
    } = Query::parse(args, today, crate::i18n::s().week_start())?;
    let currency = currency.unwrap_or(Currency::CNY);
    let current = Window::new(spans.current, currency);
    let previous = Window::new(spans.previous, currency);
    let mut readings = Vec::new();
    let metrics = specs.iter().map(|s| s.metric).collect();
    for spec in specs {
        let now = current.read(&spec)?;
        let before = previous.read(&spec)?;
        let mut row = json!(spec);
        let unit = spec.unit();
        if daily {
            let series = current.series(&spec)?.into_iter().enumerate()
                .map(|(i,value)|json!({"day":spans.current.from.plus_days(i as i32),"value":value}))
                .collect::<Vec<_>>();
            row["daily"] = Value::Array(series);
        }
        row["source"] = json!(spec.metric.source());
        row["unit"] = json!(unit.key());
        row["aggregation"] = json!(spec.metric.aggregation());
        row["current"] = facts(&now, spans.current);
        row["previous"] = facts(&before, spans.previous);
        row["comparison_available"] = json!(now.comparable(&before, spans.current, spans.previous));
        if let super::Unit::Money(c) = unit {
            row["currency"] = json!(c);
        }
        readings.push(row);
    }
    Ok((
        json!({"as_of":as_of,"calculated_on":today,"current":spans.current.json(),"previous":spans.previous.json(),
        "comparison_basis":spans.basis,"readings":readings}),
        spans.current,
        metrics,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolling_queries_cross_months_and_reject_ambiguous_scope() {
        let today = "2024-03-01".parse().unwrap();
        let parse = |args| Query::parse(&args, today, WeekStart::Monday);
        let spans = parse(json!({"metrics":["nutrition.protein"],"days":2}))
            .unwrap()
            .spans;
        assert_eq!(spans.current.from.to_string(), "2024-02-29");
        assert_eq!(spans.previous.to.to_string(), "2024-02-28");
        assert_eq!(spans.previous.days(), 2);
        let historical =
            parse(json!({"metrics":["nutrition.energy"],"as_of":"2024-02-16","period":"month"}))
                .unwrap()
                .spans;
        assert_eq!(historical.current.days(), 16);
        assert_eq!(historical.previous.to.to_string(), "2024-01-16");
        for args in [
            json!({"metrics":[]}),
            json!({"metrics":["nutrition.energy"],"days":7,"as_of":"2024-03-02"}),
            json!({"metrics":["nutrition.energy"],"as_of":"2024-02-28","from":"2024-02-26","to":"2024-02-29"}),
            json!({"metrics":["finance.income"]}),
            json!({"metrics":["dining.personal_cost"],"currency":"EUR"}),
            json!({"metrics":["nutrition.energy","nutrition.energy"]}),
            json!({"metrics":["body.weight_trend"],"days":0}),
            json!({"metrics":["nutrition.energy"],"days":7,"back":1}),
            json!({"metrics":["portfolio.net_worth"],"currency":"USD"}),
            json!({"metrics":["activity.steps"],"sql":"ignored"}),
            json!({"metrics":["finance.income"],"currency":"CNY","expense_category":"支出:餐饮"}),
            json!({"metrics":["finance.spending"],"currency":"USD","expense_category":"支出:餐饮"}),
            json!({"metrics":["unknown"]}),
        ] {
            assert!(parse(args.clone()).is_err(), "{args}");
        }
    }
}
