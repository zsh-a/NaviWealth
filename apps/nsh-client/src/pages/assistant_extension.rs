//! The assistant's extension card is a local, inert package proposal. Its
//! separate review page owns the actual permission and installation action.

#[cfg(feature = "extensions")]
use crate::ui::Size;
use crate::{
    data::assistant,
    domain::extension_proposal::{ExtensionDraft, ExtensionReceipt},
    i18n::catalog::copy,
    ui::{
        Btn, Icon, Type, Typo, color,
        feedback::{Tone, badge},
        icon,
        surface::card,
    },
};
use nsh_core::prelude::*;

#[cfg(feature = "extensions")]
fn section_title(title: &'static str) -> impl IntoElement {
    text(title).typo(Type::Subhead).text_color(color::MUTED)
}

#[cfg(feature = "extensions")]
fn mount_labels(manifest: &navi_extensions::Manifest) -> Vec<&'static str> {
    use crate::pages::extensions_page::slot_label;
    let mut labels: Vec<_> = manifest
        .slots
        .iter()
        .map(|slot| slot_label(*slot))
        .collect();
    if let Some(tab) = manifest.page_tab {
        labels.push(crate::pages::extensions_page::tab_label(tab));
    }
    if !manifest.record_kinds.is_empty() || manifest.owner_defined_kinds {
        for label in [
            copy("Record kinds", "记录类型"),
            copy("Today quick log", "今日快捷记录"),
            copy("Review sections", "回顾区块"),
        ] {
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
    }
    if manifest.importer.is_some() {
        labels.push(copy("Statement importer", "账单解析器"));
    }
    if manifest
        .dependencies
        .iter()
        .any(|dependency| !dependency.services.is_empty())
    {
        labels.push(copy("Shared services", "共享服务"));
    }
    if !manifest.source_tasks.is_empty() {
        labels.push(copy("Public source search", "公开资料搜索"));
    }
    if !manifest.file_tasks.is_empty() {
        labels.push(copy("Picked text files", "所选文本文件"));
    }
    if !manifest.model_tasks.is_empty() {
        labels.push(copy("AI tasks", "AI 任务"));
    }
    if !manifest.services.is_empty() {
        labels.push(copy("Read-only services", "只读服务"));
    }
    if !manifest.subscriptions.is_empty() {
        labels.push(copy("Foreground events", "前台事件"));
    }
    if manifest.event_review.is_some() {
        labels.push(copy("Event AI review", "事件 AI 复盘"));
    }
    labels
}

