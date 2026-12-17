//! Owner storage management. Backups own the vault, not the gallery or retention policy.
use super::{
    index::{self, Item, Link, Usage},
    jobs::{self, Action, Phase},
    usage,
};
use crate::{
    features::{
        backup::{
            ui::overview::failure_copy,
            workflow::{self, Failure},
        },
        settings::ui::kit,
    },
    i18n::{catalog::copy, s},
    infrastructure::{clock, photos, tasks},
    shell::nav::{self, Route},
    ui::{
        Btn, Icon, Size, Type, Typo, color, confirm, icon,
        segmented::{Segment, segmented},
        surface,
    },
};
use nsh_core::{element::NavPage, prelude::*};
use std::{collections::HashSet, sync::Arc};

pub(crate) mod gallery;
mod original;
pub(crate) use original::original_control;

fn run(items: Vec<Arc<Item>>, action: Action, confirmed: impl FnOnce() + 'static) {
    if untracked(jobs::busy) || items.is_empty() {
        return;
    }
    jobs::begin(Phase::Confirm, items.len());
    tasks::spawn_app(async move {
        if review(&items, action).await {
            confirmed();
            jobs::batch_job(items, action).await;
        }
        jobs::progress().set(None);
    });
}

fn retry() {
    let previous = jobs::report().get_untracked();
    if previous.failure == Some(Failure::ChangedSinceCheck) {
        jobs::load();
        return;
    }
    if let Some(action) = previous.action
        && !previous.pending.is_empty()
    {
        let remaining: HashSet<_> = previous.pending.into_iter().collect();
        let items = usage().with_untracked(|v| {
            v.iter()
                .flat_map(|d| &d.items)
                .filter(|item| remaining.contains(item.id()) && item.eligible(action))
                .cloned()
                .collect::<Vec<_>>()
        });
        if !items.is_empty() {
            run(items, action, || {});
            return;
        }
    }
    jobs::load()
}

fn size(bytes: u64) -> String {
    for (scale, label) in [(1_000_000_000, "GB"), (1_000_000, "MB"), (1000, "KB")] {
        if bytes >= scale {
            let places = if bytes >= 100 * scale {
                1
            } else if bytes >= 10 * scale {
                10
            } else {
                100
            };
            let rounded = (u128::from(bytes) * places + u128::from(scale) / 2) / u128::from(scale);
            let unit = rounded / places;
            let fraction = rounded % places;
            return if fraction == 0 {
                format!("{unit} {label}")
            } else if places == 100 && fraction % 10 != 0 {
                format!("{unit}.{fraction:02} {label}")
            } else {
                format!("{unit}.{} {label}", fraction * 10 / places)
            };
        }
    }
    format!("{bytes} B")
}

fn count(n: usize) -> String {
    format!(
        "{n} {}",
        if n == 1 {
            copy("photo", "张")
        } else {
            copy("photos", "张")
        }
    )
}

pub(crate) fn entry() -> impl IntoElement {
    let total = signal(None);
    // Once Back returns to this page, retain only the space total. Details
    // may contain meal names and thread titles from before a restore.
    effect(move || {
        let visible = matches!(nav::open().last(), Some(Route::BackupSettings));
        if visible
            && jobs::progress().with(|p| {
                p.as_ref()
                    .is_some_and(|p| p.phase == Phase::Analyzing && !p.stopped)
            })
        {
            jobs::stop();
        }
        if visible && jobs::progress().with(Option::is_none) {
            usage().set(None);
            spawn(async move {
                let Some(dir) = photos::folder() else { return };
                let safety = crate::infrastructure::database::safety_dir();
                if let Ok(assets) = index::inventory(dir.clone()).await
                    && let Ok(Ok((db, copy))) = blocking(move || index::sizes(&dir, &safety)).await
                {
                    total.try_set(Some(
                        db + copy + assets.iter().map(|a| a.bytes).sum::<u64>(),
                    ));
                }
            });
        }
    });
    kit::entry_list_row(
        Icon::Photo,
        || copy("Manage storage", "管理存储空间"),
        move || {
            usage()
                .with(|u| u.as_ref().map(|d| d.total()))
                .or_else(|| total.get())
                .map(size)
                .unwrap_or_else(|| copy("Images and records", "图片与记录").into())
        },
        color::muted,
        || nav::push(Route::ManageStorage),
    )
}

