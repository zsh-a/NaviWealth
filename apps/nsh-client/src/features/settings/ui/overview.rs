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
        toggle::compact_switch,
    },
};

/// Settings is an index of user tasks, not a configuration form.
pub fn settings_page() -> NavPage {
    let query = signal(String::new());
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
    let search = || copy("Search settings", "搜索设置");
    crate::features::settings::ui::kit::hub(
        || s().settings,
        view()
            .test_id("settings-index")
            .gap_4()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .rounded_full()
                    .style_with(crate::ui::material::card_face)
                    .transition_colors()
                    .duration(crate::ui::motion::FAST)
                    .border_color(move || {
                        if query.with(String::is_empty) {
                            color::surface().opacity(0.72)
                        } else {
                            color::accent().opacity(0.4)
                        }
                    })
                    .pl_4()
                    .pr_1()
                    .gap_2()
                    .child(icon(Icon::Search, 19.0, color::muted()))
                    .child(
                        crate::ui::field::text_input(query)
                            .test_id("settings-search")
                            .label(search)
                            .placeholder(search())
                            .border(px(0.0))
                            .px_0()
                            .flex_1()
                            .min_w(px(0.0)),
                    )
                    .child(when(
                        move || !query.with(String::is_empty),
                        move || {
                            crate::ui::toolbar::ToolbarIcon::new(Icon::Close, || {
                                copy("Clear search", "清空搜索").into()
                            })
                            .on_press(move || query.set(String::new()))
                        },
                    )),
            )
            .child(dynamic(move || {
                let needle = query.get();
                let providers = owners.get();
                untracked(|| settings_results(&needle, providers, query))
            })),
    )
}

fn settings_results(query: &str, providers: Vec<(String, String)>, search: Signal<String>) -> View {
    use crate::features::settings::ui;
    use crate::ui::field::filter_matches;
    let mut groups = Vec::new();
    let mut add = |heading: &'static str, rows: Vec<(&str, AnyElement)>| {
        let matches = rows
            .into_iter()
            .filter(|(name, _)| {
                query
                    .split_whitespace()
                    .all(|term| filter_matches(term, &[heading, name]))
            })
            .map(|(_, row)| row)
            .collect::<Vec<_>>();
        if !matches.is_empty() {
            let rows = matches
                .into_iter()
                .enumerate()
                .map(|(index, row)| view().child((index > 0).then(row_divider)).child(row));
            groups.push(section(move || heading, view().children(rows)));
        }
    };
    add(
        copy("Records & goals", "记录与目标"),
        vec![
            (
                copy("Auto-capture receipts", "凭证采集"),
                ui::auto_capture::auto_capture_row().into_element(),
            ),
            (
                copy(
                    "Body profile & goals weight calories",
                    "身体资料与健康目标 体重 热量",
                ),
                ui::body::profile_row().into_element(),
            ),
            (
                copy("Monthly budget", "月度总预算"),
                budget_row().into_element(),
            ),
        ],
    );
    add(
        copy("Personal Agent", "个人助理"),
        vec![
            (s().vision_model, model_row().into_element()),
            (
                copy("Web search", "网页搜索"),
                ui::connections::search_row().into_element(),
            ),
            (
                copy("Saved memories", "已保存的记忆"),
                entry_list_row(
                    Icon::Conversation,
                    || copy("Saved memories", "已保存的记忆"),
                    || match crate::features::assistant::memory_count() {
                        0 => copy("None", "暂无").into(),
                        1 => copy("1 memory", "1 条").into(),
                        count => format!("{count} {}", copy("memories", "条")),
                    },
                    color::muted,
                    || nav::push(Route::SavedMemories),
                )
                .into_element(),
            ),
            (
                copy("Ask before sending messages", "发送消息前询问"),
                consent_controls().into_element(),
            ),
        ],
    );
    let mut devices = vec![(
        copy("Extensions store", "扩展商店"),
        extensions_row().into_element(),
    )];
    for (name, id) in &providers {
        let label = name.clone();
        let target = id.clone();
        devices.push((
            name,
            compact::row(move || nav::push(Route::ExtensionDetail(target.clone())))
                .accessibility_label(move || Some(label.clone().into()))
                .child(compact::glyph(Icon::Bolt))
                .child(
                    text(name.clone())
                        .typo(Type::Body)
                        .text_color(color::ink())
                        .flex_1()
                        .min_w(px(0.0)),
                )
                .child(icon(Icon::ChevronRight, 15.0, color::faint()))
                .into_element(),
        ));
    }
    add(copy("Extensions & devices", "扩展与设备"), devices);
    add(
        copy("General", "通用"),
        vec![
            (
                copy("Appearance color theme dark", "外观 主题 配色 深色"),
                entry_list_row(
                    Icon::Moon,
                    || s().appearance,
                    appearance_summary,
                    color::muted,
                    || nav::push(Route::AppearanceSettings),
                )
                .into_element(),
            ),
            (
                s().backup,
                crate::features::backup::ui::overview::backup_row().into_element(),
            ),
            (
                copy("Diagnostics & logs", "诊断与日志"),
                ui::diagnostics::row().into_element(),
            ),
            (
                copy("Version & updates", "版本与更新"),
                ui::updates::updates_row().into_element(),
            ),
        ],
    );
    if groups.is_empty() {
        return view().child(
            crate::ui::feedback::empty_state(Icon::Search, || {
                copy("No matching settings", "未找到相关设置").into()
            })
            .action(
                crate::ui::Btn::tonal()
                    .label(|| copy("Show all settings", "查看全部设置").into())
                    .on_press(move || {
                        dismiss_keyboard();
                        search.set(String::new());
                    }),
            ),
        );
    }
    let page = ui::kit::groups().children(groups);
    if query.trim().is_empty() {
        return view().gap_3().child(ui::status::status_card()).child(page)
            .child(text(|| copy("Local storage · no NaviWealth account or sync. Market refreshes send holding symbols and currency pairs.", "本地存储，无应用账号或同步；行情刷新发送持仓代码与货币对。"))
            .typo(Type::Subhead).text_color(color::muted()).px_1());
    }
    page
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
        crate::features::settings::ui::kit::groups()
            .child(section(
                || copy("Mode", "显示模式"),
                view()
                    .py_3()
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
                view().overflow_hidden().children(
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
fn consent_controls() -> impl IntoElement {
    // Same anatomy as the rows above: glyph slot, title, trailing control,
    // and the explanation aligned under the title.
    let label = || copy("Ask before sending messages", "发送消息前询问");
    view()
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
