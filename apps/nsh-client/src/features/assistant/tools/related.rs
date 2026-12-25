//! Bounded same-day evidence for a task. Nothing here authorizes a write.
use super::assistant::model::{ContextSource, RecordKind as Kind};
use super::{Day, Value, clock, entries, finance, json, meals, weights};
use crate::features::dining;
use navi_finance::{currency::Currency, money};
use serde::Deserialize;

const LIMIT: usize = 6;

pub(super) fn schema() -> Value {
    json!({
        "type":"object","additionalProperties":false,"required":["kind"],
        "description":"Same-day leads for a task. For meal photos or receipts supply visible merchant and total paid with currency if known. For trades use the security id, ticker or name and optional currency. For activity compare recorded intake, expenditure and weight. Defaults to the selected record day or today. Omit unknown clues.",
        "properties":{
            "kind":{"type":"string","enum":["meal","receipt","trade","activity"]},
            "day":{"type":"string","description":"YYYY-MM-DD"},
            "time":{"type":"string","description":"Known local HH:MM for a meal or receipt. Ranks nearby payments first. Never guess from slot."},
            "merchant":{"type":"string","maxLength":100},
            "amount":{"type":"string","description":"Full purchase in major units, not the weighed portion"},
            "currency":{"type":"string","enum":["CNY","HKD","USD"]},
            "security":{"type":"string","maxLength":100}
        }
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    kind: Kind,
    #[serde(default = "clock::today")]
    day: Day,
    time: Option<String>,
    merchant: Option<String>,
    amount: Option<String>,
    currency: Option<Currency>,
    security: Option<String>,
}

fn clue(value: Option<String>) -> Result<Option<String>, String> {
    value
        .map(|v| {
            let v = v.trim();
            if v.is_empty() || v.chars().count() > 100 {
                return Err("invalid_tool_arguments".into());
            }
            Ok(v.to_owned())
        })
        .transpose()
}

pub(in crate::features::assistant) fn lookup(
    request: Value,
) -> Result<(Value, ContextSource, String), String> {
    let Request {
        kind,
        day,
        time,
        merchant,
        amount,
        currency,
        security,
    } = serde_json::from_value(request).map_err(|_| "invalid_tool_arguments")?;
    let merchant = clue(merchant)?.map(|m| m.to_lowercase());
    let security = clue(security)?;
    let payment_filter = merchant.is_some() || amount.is_some() || time.is_some();
    let mut topic = format!(
        "{kind:?} {} {}",
        kind.label(),
        merchant
            .as_ref()
            .or(security.as_ref())
            .map_or("", String::as_str)
    );
    if matches!(kind, Kind::Meal) {
        topic.push_str(" 餐食 份量 称重 单价 meal portion pricing");
    }
    let records: Result<Value, String> = match kind {
        Kind::Meal | Kind::Receipt if security.is_none() => {
            let at = time
                .map(|t| {
                    crate::features::capture::model::parse_time(&t).ok_or("invalid_tool_arguments")
                })
                .transpose()?;
            let paid = amount
                .map(|s| {
                    money::parse(&s, false)
                        .filter(|v| *v > 0 && currency.is_some())
                        .ok_or("invalid_payment")
                })
                .transpose()?;
            let bills = dining::bills_in_window(day, day)?;
            let journal = finance::transactions_snapshot();
            let mut rows = Vec::new();
            let mut total = 0;
            let candidates = if matches!(kind, Kind::Meal) {
                dining::payment_candidates(&journal, day, at)
            } else {
                let mut receipts: Vec<_> = dining::purchases(&journal, day).rev().collect();
                if at.is_some() {
                    receipts.sort_by_key(|t| {
                        dining::minutes_from((!t.time_unknown).then(|| t.at.time()), at)
                    });
                }
                receipts
            };
            for t in candidates {
                let Some((unit, amount)) = t.purchase() else {
                    continue;
                };
                if currency.is_some_and(|c| c != unit)
                    || paid.is_some_and(|n| n != amount)
                    || merchant
                        .as_ref()
                        .is_some_and(|m| !t.payee.to_lowercase().contains(m))
                {
                    continue;
                }
                let linked = bills.contains_key(&t.id);
                if linked && matches!(kind, Kind::Meal) {
                    continue;
                }
                total += 1;
                if rows.len() < LIMIT {
                    rows.push(
                        json!({"id":t.id,"merchant":t.payee,"amount":money::format(amount),
                        "currency":unit,"time":(!t.time_unknown).then(||t.at.time().to_string()),
                        "can_link":!linked}),
                    );
                }
            }
            if matches!(kind, Kind::Receipt) {
                return Ok((
                    json!({"day":day,"purchases":rows,"total":total,
                    "basis":"Check merchant and amount, not timing alone. Read more if truncated."}),
                    ContextSource::Records(kind, day),
                    topic,
                ));
            }
            let mut saved = meals::on(day);
            if let Some(at) = at {
                saved.sort_by_key(|meal| dining::minutes_from(Some(at), dining::meal_time(meal)));
            }
            let meal_count = saved.len();
            let links: std::collections::HashMap<_, _> = bills
                .values()
                .flat_map(|b| b.meals.iter().map(move |id| (id, &b.payment)))
                .collect();
            let recorded: Vec<_> = saved.iter().take(LIMIT).map(|meal| json!({
                "id":meal.id, "title":crate::features::health::meal_labels::meal_title(meal),
                "slot":meal.slot, "time":dining::meal_time(meal).map(|t|t.to_string()),
                "payment_id":links.get(&meal.id)
            })).collect();
            Ok(json!({"day":day,"purchases":rows,"total":total,
                "recorded_meals":recorded,"meal_count":meal_count,
                "basis":"Check both records before drafting. Nearby times rank first when supplied, not proof. Reuse a matching purchase; never duplicate an existing meal. Ask only about competing plausible matches. Read more if truncated."}))
        }
        Kind::Trade if !payment_filter => {
            let mut trades = entries("trades", day, day)?;
            if let Some(unit) = currency {
                trades.retain(|t| t["currency"] == unit.code());
            }
            if let Some(reference) = security {
                let ids: Vec<_> = Currency::ALL
                    .into_iter()
                    .filter(|unit| currency.is_none_or(|c| c == *unit))
                    .filter_map(|unit| {
                        crate::features::capture::workflow::saved_security_id(&reference, unit)
                    })
                    .collect();
                trades.retain(|t| {
                    ids.iter().any(|id| t["security"] == *id)
                        || t["name"]
                            .as_str()
                            .is_some_and(|name| name.eq_ignore_ascii_case(&reference))
                });
            }
            let total = trades.len();
            trades.truncate(LIMIT);
            Ok(
                json!({"day":day,"trades":trades,"total":total,"basis":"Compare side, quantity, price and fees before adding a trade. Check read_records for more."}),
            )
        }
        Kind::Activity if !payment_filter && security.is_none() && currency.is_none() => {
            let intake = meals::summary(day);
            let activity = entries("garmin", day, day)?.pop();
            Ok(json!({"day":day,"recorded_meals":intake.meals,
                "recorded_kcal":(intake.meals>0).then_some(intake.total.kcal),
                "weight_kg":weights::on(day).map(|w|w.kg),
                "active_kcal":activity.as_ref().map(|g|&g["active_burned_kcal"]),
                "total_burned_kcal":activity.as_ref().map(|g|&g["total_burned_kcal"]),
                "steps":activity.as_ref().map(|g|&g["steps"]),
                "basis":"Logged intake may be incomplete. Missing values are unknown, not zero. Same day is not causation."}))
        }
        _ => return Err("invalid_tool_arguments".into()),
    };
    Ok((records?, ContextSource::Records(kind, day), topic))
}
