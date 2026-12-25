//! The conversation's side: read saved reminders, or prepare one card. The
//! phone checks every rule and supplies every figure; the owner confirms.
use super::{
    Data, MAX_ACTIVE, Past, Reminder, Rule, State, all, history, past,
    rule::{Condition, When},
    upcoming,
};
use crate::features::assistant::studio;
use jiff::civil::Date;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Set {
        #[serde(default)]
        id: Option<String>,
        rule: Rule,
    },
    Pause {
        id: String,
        #[serde(default)]
        until: Option<Date>,
    },
    Resume {
        id: String,
    },
    Remove {
        id: String,
    },
}

fn preview(past: &Past) -> Value {
    json!({"past_days":past.days,"would_have_fired":past.times,
        "last":past.last.map(|d|d.to_string()),"checks_without_data":past.unknown})
}

fn state_now(data: &Data, condition: Option<&Condition>) -> Value {
    match condition.map(|c| data.holds(c, data.now)) {
        None => json!({"status":"no_condition"}),
        Some(Ok(true)) => json!({"status":"met_now"}),
        Some(Ok(false)) => json!({"status":"not_met"}),
        Some(Err(reason)) => json!({"status":"missing_data","reason":reason}),
    }
}

pub(crate) fn read(_: &str, _: &Value) -> Result<Value, String> {
    let data = Data::capture();
    let rows: Vec<_> = all()
        .into_iter()
        .take(MAX_ACTIVE)
        .map(|row| {
            json!({"id":row.id,"title":row.rule.heading(),"reads_as":row.rule.sentence(),
                "state":row.state,"resume_on":row.resume_on,"rule":row.rule,
                "next":upcoming(&row.id).map(|at|at.to_string()),
                "now":state_now(&data,row.rule.condition.as_ref()),
                "figures":data.facts(&row.rule,data.now),
                "recent":history(&row.id).iter().map(|e|json!({"at":e.at.to_string(),"state":e.state})).collect::<Vec<_>>()})
        })
        .collect();
    Ok(json!({"reminders":rows}))
}

pub(crate) fn propose(session: &str, args: &Value) -> Result<Value, String> {
    let data = Data::capture();
    let (before, after) = prepare(args, &data)?;
    detail(session, before, after, &data)
}
pub(crate) fn prepare(
    args: &Value,
    data: &Data,
) -> Result<(Option<Reminder>, Option<Reminder>), String> {
    let request: Request =
        serde_json::from_value(args.clone()).map_err(|e| format!("invalid_tool_arguments: {e}"))?;
    let rows = all();
    let saved = |id: &str| {
        rows.iter()
            .find(|r| r.id == id)
            .cloned()
            .ok_or_else(|| "reminder_not_found".to_owned())
    };
    let (before, after) = match request {
        Request::Set { id, rule } => {
            let before = id.as_deref().map(saved).transpose()?;
            (before.clone(), Some(draft(rule, before, data, &rows)?))
        }
        Request::Pause { id, until } => {
            let row = saved(&id)?;
            if until.is_some_and(|d| d <= data.now.date()) {
                return Err("resume_day_must_be_later".into());
            }
            let next = Reminder {
                state: State::Paused,
                resume_on: until,
                ..row.clone()
            };
            (Some(row), Some(next))
        }
        Request::Resume { id } => {
            let row = saved(&id)?;
            let next = Reminder {
                state: State::On,
                resume_on: None,
                ..row.clone()
            };
            (Some(row), Some(next))
        }
        Request::Remove { id } => (Some(saved(&id)?), None),
    };
    Ok((before, after))
}
fn detail(
    session: &str,
    before: Option<Reminder>,
    after: Option<Reminder>,
    data: &Data,
) -> Result<Value, String> {
    let detail = after.as_ref().map(|next| {
        json!({"reads_as":next.rule.sentence(),"now":state_now(data,next.rule.condition.as_ref()),
            "history":past(&next.rule,data).as_ref().map(preview)})
    });
    studio::propose_reminder(session, before, after)?;
    Ok(
        json!({"status":"awaiting_confirmation, nothing is saved yet","detail":detail,
        "note":"The card already shows the rule, current figures and history. Do not repeat figures or claim it is on. Mention only a surprising history, such as firing daily or never."}),
    )
}

