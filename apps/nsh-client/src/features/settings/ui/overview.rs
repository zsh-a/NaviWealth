//! Settings index: related rows share a surface and show their current state.

use nsh_core::{element::NavPage, prelude::*};

pub(crate) use crate::features::settings::ui::kit::{
    entry_list_row, row_divider, setting_details_row,
};
use crate::{
    features::{
        models::profile::Provider,
        settings::{
            preferences as settings,
            ui::kit::{page, section},
        },
    },
    i18n::{catalog::copy, s},
    shell::{nav, nav::Route, presentation, presentation::Task},
    ui::{
        Icon, Type, Typo, color, compact, icon,
        segmented::{Segment, segmented},
        space,
        surface::card,
        toggle::compact_switch,
    },
};

/// Settings is an index of user tasks, not a configuration form.
pub fn settings_page() -> NavPage {
    page(
        || s().settings,
        view()
            .test_id("settings-index")
            .gap(px(20.0))
            .child(crate::features::settings::ui::status::status_card())
            .child(section(
                || copy("Records & goals", "记录与目标"),
                card()
                    .overflow_hidden()
                    .child(crate::features::settings::ui::auto_capture::auto_capture_row())
                    .child(row_divider())
                    .child(crate::features::settings::ui::body::profile_row())
                    .child(row_divider())
                    .child(budget_row()),
            ))
            .child(section(
                || copy("Personal Agent", "个人助理"),
                card()
                    .overflow_hidden()
                    .child(model_row())
                    .child(row_divider())
                    .child(crate::features::settings::ui::connections::search_row())
                    .child(row_divider())
                    .child(entry_list_row(
                        Icon::Conversation,
                        || copy("Saved memories", "已保存的记忆"),
                        || {
                            let count = crate::features::assistant::memory_count();
                            match count {
                                0 => copy("None", "暂无").into(),
                                1 => copy("1 memory", "1 条").into(),
                                _ => format!("{count} {}", copy("memories", "条")),
                            }
                        },
                        color::muted,
                        || nav::push(Route::SavedMemories),
                    ))
                    .child(row_divider())
                    .child(consent_controls()),
            ))
            .child(extension_settings_group())
            .child(section(
                || copy("General", "通用"),
                card()
                    .overflow_hidden()
                    .child(entry_list_row(
                        Icon::Moon,
                        || s().appearance,
                        appearance_summary,
                        color::muted,
                        || nav::push(Route::AppearanceSettings),
                    ))
                    .child(row_divider())
                    .child(crate::features::backup::ui::overview::backup_row())
                    .child(row_divider())
                    .child(crate::features::settings::ui::diagnostics::row())
                    .child(row_divider())
                    .child(crate::features::settings::ui::updates::updates_row()),
            ))
            .child(text(|| copy("Local storage · no NaviWealth account or sync. Market refreshes send holding symbols and currency pairs.", "本地存储，无应用账号或同步；行情刷新发送持仓代码与货币对。"))
                .typo(Type::Subhead).text_color(color::muted()).px_1()),
    )
}

fn appearance_summary() -> String {
    let mode = match settings::appearance() {
        settings::Appearance::System => s().appearance_system,
        settings::Appearance::Light => s().appearance_light,
        settings::Appearance::Dark => s().appearance_dark,
    };
    format!("{mode} · {}", settings::theme().label())
}

fn budget_row() -> impl IntoElement {
    entry_list_row(
        Icon::Wallet,
        || copy("Monthly budget", "月度总预算"),
        || {
            settings::monthly_budget()
                .map(|v| {
                    crate::features::finance::ui::currency::format(
                        v,
                        navi_finance::currency::Currency::CNY,
                    )
                })
                .unwrap_or_else(|| s().goal_unset.into())
        },
        color::muted,
        || presentation::present(Task::Budget),
    )
}

