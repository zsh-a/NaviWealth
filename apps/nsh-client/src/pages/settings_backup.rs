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
    parts::{status_bar, top_bar},
    settings::entry_row,
    settings_backup_file::file_group,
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
        Failure::NoPassphrase => s().backup_no_passphrase().to_owned(),
        Failure::Unavailable => s().backup_unavailable().to_owned(),
    }
}

/// Shows whether automatic backups can run, followed by the latest outcome.
fn summary() -> String {
    let configured = backup::configured();
    let automatic = if configured {
        s().backup_auto_enabled
    } else {
        s().backup_auto_disabled
    };
    let outcome = match (backup::status(), backup::last_backup_ms()) {
        (Status::Idle, Some(ms)) => s().backup_last(&s().short_date(clock::day_of(ms))),
        (Status::Idle, None) if !configured => {
            return match backup::last_export_ms() {
                Some(ms) => format!(
                    "{automatic} · {}",
                    s().backup_last_export(&s().short_date(clock::day_of(ms)))
                ),
                None => automatic.to_owned(),
            };
        }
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
    entry_row(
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
    let (encryption, file, folder, actions) = form();
    nav_page()
        .title(|| SharedString::from(s().backup))
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(top_bar(|| s().backup.into(), nav::pop, None))
                .child(
                    scroll()
                        .flex_1()
                        .keyboard_dismiss_mode(KeyboardDismissMode::OnDrag)
                        .child(
                            view()
                                .px(px(space::GUTTER))
                                .pt_2()
                                .pb(move || px(safe_area().bottom.0 + 32.0))
                                .gap_3()
                                .child(group_label(|| s().backup_group_encryption))
                                .child(encryption)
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
                                                    "Excluded: API keys, model consent & market caches. Manual backups include meal photos; daily automatic backups omit photos.",
                                                    "不包含：API 密钥、模型授权与行情缓存。手动备份附带餐食照片，每日自动备份不含照片以保持轻量。",
                                                )
                                            })
                                            .typo(Type::Caption)
                                            .text_color(color::FAINT),
                                        ),
                                )
                                .child(view().h_3())
                                .child(group_label(|| s().backup_group_file()))
                                .child(file)
                                .child(view().h_3())
                                .child(group_label(|| s().backup_group_folder))
                                .child(folder)
                                .child(view().h_3())
                                .child(group_label(|| s().backup_group_restore))
                                .child(actions),
                        ),
                ),
        )
}

