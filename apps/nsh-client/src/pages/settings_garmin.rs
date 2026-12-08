//! Garmin Personal API connection details. Keys are reviewed by the service before storage.
use super::{
    detail_kit,
    parts::{guarded_back, task_footer},
    settings::entry_list_row,
    settings_connections::{connection_task_page, status},
};
use crate::{
    data::{
        clock,
        garmin::{self, Failure, SyncState},
        tasks,
    },
    domain::garmin::Region,
    i18n::{s, statement_import::copy},
    nav::{self, Route},
    ui::{
        Btn, Icon, color,
        field::{field, note, text_input},
        surface::card,
        theme::space,
    },
};
use nsh_core::{
    element::{AutoCapitalize, NavPage},
    prelude::*,
};

pub(super) fn garmin_row() -> impl IntoElement {
    entry_list_row(
        Icon::Watch,
        || s().garmin,
        || {
            if garmin::connected()
                && garmin::sync_state() == SyncState::Idle
                && let Some(ms) = garmin::last_sync_ms()
            {
                format!(
                    "{} {}",
                    s().short_date(clock::day_of(ms)),
                    clock::time_label(ms)
                )
            } else {
                summary()
            }
        },
        tint,
        || nav::push(Route::GarminSettings),
    )
}

// The confidential adapter stays available to manage an existing connection.
// A ready feature owns normal sync/backfill controls; native recovery remains
// usable if it is absent or its management grant has been revoked.
fn feature_manages_sync() -> bool {
    #[cfg(feature = "extensions")]
    {
        use crate::data::extensions;
        use navi_extensions::{EntryPointKind, Permission};
        extensions::providers::available_entry(EntryPointKind::GarminDay)
            .and_then(|id| extensions::get(&id))
            .is_some_and(|extension| extension.granted.contains(&Permission::ManageGarmin))
    }
    #[cfg(not(feature = "extensions"))]
    false
}

