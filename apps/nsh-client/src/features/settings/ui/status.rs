//! One repair list for broken or blocked features the owner has enabled.

use crate::{
    features::backup::workflow as backup,
    i18n::catalog::copy,
    shell::{nav, nav::Route},
    ui::{
        Icon, Type, Typo, color, compact, icon,
        surface::{card, inset_hairline},
    },
};
use nsh_core::prelude::*;

fn attention(title: &'static str, detail: &'static str, route: Route) -> impl IntoElement {
    compact::row(move || nav::push(route.clone()))
        .accessibility_label(move || Some(format!("{title}, {detail}").into()))
        .child(
            view()
                .size(px(compact::GLYPH_SLOT))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .child(icon(Icon::Alert, 18.0, color::caution())),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(text(title).typo(Type::Callout).text_color(color::ink()))
                .child(text(detail).typo(Type::Subhead).text_color(color::muted())),
        )
        .child(icon(Icon::ChevronRight, 15.0, color::faint()))
}

pub fn status_card() -> impl IntoElement {
    dynamic(|| {
        let backup_status = backup::status();
        let extensions = crate::extension_host::management_status();
        let capture_attention = crate::features::settings::ui::auto_capture::needs_attention();
        untracked(move || {
            let mut needs: Vec<AnyElement> = Vec::new();
            if matches!(backup_status, backup::Status::Failed(_)) {
                needs.push(
                    attention(
                        copy("Check backup", "检查备份"),
                        copy("The latest backup failed", "最近一次备份失败"),
                        Route::BackupSettings,
                    )
                    .into_element(),
                );
            }
            if capture_attention {
                needs.push(
                    attention(
                        copy("Check auto-capture", "检查凭证采集"),
                        copy(
                            "An enabled channel needs permission or a service connection",
                            "已开启的采集渠道需要授权或连接服务",
                        ),
                        Route::AutoCaptureSettings,
                    )
                    .into_element(),
                );
            }
            if extensions.recoverable > 0 {
                needs.push(
                    attention(
                        copy("Check extensions", "检查扩展"),
                        copy(
                            "An extension package needs replacement",
                            "有扩展需要替换安装包",
                        ),
                        Route::Extensions,
                    )
                    .into_element(),
                );
            }
            if needs.is_empty() {
                return None;
            }
            let mut group = card().test_id("settings-status").overflow_hidden();
            for (index, item) in needs.into_iter().enumerate() {
                if index > 0 {
                    group = group.child(inset_hairline(
                        compact::INSET + compact::GAP + compact::GLYPH_SLOT,
                        compact::INSET,
                    ));
                }
                group = group.child(item);
            }
            Some(group)
        })
    })
}
