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
    crate::features::storage::ui::watch_exit();
    let query = signal(String::new());
    let show_all = signal(false);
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
    let actions = computed(|| {
        (
            crate::features::import::statement_import::receipt_count() > 0,
            crate::features::backup::workflow::has_folder(),
            settings::active_model_id()
                .and_then(|id| settings::model_profile(&id))
                .map(|p| p.name),
        )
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
                if !needle.trim().is_empty() {
                    actions.get();
                }
                show_all.get();
                untracked(|| settings_results(&needle, providers, query, show_all))
            })),
    )
}

// Search descriptors are cheap; only matching rows own reactive views.
struct Setting {
    title: String,
    terms: String,
    available: bool,
    search_only: bool,
    render: Box<dyn FnOnce() -> AnyElement>,
}

impl Setting {
    fn when(mut self, available: bool) -> Self {
        self.available = available;
        self
    }
}

fn setting(
    title: impl Into<String>,
    terms: impl Into<String>,
    render: impl FnOnce() -> AnyElement + 'static,
) -> Setting {
    Setting {
        title: title.into(),
        available: true,
        terms: terms.into(),
        search_only: false,
        render: Box::new(render),
    }
}

fn shortcut(
    title: &'static str,
    glyph: Icon,
    parent: impl Into<String>,
    terms: &str,
    open: impl Fn() + 'static,
) -> Setting {
    let parent = parent.into();
    Setting {
        title: title.into(),
        available: true,
        terms: terms.into(),
        search_only: true,
        render: Box::new(move || {
            entry_list_row(
                glyph,
                move || title,
                move || parent.clone(),
                color::muted,
                open,
            )
            .into_element()
        }),
    }
}

