//! Declarative extension records, without a script or a new grant.
use super::*;
use crate::extension_host::storage::events;
use navi_extensions::{EventValue, StoredEvent, ValueSpec};
use serde_json::json;

pub(crate) fn discover(query: &str, offset: usize) -> Value {
    let query = query.to_lowercase();
    let mut items = events::writable_kinds();
    items.sort_by(|a, b| (&a.extension_id, &a.kind.id).cmp(&(&b.extension_id, &b.kind.id)));
    let mut rows=items.into_iter().filter_map(|mounted|{
        let kind=mounted.kind;
        let item=json!({"name":"tracker.log","mode":"review","extension":mounted.extension_id,"extension_name":mounted.extension_name,
            "tracker":kind.id,"label":kind.name,"value":kind.value});
        let text=item.to_string().to_lowercase();
        query.split_whitespace().all(|term|text.contains(term)).then_some(item)
    }).skip(offset).take(21).collect::<Vec<_>>();
    let more = rows.len() > 20;
    rows.truncate(20);
    json!({"trackers":rows,"next_offset":more.then(||offset+20)})
}

fn value(spec: &ValueSpec, amount: Option<&str>) -> Result<EventValue, String> {
    let invalid = "invalid_tracker_value";
    let value = match (spec, amount) {
        (ValueSpec::Occurrence, None) => EventValue::Occurrence,
        (ValueSpec::Quantity { .. }, Some(n)) => {
            EventValue::Quantity(n.parse().map_err(|_| invalid)?)
        }
        (ValueSpec::Duration { .. }, Some(n)) => {
            EventValue::Duration(n.parse().map_err(|_| invalid)?)
        }
        (ValueSpec::Scale, Some(n)) => EventValue::Scale(n.parse().map_err(|_| invalid)?),
        _ => return Err(invalid.into()),
    };
    if !spec.accepts(value) {
        return Err(invalid.into());
    }
    Ok(value)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Log {
    extension: String,
    tracker: String,
    day: Option<Day>,
    time: Option<String>,
    pub amount: Option<String>,
}

impl Log {
    pub fn prepare(&self) -> Result<StoredEvent, String> {
        let kind =
            events::writable_kind(&self.extension, &self.tracker).ok_or("tracker_unavailable")?;
        let at = match (self.day, &self.time) {
            (None, None) => clock::now_ms(),
            (Some(day), Some(time)) => events::when_ms(day, time).ok_or("invalid_time")?,
            _ => return Err("provide_day_and_time".into()),
        };
        events::new_event(&kind, value(&kind.kind.value, self.amount.as_deref())?, at)
    }

    pub fn reviewed(&self, original: &StoredEvent) -> Result<StoredEvent, String> {
        if original.extension_id != self.extension
            || original.kind.id != self.tracker
            || original.day.parse::<Day>().is_err()
        {
            return Err("invalid_tracker".into());
        }
        let mut event = original.clone();
        event.value = value(&event.kind.value, self.amount.as_deref())?;
        event.check()?;
        Ok(event)
    }
}

pub fn label(event: &StoredEvent, receipt: bool) -> String {
    let mut title = format!(
        "{} · {} · {} {}",
        event.extension_name,
        event.kind.name,
        event.day,
        clock::time_label(event.at_ms)
    );
    let unit = match &event.kind.value {
        ValueSpec::Occurrence => return title,
        ValueSpec::Quantity { unit, .. } => unit.clone(),
        ValueSpec::Duration { .. } => copy("min", "分钟"),
        ValueSpec::Scale => "/5".into(),
    };
    if receipt {
        let n = match event.value {
            EventValue::Quantity(n) | EventValue::Duration(n) => n,
            EventValue::Scale(n) => u32::from(n),
            EventValue::Occurrence => return title,
        };
        title.push_str(&format!(" · {n} {unit}"));
    } else {
        title.push_str(&format!(" · {unit}"));
    }
    title
}