fn summary(data: &Usage) -> impl IntoElement {
    let amounts = [data.images, data.database, data.safety];
    let titles = [
        copy("Images & attachments", "图片与附件"),
        copy("Records & conversations", "记录与对话"),
        copy("Recovery copy", "恢复安全副本"),
    ];
    let colors = [
        color::accent(),
        color::ink().opacity(0.64),
        color::line_strong(),
    ];
    let total = data.total();
    surface::group()
        .p_4()
        .gap_3()
        .child(
            text(copy("On this phone", "本机数据占用"))
                .typo(Type::Callout)
                .text_color(color::muted()),
        )
        .child(
            text(size(total))
                .typo(Type::Display)
                .text_color(color::ink()),
        )
        .child(
            view()
                .flex_row()
                .h(px(10.))
                .gap(px(2.))
                .rounded_full()
                .overflow_hidden()
                .mb_2()
                .children((0..3).filter(move |&i| amounts[i] > 0).map(move |i| {
                    view()
                        .h_full()
                        .w(px(0.))
                        .flex_grow(amounts[i] as f32 / total as f32)
                        .bg(colors[i])
                })),
        )
        .children((0..3).map(move |i| {
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(view().size(px(9.)).rounded_full().bg(colors[i]))
                .child(
                    text(titles[i])
                        .typo(Type::Body)
                        .text_color(color::body())
                        .flex_1(),
                )
                .child(
                    text(size(amounts[i]))
                        .typo(Type::Amount)
                        .text_color(color::ink()),
                )
        }))
}

fn show_status() -> bool {
    jobs::progress()
        .with(|p| p.as_ref().map(|p| p.phase != Phase::Confirm))
        .unwrap_or_else(|| jobs::report().with(|r| *r != jobs::Report::default()))
}

fn status() -> impl IntoElement {
    let phase = computed(|| jobs::progress().with(|p| p.as_ref().map(|p| p.phase)));
    dynamic(move || {
        let Some(stage) = phase.get() else {
            let outcome = jobs::report().get();
            if outcome == jobs::Report::default() {
                return view().into_element();
            }
            let mut lines = vec![];
            if outcome.completed > 0 {
                let verb = match outcome.action {
                    Some(Action::Compact) => copy("Optimized", "已优化"),
                    Some(Action::Archive) => copy("Archived", "已归档"),
                    _ => copy("Downloaded", "已取回"),
                };
                lines.push(format!("{verb} {}", count(outcome.completed)));
            }
            if outcome.released > 0 {
                lines.push(format!(
                    "{} {}",
                    copy("Freed", "已释放"),
                    size(outcome.released)
                ));
            }
            if outcome.interrupted {
                lines.push(copy("Stopped", "已停止").into());
            }
            if !outcome.pending.is_empty() {
                lines.push(format!(
                    "{} {}",
                    copy("Remaining:", "剩余"),
                    count(outcome.pending.len())
                ));
            }
            let can_retry = outcome.interrupted || outcome.failure.is_some();
            return view()
                .gap_2()
                .child((!lines.is_empty()).then(|| {
                    text(lines.join(" · "))
                        .typo(Type::Callout)
                        .text_color(color::accent_ink())
                }))
                .child(outcome.failure.map(|e| {
                    text(match e {
                        Failure::ChangedSinceCheck => copy(
                            "The photo changed. Refresh and try again.",
                            "图片已变化，请重新扫描。",
                        )
                        .to_owned(),
                        Failure::PhotoRead => copy(
                            "Some photos could not be read. Check the originals and retry.",
                            "部分图片无法读取，请检查原图后重试。",
                        )
                        .to_owned(),
                        _ => failure_copy(e),
                    })
                    .typo(Type::Subhead)
                    .text_color(color::danger())
                }))
                .child(can_retry.then(|| {
                    Btn::tonal()
                        .label(move || {
                            if outcome.interrupted {
                                copy("Resume", "继续").into()
                            } else {
                                copy("Retry", "重试").into()
                            }
                        })
                        .on_press(retry)
                }))
                .into_element();
        };
        let label = match stage {
            Phase::Reading => copy("Checking storage…", "正在统计空间…"),
            Phase::Analyzing => copy("Analyzing photos", "正在分析图片"),
            Phase::Confirm => return view().into_element(),
            Phase::Backup => copy("Backing up originals…", "正在备份原图…"),
            Phase::Work(Action::Compact) => copy("Optimizing photos", "正在优化图片"),
            Phase::Work(Action::Archive) => copy("Verifying & archiving", "正在核验并归档"),
            Phase::Work(Action::Download) => copy("Downloading originals", "正在取回原图"),
        };
        view()
            .gap_2()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(move || {
                            jobs::progress().with(|p| match p {
                                Some(p) if p.stopped => {
                                    copy("Stopping after this step…", "当前步骤完成后停止…").into()
                                }
                                Some(p) if p.total > 0 && stage != Phase::Backup => {
                                    format!("{label}  {} / {}", p.done, p.total)
                                }
                                _ => label.to_owned(),
                            })
                        })
                        .typo(Type::Callout)
                        .text_color(color::body())
                        .flex_1(),
                    )
                    .child((stage != Phase::Reading).then(|| {
                        Btn::ghost()
                            .size(Size::Small)
                            .label(|| copy("Stop", "停止").into())
                            .on_press(jobs::stop)
                    })),
            )
            .child(matches!(stage, Phase::Analyzing | Phase::Work(_)).then(|| {
                view()
                    .h(px(5.))
                    .rounded_full()
                    .overflow_hidden()
                    .bg(color::track())
                    .child(view().h_full().bg(color::accent()).w(move || {
                        relative(jobs::progress().with(|p| {
                            p.as_ref()
                                .map_or(0., |p| p.done as f32 / p.total.max(1) as f32)
                        }))
                    }))
            }))
            .into_element()
    })
}

