//! Download only on request and hand verified APKs to the system installer.
use nsh_core::prelude::*;

use crate::{
    i18n::{catalog::copy, s},
    infrastructure::clock,
    platform::{updates, updates::Check},
    shell::{nav, nav::Route},
    ui::{Btn, Icon, Size, Type, Typo, color, field::note},
};

pub(crate) fn updates_row() -> impl IntoElement {
    crate::features::settings::ui::overview::entry_list_row(
        Icon::Refresh,
        || copy("Version & updates", "版本与更新"),
        summary,
        tint,
        || nav::push(Route::UpdateSettings),
    )
}

pub(crate) fn updates_page() -> nsh_core::element::NavPage {
    crate::features::settings::ui::kit::page(
        || copy("Version & updates", "版本与更新"),
        view()
            .gap_4()
            .child(
                view()
                    .px_2()
                    .gap_1()
                    .child(
                        text("NaviWealth")
                            .typo(Type::Headline)
                            .text_color(color::muted()),
                    )
                    .child(
                        text(|| format!("v{}", updates::current()))
                            .typo(Type::LargeTitle)
                            .tabular_nums()
                            .text_color(color::ink()),
                    ),
            )
            .child(update_controls()),
    )
}

fn update_controls() -> impl IntoElement {
    // Progress updates should not remount the button under a finger.
    let offer = computed(updates::latest);
    view()
        .px_2()
        .gap_3()
        .child(dynamic(move || {
            let Some(release) = offer.get() else {
                return (updates::status() == Check::Idle
                    && updates::checked_at_ms().is_some()
                    && updates::enabled())
                .then(|| {
                    text(|| copy("Up to date", "已是最新版本"))
                        .typo(Type::Headline)
                        .text_color(color::ink())
                        .into_element()
                });
            };
            let version = release.version;
            let notes = release.notes.filter(|notes| !notes.trim().is_empty());
            Some(
                view()
                    .gap_1()
                    .child(
                        text(move || s().update_found(&version))
                            .typo(Type::Headline)
                            .text_color(color::caution()),
                    )
                    .child(notes.map(|notes| {
                        text(notes)
                            .typo(Type::Subhead)
                            .text_color(color::muted())
                            .number_of_lines(6)
                    }))
                    .child(when(updates::enabled, update_action))
                    .into_element(),
            )
        }))
        .child(when(
            || updates::checked_at_ms().is_none() && updates::enabled(),
            || {
                text(|| s().update_never)
                    .typo(Type::Caption)
                    .text_color(color::muted())
            },
        ))
        .child(when(
            move || updates::checked_at_ms().is_some(),
            || {
                text(|| {
                    let checked = updates::checked_at_ms().unwrap_or_default();
                    let when = format!(
                        "{} {}",
                        s().long_date(clock::day_of(checked)),
                        clock::time_label(checked),
                    );
                    s().update_checked_at(&when)
                })
                .typo(Type::Caption)
                .text_color(color::muted())
            },
        ))
        .child(when(updates::enabled, || {
            Btn::tonal()
                .size(Size::Small)
                .icon(Icon::Refresh)
                .label(|| s().update_check.into())
                .busy(|| updates::status() == Check::Running)
                .disabled(updates::busy)
                .on_press(|| updates::check(true))
                .self_start()
        }))
        .child(note(
            move || {
                Some(if !updates::enabled() {
                    copy(
                        "Update checks are unavailable in this build.",
                        "当前构建不支持检查更新。",
                    )
                    .into()
                } else {
                    match updates::status() {
                        Check::Failed => s().update_failed.into(),
                        Check::PermissionRequired => copy(
                            "Allow installs from NaviWealth in Android settings, then try again.",
                            "请在系统设置中允许 NaviWealth 安装应用，然后重试。",
                        )
                        .into(),
                        Check::InstallFailed => copy(
                            "Could not open the installer. Try again or check for updates.",
                            "无法打开安装程序，请重试或重新检查更新。",
                        )
                        .into(),
                        Check::DownloadFailed => copy(
                            "Download or verification failed. Try again.",
                            "下载或校验失败，请重试。",
                        )
                        .into(),
                        _ => return None,
                    }
                })
            },
            || {
                matches!(
                    updates::status(),
                    Check::Failed | Check::DownloadFailed | Check::InstallFailed
                )
            },
        ))
}

fn update_action() -> impl IntoElement {
    Btn::primary()
        .label(|| match updates::status() {
            Check::Downloading(Some(percent)) => {
                format!("{percent}% · {}", copy("Cancel download", "取消下载")).into()
            }
            Check::Downloading(None) | Check::Cancelling => {
                copy("Cancel download", "取消下载").into()
            }
            Check::Ready | Check::Installing | Check::PermissionRequired | Check::InstallFailed => {
                copy("Install update", "安装更新").into()
            }
            _ => copy("Download update", "下载更新").into(),
        })
        .busy(|| matches!(updates::status(), Check::Installing | Check::Cancelling))
        .disabled(|| updates::status() == Check::Running)
        .on_press(|| match updates::status() {
            Check::Downloading(_) => updates::cancel(),
            Check::Ready | Check::PermissionRequired | Check::InstallFailed => updates::install(),
            _ => updates::download(),
        })
        .self_start()
}

/// The row's summary: what the owner needs at a glance.
fn summary() -> String {
    let current = updates::current();
    if updates::status() == Check::Failed {
        return format!("v{current} · {}", s().update_failed);
    }
    match updates::latest() {
        Some(release) => {
            format!("v{current} · {}", s().update_found(&release.version))
        }
        None => format!("v{current}"),
    }
}

fn tint() -> AdaptiveColor {
    if updates::status() == Check::Failed {
        return color::danger();
    }
    match updates::latest() {
        Some(_) => color::caution(),
        None => color::muted(),
    }
}
