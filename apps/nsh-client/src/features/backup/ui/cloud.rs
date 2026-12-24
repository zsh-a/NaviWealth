use super::overview::failure_copy;
use crate::{
    features::{
        backup::{
            cloud::{self, Action, Usage},
            workflow::{self, Failure, Task},
        },
        settings::ui::kit,
    },
    i18n::{
        catalog::{copy, is_zh},
        s,
    },
    infrastructure::tasks,
    ui::{
        Btn, Type, Typo, byte_size, color, confirm,
        segmented::{Segment, segmented},
    },
};
use nsh_core::{element::NavPage, prelude::*};

fn size(n: Option<u64>) -> String {
    n.map(byte_size)
        .unwrap_or_else(|| copy("Size unknown", "大小未知").into())
}

fn summary(title: String, bytes: Option<u64>) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .p_3()
        .child(
            text(title)
                .flex_1()
                .typo(Type::Body)
                .text_color(color::ink()),
        )
        .child(
            text(size(bytes))
                .typo(Type::Callout)
                .text_color(color::body()),
        )
}

async fn review(action: Action, active: Signal<Option<Action>>) -> Result<Option<String>, Failure> {
    let plan = cloud::preview(action).await?;
    if active.try_get().is_none() {
        return Ok(None);
    }
    let (n, m, bytes) = plan.counts();
    if n + m == 0 {
        return Ok(Some(
            match action {
                Action::Clean { .. } => copy("Nothing to clean up.", "没有可清理的备份或图片。"),
                Action::Organize => copy("No linked photos to move.", "没有可整理的关联图片。"),
            }
            .into(),
        ));
    }
    let confirmed = match action {
        Action::Organize => {
            let description = if is_zh() {
                format!(
                    "将 {m} 张关联图片移入 images 子目录，不会重复上传。旧版应用将无法读取这些图片。"
                )
            } else {
                format!(
                    "Move {m} linked photos into images without uploading again. Older app versions will no longer find them."
                )
            };
            nsh_base::alert_dialog()
                .title(copy("Organize photos?", "整理云端图片？"))
                .description(description)
                .cancel("cancel", s().cancel)
                .action("move", copy("Move", "移动"))
                .show()
                .await
                .is_ok_and(|a| a.action.as_deref() == Some("move"))
        }
        Action::Clean { .. } => {
            let amount = size(bytes);
            let description = if is_zh() {
                format!(
                    "将永久删除 {n} 份备份和 {m} 张不再使用的图片（{amount}）。此操作无法撤销。"
                )
            } else {
                format!(
                    "Permanently delete {n} backups and {m} unused photos ({amount}). This cannot be undone."
                )
            };
            confirm::destructive(
                copy("Clean up cloud storage?", "清理云端空间？"),
                description,
                s().cancel,
                copy("Delete", "删除"),
            )
            .await
        }
    };
    if !confirmed {
        return Ok(None);
    }
    plan.apply().await?;
    Ok(Some(
        match action {
            Action::Organize => copy("Photos organized.", "图片已整理。"),
            Action::Clean { .. } => copy("Cleanup complete.", "云端清理完成。"),
        }
        .into(),
    ))
}

