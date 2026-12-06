//! The extension's local, owner-selected export, separate from encrypted backup.
use nsh_core::prelude::*;

use crate::{
    data::{
        extensions::{self, Delivered, ExportMode},
        tasks,
    },
    i18n::catalog::copy,
    ui::{Btn, Icon, Type, Typo, color},
};

#[derive(Clone, PartialEq)]
pub(super) struct ExportStatus {
    text: String,
    ok: bool,
}

pub(super) fn action(
    id: String,
    busy: Signal<bool>,
    error: Signal<Option<String>>,
    status: Signal<Option<ExportStatus>>,
) -> impl IntoElement {
    view()
        .gap_2()
        .child(
            Btn::secondary()
                .icon(Icon::Archive)
                .label(|| copy("Export extension & data", "导出扩展与数据").into())
                .disabled(move || busy.get())
                .on_press(move || choose(id.clone(), busy, error, status)),
        )
        .child(when(
            move || status.get().is_some(),
            move || {
                text(move || status.get().map(|status| status.text).unwrap_or_default())
                    .typo(Type::Subhead)
                    .text_color(move || {
                        if status.get().is_some_and(|status| status.ok) {
                            color::POSITIVE
                        } else {
                            color::DANGER
                        }
                    })
            },
        ))
}

pub(super) fn choose(
    id: String,
    busy: Signal<bool>,
    error: Signal<Option<String>>,
    status: Signal<Option<ExportStatus>>,
) {
    if busy.get_untracked() {
        return;
    }
    busy.set(true);
    error.set(None);
    status.set(None);
    tasks::spawn_app(choose_export(id, busy, status));
}

async fn choose_export(id: String, busy: Signal<bool>, status: Signal<Option<ExportStatus>>) {
    let choice = nsh_base::alert_dialog()
        .title(copy("Export extension", "导出扩展"))
        .description(copy(
            "A package can be reviewed and installed again. Code and samples may contain information supplied by its author. A data export is a readable file for your own use, not an encrypted backup.",
            "扩展包可以重新审查安装，代码和样例可能包含作者提供的信息。数据导出是供你自行使用的可读文件，而非加密备份。",
        ))
        .cancel("cancel", copy("Cancel", "取消"))
        .action("package", copy("Package only (.nwx)", "仅扩展包（.nwx）"))
        .action("data", copy("Extension and data", "扩展及数据"))
        .show()
        .await;
    let mode = match choice.ok().and_then(|answer| answer.action).as_deref() {
        Some("package") => ExportMode::Package,
        Some("data") => {
            let confirmation = nsh_base::alert_dialog()
                .title(copy("Export readable data?", "导出可读数据？"))
                .description(copy(
                    "This unencrypted JSON file contains the package, private storage, event records and kinds, prior versions and dismissed suggestions. It may contain personal information. Anyone with the file can read it. Use encrypted backup for recovery.",
                    "此 JSON 文件未加密，包含扩展包、自有数据、事件记录与类型、历史版本和已忽略建议，可能含个人信息。任何获得文件的人都可读取。恢复数据请使用加密备份。",
                ))
                .cancel("cancel", copy("Cancel", "取消"))
                .action("export", copy("Export readable data", "导出可读数据"))
                .show()
                .await;
            if confirmation
                .ok()
                .and_then(|answer| answer.action)
                .as_deref()
                != Some("export")
            {
                busy.try_set(false);
                return;
            }
            ExportMode::Data
        }
        _ => {
            busy.try_set(false);
            return;
        }
    };
    let result = match extensions::export(&id, mode).await {
        Ok(Delivered::Shared | Delivered::Saved) => Some(ExportStatus {
            text: match mode {
                ExportMode::Package => copy("Extension package exported", "扩展包已导出"),
                ExportMode::Data => copy("Extension data exported", "扩展数据已导出"),
            }
            .into(),
            ok: true,
        }),
        Ok(Delivered::Dismissed) => None,
        Err(text) => Some(ExportStatus { text, ok: false }),
    };
    if let Some(result) = result {
        announce_for_accessibility(result.text.clone());
        status.try_set(Some(result));
    }
    busy.try_set(false);
}
