//! Local attachments never enter a model request through this editor.
use crate::features::records::attachments;
use crate::{
    i18n::{catalog::copy, s},
    infrastructure::{
        clock,
        photos::{self, MediaSize},
        tasks,
    },
    ui::{Btn, Icon, IconBtn, Type, Typo, color, icon, theme::radius},
};
use nsh_base::button;
use nsh_core::{picker::PickRequest, prelude::*};

pub fn preview(files: Vec<String>, height: f32) -> impl IntoElement {
    view().mt_2().child(grid(files, height, true, None))
}

fn grid(
    files: Vec<String>,
    height: f32,
    compact: bool,
    editing: Option<Signal<Vec<String>>>,
) -> impl IntoElement {
    let count = files.len();
    let cursor = signal(None::<usize>);
    let shown = if compact { count.min(3) } else { count };
    let columns = if editing.is_some() { 2 } else { 3 };
    let rows = (0..shown)
        .step_by(columns)
        .map(|start| {
            let end = shown.min(start + columns);
            view()
                .flex_row()
                .gap_1()
                .children((start..end).map(|i| {
                    let name = files[i].clone();
                    let size = if count == 1 {
                        MediaSize::Card
                    } else {
                        MediaSize::Thumbnail
                    };
                    let source = photos::resource(move || Some(name.clone()), size);
                    let extra = if i + 1 == shown { count - shown } else { 0 };
                    let tile = button()
                        .test_id("record-photo-frame")
                        .accessibility_label(move || {
                            Some(format!("{} {}/{}", copy("Photo", "照片"), i + 1, count).into())
                        })
                        .on_press(move || cursor.set(Some(i)))
                        .h(px(height))
                        .w_full()
                        .rounded(px(radius::THUMB))
                        .overflow_hidden()
                        .bg(color::photo_well())
                        .items_center()
                        .justify_center()
                        .child(
                            when(
                                move || source.with(Option::is_some),
                                move || {
                                    image(move || source.get().unwrap_or_else(|| "".into()))
                                        .test_id("extension-record-photo")
                                        .size_full()
                                        .object_fit(ResizeMode::Cover)
                                        .accessibility_elements_hidden(true)
                                },
                            )
                            .otherwise(|| icon(Icon::Photo, 20., color::muted())),
                        )
                        .child(when(
                            move || extra > 0,
                            move || {
                                view()
                                    .absolute()
                                    .inset_0()
                                    .items_center()
                                    .justify_center()
                                    .bg(color::media_scrim().opacity(0.55))
                                    .child(
                                        text(format!("+{extra}"))
                                            .typo(Type::Body)
                                            .text_color(rgb(0xffffff)),
                                    )
                            },
                        ));
                    let cell = view().flex_1().child(tile);
                    if let Some(list) = editing {
                        cell.child(
                            view()
                                .flex_row()
                                .justify_between()
                                .child(
                                    IconBtn::new(Icon::ChevronLeft, || {
                                        copy("Move earlier", "前移").into()
                                    })
                                    .disabled(move || i == 0)
                                    .on_press(move || list.update(|v| v.swap(i, i - 1))),
                                )
                                .child(
                                    IconBtn::new(Icon::Trash, || {
                                        copy("Remove photo", "移除照片").into()
                                    })
                                    .on_press(move || {
                                        list.update(|v| {
                                            v.remove(i);
                                        })
                                    }),
                                )
                                .child(
                                    IconBtn::new(Icon::ChevronRight, || {
                                        copy("Move later", "后移").into()
                                    })
                                    .disabled(move || i + 1 == count)
                                    .on_press(move || list.update(|v| v.swap(i, i + 1))),
                                ),
                        )
                    } else {
                        cell
                    }
                }))
                .children((end - start..shown.min(columns)).map(|_| view().flex_1()))
        })
        .collect::<Vec<_>>();
    let files = stored(files);
    view().gap_1().children(rows).child(when(
        move || cursor.with(Option::is_some),
        move || {
            let zoom = signal(1.);
            let step = move |delta: isize| {
                zoom.set(1.);
                cursor.update(|pos| {
                    if let Some(i) = pos {
                        *i = i.saturating_add_signed(delta).min(count - 1)
                    }
                })
            };
            let index = move || cursor.get().unwrap_or_default();
            nsh_base::sheet()
                .open(move || Some(cursor.with(Option::is_some)))
                .on_open_change(move |event: &nsh_base::SheetEvent| {
                    if matches!(event, nsh_base::SheetEvent::OpenChange(false, _)) {
                        cursor.set(None)
                    }
                })
                .popup_style(|s| s.bg(color::canvas()))
                .child(
                    view()
                        .test_id("record-viewer")
                        .w_full()
                        .h(|| window().height)
                        .pt_safe_area_plus(px(8.))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    IconBtn::new(Icon::ChevronLeft, || {
                                        copy("Previous photo", "上一张").into()
                                    })
                                    .disabled(move || index() == 0)
                                    .on_press(move || step(-1)),
                                )
                                .child(
                                    text(move || format!("{} / {count}", index() + 1))
                                        .typo(Type::Callout),
                                )
                                .child(
                                    IconBtn::new(Icon::ChevronRight, || {
                                        copy("Next photo", "下一张").into()
                                    })
                                    .disabled(move || index() + 1 == count)
                                    .on_press(move || step(1)),
                                )
                                .child(
                                    IconBtn::new(Icon::Close, || s().close.into())
                                        .on_press(move || cursor.set(None)),
                                ),
                        )
                        .child(
                            view()
                                .flex_1()
                                .on_pan_end(move |e: &nsh_core::element::PanEvent| {
                                    let dx = e.translation.x.0;
                                    if !e.cancelled
                                        && zoom.get_untracked() <= 1.01
                                        && dx.abs() > 48.
                                        && dx.abs() > e.translation.y.0.abs() * 1.6
                                    {
                                        step(if dx < 0. { 1 } else { -1 })
                                    }
                                })
                                .child(dynamic(move || {
                                    let name = files.with(|v| v[index()].clone());
                                    let source = photos::resource(
                                        move || Some(name.clone()),
                                        MediaSize::Original,
                                    );
                                    scroll()
                                        .zoom_range(1., 5.)
                                        .center_content(true)
                                        .flex_1()
                                        .on_scroll(move |e: &nsh_core::element::ScrollEvent| {
                                            zoom.set(e.zoom_scale)
                                        })
                                        .child(dynamic(move || {
                                            let Some(src) = source.get() else {
                                                return icon(Icon::Photo, 32., color::muted())
                                                    .into_element();
                                            };
                                            image(move || src.clone())
                                                .w(|| window().width)
                                                .h(|| px((window().height.0 - 150.).max(100.)))
                                                .object_fit(ResizeMode::Contain)
                                                .label(|| copy("Photo", "照片"))
                                                .into_element()
                                        }))
                                        .into_element()
                                })),
                        )
                        .child(crate::features::storage::ui::original_control(move || {
                            files.with(|v| v.get(index()).cloned())
                        })),
                )
        },
    ))
}

