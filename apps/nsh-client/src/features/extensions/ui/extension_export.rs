//! The extension's local, owner-selected export, separate from encrypted backup.
use nsh_core::prelude::*;

use crate::{
    extension_host as extensions,
    extension_host::{Delivered, ExportMode},
    i18n::catalog::copy,
    infrastructure::tasks,
    ui::{Btn, Icon, Type, Typo, color},
};

#[derive(Clone, PartialEq)]
pub(crate) struct ExportStatus {
    text: String,
    ok: bool,
}

pub(crate) fn action(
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
                            color::positive()
                        } else {
                            color::danger()
                        }
                    })
            },
        ))
}

pub(crate) fn choose(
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
            "Export a signed NSH package and its public verification key to install it on another device. A data export is a readable file for your own use, not an encrypted backup.",
            "导出已签名的 NSH 扩展包及其公开验证密钥，即可在另一台设备重新审查安装。数据导出是供你自行使用的可读文件，而非加密备份。",
        ))
        .cancel("cancel", copy("Cancel", "取消"))
        .action("package", copy("Package only (.nshpkg)", "仅扩展包（.nshpkg）"))
        .action("root", copy("Public verification key (.pub)", "公开验证密钥（.pub）"))
        .action("data", copy("Extension and data", "扩展及数据"))
        .show()
        .await;
    let mode = match choice.ok().and_then(|answer| answer.action).as_deref() {
        Some("package") => ExportMode::Package,
        Some("root") => ExportMode::Root,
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
                ExportMode::Root => copy("Verification key exported", "验证密钥已导出"),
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
