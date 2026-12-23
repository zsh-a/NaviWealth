//! Resolve the exact saved record before invoking existing native UI owners.
//! Extension commands never perform an unconfirmed business write.

use navi_extensions::{RecordAction, RecordRef, RecordType};
use navi_finance::journal::{Source, Transaction};
use nsh_core::prelude::*;
use std::rc::Rc;

use crate::{
    extension_host as extensions,
    features::{
        assistant,
        capture::workflow as capture,
        extensions::ui::extension_surfaces,
        finance::ledger as finance,
        health::{meals, wearable, weights},
    },
    i18n::{catalog::copy, s},
    infrastructure::{clock, tasks},
    shell::{nav, nav::Route},
    ui::toast::show_toast,
};
use navi_health::{
    meal::{Day, Meal},
    weight::records::Weight,
};

use crate::{
    features::{
        finance::ui::transactions as finance_page,
        health::ui::{meal_detail, today},
    },
    shell::home,
};

enum Target {
    Transaction(Transaction),
    Meal(Meal),
    Weight(Weight),
    Garmin(Day),
    Event(extensions::EventRecord),
    Draft(String),
}

fn resolve(reference: &RecordRef) -> Option<Target> {
    let day: Day = reference.day.parse().ok()?;
    if day.to_string() != reference.day {
        return None;
    }
    let id = &reference.id;
    match reference.kind {
        RecordType::Transaction => finance::transactions_snapshot()
            .iter()
            .find(|t| &t.id == id && t.at.date() == day.0)
            .cloned()
            .map(Target::Transaction),
        RecordType::Meal => meals::get(id)
            .filter(|meal| meal.day == day)
            .map(Target::Meal),
        RecordType::Weight if id == &reference.day => weights::on(day).map(Target::Weight),
        RecordType::Garmin if id == &reference.day => {
            wearable::on(day).map(|_| Target::Garmin(day))
        }
        RecordType::Event => extensions::events_on(day)
            .into_iter()
            .find(|event| &event.id == id)
            .map(Target::Event),
        RecordType::Draft => capture::get(id)
            .filter(|draft| clock::day_of(draft.created_at_ms) == day)
            .map(|draft| Target::Draft(draft.id)),
        _ => None,
    }
}

impl Target {
    fn actions(&self) -> Vec<RecordAction> {
        use RecordAction::*;
        match self {
            Self::Transaction(entry) if matches!(entry.source, Source::Investment { .. }) => {
                vec![Open]
            }
            Self::Transaction(entry) if finance_page::can_edit(entry) => vec![Open, Edit, Delete],
            Self::Transaction(_) | Self::Event(_) => vec![Open, Delete],
            Self::Meal(_) | Self::Weight(_) => vec![Open, Edit, Delete],
            Self::Garmin(_) => vec![Open, Photos],
            Self::Draft(id) if assistant::can_discard_capture(id) => vec![Review, Discard],
            Self::Draft(_) => vec![Review],
        }
    }
}

pub(crate) fn title(record: &RecordRef) -> Option<String> {
    use crate::features::{
        health::meal_labels::meal_title, records::record_labels::transaction_title,
    };
    match resolve(record)? {
        Target::Transaction(entry) => Some(transaction_title(&entry)),
        Target::Meal(meal) => Some(meal_title(&meal)),
        Target::Weight(weight) => Some(format!("{:.1} kg", weight.kg)),
        Target::Garmin(_) => Some("Garmin".into()),
        Target::Event(event) => Some(
            format!(
                "{} · {} {}",
                event.name,
                clock::time_label(event.at_ms),
                event.value_label()
            )
            .trim_end()
            .to_owned(),
        ),
        Target::Draft(id) => capture::get(&id).map(|draft| {
            let text = draft.input.split_whitespace().collect::<Vec<_>>().join(" ");
            format!(
                "{} · {}",
                clock::time_label(draft.created_at_ms),
                text.chars().take(40).collect::<String>()
            )
            .trim_end_matches(" · ")
            .to_owned()
        }),
    }
}

pub(crate) fn available(record: &RecordRef) -> Vec<RecordAction> {
    resolve(record).map_or_else(Vec::new, |target| target.actions())
}

/// Native confirmation covers the originating page even before any sheet is
/// mounted. Keep that action lease closed for the entire confirmation task.
#[derive(Clone, Default, PartialEq)]
struct Confirming(bool);

