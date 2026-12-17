//! Local space is grouped by physical objects. Details and actions expand
//! beside the selected photo instead of turning settings into a gallery.
use super::overview::failure_copy;
use crate::{
    features::{
        backup::{
            storage::{self, Action, Item, Usage},
            workflow::{self, Failure, Status},
        },
        settings::ui::kit,
    },
    i18n::{catalog::copy, s},
    infrastructure::{photos, tasks},
    ui::{Btn, Type, Typo, color, confirm, surface::row_button, toggle::bound_switch},
};
use nsh_core::{element::NavPage, prelude::*};
use std::sync::Arc;

fn size(bytes: u64) -> String {
    for (unit, divisor) in [("GiB", 1 << 30), ("MiB", 1 << 20), ("KiB", 1024)] {
        if bytes >= divisor {
            return format!(
                "{}.{:01} {unit}",
                bytes / divisor,
                bytes % divisor * 10 / divisor
            );
        }
    }
    format!("{bytes} B")
}

#[derive(Clone, Copy)]
struct Page {
    usage: Signal<Option<Arc<Usage>>>,
    busy: Signal<bool>,
    message: Signal<Option<String>>,
    selected: Signal<Option<usize>>,
    limit: Signal<usize>,
    chats: Signal<bool>,
}

impl Page {
    fn disabled(self) -> bool {
        self.busy.get() || workflow::status() == Status::Running
    }

    async fn refresh(self) {
        match storage::scan().await {
            Ok(data) => {
                self.usage.try_set(Some(Arc::new(data)));
            }
            Err(error) => {
                self.message.try_set(Some(failure_copy(error)));
            }
        }
        self.busy.try_set(false);
    }

    fn run(self, items: Vec<photos::Asset>, action: Action) {
        if self.disabled() {
            return;
        }
        self.busy.set(true);
        self.message.set(None);
        tasks::spawn_app(async move {
            if let Err(error) = self.review(items, action).await {
                self.message.try_set(Some(failure_copy(error)));
            }
            self.refresh().await;
        });
    }

    async fn review(self, items: Vec<photos::Asset>, action: Action) -> Result<(), Failure> {
        let items = if action == Action::Download {
            items
        } else {
            let (items, saving) = storage::estimate(items, action).await?;
            if items.is_empty() {
                self.message.try_set(Some(
                    copy(
                        "No significant savings. Small images and fine detail are kept.",
                        "没有可明显缩小的图片，已保留现有画质。",
                    )
                    .into(),
                ));
                return Ok(());
            }
            let (title, desc, label) = if action == Action::Compact {
                (
                    copy("Reduce photo size?", "压缩照片？"),
                    copy(
                        "This permanently reduces detail for all linked records. Keep an independent backup first.",
                        "所有关联记录都将使用压缩后的图片，无法撤销。请先保留独立备份。",
                    ),
                    copy("Compress", "压缩"),
                )
            } else {
                (
                    copy("Keep only previews on this phone?", "本机只保留预览图？"),
                    copy(
                        "Only proceed if you have a separate full backup. After verification, viewing or exporting originals requires WebDAV.",
                        "请确认已另存一份含图片的完整备份。应用会先备份并核对 WebDAV 原图，再释放本机空间。之后查看或导出原图需要联网。",
                    ),
                    copy("Archive", "归档"),
                )
            };
            let prompt = format!(
                "{} {} · {} {}\n\n{desc}",
                copy("Photos:", "图片："),
                items.len(),
                copy("Estimated savings:", "预计释放："),
                size(saving)
            );
            if !confirm::destructive(title, prompt, s().cancel, label).await {
                return Ok(());
            }
            items
        };
        storage::change(items, action).await?;
        self.selected.try_set(None);
        Ok(())
    }
}

fn line(label: &'static str, amount: u64) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .py_2()
        .child(
            text(label)
                .typo(Type::Body)
                .text_color(color::body())
                .flex_1(),
        )
        .child(
            text(size(amount))
                .typo(Type::Amount)
                .text_color(color::ink()),
        )
}

fn note(value: &'static str) -> impl IntoElement {
    text(value).typo(Type::Subhead).text_color(color::muted())
}