/// Both appearances and every theme are live, independent choices.
pub(crate) fn appearance_page() -> NavPage {
    page(
        || s().appearance,
        view()
            .gap(px(24.0))
            .child(section(
                || copy("Mode", "显示模式"),
                card()
                    .p(px(space::CARD))
                    .gap_3()
                    .child(
                        view()
                            .flex_row()
                            .gap_3()
                            .child(appearance_sample(false))
                            .child(appearance_sample(true)),
                    )
                    .child(segmented(
                        vec![
                            Segment::new(settings::Appearance::System, || {
                                s().appearance_system.into()
                            }),
                            Segment::new(settings::Appearance::Light, || {
                                s().appearance_light.into()
                            }),
                            Segment::new(settings::Appearance::Dark, || s().appearance_dark.into()),
                        ],
                        settings::appearance,
                        settings::save_appearance,
                    )),
            ))
            .child(section(
                || copy("Color theme", "主题配色"),
                card().overflow_hidden().children(
                    settings::Theme::ALL
                        .into_iter()
                        .enumerate()
                        .map(|(i, theme)| {
                            view()
                                .children((i > 0).then(row_divider))
                                .child(theme_row(theme))
                        }),
                ),
            )),
    )
}

fn fixed_color(token: AdaptiveColor, dark: bool) -> AdaptiveColor {
    let chosen = if dark { token.dark } else { token.light };
    AdaptiveColor {
        light: chosen,
        dark: chosen,
    }
}

fn appearance_sample(dark: bool) -> impl IntoElement {
    let tone = move |role: fn(&crate::ui::theme::ThemePalette) -> AdaptiveColor| {
        fixed_color(role(crate::ui::theme::active()), dark)
    };
    view()
        .flex_1()
        .min_w(px(0.0))
        .rounded(px(12.0))
        .p_3()
        .gap_2()
        .bg(move || tone(|p| p.canvas))
        .border(px(0.5))
        .border_color(move || tone(|p| p.line))
        .child(
            view()
                .w(relative(0.65))
                .h(px(7.0))
                .rounded_full()
                .bg(move || tone(|p| p.ink)),
        )
        .child(
            view()
                .rounded(px(8.0))
                .p_2()
                .gap_2()
                .bg(move || tone(|p| p.surface))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            view()
                                .size(px(12.0))
                                .rounded_full()
                                .bg(move || tone(|p| p.accent)),
                        )
                        .child(
                            view()
                                .flex_1()
                                .h(px(5.0))
                                .rounded_full()
                                .bg(move || tone(|p| p.muted)),
                        ),
                )
                .child(
                    view()
                        .h(px(4.0))
                        .w(relative(0.7))
                        .rounded_full()
                        .bg(move || tone(|p| p.line)),
                ),
        )
        .accessibility_elements_hidden(true)
}

fn theme_row(choice: settings::Theme) -> impl IntoElement {
    let preview = crate::ui::theme::palette_for(choice);
    let selected = move || settings::theme() == choice;
    compact::row(move || {
        if !selected() {
            haptic(nsh_core::Haptic::Selection);
            settings::save_theme(choice);
        }
    })
    .test_id(choice.test_id())
    .accessibility_label(move || {
        Some(
            format!(
                "{}{}",
                choice.label(),
                if selected() {
                    copy(", selected", "，已选中")
                } else {
                    ""
                }
            )
            .into(),
        )
    })
    .child(
        view()
            .flex_row()
            .items_center()
            .gap_1()
            .flex_shrink_0()
            .children([false, true].into_iter().map(move |dark| {
                view()
                    .size(px(21.0))
                    .rounded_full()
                    .items_center()
                    .justify_center()
                    .bg(fixed_color(preview.canvas, dark))
                    .border(px(0.5))
                    .border_color(fixed_color(preview.line_strong, dark))
                    .child(
                        view()
                            .size(px(12.0))
                            .rounded_full()
                            .bg(fixed_color(preview.accent, dark)),
                    )
            })),
    )
    .child(
        text(move || choice.label())
            .typo(Type::Body)
            .text_color(color::ink())
            .flex_1(),
    )
    .child(when(selected, || {
        icon(Icon::Check, 20.0, color::accent_ink())
    }))
}