pub(crate) fn confirm_delete(future: impl Future<Output = ()> + 'static) {
    let pending = global::<Confirming>();
    pending.set(Confirming(true));
    tasks::spawn_app(async move {
        future.await;
        pending.set(Confirming(false));
    });
}

pub(crate) fn overlay_open() -> bool {
    crate::shell::presentation::modal_open() || unrelated_overlay_open()
}

pub(crate) fn unrelated_overlay_open() -> bool {
    let health = home::health_sheets();
    global::<Confirming>().with(|state| state.0)
        || crate::shell::presentation::unrelated_modal_open()
        || crate::shell::presentation::task_open()
        || crate::shell::presentation::link_pending()
        || crate::shell::records_jump::is_open()
        || finance_page::record_signal().with(Option::is_some)
        || meal_detail::overlay_open()
        || health.weight.with(Option::is_some)
        || health.body.with(Option::is_some)
        || health.garmin.with(Option::is_some)
        || extension_surfaces::event_sheet_open()
        || extension_surfaces::foreground_review_open()
}

pub(crate) fn perform(record: &RecordRef, action: RecordAction) -> Result<(), String> {
    use RecordAction::*;
    if overlay_open() {
        return Err(copy("Close the current record first.", "请先关闭当前记录。").into());
    }
    let target = resolve(record).ok_or_else(|| s().error_transaction_missing.to_owned())?;
    if !target.actions().contains(&action) {
        return Err(copy(
            "This action is not available for this record.",
            "此记录不支持该操作。",
        )
        .into());
    }
    match (target, action) {
        (Target::Transaction(entry), Open) => finance_page::open_record(entry.id),
        (Target::Transaction(entry), Edit) => finance_page::edit_record(entry.id),
        (Target::Transaction(entry), Delete) => finance_page::request_delete(entry),
        (Target::Meal(meal), Open) => meal_detail::open(meal.id),
        (Target::Meal(meal), Edit) => nav::push(Route::EditMeal(meal.id)),
        (Target::Meal(meal), Delete) => meal_detail::request_delete(meal),
        (Target::Weight(weight), Open) => home::health_sheets().body.set(Some(weight.day)),
        (Target::Weight(weight), Edit) => home::health_sheets().weight.set(Some(weight.day)),
        (Target::Weight(weight), Delete) => today::request_weight_delete(weight)?,
        (Target::Garmin(day), Open) => nav::open_wearable_day(day),
        // The provider owns the dashboard, never the owner's attachments.
        (Target::Garmin(day), Photos) => home::health_sheets().garmin.set(Some(day)),
        (Target::Event(event), Open) => extension_surfaces::event_detail(event),
        (Target::Event(event), Delete) => extension_surfaces::request_event_delete(event),
        (Target::Draft(id), Review) => crate::features::assistant::ui::open_capture_session(&id)?,
        (Target::Draft(id), Discard) => request_discard(id)?,
        _ => {
            return Err(copy(
                "This action is not available for this record.",
                "此记录不支持该操作。",
            )
            .into());
        }
    }
    Ok(())
}

fn request_discard(id: String) -> Result<(), String> {
    let draft = capture::get(&id).ok_or("draft_missing")?;
    if assistant::busy() {
        return Err(copy("Wait for the task to finish", "请等待任务结束").into());
    }
    confirm_delete(async move {
        if !crate::ui::confirm::destructive(
            copy("Discard this draft?", "放弃这份草稿？"),
            copy(
                "No saved records will change. You can undo this afterwards.",
                "已保存的记录不会更改，放弃后可以撤销。",
            ),
            s().cancel,
            s().discard,
        )
        .await
        {
            return;
        }
        if capture::get(&id).as_ref() != Some(&draft) {
            show_toast(
                copy("This draft changed.", "草稿已变更，请重新检查。"),
                None,
            );
            return;
        }
        if let Err(error) = assistant::discard_capture(&id) {
            show_toast(error, None);
            return;
        }
        show_toast(
            copy("Draft discarded", "已放弃草稿"),
            Some((
                s().undo.into(),
                Rc::new(move || {
                    if let Err(error) = assistant::restore_capture(&id) {
                        show_toast(error, None);
                    }
                }),
            )),
        );
    });
    Ok(())
}
