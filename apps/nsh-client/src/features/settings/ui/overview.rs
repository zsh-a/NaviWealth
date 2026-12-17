//! Settings index: related rows share a surface and show their current state.

use nsh_core::{element::NavPage, prelude::*};

pub(crate) use crate::features::settings::ui::kit::{
    entry_list_row, row_divider, setting_details_row,
};
use crate::{
    features::settings::{
        preferences as settings,
        ui::kit::{page, section},
    },
    i18n::{catalog::copy, s},
    shell::{nav, nav::Route, presentation, presentation::Task},
    ui::{
        Icon, Type, Typo, color, compact, icon,
        segmented::{Segment, segmented},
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
            .map(|owner| {
                (
                    owner.manifest().name.clone(),
                    owner.manifest().id.clone(),
                    extensions::registry::store::display(owner.manifest()),
                )
            })
            .collect::<Vec<_>>();
        rows.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        rows
    });
    let search = || copy("Search settings", "搜索设置");
    crate::features::settings::ui::kit::hub(
        || s().settings,
        view()
            .test_id("settings-index")
            .gap_4()
            .child(crate::ui::field::search_field(
                query,
                "settings-search",
                search,
                search(),
                false,
                None::<fn()>,
                move || query.set(String::new()),
            ))
            .child(dynamic(move || {
                let needle = query.get();
                let providers = owners.get();
                untracked(|| settings_results(&needle, providers, query))
            })),
    )
}

// Search descriptors are cheap; only matching rows own reactive views.
struct Setting {
    terms: String,
    render: Box<dyn FnOnce() -> AnyElement>,
}

fn setting(terms: impl Into<String>, render: impl FnOnce() -> AnyElement + 'static) -> Setting {
    Setting {
        terms: terms.into(),
        render: Box::new(render),
    }
}

fn settings_results(
    query: &str,
    providers: Vec<(String, String, navi_extensions::DisplayMetadata)>,
    search: Signal<String>,
) -> View {
    use crate::features::settings::ui;
    let tokens = query
        .split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>();
    let mut groups = Vec::new();
    let mut add = |heading: &'static str, rows: Vec<Setting>| {
        let rows = rows
            .into_iter()
            .filter(|row| {
                if tokens.is_empty() {
                    return true;
                }
                let terms = format!("{heading} {}", row.terms).to_lowercase();
                tokens.iter().all(|term| terms.contains(term))
            })
            .map(|row| (row.render)())
            .collect::<Vec<_>>();
        if !rows.is_empty() {
            let rows = rows
                .into_iter()
                .enumerate()
                .map(|(index, row)| view().child((index > 0).then(row_divider)).child(row));
            groups.push(section(move || heading, view().children(rows)));
        }
    };
    add(
        copy("Records & goals", "记录与目标"),
        vec![
            setting(
                "凭证采集 自动入账 通知 短信 支付 账单 记账 规则 Auto-capture receipts auto-record payments SMS notifications rules",
                || ui::auto_capture::auto_capture_row().into_element(),
            ),
            setting(
                "身体资料与健康目标 体重 热量 身高 生日 Body profile & goals weight calories height birthday",
                || ui::body::profile_row().into_element(),
            ),
            setting("月度总预算 支出 Monthly budget", || {
                budget_row().into_element()
            }),
        ],
    );
    let mut agent = vec![
        setting(
            format!(
                "{} AI 模型账户 切换 服务商 Model account provider",
                s().vision_model
            ),
            || model_row().into_element(),
        ),
        setting("网页搜索 Brave Web search", || {
            ui::connections::search_row().into_element()
        }),
        setting("已保存的记忆 Saved memories", || {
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
            .into_element()
        }),
    ];
    if !tokens.is_empty() {
        agent.push(setting("API Key API 密钥 模型地址 模型上下文窗口 长对话 压缩 256k model context window endpoint base url token",||{
            entry_list_row(Icon::Server,||copy("API key & context window","API 密钥与上下文窗口"),
              crate::features::models::ui::model_picker::active_name,color::muted,
              ||nav::push(Route::ModelProfileEdit(settings::active_model_id()))).into_element()
        }));
    }
    add(copy("Personal Agent", "个人助理"), agent);
    let mut devices = vec![setting(
        "扩展商店 安装 更新 插件 Extensions store install update",
        || extensions_row().into_element(),
    )];
    for (name, id, display) in &providers {
        let label = name.clone();
        let target = id.clone();
        let glyph = crate::features::extensions::ui::manager::extension_icon(id, display, "");
        let terms = format!("{name} {id} {}", display.keywords.join(" "));
        let name = name.clone();
        devices.push(setting(terms, move || {
            compact::row(move || nav::push(Route::ExtensionDetail(target.clone())))
                .accessibility_label(move || Some(label.clone().into()))
                .child(compact::glyph(glyph))
                .child(
                    text(name.clone())
                        .typo(Type::Body)
                        .text_color(color::ink())
                        .flex_1()
                        .min_w(px(0.0)),
                )
                .child(icon(Icon::ChevronRight, 15.0, color::faint()))
                .into_element()
        }));
    }
    let mut general = if providers.is_empty() {
        devices
    } else {
        add(copy("Extensions & devices", "扩展与设备"), devices);
        Vec::new()
    };
    general.extend([
        setting(
            "外观 主题 配色 深色 夜间 Appearance color theme dark",
            || {
                entry_list_row(
                    Icon::Moon,
                    || s().appearance,
                    appearance_summary,
                    color::muted,
                    || nav::push(Route::AppearanceSettings),
                )
                .into_element()
            },
        ),
        setting(
            format!(
                "{} 备份 恢复 存储 图片 照片 WebDAV backup restore storage photo",
                s().backup
            ),
            || crate::features::backup::ui::overview::backup_row().into_element(),
        ),
        setting("诊断与日志 Diagnostics & logs", || {
            ui::diagnostics::row().into_element()
        }),
        setting("版本与更新 APK Version & updates", || {
            ui::updates::updates_row().into_element()
        }),
    ]);
    add(copy("General", "通用"), general);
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
            crate::features::finance::ledger::monthly_budget()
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
                        |choice| settings::edit_or_notify(|s| s.appearance = choice),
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
            settings::edit_or_notify(|s| s.theme = choice);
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
    let provider = computed(|| {
        settings::ready_account().map(|account| super::model::provider_label(account.provider))
    });
    let summary = move || match provider.get() {
        Some(_) => crate::features::models::ui::model_picker::active_name(),
        None => s().not_set_up.to_owned(),
    };
    entry_list_row(
        Icon::Server,
        || s().vision_model,
        summary,
        move || {
            if provider.get().is_some() {
                color::positive()
            } else {
                color::muted()
            }
        },
        || nav::push(Route::ModelSettings),
    )
    .accessibility_label(move || {
        let name = summary();
        let value = match provider.get() {
            Some(protocol) => format!("{protocol} · {name}"),
            None => name,
        };
        Some(format!("{}, {value}", s().vision_model).into())
    })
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