pub(crate) fn page() -> NavPage {
    let usage = signal(None::<Result<Usage, Failure>>);
    let keep = signal(usize::MAX);
    let active = signal(None::<Action>);
    let message = signal(None::<Result<String, Failure>>);
    let load = move || {
        usage.set(None);
        spawn(async move {
            usage.try_set(Some(cloud::usage().await));
        });
    };
    load();
    let start = move |action| {
        message.set(None);
        active.set(Some(action));
        tasks::spawn_app(async move {
            let result = workflow::run(Task::ManageCloud, review(action, active)).await;
            let changed = !matches!(result, Ok(None));
            message.try_set(result.transpose());
            if changed && active.try_get().is_some() {
                usage.try_set(Some(cloud::usage().await));
            }
            active.try_set(None);
        });
    };
    let busy = move || active.get().is_some() || workflow::busy();
    let content = dynamic(move || {
        let data = match usage.get() {
            None => {
                return text(copy("Reading WebDAV folder…", "正在读取 WebDAV 目录…"))
                    .typo(Type::Body)
                    .text_color(color::muted())
                    .into_element();
            }
            Some(Err(e)) => {
                return view()
                    .gap_3()
                    .child(
                        text(failure_copy(e))
                            .typo(Type::Body)
                            .text_color(color::danger()),
                    )
                    .child(
                        Btn::inline()
                            .label(|| copy("Retry", "重试").into())
                            .on_press(load),
                    )
                    .into_element();
            }
            Some(Ok(u)) => u,
        };
        let mut body = kit::groups().child(breakdown(data));
        if data.backups == 0 {
            return body
                .child(
                    text(copy(
                        "Create a backup before managing cloud files.",
                        "创建备份后即可管理云端文件。",
                    ))
                    .typo(Type::Subhead)
                    .text_color(color::muted()),
                )
                .into_element();
        }
        let flat = data.flat;
        if flat > 0 {
            let help = if is_zh() {
                format!("根目录有 {flat} 张图片。将关联图片移入 images 子目录，备份之间仍可共用。")
            } else {
                format!(
                    "{flat} photos in the root folder. Move linked photos into images and keep sharing them across backups."
                )
            };
            let organize = view()
                .p_3()
                .gap_3()
                .child(text(help).typo(Type::Subhead).text_color(color::body()))
                .child(
                    Btn::secondary()
                        .label(|| copy("Review move", "预览整理").into())
                        .busy(move || active.get() == Some(Action::Organize))
                        .disabled(busy)
                        .on_press(move || start(Action::Organize)),
                );
            body = body.child(kit::section(
                || copy("Organize photos", "整理图片"),
                organize,
            ));
        }
        let policy = segmented(
            vec![
                Segment::new(usize::MAX, || copy("All", "全部").into()),
                Segment::new(7, || copy("Last 7", "最近 7 份").into()),
                Segment::new(30, || copy("Last 30", "最近 30 份").into()),
            ],
            move || keep.get(),
            move |v| {
                if !busy() {
                    keep.set(v);
                    message.set(None)
                }
            },
        );
        let help = copy(
            "Always keep the latest backup with photos and archived originals. Preview reads each backup. Nothing is deleted automatically.",
            "始终保留最近一份含图片的备份和已归档原图。预览会读取每份备份，确认后才删除。",
        );
        let cleanup = view()
            .p_3()
            .gap_3()
            .child(policy)
            .child(text(help).typo(Type::Subhead).text_color(color::muted()))
            .child(
                Btn::primary()
                    .label(|| copy("Preview cleanup", "预览清理").into())
                    .busy(move || matches!(active.get(), Some(Action::Clean { .. })))
                    .disabled(busy)
                    .on_press(move || {
                        start(Action::Clean {
                            keep: keep.get_untracked(),
                        })
                    }),
            );
        body.child(kit::section(
            || copy("Backups to keep", "保留备份"),
            cleanup,
        ))
        .into_element()
    });
    let notice = dynamic(move || {
        message.get().map(|result| match result {
            Ok(t) => text(t).typo(Type::Subhead).text_color(color::positive()),
            Err(e) => {
                let description = match e {
                    Failure::Server(405 | 501) => copy(
                        "Your WebDAV server does not support this action.",
                        "WebDAV 服务器不支持此操作。",
                    )
                    .into(),
                    Failure::Server(412) => failure_copy(Failure::UnsafeCleanup),
                    _ => failure_copy(e),
                };
                text(description)
                    .typo(Type::Subhead)
                    .text_color(color::danger())
            }
        })
    });
    kit::page(
        || copy("Cloud storage", "云端空间"),
        kit::groups().child(content).child(notice),
    )
}

fn breakdown(data: Usage) -> impl IntoElement {
    let Usage {
        backups: n,
        photos: m,
        ..
    } = data;
    let total = data
        .snapshot_bytes
        .and_then(|v| v.checked_add(data.image_bytes?));
    let backups = if is_zh() {
        format!("备份 · {n} 份")
    } else {
        format!("Backups · {n}")
    };
    let images = if is_zh() {
        format!("共享图片 · {m} 张")
    } else {
        format!("Shared photos · {m}")
    };
    let rows = view()
        .child(summary(backups, data.snapshot_bytes))
        .child(kit::row_divider())
        .child(summary(images, data.image_bytes))
        .child(kit::row_divider())
        .child(summary(copy("Total", "合计").into(), total));
    kit::section(|| copy("WebDAV usage", "WebDAV 用量"), rows)
}
