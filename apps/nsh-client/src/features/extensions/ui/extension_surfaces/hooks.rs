//! A post-import proposal has two owner actions. The host owns both; the
//! extension cannot execute a storage patch or a business write by itself.
use crate::{
    extension_host as extensions,
    i18n::catalog::copy,
    ui::{Btn, Icon, Type, Typo, color, icon, space, surface::card, toast::show_toast},
};
use nsh_core::prelude::*;

pub(super) fn cards(interactive: Memo<bool>) -> AnyElement {
    each(
        extensions::hook_suggestions,
        |item| {
            (
                item.owner.clone(),
                item.receipt.clone(),
                item.suggestion.key.clone(),
            )
        },
        move |entry, _| {
            dynamic(move || {
                let proposal = entry.get();
                let ignore = proposal.clone();
                let update = proposal.clone();
                let id = format!("extension-hook-{}-{}", proposal.owner, proposal.receipt);
                card()
                    .test_id(&id)
                    .p(px(space::GUTTER))
                    .gap_3()
                    .child(
                        view()
                            .flex_row()
                            .items_start()
                            .gap_3()
                            .child(icon(Icon::Refresh, 20.0, color::muted()))
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .gap_1()
                                    .child(
                                        text(proposal.suggestion.title)
                                            .typo(Type::Headline)
                                            .text_color(color::ink()),
                                    )
                                    .child(
                                        text(proposal.suggestion.subtitle)
                                            .typo(Type::Subhead)
                                            .text_color(color::muted()),
                                    ),
                            ),
                    )
                    .child(
                        text(format!(
                            "{} · {}",
                            proposal.name,
                            copy("After statement import", "账单导入后")
                        ))
                        .typo(Type::Caption)
                        .text_color(color::muted()),
                    )
                    .child(
                        text(copy(
                            "Updates this extension’s private data only.",
                            "仅更新扩展自有数据。",
                        ))
                        .typo(Type::Caption)
                        .text_color(color::muted()),
                    )
                    .child(
                        view()
                            .flex_row()
                            .gap_2()
                            .justify_end()
                            .child(
                                Btn::ghost()
                                    .label(|| copy("Ignore", "忽略").into())
                                    .on_press(move || {
                                        if !interactive.get_untracked() {
                                            return;
                                        }
                                        if let Err(error) = extensions::resolve_hook(&ignore, false)
                                        {
                                            show_toast(error, None);
                                        }
                                    }),
                            )
                            .child(
                                Btn::tonal()
                                    .label(|| copy("Update", "更新").into())
                                    .on_press(move || {
                                        if !interactive.get_untracked() {
                                            return;
                                        }
                                        match extensions::resolve_hook(&update, true) {
                                            Ok(()) => show_toast(
                                                copy("Extension data updated", "扩展数据已更新"),
                                                None,
                                            ),
                                            Err(error) => show_toast(error, None),
                                        }
                                    }),
                            ),
                    )
            })
        },
    )
}
