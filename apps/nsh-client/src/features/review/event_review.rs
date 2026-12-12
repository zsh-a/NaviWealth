//! Durable, checked results of explicit event-review requests. The model
//! supplies prose and fact references; the app owns every displayed figure.

use serde::{Deserialize, Serialize};

use crate::features::{
    extensions::extension_proposal::ExtensionReceipt,
    review::{
        reading as review_reading,
        reading::{Reading, Segment},
    },
};
use navi_health::meal::Day;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventReviewFact {
    pub id: String,
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventReviewSnapshot {
    pub source: ExtensionReceipt,
    pub event_id: String,
    pub event_name: String,
    pub day: Day,
    pub time: String,
    pub facts: Vec<EventReviewFact>,
}

impl EventReviewSnapshot {
    pub fn check(&self) -> bool {
        let bounded = |text: &str, max| {
            !text.trim().is_empty()
                && text.chars().count() <= max
                && !text.chars().any(char::is_control)
        };
        self.source.check()
            && self.event_id.len() == 32
            && self
                .event_id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && bounded(&self.event_name, 40)
            && bounded(&self.time, 24)
            && !self.facts.is_empty()
            && self.facts.len() <= 12
            && self.facts.iter().enumerate().all(|(i, f)| {
                bounded(&f.id, 64)
                    && f.id
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                    && bounded(&f.label, 160)
                    && bounded(&f.value, 160)
                    && !self.facts[..i].iter().any(|old| old.id == f.id)
            })
            && self.facts.iter().any(|f| f.id == "event")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventReviewReceipt {
    pub snapshot: EventReviewSnapshot,
    pub model: String,
    /// Original bounded JSON reply, checked again on restore and display.
    pub response: String,
}

impl EventReviewReceipt {
    pub fn reading(&self) -> Option<Reading> {
        if !self.snapshot.check()
            || self.model.trim().is_empty()
            || self.model.chars().count() > 200
            || self.model.chars().any(char::is_control)
            || self.response.len() > 32_768
        {
            return None;
        }
        let ids: Vec<&str> = self.snapshot.facts.iter().map(|f| f.id.as_str()).collect();
        let reading = review_reading::parse(&self.response, &ids).ok()?;
        // A reading must actually cite the selected event, not only give general advice.
        reading
            .cited()
            .iter()
            .any(|id| id == "event")
            .then_some(reading)
    }

    pub fn render(&self, segments: &[Segment]) -> String {
        segments
            .iter()
            .map(|segment| match segment {
                Segment::Text(text) => text.as_str(),
                Segment::Fact(id) => self
                    .snapshot
                    .facts
                    .iter()
                    .find(|f| &f.id == id)
                    .map_or("", |f| f.value.as_str()),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receipt_rechecks_exact_fact_references_without_an_extension_runtime() {
        let mut receipt = EventReviewReceipt {
            snapshot: EventReviewSnapshot {
                source: ExtensionReceipt { id:"events".into(), name:"Events".into(), version:"1.2.0".into() },
                event_id:"0123456789abcdef0123456789abcdef".into(), event_name:"Headache".into(), day:"2026-12-06".parse().unwrap(), time:"14:30".into(),
                facts:vec![EventReviewFact { id:"event".into(),label:"Headache severity".into(),value:"3/5".into() }],
            },
            model:"fixture".into(),
            response:r#"{"reading":[{"text":"Logged severity: ","fact":null},{"text":null,"fact":"event"}],"highlights":[],"questions":[]}"#.into(),
        };
        assert_eq!(
            receipt.render(&receipt.reading().unwrap().text),
            "Logged severity: 3/5"
        );
        let stored = serde_json::to_string(&receipt).unwrap();
        assert_eq!(
            serde_json::from_str::<EventReviewReceipt>(&stored).unwrap(),
            receipt
        );
        receipt.response = receipt
            .response
            .replace("Logged severity: ", "Made up severity: 9");
        assert!(receipt.reading().is_none());
        receipt.response =
            r#"{"reading":[{"text":null,"fact":"missing"}],"highlights":[],"questions":[]}"#.into();
        assert!(receipt.reading().is_none());
    }
}
