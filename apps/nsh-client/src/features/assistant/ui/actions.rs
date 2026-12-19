//! One native sheet for message, topic and waiting-draft actions.
//! Close the sheet before opening a confirmation or focusing an editor.
use super::*;
use crate::ui::{
    sheet::{SheetMode, retained_after_close, sheet_header, task_sheet},
    surface::row_button,
};
use futures::channel::oneshot;

#[derive(Clone, PartialEq)]
pub(super) struct Actions {
    title: String,
    entries: Vec<(&'static str, &'static str, bool)>,
}

#[derive(Clone, Copy)]
struct Host {
    active: Signal<Option<Actions>>,
    answer: Stored<Option<oneshot::Sender<&'static str>>>,
    choice: Stored<Option<&'static str>>,
}

impl Actions {
    pub(super) fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            entries: Vec::new(),
        }
    }
    pub(super) fn action(mut self, id: &'static str, label: &'static str) -> Self {
        self.entries.push((id, label, false));
        self
    }
    pub(super) fn destructive(mut self, id: &'static str, label: &'static str) -> Self {
        self.entries.push((id, label, true));
        self
    }
    pub(super) fn show(self) -> oneshot::Receiver<&'static str> {
        dismiss_keyboard();
        let host = use_context::<Host>().expect("chat actions");
        let (tx, rx) = oneshot::channel();
        host.answer.replace(Some(tx));
        host.choice.replace(None);
        host.active.set(Some(self));
        rx
    }
}
fn glyph(id: &str) -> Icon {
    match id {
        "copy" => Icon::Copy,
        "skill" => Icon::Bolt,
        "select" => Icon::List,
        "quote" | "sources" => Icon::Link,
        "memory" | "pin" => Icon::Bookmark,
        "archive" => Icon::Archive,
        "branch" => Icon::Conversation,
        "retry" | "withdraw" => Icon::Refresh,
        "delete" | "discard" => Icon::Trash,
        "hide" => Icon::EyeOff,
        "after" => Icon::List,
        "steer" => Icon::Plus,
        "interrupt" => Icon::Send,
        _ => Icon::Pencil,
    }
}
pub(super) fn host() -> impl IntoElement {
    let active = signal(None::<Actions>);
    let answer = stored(None::<oneshot::Sender<&'static str>>);
    let choice = stored(None::<&'static str>);
    provide_context(Host {
        active,
        answer,
        choice,
    });
    let close = move || active.set(None);
    retained_after_close(
        move || active.get(),
        move |menu| {
            let title = menu.title;
            let list = view().children(menu.entries.into_iter().map(move |(id, label, danger)| {
                let tint = if danger {
                    color::danger()
                } else {
                    color::accent_ink()
                };
                row_button(move || {
                    choice.replace(Some(id));
                    close();
                })
                .min_h(px(50.))
                .px_1()
                .gap_3()
                .child(icon(glyph(id), 19., tint))
                .child(
                    text(label)
                        .typo(Type::Body)
                        .text_color(if danger { tint } else { color::ink() })
                        .flex_1(),
                )
            }));
            task_sheet(
                move || active.with(Option::is_some),
                close,
                || SheetMode::Compact,
                sheet_header(
                    move || title.clone().into(),
                    None,
                    || s().close.into(),
                    close,
                ),
                list,
                Btn::tonal().label(|| s().cancel.into()).on_press(close),
            )
            .into_element()
        },
        move || {
            if let Some(tx) = answer.replace(None)
                && let Some(id) = choice.replace(None)
            {
                let _ = tx.send(id);
            }
        },
    )
}