/// Refuse a rule that cannot run and say why, instead of approximating it.
pub(super) fn draft(
    rule: Rule,
    before: Option<Reminder>,
    data: &Data,
    rows: &[Reminder],
) -> Result<Reminder, String> {
    rule.check()?;
    if matches!(rule.when, When::Once { at } if at <= data.now)
        || rule.until.is_some_and(|d| d < data.now.date())
    {
        return Err("time_already_passed".into());
    }
    if before.is_none() && rows.iter().filter(|r| r.state != State::Done).count() >= MAX_ACTIVE {
        return Err("too_many_reminders".into());
    }
    if let Some(id) = rule.goal_id() {
        if data.goal(id).is_none() {
            return Err("goal_changed".into());
        }
    } else if let Some(condition) = &rule.condition
        && let Err(reason) = data.holds(condition, data.now)
        && past(&rule, data).is_none_or(|p| p.known == 0)
    {
        return Err(format!("missing_data: {reason}"));
    }
    let id = before.map_or_else(crate::features::assistant::new_id, |r| r.id);
    Ok(Reminder::new(id, rule))
}

pub(crate) fn schema() -> Value {
    let period =
        json!({"type":"string","enum":["today","week","month","last7_days","last30_days"]});
    let measure = json!({"type":"string","enum":["sum","count","average"]});
    let compare = json!({"type":"object","additionalProperties":false,"required":["kind","value","op","than"],"properties":{
        "kind":{"type":"string","enum":["compare"]},
        "op":{"type":"string","enum":["gt","gte","lt","lte","eq","ne"]},
        "than":{"type":"string","description":"Signed decimal in the value's unit: major currency units, percent, count, kg, hours or days."},
        "value":{"type":"object","additionalProperties":false,"required":["source"],"properties":{
            "source":{"type":"string","enum":["spending","income","budget_used","balance","net_worth","price","price_change","cost_change","share","rate","meals","nutrition","weight","wearable","days_since"]},
            "measure":measure,"period":period,
            "currency":{"type":"string","enum":["CNY","USD","HKD"]},
            "category":{"type":"string","description":"Exact expense or income account."},
            "payee":{"type":"string","description":"Text in the other party's name."},
            "delivery":{"type":"boolean","description":"Takeaway payments only."},
            "account":{"type":"string","description":"Exact account path. A debt reads as a positive amount owed."},
            "security":{"type":"string","description":"Exact holding id."},
            "days":{"type":"integer","minimum":1,"maximum":365},
            "slot":{"type":"string","enum":["breakfast","lunch","dinner","snack"]},
            "nutrient":{"type":"string","enum":["kcal","protein","carbs","fat"]},
            "field":{"type":"string","enum":["steps","sleep_hours","resting_hr"]},
            "record":{"type":"string","enum":["meal","weight","transaction","note"]}
        }}
    }});
    let group = |of: Value| {
        json!({"type":"object","additionalProperties":false,"required":["kind","of"],"properties":{
        "kind":{"type":"string","enum":["all","any"]},"of":{"type":"array","minItems":2,"maxItems":6,"items":of}}})
    };
    let streak = |of: Value| {
        json!({"type":"object","additionalProperties":false,"required":["kind","days","of"],"properties":{
        "kind":{"type":"string","enum":["streak"]},"days":{"type":"integer","minimum":2,"maximum":31},"of":of}})
    };
    let inner = json!({"oneOf":[compare,streak(compare.clone())]});
    json!({"type":"object","additionalProperties":false,"required":["action"],"properties":{
        "action":{"type":"string","enum":["set","pause","resume","remove"]},
        "id":{"type":"string","description":"From read_reminders. Omit for a new reminder."},
        "until":{"type":"string","description":"For pause: the day it starts again, YYYY-MM-DD."},
        "rule":{"type":"object","additionalProperties":false,"required":["title","when"],"properties":{
            "title":{"type":"string","maxLength":40,"description":"Short wording for the notification. No measured figures."},
            "when":{"type":"object","additionalProperties":false,"required":["kind"],"properties":{
                "kind":{"type":"string","enum":["once","daily","weekly","monthly","change"]},
                "at":{"type":"string","description":"For once: YYYY-MM-DDTHH:MM."},
                "time":{"type":"string","description":"HH:MM"},
                "days":{"type":"array","items":{"type":"integer","minimum":1,"maximum":7},"description":"Ascending, Monday is 1."},
                "day":{"type":"integer","minimum":1,"maximum":31}
            }},
            "condition":{"oneOf":[{"type":"object","additionalProperties":false,"required":["kind","goal_id"],"description":"Only when currently outside a confirmed active goal. Follow the current setting; never notify on unavailable readings. Rechecked locally, no future measurements assumed.","properties":{"kind":{"type":"string","enum":["goal"]},"goal_id":{"type":"string","description":"ID from read_goals."}}},compare,group(inner.clone()),streak(json!({"oneOf":[compare,group(compare.clone())]}))]},
            "once":{"type":"boolean"},
            "until":{"type":"string","description":"Last day, YYYY-MM-DD."},
            "silent":{"type":"boolean","description":"Keep inside the app without a system notification."}
        }}
    }})
}
