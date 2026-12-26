//! Secondary record workflows share the existing sheet and its Back handler.
use super::gallery;
use crate::{
    features::{dining, records::attachments},
    i18n::{catalog::copy, s},
    shell::{components::detail_kit, presentation::Detail},
    ui::{Btn, Icon, sheet},
};
use navi_health::meal::Day;
use nsh_core::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Read,
    More,
    Photos,
    Links,
}

#[derive(Clone, Copy)]
pub(crate) struct RecordTools {
    panel: Signal<Panel>,
    kind: &'static str,
    photos: bool,
    id: Stored<String>,
    dining: Option<Stored<(Detail, Day)>>,
}

impl RecordTools {
    pub fn new(kind: &'static str, id: String) -> Self {
        Self {
            panel: signal(Panel::Read),
            kind,
            id: stored(id),
            dining: None,
            photos: true,
        }
    }

    pub fn photos_allowed(mut self, allowed: bool) -> Self {
        self.photos = allowed;
        self
    }

    pub fn with_dining(mut self, source: Detail, day: Day) -> Self {
        self.dining = Some(stored((source, day)));
        self
    }

    pub fn reading(self) -> bool {
        self.panel.get() == Panel::Read
    }

    pub fn back(self, close: impl Fn()) {
        if self.panel.get_untracked() == Panel::Read {
            close()
        } else {
            self.panel.set(Panel::Read)
        }
    }

    fn photo_label(self) -> &'static str {
        if attachments::cover(self.kind, &self.id.get()).is_some() {
            copy("Edit photos", "编辑照片")
        } else {
            copy("Add photos", "添加照片")
        }
    }

    pub fn header(
        self,
        title: impl Fn() -> SharedString + 'static,
        subtitle: impl Fn() -> SharedString + 'static,
        edit: Option<nsh_base::ButtonElement>,
        close: impl Fn() + Copy + 'static,
    ) -> impl IntoElement {
        view()
            .child(
                detail_kit::record_header(
                    title,
                    subtitle,
                    edit,
                    move || self.panel.set(Panel::More),
                    close,
                )
                .style_when(move || !self.reading(), |v| v.hidden()),
            )
            .child(when(
                move || !self.reading(),
                move || {
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(sheet::sheet_back(
                            || s().back.into(),
                            move || self.panel.set(Panel::Read),
                        ))
                        .child(sheet::header_title(
                            move || {
                                match self.panel.get() {
                                    Panel::Photos => copy("Photos", "照片"),
                                    Panel::Links => copy("Meal payments", "餐食与付款"),
                                    _ => copy("More actions", "更多操作"),
                                }
                                .into()
                            },
                            None,
                        ))
                },
            ))
    }

    pub fn body<M: IntoElement + 'static>(
        self,
        content: impl IntoElement,
        menu: impl Fn() -> M + 'static,
        close: impl Fn() + Copy + 'static,
    ) -> impl IntoElement {
        let done = move || self.panel.set(Panel::Read);
        let links = move |editing| {
            self.dining.map(|link| {
                let (source, day) = link.get();
                dining::ui::links(source, day, close, editing, done)
            })
        };
        view()
            .child(
                view()
                    .style_when(move || !self.reading(), |v| v.hidden())
                    .child(dynamic(move || {
                        if !self.photos {
                            return None;
                        }
                        let files = attachments::current(self.kind, &self.id.get());
                        (!files.is_empty())
                            .then(|| gallery::album(files, move || self.panel.set(Panel::Photos)))
                    }))
                    .child(content)
                    .child(links(false)),
            )
            // Build menu-only controls and lookups on demand, not during sheet entry.
            .child(when(
                move || self.panel.get() == Panel::More,
                move || {
                    view()
                        .test_id("record-menu")
                        .gap_1()
                        .child(self.photos.then(|| {
                            detail_kit::menu_row(
                                Btn::ghost()
                                    .icon(Icon::Photo)
                                    .label(move || self.photo_label().into()),
                                move || self.panel.set(Panel::Photos),
                            )
                        }))
                        .child(self.dining.map(|link| {
                            detail_kit::menu_row(
                                Btn::ghost().icon(Icon::Link).label(move || {
                                    link.with(|(source, _)| dining::ui::manage_label(source))
                                        .into()
                                }),
                                move || self.panel.set(Panel::Links),
                            )
                        }))
                        .child(self.dining.map(|link| {
                            let (source, day) = link.get();
                            crate::features::goals::ui::related::menu(source, day, close)
                        }))
                        .child(menu())
                },
            ))
            .child(when(
                move || self.panel.get() == Panel::Photos,
                move || gallery::manage(self.kind, self.id.get(), done),
            ))
            .child(when(
                move || self.panel.get() == Panel::Links,
                move || links(true),
            ))
    }
}
