//! One repair list for broken or blocked features the owner has enabled.

use crate::{
    features::backup::workflow as backup,
    i18n::catalog::copy,
    shell::{nav, nav::Route},
    ui::{Icon, Type, Typo, color, compact, icon, surface::inset_hairline},
};
use nsh_core::prelude::*;

fn attention(
    title: &'static str,
    detail: &'static str,
    open: impl Fn() + 'static,
) -> impl IntoElement {
    compact::row(open)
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
        let repairs = super::auto_capture::repairs();
        untracked(move || {
            let mut needs: Vec<AnyElement> = Vec::new();
            if matches!(backup_status, backup::Status::Failed(_)) {
                needs.push(
                    attention(
                        copy("Check backup", "检查备份"),
                        copy("The latest backup failed", "最近一次备份失败"),
                        || nav::push(Route::BackupSettings),
                    )
                    .into_element(),
                );
            }
            for (title, detail, open) in repairs {
                needs.push(attention(title, detail, open).into_element());
            }
            if needs.is_empty() {
                return None;
            }
            let mut group = crate::ui::surface::group()
                .test_id("settings-status")
                .bg(color::caution_soft());
            for (index, item) in needs.into_iter().enumerate() {
                if index > 0 {
                    group = group.child(inset_hairline(compact::GAP + compact::GLYPH_SLOT, 0.0));
                }
                group = group.child(item);
            }
            Some(group)
        })
    })
}