fn action_label(action: Action) -> &'static str {
    match action {
        Action::Compact => copy("Optimize", "优化"),
        Action::Archive => copy("Archive", "归档"),
        Action::Download => copy("Download", "取回"),
    }
}

fn estimate(items: &[Arc<Item>], action: Action) -> String {
    let amount: Option<u64> = items.iter().map(|i| i.amount(action)).sum();
    let n = count(items.len());
    match (action, amount) {
        (Action::Download, Some(bytes)) => {
            format!("{n} · {} {}", copy("Needs", "需新增"), size(bytes))
        }
        (_, Some(bytes)) => format!("{n} · {} {}", copy("Save about", "预计释放"), size(bytes)),
        (_, None) => n,
    }
}

async fn review(items: &[Arc<Item>], action: Action) -> bool {
    if action == Action::Download && items.len() == 1 {
        return true;
    }
    let (title, detail) = match action {
        Action::Compact => (
            copy("Optimize photo size?", "优化照片大小？"),
            copy(
                "This permanently reduces detail for all linked records. Keep a separate backup first.",
                "所有关联记录都将使用优化后的图片，无法撤销。请先保留独立备份。",
            ),
        ),
        Action::Archive => (
            copy("Keep only previews on this phone?", "本机只保留预览图？"),
            copy(
                "Keep a separate full backup first. Originals are backed up and verified before replacement. Viewing or exporting originals will require WebDAV.",
                "请先另存一份完整备份。应用会备份并核验 WebDAV 原图，再释放本机空间。之后查看或导出原图需要联网。",
            ),
        ),
        Action::Download => (
            copy("Download originals?", "取回原图？"),
            copy(
                "Originals will replace local previews. Check available space and your connection.",
                "原图将替换本机预览，请确认网络和可用空间。",
            ),
        ),
    };
    let mut prompt = estimate(items, action);
    if action != Action::Download {
        let current = items.iter().map(|i| i.asset.bytes).sum::<u64>();
        let savings = items.iter().filter_map(|i| i.amount(action)).sum::<u64>();
        prompt.push_str(&format!(
            "\n{} → {}",
            size(current),
            size(current.saturating_sub(savings))
        ));
    }
    prompt.push_str(&format!("\n\n{detail}"));
    if action == Action::Download {
        nsh_base::alert_dialog()
            .title(title)
            .description(prompt)
            .cancel("cancel", s().cancel)
            .action("save", action_label(action))
            .show()
            .await
            .is_ok_and(|a| a.action.as_deref() == Some("save"))
    } else {
        confirm::destructive(title, prompt, s().cancel, action_label(action)).await
    }
}

fn suggestion(items: Vec<Arc<Item>>, action: Action) -> impl IntoElement {
    let (title, glyph) = match action {
        Action::Compact => (copy("Optimize photo size", "优化照片大小"), Icon::Photo),
        Action::Archive => (
            copy("Archive older photos", "归档历史图片"),
            Icon::CloudLock,
        ),
        Action::Download => (
            copy("Download all originals", "下载全部原图"),
            Icon::Archive,
        ),
    };
    let detail = estimate(&items, action);
    surface::row_button(move || run(items.clone(), action, || {}))
        .disabled(jobs::busy)
        .child(icon(glyph, 20., color::accent()))
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .gap_1()
                .child(text(title).typo(Type::Callout).text_color(color::ink()))
                .child(text(detail).typo(Type::Subhead).text_color(color::muted())),
        )
        .child(icon(Icon::ChevronRight, 16., color::muted()))
}

