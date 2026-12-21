use crate::{
    i18n::{catalog::copy, s},
    infrastructure::photos::{self, MediaSize},
    ui::{Icon, IconBtn, Type, Typo, color, icon},
};
use nsh_core::prelude::*;

/// One modal for a whole strip, including recycled conversation and library rows.
#[derive(Clone, Copy)]
pub(crate) struct Viewer {
    files: Stored<Vec<String>>,
    cursor: Signal<Option<usize>>,
}
impl Viewer {
    pub fn new() -> Self {
        Self {
            files: stored(Vec::new()),
            cursor: signal(None),
        }
    }
    pub fn open(self, files: Vec<String>, index: usize) {
        if index < files.len() {
            self.files.replace(files);
            self.cursor.set(Some(index));
        }
    }
    pub fn visible(self) -> bool {
        self.cursor.with(Option::is_some)
    }
    pub fn close(self) {
        self.cursor.set(None);
    }
    pub fn host(self) -> impl IntoElement {
        let Self { cursor, files } = self;
        when(
            move || cursor.with(Option::is_some),
            move || {
                let count = files.with(|v| v.len());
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
        )
    }
}
