//! The owner chooses an APK, then separately opens Android's installer.
use nsh_core::{
    element::{ImageSrc, NavPage},
    prelude::*,
};

use crate::{
    i18n::{catalog::copy, s},
    infrastructure::clock,
    platform::{updates, updates::Check},
    shell::{
        components::parts::task_footer,
        nav::{self, Route},
    },
    ui::{Btn, Icon, Type, Typo, color, feedback::spinner, icon, motion, surface},
};

fn title() -> &'static str {
    copy("Version & updates", "版本与更新")
}

pub(crate) fn updates_row() -> impl IntoElement {
    super::overview::entry_list_row(Icon::Refresh, title, summary, tint, || {
        nav::push(Route::UpdateSettings)
    })
}

fn summary() -> String {
    match updates::status() {
        Check::Idle if updates::latest().is_some() => copy("Update available", "有新版本").into(),
        Check::Idle => format!("v{}", updates::current()),
        Check::Downloading(Some(percent)) => {
            format!("{} {percent}%", status_label(Check::Downloading(None)))
        }
        status => status_label(status).into(),
    }
}

fn status_label(status: Check) -> &'static str {
    match status {
        Check::Idle => copy("Up to date", "已是最新版本"),
        Check::Running => copy("Checking for updates", "正在检查更新"),
        Check::Failed => copy("Check failed", "检查失败"),
        Check::Downloading(_) => copy("Downloading", "正在下载"),
        Check::Cancelling => copy("Cancelling", "正在取消"),
        Check::DownloadFailed => copy("Download or verification failed", "下载或校验失败"),
        Check::Ready => copy("Ready to install", "待安装"),
        Check::Installing => copy("Opening installer", "正在打开安装程序"),
        Check::PermissionRequired => copy("Install permission needed", "需要安装权限"),
        Check::InstallFailed => copy("Could not open installer", "无法打开安装程序"),
    }
}

fn tint() -> AdaptiveColor {
    match updates::status() {
        Check::Failed | Check::DownloadFailed | Check::InstallFailed => color::danger(),
        Check::PermissionRequired => color::caution(),
        Check::Ready => color::positive(),
        Check::Idle if updates::latest().is_none() => color::muted(),
        _ => color::accent(),
    }
}

pub(crate) fn updates_page() -> NavPage {
    // Keep the download action and the indicator mounted as bytes arrive.
    let phase = computed(|| match updates::status() {
        Check::Downloading(_) => Check::Downloading(None),
        status => status,
    });
    let last_check = computed(updates::checked_at_ms);
    let offer = computed(updates::latest);
    let has_offer = move || offer.with(Option::is_some);
    let show_action = move || {
        updates::enabled() && has_offer() && !matches!(phase.get(), Check::Running | Check::Failed)
    };
    let body = view()
        .gap_6()
        .child(brand())
        .child(dynamic(move || {
            let status = phase.get();
            let enabled = updates::enabled();
            let available = has_offer();
            let checked = last_check.get();
            if enabled && status == Check::Idle && available {
                return None;
            }
            Some(untracked(|| {
                status_view(enabled, status, checked, available).into_element()
            }))
        }))
        .child(dynamic(move || {
            let release = offer.get()?;
            Some(untracked(|| release_view(release).into_element()))
        }));
    super::kit::form_page(
        title,
        nav::pop,
        body,
        when(show_action, move || {
            task_footer(dynamic(move || {
                let status = phase.get();
                Some(untracked(|| action(status).into_element()))
            }))
        }),
    )
}

fn brand() -> View {
    view()
        .items_center()
        .pt_5()
        .gap_1()
        .child(
            view()
                .size(px(84.))
                .rounded(px(20.))
                .overflow_hidden()
                .mb_3()
                .child(
                    svg(ImageSrc::svg_markup(include_str!(
                        "../../../../brand/icon-leaf.svg"
                    )))
                    .size(px(84.))
                    .accessibility_elements_hidden(true),
                ),
        )
        .child(
            text("NaviWealth")
                .typo(Type::LargeTitle)
                .text_color(color::ink())
                .text_center(),
        )
        .child(
            text(format!("v{}", updates::current()))
                .typo(Type::Body)
                .tabular_nums()
                .text_color(color::muted()),
        )
}