fn home(data: Arc<Usage>, days: Signal<i32>) -> impl IntoElement {
    let n = data.items.len();
    let archived: Vec<_> = data.originals().cloned().collect();
    let saved: Option<u64> = archived.iter().map(|i| i.amount(Action::Download)).sum();
    let archives = archived.len();
    let library = kit::section(
        || copy("Photo library", "图片管理"),
        view()
            .child(kit::entry_list_row(
                Icon::Photo,
                || copy("All photos", "全部图片"),
                move || count(n),
                color::muted,
                || nav::push(Route::PhotoLibrary { archived: false }),
            ))
            .child((archives > 0).then(|| {
                view().child(kit::row_divider()).child(kit::entry_list_row(
                    Icon::Archive,
                    || copy("Archived", "已归档"),
                    move || count(archives),
                    color::muted,
                    || nav::push(Route::PhotoLibrary { archived: true }),
                ))
            })),
    );
    let summary = summary(&data);
    kit::groups()
        .child(summary)
        .child((n > 0).then_some(library))
        .child(dynamic(move || {
            let configured = workflow::configured() && cfg!(unix);
            let today = clock::today();
            let range = days.get();
            let mut compact = vec![];
            let mut archive = vec![];
            let mut can_archive = false;
            for item in &data.items {
                if configured && item.eligible(Action::Archive) && item.old_enough(today, 30) {
                    can_archive = true;
                }
                if configured && item.eligible(Action::Archive) && item.old_enough(today, range) {
                    archive.push(item.clone());
                } else if item.eligible(Action::Compact) {
                    compact.push(item.clone())
                }
            }
            if compact.is_empty() && !can_archive {
                return None;
            }
            Some(kit::section(
                || copy("Free up space", "空间优化"),
                view()
                    .child(can_archive.then(|| {
                        view()
                            .p_3()
                            .gap_2()
                            .child(
                                text(copy("Archive photos unused for", "归档范围 · 距上次使用"))
                                    .typo(Type::Subhead)
                                    .text_color(color::muted()),
                            )
                            .child(segmented(
                                vec![
                                    Segment::new(30, || copy("30 days", "30 天").into()),
                                    Segment::new(90, || copy("90 days", "90 天").into()),
                                    Segment::new(180, || copy("180 days", "180 天").into()),
                                    Segment::new(365, || copy("1 year", "1 年").into()),
                                ],
                                move || days.get(),
                                move |v| days.set(v),
                            ))
                    }))
                    .child((can_archive && archive.is_empty()).then(|| {
                        text(copy("No photos in this range.", "此范围内暂无可归档图片。"))
                            .px_3()
                            .pb_3()
                            .typo(Type::Subhead)
                            .text_color(color::muted())
                    }))
                    .child((!archive.is_empty()).then(|| suggestion(archive, Action::Archive)))
                    .child((!compact.is_empty()).then(|| suggestion(compact, Action::Compact))),
            ))
        }))
        .child((archives > 0).then(|| {
            kit::section(
                || copy("WebDAV originals", "WebDAV 原图"),
                view()
                    .child(saved.map(|amount| {
                        text(format!(
                            "{} {} · {} {}",
                            copy("Full originals on device:", "本机完整原图"),
                            count(n - archives),
                            copy("Saved", "已节省"),
                            size(amount)
                        ))
                        .typo(Type::Callout)
                        .text_color(color::accent_ink())
                        .px_4()
                        .pt_3()
                    }))
                    .child(suggestion(archived, Action::Download)),
            )
        }))
}

pub(crate) fn page() -> NavPage {
    let days = signal(90);
    spawn(async { jobs::load() });
    kit::page(
        || copy("Storage", "存储空间"),
        kit::groups()
            .child(when(show_status, status))
            .child(dynamic(move || {
                usage()
                    .get()
                    .map(|data| untracked(|| home(data, days).into_element()))
            }))
            .child(kit::section(
                || copy("New photo quality", "新图片质量"),
                view()
                    .gap_2()
                    .p_3()
                    .child(segmented(
                        vec![
                            Segment::new(false, || copy("Standard", "标准").into()),
                            Segment::new(true, || copy("High detail", "高清").into()),
                        ],
                        photos::detailed,
                        |v| {
                            if photos::set_detailed(v).is_err() {
                                crate::ui::toast::show_toast(failure_copy(Failure::Storage), None);
                            }
                        },
                    ))
                    .child(
                        text(|| {
                            if photos::detailed() {
                                copy(
                                    "Keep more detail in labels and receipts.",
                                    "保留更多票据和标签细节，仅影响新图片。",
                                )
                            } else {
                                copy(
                                    "Optimize photos while protecting text and screenshots.",
                                    "自动优化普通照片，优先保留文字与截图细节。",
                                )
                            }
                        })
                        .typo(Type::Subhead)
                        .text_color(color::muted()),
                    ),
            )),
    )
}
