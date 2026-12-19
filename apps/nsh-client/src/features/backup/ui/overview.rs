//! Backup activity and actions on one overview; encryption and WebDAV
//! credentials are independently saved editors. Both restore sources share
//! the same review sheet.

use nsh_core::{
    element::{AutoCapitalize, KeyboardType, NavPage},
    prelude::*,
};

use crate::{
    features::{
        backup::{
            ui::{file::file_group, restore::RestoreFlow},
            webdav::Folder,
            workflow as backup,
            workflow::{Failure, Status},
        },
        settings::ui::{connections::secure_field, kit as settings_kit, overview::entry_list_row},
    },
    i18n::{catalog::copy, s},
    infrastructure::{
        backup::{format as backup_file, format::MIN_PASSPHRASE},
        clock, tasks,
    },
    shell::{
        components::parts::{guarded_back, task_footer},
        nav,
        nav::Route,
    },
    ui::{
        Btn, Icon, Type, Typo, color, confirm,
        field::{editing_input, field, inline_field, note},
        surface::row_button,
    },
};

pub(super) fn coverage(remote: bool) -> String {
    match backup::coverage(remote) {
        Some(backup::Coverage::Complete) => copy("Complete", "完整备份").into(),
        Some(backup::Coverage::DataOnly) => copy("Data only", "仅数据").into(),
        Some(backup::Coverage::Missing(n)) => missing_photos(n),
        None => copy("Contents unknown", "范围未知").into(),
    }
}
fn latest_remote() -> bool {
    backup::last_backup_ms().is_some_and(|r| backup::last_export_ms().is_none_or(|l| r >= l))
}

fn task_label(task: backup::Task) -> &'static str {
    use backup::Task;
    match task {
        Task::Backup => s().backup_running,
        Task::Export => copy("Exporting backup…", "正在导出备份…"),
        Task::Verify => copy("Checking backup…", "正在校验备份…"),
        Task::Restore => copy("Restoring data…", "正在恢复数据…"),
        Task::Compact => copy("Optimizing photos…", "正在优化图片…"),
        Task::Archive => copy("Verifying and archiving…", "正在核验并归档…"),
        Task::ManageCloud => copy("Managing cloud storage…", "正在管理云端空间…"),
        Task::Download => copy("Downloading originals…", "正在取回原图…"),
    }
}

pub fn failure_copy(failure: Failure) -> String {
    match failure {
        Failure::RemoteOnly => copy(
            "Restore this snapshot from its WebDAV folder to include the linked images.",
            "请从原 WebDAV 文件夹恢复这份快照，以读取关联的图片。",
        )
        .into(),
        Failure::Archived => copy(
            "Download archived photos in Manage storage before changing the account or passphrase.",
            "请先在「管理存储空间」下载已归档的图片，再更换账号、文件夹或口令。",
        )
        .into(),
        Failure::NotConfigured => s().backup_not_configured.to_owned(),
        Failure::Busy => backup::task()
            .map(task_label)
            .unwrap_or_else(|| copy("Another operation is running.", "其他操作正在进行中。"))
            .to_owned(),
        Failure::Network => s().backup_network.to_owned(),
        Failure::Unauthorized => s().backup_unauthorized.to_owned(),
        Failure::Server(status) => s().backup_server(status),
        Failure::WrongPassphrase => s().backup_wrong_passphrase.to_owned(),
        Failure::NotABackup => s().backup_not_backup.to_owned(),
        Failure::Older => copy(
            "Keep this file. Use the offline backup converter, then select the new file.",
            "请保留原文件。使用离线工具转换备份后，再选择新文件。",
        )
        .into(),
        Failure::Newer => s().backup_newer.to_owned(),
        Failure::Storage => s().backup_storage.to_owned(),
        Failure::InvalidSnapshot => copy(
            "The data check failed. No backup was created. Keep your last good backup and the data on this device.",
            "数据校验未通过，未生成备份。请保留上次可用的备份和本机数据。",
        ).into(),
        Failure::PhotoRead => copy(
            "Could not read a photo. No backup was created.",
            "有照片无法读取，未创建备份。",
        )
        .to_owned(),
        Failure::NoPassphrase => s().backup_no_passphrase().to_owned(),
        Failure::PassphraseMismatch => {
            copy("The passphrases do not match.", "两次输入的口令不一致。").to_owned()
        }
        Failure::UnsafeCleanup => copy(
            "Could not verify the folder, photos or file versions. Refresh and check your backups.",
            "无法核对目录、图片或文件版本。请刷新并检查备份是否完整。",
        )
        .into(),
        Failure::ChangedSinceCheck => copy(
            "Data changed since verification. Verify the backup again before replacing.",
            "校验后数据发生变化。请重新校验备份后再替换。",
        )
        .to_owned(),
        Failure::Unavailable => s().backup_unavailable().to_owned(),
    }
}

