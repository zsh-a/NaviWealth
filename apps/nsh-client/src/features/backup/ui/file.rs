//! The backup page's file group: export an encrypted backup through the
//! share sheet (a save dialog on desktops) and restore one from a picked
//! file. Export uses the explicitly saved key; restore opens the same staged
//! sheet as WebDAV and can use an older key without changing preferences.

use nsh_core::prelude::*;

use crate::{
    features::backup::{
        backup_file,
        backup_file::Delivered,
        ui::{
            overview::{Note, failure_copy, missing_photos},
            restore::RestoreFlow,
        },
        workflow as backup,
        workflow::Status,
    },
    i18n::{catalog::copy, s},
    infrastructure::{clock, tasks},
    shell::{nav, nav::Route},
    ui::{Btn, Type, Typo, color, toggle::switch_row},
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
            nav::push(Route::BackupEncryption);
            return;
        }
        busy.set(true);
        message.set(None);
        let with_photos = photos.get_untracked();
        tasks::spawn_app(async move {
            let result = match backup_file::export(with_photos).await {
                Ok(file) => {
                    let missing = file.missing;
                    backup_file::deliver(file)
                        .await
                        .map(|outcome| (outcome, missing))
                }
                Err(failure) => Err(failure),
            };
            busy.try_set(false);
            match result {
                Ok((Delivered::Dismissed, _)) => {}
                Ok((_, 0)) => say(message, s().backup_exported(), true),
                Ok((_, n)) => say(
                    message,
                    &format!("{} {}", s().backup_exported(), missing_photos(n)),
                    false,
                ),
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
            match pick().await {
                Ok(Some(file)) => flow.local(file),
                Ok(None) => (),
                Err(error) => say(message, &failure_copy(error), false),
            }
            busy.try_set(false);
        });
    };

    let blocked = move || busy.get() || backup::status() == Status::Running;
    view()
        .gap_3()
        .child(text(last_export).typo(Type::Subhead).text_color(color::muted()))
        .child(switch_row(photos, || s().backup_include_photos().into()))
        .child(dynamic(move || {
            let action = if backup::configured() { Btn::secondary() } else { Btn::primary() };
            action.label(|| s().backup_export().into())
                .busy(move || busy.get())
                .disabled(blocked)
                .on_press(export)
        }))
        .child(Btn::secondary()
            .label(|| s().backup_restore_file().into())
            .disabled(blocked)
            .on_press(restore))
        .child(when(move || flow.has_safety(), move || {
            Btn::ghost().label(|| copy("Restore previous state", "恢复到上一次的状态").into())
                .disabled(blocked)
                .on_press(move || {
                    message.set(None);
                    flow.previous();
                })
        }))
        .child(when(|| !backup::has_passphrase(), || {
            text(|| copy("Export requires an encryption passphrase. You can still restore an existing file with its original passphrase.", "导出需设置加密口令。仍可使用原口令恢复已有文件。"))
                .typo(Type::Subhead).text_color(color::muted())
        }))
        .child(when(
            move || message.with(Option::is_some),
            move || {
                text(move || message.get().map(|note| note.text).unwrap_or_default())
                    .typo(Type::Subhead)
                    .text_color(move || match message.get() {
                        Some(note) if note.ok => color::positive(),
                        _ => color::danger(),
                    })
            },
        ))
}

#[cfg(not(target_os = "android"))]
async fn pick() -> Result<Option<backup::LocalFile>, backup::Failure> {
    use crate::infrastructure::backup::format::EXTENSION;
    use nsh_core::{file_dialog::FileFilter, picker::FilePickRequest};
    let request =
        FilePickRequest::default().filter(FileFilter::new("NaviWealth backup", [EXTENSION]));
    Ok(pick_files(request).await.into_iter().next())
}

#[cfg(target_os = "android")]
async fn pick() -> Result<Option<backup::LocalFile>, backup::Failure> {
    use backup::Failure;
    let info = host_call("storage.pickBackup", serde_json::Value::Null)
        .await
        .map_err(|_| Failure::Storage)?;
    if info == false {
        return Ok(None);
    }
    let name = info["name"].as_str().ok_or(Failure::Storage)?.to_owned();
    let path = tempfile::TempPath::try_from_path(info["path"].as_str().ok_or(Failure::Storage)?)
        .map_err(|_| Failure::Storage)?;
    Ok(Some(backup::LocalFile {
        name,
        path: path.into(),
    }))
}