fn settings_results(
    query: &str,
    providers: Vec<(String, String, navi_extensions::DisplayMetadata)>,
    search: Signal<String>,
    show_all: Signal<bool>,
) -> View {
    use crate::features::{
        backup::ui::overview::{Shortcut, open},
        settings::ui,
    };
    let capture = copy("Auto-capture receipts", "自动记账");
    let tokens = query
        .split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>();
    let mut sections = Vec::new();
    let needle = tokens.join(" ");
    let mut exact = false;
    let mut add = |heading: &'static str, rows: Vec<Setting>| {
        let mut hits = Vec::new();
        for row in rows.into_iter().filter(|r| r.available) {
            if needle.is_empty() {
                if !row.search_only {
                    hits.push(row);
                }
                continue;
            }
            let title = row.title.to_lowercase();
            let terms = format!("{title} {heading} {}", row.terms).to_lowercase();
            if tokens.iter().all(|term| terms.contains(term)) {
                exact |= title == needle;
                hits.push(row);
            }
        }
        sections.push((heading, hits));
    };
    add(
        copy("Records & goals", "记录与目标"),
        vec![
            setting(
                capture,
                "凭证采集 自动入账 自动记账 通知 短信 微信支付 微信记账 微信自动记账 支付宝 账单 无障碍 扫码 Auto-capture receipts auto-record payments SMS notifications WeChat Alipay accessibility",
                || ui::auto_capture::auto_capture_row().into_element(),
            ),
            shortcut(
                ui::rules::title(false),
                Icon::Wallet,
                capture,
                "记账规则 付款账户 映射 绑定 payment account rules",
                || nav::push(Route::PaymentRules { merchants: false }),
            ),
            shortcut(
                ui::rules::title(true),
                Icon::Receipt,
                capture,
                "记账规则 商户分类规则 记忆 payee rules merchant category",
                || nav::push(Route::PaymentRules { merchants: true }),
            ),
            shortcut(
                copy("Review captured receipts", "核对支付凭证"),
                Icon::Receipt,
                capture,
                "待核对 凭证记录 review receipts",
                || nav::push(Route::ReceiptReview),
            )
            .when(crate::features::import::statement_import::receipt_count() > 0),
            shortcut(
                copy("Capture diagnostics", "采集诊断"),
                Icon::Pulse,
                capture,
                "微信 支付宝 短信 漏记 日志 WeChat Alipay SMS logs",
                || nav::push(Route::Diagnostics(Some("payment".into()))),
            ),
            setting(
                ui::body::title(),
                "身体资料与健康目标 体重 热量 身高 生日 Body profile & goals weight calories height birthday",
                || ui::body::profile_row().into_element(),
            ),
            shortcut(
                s().daily_goal,
                Icon::Target,
                copy("Goals", "目标"),
                "热量目标 卡路里 calorie intake kcal",
                || presentation::present(Task::Goal),
            ),
            shortcut(
                s().goal_weight,
                Icon::Scale,
                copy("Goals", "目标"),
                "体重目标 weight goal kg",
                || presentation::present(Task::WeightGoal),
            ),
            setting(
                copy("Monthly budget", "每月预算"),
                "月度总预算 每月预算 支出 Monthly budget",
                || budget_row().into_element(),
            ),
        ],
    );
    let profile = settings::active_model_id().and_then(|id| settings::model_profile(&id));
    let agent = vec![
        setting(
            s().vision_model,
            "AI 模型账户 切换 服务商 Model account provider",
            || model_row().into_element(),
        ),
        setting(
            copy("Web search", "网页搜索"),
            "网页搜索 Brave Web search",
            || ui::connections::search_row().into_element(),
        ),
        setting(
            copy("Saved memories", "已保存的记忆"),
            "已保存的记忆 Saved memories",
            || {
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
            },
        ),
        setting(
            copy("Today view", "今天视图"),
            "让 AI 定制今天视图 首页 Personalize Today view AI",
            || crate::features::assistant::ui::studio::today_view_row().into_element(),
        )
        .when(crate::features::assistant::ui::studio::can_personalize_today()),
        shortcut(
            copy("API key & context window", "API 密钥与上下文窗口"),
            Icon::Server,
            profile.map_or_else(|| copy("New model", "新建模型").to_owned(), |p| p.name),
            "API Key API密钥 模型地址 模型上下文窗口 长对话 压缩 256k context window endpoint base url token",
            || {
                nav::push(Route::ModelProfileEdit(nav::ModelEditor::Advanced(
                    settings::active_model_id(),
                )))
            },
        ),
    ];
    add(copy("Personal Agent", "个人助理"), agent);
    let mut devices = vec![setting(
        copy("Extensions", "扩展"),
        "扩展商店 安装 更新 插件 Extensions store install update",
        || extensions_row().into_element(),
    )];
    let collapsed = tokens.is_empty() && !show_all.get_untracked() && providers.len() > 3;
    let visible = if collapsed {
        &providers[..3]
    } else {
        &providers
    };
    for (name, id, display) in visible {
        let label = name.clone();
        let target = id.clone();
        let glyph = crate::features::extensions::ui::manager::extension_icon(id, display, "");
        let terms = format!("{name} {id} {}", display.keywords.join(" "));
        let name = name.clone();
        devices.push(setting(name.clone(), terms, move || {
            compact::row(move || {
                dismiss_keyboard();
                nav::push(Route::ExtensionDetail(target.clone()))
            })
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
    if collapsed {
        devices.push(setting("", "", move || {
            compact::row(move || show_all.set(true))
                .child(compact::glyph(Icon::ChevronDown))
                .child(
                    text(copy("Show all devices & extensions", "展开全部扩展与设备"))
                        .typo(Type::Callout)
                        .text_color(color::accent_ink()),
                )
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
            s().appearance,
            "外观 主题 配色 深色 夜间 视觉效果 简洁 磨砂 通透 毛玻璃 模糊 折射 Appearance color theme dark visual effects simple frosted liquid glass blur",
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
            s().backup,
            "存储与备份 自动备份 backup storage automatic",
            || crate::features::backup::ui::overview::backup_row().into_element(),
        ),
        shortcut(
            copy("Photo library", "图片管理"),
            Icon::Photo,
            copy("Manage storage", "管理存储空间"),
            "图片 照片 相册 photos images gallery",
            || nav::push(Route::PhotoLibrary { archived: false }),
        ),
        shortcut(
            copy("Manage storage", "管理存储空间"),
            Icon::Photo,
            s().backup,
            "图片质量 照片质量 压缩 归档 空间优化 storage archive quality",
            || nav::push(Route::ManageStorage),
        ),
        shortcut(
            copy("WebDAV folder", "WebDAV 文件夹"),
            Icon::Server,
            s().backup,
            "WebDAV 地址 云备份 server directory",
            || nav::push(Route::BackupWebDav),
        ),
        shortcut(
            s().backup_passphrase,
            Icon::Lock,
            s().backup,
            "备份口令 备份密码 加密 passphrase encryption",
            || nav::push(Route::BackupEncryption),
        ),
        shortcut(
            s().backup_export(),
            Icon::Archive,
            s().backup,
            "导出备份 备份文件 本地 nwbk file export",
            || open(Shortcut::Export),
        ),
        shortcut(
            s().backup_restore_file(),
            Icon::Archive,
            s().backup,
            "恢复备份 导入备份 还原 本地 nwbk restore import file",
            || open(Shortcut::Restore),
        ),
        shortcut(
            copy("Backup history", "备份历史"),
            Icon::CloudLock,
            s().backup,
            "WebDAV 恢复 历史备份 restore snapshots",
            || open(Shortcut::History),
        )
        .when(crate::features::backup::workflow::has_folder()),
        shortcut(
            copy("Cloud storage", "云端空间"),
            Icon::Archive,
            s().backup,
            "WebDAV 云端清理 整理图片 nwimg cloud storage cleanup",
            || nav::push(Route::BackupCloud),
        )
        .when(crate::features::backup::workflow::configured()),
        setting(
            copy("Diagnostics & logs", "诊断与日志"),
            "诊断与日志 Diagnostics & logs",
            || ui::diagnostics::row().into_element(),
        ),
        setting(
            copy("Version & updates", "版本与更新"),
            "版本与更新 APK Version & updates",
            || ui::updates::updates_row().into_element(),
        ),
    ]);
    add(copy("General", "通用"), general);
    // Exact names take precedence across sections, not just within a group.
    let mut groups = Vec::new();
    for (heading, mut hits) in sections {
        if exact {
            hits.retain(|row| row.title.to_lowercase() == needle);
        }
        if hits.is_empty() {
            continue;
        }
        let rows = hits.into_iter().enumerate().map(|(i, row)| {
            view()
                .child((i > 0).then(row_divider))
                .child((row.render)())
        });
        groups.push(section(move || heading, view().children(rows)));
    }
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
        return view().gap_3().child(ui::status::status_card()).child(page);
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
        || copy("Monthly budget", "每月预算"),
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

/// Mode, effects and color theme apply independently.
pub(crate) fn appearance_page() -> NavPage {
    use settings::VisualEffects;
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
                || copy("Visual effects", "视觉效果"),
                view()
                    .py_3()
                    .gap_3()
                    .child(
                        view().flex_row().gap_3().children(
                            [
                                VisualEffects::Simple,
                                VisualEffects::Frosted,
                                VisualEffects::Liquid,
                            ]
                            .map(effect_sample),
                        ),
                    )
                    .child(segmented(
                        vec![
                            Segment::new(VisualEffects::Simple, || copy("Simple", "简洁").into()),
                            Segment::new(VisualEffects::Frosted, || copy("Frosted", "磨砂").into()),
                            Segment::new(VisualEffects::Liquid, || copy("Liquid", "通透").into()),
                        ],
                        settings::visual_effects,
                        |choice| settings::edit_or_notify(|s| s.visual_effects = choice),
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
    let choice = if dark {
        settings::Appearance::Dark
    } else {
        settings::Appearance::Light
    };
    let chosen = move || settings::appearance() == choice;
    sample_tile(
        if dark {
            "appearance-sample-dark"
        } else {
            "appearance-sample-light"
        },
        chosen,
        move || settings::edit_or_notify(|s| s.appearance = choice),
    )
    .p_3()
    .gap_2()
    .bg(move || tone(|p| p.canvas))
    .style_when(move || !chosen(), move |s| s.border_color(tone(|p| p.line)))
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
}

/// A picture of one choice. The labelled control below names the same choice
/// for screen readers.
fn sample_tile(
    id: &'static str,
    chosen: impl Fn() -> bool + Copy + 'static,
    choose: impl Fn() + 'static,
) -> View {
    view()
        .test_id(id)
        .on_press(move || {
            if !chosen() {
                crate::ui::haptics::selection();
                choose();
            }
        })
        .active(|s| s.opacity(0.78))
        .flex_1()
        .min_w(px(0.0))
        .rounded(px(crate::ui::theme::radius::WELL))
        .border(px(1.5))
        .border_color(move || {
            let p = crate::ui::theme::active();
            if chosen() { p.accent } else { p.line }
        })
        .accessibility_elements_hidden(true)
}

/// One bar over the same still shapes. It is drawn, not sampled, so all three
/// looks stay visible whichever effect is on.
fn effect_sample(effect: settings::VisualEffects) -> impl IntoElement {
    use crate::ui::{material, theme::active};
    use settings::VisualEffects;
    let shape = |left: f32, size: f32, tint: fn() -> AdaptiveColor| {
        view()
            .absolute()
            .top(px(26.0 - size / 2.0))
            .left(relative(left))
            .size(px(size))
            .rounded_full()
            .bg(tint)
    };
    sample_tile(
        match effect {
            VisualEffects::Simple => "effect-sample-simple",
            VisualEffects::Frosted => "effect-sample-frosted",
            VisualEffects::Liquid => "effect-sample-liquid",
        },
        move || settings::visual_effects() == effect,
        move || settings::edit_or_notify(|s| s.visual_effects = effect),
    )
    .h(px(64.0))
    .overflow_hidden()
    .bg(|| active().canvas)
    .child(shape(0.14, 30.0, || active().accent))
    .child(shape(0.52, 36.0, || active().carbs))
    .child(material::effect_bar(
        view()
            .absolute()
            .left(px(8.0))
            .right(px(8.0))
            .top(px(24.0))
            .h(px(28.0))
            .rounded_full(),
        effect,
    ))
}

fn theme_row(choice: settings::Theme) -> impl IntoElement {
    let preview = crate::ui::theme::palette_for(choice);
    let selected = move || settings::theme() == choice;
    compact::row(move || {
        if !selected() {
            crate::ui::haptics::selection();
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
        None if settings::active_model_id().is_some() => copy("Needs setup", "需完善").into(),
        None => s().not_set_up.to_owned(),
    };
    entry_list_row(
        Icon::Server,
        || s().vision_model,
        summary,
        color::muted,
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
            if running == status.installed {
                return if s().lang == navi_health::recognition::Lang::Zh {
                    format!("{running} 个扩展")
                } else if running == 1 {
                    "1 extension".into()
                } else {
                    format!("{running} extensions")
                };
            }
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
