//! Extensions in Settings (R4, behind the `extensions` feature): each installed extension with
//! what it may do. Turning one off stops it at once; revoking a permission takes effect on its
//! next run, which sees only what is granted.

use nsh_base::nav_page;
use nsh_core::{element::NavPage, prelude::*};

use super::parts::{status_bar, top_bar};
use crate::{
    i18n::catalog::copy,
    nav,
    ui::{Type, Typo, color, space},
};

#[cfg(feature = "extensions")]
fn permission_label(p: navi_extensions::Permission) -> &'static str {
    match p {
        navi_extensions::Permission::ReadFinance => {
            copy("Read transactions (recent days only)", "读取交易（仅近期）")
        }
        navi_extensions::Permission::PublishFacts => copy(
            "Publish figures for the Review reading",
            "为回顾解读提供数字",
        ),
    }
}

#[cfg(feature = "extensions")]
fn list() -> AnyElement {
    use crate::{
        data::extensions,
        ui::{surface::card, toggle::switch_row},
    };
    // Built once: the switches own their state; the registry follows them.
    dynamic(|| {
        let installed = untracked(extensions::installed);
        untracked(move || {
            if installed.is_empty() {
                return text(|| copy("No extensions installed", "未安装扩展"))
                    .typo(Type::Subhead)
                    .text_color(color::MUTED)
                    .into_element();
            }
            view()
                .gap_3()
                .children(installed.into_iter().map(|ext| {
                    let id = ext.manifest.id.clone();
                    let enabled = signal(ext.enabled);
                    let toggle_id = id.clone();
                    effect(move || {
                        let on = enabled.get();
                        if let Err(error) = extensions::set_enabled(&toggle_id, on) {
                            log::warn!("extensions: could not keep the switch: {error}");
                        }
                    });
                    let grants = ext.manifest.permissions.clone().into_iter().map(|p| {
                        let on = signal(ext.granted.contains(&p));
                        let gid = id.clone();
                        effect(move || {
                            let granted = on.get();
                            if let Err(error) = extensions::set_granted(&gid, p, granted) {
                                log::warn!("extensions: could not keep the grant: {error}");
                            }
                        });
                        switch_row(on, move || permission_label(p).into())
                    });
                    card()
                        .test_id(&format!("extension-{id}"))
                        .p(px(space::CARD))
                        .gap_2()
                        .child(
                            text(ext.manifest.name.clone())
                                .typo(Type::Headline)
                                .text_color(color::INK),
                        )
                        .child(switch_row(enabled, || copy("On", "启用").into()))
                        .child(
                            text(|| copy("May", "允许"))
                                .typo(Type::Label)
                                .text_color(color::MUTED),
                        )
                        .children(grants.collect::<Vec<_>>())
                }))
                .into_element()
        })
    })
}

#[cfg(not(feature = "extensions"))]
fn list() -> AnyElement {
    text(|| copy("Extensions are off in this build.", "此版本未启用扩展。"))
        .typo(Type::Subhead)
        .text_color(color::MUTED)
        .into_element()
}

pub fn extensions_page() -> NavPage {
    nav_page()
        .title(|| SharedString::from(copy("Extensions", "扩展")))
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(top_bar(|| copy("Extensions", "扩展").into(), nav::pop, None))
                .child(
                    scroll().flex_1().child(
                        view()
                            .px(px(space::GUTTER))
                            .pt_2()
                            .pb(move || px(safe_area().bottom.0 + 32.0))
                            .gap_3()
                            .child(
                                text(|| {
                                    copy(
                                        "Extensions run on this phone in a sandbox, over only the data you grant. They can show cards and publish figures; they never write your records.",
                                        "扩展在本机沙箱中运行，只能读取你授权的数据。它们可以显示卡片、提供数字，但从不写入你的记录。",
                                    )
                                })
                                .typo(Type::Subhead)
                                .text_color(color::BODY),
                            )
                            .child(list()),
                    ),
                ),
        )
}