/// The model account has its own explicit-save page.
fn model_row() -> impl IntoElement {
    let summary = move || match settings::ready_account() {
        Some(a) => {
            let provider = match a.provider {
                Provider::Anthropic => s().anthropic,
                Provider::OpenAiCompatible => s().openai_compatible,
                Provider::OpenAiResponses => s().openai_responses,
            };
            format!(
                "{provider} · {}",
                crate::features::models::ui::model_picker::active_name()
            )
        }
        None => s().not_set_up.to_owned(),
    };
    let tint = move || {
        if settings::ready_account().is_some() {
            color::positive()
        } else {
            color::muted()
        }
    };
    entry_list_row(
        Icon::Server,
        || s().vision_model,
        summary,
        tint,
        || nav::push(Route::ModelSettings),
    )
}

fn extensions_row() -> impl IntoElement {
    entry_list_row(
        Icon::Bolt,
        || copy("Extensions", "扩展"),
        || {
            let status = crate::extension_host::management_status();
            let running = status.running.len();
            if s().lang == navi_health::recognition::Lang::Zh {
                format!("运行中 {running}/{}", status.installed)
            } else {
                format!("{running}/{} running", status.installed)
            }
        },
        color::muted,
        || nav::push(Route::Extensions),
    )
}

/// The index links to running Settings-slot providers without duplicating their content.
fn extension_settings_group() -> impl IntoElement {
    use crate::extension_host as extensions;
    use navi_extensions::Slot;
    let owners = computed(|| {
        let status = extensions::management_status();
        let mut rows = extensions::installed()
            .into_iter()
            .filter(|owner| {
                owner.enabled
                    && owner.manifest().slots.contains(&Slot::Settings)
                    && status.running.contains(&owner.manifest().id)
            })
            .map(|owner| (owner.manifest().name.clone(), owner.manifest().id.clone()))
            .collect::<Vec<_>>();
        rows.sort();
        rows
    });
    section(
        || copy("Extensions & devices", "扩展与设备"),
        dynamic(move || {
            let mut list = card().overflow_hidden().child(extensions_row());
            for (name, id) in owners.get() {
                let label = name.clone();
                list = list.child(row_divider()).child(
                    compact::row(move || nav::push(Route::ExtensionDetail(id.clone())))
                        .accessibility_label(move || Some(label.clone().into()))
                        .child(compact::glyph(Icon::Bolt))
                        .child(
                            text(name)
                                .typo(Type::Body)
                                .text_color(color::ink())
                                .flex_1()
                                .min_w(px(0.0)),
                        )
                        .child(icon(Icon::ChevronRight, 15.0, color::faint())),
                );
            }
            list
        }),
    )
}

fn consent_controls() -> impl IntoElement {
    // Same anatomy as the rows above: glyph slot, title, trailing control,
    // and the explanation aligned under the title.
    let label = || copy("Ask before sending messages", "发送消息前询问");
    view()
        .px(px(compact::INSET))
        .py(px(8.0))
        .gap_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(compact::GAP))
                .min_h(px(compact::ROW - 16.0))
                .child(compact::glyph(Icon::Lock))
                .child(
                    text(label)
                        .typo(Type::Body)
                        .text_color(color::ink())
                        .flex_1()
                        .min_w(px(0.0)),
                )
                .child(compact_switch(
                    settings::ask_before_send,
                    settings::save_ask_before_send,
                    move || label().into(),
                )),
        )
        .child(
            text(|| {
                copy(
                    "Review the recipient and shared content before sending.",
                    "发送前核对接收方和分享内容。",
                )
            })
            .typo(Type::Subhead)
            .text_color(color::muted())
            .pl(px(compact::GLYPH_SLOT + compact::GAP)),
        )
}
