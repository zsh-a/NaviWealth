use super::*;
pub(super) fn provider_choice(
    key: extensions::registry::providers::ProviderKey,
    id: String,
    error: Signal<Option<String>>,
    title: impl Fn(bool) -> String + 'static,
) -> AnyElement {
    use extensions::registry::providers;
    view()
        .child(dynamic(move || {
            let chosen = providers::selected(key).as_deref() == Some(&id);
            let label = title(chosen);
            if chosen && id == key.default_id() {
                return view()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .py_2()
                    .min_h(px(compact::ROW))
                    .child(compact::glyph(Icon::Check))
                    .child(
                        text(label)
                            .typo(Type::Body)
                            .flex_1()
                            .text_color(color::ink()),
                    )
                    .into_element();
            }
            let id = id.clone();
            compact::row(move || {
                let next =
                    (providers::selected(key).as_deref() != Some(&id)).then_some(id.as_str());
                if let Err(problem) = providers::choose(key, next) {
                    error.set(Some(problem));
                }
            })
            .accessibility_label(Some(label.clone().into()))
            .child(compact::glyph(Icon::Sliders))
            .child(
                text(label)
                    .typo(Type::Body)
                    .flex_1()
                    .text_color(color::accent_ink()),
            )
            .into_element()
        }))
        .into_element()
}
pub(super) fn tab_choice(
    tab: navi_extensions::PageTab,
    id: String,
    error: Signal<Option<String>>,
) -> AnyElement {
    let bundled = id == extensions::registry::providers::ProviderKey::tab(tab).default_id();
    provider_choice(
        extensions::registry::providers::ProviderKey::tab(tab),
        id,
        error,
        move |chosen| {
            if chosen {
                if bundled {
                    format!("{} · {}", copy("Main page", "主页"), tab_label(tab))
                } else {
                    copy("Use built-in provider", "使用内置提供者").to_owned()
                }
            } else {
                format!(
                    "{} · {}",
                    copy("Use as main page", "设为主页"),
                    tab_label(tab)
                )
            }
        },
    )
}
pub(super) fn entry_choice(
    key: extensions::registry::providers::ProviderKey,
    id: String,
    error: Signal<Option<String>>,
) -> AnyElement {
    use extensions::registry::providers::ProviderKey;
    let bundled = id == key.default_id();
    provider_choice(key, id, error, move |chosen| {
        if chosen {
            return if bundled {
                match key {
                    ProviderKey::ValuationMaintenance => {
                        copy("Default for prices and rates", "价格与汇率的默认扩展")
                    }
                    ProviderKey::GarminHealth => {
                        copy("Default for Garmin health", "Garmin 健康的默认扩展")
                    }
                    _ => unreachable!("standalone feature choice"),
                }
            } else if key.is_core() {
                copy("Use built-in provider", "使用内置提供者")
            } else {
                copy("Use default provider", "使用默认提供者")
            }
            .into();
        }
        match key {
            ProviderKey::ValuationMaintenance => copy("Use for prices and rates", "用于价格与汇率"),
            ProviderKey::GarminHealth => copy("Use for Garmin health", "用于 Garmin 健康"),
            _ => unreachable!("standalone feature choice"),
        }
        .to_owned()
    })
}
pub(super) fn context_kind(kind: navi_extensions::AgentContextKind) -> &'static str {
    use navi_extensions::AgentContextKind::*;
    match kind {
        TodaySummary => copy("Today's summary", "今日汇总"),
        Spending => copy("Bounded spending summary", "限定日期支出汇总"),
        Health => copy("Bounded health series", "限定日期健康序列"),
        ReviewSummary => copy("Declared Review sections", "已声明回顾分区"),
        Portfolio => copy("Current portfolio", "当前资产组合"),
        AssetHistory => copy("Estimated net worth history", "净资产估算历史"),
        AssetHistoryBreakdown => copy("Estimated net worth change breakdown", "净资产估算变动构成"),
    }
}