/// Report the latest backup regardless of where it was saved. A live
/// WebDAV error still gets surfaced even if an earlier file was exported.
fn summary() -> String {
    if let Some(task) = backup::task() {
        return task_label(task).to_owned();
    }
    if backup::configured() && matches!(backup::status(), Status::Failed(_)) {
        return cloud_summary();
    }
    latest_summary()
}

fn backup_recommended() -> bool {
    if backup::status() != Status::Idle
        || !crate::features::records::record_projection::has_records()
    {
        return false;
    }
    backup::last_backup_ms()
        .max(backup::last_export_ms())
        .is_none_or(|last| clock::today().days_since(clock::day_of(last)) > 30)
}

fn latest_summary() -> String {
    match (backup::last_backup_ms(), backup::last_export_ms()) {
        (Some(remote), local) if local.is_none_or(|ms| remote >= ms) => {
            format!(
                "{} · {}",
                s().backup_last(&s().short_date(clock::day_of(remote))),
                coverage(true)
            )
        }
        (_, Some(local)) => format!(
            "{} · {}",
            s().backup_last_export(&s().short_date(clock::day_of(local))),
            coverage(false)
        ),
        _ if backup_recommended() => copy("Create a first backup", "建议首次备份").to_owned(),
        _ => s().backup_never.to_owned(),
    }
}

pub(super) fn missing_photos(count: usize) -> String {
    format!("{} {count}", copy("Photos unavailable:", "缺失照片："))
}

fn cloud_summary() -> String {
    let automatic = if backup::automatic_enabled() {
        s().backup_auto_enabled
    } else {
        s().backup_auto_disabled
    };
    let last = backup::last_backup_ms().map(|ms| {
        s().backup_last(&format!(
            "{} {}",
            s().short_date(clock::day_of(ms)),
            clock::time_label(ms)
        ))
    });
    let detail = if backing_up() {
        Some(task_label(backup::Task::Backup).to_owned())
    } else if let Status::Failed(failure) = backup::status() {
        Some(failure_copy(failure))
    } else {
        None
    };
    let mut summary = match (last, detail) {
        (Some(last), Some(detail)) => format!("{automatic} · {last}\n{detail}"),
        (Some(line), None) | (None, Some(line)) => format!("{automatic} · {line}"),
        (None, None) => format!("{automatic} · {}", s().backup_never),
    };
    let missing = backup::missing_photos();
    if !backing_up() && backup::status() == Status::Idle && missing > 0 {
        summary.push('\n');
        summary.push_str(&missing_photos(missing));
    }
    summary
}

fn backing_up() -> bool {
    backup::task() == Some(backup::Task::Backup)
}

fn tint() -> AdaptiveColor {
    if backup::busy() {
        return color::accent();
    }
    match backup::status() {
        Status::Failed(_) => color::danger(),
        Status::Idle
            if backup_recommended()
                || matches!(
                    backup::coverage(latest_remote()),
                    Some(backup::Coverage::Missing(_))
                ) =>
        {
            color::caution()
        }
        Status::Idle
            if backup::last_backup_ms()
                .max(backup::last_export_ms())
                .is_some() =>
        {
            color::muted()
        }
        Status::Idle if backup::configured() => color::caution(),
        _ => color::muted(),
    }
}

/// Settings' backup entry: one row, one state, onto its own page.
pub fn backup_row() -> impl IntoElement {
    entry_list_row(
        Icon::CloudLock,
        || s().backup,
        summary,
        tint,
        || nav::push(Route::BackupSettings),
    )
}

