//! One staged restore for both WebDAV and local files. No settings or records
//! change during verification; the final replacement requires acknowledgement.
use std::rc::Rc;

use nsh_core::prelude::*;

use crate::{
    features::{
        backup::{
            backup_file,
            ui::overview::{Note, failure_copy},
            workflow as backup,
            workflow::Preview,
        },
        settings::ui::connections::secure_field,
    },
    i18n::{catalog::copy, s},
    infrastructure::{backup::format::MIN_PASSPHRASE, database::Contents, tasks},
    ui::{
        Btn, Icon, Type, Typo, Variant, color, icon,
        sheet::{SheetMode, retained_after_close, sheet_header, task_sheet},
        toggle::checkbox_row,
    },
};

#[derive(Clone, PartialEq)]
enum Source {
    Remote(String),
    Local { name: String, bytes: Rc<Vec<u8>> },
}
impl Source {
    fn name(&self) -> &str {
        match self {
            Self::Remote(name) | Self::Local { name, .. } => name,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct RestoreFlow {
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
                Ok(safety) => {
                    let text = format!(
                        "{} {} {safety}",
                        s().restored,
                        copy(
                            "The previous data was kept as a safety copy on this phone:",
                            "恢复前的数据已作为安全副本保存在本机："
                        )
                    );
                    // The underlying page becomes actionable only after the
                    // native Close event, not when the exit starts. Keep
                    // the reviewed contents visible during the animation.
                    self.completed.try_set(Some(Note { text, ok: true }));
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
                            "Restore replaces the covered records. The backup's exact contents are available only after decryption and verification.",
                            "恢复会替换备份涵盖的记录。备份的确切内容需解密并校验后才能读取。"
                        )).typo(Type::Body).text_color(color::body()))
                        .child(secure_field(|| copy("Restore passphrase", "恢复口令"), self.phrase, show_key,
                            || if backup::has_passphrase() {
                                    copy("Leave empty to use the saved passphrase", "留空使用已保存的口令").to_owned()
                                } else { String::new() },
                            || false))
                        .child(text(copy(
                            "For older backups, enter the passphrase used when that backup was created. This never changes your saved passphrase.",
                            "旧备份需要创建它时的口令。这不会更改已保存的口令。"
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
                    text(copy("After restore", "恢复后"))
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
}

fn review(preview: Preview, understood: Signal<bool>) -> impl IntoElement {
    view().test_id("restore-review").gap_3()
        .child(text(copy("Check before restoring", "恢复前确认")).typo(Type::Headline).text_color(color::ink()))
        .child(impact(preview.backup, preview.current))
        // These rows are rendered only after the actual authenticated
        // decryption + integrity + migration/validation dry-run has succeeded.
        .child(view().gap_2().children([
            copy("Decrypt backup", "解密备份"),
            copy("Check integrity", "校验完整性"),
            copy("Check version compatibility", "检查版本兼容"),
            copy("Dry run · no writes", "预演恢复 · 不写入"),
        ].into_iter().map(|label| {
            view().flex_row().items_center().gap_2()
                .child(view().size(px(22.0)).rounded_full().bg(color::positive_soft())
                    .items_center().justify_center().child(icon(Icon::Check, 15.0, color::positive())))
                .child(text(label).typo(Type::Subhead).text_color(color::ink()).flex_1())
                .child(text(copy("Passed", "通过")).typo(Type::Caption).text_color(color::positive()))
        })))
        .child(text(copy(
            "Before replacing, a safety copy of the current data is kept on this phone. Older backups may cover only some data.",
            "替换前，会在本机保留一份当前数据的安全副本。旧版备份可能仅涵盖部分数据。"
        )).typo(Type::Caption).text_color(color::muted()))
        .child(view().p_3().child(checkbox_row(understood, || copy(
            "I understand the data on this phone will be replaced", "我了解本机数据将被替换"
        ).into())))
}