fn status_view(enabled: bool, status: Check, checked: Option<i64>, available: bool) -> View {
    let mut body = view().items_center().gap_2();
    if !enabled {
        return body.child(
            text(copy(
                "Update checks are unavailable in this build.",
                "当前构建不支持检查更新。",
            ))
            .typo(Type::Subhead)
            .text_color(color::muted())
            .text_center(),
        );
    }
    if status != Check::Idle || checked.is_some() {
        let mark = match status {
            Check::Idle | Check::Ready => {
                Some(icon(Icon::Check, 20., color::positive()).into_element())
            }
            Check::Downloading(_) => None,
            Check::Running | Check::Cancelling | Check::Installing => {
                Some(spinner(18., color::accent()).into_element())
            }
            _ => Some(icon(Icon::Alert, 18., tint()).into_element()),
        };
        body = body.child(
            view()
                .flex_row()
                .items_center()
                .justify_center()
                .gap_2()
                .child(mark)
                .child(
                    text(status_label(status))
                        .typo(Type::Headline)
                        .text_color(color::ink())
                        .text_center()
                        .flex_shrink_1(),
                ),
        );
    }
    if matches!(status, Check::Downloading(_)) {
        body = body.child(download_progress());
    }
    if status == Check::PermissionRequired {
        body = body.child(
            text(copy(
                "Allow NaviWealth to install apps in Android settings.",
                "请在系统设置中允许 NaviWealth 安装应用。",
            ))
            .typo(Type::Subhead)
            .text_center()
            .text_color(color::muted()),
        );
    }
    if matches!(status, Check::Idle | Check::Failed) {
        if let Some(ms) = checked {
            let date = s().day_title(clock::day_of(ms), clock::today());
            let when = format!("{date} {}", clock::time_label(ms));
            body = body.child(
                text(s().update_checked_at(&when))
                    .typo(Type::Subhead)
                    .text_color(color::muted())
                    .text_center(),
            );
        }
        if status == Check::Failed && available {
            body = body.child(
                text(copy(
                    "Showing the last known update.",
                    "下方为上次检查发现的版本。",
                ))
                .typo(Type::Subhead)
                .text_color(color::muted())
                .text_center(),
            );
        }
        body = body.child(
            Btn::link()
                .label(move || {
                    if status == Check::Failed {
                        copy("Check again", "重新检查").into()
                    } else {
                        s().update_check.into()
                    }
                })
                .on_press(|| updates::check(true)),
        );
    }
    body
}

fn percent() -> Option<u16> {
    match updates::status() {
        Check::Downloading(value) => value,
        _ => None,
    }
}

fn download_progress() -> impl IntoElement {
    view()
        .w_full()
        .items_center()
        .child(when(
            || percent().is_none(),
            || spinner(20., color::accent()),
        ))
        .child(when(
            || percent().is_some(),
            || {
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .px_2()
                    .child(
                        view().flex_1().child(
                            nsh_base::progress()
                                .accessibility_label(|| {
                                    Some(copy("Download progress", "下载进度").into())
                                })
                                .value(|| f32::from(percent().unwrap_or_default()))
                                .track_style(|s| {
                                    s.h(px(6.))
                                        .rounded_full()
                                        .bg(color::line())
                                        .overflow_hidden()
                                })
                                .indicator_style(|s| {
                                    s.h(px(6.))
                                        .rounded_full()
                                        .bg(color::accent())
                                        .transition_all()
                                        .duration(if reduce_motion() { 0. } else { motion::FAST })
                                }),
                        ),
                    )
                    .child(
                        text(|| format!("{}%", percent().unwrap_or_default()))
                            .typo(Type::Subhead)
                            .tabular_nums()
                            .text_color(color::ink()),
                    )
            },
        ))
}

fn release_view(release: updates::Release) -> View {
    let mut card = surface::group_face().py_4().gap_3().child(
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                text(copy("New version", "新版本"))
                    .typo(Type::Headline)
                    .text_color(color::ink())
                    .flex_1(),
            )
            .child(
                text(format!("v{}", release.version))
                    .typo(Type::Headline)
                    .tabular_nums()
                    .text_color(color::accent()),
            ),
    );
    if let Some(notes) = release.notes.filter(|s| !s.trim().is_empty()) {
        card = card
            .child(surface::hairline(0.))
            .child(release_notes(&notes));
    }
    card
}

fn release_notes(notes: &str) -> View {
    let expanded = signal(false);
    let full = notes
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
                format!("•  {item}")
            } else {
                line.strip_prefix("## ")
                    .or_else(|| line.strip_prefix("# "))
                    .unwrap_or(line)
                    .to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    let mut preview = full.split("\n\n").take(3).collect::<Vec<_>>().join("\n\n");
    if let Some((end, _)) = preview.char_indices().nth(220) {
        preview.truncate(end);
        preview.push('…');
    }
    let long = preview != full;
    let mut body = view().gap_2().child(
        text(move || {
            if expanded.get() {
                full.clone()
            } else {
                preview.clone()
            }
        })
        .typo(Type::Body)
        .text_color(color::ink()),
    );
    if long {
        body = body.child(surface::disclosure(expanded, move || {
            if expanded.get() {
                copy("Show less", "收起").into()
            } else {
                copy("Show all", "展开全部").into()
            }
        }));
    }
    body
}

fn action(status: Check) -> impl IntoElement {
    if matches!(status, Check::Downloading(_) | Check::Cancelling) {
        return Btn::ghost()
            .label(|| copy("Cancel download", "取消下载").into())
            .disabled(move || status == Check::Cancelling)
            .on_press(updates::cancel);
    }
    let (label, press): (_, fn()) = match status {
        Check::Ready | Check::Installing => (copy("Install now", "立即安装"), updates::install),
        Check::PermissionRequired => (copy("Open settings", "前往设置"), updates::install),
        Check::InstallFailed => (copy("Retry installation", "重新安装"), updates::install),
        Check::DownloadFailed => (copy("Retry download", "重新下载"), updates::download),
        _ => (copy("Download update", "下载更新"), updates::download),
    };
    Btn::primary()
        .label(move || label.into())
        .disabled(move || status == Check::Installing)
        .on_press(press)
}
