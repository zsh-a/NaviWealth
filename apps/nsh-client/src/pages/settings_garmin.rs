//! Settings' Garmin section: a personal API key to connect, or the
//! connection to end. It acts at once.

use nsh_core::{element::AutoCapitalize, prelude::*};

use crate::{
    data::{
        clock,
        garmin::{self, Failure, SyncState},
        tasks,
    },
    domain::garmin::Region,
    i18n::{s, statement_import::copy},
    ui::{
        Btn, Icon, Size, Type, Typo, color,
        field::{field, note, text_input},
    },
};

/// Garmin: a personal API key to connect, or the connection to end. Acts
/// at once.
pub fn garmin_section() -> impl IntoElement {
    let key = signal(String::new());
    let busy = signal(false);
    let failure = signal(None::<garmin::Failure>);
    let connect = move || {
        let entered = key.get_untracked();
        if entered.trim().is_empty() || busy.get_untracked() {
            return;
        }
        busy.set(true);
        failure.set(None);
        tasks::spawn_app(async move {
            let result = garmin::connect(entered).await;
            // The page may have closed meanwhile.
            busy.try_set(false);
            match result {
                Ok(_) => {
                    key.try_set(String::new());
                }
                Err(why) => {
                    failure.try_set(Some(why));
                }
            }
        });
    };
    super::settings::setting_details_row(
        Icon::Watch,
        || s().garmin,
        summary,
        tint,
        signal(false),
        view().gap_4().child(
            when(garmin::connected, move || {
                view()
                    .gap_3()
                    .child(when(
                        || garmin::last_sync_ms().is_some(),
                        || {
                            text(|| {
                                let ms = garmin::last_sync_ms().unwrap_or_default();
                                format!(
                                    "{} · {} {}",
                                    copy("Last synced", "上次同步"),
                                    s().short_date(clock::day_of(ms)),
                                    clock::time_label(ms)
                                )
                            })
                            .typo(Type::Caption)
                            .tabular_nums()
                            .text_color(color::MUTED)
                        },
                    ))
                    .child(when(
                        || garmin::coverage_bounds().is_some(),
                        || {
                            text(|| {
                                let Some((from, to)) = garmin::coverage_bounds() else {
                                    return String::new();
                                };
                                let span = if from.0.year() == to.0.year() {
                                    s().week_span(from, to)
                                } else {
                                    format!("{from} – {to}")
                                };
                                format!("{} · {span}", copy("History covered", "已覆盖历史"))
                            })
                            .typo(Type::Caption)
                            .tabular_nums()
                            .text_color(color::MUTED)
                        },
                    ))
                    .child(when(
                        || garmin::progress().is_some(),
                        || {
                            text(|| {
                                let Some(p) = garmin::progress() else {
                                    return String::new();
                                };
                                format!(
                                    "{} {}/{}",
                                    copy("Syncing history", "正在回溯历史"),
                                    p.completed,
                                    p.total
                                )
                            })
                            .typo(Type::Caption)
                            .tabular_nums()
                            .text_color(color::ACCENT_INK)
                        },
                    ))
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Btn::tonal()
                                    .size(Size::Small)
                                    .icon(Icon::Refresh)
                                    .label(|| copy("Sync now", "立即同步").into())
                                    .busy(|| garmin::sync_state() == SyncState::Syncing)
                                    .on_press(|| {
                                        tasks::spawn_app(garmin::refresh(true));
                                    }),
                            )
                            .child(when(
                                || garmin::sync_state() != SyncState::Syncing,
                                || {
                                    Btn::secondary()
                                        .size(Size::Small)
                                        .label(|| copy("Last 90 days", "同步近90天").into())
                                        .on_press(|| garmin::backfill_days(90))
                                },
                            ))
                            .child(when(
                                || garmin::sync_state() != SyncState::Syncing,
                                || {
                                    Btn::secondary()
                                        .size(Size::Small)
                                        .label(|| copy("Last 1 year", "同步近1年").into())
                                        .on_press(|| garmin::backfill_days(365))
                                },
                            ))
                            .child(when(
                                || garmin::sync_state() == SyncState::Syncing,
                                || {
                                    Btn::secondary()
                                        .size(Size::Small)
                                        .label(|| copy("Stop", "停止").into())
                                        .on_press(garmin::stop_backfill)
                                },
                            ))
                            .child(
                                Btn::secondary()
                                    .size(Size::Small)
                                    .label(|| s().garmin_disconnect.into())
                                    .on_press(garmin::disconnect),
                            ),
                    )
            })
            .otherwise(move || {
                let show_key = signal(false);
                view()
                    .gap_3()
                    .child(field(
                        || s().garmin_key,
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                text_input(key)
                                    .masked(move || !show_key.get())
                                    .auto_capitalize(AutoCapitalize::None)
                                    .auto_correct(false)
                                    .placeholder(|| s().garmin_key_placeholder.to_owned())
                                    .style_when(
                                        move || failure.get().is_some(),
                                        |s| s.border_color(color::DANGER),
                                    )
                                    .flex_1()
                                    .min_w(px(0.0)),
                            )
                            .child(dynamic(move || {
                                let shown = show_key.get();
                                untracked(|| {
                                    crate::ui::IconBtn::new(
                                        if shown { Icon::EyeOff } else { Icon::Eye },
                                        move || {
                                            if shown { s().hide_key } else { s().show_key }.into()
                                        },
                                    )
                                    .on_press(move || show_key.set(!shown))
                                })
                            })),
                    ))
                    .child(note(
                        move || {
                            Some(
                                match failure.get() {
                                    Some(garmin::Failure::KeyRejected) => s().garmin_key_rejected,
                                    Some(garmin::Failure::RateLimited) => copy(
                                        "Garmin rate limit reached. Saved history is kept; try again later.",
                                        "触发 Garmin 请求限流，已同步的数据已保留，请稍后再试。",
                                    ),
                                    Some(garmin::Failure::Network) => s().garmin_network,
                                    Some(garmin::Failure::Unreadable) => s().garmin_unreadable,
                                    None => s().garmin_note,
                                }
                                .into(),
                            )
                        },
                        move || failure.get().is_some(),
                    ))
                    .child(
                        Btn::primary()
                            .size(Size::Small)
                            .label(|| s().garmin_connect.into())
                            .busy(move || busy.get())
                            .disabled(move || key.with(|k| k.trim().is_empty()))
                            .on_press(connect)
                            .self_start(),
                    )
            }),
        ),
    )
}

fn summary() -> String {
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
        SyncState::Failed(Failure::KeyRejected) => s().garmin_key_rejected.into(),
        SyncState::Failed(Failure::RateLimited) => copy(
            "Garmin rate limit reached. Try again later.",
            "触发 Garmin 限流，请稍后再试。",
        )
        .into(),
        SyncState::Failed(Failure::Network) => s().garmin_network.into(),
        SyncState::Failed(Failure::Unreadable) => s().garmin_unreadable.into(),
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
        SyncState::Failed(_) => color::DANGER,
    }
}
