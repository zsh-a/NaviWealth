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

use nsh_core::{picker::PickRequest, prelude::*};

pub fn preview(files: Vec<String>, height: f32) -> impl IntoElement {
    view().mt_2().child(grid(files, height, true, None))
}

use super::viewer::Viewer;
use nsh_core::element::{ClaimRequest, ResponderEvent, TouchClaim};

pub(crate) fn picture(name: String, size: MediaSize, fit: ResizeMode) -> impl IntoElement {
    let source = photos::resource(move || Some(name.clone()), size);
    dynamic(move || {
        let Some(src) = source.get() else {
            return icon(Icon::Photo, 20., color::muted()).into_element();
        };
        image(move || src.clone())
            .test_id("extension-record-photo")
            .size_full()
            .object_fit(fit)
            .accessibility_elements_hidden(true)
            .into_element()
    })
}

/// Mount only the visible rows of long galleries inside the parent scroll.
fn rows(count: usize, height: f32, row: impl Fn(usize) -> AnyElement + 'static) -> AnyElement {
    if count <= 3 {
        return view().gap_1().children((0..count).map(row)).into_element();
    }
    let row = stored(row);
    nsh_core::element::list(
        move || count,
        move |at| {
            dynamic(move || {
                view()
                    .pb_1()
                    .child(row.with(|make| make(at.index())))
                    .into_element()
            })
        },
    )
    .viewport(nsh_core::ListViewport::Parent)
    .estimated_item_size(px(height + 4.))
    .into_element()
}

fn grid(
    files: Vec<String>,
    height: f32,
    compact: bool,
    editing: Option<Signal<Vec<String>>>,
) -> impl IntoElement {
    let count = files.len();
    let shown = if compact { count.min(3) } else { count };
    let files = stored(files);
    let viewer = Viewer::new();
    let drag = signal(None::<(usize, usize)>);
    let width = signal(1.);
    let tiles = rows(shown.div_ceil(3), height, move |row| {
        let start = row * 3;
        let end = (start + 3).min(shown);
        view()
            .flex_row()
            .gap_1()
            .children((start..end).map(move |i| {
                let name = files.with(|v| v[i].clone());
                let size = if count == 1 {
                    MediaSize::Card
                } else {
                    MediaSize::Thumbnail
                };
                let extra = if i + 1 == shown { count - shown } else { 0 };
                let tile = view()
                    .role(AccessibilityRole::Button)
                    .test_id("record-photo-frame")
                    .label(move || format!("{} {}/{}", copy("Photo", "照片"), i + 1, count))
                    .on_press(move || viewer.open(files.get(), i))
                    .size_full()
                    .items_center()
                    .justify_center()
                    .child(picture(name, size, ResizeMode::Cover))
                    .child((extra > 0).then(|| {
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
                    }));
                let cell = view()
                    .flex_1()
                    .min_w(px(0.))
                    .h(px(height))
                    .rounded(px(radius::THUMB))
                    .overflow_hidden()
                    .bg(color::photo_well())
                    // In a timeline a photo identifies the entry; tap to see it whole.
                    .when(compact, |cell| cell.max_w(px(height * 4.0 / 3.0)));
                let Some(list) = editing else {
                    return cell.child(tile);
                };
                let start_delta = signal((0., 0.));
                let target = move |e: &ResponderEvent| {
                    let (x, y) = start_delta.get_untracked();
                    let dx =
                        ((x + e.gesture.delta.x.0) / (width.get_untracked() + 4.)).round() as isize;
                    let dy = ((y + e.gesture.delta.y.0) / (height + 4.)).round() as isize;
                    let col = (i as isize % 3 + dx).clamp(0, 2) as usize;
                    let row = (i / 3).saturating_add_signed(dy).min((count - 1) / 3);
                    (row * 3 + col).min(count - 1)
                };
                let held = signal(false);
                cell.on_layout(move |b: &Bounds<Points>| width.set(b.size.width.0))
                    .claim_touches(TouchClaim::on_move().ask(move |request: &ClaimRequest| {
                        if held.get_untracked() {
                            let d = request.event.gesture.delta;
                            start_delta.set((d.x.0, d.y.0));
                            request.claim();
                        }
                    }))
                    .on_responder_grant(move |_: &ResponderEvent| drag.set(Some((i, i))))
                    .on_responder_move(move |e: &ResponderEvent| drag.set(Some((i, target(e)))))
                    .on_responder_terminate(move |_: &ResponderEvent| {
                        drag.set(None);
                        held.set(false);
                    })
                    .on_responder_release(move |e: &ResponderEvent| {
                        let to = target(e);
                        drag.set(None);
                        held.set(false);
                        if i != to {
                            list.update(|v| {
                                let moved = v.remove(i);
                                v.insert(to, moved);
                            });
                        }
                    })
                    .child(
                        tile.on_press_down(move || held.set(false))
                            .on_long_press(move || {
                                held.set(true);
                                crate::ui::haptics::selection();
                            }),
                    )
                    .child(
                        view()
                            .absolute()
                            .inset_0()
                            .pointer_events(PointerEvents::None)
                            .rounded(px(radius::THUMB))
                            .border(px(3.))
                            .border_color(color::accent())
                            .opacity(move || {
                                if drag.get().is_some_and(|(_, to)| to == i) {
                                    1.0_f32
                                } else {
                                    0.0_f32
                                }
                            }),
                    )
                    .child(
                        view().absolute().right_0().top_0().child(
                            IconBtn::new(Icon::Close, || copy("Remove photo", "移除照片").into())
                                .variant(crate::ui::Variant::Glass)
                                .on_press(move || {
                                    list.update(|v| {
                                        v.remove(i);
                                    })
                                }),
                        ),
                    )
            }))
            .children((end - start..shown.min(3)).map(|_| view().flex_1()))
            .into_element()
    });
    view().child(tiles).child(viewer.host())
}

