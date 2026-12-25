//! Read-only projection and the narrow wire format for proposed goal changes.
//! Never deserialize model input into a host snapshot, revision or receipt.
use super::{Change, Cycle, Goal, Kind, Plan, State, all, prepare};
use crate::{
    features::metrics::{Spec, Windows, query},
    infrastructure::clock,
};
use navi_health::meal::Day;
use serde::Deserialize;
use serde_json::{Value, json};

pub(crate) fn schema() -> Value {
    json!({"type":"object","additionalProperties":false,"required":["goals"],
    "properties":{"goals":{"type":"array","minItems":1,"maxItems":6,"items":{"oneOf":[
        {"type":"object","additionalProperties":false,"required":["reading","kind","cycle","target"],
         "properties":{
            "id":{"type":"string","description":"Existing goal ID for full replacement, preserving its reading."},
            "title":{"type":"string","maxLength":60},
            "reading":query::spec_schema(),
            "kind":{"type":"string","enum":["reach","limit","minimum","range","frequency"]},
            "cycle":{"type":"string","enum":["once","day","week","month"]},
            "target":{"type":"string","description":"Major currency units, grams, kg or percent as decimal. Whole numbers for kcal, steps, sleep seconds and event counts. Lower bound for range."},
            "upper":{"type":"string","description":"Upper bound for range, in the same unit."},
            "initial":{"type":"string","description":"Optional owner-stated starting value for a one-time weight, body fat, net worth or allocation goal, not a new observation. Omit to use the latest measurement."},
            "start":{"type":"string","description":"Optional inclusive YYYY-MM-DD; defaults to the current cycle or today for reach."},
            "deadline":{"type":"string","description":"Optional inclusive YYYY-MM-DD."}
        }},
        {"type":"object","additionalProperties":false,"required":["id","state"],
            "properties":{"id":{"type":"string"},"state":{"type":"string","enum":["active","paused","archived","completed"]}}}
    ]}}}})
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Input {
    Edit {
        id: Option<String>,
        #[serde(default)]
        title: String,
        reading: Box<Spec>,
        kind: Kind,
        cycle: Cycle,
        target: String,
        upper: Option<String>,
        initial: Option<String>,
        start: Option<Day>,
        deadline: Option<Day>,
    },
    State {
        id: String,
        state: State,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    goals: Vec<Input>,
}

pub(crate) fn proposal(args: &Value) -> Result<Vec<Change>, String> {
    let request: Request = serde_json::from_value(args.clone()).map_err(|_| "invalid_goal")?;
    if !(1..=6).contains(&request.goals.len()) {
        return Err("invalid_goal".into());
    }
    let goals = all()?;
    let today = clock::today();
    let find = |id: &str| {
        goals
            .iter()
            .find(|g| g.id == id)
            .cloned()
            .ok_or("goal_changed")
    };
    let mut changes = Vec::<Change>::new();
    for input in request.goals {
        let (before, plan) = match input {
            Input::State { id, state } => {
                let old = find(&id)?;
                let mut next = old.plan.clone();
                next.state = state;
                (Some(old), next)
            }
            Input::Edit {
                id,
                title,
                reading,
                kind,
                cycle,
                target,
                upper,
                initial,
                start,
                deadline,
            } => {
                if !reading.valid() {
                    return Err("invalid_goal".into());
                }
                let old = id.as_deref().map(find).transpose()?;
                let unit = reading.unit();
                let value = unit.parse(&target).ok_or("invalid_goal")?;
                let upper = upper
                    .as_deref()
                    .map(|s| unit.parse(s).ok_or("invalid_goal"))
                    .transpose()?;
                let start = start.or_else(|| (kind == Kind::Reach).then_some(today));
                let baseline = match initial {
                    Some(v) => Some(unit.parse(&v).ok_or("invalid_goal")?),
                    None => old
                        .as_ref()
                        .filter(|g| g.plan.kind == kind)
                        .and_then(|g| g.plan.baseline),
                };
                let plan = Plan {
                    title: title.trim().into(),
                    spec: *reading,
                    kind,
                    cycle,
                    value,
                    upper,
                    start,
                    deadline,
                    baseline,
                    state: State::Active,
                };
                if plan.native().is_none()
                    && old.is_none()
                    && goals.iter().any(|g| g.plan.overlaps(&plan))
                {
                    return Err("use_existing_goal_id".into());
                }
                (old, plan)
            }
        };
        if plan.state == State::Active && plan.deadline.is_some_and(|d| d < today) {
            return Err("goal_expired".into());
        }
        let change = prepare(plan, before)?;
        if changes
            .iter()
            .any(|c| c.after.id == change.after.id || c.after.plan.overlaps(&change.after.plan))
        {
            return Err("duplicate_goal".into());
        }
        changes.push(change);
    }
    Ok(changes)
}

pub(crate) fn describe(g: &Goal, day: Day, windows: &mut Windows) -> Value {
    let p = &g.plan;
    let unit = p.spec.unit();
    let progress = g.progress_in(day, windows);
    json!({
        "id":g.id, "revision":g.revision, "title":p.label(), "state":p.state, "active":p.active(day),
        "reading":p.spec, "cycle":p.cycle, "kind":p.kind, "start":p.start, "deadline":p.deadline,
        "target":unit.input(p.value), "upper":p.upper.map(|n|unit.input(n)),
        "initial":p.baseline.map(|v|unit.input(v)), "target_unit":unit.suffix(),
        "progress":progress.map(|r|json!({
            "from":r.span.from, "to":r.span.to, "observation":query::facts(&r.point,r.span),
            "unit":unit.key(), "meets_threshold":r.met
        })),
        "source_setting":p.native().map(|n|n.label())
    })
}

pub(crate) fn read(args: &Value) -> Result<(Value, Vec<Goal>), String> {
    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields, default)]
    struct Filter {
        id: Option<String>,
        include_inactive: bool,
        offset: usize,
    }
    let filter: Filter =
        serde_json::from_value(args.clone()).map_err(|_| "invalid_tool_arguments")?;
    let day = clock::today();
    let mut rows: Vec<_> = all()?
        .into_iter()
        .filter(|g| g.plan.spec.available())
        .filter(|g| match &filter.id {
            Some(id) => g.id == *id,
            None => filter.include_inactive || g.plan.active(day),
        })
        .skip(filter.offset)
        .take(13)
        .collect();
    let more = rows.len() > 12;
    rows.truncate(12);
    let mut windows = Windows::default();
    let goals = rows
        .iter()
        .map(|g| describe(g, day, &mut windows))
        .collect::<Vec<_>>();
    Ok((
        json!({"day":day,"goals":goals,
        "next_offset":more.then(||filter.offset+12),
        "basis":"Progress uses confirmed records. Null is unknown. A partial period is not a final result. Targets use display units; observation units are explicit."}),
        rows,
    ))
}