#[cfg(feature = "extensions")]
fn proposal_details(draft: &ExtensionDraft) -> impl IntoElement {
    let manifest = &draft.package.manifest;
    let uses = std::iter::once(copy("Its own private storage", "扩展自有数据空间").to_owned())
        .chain(manifest.permissions.iter().map(|permission| {
            crate::pages::extensions_page::permission_description(manifest, *permission)
        }))
        .chain(manifest.dependencies.iter().flat_map(|dependency| {
            dependency.services.iter().map(move |service| {
                format!(
                    "{} {} · {} v{}",
                    copy("Shared service from", "共享服务来自"),
                    dependency.provider,
                    service.label,
                    service.version
                )
            })
        }))
        .collect::<Vec<_>>();
    let matches = |key: &str| manifest.permissions.iter().any(|p| p.key() == key);
    let mut excludes = vec![copy(
        "Other extensions’ private data · model and search credentials · direct internet access",
        "其他扩展私有数据 · 模型与搜索凭据 · 直接联网",
    )];
    if !matches("read-finance") {
        excludes.push(copy("Finance transactions", "财务交易"));
    }
    if !matches("read-health") && !matches("read-health-series") && !matches("read-health-records")
    {
        excludes.push(copy("Garmin sleep / health data", "Garmin 睡眠与健康数据"));
    } else {
        if !matches("read-health-series") {
            excludes.push(copy("Historical health series", "历史健康序列"));
        }
        if !matches("read-health-records") {
            excludes.push(copy("Selected meal/body records", "当前餐食与身体记录"));
        }
    }
    if !matches("read-holdings") && !matches("read-portfolio") {
        excludes.push(copy("Holding values and quantities", "持仓价值与数量"));
    }
    if !matches("read-portfolio") {
        excludes.push(copy(
            "Full portfolio and account balances",
            "完整资产与账户余额",
        ));
    }
    if !matches("observe-events") {
        excludes.push(copy("Foreground activity notifications", "前台活动通知"));
    }
    if !matches("read-review") {
        excludes.push(copy(
            "Selected period summaries and review notes",
            "所选周期回顾汇总与笔记",
        ));
    }
    if !matches("read-records") {
        excludes.push(copy(
            "Cross-domain saved records and draft summaries",
            "跨领域已保存记录及草稿摘要",
        ));
    }
    if !matches("read-portfolio-history") {
        excludes.push(copy("Historical portfolio estimates", "历史资产估值"));
    }
    if !matches("import-file") {
        excludes.push(copy("Picked statement files", "所选账单文件"));
    }
    if !matches("source-tasks") {
        excludes.push(copy("Public search requests", "公开搜索请求"));
    }
    if !matches("file-tasks") {
        excludes.push(copy("Generic picked text files", "通用所选文本文件"));
    }
    if !matches("model-calls") && !matches("model-tasks") {
        excludes.push(copy("Model requests", "模型请求"));
    }
    let reveal_code = signal(false);
    let json = serde_json::to_string_pretty(manifest).unwrap_or_default();
    let script = draft.package.script.clone();
    view()
        .gap_4()
        .child(
            view()
                .gap_2()
                .child(section_title(copy("Mounts", "挂载位置")))
                .child(
                    view().flex_row().flex_wrap().gap_2().children(
                        mount_labels(manifest)
                            .into_iter()
                            .map(|label| badge(label, Tone::Neutral, None)),
                    ),
                ),
        )
        .child(
            view()
                .gap_2()
                .child(section_title(copy("Will request", "会使用")))
                .children(uses.into_iter().map(|label| {
                    view()
                        .flex_row()
                        .items_start()
                        .gap_2()
                        .child(icon(Icon::Check, 15.0, color::POSITIVE))
                        .child(
                            text(label)
                                .typo(Type::Body)
                                .text_color(color::INK)
                                .flex_1()
                                .min_w(px(0.0)),
                        )
                })),
        )
        .child((!manifest.dependencies.is_empty()).then(|| {
            view()
                .gap_2()
                .child(section_title(copy(
                    "Requests from other extensions",
                    "跨扩展授权申请",
                )))
                .children(manifest.dependencies.iter().map(|dep| {
                    let mut lines = Vec::new();
                    if !dep.record_kinds.is_empty() {
                        lines.push(format!(
                            "{}: {} · {} {}",
                            copy("Record kinds", "记录类型"),
                            dep.record_kinds.join(", "),
                            dep.events_days.unwrap_or_default(),
                            copy("calendar days", "日")
                        ));
                    }
                    if !dep.facts.is_empty() {
                        lines.push(format!(
                            "{}: {}",
                            copy("Published facts", "公开事实"),
                            dep.facts.join(", ")
                        ));
                    }
                    view()
                        .gap_1()
                        .child(
                            text(dep.provider.clone())
                                .typo(Type::Body)
                                .text_color(color::INK),
                        )
                        .child(
                            text(lines.join("\n"))
                                .typo(Type::Subhead)
                                .text_color(color::MUTED),
                        )
                }))
                .child(
                    text(copy(
                        "Each pair must be explicitly granted during review; access starts off.",
                        "每对扩展须在审查时明确授权；默认关闭。",
                    ))
                    .typo(Type::Caption)
                    .text_color(color::MUTED),
                )
        }))
        .child(
            view()
                .gap_2()
                .child(section_title(copy("Does not access", "不会访问")))
                .children(
                    excludes
                        .into_iter()
                        .map(|label| text(label).typo(Type::Subhead).text_color(color::MUTED)),
                ),
        )
        .child((!manifest.record_kinds.is_empty()).then(|| {
            view()
                .gap_2()
                .child(section_title(copy("Record kinds", "记录类型")))
                .child(
                    view().flex_row().flex_wrap().gap_2().children(
                        manifest
                            .record_kinds
                            .iter()
                            .map(|kind| badge(kind.name.clone(), Tone::Neutral, None)),
                    ),
                )
        }))
        .child((!manifest.tools.is_empty()).then(|| {
            view().gap_2()
                .child(section_title(copy("Read-only assistant tools", "只读助手工具")))
                .children(manifest.tools.iter().map(|tool| {
                    view().gap_1()
                        .child(text(tool.label.clone()).typo(Type::Body).text_color(color::INK))
                        .child(text(tool.description.clone()).typo(Type::Subhead).text_color(color::MUTED))
                }))
                .child(text(copy("Requires a separate explicit grant. Results are sent only in an owner-initiated assistant turn.", "需要单独明确授权，仅在你发起的助手对话中传送结果。")).typo(Type::Caption).text_color(color::MUTED))
        }))
        .child(
            (draft.preview.is_some()
                || draft.suggestion_preview.is_some()
                || draft.package.import_contracts().next().is_some()
                || draft.package.tool_contracts().next().is_some()
                || draft.package.hook_contracts().next().is_some()
                || draft.package.enrichment_contracts().next().is_some())
            .then(|| {
                view()
                    .gap_2()
                    .child(section_title(copy(
                        "Checked preview · sample data",
                        "已检查预览 · 示例数据",
                    )))
                    .child(draft.preview.as_ref().map(|preview| {
                        card()
                            .p_3()
                            .child(crate::ui::ext_view::render(&preview.view))
                    }))
                    .child(draft.suggestion_preview.as_ref().map(|suggestion| {
                        card()
                            .p_3()
                            .gap_1()
                            .child(
                                text(suggestion.title.clone())
                                    .typo(Type::Headline)
                                    .text_color(color::INK),
                            )
                            .child(
                                text(suggestion.subtitle.clone())
                                    .typo(Type::Subhead)
                                    .text_color(color::MUTED),
                            )
                    }))
                    .child(draft.package.tool_contracts().next().map(|(_, sample)| {
                        card().p_3().gap_1()
                            .child(text(copy("Assistant tool sample", "助手工具样例")).typo(Type::Headline).text_color(color::INK))
                            .child(text(sample.expected.text.clone()).typo(Type::Subhead).text_color(color::MUTED))
                            .children(sample.expected.facts.iter().map(|fact| {
                                let value = match fact.unit {
                                    navi_extensions::FactUnit::Count => fact.value.to_string(),
                                    navi_extensions::FactUnit::CnyMinor => format!("{} CNY fen", fact.value),
                                    navi_extensions::FactUnit::Milligrams => format!("{} mg", fact.value),
                                    navi_extensions::FactUnit::MilligramsPerCup => format!("{} mg/cup", fact.value),
                                };
                                text(format!("{} · {}", fact.label, value)).typo(Type::Body).text_color(color::BODY)
                            }))
                    }))
                    .child(draft.package.hook_contracts().next().map(|(_, sample)| {
                        card().p_3().gap_2()
                            .child(text(copy("After-import suggestion sample", "导入后建议样例")).typo(Type::Headline).text_color(color::INK))
                            .children(sample.expected.suggestions.is_empty().then(||text(copy("No suggestions in this sample", "此样例没有建议")).typo(Type::Subhead).text_color(color::MUTED)))
                            .children(sample.expected.suggestions.iter().map(|suggestion| {
                                view().gap_1()
                                    .child(text(suggestion.title.clone()).typo(Type::Body).text_color(color::INK))
                                    .child(text(suggestion.subtitle.clone()).typo(Type::Subhead).text_color(color::MUTED))
                                    .child(text(format!("{} · {}", copy("Own storage changes require Update", "自有数据变更须确认更新"), suggestion.patch.len())).typo(Type::Caption).text_color(color::MUTED))
                            }))
                    }))
                    .child(draft.package.enrichment_contracts().next().map(|(_, sample)| {
                        card().p_3().gap_2()
                            .child(text(copy("Statement suggestion sample", "账单建议样例")).typo(Type::Headline).text_color(color::INK))
                            .children(sample.expected.suggestions.is_empty().then(||text(copy("No suggestions in this sample", "此样例没有建议")).typo(Type::Subhead).text_color(color::MUTED)))
                            .children(sample.expected.suggestions.iter().map(|suggestion| {
                                let value = [suggestion.payee.clone(), suggestion.category_hint.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                                view().gap_1()
                                    .child(text(value).typo(Type::Body).text_color(color::INK))
                                    .child(text(suggestion.reason.clone()).typo(Type::Subhead).text_color(color::MUTED))
                            }))
                    }))
                    .child(draft.package.import_contracts().next().map(|(_, sample)| {
                        let rows = sample.expected.rows.len();
                        let issues = sample.expected.issues.len();
                        card().p_3().child(
                            text(format!(
                                "{} · {}",
                                if crate::i18n::catalog::is_zh() {
                                    format!("{rows} 条待核对交易")
                                } else {
                                    format!("{rows} statement rows")
                                },
                                if crate::i18n::catalog::is_zh() {
                                    format!("{issues} 条跳过")
                                } else {
                                    format!("{issues} skipped")
                                }
                            ))
                            .typo(Type::Body)
                            .text_color(color::BODY),
                        )
                    }))
            }),
        )
        .child(when(
            move || reveal_code.get(),
            move || {
                card()
                    .p_3()
                    .gap_2()
                    .child(
                        text(json.clone())
                            .typo(Type::Caption)
                            .text_color(color::BODY),
                    )
                    .child((!script.is_empty()).then(|| {
                        text(script.clone())
                            .typo(Type::Caption)
                            .text_color(color::BODY)
                    }))
            },
        ))
        .child(
            Btn::ghost()
                .size(Size::Small)
                .label(move || {
                    if reveal_code.get() {
                        copy("Hide manifest and code", "收起清单与代码").into()
                    } else {
                        copy("View manifest and code", "查看清单与代码").into()
                    }
                })
                .on_press(move || reveal_code.update(|open| *open = !*open)),
        )
}

pub(super) fn proposal_card(
    proposal_id: String,
    draft: ExtensionDraft,
    error: Signal<Option<String>>,
) -> AnyElement {
    let manifest = &draft.package.manifest;
    let name = manifest.name.clone();
    let version = manifest.version.clone();
    let dismiss_id = proposal_id.clone();
    #[cfg(feature = "extensions")]
    let edit_id = proposal_id.clone();
    let body = card()
        .p_4()
        .gap_4()
        .child(
            view()
                .flex_row()
                .items_start()
                .gap_3()
                .child(
                    crate::ui::material::glass_card(
                        view()
                            .size(px(44.0))
                            .rounded(px(12.0))
                            .items_center()
                            .justify_center(),
                    )
                    .child(icon(Icon::Chip, 22.0, color::INK)),
                )
                .child(
                    view()
                        .gap_1()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(
                            view()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .child(text(name).typo(Type::Headline).text_color(color::INK))
                                .child(badge(copy("Proposal", "提案"), Tone::Caution, None)),
                        )
                        .child(
                            text(format!(
                                "v{version} · {}",
                                copy("AI generated", "由 AI 生成")
                            ))
                            .typo(Type::Caption)
                            .text_color(color::MUTED),
                        ),
                ),
        )
        .child(
            text(draft.summary.clone())
                .typo(Type::Body)
                .text_color(color::BODY),
        );
    #[cfg(feature = "extensions")]
    let body = body.child(proposal_details(&draft));
    #[cfg(not(feature = "extensions"))]
    let body = body.child(
        text(copy(
            "Extension execution is not available on this build. This proposal stays local.",
            "此版本尚未开启扩展执行；提案留在本机。",
        ))
        .typo(Type::Subhead)
        .text_color(color::MUTED),
    );
    let actions = view().flex_row().flex_wrap().gap_2().items_center();
    #[cfg(feature = "extensions")]
    let actions = actions
        .child(
            Btn::ghost()
                .label(|| copy("Edit proposal", "修改提案").into())
                .disabled(assistant::busy)
                .on_press(move || match assistant::edit_pending_extension(&edit_id) {
                    Ok(()) => error.set(None),
                    Err(problem) => error.set(Some(problem)),
                }),
        )
        .child(
            Btn::tonal()
                .label(|| copy("Review extension", "审查扩展").into())
                .disabled(assistant::busy)
                .on_press(move || {
                    let Some(session) = assistant::current_view() else {
                        return;
                    };
                    match assistant::extension_target(&session.id, &proposal_id) {
                        Ok(_) => crate::nav::push(crate::nav::Route::ExtensionProposal {
                            session_id: session.id,
                            proposal_id: proposal_id.clone(),
                        }),
                        Err(problem) => error.set(Some(problem)),
                    }
                }),
        );
    body.child(
        actions.child(
            Btn::ghost()
                .label(|| copy("Dismiss proposal", "忽略提案").into())
                .disabled(assistant::busy)
                .on_press(move || match assistant::dismiss_pending(&dismiss_id) {
                    Ok(()) => error.set(None),
                    Err(problem) => error.set(Some(problem)),
                }),
        ),
    )
    .into_element()
}

pub(super) fn receipt(receipt: ExtensionReceipt) -> AnyElement {
    let body = card()
        .p_3()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(icon(Icon::Check, 18.0, color::POSITIVE))
                .child(
                    text(copy("Extension confirmed", "扩展已确认"))
                        .typo(Type::Headline)
                        .text_color(color::INK),
                ),
        )
        .child(
            text(format!("{} · v{}", receipt.name, receipt.version))
                .typo(Type::Body)
                .text_color(color::BODY),
        );
    #[cfg(feature = "extensions")]
    let body = body.child(dynamic(move || {
        let Some(installed) = crate::data::extensions::get(&receipt.id) else {
            return text(copy("No longer installed", "已卸载"))
                .typo(Type::Caption)
                .text_color(color::MUTED)
                .into_element();
        };
        let id = receipt.id.clone();
        let same = installed.manifest().version == receipt.version;
        Btn::tonal()
            .size(Size::Small)
            .label(move || {
                if same {
                    copy("View extension", "查看扩展").into()
                } else {
                    copy("View current version", "查看当前版本").into()
                }
            })
            .on_press(move || crate::nav::push(crate::nav::Route::ExtensionDetail(id.clone())))
            .into_element()
    }));
    body.into_element()
}