pub(crate) fn choices(
    files: Vec<String>,
    selected: impl Fn(usize) -> bool + Copy + 'static,
    toggle: impl Fn(usize) + Copy + 'static,
) -> impl IntoElement {
    let count = files.len();
    let files = stored(files);
    let viewer = Viewer::new();
    let grid = rows(count.div_ceil(4), 76., move |row| {
        let start = row * 4;
        let end = count.min(start + 4);
        view()
            .flex_row()
            .gap_1()
            .children((start..end).map(move |i| {
                let name = files.with(|v| v[i].clone());
                view()
                    .flex_1()
                    .min_w(px(0.))
                    .h(px(76.))
                    .items_center()
                    .justify_center()
                    .rounded(px(radius::THUMB))
                    .bg(color::photo_well())
                    .overflow_hidden()
                    .role(AccessibilityRole::Button)
                    .label(move || format!("{} {}", copy("Photo", "照片"), i + 1))
                    .accessibility_state(move || AccessibilityState {
                        selected: selected(i),
                        ..Default::default()
                    })
                    .on_press(move || toggle(i))
                    .on_long_press(move || viewer.open(files.get(), i))
                    .child(picture(name, MediaSize::Thumbnail, ResizeMode::Cover))
                    .child(
                        view()
                            .absolute()
                            .top_1()
                            .right_1()
                            .size(px(22.))
                            .rounded_full()
                            .items_center()
                            .justify_center()
                            .bg(move || {
                                if selected(i) {
                                    color::action()
                                } else {
                                    color::media_scrim().opacity(0.5)
                                }
                            })
                            .child(
                                when(
                                    move || selected(i),
                                    || icon(Icon::Check, 15., color::on_action()),
                                )
                                .otherwise(move || {
                                    text((i + 1).to_string())
                                        .typo(Type::Caption)
                                        .text_color(rgb(0xffffff))
                                }),
                            ),
                    )
            }))
            .children((end - start..4).map(|_| view().flex_1()))
            .into_element()
    });
    view().child(grid).child(viewer.host())
}

