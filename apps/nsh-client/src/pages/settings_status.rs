//! Actionable setup status.

use crate::{
    data::{backup, clock, settings},
    i18n::catalog::copy,
    nav::{self, Route},
    ui::{Icon, Type, Typo, color, compact, icon, surface::inset_hairline},
};
use nsh_core::prelude::*;

/// A backup older than this many days asks for attention.
const STALE_BACKUP_DAYS: i32 = 30;

fn attention(title: &'static str, detail: &'static str, route: Route) -> impl IntoElement {
    let (glyph, tint) = match route {
        Route::ModelSettings => (Icon::Server, color::muted()),
        Route::BackupSettings if !matches!(backup::status(), backup::Status::Failed(_)) => {
            (Icon::CloudLock, color::muted())
        }
        _ => (Icon::Alert, color::caution()),
    };
    compact::row(move || nav::push(route.clone()))
        .accessibility_label(move || Some(format!("{title}, {detail}").into()))
        .child(
            view()
                .size(px(compact::GLYPH_SLOT))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .child(icon(glyph, 18.0, tint)),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(text(title).typo(Type::Headline).text_color(color::ink()))
                .child(text(detail).typo(Type::Subhead).text_color(color::muted())),
        )
        .child(icon(Icon::ChevronRight, 15.0, color::faint()))
}

/// Only unresolved, actionable setup issues earn the prominent status group.
/// An optional unconfigured service is not a failure, and a configured model
/// is not a claim that its remote endpoint has been tested successfully.
pub fn status_card() -> impl IntoElement {
    dynamic(|| {
        let model = settings::ready_account();
        let last = backup::last_backup_ms().max(backup::last_export_ms());
        let today = clock::today();
        let backup_status = backup::status();
        let extensions = crate::data::extensions::management_status();
        let capture_attention = super::settings_auto_capture::needs_attention();
        untracked(move || {
            let stale = last.is_none_or(|ms| {
                clock::day_of(ms).days_since(today) > STALE_BACKUP_DAYS
                    || today.days_since(clock::day_of(ms)) > STALE_BACKUP_DAYS
            });
            let mut needs: Vec<AnyElement> = Vec::new();
            if model.is_none() {
                needs.push(
                    attention(
                        copy("Connect a model account", "连接模型账户"),
                        copy(
                            "Use text or photos to record, ask and review",
                            "图文记录、问答和解读",
                        ),
                        Route::ModelSettings,
                    )
                    .into_element(),
                );
            }
            if matches!(backup_status, backup::Status::Failed(_)) {
                needs.push(
                    attention(
                        copy("Check backup", "检查备份"),
                        copy("The latest backup failed", "最近一次备份失败"),
                        Route::BackupSettings,
                    )
                    .into_element(),
                );
            } else if stale {
                needs.push(
                    attention(
                        copy("Back up your data", "备份你的数据"),
                        copy("No backup in 30 days", "最近三十天没有备份"),
                        Route::BackupSettings,
                    )
                    .into_element(),
                );
            }
            if capture_attention {
                needs.push(
                    attention(
                        copy("Check auto-capture", "检查自动记账"),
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
                return view()
                    .test_id("settings-status")
                    .px_1()
                    .py_1()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(icon(Icon::Check, 16.0, color::positive()))
                    .child(
                        text(|| copy("No setup issues", "暂无配置问题"))
                            .typo(Type::Subhead)
                            .text_color(color::muted()),
                    )
                    .into_element();
            }
            let heading = if needs.len() == 1 {
                copy("1 item needs attention", "1 项需要处理").to_owned()
            } else {
                format!(
                    "{} {}",
                    needs.len(),
                    copy("items need attention", "项需要处理")
                )
            };
            let mut group = view().test_id("settings-status").child(
                view().px_1().pt_1().pb_2().child(
                    text(heading)
                        .typo(Type::Headline)
                        .role(AccessibilityRole::Header)
                        .text_color(color::ink()),
                ),
            );
            for (index, item) in needs.into_iter().enumerate() {
                if index > 0 {
                    group = group.child(inset_hairline(
                        compact::INSET + compact::GAP + compact::GLYPH_SLOT,
                        compact::INSET,
                    ));
                }
                group = group.child(item);
            }
            group.into_element()
        })
    })
}
