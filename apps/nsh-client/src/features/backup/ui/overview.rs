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
        feedback::{Tone, badge},
        field::{editing_input, field, inline_field, note},
        surface::row_button,
    },
};

/// The most backups the restore list offers.
const LISTED: usize = 10;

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
        Failure::Busy => s().backup_running.to_owned(),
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
        Failure::PhotoRead => copy(
            "Could not read a photo. No backup was created.",
            "有照片无法读取，未创建备份。",
        )
        .to_owned(),
        Failure::NoPassphrase => s().backup_no_passphrase().to_owned(),
        Failure::PassphraseMismatch => {
            copy("The passphrases do not match.", "两次输入的口令不一致。").to_owned()
        }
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
    if backup::status() == Status::Running {
        return s().backup_running.to_owned();
    }
    if backup::configured() {
        if matches!(backup::status(), Status::Failed(_)) {
            return cloud_summary();
        }
        let automatic = if backup::automatic_enabled() {
            s().backup_auto_enabled
        } else {
            s().backup_auto_disabled
        };
        format!("{automatic} · {}", latest_summary())
    } else {
        latest_summary()
    }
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
            s().backup_last(&s().short_date(clock::day_of(remote)))
        }
        (_, Some(local)) => s().backup_last_export(&s().short_date(clock::day_of(local))),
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
    let outcome = match (backup::status(), backup::last_backup_ms()) {
        (Status::Idle, Some(ms)) => s().backup_last(&s().short_date(clock::day_of(ms))),
        _ => status_line(),
    };
    let missing = backup::missing_photos();
    if backup::status() == Status::Idle && missing > 0 {
        format!("{automatic} · {outcome}\n{}", missing_photos(missing))
    } else {
        format!("{automatic} · {outcome}")
    }
}

fn tint() -> AdaptiveColor {
    match backup::status() {
        Status::Failed(_) => color::danger(),
        Status::Idle if backup_recommended() => color::caution(),
        Status::Idle
            if backup::last_backup_ms()
                .max(backup::last_export_ms())
                .is_some() =>
        {
            color::positive()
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

/// Back up or restore using either local files or the optional WebDAV account.
/// The saved restore flow belongs to this page and stays mounted through its
/// native sheet's closing animation.
pub fn backup_page() -> NavPage {
    let folder = computed(backup::folder_revision);
    let listed = nsh_core::element::linked_signal(move || {
        folder.get();
        None::<Vec<String>>
    });
    let listing = nsh_core::element::linked_signal(move || {
        folder.get();
        false
    });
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
    let list = move || {
        let generation = folder.get_untracked();
        listing.set(true);
        message.set(None);
        spawn(async move {
            let found = backup::list().await;
            if folder.get_untracked() != generation {
                return;
            }
            listing.set(false);
            match found {
                Ok(names) => listed.set(Some(names.into_iter().take(LISTED).collect())),
                Err(failure) => message.set(Some(Note {
                    text: failure_copy(failure),
                    ok: false,
                })),
            }
        });
    };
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
                                        .label(|| copy("Back up now", "立即备份").into())
                                        .busy(|| backup::status() == Status::Running)
                                        .disabled(|| backup::status() == Status::Running)
                                        .on_press(|| {
                                            tasks::spawn_app(async {
                                                let _ = backup::backup_now(true).await;
                                            })
                                        })
                                        .flex_1(),
                                )
                                .child(
                                    Btn::secondary()
                                        .label(|| s().restore.into())
                                        .busy(move || listing.get())
                                        .disabled(move || {
                                            listing.get() || backup::status() == Status::Running
                                        })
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
                                        "Once daily on open or resume. Only new photos are uploaded.",
                                        "每天打开或返回应用时备份一次，只上传新增的图片。",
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
                            .label(|| s().restore.into())
                            .busy(move || listing.get())
                            .disabled(move || listing.get() || backup::status() == Status::Running)
                            .on_press(list)
                    },
                ))
                .child(dynamic(move || {
                    listed
                        .get()
                        .map(|names| untracked(|| restore_list(names, restore)))
                        .unwrap_or_else(|| view().into_element())
                }))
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
        ));
    settings_kit::page_with_overlay(
        || s().backup,
        back,
        crate::features::settings::ui::kit::groups()
            .child(dynamic(|| {
                let remote = backup::last_backup_ms();
                remote.max(backup::last_export_ms()).map(|ms| {
                    let source = if Some(ms) == remote { copy("WebDAV · encrypted", "WebDAV · 加密备份") } else { copy("Local file · encrypted", "本地文件 · 加密备份") };
                    view().gap_1()
                        .child(text(s().backup_last(&format!("{} {}", s().long_date(clock::day_of(ms)), clock::time_label(ms)))).typo(Type::Title).text_color(color::ink()))
                        .child(text(source).typo(Type::Subhead).text_color(color::muted()))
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
            .child(settings_kit::section(||copy("On this phone","本机"),entry_list_row(Icon::Photo,||copy("Manage storage","管理存储空间"),||copy("Images and records","图片与记录").into(),color::muted,||nav::push(Route::ManageStorage))))
            .child(settings_kit::section(|| s().backup_group_file(), file_group(restore)))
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
        }
        Err(failure) => error.set(Some(failure_copy(failure))),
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
                    || repeated.with(String::is_empty) || mismatch() || backup::status() == Status::Running)
                .on_press(save_key))),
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
            return;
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
            }
            Err(failure) => message.set(Some(failure_copy(failure))),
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
                    || backup::status() == Status::Running,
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
                .disabled(move || !dirty() || !snapshot().is_complete() || !backup::has_passphrase() || backup::status() == Status::Running)
                .on_press(save_folder))),
    )
}

fn status_line() -> String {
    match backup::status() {
        Status::Running => s().backup_running.to_owned(),
        Status::Failed(failure) => failure_copy(failure),
        Status::Idle => match backup::last_backup_ms() {
            Some(ms) => {
                let when = format!(
                    "{} {}",
                    s().long_date(clock::day_of(ms)),
                    clock::time_label(ms)
                );
                s().backup_last(&when)
            }
            None => s().backup_never.to_owned(),
        },
    }
}

fn restore_list(names: Vec<String>, restore: RestoreFlow) -> AnyElement {
    if names.is_empty() {
        return text(|| s().no_backups)
            .typo(Type::Subhead)
            .text_color(color::muted())
            .into_element();
    }
    view()
        .children(names.into_iter().map(|name| {
            // `11月13日 星期五 21:04`, or the name when it is not ours.
            let when_text = backup_file::created_ms(&name)
                .map(|ms| {
                    format!(
                        "{} {}",
                        s().long_date(clock::day_of(ms)),
                        clock::time_label(ms)
                    )
                })
                .unwrap_or_else(|| name.clone());
            let id = name.clone();
            let photos = backup_file::has_photos(&name);
            view().test_id(&id).child(
                row_button(move || restore.remote(name.clone())).child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(text(when_text).typo(Type::Body).text_color(color::ink()))
                        .child(when(
                            move || photos,
                            move || badge(s().with_photos, Tone::Neutral, None),
                        )),
                ),
            )
        }))
        .into_element()
}
