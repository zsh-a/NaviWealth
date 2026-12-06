//! The backup page's file group: export an encrypted backup through the
//! share sheet (a save dialog on desktops) and restore one from a picked
//! file. Export uses the explicitly saved key; restore opens the same staged
//! sheet as WebDAV and can use an older key without changing preferences.

use nsh_core::{file_dialog::FileFilter, picker::FilePickRequest, prelude::*};

use super::{
    settings_backup::{Note, failure_copy},
    settings_restore::RestoreFlow,
};
use crate::{
    data::{
        backup::{self, Status},
        backup_file::{self, Delivered},
        clock, tasks,
    },
    domain::backup::EXTENSION,
    i18n::s,
    ui::{Btn, Size, Type, Typo, color, space, surface::card, toggle::switch_row},
};

fn last_export() -> String {
    match backup::last_export_ms() {
        Some(ms) => s().backup_last_export(&format!(
            "{} {}",
            s().long_date(clock::day_of(ms)),
            clock::time_label(ms)
        )),
        None => s().backup_export_never().to_owned(),
    }
}

fn say(message: Signal<Option<Note>>, text: &str, ok: bool) {
    message.try_set(Some(Note {
        text: text.to_owned(),
        ok,
    }));
}

/// File export and entry to the shared staged restore.
pub fn file_group(flow: RestoreFlow) -> impl IntoElement {
    let photos = signal(true);
    let busy = signal(false);
    let message = signal(None::<Note>);
    let export = move || {
        if busy.get_untracked() {
            return;
        }
        if !backup::has_passphrase() {
            say(message, &failure_copy(backup::Failure::NoPassphrase), false);
            return;
        }
        busy.set(true);
        message.set(None);
        let with_photos = photos.get_untracked();
        tasks::spawn_app(async move {
            let result = match backup_file::export(with_photos).await {
                Ok(file) => backup_file::deliver(file).await,
                Err(failure) => Err(failure),
            };
            busy.try_set(false);
            match result {
                Ok(Delivered::Dismissed) => {}
                Ok(_) => say(message, s().backup_exported(), true),
                Err(failure) => say(message, &failure_copy(failure), false),
            }
        });
    };

    let restore = move || {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        message.set(None);
        tasks::spawn_app(async move {
            let request = FilePickRequest::default()
                .filter(FileFilter::new("NaviWealth backup", [EXTENSION]));
            if let Some(file) = pick_files(request).await.into_iter().next() {
                flow.local(file.name, file.data.bytes().to_vec());
            }
            busy.try_set(false);
        });
    };

    let blocked = move || busy.get() || backup::status() == Status::Running;
    card()
        .p(px(space::CARD))
        .gap_3()
        .child(switch_row(photos, || s().backup_include_photos().into()))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child(
                    Btn::primary()
                        .size(Size::Small)
                        .label(|| s().backup_export().into())
                        .busy(move || busy.get())
                        .disabled(blocked)
                        .on_press(export),
                )
                .child(
                    Btn::secondary()
                        .size(Size::Small)
                        .label(|| s().backup_restore_file().into())
                        .disabled(blocked)
                        .on_press(restore),
                ),
        )
        .child(
            text(last_export)
                .typo(Type::Subhead)
                .text_color(color::MUTED),
        )
        .child(when(
            move || message.with(Option::is_some),
            move || {
                text(move || message.get().map(|note| note.text).unwrap_or_default())
                    .typo(Type::Subhead)
                    .text_color(move || match message.get() {
                        Some(note) if note.ok => color::POSITIVE,
                        _ => color::DANGER,
                    })
            },
        ))
        .child(
            text(|| s().backup_file_note())
                .typo(Type::Caption)
                .text_color(color::MUTED),
        )
}
