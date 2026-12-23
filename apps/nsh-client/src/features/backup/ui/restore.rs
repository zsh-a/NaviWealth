//! One staged restore for both WebDAV and local files. No settings or records
//! change during verification; the final replacement requires acknowledgement.
use nsh_core::prelude::*;

use crate::{
    features::{
        backup::{
            backup_file,
            contents::Contents,
            ui::overview::{Note, failure_copy, missing_photos},
            workflow as backup,
            workflow::{Impact, Preview, Source},
        },
        settings::ui::connections::secure_field,
    },
    i18n::{catalog::copy, s},
    infrastructure::{backup::format::MIN_PASSPHRASE, tasks},
    ui::{
        Btn, Type, Typo, Variant, color,
        sheet::{SheetMode, retained_after_close, sheet_header, task_sheet},
        toggle::checkbox_row,
    },
};

#[derive(Clone, PartialEq)]
enum Stage {
    Idle,
    Checking,
    Review(Preview),
    Restoring(Impact),
    Closing(Option<Impact>),
}

impl Stage {
    fn impact(&self) -> Option<Impact> {
        match self {
            Self::Review(preview) => Some(preview.impact),
            Self::Restoring(impact) => Some(*impact),
            Self::Closing(impact) => *impact,
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct RestoreFlow {
    safety: Signal<Option<String>>,
    source: Signal<Option<Source>>,
    phrase: Signal<String>,
    stage: Signal<Stage>,
    understood: Signal<bool>,
    settings: Signal<bool>,
    error: Signal<Option<String>>,
    message: Signal<Option<Note>>,
}

impl RestoreFlow {
    pub(crate) fn new(message: Signal<Option<Note>>) -> Self {
        Self {
            safety: signal(backup_file::latest_safety()),
            source: signal(None),
            phrase: signal(String::new()),
            stage: signal(Stage::Idle),
            understood: signal(false),
            settings: signal(true),
            error: signal(None),
            message,
        }
    }

    fn open(self, source: Source) {
        if untracked(|| self.is_open()) {
            return;
        }
        self.phrase.set(String::new());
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
    pub(crate) fn local(self, file: backup::LocalFile) {
        self.open(Source::Local(file));
    }

    pub(crate) fn is_open(self) -> bool {
        self.source.with(Option::is_some) || self.stage.with(|s| matches!(s, Stage::Closing(..)))
    }

    pub(crate) fn close(self) {
        if !self
            .stage
            .with_untracked(|s| matches!(s, Stage::Idle | Stage::Review(_)))
        {
            return;
        }
        self.stage
            .set(Stage::Closing(self.stage.with_untracked(Stage::impact)));
        self.source.set(None);
    }

    fn finish_close(self) {
        self.stage.set(Stage::Idle);
        self.phrase.set(String::new());
        self.error.set(None);
    }

    fn verify(self) {
        let Some(source) = self.source.get_untracked() else {
            return;
        };
        if !self.stage.with_untracked(|s| matches!(s, Stage::Idle)) {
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
        self.stage.set(Stage::Checking);
        tasks::spawn_app(async move {
            match backup::preview(source, typed).await {
                Ok(preview) => {
                    self.phrase.try_set(String::new());
                    self.understood.try_set(false);
                    self.settings.try_set(preview.impact.backup.settings);
                    self.stage.try_set(Stage::Review(preview));
                }
                Err(failure) => {
                    self.stage.try_set(Stage::Idle);
                    self.error.try_set(Some(failure_copy(failure)));
                }
            }
        });
    }

    fn restore(self) {
        if !self.understood.get_untracked() {
            return;
        }
        // Transfer the verified bytes to the worker. Only the counts stay on screen.
        let mut verified = None;
        self.stage.update(|stage| {
            if let Stage::Review(preview) = stage {
                let impact = preview.impact;
                verified = Some(std::mem::replace(stage, Stage::Restoring(impact)));
            }
        });
        let Some(Stage::Review(preview)) = verified else {
            return;
        };
        let impact = preview.impact;
        let settings = self.settings.get_untracked();
        self.error.set(None);
        tasks::spawn_app(async move {
            match backup::restore_previewed(preview, settings).await {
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
                    self.message.set(Some(Note {
                        text,
                        ok: missing == 0,
                    }));
                    self.stage.try_set(Stage::Closing(Some(impact)));
                    self.source.try_set(None);
                }
                Err(failure) => {
                    self.stage.try_set(Stage::Idle);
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
        let name = match source {
            Source::Remote(name) => name.strip_prefix("backups/").unwrap_or(&name).to_owned(),
            Source::Local(file) => file.name,
            Source::Safety(_) => {
                copy("Previous state on this phone", "本机上一次恢复前的状态").to_owned()
            }
        };
        let impact = computed(move || self.stage.with(Stage::impact));
        let checking = move || self.stage.with(|s| matches!(s, Stage::Checking));
        let restoring = move || self.stage.with(|s| matches!(s, Stage::Restoring(_)));
        let show_key = signal(false);
        let close = move || self.close();
        task_sheet(
            move || self.source.with(Option::is_some), close,
            move || if impact.get().is_none() { SheetMode::Editor } else { SheetMode::Detail },
            sheet_header(|| s().restore_title.into(), None, || s().close.into(), close),
            view().gap_4()
                .pointer_events(move || if checking() || restoring() { PointerEvents::None } else { PointerEvents::Auto })
                .child(text(name).typo(Type::Subhead).text_color(color::muted()))
                .child(dynamic(move || match impact.get() {
                    Some(preview) => untracked(|| review(preview, self.understood, self.settings).into_element()),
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
                        .child(when(checking, || {
                            text(copy("Opening and checking the backup…", "正在解密并校验备份…")).typo(Type::Subhead).text_color(color::muted())
                        }))
                        .into_element()
                }))
                .child(when(move || self.error.get().is_some(), move || {
                    text(move || self.error.get().unwrap_or_default()).typo(Type::Subhead).text_color(color::danger())
                })),
            dynamic(move || {
                    if impact.get().is_some() {
                        Btn::new(Variant::Danger)
                            .label(|| s().restore_confirm.into())
                            .busy(restoring)
                            .disabled(move || !self.understood.get() || restoring() || self.source.with(Option::is_none))
                            .on_press(move || self.restore()).into_element()
                    } else {
                        Btn::primary().label(|| copy("Verify backup", "校验备份").into())
                            .busy(checking)
                            .disabled(move || self.source.with(Option::is_none))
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

fn review(preview: Impact, understood: Signal<bool>, settings: Signal<bool>) -> impl IntoElement {
    let missing = preview.missing;
    let photos = format!(
        "{} {}",
        copy("Photos included:", "包含照片："),
        preview.photos
    );
    view().test_id("restore-review").gap_3()
        .child(text(copy("Check before restoring", "恢复前确认")).typo(Type::Headline).text_color(color::ink()))
        .child(impact(preview.backup, preview.current))
        .child(when(move || preview.backup.settings, move || {
            view().gap_1()
                .child(row(copy("Model profiles", "模型配置"), preview.backup.models, preview.current.models))
                .child(crate::ui::toggle::switch_row(settings, || copy("Restore personal settings", "恢复个人设置").into()))
                .child(text(move || if settings.get() {
                    copy("Replace your profile, goals, appearance and preferences. Keys and passwords stay on this device.",
                        "替换身体资料、目标、外观、模型和使用偏好。密钥和密码不会从备份导入。")
                } else {
                    copy("Keep this phone’s settings. The monthly budget follows the ledger.",
                        "保留本机设置。月预算仍随账本恢复。")
                }).typo(Type::Caption).text_color(color::muted()))
        }))
        .child(when(move || !preview.backup.settings, || text(copy(
            "This backup has no personal settings. This phone’s settings will be kept.",
            "备份中没有个人设置，将保留本机设置。"
        )).typo(Type::Subhead).text_color(color::muted())))
        .child(text(photos).typo(Type::Subhead).text_color(color::body()))
        .child(when(move || missing > 0, move || text(missing_photos(missing)).typo(Type::Subhead).text_color(color::caution())))
        .child(text(copy(
            "This phone keeps one encrypted copy of your records, settings and available photos from before the last restore.",
            "本机会保留最近一次恢复前的加密副本，包含当时的记录、设置和可用照片。"
        )).typo(Type::Caption).text_color(color::muted()))
        .child(view().p_3().child(checkbox_row(understood, || copy(
            "I understand the data on this phone will be replaced", "我了解本机数据将被替换"
        ).into())))
}