/// The page's groups, split out of one signal scope: the passphrase that
/// encrypts, backup files, the WebDAV folder, and its actions with the
/// restore list.
fn form() -> (
    impl IntoElement,
    impl IntoElement,
    impl IntoElement,
    impl IntoElement,
) {
    let kept = untracked(backup::folder);
    let url = signal(kept.url.clone());
    let username = signal(kept.username.clone());
    let password = signal(kept.password.clone());
    let passphrase = signal(String::new());
    // Backups in the folder, once listed for a restore.
    let listed = signal(None::<Vec<String>>);
    let listing = signal(false);
    let message = signal(None::<Note>);
    // A backup checked as a dry run, awaiting the owner's acknowledgement.
    let staged = signal(None::<crate::data::backup::Preview>);
    let checking = signal(false);

    let save = move || {
        let folder = Folder {
            url: url.get_untracked().trim().to_owned(),
            username: username.get_untracked().trim().to_owned(),
            password: password.get_untracked(),
        };
        let new_passphrase = passphrase.get_untracked();
        let new_passphrase = (!new_passphrase.is_empty()).then_some(new_passphrase);
        if !folder.is_complete()
            || new_passphrase
                .as_ref()
                .is_some_and(|p| p.chars().count() < MIN_PASSPHRASE)
            || (new_passphrase.is_none() && !untracked(backup::has_passphrase))
        {
            message.set(Some(Note {
                text: s().backup_not_configured.to_owned(),
                ok: false,
            }));
            return;
        }
        backup::configure(folder, new_passphrase);
        passphrase.set(String::new());
        message.set(None);
        tasks::spawn_app(async {
            let _ = backup::backup_now(true).await;
        });
    };
    let passphrase_short =
        move || passphrase.with(|p| !p.is_empty() && p.chars().count() < MIN_PASSPHRASE);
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

    let show_password = signal(false);
    let show_passphrase = signal(false);
    let folder = card()
        .p(px(space::CARD))
        .gap_4()
        .child(field(
            || s().webdav_url,
            text_input(url)
                .placeholder(|| "https://dav.jianguoyun.com/dav/NaviWealth".to_owned())
                .keyboard_type(KeyboardType::Url)
                .auto_capitalize(AutoCapitalize::None)
                .auto_correct(false),
        ))
        .child(field(
            || s().webdav_user,
            text_input(username)
                .auto_capitalize(AutoCapitalize::None)
                .auto_correct(false),
        ))
        .child(field(
            || s().webdav_password,
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text_input(password)
                        .masked(move || !show_password.get())
                        .auto_capitalize(AutoCapitalize::None)
                        .auto_correct(false)
                        .flex_1()
                        .min_w(px(0.0)),
                )
                .child(dynamic(move || {
                    let shown = show_password.get();
                    untracked(|| {
                        crate::ui::IconBtn::new(
                            if shown { Icon::EyeOff } else { Icon::Eye },
                            move || if shown { s().hide_key } else { s().show_key }.into(),
                        )
                        .on_press(move || show_password.set(!shown))
                    })
                })),
        ))
        .child(
            text(|| s().backup_note)
                .typo(Type::Caption)
                .text_color(color::MUTED),
        )
        .child(when(backup::has_folder, move || {
            Btn::new(crate::ui::Variant::Danger)
                .size(Size::Small)
                .label(|| copy("Remove WebDAV configuration", "清除 WebDAV 配置").into())
                .disabled(|| backup::status() == Status::Running)
                .on_press(move || {
                    tasks::spawn_app(async move {
                        let ok = confirm::destructive(
                            copy("Remove WebDAV configuration?", "清除 WebDAV 配置？"),
                            copy(
                                "Automatic cloud backups will stop. Files already in your WebDAV folder and your local backup passphrase are not deleted.",
                                "每日自动云备份将停止。WebDAV 目录中已有文件以及本机备份口令不会被删除。",
                            ),
                            s().cancel,
                            copy("Remove", "清除"),
                        )
                        .await;
                        if !ok {
                            return;
                        }
                        backup::clear_folder();
                        url.try_set(String::new());
                        username.try_set(String::new());
                        password.try_set(String::new());
                        listed.try_set(None);
                        message.try_set(None);
                    });
                })
        }));
    let encryption = card().p(px(space::CARD)).gap_3().child(
        field(
            || s().backup_passphrase,
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text_input(passphrase)
                        .label(|| s().backup_passphrase)
                        .masked(move || !show_passphrase.get())
                        .auto_capitalize(AutoCapitalize::None)
                        .auto_correct(false)
                        .placeholder(move || {
                            if backup::has_passphrase() {
                                s().backup_passphrase_kept.to_owned()
                            } else {
                                String::new()
                            }
                        })
                        .style_when(passphrase_short, |s| s.border_color(color::DANGER))
                        .flex_1()
                        .min_w(px(0.0)),
                )
                .child(dynamic(move || {
                    let shown = show_passphrase.get();
                    untracked(|| {
                        crate::ui::IconBtn::new(
                            if shown { Icon::EyeOff } else { Icon::Eye },
                            move || if shown { s().hide_key } else { s().show_key }.into(),
                        )
                        .on_press(move || show_passphrase.set(!shown))
                    })
                })),
        )
        .child(note(
            || Some(s().backup_passphrase_note.into()),
            passphrase_short,
        )),
    );
    let file = file_group(passphrase);
    let actions = card()
        .p(px(space::CARD))
        .gap_3()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child(
                    Btn::tonal()
                        .size(Size::Small)
                        .label(|| s().backup_save.into())
                        .busy(|| backup::status() == Status::Running)
                        .disabled(passphrase_short)
                        .on_press(save),
                )
                .child(
                    Btn::secondary()
                        .size(Size::Small)
                        .label(|| s().restore.into())
                        .busy(move || listing.get())
                        .disabled(|| !backup::configured() || backup::status() == Status::Running)
                        .on_press(list),
                ),
        )
        .child(
            text(status_line)
                .typo(Type::Subhead)
                .text_color(|| match backup::status() {
                    Status::Failed(_) => color::DANGER,
                    _ => color::MUTED,
                }),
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
        .child(when(
            move || checking.get(),
            || {
                text(|| copy("Checking the backup…", "正在检查备份…"))
                    .typo(Type::Subhead)
                    .text_color(color::MUTED)
            },
        ))
        .child(dynamic(move || {
            if let Some(preview) = staged.get() {
                return untracked(move || {
                    super::settings_restore::review(preview, staged, listed, message).into_element()
                });
            }
            let names = listed.get();
            untracked(move || {
                names
                    .map(|names| restore_list(names, staged, checking, message))
                    .unwrap_or_else(|| view().into_element())
            })
        }));
    (encryption, file, folder, actions)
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

fn restore_list(
    names: Vec<String>,
    staged: Signal<Option<crate::data::backup::Preview>>,
    checking: Signal<bool>,
    message: Signal<Option<Note>>,
) -> AnyElement {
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
                row_button(move || {
                    super::settings_restore::stage(name.clone(), staged, checking, message)
                })
                .child(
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
