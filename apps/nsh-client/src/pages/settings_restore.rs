//! Staged restore (V5, R2): the chosen backup is fetched, opened with the passphrase and checked
//! as a dry run first; its impact is shown against what this phone holds; the owner acknowledges
//! that everything is replaced; then a safety copy is kept and the data is replaced atomically.

use nsh_core::prelude::*;

use super::settings_backup::{Note, failure_copy};
use crate::{
    data::{
        backup::{self, Preview},
        db::Contents,
        tasks,
    },
    i18n::{catalog::copy, s},
    ui::{Btn, Size, Type, Typo, Variant, color, surface::card, toggle::checkbox_row},
};

/// Starts stage one for `name`: nothing changes until the preview is confirmed.
pub(super) fn stage(
    name: String,
    staged: Signal<Option<Preview>>,
    checking: Signal<bool>,
    message: Signal<Option<Note>>,
) {
    checking.set(true);
    message.set(None);
    tasks::spawn_app(async move {
        let result = backup::preview(name).await;
        checking.try_set(false);
        match result {
            Ok(preview) => {
                staged.try_set(Some(preview));
            }
            Err(failure) => {
                message.try_set(Some(Note {
                    text: failure_copy(failure),
                    ok: false,
                }));
            }
        }
    });
}

fn row(label: &'static str, backup: i64, current: i64) -> impl IntoElement {
    view()
        .flex_row()
        .gap_2()
        .child(
            text(label)
                .typo(Type::Subhead)
                .text_color(color::BODY)
                .flex_1(),
        )
        .child(
            text(format!("{backup}"))
                .typo(Type::Subhead)
                .tabular_nums()
                .text_color(color::INK)
                .w(px(72.0))
                .text_right(),
        )
        .child(
            text(format!("{current}"))
                .typo(Type::Subhead)
                .tabular_nums()
                .text_color(color::MUTED)
                .w(px(72.0))
                .text_right(),
        )
}

fn impact(backup: Contents, current: Contents) -> impl IntoElement {
    view()
        .gap_1()
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1())
                .child(
                    text(copy("Backup", "备份"))
                        .typo(Type::Label)
                        .text_color(color::MUTED)
                        .w(px(72.0))
                        .text_right(),
                )
                .child(
                    text(copy("This phone", "本机"))
                        .typo(Type::Label)
                        .text_color(color::MUTED)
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

/// The impact card for a checked backup, with the acknowledgement and the final action.
pub(super) fn review(
    preview: Preview,
    staged: Signal<Option<Preview>>,
    listed: Signal<Option<Vec<String>>>,
    message: Signal<Option<Note>>,
) -> impl IntoElement {
    let understood = signal(false);
    let restoring = signal(false);
    let (backup_contents, current) = (preview.backup, preview.current);
    let restore = move || {
        let Some(preview) = staged.get_untracked() else {
            return;
        };
        restoring.set(true);
        tasks::spawn_app(async move {
            let result = backup::restore_previewed(preview).await;
            restoring.try_set(false);
            staged.try_set(None);
            match result {
                Ok(safety) => {
                    listed.try_set(None);
                    message.try_set(Some(Note {
                        text: format!(
                            "{} {} {safety}",
                            s().restored,
                            copy(
                                "The previous data was kept as a safety copy on this phone:",
                                "恢复前的数据已作为安全副本保存在本机："
                            )
                        ),
                        ok: true,
                    }));
                }
                Err(failure) => {
                    message.try_set(Some(Note {
                        text: failure_copy(failure),
                        ok: false,
                    }));
                }
            }
        });
    };
    card()
        .test_id("restore-review")
        .p_4()
        .gap_3()
        .child(text(copy("Check before restoring", "恢复前确认")).typo(Type::Headline).text_color(color::INK))
        .child(
            text(copy(
                "The backup opened with your passphrase and passed its checks. Restoring replaces everything on this phone with it.",
                "备份已用你的口令打开并通过检查。恢复会用它替换本机上的全部数据。",
            ))
            .typo(Type::Subhead)
            .text_color(color::BODY),
        )
        .child(impact(backup_contents, current))
        .child(
            text(copy(
                "Before replacing, a copy of the current data is kept on this phone.",
                "替换前，会在本机保留一份当前数据的副本。",
            ))
            .typo(Type::Caption)
            .text_color(color::MUTED),
        )
        .child(checkbox_row(understood, || {
            copy(
                "I understand the data on this phone will be replaced",
                "我了解本机数据将被替换",
            )
            .into()
        }))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child(
                    Btn::new(Variant::Danger)
                        .size(Size::Small)
                        .label(|| s().restore_confirm.into())
                        .busy(move || restoring.get())
                        .disabled(move || !understood.get())
                        .on_press(restore),
                )
                .child(
                    Btn::ghost()
                        .size(Size::Small)
                        .label(|| s().cancel.into())
                        .on_press(move || staged.set(None)),
                ),
        )
}
