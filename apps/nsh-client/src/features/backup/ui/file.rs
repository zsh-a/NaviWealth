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
    ui::{Btn, Type, Typo, color},
};

fn last_export() -> String {
    match backup::last_export_ms() {
        Some(ms) => s().backup_last_export(&format!(
            "{} {} · {}",
            s().long_date(clock::day_of(ms)),
            clock::time_label(ms),
            super::overview::coverage(false)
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
pub(super) fn file_group(
    flow: RestoreFlow,
    action: Option<super::overview::Shortcut>,
) -> impl IntoElement {
    let exporting = signal(false);
    let picking = signal(false);
    let blocked = move || exporting.get() || picking.get() || backup::status() == Status::Running;
    let message = signal(None::<Note>);
    let export = move || {
        if untracked(blocked) {
            return;
        }
        if !backup::has_passphrase() {
            nav::push(Route::BackupEncryption);
            return;
        }
        exporting.set(true);
        message.set(None);
        spawn(async move {
            let choice = nsh_base::alert_dialog()
                .title(s().backup_export())
                .action("full", s().backup_include_photos())
                .action("data", copy("Data only", "仅导出数据"))
                .cancel("cancel", s().cancel)
                .action_sheet()
                .show()
                .await;
            let with_photos = match choice.ok().and_then(|r| r.action).as_deref() {
                Some("full") => true,
                Some("data") => false,
                _ => {
                    exporting.set(false);
                    return;
                }
            };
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
                exporting.try_set(false);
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
        });
    };

    let restore = move || {
        if untracked(blocked) {
            return;
        }
        picking.set(true);
        message.set(None);
        tasks::spawn_app(async move {
            match pick().await {
                Ok(Some(file)) => flow.local(file),
                Ok(None) => (),
                Err(error) => say(message, error, false),
            }
            picking.try_set(false);
        });
    };

    if let Some(action) = action {
        use super::overview::Shortcut;
        spawn(async move {
            match action {
                Shortcut::Export => export(),
                Shortcut::Restore => restore(),
                Shortcut::History => {}
            }
        });
    }
    view()
        .gap_3()
        .child(text(last_export).typo(Type::Subhead).text_color(color::muted()))
        .child(dynamic(move || {
            let action = if backup::configured() { Btn::secondary() } else { Btn::primary() };
            action.label(|| s().backup_export().into())
                .busy(move || exporting.get())
                .disabled(blocked)
                .on_press(export)
        }))
        .child(Btn::secondary()
            .label(|| s().backup_restore_file().into())
            .busy(move || picking.get())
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
async fn pick() -> Result<Option<backup::LocalFile>, &'static str> {
    use crate::infrastructure::backup::format::EXTENSION;
    use nsh_core::{file_dialog::FileFilter, picker::FilePickRequest};
    let request =
        FilePickRequest::default().filter(FileFilter::new("NaviWealth backup", [EXTENSION]));
    Ok(pick_files(request).await.into_iter().next())
}

#[cfg(target_os = "android")]
async fn pick() -> Result<Option<backup::LocalFile>, &'static str> {
    let read_error = copy(
        "Could not copy the backup. Check file access and free space.",
        "无法复制备份，请检查文件是否可读、设备空间是否充足。",
    );
    // The owner may spend longer than the default 30 seconds browsing files.
    let info = host_call_with(
        "storage.pickBackup",
        serde_json::Value::Null,
        HostCallOptions::default().timeout(std::time::Duration::ZERO),
    )
    .await
    .map_err(|error| match error {
        HostError::Failed(reason) if reason == "backup_read_failed" => read_error,
        HostError::Failed(reason) if reason == "busy" => s().backup_running,
        _ => copy(
            "Could not open the file picker.",
            "无法打开系统文件选择器。",
        ),
    })?;
    if info == false {
        return Ok(None);
    }
    let name = info["name"].as_str().ok_or(read_error)?.to_owned();
    let path = tempfile::TempPath::try_from_path(info["path"].as_str().ok_or(read_error)?)
        .map_err(|_| read_error)?;
    Ok(Some(backup::LocalFile {
        name,
        path: path.into(),
    }))
}