pub fn garmin_page() -> NavPage {
    let key = signal(String::new());
    let show_key = signal(false);
    let replacing = signal(false);
    let busy = signal(false);
    let failure = signal(None::<Failure>);
    let connect = move || {
        let entered = key.get_untracked();
        if entered.trim().is_empty() || busy.get_untracked() {
            return;
        }
        let was_connected = garmin::connected();
        busy.set(true);
        failure.set(None);
        tasks::spawn_app(async move {
            let result = garmin::connect(entered).await;
            busy.try_set(false);
            match result {
                Ok(_) => {
                    key.try_set(String::new());
                    replacing.try_set(false);
                    // The root watches connected false→true. A rotated key is
                    // still connected, so start its first pull here.
                    if was_connected {
                        garmin::refresh(false).await;
                    }
                }
                Err(why) => {
                    failure.try_set(Some(why));
                }
            }
        });
    };
    let needs_key = move || {
        !garmin::connected()
            || replacing.get()
            || garmin::sync_state() == SyncState::Failed(Failure::KeyRejected)
    };
    let back = guarded_back(
        move || key.with(|key| !key.trim().is_empty()),
        move || busy.get(),
        move || {
            if replacing.get_untracked()
                && garmin::sync_state() != SyncState::Failed(Failure::KeyRejected)
            {
                key.set(String::new());
                failure.set(None);
                replacing.set(false);
            } else {
                nav::pop();
            }
        },
    );
    let footer = when(needs_key, move || {
        task_footer(
            Btn::primary()
                .label(|| {
                    if garmin::connected() {
                        copy("Reconnect", "重新连接")
                    } else {
                        s().garmin_connect
                    }
                    .into()
                })
                .busy(move || busy.get())
                .disabled(move || key.with(|k| k.trim().is_empty()))
                .on_press(connect),
        )
    });
    connection_task_page(|| s().garmin, back, view().gap_3()
        .child(detail_kit::identity(Icon::Watch, "Garmin".into(), copy("Personal API · read only", "个人 API · 只读").into()))
        .child(status(detail_status, tint))
        .child(when(|| matches!(garmin::sync_state(), SyncState::Failed(_)), || {
            note(|| match garmin::sync_state() { SyncState::Failed(why) => Some(failure_copy(why).into()), _ => None }, || true)
        }))
        .child(dynamic(|| {
            let last = garmin::last_sync_ms();
            let coverage = garmin::coverage_bounds();
            let records = garmin::all().last().map(|(day,_)| *day);
            if last.is_none() && coverage.is_none() && records.is_none() { return view().into_element(); }
            let mut rows = Vec::new();
            if let Some(ms) = last {
                rows.push((copy("Last synced", "上次同步").into(), format!("{} {}", s().short_date(clock::day_of(ms)), clock::time_label(ms))));
            }
            if let Some((from,to)) = coverage {
                let span = if from.0.year()==to.0.year() { s().week_span(from,to) } else { format!("{from} – {to}") };
                rows.push((copy("History covered", "已覆盖历史").into(), span));
            }
            if let Some(day) = records { rows.push((copy("Latest kept day", "最新已保存日期").into(), s().short_date(day))); }
            detail_kit::facts(copy("Data", "数据"), rows).into_element()
        }))
        .child(note(|| Some(copy("Garmin days already synced stay on this phone, including when a key expires or the connection is disconnected.", "已经同步的 Garmin 数据会保留在本机；密钥过期或断开连接也不会删除。 ").into()), || false))
        .child(when(needs_key, move || {
            card().p(px(space::CARD)).gap_3()
                .child(field(|| s().garmin_key, view().flex_row().items_center().gap_2()
                    .child(text_input(key).label(|| s().garmin_key).masked(move || !show_key.get())
                        .auto_capitalize(AutoCapitalize::None).auto_correct(false)
                        .placeholder(|| s().garmin_key_placeholder.to_owned())
                        .style_when(move || failure.get().is_some(), |s| s.border_color(color::DANGER))
                        .flex_1().min_w(px(0.0)))
                    .child(dynamic(move || {
                        let shown = show_key.get();
                        untracked(|| crate::ui::IconBtn::new(if shown { Icon::EyeOff } else { Icon::Eye },
                            move || if shown { s().hide_key } else { s().show_key }.into()).on_press(move || show_key.set(!shown)))
                    }))))
                .child(note(move || Some(failure.get().map(failure_copy).unwrap_or_else(|| s().garmin_note).into()), move || failure.get().is_some()))
        }))
        .child(when(move || garmin::connected() && !needs_key(), move || {
            view().gap_3()
                .child(when(|| !feature_manages_sync(), || view().gap_3()
                .child(Btn::primary().icon(Icon::Refresh).label(|| copy("Sync now", "立即同步").into())
                    .busy(|| garmin::sync_state() == SyncState::Syncing).on_press(|| tasks::spawn_app(garmin::refresh(true))))
                .child(when(|| garmin::sync_state() != SyncState::Syncing, || {
                    view().flex_row().gap_2().style_when(|| font_scale()>1.2, |s| s.flex_col())
                        .child(Btn::secondary().label(|| copy("Last 90 days", "同步近90天").into()).on_press(|| garmin::backfill_days(90)).flex_1())
                        .child(Btn::secondary().label(|| copy("Last 1 year", "同步近1年").into()).on_press(|| garmin::backfill_days(365)).flex_1())
                }))
                .child(when(|| garmin::sync_state() == SyncState::Syncing, || {
                    Btn::secondary().label(|| copy("Stop", "停止").into()).on_press(garmin::stop_backfill)
                }))))
                .child(Btn::ghost().label(|| copy("Replace key", "更换密钥").into())
                    .disabled(|| garmin::sync_state() == SyncState::Syncing).on_press(move || replacing.set(true)))
        }))
        .child(when(garmin::connected, move || {
            Btn::ghost().label(|| s().garmin_disconnect.into()).disabled(move || busy.get()).on_press(move || { garmin::disconnect(); replacing.set(false); failure.set(None); key.set(String::new()); })
        })), footer)
}

pub(super) fn failure_copy(failure: Failure) -> &'static str {
    match failure {
        Failure::KeyRejected => s().garmin_key_rejected,
        Failure::RateLimited => copy(
            "Garmin rate limit reached. Saved history is kept; try again later.",
            "触发 Garmin 限流，已同步的数据已保留，请稍后再试。",
        ),
        Failure::Network => s().garmin_network,
        Failure::Unreadable => s().garmin_unreadable,
    }
}

fn detail_status() -> String {
    match garmin::sync_state() {
        SyncState::Failed(Failure::KeyRejected) => {
            copy("Key may have expired", "密钥可能已过期").into()
        }
        SyncState::Failed(_) => copy("Sync interrupted", "同步中断").into(),
        _ => summary(),
    }
}

pub(super) fn summary() -> String {
    if !garmin::connected() {
        return s().garmin_disconnected.into();
    }
    match garmin::sync_state() {
        SyncState::Syncing => {
            if let Some(p) = garmin::progress() {
                format!(
                    "{} {}/{}",
                    copy("Syncing history", "正在回溯历史"),
                    p.completed,
                    p.total
                )
            } else {
                s().garmin_syncing.into()
            }
        }
        SyncState::Failed(failure) => failure_copy(failure).into(),
        SyncState::Idle => s().garmin_connected(match garmin::region() {
            Some(Region::China) => "garmin.cn",
            _ => "garmin.com",
        }),
    }
}

fn tint() -> AdaptiveColor {
    if !garmin::connected() {
        return color::MUTED;
    }
    match garmin::sync_state() {
        SyncState::Idle => color::POSITIVE,
        SyncState::Syncing => color::MUTED,
        SyncState::Failed(_) => color::CAUTION,
    }
}