fn library(
    open: Signal<bool>,
    list: Signal<Vec<String>>,
    editing: Signal<bool>,
) -> impl IntoElement {
    use crate::ui::sheet::{SheetMode, sheet_header, task_sheet};
    let close = move || open.set(false);
    let files = attachments::library();
    let selected = signal(Vec::<String>::new());
    let body = match files {
        Err(_) => text(copy("Could not load photos", "图片加载失败")).into_element(),
        Ok(mut files) => {
            list.with_untracked(|existing| files.retain(|f| !existing.contains(f)));
            if files.is_empty() {
                text(copy("No other saved photos", "暂无其他已保存的照片"))
                    .typo(Type::Body)
                    .into_element()
            } else {
                let keys = stored(files.clone());
                choices(
                    files,
                    move |i| keys.with(|keys| selected.with(|v| v.contains(&keys[i]))),
                    move |i| {
                        keys.with(|keys| {
                            selected.update(|v| {
                                if let Some(pos) = v.iter().position(|n| n == &keys[i]) {
                                    v.remove(pos);
                                } else {
                                    v.push(keys[i].clone());
                                }
                            })
                        })
                    },
                )
                .into_element()
            }
        }
    };
    task_sheet(
        move || open.get(),
        close,
        || SheetMode::Detail,
        sheet_header(
            || copy("Photo library", "图片库").into(),
            None,
            || s().close.into(),
            close,
        ),
        body,
        Btn::ghost()
            .label(move || format!("{} ({})", copy("Add", "添加"), selected.with(Vec::len)).into())
            .disabled(move || selected.with(Vec::is_empty))
            .on_press(move || {
                batch(|| {
                    editing.set(true);
                    list.update(|v| v.extend(selected.get_untracked()));
                    close();
                });
            }),
    )
}

pub(super) fn album(files: Vec<String>, edit: impl Fn() + 'static) -> impl IntoElement {
    let height = if files.len() == 1 { 184. } else { 100. };
    view().pb_3().child(grid(files, height, false, None)).child(
        view().absolute().right(px(8.0)).top(px(8.0)).child(
            IconBtn::new(Icon::Pencil, || copy("Edit photos", "编辑照片").into())
                .variant(crate::ui::Variant::Glass)
                .on_press(edit),
        ),
    )
}

pub fn editor(kind: &'static str, id: String) -> impl IntoElement {
    photo_editor(kind, id, None::<fn()>)
}

pub(super) fn manage(
    kind: &'static str,
    id: String,
    done: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    photo_editor(kind, id, Some(done))
}

fn photo_editor(
    kind: &'static str,
    id: String,
    done: Option<impl Fn() + Copy + 'static>,
) -> impl IntoElement {
    let id = stored(id);
    dynamic(move || {
        let before = attachments::current(kind, &id.get());
        let list = signal(before.clone());
        let before = stored(before);
        let editing = signal(done.is_some());
        let busy = signal(false);
        let browsing = signal(false);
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
                        let upload = photos::capture(
                            file.data.to_vec(),
                            crate::features::settings::preferences::photo_detail(),
                        )
                        .await;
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
                        if let Some(done) = done {
                            done();
                            return;
                        }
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
                        } else if let Some(done) = done {
                            done();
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
            .child(when(
                move || browsing.get(),
                move || library(browsing, list, editing),
            ))
            .child(when(
                move || editing.get() && list.with(|v| v.len() > 1),
                || {
                    view().pb_2().child(
                        text(copy(
                            "Hold and drag to reorder. The first photo is the cover.",
                            "长按拖动排序，首张为封面",
                        ))
                        .typo(Type::Caption)
                        .text_color(color::muted()),
                    )
                },
            ))
            .child(gallery)
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .flex_wrap()
                    .child(add)
                    .child(
                        IconBtn::new(Icon::Photo, || copy("Photo library", "图片库").into())
                            .disabled(move || busy.get())
                            .on_press(move || browsing.set(true)),
                    )
                    .child(actions),
            )
            .child(when(
                move || error.with(Option::is_some),
                move || text(move || error.get().unwrap_or_default()).typo(Type::Caption),
            ))
            .into_element()
    })
}