fn photo_row(page: Page, index: usize, item: &Item) -> impl IntoElement {
    let asset = item.asset.clone();
    let name = asset.names[0].clone();
    let source = photos::resource(move || Some(name.clone()), photos::MediaSize::Thumbnail);
    let mut tags = vec![];
    if item.chat {
        tags.push(copy("Conversation", "对话"))
    }
    if item.favorite {
        tags.push(copy("Favorite", "收藏"))
    }
    if item.draft {
        tags.push(copy("Draft", "草稿"))
    }
    if asset.archive.is_some() {
        tags.push(copy("Archived", "已归档"))
    }
    let title = item.records.first().cloned().unwrap_or_else(|| {
        if tags.is_empty() {
            s().photo_label.to_owned()
        } else {
            tags.remove(0).to_owned()
        }
    });
    let records = item.records.clone();
    let can_reduce = item.can_compact();
    let can_archive = item.can_archive();
    view()
        .child(
            row_button(move || {
                page.selected
                    .update(|selected| *selected = (*selected != Some(index)).then_some(index))
            })
            .child(
                image(move || source.get().unwrap_or_else(|| "".into()))
                    .w(px(46.0))
                    .h(px(46.0))
                    .rounded(px(10.0))
                    .object_fit(ResizeMode::Cover)
                    .accessibility_elements_hidden(true),
            )
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(text(title).typo(Type::Callout).text_color(color::ink()))
                    .child((!tags.is_empty()).then(|| {
                        text(tags.join(" · "))
                            .typo(Type::Subhead)
                            .text_color(color::muted())
                    })),
            )
            .child(
                text(size(asset.bytes))
                    .typo(Type::Subhead)
                    .text_color(color::body()),
            ),
        )
        .child(when(
            move || page.selected.get() == Some(index),
            move || {
                let name = asset.names[0].clone();
                let detail =
                    photos::resource(move || Some(name.clone()), photos::MediaSize::Detail);
                let action = |label: &'static str, kind| {
                    let image = asset.clone();
                    Btn::secondary()
                        .label(move || label.into())
                        .disabled(move || page.disabled())
                        .on_press(move || page.run(vec![image.clone()], kind))
                };
                let local = asset.archive.is_none();
                view()
                    .gap_2()
                    .p_3()
                    .child(
                        image(move || detail.get().unwrap_or_else(|| "".into()))
                            .w_full()
                            .h(px(200.0))
                            .object_fit(ResizeMode::Contain),
                    )
                    .children(records.iter().skip(1).map(|record| {
                        text(record.clone())
                            .typo(Type::Subhead)
                            .text_color(color::body())
                    }))
                    .child((local && can_reduce).then(|| {
                        action(copy("Review compression", "估算压缩空间"), Action::Compact)
                    }))
                    .child(
                        (local && can_archive && workflow::configured() && cfg!(unix)).then(|| {
                            action(copy("Archive to WebDAV", "归档到 WebDAV"), Action::Archive)
                        }),
                    )
                    .child(
                        (!local).then(|| {
                            action(copy("Download original", "下载原图"), Action::Download)
                        }),
                    )
            },
        ))
}

