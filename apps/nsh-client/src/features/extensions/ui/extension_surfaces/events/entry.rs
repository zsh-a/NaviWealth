//! Owner-only editor shared by tracking pages and the journal.
use super::*;
use crate::ui::{
    date_picker,
    field::{integer_entry, time_input},
};
use navi_health::meal::Day;

pub(super) fn log(kind: &MountedKind, value: EventValue) {
    match extensions::save_event(kind, value, clock::now_ms(), None) {
        Ok(record) => {
            crate::ui::haptics::outcome(true);
            logged(record);
        }
        Err(e) => crate::ui::feedback::storage_error(e),
    }
}

fn logged(record: EventRecord) {
    let amount = match record.value {
        EventValue::Quantity(_) | EventValue::Duration(_) => format!(" +{}", record.value_label()),
        EventValue::Scale(_) => format!(" {}", record.value_label()),
        EventValue::Occurrence => String::new(),
    };
    show_toast(
        format!("{} · {}{amount}", copy("Logged", "已记录"), record.name),
        Some((
            s().undo.into(),
            Rc::new(move || match extensions::remove_event(&record) {
                Ok(_) => show_toast(copy("Undone", "已撤销"), None),
                Err(e) => crate::ui::feedback::storage_error(e),
            }),
        )),
    );
}

fn when_ms(day: Day, time: &str) -> Option<i64> {
    let (h, m) = time.split_once(':')?;
    let hour = h.parse::<i8>().ok().filter(|h| (0..24).contains(h))?;
    let minute = m.parse::<i8>().ok().filter(|m| (0..60).contains(m))?;
    let date = day.0.at(hour, minute, 0, 0);
    let zoned = date.to_zoned_datetime(clock::zone()).ok()?;
    // Reject skipped local times instead of silently shifting the observation.
    let ms = zoned.timestamp().as_millisecond();
    (zoned.datetime() == date && (0..=clock::now_ms()).contains(&ms)).then_some(ms)
}

pub(super) fn entry_form(kind: MountedKind, original: Option<EventRecord>) -> AnyElement {
    let at = original
        .as_ref()
        .map_or_else(clock::now_ms, |row| row.at_ms);
    let initial = original
        .as_ref()
        .map_or_else(|| clock::day_of(at), |r| r.day);
    let day = signal(initial);
    let (hour, minute) = clock::hour_minute(at);
    let initial_time = format!("{hour:02}:{minute:02}");
    let time = signal(initial_time.clone());
    let spec = kind.kind.value.clone();
    let (default, unit) = match &spec {
        ValueSpec::Quantity { step, unit } => (*step, unit.clone()),
        ValueSpec::Duration { step_minutes } => (*step_minutes, copy("min", "分钟").into()),
        _ => (0, String::new()),
    };
    let number = signal(match original.as_ref().map(|r| r.value) {
        Some(EventValue::Quantity(n) | EventValue::Duration(n)) => n.to_string(),
        Some(EventValue::Scale(n)) => n.to_string(),
        _ => default.to_string(),
    });
    let error = signal(None::<String>);
    let editing = original.is_some();
    let title = format!(
        "{} · {}",
        if editing {
            copy("Edit", "编辑")
        } else {
            copy("Log", "记录")
        },
        kind.kind.name
    );
    let save = Rc::new(move || {
        let stamp = if day.get_untracked() == initial && time.get_untracked() == initial_time {
            Some(at)
        } else {
            when_ms(day.get_untracked(), &time.get_untracked())
        };
        let Some(stamp) = stamp else {
            error.set(Some(
                copy(
                    "Choose a valid time no later than now.",
                    "请选择不晚于现在的有效时间。",
                )
                .into(),
            ));
            return false;
        };
        let n = number.get_untracked().trim().parse::<u32>().ok();
        let value = match kind.kind.value {
            ValueSpec::Occurrence => Some(EventValue::Occurrence),
            ValueSpec::Quantity { .. } => n.map(EventValue::Quantity),
            ValueSpec::Duration { .. } => n.map(EventValue::Duration),
            ValueSpec::Scale => n.and_then(|v| u8::try_from(v).ok()).map(EventValue::Scale),
        };
        let Some(value) = value.filter(|v| kind.kind.value.accepts(*v)) else {
            error.set(Some(
                match kind.kind.value {
                    ValueSpec::Scale => copy("Select a level.", "请选择程度。"),
                    ValueSpec::Duration { .. } => copy(
                        "Enter 1–1440 whole minutes.",
                        "请输入 1–1440 之间的整数分钟数。",
                    ),
                    _ => copy(
                        "Enter a whole number from 1 to 1,000,000.",
                        "请输入 1–1,000,000 之间的整数。",
                    ),
                }
                .into(),
            ));
            return false;
        };
        match extensions::save_event(&kind, value, stamp, original.as_ref()) {
            Ok(record) => {
                close();
                if editing {
                    show_toast(copy("Record updated", "已更新记录"), None);
                } else {
                    logged(record);
                }
                true
            }
            Err(_) => {
                error.set(Some(
                    copy(
                        "Could not save. Check this tracker and its permissions.",
                        "无法保存，请检查追踪项及记录权限。",
                    )
                    .into(),
                ));
                false
            }
        }
    });
    let amount = match spec {
        ValueSpec::Occurrence => None,
        ValueSpec::Scale => Some(
            field(
                || copy("Level · 1 low, 5 high", "程度 · 1 低，5 高"),
                view()
                    .flex_row()
                    .flex_wrap()
                    .gap_1()
                    .children((1..=5).map(|n| {
                        chip(
                            move || n.to_string().into(),
                            move || number.get() == n.to_string(),
                            move || number.set(n.to_string()),
                        )
                    })),
            )
            .into_element(),
        ),
        _ => Some(
            field(
                || copy("Value", "数值"),
                integer_entry(
                    number,
                    move || SharedString::from(unit.clone()),
                    copy("Value", "数值"),
                    {
                        let save = save.clone();
                        move || save()
                    },
                ),
            )
            .into_element(),
        ),
    };
    sheet(
        SheetMode::Compact,
        title,
        view()
            .gap_4()
            .child(amount)
            .child(date_picker::field(
                || copy("Date", "日期").into(),
                move || Some(day.get()),
                || date_picker::Limits {
                    no_future: true,
                    year_nav: true,
                    quick: true,
                    ..Default::default()
                },
                move |d| day.set(d),
            ))
            .child(crate::ui::field::choice_row(
                || copy("Time", "时间"),
                time_input(time, || copy("Time", "时间")),
            ))
            .child(note(move || error.get().map(Into::into), || true)),
        Btn::primary()
            .label(move || {
                if editing {
                    copy("Save changes", "保存修改")
                } else {
                    copy("Save record", "保存记录")
                }
                .into()
            })
            .on_save(move || save())
            .w_full(),
    )
}