/// What the last restore or listing came to, said under the buttons.
#[derive(Clone, PartialEq)]
pub(crate) struct Note {
    pub(crate) text: String,
    pub(crate) ok: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Shortcut {
    Export,
    Restore,
    History,
}

/// Consume the intent once. Restoring settings may remount the whole shell.
pub(crate) fn open(action: Shortcut) {
    global::<Option<Shortcut>>().set(Some(action));
    nav::push(Route::BackupSettings);
}

/// Back up or restore using either local files or the optional WebDAV account.
/// The saved restore flow belongs to this page and stays mounted through its
/// native sheet's closing animation.
pub fn backup_page() -> NavPage {
    let selected = signal(None::<String>);
    let action = global::<Option<Shortcut>>().get_untracked();
    global::<Option<Shortcut>>().set(None);
    // A restored theme may remount the shell before the sheet has closed.
    let message = global::<Option<Note>>();
    let restore = RestoreFlow::new(message);
    // Wait for the native sheet to release input before revealing the result.
    let result = computed(move || {
        if restore.is_open() {
            None
        } else {
            message.get()
        }
    });
    let back = move || {
        if restore.is_open() {
            restore.close();
        } else {
            message.set(None);
            nav::pop();
        }
    };
    effect(move || {
        if let Some(name) = selected.get() {
            selected.set(None);
            restore.remote(name);
        }
    });
    let list = move || nav::push(Route::BackupHistory(selected));
    if action == Some(Shortcut::History) {
        spawn(async move {
            if backup::has_folder() {
                list();
            } else {
                nav::push(Route::BackupWebDav);
            }
        });
    }
    let cloud = view()
        .overflow_hidden()
        .child(when(backup::has_folder, move || {
            view()
                .py_3()
                .gap_2()
                .child(
                    text(move || {
                        if backup::configured() {
                            cloud_summary()
                        } else {
                            copy("Backup passphrase required", "需要备份口令").into()
                        }
                    })
                    .typo(Type::Subhead)
                    .text_color(|| match backup::status() {
                        _ if backing_up() => color::accent(),
                        Status::Failed(_) => color::danger(),
                        Status::Idle if backup::missing_photos() > 0 => color::caution(),
                        Status::Idle if backup::last_backup_ms().is_some() => color::positive(),
                        Status::Idle if backup::configured() => color::caution(),
                        _ => color::muted(),
                    }),
                )
                .child(when(backup::configured, move || {
                    view()
                        .gap_2()
                        .child(
                            view()
                                .flex_row()
                                .gap_2()
                                .style_when(
                                    || font_scale() > 1.2 || window().width.0 < 350.0,
                                    |s| s.flex_col(),
                                )
                                .child(
                                    Btn::primary()
                                        .label(|| {
                                            if !backing_up() && matches!(backup::status(), Status::Failed(Failure::Network | Failure::Server(_))) {
                                                copy("Retry backup", "重试备份").into()
                                            } else {
                                                copy("Back up now", "立即备份").into()
                                            }
                                        })
                                        .busy(backing_up)
                                        .disabled(backup::busy)
                                        .on_press(|| {
                                            tasks::spawn_app(async {
                                                let _ = backup::backup_now(true).await;
                                            })
                                        })
                                        .flex_1(),
                                )
                                .child(
                                    Btn::secondary()
                                        .label(|| copy("Backup history","备份历史").into())

                                        .disabled(backup::busy)
                                        .on_press(list)
                                        .flex_1(),
                                ),
                        )
                        .child(crate::ui::toggle::bound_switch(
                            backup::automatic_enabled,
                            move |enabled| {
                                if let Err(failure) = backup::set_automatic(enabled) {
                                    message.set(Some(Note {
                                        text: failure_copy(failure),
                                        ok: false,
                                    }));
                                }
                            },
                            || copy("Automatic backup", "自动备份").into(),
                        ))
                        .child(when(backup::automatic_enabled, move || {
                            crate::ui::toggle::bound_switch(
                                backup::automatic_images,
                                move |enabled| {
                                    if let Err(failure) = backup::set_automatic_images(enabled) {
                                        message.set(Some(Note {
                                            text: failure_copy(failure),
                                            ok: false,
                                        }));
                                    }
                                },
                                || copy("Include photos automatically", "自动备份图片").into(),
                            )
                        }))
                        .child(
                            text(|| {
                                if !backup::automatic_enabled() {
                                    copy("Manual backups include photos.", "手动备份包含图片。")
                                } else if backup::automatic_images() {
                                    copy(
                                        "Once a day while the app is open and online. Only new photos are uploaded.",
                                        "应用在前台且联网时，每天备份一次，只上传新增图片。",
                                    )
                                } else {
                                    copy(
                                        "Daily backups omit photos. Back up now includes them.",
                                        "每日备份不含图片。「立即备份」会包含图片。",
                                    )
                                }
                            })
                            .typo(Type::Caption)
                            .text_color(color::muted()),
                        )
                }))
                .child(when(
                    || backup::has_folder() && !backup::configured(),
                    move || {
                        Btn::secondary()
                            .label(|| copy("Backup history","备份历史").into())

                            .disabled(backup::busy)
                            .on_press(list)
                    },
                ))
        }))
        .child(when(
            backup::has_folder,
            crate::features::settings::ui::overview::row_divider,
        ))
        .child(entry_list_row(
            Icon::Server,
            || copy("WebDAV folder", "WebDAV 文件夹"),
            || {
                if backup::has_folder() {
                    copy("Configured", "已配置").into()
                } else {
                    s().not_set_up.to_owned()
                }
            },
            color::muted,
            || nav::push(Route::BackupWebDav),
        ))
        .child(when(backup::configured, || view()
            .child(settings_kit::row_divider())
            .child(entry_list_row(
                Icon::Archive,
                || copy("Cloud storage", "云端空间"),
                || copy("Photos and backups", "图片与备份").into(),
                color::muted,
                || nav::push(Route::BackupCloud),
            ))));
    settings_kit::page_with_overlay(
        || s().backup,
        back,
        crate::features::settings::ui::kit::groups()
            .child(dynamic(|| backup::task().map(|task| text(task_label(task)).typo(Type::Callout).text_color(color::body()))))
            .child(dynamic(|| {
                let remote = backup::last_backup_ms();
                remote.max(backup::last_export_ms()).map(|ms| {
                    let source = if Some(ms) == remote { copy("WebDAV · encrypted", "WebDAV · 加密备份") } else { copy("Local file · encrypted", "本地文件 · 加密备份") };
                    view().gap_1()
                        .child(text({
                            let date=format!("{} {}", s().long_date(clock::day_of(ms)), clock::time_label(ms));
                            if Some(ms)==remote {s().backup_last(&date)} else {s().backup_last_export(&date)}
                        }).typo(Type::Title).text_color(color::ink()))
                        .child(text(format!("{source} · {}",coverage(Some(ms)==remote))).typo(Type::Subhead).text_color(tint))
                        .child(backup::last_complete().filter(|(at,_)|*at<ms).map(|(at,cloud)|{
                            let label=if cloud {copy("Last full WebDAV backup","最近完整云备份")} else {copy("Last full file export","最近完整导出")};
                            text(format!("{label} · {} {}",s().long_date(clock::day_of(at)),clock::time_label(at))).typo(Type::Subhead).text_color(color::muted())
                        }))
                })
            }))
            .child(when(move || result.with(Option::is_some), move || {
                text(move || result.get().map(|note| note.text).unwrap_or_default())
                    .typo(Type::Subhead).text_color(move || {
                        if result.get().is_some_and(|note| note.ok) { color::positive() } else { color::danger() }
                    })
            }))
            .child(when(move || result.with(|note| note.as_ref().is_some_and(|n| n.ok)), || {
                use crate::features::settings::preferences;
                view().gap_2()
                    .child(when(|| preferences::model_profiles().iter().any(|p| !p.is_ready()), || {
                        Btn::secondary()
                            .label(|| copy("Complete model credentials", "补充模型密钥").into())
                            .on_press(|| nav::push(Route::ModelSettings))
                    }))
                    .child(when(|| !backup::has_folder() && preferences::with(|s| !s.backup.url.is_empty()), || {
                        Btn::secondary()
                            .label(|| copy("Reconnect WebDAV", "重新连接 WebDAV").into())
                            .on_press(|| nav::push(Route::BackupWebDav))
                    }))
            }))
            .child(settings_kit::section(||copy("On this phone","本机"),crate::features::storage::ui::entry()))
            .child(settings_kit::section(|| s().backup_group_file(), file_group(restore,action)))
            .child(settings_kit::section(|| copy("WebDAV backups", "WebDAV 备份"), view().gap_2().child(cloud)
                .child(text(|| copy("Only encrypted backups are uploaded to your WebDAV folder. Restore downloads the file you choose.", "仅上传加密备份至你的 WebDAV 文件夹；恢复时下载你选择的备份。"))
                    .typo(Type::Subhead).text_color(color::muted()).px_1())))
            .child(settings_kit::section(|| copy("Protection", "备份保护"), view().overflow_hidden()
                .child(entry_list_row(Icon::Lock, || s().backup_passphrase,
                    || if backup::has_passphrase() { s().backup_passphrase_kept.to_owned() } else { s().not_set_up.to_owned() },
                    color::muted, || nav::push(Route::BackupEncryption)))
                .child(crate::features::settings::ui::overview::row_divider())
                .child(crate::features::settings::ui::overview::setting_details_row(Icon::Archive,
                    || copy("Backup contents", "备份范围"),
                    || copy("Data and exclusions", "包含及排除内容").into(),
                    color::muted, signal(false),
                    view().gap_2()
                        .child(text(|| copy("Includes: ledger, holdings, meals, weights, Garmin days, conversations, saved memories, personal settings, model profiles, extensions and extension data.", "包含：账本、持仓、餐食、体重、Garmin 数据、对话、已保存记忆、个人设置、模型配置、扩展及扩展数据。"))
                            .typo(Type::Subhead).text_color(color::body()))
                        .child(text(|| copy("Excluded: API keys, passwords, model consent, device permissions and market caches. WebDAV snapshots share encrypted photos. Keep the entire folder.", "不包含：API 密钥、密码、模型授权、设备权限与行情缓存。WebDAV 快照共用加密图片，请完整保留备份文件夹。"))
                            .typo(Type::Subhead).text_color(color::muted())))))),
        restore.sheet(),
    )
}

/// Set or change the local encryption key. Older files always retain the
/// key that encrypted them, and the restore key never writes this setting.
pub fn encryption_page() -> NavPage {
    let passphrase = signal(String::new());
    let repeated = signal(String::new());
    let saved = signal(false);
    let error = signal(None::<String>);
    let dirty = move || passphrase.with(|p| !p.is_empty()) || repeated.with(|p| !p.is_empty());
    let back = guarded_back(dirty, || false, nav::pop);
    let short = move || passphrase.with(|p| !p.is_empty() && p.chars().count() < MIN_PASSPHRASE);
    let mismatch = move || repeated.with(|p| !p.is_empty() && *p != passphrase.get());
    let save_key = move || match backup::save_passphrase(
        passphrase.get_untracked(),
        &repeated.get_untracked(),
    ) {
        Ok(()) => {
            passphrase.set(String::new());
            repeated.set(String::new());
            error.set(None);
            saved.set(true);
            dismiss_keyboard();
            true
        }
        Err(failure) => {
            error.set(Some(failure_copy(failure)));
            false
        }
    };
    settings_kit::form_page(
        || s().backup_passphrase, back,
        settings_kit::groups()
            .child(crate::features::settings::ui::connections::status(
                move || if saved.get() && !dirty() { copy("Backup passphrase saved", "备份口令已保存").into() }
                    else if backup::has_passphrase() { s().backup_passphrase_kept.to_owned() } else { s().not_set_up.to_owned() },
                || if backup::has_passphrase() { color::positive() } else { color::muted() },
            ))
            .child(settings_kit::form_group()
                .child(secure_field(|| s().backup_passphrase, passphrase, signal(false), || {
                    if backup::has_passphrase() { copy("New passphrase", "新口令").to_owned() } else { String::new() }
                }, short))
                .child(note(|| Some(s().backup_passphrase_note.into()), short))
                .child(secure_field(|| copy("Confirm backup passphrase", "确认备份口令"), repeated, signal(false), String::new, mismatch))
                .child(note(move || mismatch().then(|| copy("The passphrases do not match.", "两次输入的口令不一致。").into()), || true)))
            .child(text(|| copy("Changing the passphrase affects future backups only. Older backups still need their original passphrase.",
                "更改口令仅影响之后的备份。旧备份仍需使用当时的口令。")).typo(Type::Subhead).text_color(color::muted())),
        task_footer(view().gap_2()
            .child(note(move || error.get().map(Into::into), || true))
            .child(Btn::primary().label(|| copy("Save passphrase", "保存口令").into())
                .disabled(move || passphrase.with(|p| p.chars().count() < MIN_PASSPHRASE)
                    || repeated.with(String::is_empty) || mismatch() || backup::busy())
                .on_save(save_key))),
    )
}

/// Credentials are deliberately separate from backup/restore actions.
pub fn webdav_page() -> NavPage {
    let kept = untracked(backup::folder);
    let url = signal(kept.url);
    let username = signal(kept.username);
    let password = signal(kept.password);
    // A credential belongs to one account at one location.
    let destination_input = move |field| {
        editing_input(field, move |_| {
            if !password.with_untracked(String::is_empty) {
                password.set(String::new());
            }
        })
    };
    let message = signal(None::<String>);
    let snapshot = move || Folder {
        url: url.get().trim().to_owned(),
        username: username.get().trim().to_owned(),
        password: password.get(),
    };
    // `folder` is untracked; use the saved snapshot to make the dirty state
    // reactive to successful save or removal as well as to the typed fields.
    let saved = signal(untracked(backup::folder));
    let dirty = move || snapshot() != saved.get();
    let back = guarded_back(dirty, || false, nav::pop);
    let save_folder = move || {
        let folder = untracked(snapshot);
        if !folder.is_complete() || !backup::has_passphrase() {
            message.set(Some(s().backup_not_configured.to_owned()));
            return false;
        }
        match backup::configure(folder) {
            Ok(()) => {
                let kept = backup::folder();
                saved.set(kept);
                dismiss_keyboard();
                crate::ui::toast::show_toast(
                    copy("WebDAV configuration saved", "WebDAV 配置已保存"),
                    None,
                );
                tasks::spawn_app(async {
                    let _ = backup::backup_now(true).await;
                });
                nav::pop();
                true
            }
            Err(failure) => {
                message.set(Some(failure_copy(failure)));
                false
            }
        }
    };
    settings_kit::form_page(
        || s().webdav_url, back,
        settings_kit::groups()
            .child(crate::features::settings::ui::connections::status(
                || if backup::has_folder() { copy("Configured", "已配置").into() } else { s().not_set_up.to_owned() },
                color::muted,
            ))
            .child(settings_kit::form_section(|| copy("Connection", "连接配置"), view().gap_3()
                .child(field(|| s().webdav_url, destination_input(url)
                    .label(|| s().webdav_url)
                    .placeholder(|| "https://dav.jianguoyun.com/dav/NaviWealth".to_owned())
                    .keyboard_type(KeyboardType::Url).auto_capitalize(AutoCapitalize::None).auto_correct(false)))
                .child(inline_field(|| s().webdav_user, destination_input(username).auto_capitalize(AutoCapitalize::None).auto_correct(false), None))
                .child(secure_field(|| s().webdav_password, password, signal(false), String::new, || false))
                .child(note(move || (!snapshot().is_complete() || !backup::has_passphrase()).then(|| s().backup_not_configured.into()), || false))))
            .child(when(|| !backup::has_passphrase(), || view().overflow_hidden()
                .child(entry_list_row(Icon::Lock, || copy("Set backup passphrase", "设置备份口令"),
                    || copy("Required for backups", "备份需要口令").into(), color::caution,
                    || nav::push(Route::BackupEncryption)))))
            .child(text(|| s().backup_note).typo(Type::Subhead).text_color(color::muted()))
            .child(when(backup::has_folder, move || {
                crate::shell::components::detail_kit::delete_action(
                    || copy("Remove WebDAV configuration", "清除 WebDAV 配置").into(),
                    backup::busy,
                    move || tasks::spawn_app(async move {
                        if !confirm::destructive(
                            copy("Remove WebDAV configuration?", "清除 WebDAV 配置？"),
                            copy("Automatic cloud backups will stop. Files already in your WebDAV folder and your local backup passphrase are not deleted.",
                                "每日自动云备份将停止。WebDAV 目录中已有文件以及本机备份口令不会被删除。"),
                            s().cancel, copy("Remove", "清除"),
                        ).await { return; }
                        if let Err(error) = backup::clear_folder() {
                            message.try_set(Some(failure_copy(error)));
                            return;
                        }
                        url.try_set(String::new()); username.try_set(String::new()); password.try_set(String::new());
                        saved.try_set(backup::folder()); message.try_set(None);
                    }),
                )
            })),
        task_footer(view().gap_2()
            .child(note(move || message.get().map(Into::into), || true))
            .child(Btn::primary().label(|| s().backup_save.into())
                .disabled(move || !dirty() || !snapshot().is_complete() || !backup::has_passphrase() || backup::busy())
                .on_save(save_folder))),
    )
}

pub(crate) fn history_page(selected: Signal<Option<String>>) -> NavPage {
    let files = signal(None);
    let load = move || {
        files.set(None);
        spawn(async move {
            files.try_set(Some(backup::list().await));
        });
    };
    load();
    let limit = signal(20usize);
    settings_kit::page(
        || copy("Backup history", "备份历史"),
        dynamic(move || {
            let data = files.get();
            let list = match data {
                None => {
                    return text(copy("Reading backups…", "正在读取备份…"))
                        .typo(Type::Body)
                        .text_color(color::muted())
                        .into_element();
                }
                Some(Err(e)) => {
                    return view()
                        .gap_3()
                        .child(
                            text(failure_copy(e))
                                .typo(Type::Body)
                                .text_color(color::danger()),
                        )
                        .child(
                            Btn::tonal()
                                .label(|| copy("Retry", "重试").into())
                                .on_press(load),
                        )
                        .into_element();
                }
                Some(Ok(v)) if v.is_empty() => {
                    return text(s().no_backups)
                        .typo(Type::Body)
                        .text_color(color::muted())
                        .into_element();
                }
                Some(Ok(v)) => v,
            };
            let total = list.len();
            let shown = limit.get();
            let rows = list
                .into_iter()
                .take(shown)
                .enumerate()
                .map(move |(i, file)| {
                    let name = file.name;
                    let title = backup_file::created_ms(&name)
                        .map(|ms| {
                            format!(
                                "{} {}",
                                s().long_date(clock::day_of(ms)),
                                clock::time_label(ms)
                            )
                        })
                        .unwrap_or_else(|| name.clone());
                    let mut detail = if backup_file::has_photos(&name) {
                        s().with_photos
                    } else {
                        copy("No photos", "不含图片")
                    }
                    .to_owned();
                    if let Some(bytes) = file.bytes {
                        detail.push_str(&format!(" · {}", crate::ui::byte_size(bytes)));
                    }
                    view()
                        .test_id(&name.clone())
                        .child((i > 0).then(settings_kit::row_divider))
                        .child(
                            row_button(move || {
                                nav::pop();
                                selected.set(Some(name.clone()));
                            })
                            .child(
                                view()
                                    .gap_1()
                                    .flex_1()
                                    .child(text(title).typo(Type::Body).text_color(color::ink()))
                                    .child(
                                        text(detail).typo(Type::Subhead).text_color(color::muted()),
                                    ),
                            )
                            .child(crate::ui::icon(
                                Icon::ChevronRight,
                                15.,
                                color::faint(),
                            )),
                        )
                });
            view().gap_3().child(text(copy("Select a snapshot to review before restoring. Sizes exclude shared photos.","选择备份以核对恢复内容。文件大小不含共享图片。")).typo(Type::Subhead).text_color(color::muted()))
            .child(crate::ui::surface::group().children(rows)).child((total>shown).then(||Btn::tonal().label(||copy("Show more","查看更多").into()).on_press(move||limit.set(shown+20)))).into_element()
        }),
    )
}
