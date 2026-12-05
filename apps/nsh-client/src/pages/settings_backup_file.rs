//! The backup page's file group: export an encrypted backup through the
//! share sheet (a save dialog on desktops) and restore one from a picked
//! file. Both use the page's passphrase field, else the kept passphrase, so
//! a fresh install without WebDAV can still be recovered.

use nsh_core::{file_dialog::FileFilter, picker::FilePickRequest, prelude::*};

use super::settings_backup::{Note, failure_copy};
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

/// The file group, reading the page's `passphrase` field.
pub fn file_group(passphrase: Signal<String>) -> impl IntoElement {
    let photos = signal(true);
    let busy = signal(false);
    let message = signal(None::<Note>);
    // A missing passphrase is said before anything opens.
    let ready = move || match backup_file::passphrase(&passphrase.get_untracked()) {
        Ok(_) => true,
        Err(failure) => {
            say(message, &failure_copy(failure), false);
            false
        }
    };

    let export = move || {
        if busy.get_untracked() || !ready() {
            return;
        }
        busy.set(true);
        message.set(None);
        let (typed, with_photos) = (passphrase.get_untracked(), photos.get_untracked());
        tasks::spawn_app(async move {
            let result = match backup_file::export(typed, with_photos).await {
                Ok(file) => {
                    // The typed passphrase is kept now; the field shows it as kept.
                    passphrase.try_set(String::new());
                    backup_file::deliver(file).await
                }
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
        if busy.get_untracked() || !ready() {
            return;
        }
        busy.set(true);
        message.set(None);
        tasks::spawn_app(async move {
            let request = FilePickRequest::default()
                .filter(FileFilter::new("NaviWealth backup", [EXTENSION]));
            let Some(file) = pick_files(request).await.into_iter().next() else {
                busy.try_set(false);
                return;
            };
            // Stage one: open and dry-run the file; nothing changes yet.
            let typed = passphrase.try_get().unwrap_or_default();
            let preview = match backup_file::preview(file.data.bytes().to_vec(), typed).await {
                Ok(preview) => preview,
                Err(failure) => {
                    busy.try_set(false);
                    say(message, &failure_copy(failure), false);
                    return;
                }
            };
            let (b, c) = (preview.backup, preview.current);
            let impact = crate::i18n::catalog::copy(
                "The backup passed its checks. It holds {b} transactions, {bm} meals and {bw} weights; this phone holds {c} transactions, {cm} meals and {cw} weights. Restoring replaces everything on this phone; a copy of the current data is kept on this phone first.",
                "备份已通过检查。备份中有 {b} 笔交易、{bm} 餐、{bw} 条体重；本机有 {c} 笔交易、{cm} 餐、{cw} 条体重。恢复会替换本机全部数据；替换前会在本机保留一份当前数据的副本。",
            )
            .replace("{bm}", &b.meals.to_string())
            .replace("{bw}", &b.weights.to_string())
            .replace("{cm}", &c.meals.to_string())
            .replace("{cw}", &c.weights.to_string())
            .replace("{b}", &b.transactions.to_string())
            .replace("{c}", &c.transactions.to_string());
            if !crate::ui::confirm::destructive(
                s().restore_title,
                impact,
                s().cancel,
                s().restore_confirm,
            )
            .await
            {
                busy.try_set(false);
                return;
            }
            let result = crate::data::backup::restore_previewed(preview).await;
            busy.try_set(false);
            match result {
                Ok(_) => {
                    passphrase.try_set(String::new());
                    say(message, s().restored, true);
                }
                Err(failure) => say(message, &failure_copy(failure), false),
            }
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
