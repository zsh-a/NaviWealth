//! A declared event action can request one structured model reading. The
//! host computes the facts, sends exactly the reviewed snapshot, and never
//! exposes the model or its credentials to the script.

use navi_extensions::{Permission, Scope, ValueSpec};
use navi_health::meal::Day;
use nsh_core::prelude::*;
use serde_json::json;

use crate::{
    extension_host::{EventRecord, append_audit, audit, events, get, package_kinds, with_db},
    features::{
        assistant,
        extensions::extension_proposal::ExtensionReceipt,
        health::wearable,
        models::profile::ModelAccount,
        review::event_review::{EventReviewFact, EventReviewReceipt, EventReviewSnapshot},
        review::reading,
        settings::preferences as settings,
    },
    i18n::catalog::copy,
    infrastructure::clock,
};

#[derive(Clone, Copy, Default, PartialEq)]
struct ActiveReview(bool);

/// Keep the active model selection stable while an owner-approved event call
/// is outstanding. A scoped future may be cancelled when its detail closes.
pub(crate) fn busy() -> bool {
    global::<ActiveReview>().with(|state| state.0)
}

struct RequestLease(Signal<ActiveReview>);
impl RequestLease {
    fn start() -> Result<Self, String> {
        let state = global::<ActiveReview>();
        if state.get_untracked().0 {
            return Err(copy(
                "An event review is already running.",
                "已有事件复盘正在运行。",
            )
            .into());
        }
        state.set(ActiveReview(true));
        Ok(Self(state))
    }
}
impl Drop for RequestLease {
    fn drop(&mut self) {
        self.0.try_set(ActiveReview(false));
    }
}

fn minutes_label(minutes: u64) -> String {
    if crate::i18n::catalog::is_zh() {
        format!("{} 小时 {:02} 分", minutes / 60, minutes % 60)
    } else {
        format!("{} h {:02} min", minutes / 60, minutes % 60)
    }
}

/// Only the currently selected, still-present event and allowed facts can be
/// reviewed. The snapshot is also what the owner sees before sending.
pub fn event_review_snapshot(selected: &EventRecord) -> Option<EventReviewSnapshot> {
    let extension = get(&selected.extension_id)?;
    if !extension.enabled
        || !extension.granted.contains(&Permission::ModelCalls)
        || !crate::extension_host::dependencies_available(&selected.extension_id)
    {
        return None;
    }
    let manifest = extension.manifest();
    let spec = manifest.event_review.as_ref()?;
    let primary = selected.kind_id == spec.kind_id;
    let sleep_days = spec
        .sleep_days
        .filter(|_| primary && extension.granted.contains(&Permission::ReadHealth));
    if !primary && !spec.other_kinds {
        return None;
    }
    let events = events();
    let today = clock::today();
    if !events.contains(selected) || selected.day > today {
        return None;
    }
    let mut facts = vec![];
    let mut fact = |id: String, label: String, value: String| {
        facts.push(EventReviewFact { id, label, value });
    };
    let value = selected.value_label();
    fact(
        "event".into(),
        selected.name.clone(),
        if value.is_empty() {
            copy("Recorded occurrence", "已记录发生").into()
        } else {
            value
        },
    );
    let kinds = package_kinds(&manifest.id);
    if !primary {
        let cutoff = selected.day.plus_days(-6);
        let count = events
            .iter()
            .filter(|e| {
                e.extension_id == selected.extension_id
                    && e.kind_id == selected.kind_id
                    && (cutoff..=selected.day).contains(&e.day)
                    && e.at_ms <= selected.at_ms
            })
            .count();
        fact(
            "recent-count".into(),
            copy(
                "Logs over 7 days through this entry",
                "截至本次的近 7 天记录次数",
            )
            .into(),
            count.to_string(),
        );
    }
    for id in spec.same_day_kinds.iter().filter(|_| primary) {
        let kind = kinds.iter().find(|kind| kind.kind.id == *id)?;
        let total = events
            .iter()
            .filter(|event| {
                event.extension_id == manifest.id
                    && event.kind_id == *id
                    && event.day == selected.day
                    && event.at_ms <= selected.at_ms
            })
            .map(|event| kind.kind.value.count(event.value))
            .sum::<i64>();
        let units = match &kind.kind.value {
            ValueSpec::Quantity { unit, .. } => unit.as_str(),
            ValueSpec::Duration { .. } => copy("min", "分"),
            ValueSpec::Occurrence | ValueSpec::Scale => copy("logs", "条记录"),
        };
        fact(
            format!("companion-{id}"),
            format!(
                "{} · {}",
                kind.kind.name,
                copy("logged before this event", "本次事件前已记录")
            ),
            format!("{total} {units}"),
        );
    }
    if let Some(days) = sleep_days {
        let first = Day(*Scope::Today.read_window(today.0, days)?.start());
        let observations = wearable::snapshot();
        let sleep = (selected.day >= first)
            .then(|| observations.get(&selected.day))
            .flatten()
            .and_then(|day| day.sleep_seconds)
            .filter(|s| *s > 0);
        let previous = (0..selected.day.days_since(first).max(0))
            .filter_map(|offset| {
                observations
                    .get(&first.plus_days(offset))?
                    .sleep_seconds
                    .filter(|s| *s > 0)
            })
            .collect::<Vec<_>>();
        fact(
            "sleep".into(),
            copy("Sleep the night ending on this day", "本次事件前一晚睡眠").into(),
            sleep
                .map(|seconds| minutes_label((u64::from(seconds) + 30) / 60))
                .unwrap_or_else(|| {
                    copy(
                        "No measured sleep in the granted window",
                        "授权范围内无已测睡眠",
                    )
                    .into()
                }),
        );
        if previous.len() >= 2 {
            let n = previous.len() as u64;
            let average = (previous.iter().map(|s| u64::from(*s)).sum::<u64>() + n * 30) / (n * 60);
            fact(
                "sleep-average".into(),
                copy(
                    "Mean of earlier measured nights in the granted window",
                    "授权范围内此前已测夜晚平均睡眠",
                )
                .into(),
                minutes_label(average),
            );
            fact(
                "sleep-samples".into(),
                copy("Measured nights in that average", "平均值所含已测夜晚").into(),
                format!("{n} {}", copy("nights", "晚")),
            );
            if let Some(seconds) = sleep {
                let minutes = (u64::from(seconds) + 30) / 60;
                let delta = match minutes.cmp(&average) {
                    std::cmp::Ordering::Less => format!(
                        "{} {}",
                        minutes_label(average - minutes),
                        copy("shorter", "较短")
                    ),
                    std::cmp::Ordering::Greater => format!(
                        "{} {}",
                        minutes_label(minutes - average),
                        copy("longer", "较长")
                    ),
                    std::cmp::Ordering::Equal => copy("Same duration", "时长相同").into(),
                };
                fact(
                    "sleep-difference".into(),
                    copy(
                        "Compared with those earlier nights",
                        "与此前已测夜晚平均值相比",
                    )
                    .into(),
                    delta,
                );
            }
        }
    }
    let snapshot = EventReviewSnapshot {
        source: ExtensionReceipt {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
        },
        event_id: selected.id.clone(),
        event_name: selected.name.clone(),
        day: selected.day,
        time: clock::time_label(selected.at_ms),
        facts,
    };
    snapshot.check().then_some(snapshot)
}