pub fn editor(kind: &'static str, id: String) -> impl IntoElement {
    let id = stored(id);
    dynamic(move || {
        let before = attachments::current(kind, &id.get());
        let list = signal(before.clone());
        let before = stored(before);
        let editing = signal(false);
        let busy = signal(false);
        let error = signal(None::<String>);
        let gallery = dynamic(move || {
            let files = list.get();
            if files.is_empty() {
                return view().h(px(0.)).into_element();
            }
            let height = if files.len() == 1 { 184. } else { 100. };
            grid(files, height, false, editing.get().then_some(list)).into_element()
        });
        let add = Btn::ghost()
            .icon(Icon::Plus)
            .label(|| copy("Add photos", "添加照片").into())
            .disabled(move || busy.get())
            .on_press(move || {
                busy.set(true);
                error.set(None);
                tasks::spawn_app(async move {
                    let mut added = Vec::new();
                    for file in pick_images(PickRequest::new(true, 0)).await {
                        let upload = photos::capture(file.data.to_vec()).await;
                        if busy.try_get() != Some(true) {
                            return;
                        }
                        static NEXT: std::sync::atomic::AtomicU64 =
                            std::sync::atomic::AtomicU64::new(0);
                        let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let stem = format!("record-{}-{serial}", clock::now_ms());
                        match upload.and_then(|u| u.save(&stem).ok()) {
                            Some(name) => added.push(name),
                            None => error.set(Some(s().failure_photo.0.into())),
                        }
                    }
                    if !added.is_empty() {
                        batch(|| {
                            editing.set(true);
                            list.update(|v| v.extend(added));
                        });
                    }
                    busy.try_set(false);
                });
            });
        let actions = when(
            move || editing.get(),
            move || {
                let cancel = Btn::ghost()
                    .label(|| copy("Cancel", "取消").into())
                    .disabled(move || busy.get())
                    .on_press(move || {
                        list.set(before.get());
                        editing.set(false);
                        error.set(None);
                    });
                let save = Btn::ghost()
                    .label(|| copy("Save", "保存").into())
                    .disabled(move || busy.get())
                    .on_press(move || {
                        if attachments::save(kind, &id.get(), &before.get(), &list.get_untracked())
                            .is_err()
                        {
                            error.set(Some(
                                copy(
                                    "Could not save photos. Reopen this record.",
                                    "照片未保存，请重新打开记录。",
                                )
                                .into(),
                            ));
                        }
                    });
                view().flex_row().child(cancel).child(save)
            },
        )
        .otherwise(move || {
            when(
                move || !list.with(Vec::is_empty),
                move || {
                    Btn::ghost()
                        .label(|| copy("Edit photos", "编辑照片").into())
                        .on_press(move || editing.set(true))
                },
            )
        });
        view()
            .child(gallery)
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .flex_wrap()
                    .child(add)
                    .child(actions),
            )
            .child(when(
                move || error.with(Option::is_some),
                move || text(move || error.get().unwrap_or_default()).typo(Type::Caption),
            ))
            .into_element()
    })
}