pub(super) fn mounts(manifest: &Manifest, effective_pins: Option<usize>) -> Vec<(String, String)> {
    let mut rows: Vec<_> = manifest
        .slots
        .iter()
        .map(|s| (slot_label(*s).into(), copy("Declared", "已声明").into()))
        .collect();
    if let Some(tab) = manifest.page_tab {
        rows.push((
            copy("Main page provider", "主页提供方").into(),
            tab_label(tab).into(),
        ));
    }
    for route in &manifest.routes {
        rows.push((copy("Feature page", "功能页面").into(), route.title.clone()));
    }
    if let Some(importer) = &manifest.importer {
        rows.push((
            copy("Statement importer", "账单导入器").into(),
            importer.extensions.join(", "),
        ));
    }
    for task in &manifest.source_tasks {
        rows.push((
            copy("Public search task", "公开搜索任务").into(),
            task.label.clone(),
        ));
    }
    for task in &manifest.file_tasks {
        rows.push((
            copy("File task", "文件任务").into(),
            file_task_description(task),
        ));
    }
    for task in &manifest.model_tasks {
        rows.push((copy("AI task", "AI 任务").into(), task.label.clone()));
    }
    for context in &manifest.agent_contexts {
        rows.push((
            copy("Assistant read context", "对话读取上下文").into(),
            format!("{} · {}", context.label, context_kind(context.kind)),
        ));
    }
    for service in &manifest.services {
        rows.push((
            copy("Read-only service", "只读服务").into(),
            format!("{} · v{}", service.label, service.version),
        ));
    }
    if !manifest.subscriptions.is_empty() {
        rows.push((
            copy("Foreground events", "前台事件").into(),
            manifest
                .subscriptions
                .iter()
                .copied()
                .map(event_label)
                .collect::<Vec<_>>()
                .join(" · "),
        ));
    }
    if manifest.import_committed {
        rows.push((
            copy("Import committed hook", "账单确认后检查").into(),
            copy("Suggestions only", "仅建议").into(),
        ));
    }
    if manifest.statement_enricher {
        rows.push((
            copy("Statement enrichment", "账单补全建议").into(),
            copy("Owner-requested", "由你请求").into(),
        ));
    }
    for tool in &manifest.tools {
        rows.push((
            copy("Assistant tool", "对话工具").into(),
            tool.label.clone(),
        ));
    }
    if manifest.event_review.is_some() {
        rows.push((
            copy("Event detail model review", "事件详情 AI 解读").into(),
            copy("Owner-tapped", "由你点击").into(),
        ));
    }
    if !manifest.record_kinds.is_empty() || manifest.owner_defined_kinds {
        rows.push((
            copy("Record kinds", "记录类型").into(),
            if manifest.owner_defined_kinds {
                copy("Owner-managed", "可管理").into()
            } else {
                manifest.record_kinds.len().to_string()
            },
        ));
        let pinned = effective_pins.unwrap_or_else(|| {
            manifest
                .record_kinds
                .iter()
                .filter(|kind| kind.pinned)
                .count()
        });
        if pinned > 0 {
            rows.push((
                copy("Today quick log", "今日快捷记录").into(),
                pinned.to_string(),
            ));
        }
        rows.push((
            copy("Review sections", "回顾区块").into(),
            copy("Declared", "已声明").into(),
        ));
    }
    rows
}
pub(super) fn kind_value(value: &ValueSpec) -> String {
    match value {
        ValueSpec::Occurrence => copy("Occurrence", "发生").into(),
        ValueSpec::Quantity { unit, step } => format!("+{step} {unit}"),
        ValueSpec::Scale => copy("Scale 1–5", "程度 1–5").into(),
        ValueSpec::Duration { step_minutes } => {
            format!("+{step_minutes} {}", copy("min", "分"))
        }
    }
}
pub(super) fn kind_rows(manifest: &Manifest) -> Vec<(String, String)> {
    manifest
        .record_kinds
        .iter()
        .map(|kind| (kind.name.clone(), kind_value(&kind.value)))
        .collect()
}
