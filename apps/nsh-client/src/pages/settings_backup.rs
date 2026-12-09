//! Backup and restore: the backup passphrase, backup files on this device
//! ([`super::settings_backup_file`]), a WebDAV folder with its account, and
//! the WebDAV restore list. It lives on its own page; Settings carries one
//! row that says whether the day is protected and when it was last backed up.

use nsh_base::nav_page;
use nsh_core::{
    element::{AutoCapitalize, KeyboardType, NavPage},
    prelude::*,
};

use super::{
    parts::{guarded_back, status_bar, task_footer, top_bar},
    settings::entry_list_row,
    settings_backup_file::file_group,
    settings_restore::RestoreFlow,
};
use crate::{
    data::{
        backup::{self, Failure, Status},
        clock, tasks,
        webdav::Folder,
    },
    domain::backup::{self as backup_file, MIN_PASSPHRASE},
    i18n::{catalog::copy, s},
    nav::{self, Route},
    ui::{
        Btn, Icon, Size, Type, Typo, color, confirm,
        feedback::{Tone, badge},
        field::{field, note, text_input},
        space,
        surface::{card, group_label, row_button},
    },
};

/// The most backups the restore list offers.
const LISTED: usize = 10;

pub fn failure_copy(failure: Failure) -> String {
    match failure {
        Failure::NotConfigured => s().backup_not_configured.to_owned(),
        Failure::Busy => s().backup_running.to_owned(),
        Failure::Network => s().backup_network.to_owned(),
        Failure::Unauthorized => s().backup_unauthorized.to_owned(),
        Failure::Server(status) => s().backup_server(status),
        Failure::WrongPassphrase => s().backup_wrong_passphrase.to_owned(),
        Failure::NotABackup => s().backup_not_backup.to_owned(),
        Failure::Newer => s().backup_newer.to_owned(),
        Failure::Storage => s().backup_storage.to_owned(),
        Failure::IncompatibleExtensions => copy(
            "Replace incompatible extension packages before exporting a backup.",
            "请先替换不兼容的扩展包，再导出备份。",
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

/// Shows whether automatic backups can run, followed by the latest outcome.
fn summary() -> String {
    if !backup::configured() {
        let state = s().not_set_up;
        return match backup::last_export_ms() {
            Some(ms) => format!(
                "{state} · {}",
                s().backup_last_export(&s().short_date(clock::day_of(ms)))
            ),
            None => state.to_owned(),
        };
    }
    let automatic = if backup::automatic_enabled() {
        s().backup_auto_enabled
    } else {
        s().backup_auto_disabled
    };
    let outcome = match (backup::status(), backup::last_backup_ms()) {
        (Status::Idle, Some(ms)) => s().backup_last(&s().short_date(clock::day_of(ms))),
        _ => status_line(),
    };
    format!("{automatic} · {outcome}")
}

fn tint() -> AdaptiveColor {
    match backup::status() {
        Status::Failed(_) => color::DANGER,
        Status::Idle if backup::configured() && backup::last_backup_ms().is_some() => {
            color::POSITIVE
        }
        Status::Idle if backup::configured() && backup::last_backup_ms().is_none() => {
            color::CAUTION
        }
        _ => color::MUTED,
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
pub(super) struct Note {
    pub(super) text: String,
    pub(super) ok: bool,
}

/// The backup page: the passphrase, backup files, the WebDAV folder and
/// its restore list. The passphrase comes first because every way of
/// backing up uses it.
pub fn backup_page() -> NavPage {
    let (status, encryption, file, folder, actions, restore, back, footer) = form();
    nav_page()
        .title(|| SharedString::from(s().backup))
        .header_visible(false)
        .status_bar(status_bar)
        .pop_on_back(false)
        .on_back_press(back)
        .child(
            crate::ui::surface::viewport()
                .child(top_bar(|| s().backup.into(), back, None))
                .child(
                    scroll()
                        .flex_1()
                        .min_h(px(0.0))
                        .keyboard_dismiss_mode(KeyboardDismissMode::OnDrag)
                        .child(
                            view()
                                .px(px(space::GUTTER))
                                .pt_2()
                                .pb_safe_area_plus(px(12.0))
                                .gap_3()
                                .child(status)
                                .child(view().gap_2().child(group_label(|| s().backup_group_encryption)).child(encryption))
                                .child(
                                    view()
                                        .px_1()
                                        .gap(px(4.0))
                                        .child(
                                            text(|| {
                                                copy(
                                                    "Includes: ledger, holdings, meals, weights, Garmin days, conversations & saved memories.",
                                                    "包含内容：账本、持仓、餐食、体重、Garmin 数据、对话与已保存记忆。",
                                                )
                                            })
                                            .typo(Type::Caption)
                                            .text_color(color::MUTED),
                                        )
                                        .child(
                                            text(|| {
                                                copy(
                                                    "Excluded: API keys, model consent & market caches. Manual backups can include record and conversation photos; daily automatic backups omit photos.",
                                                    "不包含：API 密钥、模型授权与行情缓存。手动备份可包含记录及对话照片，每日自动备份不含照片以保持轻量。",
                                                )
                                            })
                                            .typo(Type::Caption)
                                            .text_color(color::MUTED),
                                        ),
                                )
                                .child(view().gap_2().child(group_label(|| s().backup_group_file())).child(file))
                                .child(view().gap_2().child(group_label(|| s().backup_group_folder)).child(folder))
                                .child(view().gap_2().child(group_label(|| s().backup_group_restore)).child(actions)),
                        ),
                )
                .child(footer)
                .child(restore),
        )
}

/// Shared masked field: no secret is displayed unless the owner reveals it.
pub(super) fn secure_field(
    label: impl Fn() -> &'static str + Copy + 'static,
    value: Signal<String>,
    shown: Signal<bool>,
    placeholder: impl Fn() -> String + 'static,
    invalid: impl Fn() -> bool + 'static,
) -> impl IntoElement {
    field(
        label,
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                text_input(value)
                    .label(label)
                    .masked(move || !shown.get())
                    .auto_capitalize(AutoCapitalize::None)
                    .auto_correct(false)
                    .placeholder(placeholder)
                    .style_when(invalid, |style| style.border_color(color::DANGER))
                    .flex_1()
                    .min_w(px(0.0)),
            )
            .child(dynamic(move || {
                let visible = shown.get();
                untracked(|| {
                    crate::ui::IconBtn::new(
                        if visible { Icon::EyeOff } else { Icon::Eye },
                        move || if visible { s().hide_key } else { s().show_key }.into(),
                    )
                    .on_press(move || shown.set(!visible))
                })
            })),
    )
}

fn form() -> (
    impl IntoElement,
    impl IntoElement,
    impl IntoElement,
    impl IntoElement,
    impl IntoElement,
    impl IntoElement,
    impl Fn() + Copy,
    impl IntoElement,
) {
    let kept = untracked(backup::folder);
    let url = signal(kept.url.clone());
    let username = signal(kept.username.clone());
    let password = signal(kept.password.clone());
    let passphrase = signal(String::new());
    let repeated = signal(String::new());
    let listed = signal(None::<Vec<String>>);
    let listing = signal(false);
    let message = signal(None::<Note>);
    let restore = RestoreFlow::new(message);
    let say = move |text: String, ok| message.set(Some(Note { text, ok }));
    let back_up = move || {
        message.set(None);
        tasks::spawn_app(async {
            let _ = backup::backup_now(true).await;
        });
    };
    let typed_folder = move || Folder {
        url: url.get().trim().to_owned(),
        username: username.get().trim().to_owned(),
        password: password.get(),
    };
    let folder_dirty = move || typed_folder() != backup::folder();
    let phrase_dirty =
        move || passphrase.with(|p| !p.is_empty()) || repeated.with(|p| !p.is_empty());
    let dirty = move || folder_dirty() || phrase_dirty();
    let exit = guarded_back(dirty, || false, nav::pop);
    let back = move || {
        if restore.is_open() {
            restore.close();
        } else {
            exit();
        }
    };
    let save_folder = move || {
        let folder = untracked(typed_folder);
        if !folder.is_complete() || !untracked(backup::has_passphrase) {
            say(s().backup_not_configured.to_owned(), false);
            return;
        }
        match backup::configure(folder) {
            Ok(()) => {
                dismiss_keyboard();
                back_up();
            }
            Err(failure) => say(failure_copy(failure), false),
        }
    };
    let save_key = move || match backup::save_passphrase(
        passphrase.get_untracked(),
        &repeated.get_untracked(),
    ) {
        Ok(()) => {
            passphrase.set(String::new());
            repeated.set(String::new());
            dismiss_keyboard();
            say(
                copy("Backup passphrase saved", "备份口令已保存").to_owned(),
                true,
            );
        }
        Err(failure) => say(failure_copy(failure), false),
    };
    let list = move || {
        listing.set(true);
        message.set(None);
        spawn(async move {
            let found = backup::list().await;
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

    let status = card()
        .p(px(space::CARD))
        .gap_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(crate::ui::icon(Icon::CloudLock, 26.0, color::ACCENT_INK))
                .child(
                    view()
                        .flex_1()
                        .gap_1()
                        .child(
                            text(|| copy("WebDAV backup", "WebDAV 备份"))
                                .typo(Type::Headline)
                                .text_color(color::INK),
                        )
                        .child(text(summary).typo(Type::Subhead).text_color(tint)),
                ),
        )
        .child(
            Btn::tonal()
                .icon(Icon::CloudLock)
                .label(|| copy("Back up now", "立即备份").into())
                .busy(|| backup::status() == Status::Running)
                .disabled(|| !backup::configured())
                .on_press(back_up),
        )
        .child(when(backup::configured, || {
            view()
                .gap_1()
                .child(crate::ui::toggle::bound_switch(
                    backup::automatic_enabled,
                    |enabled| {
                        backup::set_automatic(enabled);
                        if enabled {
                            tasks::spawn_app(async {
                                let _ = backup::backup_now(false).await;
                            });
                        }
                    },
                    || copy("Automatic backup", "自动备份").into(),
                ))
                .child(
                    text(copy(
                        "Once a day when opening or returning to the app",
                        "每天打开或返回 App 时备份一次",
                    ))
                    .typo(Type::Caption)
                    .text_color(color::MUTED),
                )
        }))
        .child(when(
            move || !dirty() && message.with(Option::is_some),
            move || {
                text(move || message.get().map(|note| note.text).unwrap_or_default())
                    .typo(Type::Subhead)
                    .text_color(move || match message.get() {
                        Some(note) if note.ok => color::POSITIVE,
                        _ => color::DANGER,
                    })
            },
        ));

    let show_password = signal(false);
    let folder = card().p(px(space::CARD)).gap_3()
        .child(field(|| s().webdav_url, text_input(url)
            .label(|| s().webdav_url)
            .placeholder(|| "https://dav.jianguoyun.com/dav/NaviWealth".to_owned())
            .keyboard_type(KeyboardType::Url).auto_capitalize(AutoCapitalize::None).auto_correct(false)))
        .child(field(|| s().webdav_user, text_input(username).label(|| s().webdav_user).auto_capitalize(AutoCapitalize::None).auto_correct(false)))
        .child(secure_field(|| s().webdav_password, password, show_password, String::new, || false))
        .child(text(|| s().backup_note).typo(Type::Caption).text_color(color::MUTED))
        .child(note(move || (!typed_folder().is_complete() || !backup::has_passphrase())
            .then(|| s().backup_not_configured.into()), || false))
        .child(when(backup::has_folder, move || {
            Btn::new(crate::ui::Variant::Danger)
                .size(Size::Small)
                .label(|| copy("Remove WebDAV configuration", "清除 WebDAV 配置").into())
                .disabled(|| backup::status() == Status::Running)
                .on_press(move || {
                    tasks::spawn_app(async move {
                        let ok = confirm::destructive(
                            copy("Remove WebDAV configuration?", "清除 WebDAV 配置？"),
                            copy("Automatic cloud backups will stop. Files already in your WebDAV folder and your local backup passphrase are not deleted.",
                                 "每日自动云备份将停止。WebDAV 目录中已有文件以及本机备份口令不会被删除。"),
                            s().cancel, copy("Remove", "清除"),
                        ).await;
                        if !ok { return; }
                        backup::clear_folder();
                        url.try_set(String::new()); username.try_set(String::new()); password.try_set(String::new());
                        listed.try_set(None); message.try_set(None);
                    });
                })
        }));
    let passphrase_short =
        move || passphrase.with(|p| !p.is_empty() && p.chars().count() < MIN_PASSPHRASE);
    let mismatch = move || repeated.with(|p| !p.is_empty() && *p != passphrase.get());
    let encryption = card().p(px(space::CARD)).gap_3()
        .child(secure_field(|| s().backup_passphrase, passphrase, signal(false), || {
            if backup::has_passphrase() { s().backup_passphrase_kept.to_owned() } else { String::new() }
        }, passphrase_short))
        .child(secure_field(|| copy("Confirm backup passphrase", "确认备份口令"), repeated, signal(false), String::new, mismatch))
        .child(note(|| Some(s().backup_passphrase_note.into()), passphrase_short))
        .child(note(move || mismatch().then(|| copy("The passphrases do not match.", "两次输入的口令不一致。").into()), || true))
        .child(text(|| copy("Changing the passphrase affects future backups only. Older backups still need their original passphrase.",
            "更改口令仅影响之后的备份。旧备份仍需使用当时的口令。")).typo(Type::Caption).text_color(color::MUTED))
        ;
    let footer = when(dirty, move || {
        task_footer(
            view()
                .gap_2()
                .child(when(
                    move || message.with(Option::is_some),
                    move || {
                        text(move || message.get().map(|note| note.text).unwrap_or_default())
                            .typo(Type::Subhead)
                            .text_color(move || {
                                if message.get().is_some_and(|note| note.ok) {
                                    color::POSITIVE
                                } else {
                                    color::DANGER
                                }
                            })
                    },
                ))
                .child(when(phrase_dirty, move || {
                    Btn::primary()
                        .label(|| copy("Save passphrase", "保存口令").into())
                        .disabled(move || {
                            passphrase.with(|p| p.chars().count() < MIN_PASSPHRASE)
                                || repeated.with(String::is_empty)
                                || mismatch()
                                || backup::status() == Status::Running
                        })
                        .on_press(save_key)
                }))
                .child(when(folder_dirty, move || {
                    dynamic(move || {
                        let button = if phrase_dirty() {
                            Btn::tonal()
                        } else {
                            Btn::primary()
                        };
                        button
                            .label(|| s().backup_save.into())
                            .busy(|| backup::status() == Status::Running)
                            .disabled(move || {
                                !typed_folder().is_complete() || !backup::has_passphrase()
                            })
                            .on_press(save_folder)
                    })
                })),
        )
    });
    let file = file_group(restore);
    let actions = card()
        .p(px(space::CARD))
        .gap_3()
        .child(
            Btn::secondary()
                .size(Size::Small)
                .label(|| s().restore.into())
                .busy(move || listing.get())
                .disabled(|| !backup::has_folder() || backup::status() == Status::Running)
                .on_press(list),
        )
        .child(dynamic(move || {
            listed
                .get()
                .map(|names| untracked(|| restore_list(names, restore)))
                .unwrap_or_else(|| view().into_element())
        }));
    (
        status,
        encryption,
        file,
        folder,
        actions,
        restore.sheet(),
        back,
        footer,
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
            .text_color(color::MUTED)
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
                        .child(text(when_text).typo(Type::Body).text_color(color::INK))
                        .child(when(
                            move || photos,
                            move || badge(s().with_photos, Tone::Neutral, None),
                        )),
                ),
            )
        }))
        .into_element()
}