/// The UI has just shown these exact facts and the model destination. Recheck
/// both before the call and before saving the result; a late reply cannot
/// become a receipt for a revoked, changed or deleted source.
pub async fn review_event(
    selected: &EventRecord,
    snapshot: EventReviewSnapshot,
    account: ModelAccount,
    still_requested: impl Fn() -> bool,
) -> Result<(), String> {
    let current = || {
        still_requested()
            && untracked(|| {
                event_review_snapshot(selected).as_ref() == Some(&snapshot)
                    && settings::ready_account().as_ref() == Some(&account)
            })
    };
    let changed = || {
        copy(
            "The event, permissions or model changed. Review again.",
            "事件、权限或模型已发生变化，请重新复盘。",
        )
        .to_owned()
    };
    if !current() || untracked(assistant::busy) {
        return Err(changed());
    }
    if !network().online() {
        return Err(copy("No network connection", "网络未连接").into());
    }
    let _lease = RequestLease::start()?;
    let target = account.fingerprint();
    with_db(|c| {
        let tx = c.unchecked_transaction()?;
        append_audit(&tx, &snapshot.source.id, "model-review-requested")?;
        tx.commit()
    })?;
    let system = format!(
        "{}\nThis is an explicitly requested review of a single logged event, not a period summary. Explain the selected event and any measured context using only the supplied facts; cite the event fact. Zero logs do not prove no exposure. Missing measurements are unknown, and a comparison is descriptive, not causal. Do not diagnose, recommend treatment or invent medical figures. Avoid general advice. The model should return the same structured reading schema.",
        reading::response::instructions(crate::i18n::s().lang)
    );
    let payload = json!({"event":{"name":snapshot.event_name,"day":snapshot.day,"time":snapshot.time},"source":snapshot.source,"facts":snapshot.facts});
    let reply = reading::request(account.clone(), system, payload.to_string()).await;
    if !current() || untracked(assistant::busy) {
        audit(&snapshot.source.id, "model-review-discarded");
        return Err(changed());
    }
    let (response, model) = reply.map_err(|failure| {
        audit(&snapshot.source.id, "model-review-failed");
        let (title, _) = crate::i18n::model_failure::failure_copy(crate::i18n::s(), &failure);
        format!(
            "{} · {}",
            title,
            crate::i18n::model_failure::diagnostic_code(&failure)
        )
    })?;
    let receipt = EventReviewReceipt {
        snapshot,
        model,
        response,
    };
    if receipt.reading().is_none() {
        audit(&receipt.snapshot.source.id, "model-review-failed");
        return Err(copy(
            "The reading did not cite the supplied event facts.",
            "模型未按要求引用事件事实。",
        )
        .into());
    }
    let source = receipt.snapshot.source.id.clone();
    assistant::save_event_review(receipt, target)?;
    audit(&source, "model-review-completed");
    Ok(())
}
