//! One staged restore for both WebDAV and local files. No settings or records
//! change during verification; the final replacement requires acknowledgement.
use std::rc::Rc;

use nsh_core::prelude::*;

use crate::{
    features::{
        backup::{
            backup_file,
            ui::overview::{Note, failure_copy, missing_photos},
            workflow as backup,
            workflow::Preview,
        },
        settings::ui::connections::secure_field,
    },
    i18n::{catalog::copy, s},
    infrastructure::{backup::format::MIN_PASSPHRASE, database::Contents, tasks},
    ui::{
        Btn, Type, Typo, Variant, color,
        sheet::{SheetMode, retained_after_close, sheet_header, task_sheet},
        toggle::checkbox_row,
    },
};

#[derive(Clone, PartialEq)]
enum Source {
    Remote(String),
    Safety(String),
    Local { name: String, bytes: Rc<Vec<u8>> },
}
impl Source {
    fn name(&self) -> &str {
        match self {
            Self::Remote(name) | Self::Local { name, .. } => name,
            Self::Safety(_) => copy("Previous state on this phone", "本机上一次恢复前的状态"),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct RestoreFlow {
    safety: Signal<Option<String>>,
    source: Signal<Option<Source>>,
    phrase: Signal<String>,
    preview: Signal<Option<Preview>>,
    checking: Signal<bool>,
    restoring: Signal<bool>,
    closing: Signal<bool>,
    understood: Signal<bool>,
    error: Signal<Option<String>>,
    message: Signal<Option<Note>>,
    completed: Signal<Option<Note>>,
}

impl RestoreFlow {
    pub(crate) fn new(message: Signal<Option<Note>>) -> Self {
        Self {
            safety: signal(backup_file::latest_safety()),
            source: signal(None),
            phrase: signal(String::new()),
            preview: signal(None),
            checking: signal(false),
            restoring: signal(false),
            closing: signal(false),
            understood: signal(false),
            error: signal(None),
            message,
            completed: signal(None),
        }
    }

    fn open(self, source: Source) {
        if self.checking.get_untracked()
            || self.restoring.get_untracked()
            || self.closing.get_untracked()
        {
            return;
        }
        self.phrase.set(String::new());
        self.preview.set(None);
        self.understood.set(false);
        self.error.set(None);
        self.message.set(None);
        self.source.set(Some(source));
    }

    pub(super) fn has_safety(self) -> bool {
        self.safety.with(Option::is_some)
    }

    pub(super) fn previous(self) {
        if let Some(name) = self.safety.get_untracked() {
            self.open(Source::Safety(name));
        }
    }

    pub(crate) fn remote(self, name: String) {
        self.open(Source::Remote(name));
    }
    pub(crate) fn local(self, name: String, bytes: Vec<u8>) {
        self.open(Source::Local {
            name,
            bytes: Rc::new(bytes),
        });
    }

    pub(crate) fn is_open(self) -> bool {
        self.source.with(Option::is_some) || self.closing.get()
    }

    pub(crate) fn close(self) {
        if self.checking.get_untracked()
            || self.restoring.get_untracked()
            || self.closing.get_untracked()
        {
            return;
        }
        self.closing.set(true);
        self.source.set(None);
    }

    fn finish_close(self) {
        self.preview.set(None);
        self.phrase.set(String::new());
        self.error.set(None);
        self.closing.set(false);
        if let Some(note) = self.completed.get_untracked() {
            self.completed.set(None);
            self.message.set(Some(note));
        }
    }

    fn verify(self) {
        let Some(source) = self.source.get_untracked() else {
            return;
        };
        if self.checking.get_untracked()
            || self.restoring.get_untracked()
            || self.closing.get_untracked()
        {
            return;
        }
        self.error.set(None);
        let typed = self.phrase.get_untracked();
        if (!typed.is_empty() || !backup::has_passphrase())
            && typed.chars().count() < MIN_PASSPHRASE
        {
            self.error
                .set(Some(failure_copy(backup::Failure::NoPassphrase)));
            return;
        }
        dismiss_keyboard();
        self.checking.set(true);
        tasks::spawn_app(async move {
            let result = match source {
                Source::Remote(name) => backup::preview(name, typed).await,
                Source::Safety(name) => match backup_file::read_safety(name).await {
                    Ok(file) => backup_file::preview(file, typed).await,
                    Err(error) => Err(error),
                },
                Source::Local { bytes, .. } => backup_file::preview((*bytes).clone(), typed).await,
            };
            self.checking.try_set(false);
            match result {
                Ok(preview) => {
                    self.phrase.try_set(String::new());
                    self.understood.try_set(false);
                    self.preview.try_set(Some(preview));
                }
                Err(failure) => {
                    self.error.try_set(Some(failure_copy(failure)));
                }
            };
        });
    }

    fn restore(self) {
        let Some(preview) = self.preview.get_untracked() else {
            return;
        };
        if !self.understood.get_untracked()
            || self.restoring.get_untracked()
            || self.closing.get_untracked()
        {
            return;
        }
        self.restoring.set(true);
        self.error.set(None);
        tasks::spawn_app(async move {
            let result = backup::restore_previewed(preview).await;
            self.restoring.try_set(false);
            match result {
                Ok(missing) => {
                    self.safety.try_set(backup_file::latest_safety());
                    let text = if missing == 0 {
                        s().restored.to_owned()
                    } else {
                        format!(
                            "{} · {} {}",
                            s().restored,
                            copy("Safety copy ·", "安全副本 ·"),
                            missing_photos(missing)
                        )
                    };
                    // The underlying page becomes actionable only after the
                    // native Close event, not when the exit starts. Keep
                    // the reviewed contents visible during the animation.
                    self.completed.try_set(Some(Note {
                        text,
                        ok: missing == 0,
                    }));
                    self.closing.try_set(true);
                    self.source.try_set(None);
                }
                Err(failure) => {
                    if failure == backup::Failure::ChangedSinceCheck {
                        self.preview.try_set(None);
                    }
                    self.understood.try_set(false);
                    self.error.try_set(Some(failure_copy(failure)));
                }
            }
        });
    }

    pub(crate) fn sheet(self) -> impl IntoElement {
        retained_after_close(
            move || self.source.get(),
            move |source| self.render_sheet(source).into_element(),
            move || self.finish_close(),
        )
    }

    fn render_sheet(self, source: Source) -> impl IntoElement {
        let show_key = signal(false);
        // Reopening the sheet always masks the key.
        effect(move || {
            if self.source.get().is_some() {
                show_key.set(false);
            }
        });
        let close = move || self.close();
        task_sheet(
            move || self.source.with(Option::is_some), close,
            move || if self.preview.with(Option::is_none) { SheetMode::Editor } else { SheetMode::Detail },
            sheet_header(|| s().restore_title.into(), None, || s().close.into(), close),
            view().gap_4()
                .child(text(source.name().to_owned()).typo(Type::Subhead).text_color(color::muted()))
                .child(dynamic(move || match self.preview.get() {
                    Some(preview) => untracked(|| review(preview, self.understood).into_element()),
                    None => view().gap_3()
                        .child(text(copy(
                            "Verify the backup to compare it with this phone before replacing any records.",
                            "先校验备份，对比本机记录后再决定是否替换。"
                        )).typo(Type::Body).text_color(color::body()))
                        .child(secure_field(|| copy("Restore passphrase", "恢复口令"), self.phrase, show_key,
                            || if backup::has_passphrase() {
                                    copy("Leave empty to use the saved passphrase", "留空使用已保存的口令").to_owned()
                                } else { String::new() },
                            || false))
                        .child(text(copy(
                            "Enter the passphrase used to create this backup. Your saved passphrase won’t change.",
                            "请输入创建备份时的口令，不会更改已保存的口令。"
                        )).typo(Type::Caption).text_color(color::muted()))
                        .child(when(move || self.checking.get(), || {
                            text(copy("Opening and checking the backup…", "正在解密并校验备份…")).typo(Type::Subhead).text_color(color::muted())
                        }))
                        .into_element()
                }))
                .child(when(move || self.error.get().is_some(), move || {
                    text(move || self.error.get().unwrap_or_default()).typo(Type::Subhead).text_color(color::danger())
                })),
            dynamic(move || {
                    if self.preview.with(Option::is_some) {
                        Btn::new(Variant::Danger)
                            .label(|| s().restore_confirm.into())
                            .busy(move || self.restoring.get())
                            .disabled(move || !self.understood.get() || self.restoring.get() || self.closing.get())
                            .on_press(move || self.restore()).into_element()
                    } else {
                        Btn::primary().label(|| copy("Verify backup", "校验备份").into())
                            .busy(move || self.checking.get())
                            .disabled(move || self.closing.get())
                            .on_press(move || self.verify()).into_element()
                    }
                }),
        )
    }
}

fn row(label: &'static str, backup: i64, current: i64) -> impl IntoElement {
    view()
        .flex_row()
        .items_baseline()
        .gap_2()
        .child(
            text(label)
                .typo(Type::Subhead)
                .text_color(color::body())
                .flex_1(),
        )
        .child(
            text(backup.to_string())
                .typo(Type::Subhead)
                .tabular_nums()
                .text_color(color::ink())
                .w(px(72.0))
                .text_right(),
        )
        .child(
            text(current.to_string())
                .typo(Type::Subhead)
                .tabular_nums()
                .text_color(color::muted())
                .w(px(72.0))
                .text_right(),
        )
}

fn impact(backup: Contents, current: Contents) -> impl IntoElement {
    view()
        .py_3()
        .gap_3()
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1())
                .child(
                    text(copy("Backup", "恢复后"))
                        .typo(Type::Label)
                        .text_color(color::muted())
                        .w(px(72.0))
                        .text_right(),
                )
                .child(
                    text(copy("This phone", "本机"))
                        .typo(Type::Label)
                        .text_color(color::muted())
                        .w(px(72.0))
                        .text_right(),
                ),
        )
        .child(row(
            copy("Accounts", "账户"),
            backup.accounts,
            current.accounts,
        ))
        .child(row(
            copy("Transactions", "交易"),
            backup.transactions,
            current.transactions,
        ))
        .child(row(copy("Meals", "餐食"), backup.meals, current.meals))
        .child(row(
            copy("Weights", "体重"),
            backup.weights,
            current.weights,
        ))
        .child(row(
            copy("Conversations", "对话"),
            backup.conversations,
            current.conversations,
        ))
        .child(row(
            copy("Saved memories", "已存记忆"),
            backup.memories,
            current.memories,
        ))
        .child(row(
            copy("Tracking entries", "追踪记录"),
            backup.events,
            current.events,
        ))
        .child(row(
            copy("Installed packages", "已安装扩展包"),
            backup.packages,
            current.packages,
        ))
}

fn review(preview: Preview, understood: Signal<bool>) -> impl IntoElement {
    let missing = preview.missing;
    let photos = format!(
        "{} {}",
        copy("Photos included:", "包含照片："),
        preview.photos
    );
    view().test_id("restore-review").gap_3()
        .child(text(copy("Check before restoring", "恢复前确认")).typo(Type::Headline).text_color(color::ink()))
        .child(impact(preview.backup, preview.current))
        .child(text(photos).typo(Type::Subhead).text_color(color::body()))
        .child(when(move || missing > 0, move || text(missing_photos(missing)).typo(Type::Subhead).text_color(color::caution())))
        .child(text(copy(
            "This phone keeps one encrypted copy of your records and available photos from before the last restore.",
            "本机会保留最近一次恢复前的加密副本，包含当时的记录和可用照片。"
        )).typo(Type::Caption).text_color(color::muted()))
        .child(view().p_3().child(checkbox_row(understood, || copy(
            "I understand the data on this phone will be replaced", "我了解本机数据将被替换"
        ).into())))
}