fn content(page: Page, data: Arc<Usage>) -> impl IntoElement {
    let archived: Vec<_> = data
        .items
        .iter()
        .filter(|i| i.asset.archive.is_some())
        .map(|i| i.asset.clone())
        .collect();
    let count = data.items.len();
    let summary = kit::section(
        || copy("On this phone", "本机存储"),
        view()
            .py_2()
            .px_3()
            .child(
                text(size(data.database + data.images + data.safety))
                    .typo(Type::Lead)
                    .text_color(color::ink()),
            )
            .child(line(
                copy("Images & attachments", "图片与附件"),
                data.images,
            ))
            .child(line(
                copy("Records & conversations", "记录与对话"),
                data.database,
            ))
            .child(line(copy("Recovery copy", "恢复安全副本"), data.safety))
            .child((!archived.is_empty()).then(|| {
                Btn::secondary()
                    .label(|| copy("Download all originals", "下载全部原图").into())
                    .disabled(move || page.disabled())
                    .on_press(move || page.run(archived.clone(), Action::Download))
            })),
    );
    let settings = kit::section(
        || copy("New images", "新图片"),
        view()
            .gap_2()
            .py_3()
            .px_3()
            .child(bound_switch(
                photos::detailed,
                move |v| {
                    if photos::set_detailed(v).is_err() {
                        page.message.set(Some(failure_copy(Failure::Storage)));
                    }
                },
                || copy("Preserve more detail", "保留更多细节").into(),
            ))
            .child(note(copy(
                "Ordinary photos are compressed. Turn this on before capturing fine print.",
                "默认压缩普通照片。拍摄含小字的票据或标签前，可打开此选项。",
            ))),
    );
    let compact: Vec<_> = data
        .items
        .iter()
        .filter(|item| item.can_compact())
        .map(|item| item.asset.clone())
        .collect();
    let archive: Vec<_> = data
        .items
        .iter()
        .filter(|item| item.can_archive() && item.asset.older_than_90_days())
        .map(|item| item.asset.clone())
        .collect();
    let summary = view()
        .gap_2()
        .child(summary)
        .child((compact.len() > 1).then(|| {
            Btn::secondary()
                .label(|| copy("Review meal photo savings", "估算餐食照片压缩空间").into())
                .disabled(move || page.disabled())
                .on_press(move || page.run(compact.clone(), Action::Compact))
        }))
        .child(
            (!archive.is_empty() && cfg!(unix) && workflow::configured()).then(|| {
                Btn::secondary()
                    .label(|| {
                        copy(
                            "Review photos older than 90 days",
                            "查看可归档的 90 天前图片",
                        )
                        .into()
                    })
                    .disabled(move || page.disabled())
                    .on_press(move || page.run(archive.clone(), Action::Archive))
            }),
        );
    let cache = data.cache;
    kit::groups()
        .child(summary)
        .child(settings)
        .child((count > 0).then(|| {
            kit::section(
                || copy("Largest images first", "图片 · 按大小排列"),
                view()
                    .child(bound_switch(
                        move || page.chats.get(),
                        move |v| {
                            page.chats.set(v);
                            page.selected.set(None);
                            page.limit.set(12)
                        },
                        || copy("Conversation only", "仅对话附件").into(),
                    ))
                    .child(dynamic(move || {
                        let chats = page.chats.get();
                        let limit = page.limit.get();
                        let mut items = data
                            .items
                            .iter()
                            .enumerate()
                            .filter(|(_, i)| {
                                !chats || i.chat && i.records.is_empty() && !i.favorite && !i.draft
                            })
                            .peekable();
                        let empty = items.peek().is_none();
                        let rows = view().children(
                            items
                                .by_ref()
                                .take(limit)
                                .map(|(index, item)| photo_row(page, index, item)),
                        );
                        rows.child(
                            empty.then(|| {
                                note(copy("No matching attachments", "没有符合条件的附件"))
                            }),
                        )
                        .child(items.next().map(|_| {
                            Btn::ghost()
                                .label(|| copy("Show more", "显示更多").into())
                                .on_press(move || page.limit.update(|v| *v += 12))
                        }))
                    })),
            )
        }))
        .child(kit::section(
            || copy("Memory", "运行内存"),
            view()
                .px_3()
                .py_2()
                .child(line(copy("Display cache", "图片显示缓存"), cache))
                .child((cache > 0).then(|| {
                    Btn::ghost()
                        .label(|| copy("Clear display cache", "清理显示缓存").into())
                        .on_press(move || {
                            photos::clear_cache();
                            page.usage.update(|v| {
                                if let Some(data) = v {
                                    Arc::make_mut(data).cache = 0;
                                }
                            });
                        })
                })),
        ))
}

pub(crate) fn page() -> NavPage {
    let page = Page {
        usage: signal(None),
        busy: signal(true),
        message: signal(None),
        selected: signal(None),
        limit: signal(12),
        chats: signal(false),
    };
    spawn(async move { page.refresh().await });
    kit::page(
        || copy("Manage storage", "管理存储空间"),
        kit::groups()
            .child(when(
                move || page.message.with(Option::is_some),
                move || {
                    text(move || page.message.get().unwrap_or_default())
                        .typo(Type::Subhead)
                        .text_color(color::caution())
                },
            ))
            .child(dynamic(move || match page.usage.get() {
                Some(data) => content(page, data).into_element(),
                None => view()
                    .child(when(
                        move || !page.busy.get(),
                        move || {
                            Btn::secondary()
                                .label(|| copy("Retry", "重试").into())
                                .on_press(move || {
                                    page.busy.set(true);
                                    page.message.set(None);
                                    spawn(async move { page.refresh().await });
                                })
                        },
                    ))
                    .into_element(),
            })),
    )
}

/// Viewing an archived photo offline always works. Fetching the original
/// requires a deliberate tap, including from the conversation lightbox.
pub(crate) fn original_control(name: impl Fn() -> Option<String> + 'static) -> impl IntoElement {
    let current = computed(name);
    let downloaded = signal(None::<String>);
    let pending = signal(false);
    when(
        move || {
            current
                .get()
                .is_some_and(|n| downloaded.get().as_ref() != Some(&n) && photos::archived(&n))
        },
        move || {
            Btn::tonal()
                .label(|| copy("Download original", "下载原图").into())
                .busy(move || pending.get())
                .disabled(move || pending.get() || workflow::status() == Status::Running)
                .on_press(move || {
                    let Some(name) = current.get_untracked() else {
                        return;
                    };
                    pending.set(true);
                    tasks::spawn_app(async move {
                        match storage::download(name.clone()).await {
                            Ok(()) => {
                                downloaded.try_set(Some(name));
                            }
                            Err(error) => crate::ui::toast::show_toast(failure_copy(error), None),
                        }
                        pending.try_set(false);
                    });
                })
        },
    )
}
