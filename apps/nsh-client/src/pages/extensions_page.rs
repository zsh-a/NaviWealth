//! Extension management and Store: reviewed packages, permissions and status.
use super::parts::{status_bar, task_footer, top_bar};
use crate::{
    i18n::catalog::copy,
    nav,
    ui::{Type, Typo, color, space},
};
use nsh_base::nav_page;
use nsh_core::{element::NavPage, prelude::*};

/// Managed package review is a full-page decision. Both native and header
/// Back must consult its staged review state rather than remove its route.
fn page(
    title: impl Fn() -> SharedString + 'static + Clone,
    back: impl Fn() + Copy + 'static,
    body: impl IntoElement,
    footer: impl IntoElement,
) -> NavPage {
    super::settings_kit::managed_page(
        title,
        back,
        body,
        footer,
        when(
            || !crate::pages::record_actions::overlay_open(),
            || crate::ui::toast::toast_view(|| safe_area().bottom.0 + 12.0),
        ),
    )
}

fn page_with_action(
    title: impl Fn() -> SharedString + 'static + Clone,
    back: impl Fn() + 'static,
    body: impl IntoElement,
    trailing: Option<AnyElement>,
) -> NavPage {
    nav_page()
        .title(title.clone())
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            crate::ui::surface::viewport()
                .child(top_bar(title, back, trailing))
                .child(
                    crate::ui::surface::form_scroll().flex_1().child(
                        view()
                            .px(px(space::GUTTER))
                            .pt_3()
                            .pb(move || px(safe_area().bottom.0 + 32.0))
                            .gap_4()
                            .child(body),
                    ),
                )
                // A pushed native navigation surface does not share home's
                // overlay. Mirror the same timed Undo here while no task
                // sheet covers it; the home host still owns the deadline.
                .child(when(
                    || !crate::pages::record_actions::overlay_open(),
                    || crate::ui::toast::toast_view(|| safe_area().bottom.0 + 12.0),
                )),
        )
}

mod enabled {
    use super::*;
    use crate::{
        data::{
            assistant, clock,
            extensions::{self, Extension, Prepared, ReviewMode, providers::ProviderKey, store},
            tasks,
        },
        nav::Route,
        pages::detail_kit,
        ui::{
            Btn, Icon, IconBtn, Size, compact,
            field::text_input,
            icon,
            segmented::{Segment, segmented},
            surface::{card, hairline},
            toggle::{bound_switch, compact_switch},
        },
    };
    use navi_extensions::{
        Dependency, DraftKind, ForegroundEventKind, HealthRecordKind, HealthSeriesKind, Manifest,
        Permission, PrivateField, PrivateFieldType, RecordType, ServiceSpec, Slot, ValueSpec,
    };

    pub(crate) fn permission_label(p: Permission) -> &'static str {
        match p {
            Permission::ReadPortfolio => copy(
                "Read current portfolio (account balances and holdings)",
                "读取当前资产（账户余额与持仓）",
            ),
            Permission::ReadAccountDetails => {
                copy("Read selected account details", "读取所选账户详情")
            }
            Permission::ReadHoldingDetails => {
                copy("Read selected holding details", "读取所选持仓详情")
            }
            Permission::ReadValuationRecords => copy("Read valuation records", "读取估值记录"),
            Permission::ReadAssetHistory => {
                copy("Read full estimated asset history", "读取完整资产估算历史")
            }
            Permission::ReadValuationSnapshots => copy("Read recorded net worth", "读取净值快照"),
            Permission::ReadPortfolioHistory => {
                copy("Read estimated portfolio history", "读取历史资产估值")
            }
            Permission::PublishServices => copy(
                "Publish declared read-only services",
                "发布已声明的只读服务",
            ),
            Permission::ObserveEvents => copy(
                "Receive foreground activity notifications",
                "接收前台活动通知",
            ),
            Permission::ReadToday => copy("Read Today overview", "读取今日概览"),
            Permission::ReadReview => {
                copy("Read selected period summaries", "读取所选周期回顾汇总")
            }
            Permission::ReadRecords => copy(
                "Read saved records and draft summaries",
                "读取已保存记录及草稿摘要",
            ),
            Permission::ProposeRecords => copy(
                "Prepare record drafts (confirmation required)",
                "发起记录草稿（须你确认）",
            ),
            Permission::ReadFinance => copy(
                "Read CNY transactions (recent days only)",
                "读取人民币交易（仅近期）",
            ),
            Permission::PublishFacts => copy(
                "Publish figures for the Review reading",
                "为回顾解读提供数字",
            ),
            Permission::ReadHealth => copy("Read health summary", "读取健康摘要"),
            Permission::ReadHealthSeries => copy("Read recent health series", "读取近期健康序列"),
            Permission::RunIntegration => copy("Run external integration", "运行外部集成"),
            Permission::UseBle => copy("Use Bluetooth device profiles", "使用蓝牙设备配置"),
            Permission::WriteMeasurementDrafts => {
                copy("Prepare measurement drafts", "准备测量草稿")
            }
            Permission::WriteHealthObservations => {
                copy("Save source health observations", "保存来源健康观测")
            }
            Permission::ReadHealthRecords => {
                copy("Read selected health record", "读取当前健康记录")
            }
            Permission::ReadHoldings => copy("Read selected holding position", "读取当前持仓详情"),
            Permission::ImportHook => {
                copy("Check committed statement imports", "检查已确认的账单导入")
            }
            Permission::EnrichStatement => copy(
                "Suggest merchants and categories for statement rows",
                "为账单行建议商户和类别",
            ),
            Permission::AssistantTools => copy(
                "Allow assistant extension capabilities",
                "允许对话使用扩展能力",
            ),
            Permission::SourceTasks => copy(
                "Search public sources (confirmation required)",
                "搜索公开资料（须逐次确认）",
            ),
            Permission::FileTasks => copy(
                "Read text files you pick (confirmation required)",
                "读取你选择的文本文件（须逐次确认）",
            ),
            Permission::ModelTasks => copy("Run declared AI tasks", "运行已声明的 AI 任务"),
            Permission::ModelCalls => copy(
                "Review an event with your model (only when tapped)",
                "使用你的模型解读事件（仅在你点击时）",
            ),
            Permission::ImportFile => copy(
                "Parse files you pick into statement drafts",
                "将你选择的文件解析为账单草稿",
            ),
            Permission::WriteEvents => copy(
                "Add own event records (only when tapped)",
                "新增自有事件记录（仅在你点击时）",
            ),
        }
    }
    fn draft_kind_label(kind: DraftKind) -> &'static str {
        match kind {
            DraftKind::Money => copy("Transactions", "收支交易"),
            DraftKind::Meal => copy("Meals", "餐食"),
            DraftKind::Weight => copy("Weight", "体重"),
            DraftKind::Trade => copy("Investment trades", "投资交易"),
            DraftKind::Balance => copy("Balance checks", "余额核对"),
            DraftKind::Price => copy("Prices", "价格"),
            DraftKind::Note => copy("Review notes", "回顾笔记"),
            DraftKind::Account => copy("New accounts", "新建账户"),
            DraftKind::Budget => copy("Monthly budget", "月度预算"),
        }
    }
    fn event_label(kind: ForegroundEventKind) -> &'static str {
        match kind {
            ForegroundEventKind::AppForeground => copy("App enters foreground", "应用进入前台"),
            ForegroundEventKind::PageOpened => copy("Opened page category", "打开页面类别"),
            ForegroundEventKind::RecordConfirmed => {
                copy("Confirmed record kinds and count", "确认记录类别和数量")
            }
            ForegroundEventKind::ImportCommitted => {
                copy("Confirmed import row count", "确认导入行数")
            }
            ForegroundEventKind::HoldingUpdated => copy("Holding change type", "持仓变更类别"),
            ForegroundEventKind::PeriodClosed => {
                copy("Closed calendar week or month", "已结束自然周或月")
            }
        }
    }
    fn service_fields(fields: &[PrivateField]) -> String {
        if fields.is_empty() {
            return copy("None", "无").into();
        }
        fields
            .iter()
            .map(|field| {
                let kind = match field.kind {
                    PrivateFieldType::Text => copy("text", "文本"),
                    PrivateFieldType::Integer => copy("integer", "整数"),
                    PrivateFieldType::Boolean => copy("boolean", "布尔值"),
                    PrivateFieldType::Day => copy("day", "日期"),
                    PrivateFieldType::Decimal => copy("decimal", "精确小数"),
                };
                format!(
                    "{}: {kind}{}",
                    field.name,
                    if field.optional { "?" } else { "" }
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
    fn service_description(service: &ServiceSpec) -> String {
        let mut lines = vec![
            format!("{} · {} v{}", service.label, service.id, service.version),
            format!(
                "{}: {}",
                copy("Input", "输入"),
                service_fields(&service.input)
            ),
            format!(
                "{}: {}",
                copy("Output", "输出"),
                service_fields(&service.output)
            ),
        ];
        if let Some(source) = &service.source {
            let filters = source
                .bind
                .iter()
                .map(|(field, param)| format!("{field} ← {param}"))
                .collect::<Vec<_>>()
                .join(", ");
            lines.push(format!(
                "{}: {} · {}: {}",
                copy("Private table projection", "私有表投影"),
                source.table,
                copy("Fields", "字段"),
                if source.fields.is_empty() {
                    copy("Matching count only", "仅匹配数").to_owned()
                } else {
                    source.fields.join(", ")
                }
            ));
            lines.push(format!(
                "{}: {} · {}: {}",
                copy("Filters", "筛选"),
                if filters.is_empty() {
                    copy("None", "无").to_owned()
                } else {
                    filters
                },
                copy("Index", "索引"),
                source
                    .index
                    .as_deref()
                    .unwrap_or(copy("Row identity", "记录标识"))
            ));
            lines.push(format!(
                "{}: {} · {}",
                copy(
                    "Rows per call (plus matching count)",
                    "单次行数及完整匹配数"
                ),
                source.limit,
                if source.descending {
                    copy("Descending", "降序")
                } else {
                    copy("Ascending", "升序")
                }
            ));
            if let Some(day) = &source.day_field {
                lines.push(format!(
                    "{}: {day}",
                    copy("Review date field", "回顾日期字段")
                ));
            }
        } else {
            lines.push(
                copy(
                    "Only supplied parameters; no private rows",
                    "仅使用调用参数，不读取私有记录",
                )
                .into(),
            );
        }
        lines.join("\n")
    }
    fn service_dependency_issue(dep: &Dependency) -> Option<&'static str> {
        let Some(provider) = extensions::get(&dep.provider) else {
            return Some(copy("Provider not installed", "未安装提供方"));
        };
        if !provider.enabled {
            return Some(copy("Provider is disabled", "提供方已停用"));
        }
        if dep.services.is_empty() {
            return None;
        }
        if !dep
            .services
            .iter()
            .all(|service| provider.manifest().services.contains(service))
        {
            return Some(copy(
                "Service contract or version unavailable",
                "服务契约或版本不匹配",
            ));
        }
        if !provider.granted.contains(&Permission::PublishServices) {
            return Some(copy(
                "Provider service publishing is not authorized",
                "提供方尚未授权发布服务",
            ));
        }
        None
    }
    fn file_task_description(task: &navi_extensions::FileTask) -> String {
        format!(
            "{} · {} · {} {} B",
            task.label,
            task.extensions
                .iter()
                .map(|ext| format!(".{ext}"))
                .collect::<Vec<_>>()
                .join(", "),
            copy("at most", "至多"),
            task.max_bytes
        )
    }

    /// Disclose the actual requested window and categories, not just the grant name.
    pub(crate) fn permission_description(manifest: &Manifest, p: Permission) -> String {
        if p == Permission::UseBle {
            let profiles = manifest
                .ble
                .as_ref()
                .map(|spec| {
                    spec.profiles
                        .iter()
                        .map(|profile| {
                            let names = profile.name_prefixes.join(", ");
                            format!(
                                "{} · {}\n{} / {} / {}",
                                profile.id, names, profile.service, profile.write, profile.notify
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default();
            return format!(
                "{}\n{}\n{}",
                permission_label(p),
                copy(
                    "Connect only while this extension is in the foreground, using the reviewed profiles.",
                    "仅在本扩展位于前台时使用已审核的配置连接设备。"
                ),
                profiles
            );
        }
        if p == Permission::WriteMeasurementDrafts {
            return format!(
                "{}\n{}",
                permission_label(p),
                copy(
                    "Prepare device measurements for your native review. Saving requires your confirmation.",
                    "准备设备测量供你在原生页面核对，保存须你确认。"
                )
            );
        }
        if p == Permission::RunIntegration {
            let origins = manifest
                .integration
                .as_ref()
                .map(|s| s.origins.join(" · "))
                .unwrap_or_default();
            return format!(
                "{}\n{}\n{}",
                permission_label(p),
                copy(
                    "Authorize requests to the listed origins and foreground tasks if declared. The host keeps the key private.",
                    "授权访问以下服务；若声明前台任务则自动运行。密钥由宿主保管。"
                ),
                origins
            );
        }
        if p == Permission::WriteHealthObservations {
            return format!(
                "{}\n{}",
                permission_label(p),
                copy(
                    "Save bounded dated observations under this package's own source. Existing records from other providers are not changed.",
                    "仅在本扩展来源下保存限定日期的观测，不修改其他来源的记录。"
                )
            );
        }
        if p == Permission::ReadAssetHistory {
            return format!(
                "{}\n{}",
                permission_label(p),
                copy(
                    "All saved dates of recalculated net worth, missing rates and attributed change details. Native refresh and record navigation require your tap.",
                    "全部留存日期的重新估算净值、缺失汇率和变化归因明细。原生刷新与记录导航须你点击。"
                )
            );
        }
        if p == Permission::ReadValuationSnapshots {
            return format!(
                "{}\n{}",
                permission_label(p),
                copy(
                    "Immutable recorded net worth, captured account balances, holdings and exchange rates. Does not read raw journal entries or alter snapshots.",
                    "已留存净值及当时账户余额、持仓和汇率。不读取原始账本交易，也不会改写快照。"
                )
            );
        }
        if p == Permission::ReadValuationRecords {
            return format!(
                "{}\n{}",
                permission_label(p),
                copy(
                    "Saved exchange rates, daily price revisions, valuation audit records and the names affected by missing rates. Native manual-rate and refresh workflows require your tap.",
                    "已保存汇率、每日价格版本、估值变更记录及缺少汇率影响的资产名称。手工汇率录入和刷新须你点击。",
                )
            );
        }
        if p == Permission::ReadHoldingDetails {
            return format!(
                "{}\n{}",
                permission_label(p),
                copy(
                    "Selected holding only: cost, quantity, gain, dividends, listing and quote provenance, complete paged trade and price observations. Opens native edit, receipt and explicit price-refresh workflows on your tap.",
                    "仅所选持仓：成本、数量、盈亏、股息、证券绑定及报价来源、完整分页交易与价格观测。点击时才打开原生编辑、凭证或价格刷新流程。",
                )
            );
        }
        if p == Permission::ReadAccountDetails {
            return format!(
                "{}\n{}",
                permission_label(p),
                copy(
                    "Selected account only: opening and current balance, 30-day trend, complete paged transaction amounts, titles and note excerpts, balance-check history and correction identities. Native edit and recording require your tap.",
                    "仅所选账户：期初及当前余额、30 天趋势、完整分页流水金额、名称和备注摘要、核对历史及关联凭证标识。编辑与记录须你点击。",
                )
            );
        }
        if p == Permission::ReadToday {
            return format!(
                "{}\n{}",
                permission_label(p),
                copy(
                    "Current-day nutrition, spending by currency, Garmin and goal; latest dated weight and weekly change; pending draft count and brief labels, setup and Review status. Opens native workflows only on your tap.",
                    "今日营养、分币种支出、Garmin 和目标；最近有日期的体重及每周变化；待确认草稿数量与简短标签、设置和回顾状态。仅在你点击时打开原生流程。",
                )
            );
        }
        if p == Permission::ReadReview
            && let Some(spec) = &manifest.inputs.review
        {
            let mut sections = spec
                .sections
                .iter()
                .map(|section| match section {
                    navi_extensions::ReviewSection::Finance if spec.finance_details => copy(
                        "Finance summaries, all categories, holding contributions, income, spending and bookkeeping transaction details (including names, amounts, dates and identities)",
                        "财务汇总、全部分类、持仓归因、收支及账务调整交易明细（含名称、金额、日期与标识）",
                    ),
                    navi_extensions::ReviewSection::Finance => copy(
                        "Finance summaries, cash flow and net-worth attribution",
                        "财务汇总、现金流与净资产归因",
                    ),
                    navi_extensions::ReviewSection::Health if spec.health_details => copy(
                        "Health summaries, calorie and weight goals, up to 90 days of dated weight and body-fat estimates by algorithm, Garmin measurement counts and sync status",
                        "健康汇总、热量及体重目标、最多90日带日期的体重与分算法体脂估算、Garmin测量计数及同步状态",
                    ),
                    navi_extensions::ReviewSection::Health => copy(
                        "Health summaries, calorie goal and daily measurements",
                        "健康汇总、热量目标与每日测量",
                    ),
                    navi_extensions::ReviewSection::Events if spec.event_associations => copy(
                        "Visible event types and dated individual records (original values, names, times and identities), and selected-period sleep averages on days with and without a chosen event log",
                        "可见事件类型及带日期的记录明细（含原始值、名称、时间和标识），及所选期间记录与未记录指定事件的日期睡眠均值",
                    ),
                    navi_extensions::ReviewSection::Events if spec.event_details => copy(
                        "Visible event types and dated individual records (original values, names, times and identities)",
                        "可见事件类型及带日期的记录明细（含原始值、名称、时间和标识）",
                    ),
                    navi_extensions::ReviewSection::Events => copy(
                        "Visible event-kind aggregates and daily trends",
                        "可见事件类型汇总及每日趋势",
                    ),
                    navi_extensions::ReviewSection::Notes => {
                        copy("Notes in the selected period", "所选期间的笔记")
                    }
                })
                .collect::<Vec<_>>()
                .join(" · ");
            if spec.reading_details {
                sections.push_str(copy(
                    " · Saved AI period readings, exact cited figures and follow-up questions; owner-approved generation and native calculation/assistant actions",
                    " · 已保存的 AI 周期解读、准确引用数字及追问；需本人同意生成，并可打开原生计算依据与助理",
                ));
            }
            return format!(
                "{}\n{} {}\n{}\n{}",
                permission_label(p),
                copy("Calendar weeks or months back:", "日历周或月最多往前："),
                spec.max_back,
                sections,
                copy(
                    "Includes the preceding comparison period and trailing weight baseline when applicable.",
                    "包括上一对比周期及适用的前置体重趋势基准。"
                )
            );
        }
        if p == Permission::SourceTasks {
            return format!(
                "{}\n{}\n{}",
                permission_label(p),
                copy(
                    "Every query is reviewed before sending to your configured Brave Search connection.",
                    "每次向已配置的 Brave Search 连接发送查询前均须审核。"
                ),
                manifest
                    .source_tasks
                    .iter()
                    .map(|task| format!("{} · {}", task.label, task.id))
                    .collect::<Vec<_>>()
                    .join(" · ")
            );
        }
        if p == Permission::FileTasks {
            return format!(
                "{}\n{}",
                permission_label(p),
                manifest
                    .file_tasks
                    .iter()
                    .map(file_task_description)
                    .collect::<Vec<_>>()
                    .join("\n")
            );
        }
        if p == Permission::AssistantTools {
            let mut declared = manifest
                .tools
                .iter()
                .map(|tool| format!("{} · {}", tool.label, tool.description))
                .collect::<Vec<_>>();
            declared.extend(
                manifest
                    .agent_contexts
                    .iter()
                    .map(|context| format!("{} · {}", context.label, context_kind(context.kind))),
            );
            declared.extend(
                manifest
                    .model_tasks
                    .iter()
                    .filter(|task| task.agent)
                    .map(|task| {
                        format!(
                            "{} · {}",
                            task.label,
                            copy("Structured AI result", "结构化 AI 结果")
                        )
                    }),
            );
            return format!("{}\n{}", permission_label(p), declared.join("\n"));
        }
        if p == Permission::ModelTasks {
            return format!(
                "{}\n{}\n{}",
                permission_label(p),
                copy(
                    "Standalone tasks show their exact input and model before sending. Tasks marked for conversation can be completed within your requested assistant turn when both grants are enabled.",
                    "独立任务每次发送前均审核实际输入与模型。标为对话任务的能力，在两项授权开启后，可于你请求的对话中完成。"
                ),
                manifest
                    .model_tasks
                    .iter()
                    .map(|task| {
                        if task.agent {
                            let input = task
                                .input
                                .iter()
                                .map(|field| field.name.as_str())
                                .collect::<Vec<_>>()
                                .join("、");
                            let output = task
                                .output
                                .iter()
                                .map(|field| field.name.as_str())
                                .collect::<Vec<_>>()
                                .join("、");
                            format!(
                                "{} · {}\n{}\n{}: {} · {}: {}",
                                task.label,
                                copy("Conversation task", "对话任务"),
                                task.instructions,
                                copy("Input", "输入"),
                                input,
                                copy("Result", "结果"),
                                output
                            )
                        } else {
                            format!("{} · {}", task.label, task.id)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            );
        }
        if p == Permission::PublishServices {
            return format!(
                "{}\n{}\n{}",
                permission_label(p),
                copy(
                    "Only owner-approved extension pairs may call these contracts.",
                    "仅已获你授权的扩展对可以调用这些契约。"
                ),
                manifest
                    .services
                    .iter()
                    .map(service_description)
                    .collect::<Vec<_>>()
                    .join("\n\n")
            );
        }
        if p == Permission::ObserveEvents {
            return format!(
                "{}\n{}\n{}",
                permission_label(p),
                manifest
                    .subscriptions
                    .iter()
                    .copied()
                    .map(event_label)
                    .collect::<Vec<_>>()
                    .join(" · "),
                copy(
                    "Occurrence metadata only; no record contents",
                    "仅活动元数据，不含记录内容"
                )
            );
        }
        if p == Permission::ProposeRecords {
            return format!(
                "{}\n{}",
                permission_label(p),
                manifest
                    .draft_kinds
                    .iter()
                    .copied()
                    .map(draft_kind_label)
                    .collect::<Vec<_>>()
                    .join(" · ")
            );
        }
        let scope = match p {
            Permission::ReadRecords => manifest.inputs.records.as_ref().map(|spec| {
                (
                    spec.days,
                    spec.kinds
                        .iter()
                        .map(|kind| match kind {
                            RecordType::Transaction => {
                                copy("Transactions (all currencies)", "交易（全部币种）")
                            }
                            RecordType::Meal => copy("Meals", "餐食"),
                            RecordType::Weight => copy("Measured weights", "实测体重"),
                            RecordType::Garmin => copy("Garmin daily records", "Garmin 日记录"),
                            RecordType::Event => copy(
                                "Visible event records (including other extensions)",
                                "可见事件记录（含其他扩展）",
                            ),
                            RecordType::Draft => {
                                copy("Draft status and counts only", "草稿状态与数量")
                            }
                        })
                        .chain(spec.day_index.then_some(copy(
                            "Complete daily counts and totals, adjacent recorded dates and declared Garmin sync actions",
                            "完整每日计数和汇总、相邻有记录日期及声明的 Garmin 同步操作",
                        )))
                        .collect::<Vec<_>>(),
                )
            }),
            Permission::ReadPortfolioHistory => {
                manifest.inputs.portfolio_history_days.map(|days| {
                    (
                        days,
                        vec![copy("Dated net worth estimates", "逐日净资产估算")],
                    )
                })
            }
            Permission::ReadHealthSeries => manifest.inputs.health.as_ref().map(|spec| {
                (
                    spec.days,
                    spec.series
                        .iter()
                        .map(|kind| match kind {
                            HealthSeriesKind::Nutrition => copy("Nutrition totals", "营养汇总"),
                            HealthSeriesKind::Weight => copy("Weight", "体重"),
                            HealthSeriesKind::Body => copy("Body composition", "身体成分"),
                            HealthSeriesKind::Garmin => {
                                copy("Garmin daily summaries", "Garmin 每日摘要")
                            }
                        })
                        .collect::<Vec<_>>(),
                )
            }),
            Permission::ReadHealthRecords => manifest.inputs.health_records.as_ref().map(|spec| {
                (
                    spec.days,
                    spec.kinds
                        .iter()
                        .map(|kind| match kind {
                            HealthRecordKind::Meal => copy("Saved meal", "已保存餐食"),
                            HealthRecordKind::Body => {
                                copy("Saved body measurement", "已保存身体记录")
                            }
                            HealthRecordKind::Garmin => {
                                copy("Saved Garmin daily record", "已保存 Garmin 日记录")
                            }
                        })
                        .collect::<Vec<_>>(),
                )
            }),
            _ => None,
        };
        let label = permission_label(p);
        match scope {
            Some((days, kinds)) => format!(
                "{label}\n{days} {} · {}",
                copy("calendar days", "个自然日"),
                kinds.join(" · ")
            ),
            None => label.to_owned(),
        }
    }
    pub(crate) fn slot_label(s: Slot) -> &'static str {
        match s {
            Slot::TodayCards => copy("Today cards", "今日卡片"),
            Slot::TodaySuggestions => copy("Today suggestions", "今日建议"),
            Slot::ReviewSections => copy("Review sections", "回顾区块"),
            Slot::AccountDetails => copy("Account details", "账户详情"),
            Slot::HoldingDetails => copy("Holding details", "持仓详情"),
            Slot::RecordDetails => copy("Record details", "记录详情"),
            Slot::Settings => copy("Extension settings", "扩展设置"),
            Slot::ExtensionPage => copy("Extension page", "扩展页面"),
        }
    }
    pub(crate) fn tab_label(tab: navi_extensions::PageTab) -> &'static str {
        use navi_extensions::PageTab;
        match tab {
            PageTab::Today => copy("Today", "今天"),
            PageTab::Records => copy("Records", "记录"),
            PageTab::Assets => copy("Assets", "资产"),
            PageTab::Review => copy("Review", "回顾"),
        }
    }
    fn provider_choice(
        key: extensions::providers::ProviderKey,
        id: String,
        error: Signal<Option<String>>,
        title: impl Fn(bool) -> String + 'static,
    ) -> AnyElement {
        use extensions::providers;
        dynamic(move || {
            let chosen = providers::selected(key).as_deref() == Some(&id);
            let label = title(chosen);
            if chosen && id == key.default_id() {
                return view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .py_2()
                    .child(icon(Icon::Check, 16.0, color::positive()))
                    .child(text(label).typo(Type::Subhead).text_color(color::muted()))
                    .into_element();
            }
            let id = id.clone();
            Btn::secondary()
                .label(move || label.clone().into())
                .on_press(move || {
                    let next =
                        (providers::selected(key).as_deref() != Some(&id)).then_some(id.as_str());
                    if let Err(problem) = providers::choose(key, next) {
                        error.set(Some(problem));
                    }
                })
                .into_element()
        })
        .into_element()
    }

    fn tab_choice(
        tab: navi_extensions::PageTab,
        id: String,
        error: Signal<Option<String>>,
    ) -> AnyElement {
        let bundled = id == extensions::providers::ProviderKey::tab(tab).default_id();
        provider_choice(
            extensions::providers::ProviderKey::tab(tab),
            id,
            error,
            move |chosen| {
                if chosen {
                    if bundled {
                        copy("Current default provider", "当前默认提供者").to_owned()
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
    fn entry_choice(
        key: extensions::providers::ProviderKey,
        id: String,
        error: Signal<Option<String>>,
    ) -> AnyElement {
        use extensions::providers::ProviderKey;
        let bundled = id == key.default_id();
        provider_choice(key, id, error, move |chosen| {
            if chosen {
                return if bundled {
                    copy("Current default provider", "当前默认提供者")
                } else {
                    if key.is_core() {
                        copy("Use built-in provider", "使用内置提供者")
                    } else {
                        copy("Use default provider", "使用默认提供者")
                    }
                }
                .into();
            }
            match key {
                ProviderKey::ValuationMaintenance => {
                    copy("Use for prices and rates", "用于价格与汇率")
                }
                ProviderKey::GarminHealth => copy("Use for Garmin health", "用于 Garmin 健康"),
                _ => unreachable!("standalone feature choice"),
            }
            .to_owned()
        })
    }
    fn context_kind(kind: navi_extensions::AgentContextKind) -> &'static str {
        use navi_extensions::AgentContextKind::*;
        match kind {
            TodaySummary => copy("Today's summary", "今日汇总"),
            Spending => copy("Bounded spending summary", "限定日期支出汇总"),
            Health => copy("Bounded health series", "限定日期健康序列"),
            ReviewSummary => copy("Declared Review sections", "已声明回顾分区"),
            Portfolio => copy("Current portfolio", "当前资产组合"),
            AssetHistory => copy("Estimated net worth history", "净资产估算历史"),
            AssetHistoryBreakdown => {
                copy("Estimated net worth change breakdown", "净资产估算变动构成")
            }
        }
    }

    fn mounts(manifest: &Manifest, effective_pins: Option<usize>) -> Vec<(String, String)> {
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
    fn kind_value(value: &ValueSpec) -> String {
        match value {
            ValueSpec::Occurrence => copy("Occurrence", "发生").into(),
            ValueSpec::Quantity { unit, step } => format!("+{step} {unit}"),
            ValueSpec::Scale => copy("Scale 1–5", "程度 1–5").into(),
            ValueSpec::Duration { step_minutes } => {
                format!("+{step_minutes} {}", copy("min", "分"))
            }
        }
    }
    fn kind_rows(manifest: &Manifest) -> Vec<(String, String)> {
        manifest
            .record_kinds
            .iter()
            .map(|kind| (kind.name.clone(), kind_value(&kind.value)))
            .collect()
    }
    fn note(text_: &'static str) -> impl IntoElement {
        view()
            .flex_row()
            .gap_2()
            .items_start()
            .child(icon(Icon::Lock, 16.0, color::muted()))
            .child(
                text(text_)
                    .typo(Type::Subhead)
                    .text_color(color::body())
                    .flex_1(),
            )
    }
    fn error_line(error: Signal<Option<String>>) -> impl IntoElement {
        when(
            move || error.get().is_some(),
            move || {
                text(move || error.get().unwrap_or_default())
                    .typo(Type::Subhead)
                    .text_color(color::danger())
            },
        )
    }
    fn set_enabled(id: String, value: bool, busy: Signal<bool>, error: Signal<Option<String>>) {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        tasks::spawn_app(async move {
            if let Err(e) = extensions::set_enabled(&id, value).await {
                error.try_set(Some(e));
            }
            busy.try_set(false);
        });
    }
    fn status(ext: &Extension) -> &'static str {
        if !ext.enabled {
            copy("Disabled", "已停用")
        } else if !extensions::management_running(&ext.manifest().id) {
            copy("Waiting for dependency", "等待依赖扩展")
        } else {
            copy("Running", "运行中")
        }
    }
    fn status_tint(ext: &Extension) -> AdaptiveColor {
        if !ext.enabled {
            color::muted()
        } else if !extensions::management_running(&ext.manifest().id) {
            color::caution()
        } else {
            color::positive()
        }
    }

    fn status_label(
        title: impl Fn() -> &'static str + 'static,
        tint: impl Fn() -> AdaptiveColor + Copy + 'static,
    ) -> View {
        view()
            .flex_row()
            .items_center()
            .gap_1()
            .child(
                view()
                    .size(px(6.0))
                    .rounded_full()
                    .flex_shrink_0()
                    .bg(tint)
                    .accessibility_elements_hidden(true),
            )
            .child(text(title).typo(Type::Caption).text_color(tint))
    }
    fn is_core_extension(id: &str) -> bool {
        extensions::providers::is_core_package(id)
    }

    fn extension_icon(id: &str, category: &str) -> Icon {
        match id {
            "today-overview" => Icon::TabToday,
            "records-overview" => Icon::TabRecords,
            "asset-overview" => Icon::TabAssets,
            "review-overview" => Icon::TabReview,
            "valuation-maintenance" | "asset-history" | "recorded-net-worth" => Icon::Chart,
            "events" | "subs" => Icon::Calendar,
            "ccb" | "statement-importers" => Icon::Receipt,
            "garmin-health" => Icon::Watch,
            _ => match category {
                "finance" => Icon::Wallet,
                "health" => Icon::Heart,
                "life" => Icon::Calendar,
                "import" => Icon::Receipt,
                _ => Icon::Chip,
            },
        }
    }

    fn management(busy: Signal<bool>, error: Signal<Option<String>>) -> AnyElement {
        view()
            .gap_4()
            .child(when(
                || extensions::installed().is_empty(),
                || {
                    text(copy("No extensions installed", "未安装扩展"))
                        .typo(Type::Body)
                        .text_color(color::muted())
                        .py_2()
                },
            ))
            .child(installed_group(false, busy, error))
            .child(installed_group(true, busy, error))
            .into_element()
    }

    fn installed_group(
        core: bool,
        busy: Signal<bool>,
        error: Signal<Option<String>>,
    ) -> impl IntoElement {
        let count = move || {
            extensions::installed()
                .iter()
                .filter(|ext| is_core_extension(&ext.manifest().id) == core)
                .count()
        };
        when(
            move || count() > 0,
            move || {
                view()
                    .gap_2()
                    .child(
                        text(move || {
                            format!(
                                "{} · {}",
                                if core {
                                    copy("Built-in features", "内置功能")
                                } else {
                                    copy("Installed add-ons", "已安装扩展")
                                },
                                count()
                            )
                        })
                        .typo(Type::Subhead)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color::muted())
                        .role(AccessibilityRole::Header)
                        .px_1(),
                    )
                    .child(card().px(px(space::CARD)).child(each(
                        move || {
                            extensions::installed()
                                .into_iter()
                                .filter(|ext| is_core_extension(&ext.manifest().id) == core)
                                .collect::<Vec<_>>()
                        },
                        |ext| ext.manifest().id.clone(),
                        move |ext, index| {
                            let id = ext.get_untracked().manifest().id.clone();
                            let detail_id = id.clone();
                            let glyph = extension_icon(&id, "");
                            view()
                                .child(when(
                                    move || index.get() > 0,
                                    || {
                                        crate::ui::surface::inset_hairline(
                                            compact::GLYPH_SLOT + compact::GAP,
                                            0.0,
                                        )
                                    },
                                ))
                                .child(
                                    view()
                                        .test_id(&format!("extension-{id}"))
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .min_h(px(compact::ROW))
                                        .child(
                                            nsh_base::button()
                                                .on_press(move || {
                                                    nav::push(Route::ExtensionDetail(
                                                        detail_id.clone(),
                                                    ))
                                                })
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .min_h(px(compact::ROW))
                                                .flex_row()
                                                .items_center()
                                                .gap(px(compact::GAP))
                                                .py_3()
                                                .rounded(px(crate::ui::radius::FIELD))
                                                .active(|s| s.bg(color::sunken()))
                                                .child(compact::glyph(glyph))
                                                .child(
                                                    view()
                                                        .flex_1()
                                                        .min_w(px(0.0))
                                                        .gap(px(2.0))
                                                        .child(
                                                            text(move || {
                                                                ext.with(|e| {
                                                                    e.manifest().name.clone()
                                                                })
                                                            })
                                                            .typo(Type::Body)
                                                            .text_color(color::ink()),
                                                        )
                                                        .child(
                                                            view()
                                                                .flex_row()
                                                                .flex_wrap()
                                                                .items_center()
                                                                .gap_2()
                                                                .child(
                                                                    text(move || {
                                                                        ext.with(|e| {
                                                                            format!(
                                                                                "v{}",
                                                                                e.manifest()
                                                                                    .version
                                                                            )
                                                                        })
                                                                    })
                                                                    .typo(Type::Caption)
                                                                    .text_color(color::muted()),
                                                                )
                                                                .child(status_label(
                                                                    move || ext.with(status),
                                                                    move || ext.with(status_tint),
                                                                )),
                                                        ),
                                                )
                                                .child(icon(
                                                    Icon::ChevronRight,
                                                    14.0,
                                                    color::faint(),
                                                )),
                                        )
                                        .child(compact_switch(
                                            move || ext.with(|e| e.enabled),
                                            move |on| set_enabled(id.clone(), on, busy, error),
                                            move || {
                                                ext.with(|e| {
                                                    format!(
                                                        "{} {}",
                                                        copy("Enable", "启用"),
                                                        e.manifest().name
                                                    )
                                                    .into()
                                                })
                                            },
                                        )),
                                )
                        },
                    )))
            },
        )
    }

    #[derive(Clone, PartialEq)]
    struct FeatureDestination {
        kind: navi_extensions::EntryPointKind,
        params: std::collections::BTreeMap<String, navi_extensions::RouteParam>,
    }

    #[derive(Clone, PartialEq)]
    struct StorePlan {
        entries: Vec<store::StoreEntry>,
        next: usize,
        destination: Option<FeatureDestination>,
    }

    #[derive(Clone, Copy)]
    struct ReviewUi {
        // Store catalog state can remount the rows that initiate downloads.
        // Keep unconfirmed fetch/review work under the stable page owner so
        // row updates never cancel it, but leaving the page still does.
        owner: Owner,
        prepared: Signal<Option<Prepared>>,
        selected: Signal<Vec<Permission>>,
        selected_pairs: Signal<Vec<String>>,
        busy: Signal<bool>,
        error: Signal<Option<String>>,
        code: Signal<bool>,
        plan: Signal<Option<StorePlan>>,
        catalog_refreshed: Signal<bool>,
    }
    impl ReviewUi {
        fn new() -> Self {
            Self {
                owner: Owner::current(),
                prepared: signal(None),
                selected: signal(Vec::new()),
                selected_pairs: signal(Vec::new()),
                busy: signal(false),
                error: signal(None),
                code: signal(false),
                plan: signal(None),
                catalog_refreshed: signal(false),
            }
        }
        fn begin(self) -> bool {
            if self.busy.get_untracked() {
                return false;
            }
            self.busy.set(true);
            self.error.set(None);
            self.code.set(false);
            true
        }
        fn checked(self, result: Result<Prepared, String>) {
            match result {
                Ok(review) => {
                    self.selected_pairs.try_set(Vec::new());
                    self.selected.try_set(
                        if review.mode() == ReviewMode::Install && !review.replacing_incompatible()
                        {
                            review
                                .added_permissions()
                                .into_iter()
                                .filter(|p| extensions::default_install_grant(*p))
                                .collect()
                        } else {
                            Vec::new()
                        },
                    );
                    self.prepared.try_set(Some(review));
                }
                Err(error) => {
                    self.error.try_set(Some(error));
                }
            }
            self.busy.try_set(false);
        }
        fn pick(self, expected: Option<String>) {
            if !self.begin() {
                return;
            }
            spawn(async move {
                let request = nsh_core::picker::FilePickRequest::default()
                    .max_size(navi_extensions::MAX_PACKAGE_BYTES as u64)
                    .filter(nsh_core::file_dialog::FileFilter::new(
                        "NaviWealth extension",
                        ["nshpkg"],
                    ));
                let Some(file) = pick_files(request).await.into_iter().next() else {
                    self.busy.try_set(false);
                    return;
                };
                if file.status != nsh_core::picker::PickedStatus::Read {
                    self.checked(Err(copy(
                        "The extension package exceeds 256 KiB.",
                        "扩展安装包超过 256 KiB。",
                    )
                    .into()));
                    return;
                }
                let package = match navi_extensions::Package::parse(file.data.bytes()) {
                    Ok(package) => Ok(package),
                    Err(error) if file.data.bytes().starts_with(b"NSHP") => {
                        let request = nsh_core::picker::FilePickRequest::default()
                            .max_size(256)
                            .filter(nsh_core::file_dialog::FileFilter::new(
                                copy("Publisher verification key", "发布者验证密钥"),
                                ["pub"],
                            ));
                        match pick_files(request).await.into_iter().next() {
                            Some(root) if root.status == nsh_core::picker::PickedStatus::Read => {
                                std::str::from_utf8(root.data.bytes())
                                    .map_err(|_| "Invalid publisher verification key".into())
                                    .and_then(|root| {
                                        navi_extensions::Package::parse_with_root(
                                            file.data.bytes(),
                                            root.trim(),
                                        )
                                    })
                            }
                            _ => Err(error),
                        }
                    }
                    Err(error) => Err(error),
                };
                let result = match package {
                    Ok(package) => extensions::prepare_package(package).await,
                    Err(error) => Err(error),
                }
                .and_then(|p| {
                    if expected
                        .as_ref()
                        .is_some_and(|id| *id != p.package().manifest.id)
                    {
                        Err(copy(
                            "Choose a package for this extension",
                            "请选择此扩展的版本包",
                        )
                        .into())
                    } else {
                        Ok(p)
                    }
                });
                self.checked(result);
            });
        }
        fn bundled(self, id: String) {
            if self.begin() {
                spawn(async move {
                    self.checked(extensions::prepare_bundled(&id).await);
                });
            }
        }
        fn bundled_recovery(self, id: String) {
            if self.begin() {
                spawn(async move {
                    self.checked(extensions::prepare_bundled_recovery(&id).await);
                });
            }
        }
        fn rollback(self, id: String, version: String) {
            if self.begin() {
                spawn(async move {
                    self.checked(extensions::prepare_rollback(&id, &version).await);
                });
            }
        }
        fn refresh_store(self) {
            if !self.begin() {
                return;
            }
            self.owner.run(|| {
                spawn(async move {
                    match store::refresh().await {
                        Ok(()) => {
                            self.catalog_refreshed.try_set(true);
                        }
                        Err(error) => {
                            self.error.try_set(Some(error));
                        }
                    }
                    self.busy.try_set(false);
                })
            });
        }

        fn start_store(self, id: String, destination: Option<FeatureDestination>) {
            if !self.begin() {
                return;
            }
            self.owner.run(|| {
                spawn(async move {
                    let result = async {
                        // The installation plan is based on the latest verified catalog,
                        // not the browse-only directory embedded in the app.
                        store::refresh().await?;
                        self.catalog_refreshed.try_set(true);
                        let entries = store::install_plan(&id)?;
                        if entries.is_empty() {
                            return Err(copy(
                                "This extension is already current.",
                                "此扩展已是当前版本。",
                            )
                            .into());
                        }
                        Ok(StorePlan {
                            entries,
                            next: 0,
                            destination,
                        })
                    }
                    .await;
                    match result {
                        Ok(plan) => {
                            self.plan.try_set(Some(plan));
                        }
                        Err(error) => {
                            self.error.try_set(Some(error));
                        }
                    }
                    self.busy.try_set(false);
                })
            });
        }

        fn review_next(self) {
            let Some(entry) = self
                .plan
                .get_untracked()
                .and_then(|plan| plan.entries.get(plan.next).cloned())
            else {
                return;
            };
            if !self.begin() {
                return;
            }
            self.owner.run(|| {
                spawn(async move {
                    let result = store::prepare(&entry.id).await.and_then(|prepared| {
                        if prepared.package().manifest.id != entry.id
                            || prepared.package().manifest.version != entry.version
                        {
                            return Err(copy(
                            "The Store catalog changed. Cancel and start a new installation plan.",
                            "商店目录已更新，请取消并重新开始安装计划。",
                        )
                        .into());
                        }
                        Ok(prepared)
                    });
                    self.checked(result);
                })
            });
        }

        fn store_committed(self) {
            let Some(Some(mut plan)) = self.plan.try_get() else {
                return;
            };
            plan.next += 1;
            if plan.next < plan.entries.len() {
                self.plan.try_set(Some(plan));
                return;
            }
            self.plan.try_set(None);
            if let Some(destination) = plan.destination {
                let route = Route::ProviderUnavailable {
                    kind: destination.kind,
                    params: destination.params.clone(),
                };
                // Navigation must still belong to the initiating screen. An
                // declined permission never auto-enables a feature.
                if nav::open().last() == Some(&route) {
                    if extensions::providers::available_entry(destination.kind).is_some() {
                        nav::pop();
                        nav::open_semantic_or_recovery(destination.kind, destination.params);
                    } else {
                        self.error.try_set(Some(copy(
                            "Installed. Review the extension's permissions or enable its dependencies to open this feature.",
                            "已安装。请检查扩展权限或启用依赖扩展后打开此功能。",
                        ).into()));
                    }
                }
            }
        }

        fn cancel(self) {
            if self.plan.get_untracked().is_some_and(|plan| plan.next > 0) {
                crate::ui::toast::show_toast(
                    copy(
                        "Remaining installations cancelled. Completed installations kept.",
                        "已取消剩余安装；已完成的安装将保留。",
                    ),
                    None,
                );
            }
            self.prepared.set(None);
            self.plan.set(None);
            self.error.set(None);
        }
        fn back(self) {
            if self.busy.get_untracked() {
                return;
            }
            if self.prepared.get_untracked().is_some() {
                self.prepared.set(None);
                self.code.set(false);
                self.error.set(None);
            } else if self.plan.get_untracked().is_some() {
                self.cancel();
            } else {
                nav::pop();
            }
        }
        fn title(self) -> Option<&'static str> {
            self.prepared
                .with(|p| {
                    p.as_ref().map(|p| match p.mode() {
                        ReviewMode::Install => copy("Review extension", "审查扩展"),
                        ReviewMode::Update => copy("Review update", "审查更新"),
                        ReviewMode::Rollback => copy("Review rollback", "审查回滚"),
                    })
                })
                .or_else(|| {
                    self.plan
                        .get()
                        .map(|_| copy("Installation plan", "安装计划"))
                })
        }
    }

    #[derive(Clone, Copy, PartialEq)]
    enum ManagementTab {
        Installed,
        Store,
    }

    fn store_plan_body(plan: StorePlan) -> AnyElement {
        let count = plan.entries.len();
        let current = plan.next;
        let final_name = plan
            .entries
            .last()
            .map(|entry| entry.name.clone())
            .unwrap_or_default();
        view().gap_4()
            .child(text(final_name).typo(Type::Title).text_color(color::ink()))
            .child(text(if count > 1 {
                copy("Required packages are listed first. Review each package and choose its access separately. Going back keeps completed installations and stops the remaining ones.",
                     "依赖扩展排列在前。请逐个审查并选择权限。返回将保留已完成的安装，并停止剩余安装。")
            } else {
                copy("Review the package's code and requested access before installing.", "安装前请审查扩展代码和请求的权限。")
            }).typo(Type::Body).text_color(color::body()))
            .child(card().px(px(space::CARD)).child(view().children(plan.entries.into_iter().enumerate().map(move |(index, entry)| {
                view().children((index > 0).then(|| hairline(0.0))).child(
                    view().flex_row().items_center().gap_3().min_h(px(compact::ROW)).py_2()
                        .child(view().flex_1().gap_1().min_w(px(0.0))
                            .child(text(entry.name).typo(Type::Body).text_color(color::ink()))
                            .child(text(format!("v{}",entry.version)).typo(Type::Caption).text_color(color::muted())))
                        .child(text(if index < current {
                            copy("Complete", "已完成")
                        } else if index == current {
                            copy("Next", "待审查")
                        } else {
                            copy("Waiting", "待安装")
                        }).typo(Type::Subhead).text_color(if index < current { color::positive() } else { color::muted() }))
                )
            }))))
            .into_element()
    }

    fn store_category(category: &str) -> &'static str {
        match category {
            "finance" => copy("Finance", "财务"),
            "health" => copy("Health", "健康"),
            "life" => copy("Life", "生活"),
            "import" => copy("Statement import", "账单导入"),
            _ => copy("Other", "其他"),
        }
    }

    fn store_row(entry: store::StoreEntry, ui: ReviewUi, can_download: bool) -> AnyElement {
        let id = entry.id.clone();
        let glyph = extension_icon(&id, &entry.category);
        let installed = extensions::get(&id);
        let update = store::update_available(&id);
        let compatible = store::compatible(&entry);
        let state = if !compatible {
            Some(copy("Requires a newer app", "需要更新应用"))
        } else if update {
            Some(copy("Update available", "有更新"))
        } else if installed.is_some() {
            Some(copy("Installed", "已安装"))
        } else {
            None
        };
        let details = match state {
            Some(state) => format!("v{} · {state}", entry.version),
            None => format!("v{}", entry.version),
        };
        let state_tint = if !compatible || update {
            color::caution()
        } else if installed.is_some() {
            color::positive()
        } else {
            color::muted()
        };
        let description = if crate::i18n::catalog::is_zh() {
            entry.description_zh
        } else {
            entry.description_en
        };
        let action = if can_download && compatible && (installed.is_none() || update) {
            Some(
                Btn::tonal()
                    .size(Size::Small)
                    .label(move || {
                        if update {
                            copy("Update", "更新").into()
                        } else {
                            copy("Install", "安装").into()
                        }
                    })
                    .disabled(move || ui.busy.get())
                    .on_press({
                        let id = id.clone();
                        move || ui.start_store(id.clone(), None)
                    })
                    .min_h(px(48.0))
                    .into_element(),
            )
        } else if installed.is_some() {
            Some(
                Btn::ghost()
                    .size(Size::Small)
                    .label(|| copy("Manage", "管理").into())
                    .disabled(move || ui.busy.get())
                    .on_press({
                        let id = id.clone();
                        move || nav::push(Route::ExtensionDetail(id.clone()))
                    })
                    .min_h(px(48.0))
                    .into_element(),
            )
        } else {
            None
        };
        view()
            .test_id(&format!("store-{id}"))
            .gap_1()
            .py_3()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(compact::GAP))
                    .child(compact::glyph(glyph))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .gap(px(2.0))
                            .child(
                                text(entry.name)
                                    .typo(Type::Headline)
                                    .text_color(color::ink()),
                            )
                            .child(text(details).typo(Type::Caption).text_color(state_tint)),
                    )
                    .children(action),
            )
            .child(
                text(description)
                    .pl(px(compact::GLYPH_SLOT + compact::GAP))
                    .typo(Type::Subhead)
                    .text_color(color::muted()),
            )
            .into_element()
    }

    fn store_body(ui: ReviewUi, query: Signal<String>) -> AnyElement {
        let can_download = store::is_configured();
        view()
            .gap_3()
            .child(
                view().flex_row().items_center().gap_1()
                    .child(
                        text_input(query)
                            .test_id("extension-store-search")
                            .label(|| copy("Search extensions", "搜索扩展"))
                            .placeholder(|| copy("Search extensions", "搜索扩展"))
                            .min_w(px(0.0))
                            .flex_1(),
                    )
                    .child(when(
                        move || query.with(|q| !q.is_empty()),
                        move || IconBtn::new(Icon::Close, || copy("Clear search", "清空搜索").into())
                            .on_press(move || query.set(String::new())),
                    )),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(move || {
                            if !can_download {
                                copy(
                                    "Offline catalog · downloads unavailable",
                                    "离线目录 · 此版本不支持下载",
                                )
                            } else if ui.catalog_refreshed.get() {
                                copy("Catalog verified", "目录已验证")
                            } else {
                                copy(
                                    "Offline directory. Refresh to check for updates.",
                                    "离线目录。刷新以检查更新。",
                                )
                            }
                        })
                        .typo(Type::Subhead)
                        .text_color(color::muted())
                        .flex_1()
                        .min_w(px(0.0)),
                    )
                    .children(can_download.then(|| {
                        Btn::ghost()
                            .size(Size::Small)
                            .icon(Icon::Refresh)
                            .label(|| copy("Refresh", "刷新").into())
                            .busy(move || ui.busy.get())
                            .on_press(move || {
                                dismiss_keyboard();
                                ui.refresh_store();
                            })
                            .min_h(px(48.0))
                    })),
            )
            .child(if can_download {
                note(copy(
                    "Refresh, install and update requests fetch the public signed catalog and selected package; no personal records are sent.",
                    "刷新、安装及更新仅请求公开签名目录和所选扩展包，不发送个人记录。",
                )).into_element()
            } else {
                Btn::tonal().size(Size::Small).icon(Icon::Archive)
                    .label(|| copy("Import from file", "从文件导入").into())
                    .busy(move || ui.busy.get())
                    .on_press(move || {
                        dismiss_keyboard();
                        ui.pick(None);
                    })
                    .min_h(px(48.0))
                    .into_element()
            })
            .child(dynamic(move || {
                let search = query.get().trim().to_lowercase();
                let entries: Vec<_> = store::entries()
                    .into_iter()
                    .filter(|entry| {
                        search.is_empty()
                            || [
                                entry.id.as_str(),
                                entry.name.as_str(),
                                entry.description_en.as_str(),
                                entry.description_zh.as_str(),
                            ]
                            .iter()
                            .any(|value| value.to_lowercase().contains(&search))
                    })
                    .collect();
                if entries.is_empty() {
                    return view().py_4().items_center()
                        .child(text(copy("No matching extensions", "没有符合条件的扩展"))
                            .typo(Type::Body)
                            .text_color(color::muted()))
                        .into_element();
                }
                view()
                    .gap_4()
                    .children(
                        ["finance", "health", "life", "import"]
                            .into_iter()
                            .filter_map(move |category| {
                                let group = entries
                                    .iter()
                                    .filter(|entry| entry.category == category)
                                    .cloned()
                                    .collect::<Vec<_>>();
                                (!group.is_empty()).then(|| {
                                    view()
                                        .gap_2()
                                        .child(
                                            text(store_category(category))
                                                .typo(Type::Headline)
                                                .text_color(color::ink())
                                                .role(AccessibilityRole::Header),
                                        )
                                        .child(view().children(group.into_iter().enumerate().map(
                                            move |(index, entry)| {
                                                view()
                                                    .children((index > 0).then(|| {
                                                        crate::ui::surface::inset_hairline(compact::GLYPH_SLOT + compact::GAP, 0.0)
                                                    }))
                                                    .child(store_row(entry, ui, can_download))
                                            },
                                        )))
                                })
                            }),
                    )
                    .into_element()
            }))
            .into_element()
    }

    pub fn management_page() -> NavPage {
        let ui = ReviewUi::new();
        let tab = signal(ManagementTab::Installed);
        let query = signal(String::new());
        page(
            move || {
                ui.title()
                    .unwrap_or_else(|| copy("Extensions", "扩展"))
                    .into()
            },
            move || ui.back(),
            view()
                .gap_4()
                .child(when(
                    move || ui.prepared.get().is_none() && ui.plan.get().is_none(),
                    move || error_line(ui.error),
                ))
                .child(dynamic(move || {
                    if let Some(p) = ui.prepared.get() {
                        return install_review(p, ui, false);
                    }
                    if let Some(plan) = ui.plan.get() {
                        return store_plan_body(plan);
                    }
                    view()
                        .gap_4()
                        .child(segmented(
                            vec![
                                Segment::new(ManagementTab::Installed, || {
                                    copy("Installed", "已安装").into()
                                }),
                                Segment::new(ManagementTab::Store, || {
                                    copy("Store", "扩展商店").into()
                                }),
                            ],
                            move || tab.get(),
                            move |value| {
                                if !ui.busy.get_untracked() {
                                    ui.error.set(None);
                                    tab.set(value);
                                }
                            },
                        ))
                        .child(dynamic(move || {
                            if tab.get() == ManagementTab::Store {
                                store_body(ui, query)
                            } else {
                                installed_body(ui)
                            }
                        }))
                        .into_element()
                })),
            review_footer(ui, None),
        )
    }

    fn installed_body(ui: ReviewUi) -> AnyElement {
        view().gap_4()
                    .child(when(|| !extensions::recoverable_packages().is_empty(), move || view().gap_2()
                        .child(text(copy("Needs attention", "需要处理")).typo(Type::Headline).text_color(color::ink()))
                        .child(each(
                        extensions::recoverable_packages,
                        |(id, _)| id.clone(),
                        move |entry, _| {
                            let (id, name) = entry.get_untracked();
                            let bundled = name.is_some();
                            let offered = store::is_configured() && store::entry(&id).is_some();
                            card().p_3().gap_2()
                                .child(text(name.unwrap_or_else(|| id.clone())).typo(Type::Body).text_color(color::ink()))
                                .child(note(copy("Package missing or incompatible. Review a replacement before enabling it.", "扩展包缺失或不兼容，请审查替换版本后再启用。")))
                                .child(Btn::tonal()
                                    .label(move || if bundled {copy("Review replacement", "审查替换版本")} else {copy("Import replacement", "导入替换版本")}.into())
                                    .busy(move || ui.busy.get())
                                    .on_press({let id = id.clone(); move || if bundled {ui.bundled_recovery(id.clone())} else {ui.pick(Some(id.clone()))}}))
                                .children((!bundled && offered).then(|| Btn::secondary()
                                    .label(|| copy("Review Store replacement", "审查商店替换版本").into())
                                    .disabled(move || ui.busy.get())
                                    .on_press(move || ui.start_store(id.clone(), None))))
                        },
                    ))))
                    .child(management(ui.busy, ui.error))
                    .child(view().flex_row().gap_2()
                        .style_when(|| font_scale() > 1.2 || window().width.0 < 420.0, |s| s.flex_col().items_stretch())
                        .child(Btn::tonal().icon(Icon::Conversation).label(||copy("Create with AI","用 AI 制作").into()).disabled(move||ui.busy.get()).on_press(||crate::pages::assistant::ask(copy("Create an extension that ","制作一个扩展，用来"))).flex_grow(1.0))
                        .child(Btn::secondary().icon(Icon::Archive).label(|| copy("Import from file", "从文件导入").into()).busy(move || ui.busy.get()).on_press(move || ui.pick(None)).flex_grow(1.0)))
                    .child(note(copy("Native extensions share the application's runtime; install only code you trust. Review each package's declared access before enabling it.", "原生扩展与应用共用运行时，请只安装你信任的代码。启用前请检查扩展声明的权限。"))).into_element()
    }

    /// The shell can recover a disabled, revoked or removed provider without
    /// retaining a second implementation of its business page.
    pub fn provider_recovery(key: extensions::providers::ProviderKey) -> AnyElement {
        dynamic(move || {
            let id = key.default_id();
            let installed = extensions::get(id);
            view()
                .test_id("provider-unavailable")
                .gap_3()
                .child(
                    card()
                        .p_4()
                        .gap_3()
                        .child(
                            text(copy("Feature provider unavailable", "功能提供者不可用"))
                                .typo(Type::Headline)
                                .text_color(color::ink()),
                        )
                        .child(note(if key.is_core() {
                            copy("Enable the built-in provider or review its permissions to continue.", "请启用内置提供者或检查权限后继续。")
                        } else {
                            copy("Enable the feature provider or review its permissions to continue.", "请启用功能提供者或检查权限后继续。")
                        }))
                        .child(
                            Btn::primary()
                                .label(move || {
                                    if installed.is_some() {
                                        copy("Manage extension", "管理扩展")
                                    } else {
                                        copy("Manage extensions", "管理扩展列表")
                                    }
                                    .into()
                                })
                                .on_press(move || {
                                    if extensions::get(id).is_some() {
                                        nav::push(Route::ExtensionDetail(id.into()));
                                    } else {
                                        nav::push(Route::Extensions);
                                    }
                                }),
                        ),
                )
                .into_element()
        })
        .into_element()
    }

    pub fn provider_recovery_page(
        kind: navi_extensions::EntryPointKind,
        params: std::collections::BTreeMap<String, navi_extensions::RouteParam>,
    ) -> NavPage {
        let key = ProviderKey::for_entry(kind);
        let ui = ReviewUi::new();
        let destination = FeatureDestination { kind, params };
        page(
            move || {
                ui.title()
                    .unwrap_or_else(|| copy("Extension provider", "扩展提供者"))
                    .into()
            },
            move || ui.back(),
            view()
                .gap_3()
                .child(when(
                    move || ui.prepared.get().is_none() && ui.plan.get().is_none(),
                    move || error_line(ui.error),
                ))
                .child(dynamic(move || {
                    if let Some(p) = ui.prepared.get() {
                        return install_review(p, ui, false);
                    }
                    if let Some(plan) = ui.plan.get() {
                        return store_plan_body(plan);
                    }
                    let offer = (!key.is_core() && extensions::get(key.default_id()).is_none())
                        .then(|| store::entry(key.default_id()))
                        .flatten();
                    if let Some(entry) = offer {
                        let description = if crate::i18n::catalog::is_zh() {
                            entry.description_zh
                        } else {
                            entry.description_en
                        };
                        let id = entry.id;
                        let can_download = store::is_configured();
                        let target = destination.clone();
                        return view()
                            .test_id("provider-unavailable")
                            .gap_3()
                            .child(text(entry.name).typo(Type::Title).text_color(color::ink()))
                            .child(text(description).typo(Type::Body).text_color(color::body()))
                            .child(
                                text(copy(
                                    "Install this optional extension to open the feature.",
                                    "安装此可选扩展后即可使用该功能。",
                                ))
                                .typo(Type::Subhead)
                                .text_color(color::muted()),
                            )
                            .child(
                                Btn::primary()
                                    .label(move || {
                                        if can_download {
                                            copy("Install and open", "安装并打开")
                                        } else {
                                            copy("Import from file", "从文件导入")
                                        }
                                        .into()
                                    })
                                    .busy(move || ui.busy.get())
                                    .on_press(move || {
                                        if can_download {
                                            ui.start_store(id.clone(), Some(target.clone()));
                                        } else {
                                            ui.pick(Some(id.clone()));
                                        }
                                    }),
                            )
                            .child(
                                Btn::ghost()
                                    .label(|| copy("Manage extensions", "管理扩展列表").into())
                                    .disabled(move || ui.busy.get())
                                    .on_press(|| nav::push(Route::Extensions)),
                            )
                            .into_element();
                    }
                    let params = destination.params.clone();
                    view()
                        .gap_3()
                        .child(provider_recovery(key))
                        .child(
                            Btn::secondary()
                                .label(|| copy("Try again", "重试").into())
                                .on_press(move || {
                                    nav::pop();
                                    nav::open_semantic_or_recovery(kind, params.clone());
                                }),
                        )
                        .into_element()
                })),
            review_footer(ui, None),
        )
    }

    fn permission_choices(
        manifest: &Manifest,
        added: Vec<Permission>,
        selected: Signal<Vec<Permission>>,
    ) -> AnyElement {
        detail_kit::group(
            copy("New permissions", "新增权限"),
            view()
                .gap_2()
                .child(
                    text(copy(
                        "New or expanded access is off by default. Turn on only the scope you want to grant.",
                        "新增或扩大的访问范围默认关闭，只开启你愿意授予的范围。",
                    ))
                    .typo(Type::Subhead)
                    .text_color(color::muted())
                    .py_2(),
                )
                .children(added.into_iter().map(move |p| {
                    let description = permission_description(manifest, p);
                    view()
                        .child(hairline(0.0))
                        .child(bound_switch(
                            move || selected.with(|values| values.contains(&p)),
                            move |on| {
                                selected.update(|values| {
                                    values.retain(|old| *old != p);
                                    if on {
                                        values.push(p);
                                    }
                                })
                            },
                            move || description.clone().into(),
                        ))
                        .children((p == Permission::AssistantTools).then(assistant_tool_disclosure))
                })),
        )
        .into_element()
    }
    fn assistant_tool_disclosure() -> impl IntoElement {
        text(copy("Read-only tool/context results and granted Today facts can go to your configured model during your requested conversation. Declared conversation tasks may produce validated local receipts; they never start another model request or change records.","在你请求的对话中，只读工具与上下文结果、获准公开的今日事实可能发送给你配置的模型。已声明的对话任务可生成经验证的本地凭证，不会启动其他模型请求或修改记录。")).typo(Type::Subhead).text_color(color::muted())
    }
    fn permission_review(p: &Prepared, selected: Signal<Vec<Permission>>) -> AnyElement {
        let manifest = &p.package().manifest;
        if p.mode() == ReviewMode::Install {
            let (base, optional): (Vec<_>, Vec<_>) = p
                .added_permissions()
                .into_iter()
                .partition(|p| extensions::default_install_grant(*p));
            return view()
                .gap_4()
                .child(detail_kit::facts(
                    copy("Permissions to grant", "将授予的权限"),
                    base.into_iter()
                        .map(|p| (permission_label(p).into(), copy("Allow", "允许").into()))
                        .chain([(
                            copy("Private storage", "自有数据空间").into(),
                            copy("Always available", "始终开启").into(),
                        )])
                        .collect(),
                ))
                .children(
                    (!optional.is_empty())
                        .then(|| permission_choices(manifest, optional, selected)),
                )
                .into_element();
        }
        let retained = p.retained_permissions();
        let removed = p.removed_permissions();
        let added = p.added_permissions();
        view()
            .gap_4()
            .children((!retained.is_empty()).then(|| {
                detail_kit::facts(
                    copy("Existing permissions", "已有权限"),
                    retained
                        .into_iter()
                        .map(|(p, on)| {
                            (
                                permission_description(manifest, p),
                                if on {
                                    copy("Keep allowed", "继续允许").into()
                                } else {
                                    copy("Keep revoked", "继续撤销").into()
                                },
                            )
                        })
                        .collect(),
                )
            }))
            .children((!removed.is_empty()).then(|| {
                detail_kit::facts(
                    copy("Removed permissions", "移除权限"),
                    removed
                        .into_iter()
                        .map(|p| {
                            (
                                permission_label(p).into(),
                                copy("No access", "不再访问").into(),
                            )
                        })
                        .collect(),
                )
            }))
            .children((!added.is_empty()).then(|| permission_choices(manifest, added, selected)))
            .into_element()
    }

    fn extension_name(id: &str) -> String {
        extensions::get(id)
            .map(|ext| ext.manifest().name.clone())
            .unwrap_or_else(|| id.to_owned())
    }
    fn read_label(dep: &Dependency) -> String {
        format!(
            "{} {}",
            copy("Read from", "读取自"),
            extension_name(&dep.provider)
        )
    }
    fn pair_scope(dep: &Dependency) -> String {
        let mut labels = Vec::new();
        if !dep.facts.is_empty() {
            labels.push(format!(
                "{}: {}",
                copy("Published facts", "公开事实"),
                dep.facts.join(", ")
            ));
        }
        if let Some(days) = dep.events_days {
            labels.push(format!(
                "{}: {} · {}",
                copy("Record kinds", "记录类型"),
                dep.record_kinds.join(", "),
                if days == 1 {
                    copy("Today only", "仅今日").into()
                } else {
                    format!("{} {days} {}", copy("Last", "最近"), copy("days", "天"))
                }
            ));
        }
        labels.extend(dep.services.iter().map(service_description));
        labels.join(if dep.services.is_empty() {
            " · "
        } else {
            "\n\n"
        })
    }
    fn pair_review(p: &Prepared, selected: Signal<Vec<String>>) -> AnyElement {
        let kept = p.retained_pairs();
        let removed = p.removed_pairs();
        let added = p.added_pairs();
        view().gap_4()
            .children((!kept.is_empty()).then(||detail_kit::facts(copy("Existing shared access","已有共享授权"),kept.into_iter().map(|(dep,on)|(format!("{} · {}",read_label(&dep),pair_scope(&dep)),if on{copy("Keep allowed","继续允许").into()}else{copy("Keep revoked","继续撤销").into()})).collect())))
            .children((!removed.is_empty()).then(||detail_kit::facts(copy("Removed shared access","移除共享授权"),removed.into_iter().map(|dep|(format!("{} · {}",read_label(&dep),pair_scope(&dep)),copy("No access","不再访问").into())).collect())))
            .children((!added.is_empty()).then(||detail_kit::group(copy("New shared access","新增共享授权"),view().gap_2()
                .child(text(copy("Only explicitly selected extension pairs can share these declared data and services. Disabled by default.","仅你明确选择的扩展对可共享这些指定数据和服务，默认关闭。")).typo(Type::Subhead).text_color(color::muted()))
                .children(added.into_iter().map(move|dep|{
                    let provider=dep.provider.clone();let read=provider.clone();let write=provider.clone();let label=read_label(&dep);
                    view().gap_1().child(hairline(0.0)).child(if extensions::get(&provider).is_some(){bound_switch(move||selected.with(|values|values.contains(&read)),move|on|selected.update(|values|{values.retain(|old|old!=&write);if on{values.push(write.clone());}}),move||label.clone().into()).into_element()}else{text(format!("{label} · {}",copy("Provider not installed","未安装提供方"))).typo(Type::Body).text_color(color::muted()).into_element()}).child(text(pair_scope(&dep)).typo(Type::Subhead).text_color(color::muted())).children(service_dependency_issue(&dep).map(|reason| text(reason).typo(Type::Subhead).text_color(color::muted())))
                })))))
            .into_element()
    }
    fn pair_rows(id: &str) -> Vec<(bool, extensions::PairDecision)> {
        extensions::outgoing_pairs(id)
            .into_iter()
            .map(|pair| (false, pair))
            .chain(
                extensions::incoming_pairs(id)
                    .into_iter()
                    .map(|pair| (true, pair)),
            )
            .collect()
    }
    fn pair_section(
        rows: Vec<(bool, extensions::PairDecision)>,
        error: Signal<Option<String>>,
    ) -> Option<AnyElement> {
        if rows.is_empty() {
            return None;
        }
        Some(
            detail_kit::group(
                copy("Shared access", "共享授权"),
                view().gap_2().children(rows.into_iter().enumerate().map(
                    move |(index, (incoming, pair))| {
                        let dep = pair.dependency;
                        let reader = pair.reader;
                        let label = if incoming {
                            format!(
                                "{} {} {}",
                                copy("Allow", "允许"),
                                extension_name(&reader),
                                copy("to read", "读取")
                            )
                        } else {
                            read_label(&dep)
                        };
                        let read_reader = reader.clone();
                        let read_dep = dep.clone();
                        let write_dep = dep.clone();
                        let available = extensions::get(&dep.provider).is_some();
                        view()
                            .gap_1()
                            .children((index > 0).then(|| hairline(0.0)))
                            .child(if available {
                                bound_switch(
                                    move || {
                                        extensions::outgoing_pairs(&read_reader)
                                            .iter()
                                            .any(|pair| pair.dependency == read_dep && pair.granted)
                                    },
                                    move |on| {
                                        if let Err(problem) =
                                            extensions::set_pair_granted(&reader, &write_dep, on)
                                        {
                                            error.set(Some(problem));
                                        }
                                    },
                                    move || label.clone().into(),
                                )
                                .into_element()
                            } else {
                                text(format!(
                                    "{label} · {}",
                                    copy("Provider not installed", "未安装提供方")
                                ))
                                .typo(Type::Body)
                                .text_color(color::muted())
                                .into_element()
                            })
                            .child(
                                text(pair_scope(&dep))
                                    .typo(Type::Subhead)
                                    .text_color(color::muted()),
                            )
                            .children(service_dependency_issue(&dep).map(|reason| {
                                text(reason).typo(Type::Subhead).text_color(color::muted())
                            }))
                    },
                )),
            )
            .into_element(),
        )
    }

    fn install_review(p: Prepared, ui: ReviewUi, proposal: bool) -> AnyElement {
        let package = p.package();
        let manifest = &package.manifest;
        let manifest_json =
            serde_json::to_string_pretty(package.manifest_json()).unwrap_or_default();
        let script = package.script.clone();
        let root = package.root().to_owned();
        let subtitle = p
            .previous_version()
            .map(|old| format!("v{old} → v{}", manifest.version))
            .unwrap_or_else(|| {
                format!(
                    "v{} · {}",
                    manifest.version,
                    if proposal {
                        copy("AI-generated proposal", "AI 生成提案")
                    } else if ui.plan.get_untracked().is_some() {
                        copy("Official Store", "官方扩展商店")
                    } else {
                        copy("Imported package", "外来扩展")
                    }
                )
            });
        let permission_body = permission_review(&p, ui.selected);
        let pair_body = pair_review(&p, ui.selected_pairs);
        view().gap_4()
            .child(detail_kit::identity(extension_icon(&manifest.id, ""), manifest.name.clone(), subtitle))
            .children(ui.plan.get_untracked().map(|plan| text(format!("{} {}/{}", copy("Installation plan", "安装计划"), plan.next + 1, plan.entries.len())).typo(Type::Subhead).text_color(color::muted())))
            .child(note(copy("Native modules run in the application's runtime. Install only code you trust. The module has not been executed during this review.", "原生扩展与应用共用运行时。请只安装你信任的代码。本次检查未执行模块。")))
            .child(p.replacing_incompatible().then(|| note(copy("This replaces unreadable package code and incompatible archived revisions. Your retained extension data stays. Choose access again; previous grants are not reused.", "这会替换无法读取的扩展代码，并移除不兼容的历史版本。保留扩展数据，请重新选择权限；不会沿用以前的授权。"))))
            .child(detail_kit::facts(copy("Mounts", "挂载位置"), mounts(manifest, None)))
            .children((!manifest.record_kinds.is_empty()).then(|| detail_kit::facts(copy("Record kinds", "记录类型"), kind_rows(manifest))))
            .children(manifest.private_data.as_ref().map(|schema| {
                let mut rows = vec![(copy("Schema version", "数据结构版本").into(),schema.version.to_string())];
                rows.extend(schema.tables.iter().map(|table| (table.name.clone(),format!("{} {} · {} {}",table.fields.len(),copy("fields","字段"),table.indexes.len(),copy("indexes","索引")))));
                detail_kit::facts(copy("Private tables", "自有数据表"),rows)
            }))
            .child(permission_body)
            .child(pair_body)
            .child(detail_kit::facts(copy("Compatibility and tests", "兼容与测试"), vec![(copy("Host API", "宿主 API").into(), format!("v{}", manifest.api)), (copy("Package manifest", "扩展清单").into(), copy("Passed", "通过").into()), (copy("Verified signing root", "已验证签名根密钥").into(), root)]))
            .child(Btn::tonal().label(move || if ui.code.get() { copy("Hide manifest and code", "收起清单与代码").into() } else { copy("View manifest and code", "查看清单与代码").into() }).on_press(move || ui.code.update(|v| *v = !*v)))
            .child(when(move || ui.code.get(), move || card().p(px(space::CARD)).gap_3().child(text(manifest_json.clone()).typo(Type::Caption).text_color(color::body())).child(hairline(0.0)).child(text(script.clone()).typo(Type::Caption).text_color(color::body()))))
            .into_element()
    }

    fn install_action(
        reviewed: Prepared,
        ui: ReviewUi,
        proposal: Option<assistant::ExtensionProposalTarget>,
    ) -> impl IntoElement {
        let mode = reviewed.mode();
        Btn::primary()
            .label(move || {
                match mode {
                    ReviewMode::Install => copy("Install and enable", "安装并启用"),
                    ReviewMode::Update => copy("Apply update", "确认更新"),
                    ReviewMode::Rollback => copy("Apply rollback", "确认回滚"),
                }
                .into()
            })
            .busy(move || ui.busy.get())
            .on_press(move || {
                if ui.busy.get_untracked() {
                    return;
                }
                ui.busy.set(true);
                ui.error.set(None);
                let reviewed = reviewed.clone();
                let selected = ui.selected.get_untracked();
                let selected_pairs = ui.selected_pairs.get_untracked();
                let target = proposal.clone();
                tasks::spawn_app(async move {
                    let result = if let Some(target) = &target {
                        extensions::commit_with_pairs(
                            reviewed,
                            selected,
                            selected_pairs,
                            |tx| assistant::finish_extension_in_transaction(tx, target),
                            assistant::publish_extension_completion,
                        )
                        .await
                    } else {
                        extensions::commit_pairs(reviewed, selected, selected_pairs).await
                    };
                    match result {
                        Ok(()) => {
                            ui.prepared.try_set(None);
                            ui.busy.try_set(false);
                            if let Some(target) = target
                                && nav::open().last()
                                    == Some(&Route::ExtensionProposal {
                                        session_id: target.session_id,
                                        proposal_id: target.proposal_id,
                                    })
                            {
                                nav::pop();
                            } else {
                                ui.store_committed();
                            }
                        }
                        Err(e) => {
                            ui.error.try_set(Some(e));
                            ui.busy.try_set(false);
                        }
                    }
                });
            })
    }

    fn review_footer(
        ui: ReviewUi,
        proposal: Option<assistant::ExtensionProposalTarget>,
    ) -> impl IntoElement {
        dynamic(move || {
            if let Some(review) = ui.prepared.get() {
                return task_footer(
                    view()
                        .gap_2()
                        .child(error_line(ui.error))
                        .child(install_action(review, ui, proposal.clone())),
                )
                .into_element();
            }
            if let Some(plan) = ui.plan.get() {
                let name = plan.entries[plan.next].name.clone();
                return task_footer(
                    view().gap_2().child(error_line(ui.error)).child(
                        Btn::primary()
                            .label(move || format!("{} {name}", copy("Review", "审查")).into())
                            .busy(move || ui.busy.get())
                            .on_press(move || ui.review_next()),
                    ),
                )
                .into_element();
            }
            view().into_element()
        })
    }

    #[derive(Clone, Copy)]
    struct DetailDisclosures {
        permissions: Signal<bool>,
        package: Signal<bool>,
        data: Signal<bool>,
    }

    impl DetailDisclosures {
        fn new() -> Self {
            Self {
                permissions: signal(false),
                package: signal(false),
                data: signal(false),
            }
        }
    }

    fn detail_body(
        ext: Extension,
        ui: ReviewUi,
        export_status: Signal<Option<crate::pages::extension_export::ExportStatus>>,
        disclosures: DetailDisclosures,
    ) -> AnyElement {
        use crate::pages::settings::{row_divider, setting_details_row};
        let busy = ui.busy;
        let error = ui.error;
        let manifest = ext.manifest();
        let id = manifest.id.clone();
        let toggle_id = id.clone();
        let uninstall_id = id.clone();
        let update_id = id.clone();
        let ai_id = id.clone();
        let ai_version = manifest.version.clone();
        let bundled_id = id.clone();
        let store_id = id.clone();
        let can_download = store::is_configured();
        let manage_id = id.clone();
        let version_id = id.clone();
        let enabled = ext.enabled;
        let kinds = extensions::package_kinds(&id);
        let pinned = kinds
            .iter()
            .filter(|kind| kind.kind.pinned && !kind.archived)
            .count();
        let current_kind_rows: Vec<_> = kinds
            .into_iter()
            .map(|kind| {
                let mut value = kind_value(&kind.kind.value);
                if kind.archived {
                    value.push_str(" · ");
                    value.push_str(copy("Archived", "已归档"));
                }
                (kind.kind.name, value)
            })
            .collect();
        let permissions = manifest
            .permissions
            .iter()
            .copied()
            .map(|p| {
                let read_id = id.clone();
                let write_id = id.clone();
                let description = permission_description(manifest, p);
                let detail = description
                    .split_once('\n')
                    .map(|(_, detail)| detail.to_owned());
                view()
                    .gap_1()
                    .child(hairline(0.0))
                    .child(bound_switch(
                        move || extensions::get(&read_id).is_some_and(|e| e.granted.contains(&p)),
                        move |on| {
                            if let Err(e) = extensions::set_granted(&write_id, p, on) {
                                error.set(Some(e));
                            }
                        },
                        move || permission_label(p).into(),
                    ))
                    .children(detail.map(|detail| {
                        text(detail)
                            .typo(Type::Subhead)
                            .text_color(color::muted())
                            .pb_2()
                    }))
                    .children((p == Permission::AssistantTools).then(assistant_tool_disclosure))
            })
            .collect::<Vec<_>>();
        // Keep the active extension UI mounted while query/action activity,
        // facts and audit history update; only those small sections refresh.
        let status_extension = ext.clone();
        let open_id = id.clone();
        let can_open_page = ext.enabled && manifest.slots.contains(&Slot::ExtensionPage);
        let pair_id = id.clone();
        let pairs = computed(move || pair_rows(&pair_id));
        let facts_id = id.clone();
        let audits_id = id.clone();
        let data_id = id.clone();
        let has_kinds = !manifest.record_kinds.is_empty() || manifest.owner_defined_kinds;
        let summary_id = stored(id.clone());
        let version = stored(manifest.version.clone());
        let permission_body = view()
            .gap_3()
            .child(
                view()
                    .child(
                        view()
                            .min_h(px(48.0))
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                text(copy("Private storage", "自有数据空间"))
                                    .typo(Type::Body)
                                    .text_color(color::ink())
                                    .flex_1()
                                    .min_w(px(0.0)),
                            )
                            .child(
                                text(copy("Always on", "始终开启"))
                                    .typo(Type::Subhead)
                                    .text_color(color::muted()),
                            ),
                    )
                    .children(permissions),
            )
            .child(dynamic(move || {
                view().children(pair_section(pairs.get(), error))
            }));
        let package_body = view()
            .gap_3()
            .child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .style_when(
                        || font_scale() > 1.2 || window().width.0 < 350.0,
                        |s| s.flex_col(),
                    )
                    .child(
                        Btn::secondary()
                            .icon(Icon::Archive)
                            .label(|| copy("Update from file", "从文件更新").into())
                            .disabled(move || busy.get())
                            .on_press(move || ui.pick(Some(update_id.clone())))
                            .flex_grow(1.0),
                    )
                    .child(
                        Btn::ghost()
                            .icon(Icon::Conversation)
                            .label(|| copy("Edit with AI", "用 AI 修改").into())
                            .on_press(move || {
                                crate::pages::assistant::ask(&format!(
                                    "{} {ai_id} v{ai_version}. ",
                                    copy("Revise extension", "修改扩展")
                                ))
                            })
                            .flex_grow(1.0),
                    ),
            )
            .child(dynamic(move || {
                view().children(extensions::bundled_update(&bundled_id).map(|version| {
                    let bundled_id = bundled_id.clone();
                    view()
                        .gap_2()
                        .child(
                            text(format!(
                                "{} · v{version}",
                                copy("Built-in update available", "有内置更新")
                            ))
                            .typo(Type::Subhead)
                            .text_color(color::muted()),
                        )
                        .child(
                            Btn::tonal()
                                .label(|| copy("Review built-in update", "审查内置更新").into())
                                .busy(move || busy.get())
                                .on_press(move || ui.bundled(bundled_id.clone())),
                        )
                }))
            }))
            .child(dynamic(move || {
                let Some(entry) = store::entry(&store_id).filter(|_| can_download) else {
                    return view().into_element();
                };
                let id = store_id.clone();
                if store::update_available(&id) {
                    view()
                        .gap_2()
                        .child(
                            text(format!(
                                "{} · v{}",
                                copy("Store update available", "有商店更新"),
                                entry.version
                            ))
                            .typo(Type::Subhead)
                            .text_color(color::muted()),
                        )
                        .child(
                            Btn::tonal()
                                .label(|| copy("Review Store update", "审查商店更新").into())
                                .busy(move || ui.busy.get())
                                .on_press(move || ui.start_store(id.clone(), None)),
                        )
                        .into_element()
                } else {
                    Btn::ghost()
                        .label(|| copy("Check Store updates", "检查商店更新").into())
                        .busy(move || ui.busy.get())
                        .on_press(move || ui.refresh_store())
                        .into_element()
                }
            }))
            .child(dynamic(move || version_history(version_id.clone(), ui)))
            .child(detail_kit::facts(
                copy("Mounts", "挂载位置"),
                mounts(manifest, Some(pinned)),
            ))
            .child(detail_kit::facts(
                copy("Compatibility and tests", "兼容与测试"),
                vec![
                    (
                        copy("Host API", "宿主 API").into(),
                        format!("v{}", manifest.api),
                    ),
                    (
                        copy("Package manifest", "扩展清单").into(),
                        copy("Passed", "通过").into(),
                    ),
                ],
            ));
        let data_body =
            view()
                .gap_3()
                .child(dynamic(move || {
                    let count = extensions::record_count(&data_id);
                    let mut rows = vec![(
                        copy("Private storage", "自有数据空间").into(),
                        format!("{} B", extensions::storage_bytes(&data_id)),
                    )];
                    if count > 0 || has_kinds {
                        rows.push((copy("Event records", "事件记录").into(), count.to_string()));
                    }
                    rows.extend(extensions::private_table_counts(&data_id).into_iter().map(
                        |(name, count)| (name, format!("{} {}", count, copy("rows", "条记录"))),
                    ));
                    rows.push((
                        copy("Encrypted backup", "加密备份").into(),
                        copy("Included", "已包含").into(),
                    ));
                    detail_kit::facts(copy("Data", "数据"), rows)
                }))
                .child(crate::pages::extension_export::action(
                    id.clone(),
                    busy,
                    error,
                    export_status,
                ))
                .children((!current_kind_rows.is_empty()).then(|| {
                    detail_kit::facts(copy("Record kinds", "记录类型"), current_kind_rows)
                }))
                .child(dynamic(move || {
                    let today = clock::today();
                    let rows = extensions::facts()
                        .into_iter()
                        .chain(extensions::event_facts(today.plus_days(-6), today, true))
                        .filter(|(x, _, _)| x == &facts_id)
                        .map(|(_, _, fact)| {
                            (fact.label, copy("Review may cite", "回顾解读可引用").into())
                        })
                        .collect::<Vec<_>>();
                    view().children(
                        (!rows.is_empty()).then(|| {
                            detail_kit::facts(copy("Published facts", "公开的事实"), rows)
                        }),
                    )
                }))
                .child(dynamic(move || {
                    let audits = extensions::recent(&audits_id)
                        .into_iter()
                        .map(|(ms, event)| {
                            (
                                audit_label(&event).into(),
                                format!("{} {}", clock::day_of(ms), clock::time_label(ms)),
                            )
                        })
                        .collect::<Vec<_>>();
                    view().children(
                        (!audits.is_empty()).then(|| {
                            detail_kit::facts(copy("Recent activity", "最近调用"), audits)
                        }),
                    )
                }));
        view().gap_4()
            .child(view().gap_2()
                .child(view().flex_row().items_center().gap_3()
                    .child(compact::glyph(extension_icon(&id, "")))
                    .child(view().flex_1().min_w(px(0.0)).gap_1()
                        .child(text(format!("v{} · {}", manifest.version, if is_core_extension(&id) { copy("Core package", "基础扩展") } else { copy("Local package", "本地扩展") })).typo(Type::Subhead).text_color(color::body()))
                        .child(dynamic(move || {
                            let label = status(&status_extension);
                            let tint = status_tint(&status_extension);
                            status_label(move || label, move || tint)
                        })))
                    .child((if enabled { Btn::ghost() } else { Btn::tonal() })
                        .label(move || if enabled { copy("Disable", "停用").into() } else { copy("Enable", "启用").into() })
                        .busy(move || busy.get())
                        .on_press(move || set_enabled(toggle_id.clone(), !enabled, busy, error))))
                .child(dynamic(move || view().children((can_open_page && extensions::management_running(&open_id)).then(|| {
                    let page_id = open_id.clone();
                    Btn::primary().label(||copy("Open extension page","打开扩展页面").into()).on_press(move || if let Err(error) = nav::open_extension_root(&page_id) { crate::ui::toast::show_toast(error, None); })
                })))))
            .children(manifest.slots.contains(&Slot::Settings).then(|| use_context::<crate::native_slots::NativeSlots>().and_then(|slots| slots.settings).map(|slot| slot.element().into_element())).flatten())
            .children((manifest.page_tab.is_some() || manifest.entry_points.iter().any(|entry| extensions::providers::selectable_entry(entry.kind).is_some())).then(|| {
                detail_kit::group(copy("Default provider", "默认提供者"), view().gap_2()
                    .children(manifest.page_tab.map(|tab| tab_choice(tab, id.clone(), error)))
                    .children(manifest.entry_points.iter().filter_map(|entry| extensions::providers::selectable_entry(entry.kind)).map(|key| entry_choice(key, id.clone(), error))))
            }))
            .children(manifest.owner_defined_kinds.then(|| Btn::secondary()
                .label(|| copy("Manage event kinds", "管理事件类型").into())
                .disabled(move || busy.get() || !extensions::can_manage_kinds(&manage_id))
                .on_press({ let id = id.clone(); move || crate::ui::extension_surfaces::manage_event_kinds(id.clone()) })))
            .child(card().overflow_hidden()
                .child(setting_details_row(
                    Icon::Lock,
                    || copy("Permissions", "权限"),
                    move || summary_id.with(|id| extensions::get(id).map_or_else(String::new, |ext| {
                        let (shared, shared_granted) = pairs.with(|rows| (rows.len(), rows.iter().filter(|(_, pair)| pair.granted).count()));
                        let total = ext.manifest().permissions.len() + shared;
                        let granted = ext.manifest().permissions.iter().filter(|p| ext.granted.contains(p)).count() + shared_granted;
                        if total == 0 { copy("No requested access", "无需授权").into() } else { format!("{granted}/{total} {}", copy("granted", "已授权")) }
                    })),
                    color::muted,
                    disclosures.permissions,
                    permission_body,
                ))
                .child(row_divider())
                .child(setting_details_row(
                    Icon::Archive,
                    || copy("Package & versions", "扩展包与版本"),
                    move || summary_id.with(|id| {
                        let update = extensions::bundled_update(id).is_some() || (can_download && store::update_available(id));
                        if update { copy("Update available", "有可用更新").into() } else { version.with(|v| format!("v{v}")) }
                    }),
                    move || summary_id.with(|id| if extensions::bundled_update(id).is_some() || (can_download && store::update_available(id)) { color::caution() } else { color::muted() }),
                    disclosures.package,
                    package_body,
                ))
                .child(row_divider())
                .child(setting_details_row(
                    Icon::List,
                    || copy("Data & activity", "数据与活动"),
                    || copy("Storage, export & logs", "存储、导出与日志").into(),
                    color::muted,
                    disclosures.data,
                    data_body,
                )))
            .child(detail_kit::delete_action(|| copy("Uninstall extension", "卸载扩展").into(), move || busy.get(), move || {
                let id = uninstall_id.clone();
                let dialog = nsh_base::alert_dialog().title(copy("Uninstall extension?", "卸载扩展？"))
                    .description(copy("Its contributions will disappear. You can keep its private data and reviewed versions for a future installation.", "卸载后挂载的内容会消失；可以保留数据和已审查版本供重新安装时使用。"))
                    .cancel("cancel", copy("Cancel", "取消"))
                    .action("export", copy("Export first", "先导出"))
                    .action("keep", copy("Uninstall and keep data", "卸载并保留数据"))
                    .destructive("delete", copy("Uninstall and delete data", "卸载并删除数据")).action_sheet().show();
                spawn(async move {
                    let Ok(answer) = dialog.await else { return; };
                    let keep = match answer.action.as_deref() {
                        Some("export") => {
                            disclosures.data.try_set(true);
                            crate::pages::extension_export::choose(id, busy, error, export_status);
                            return;
                        }
                        Some("keep") => true, Some("delete") => false, _ => return
                    };
                    match extensions::uninstall(&id, keep) { Ok(()) => nav::pop(), Err(e) => { error.try_set(Some(e)); } };
                });
            })).into_element()
    }
    fn version_history(id: String, ui: ReviewUi) -> impl IntoElement {
        detail_kit::group(
            copy("Versions", "版本"),
            view().children(extensions::history(&id).into_iter().enumerate().map(
                move |(index, version)| {
                    let revision = version.version.clone();
                    let target = id.clone();
                    view().children((index > 0).then(|| hairline(0.0))).child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .min_h(px(56.0))
                            .child(
                                view()
                                    .gap_1()
                                    .flex_1()
                                    .min_w(px(96.0))
                                    .child(
                                        text(format!("v{}", version.version))
                                            .typo(Type::Headline)
                                            .text_color(color::ink()),
                                    )
                                    .children(version.archived_at_ms.map(|ms| {
                                        text(format!(
                                            "{} · {}",
                                            copy("Archived", "已归档"),
                                            clock::day_of(ms)
                                        ))
                                        .typo(Type::Caption)
                                        .text_color(color::muted())
                                    })),
                            )
                            .child(if version.archived_at_ms.is_none() {
                                text(copy("Current", "当前"))
                                    .typo(Type::Subhead)
                                    .text_color(color::positive())
                                    .into_element()
                            } else if version.retired {
                                text(copy("Requires retired host", "需要旧版宿主"))
                                    .typo(Type::Subhead)
                                    .text_color(color::muted())
                                    .into_element()
                            } else {
                                let label =
                                    format!("{} v{revision}", copy("Rollback to", "回滚到"));
                                Btn::tonal()
                                    .label(move || label.clone().into())
                                    .disabled(move || ui.busy.get())
                                    .on_press(move || ui.rollback(target.clone(), revision.clone()))
                                    .into_element()
                            }),
                    )
                },
            )),
        )
    }
    fn audit_label(event: &str) -> &'static str {
        match event {
            "contract-passed" => copy("Contract check passed", "契约检查通过"),
            "contract-failed" => copy("Contract check failed", "契约检查未通过"),
            "ran" => copy("Foreground run", "前台运行"),
            "action-ran" => copy("Owner action completed", "已完成你的操作"),
            "effect-failed" => copy("Host request failed", "宿主请求失败"),
            "effect-limit" => copy("Host request limit reached", "已达宿主请求上限"),
            "private-data-failed" => copy("Private data could not be read", "无法读取自有数据"),
            "run-failed" | "storage-failed" => copy("Run failed", "运行失败"),
            "runtime-disabled" => copy("Disabled after failures", "连续失败后停用"),
            "enabled" => copy("Enabled", "已启用"),
            "disabled" => copy("Disabled", "已停用"),
            "grant-added" => copy("Permission granted", "授予权限"),
            "grant-revoked" => copy("Permission revoked", "撤销权限"),
            "installed" => copy("Installed", "已安装"),
            "uninstalled" => copy("Uninstalled", "已卸载"),
            "event-recorded" => copy("Event recorded", "记录事件"),
            "event-removed" => copy("Event removed", "删除事件"),
            "event-restored" => copy("Event restored", "恢复事件"),
            "updated" => copy("Version updated", "版本更新"),
            "rolled-back" => copy("Version rolled back", "版本回滚"),
            "event-kind-added" => copy("Event kind added", "新增事件类型"),
            "event-kind-updated" => copy("Event kind updated", "修改事件类型"),
            "suggestion-dismissed" => copy("Suggestion dismissed", "已关闭建议"),
            "statement-parsed" => copy("Statement parsed", "已解析账单"),
            "statement-parse-failed" => copy("Statement parse failed", "账单解析失败"),
            "pair-granted" => copy("Shared access granted", "授予共享访问"),
            "pair-revoked" => copy("Shared access revoked", "撤销共享访问"),
            "control-changed" => copy("Extension setting changed", "修改扩展设置"),
            "model-review-requested" => copy("Event review requested", "请求事件解读"),
            "model-review-discarded" => copy("Event review discarded", "丢弃事件解读"),
            "model-review-failed" => copy("Event review failed", "事件解读失败"),
            "model-review-completed" => copy("Event review completed", "事件解读完成"),
            "source-task-requested" => copy("Public search sent", "已发送公开搜索"),
            "source-task-cancelled" => copy("Public search cancelled", "已取消公开搜索"),
            "source-task-discarded" => copy("Public search discarded", "已丢弃公开搜索结果"),
            "source-task-failed" => copy("Public search failed", "公开搜索失败"),
            "source-task-completed" => copy("Public search completed", "公开搜索完成"),
            "file-task-requested" => copy("File selection opened", "已打开文件选择"),
            "file-task-cancelled" => copy("File selection cancelled", "已取消文件选择"),
            "file-task-discarded" => copy("File selection discarded", "已丢弃文件选择"),
            "file-task-failed" => copy("File read failed", "文件读取失败"),
            "file-task-completed" => copy("Selected file read", "已读取所选文件"),
            "model-task-requested" => copy("AI task sent", "已发送 AI 任务"),
            "model-task-cancelled" => copy("AI task cancelled", "已取消 AI 任务"),
            "model-task-discarded" => copy("AI task result discarded", "已丢弃 AI 任务结果"),
            "model-task-failed" => copy("AI task failed", "AI 任务失败"),
            "model-task-completed" => copy("AI task completed", "AI 任务已完成"),
            "service-ran" => copy("Read-only service evaluated", "已执行只读服务"),
            "service-failed" => copy("Read-only service failed", "只读服务执行失败"),
            "foreground-ran" => copy("Foreground event checked", "已检查前台事件"),
            "foreground-failed" => copy("Foreground event failed", "前台事件处理失败"),
            "foreground-dismissed" => copy("Event suggestion dismissed", "已关闭事件建议"),
            "foreground-applied" => copy("Event suggestion applied", "已应用事件建议"),
            "import-hook-ran" => copy("Import checked", "账单检查完成"),
            "import-hook-failed" => copy("Import check failed", "账单检查失败"),
            "import-hook-updated" => copy("Import suggestion accepted", "接受账单建议"),
            "import-hook-ignored" => copy("Import suggestion ignored", "忽略账单建议"),
            "statement-enriched" => copy("Statement enrichment suggested", "生成账单补全建议"),
            "statement-enrichment-failed" => copy("Statement enrichment failed", "账单补全失败"),
            "statement-enrichment-applied" => {
                copy("Statement suggestion accepted", "接受账单补全建议")
            }
            "assistant-tool-requested" => copy("Assistant tool requested", "请求对话工具"),
            "assistant-tool-ran" => copy("Assistant tool completed", "对话工具完成"),
            "assistant-tool-failed" => copy("Assistant tool failed", "对话工具失败"),
            "assistant-tool-discarded" => copy("Assistant tool discarded", "丢弃对话工具结果"),
            _ => copy("Activity", "活动"),
        }
    }
    pub fn proposal_page(session_id: String, proposal_id: String) -> NavPage {
        let ui = ReviewUi::new();
        let target = assistant::extension_target(&session_id, &proposal_id);
        match &target {
            Ok(target) => {
                let package = target.package.clone();
                ui.begin();
                spawn(async move {
                    ui.checked(extensions::prepare_package(package).await);
                });
            }
            Err(error) => ui.error.set(Some(error.clone())),
        }
        let target = target.ok();
        let is_proposal = target.is_some();
        page(
            move || {
                ui.title()
                    .unwrap_or_else(|| copy("Review extension", "审查扩展"))
                    .into()
            },
            move || {
                if !ui.busy.get_untracked() {
                    nav::pop();
                }
            },
            view()
                .gap_3()
                .child(when(
                    move || ui.prepared.get().is_none() && ui.plan.get().is_none(),
                    move || error_line(ui.error),
                ))
                .child(dynamic(move || {
                    if let Some(review) = ui.prepared.get() {
                        install_review(review, ui, is_proposal)
                    } else if ui.busy.get() {
                        text(copy("Checking extension…", "正在检查扩展…"))
                            .typo(Type::Body)
                            .text_color(color::muted())
                            .into_element()
                    } else {
                        view().into_element()
                    }
                })),
            review_footer(ui, target),
        )
    }
    pub fn content_page(id: String, slot: Option<nsh_core::element::Slot>) -> NavPage {
        content_page_for(id, navi_extensions::Scope::Page, None, slot)
    }

    pub fn feature_page(
        id: String,
        route: String,
        params: std::collections::BTreeMap<String, navi_extensions::RouteParam>,
        index: usize,
        slot: Option<nsh_core::element::Slot>,
    ) -> NavPage {
        content_page_for(
            id,
            navi_extensions::Scope::Feature { route, params },
            Some(index),
            slot,
        )
    }

    /// A semantic detail's system editor belongs to its exact mounted feature
    /// frame. The route may retarget its account identity on a successful rename.
    fn feature_scope(
        extension: &str,
        initial: &navi_extensions::Scope,
        index: Option<usize>,
    ) -> navi_extensions::Scope {
        use navi_extensions::Scope;
        match index.and_then(|index| nav::open().get(index).cloned()) {
            Some(Route::ExtensionFeature {
                extension: current,
                route,
                params,
            }) if current == extension => Scope::Feature { route, params },
            _ => initial.clone(),
        }
    }

    #[derive(Clone, PartialEq, Eq)]
    struct ObjectHeader {
        name: String,
        edit: navi_extensions::Command,
        test_id: &'static str,
        label: &'static str,
    }

    fn object_header(owner: &str, scope: &navi_extensions::Scope) -> Option<ObjectHeader> {
        use navi_extensions::{
            AccountAction, Command, EntryPointKind, HoldingAction, Inputs, RouteParam, Scope,
        };
        let Scope::Feature { route, params } = scope else {
            return None;
        };
        let Some(RouteParam::Text(id)) = params.get("id") else {
            return None;
        };
        let ext = extensions::get(owner)?;
        if !nav::extension_feature_available(owner, route, params) {
            return None;
        }
        let (edit, name, label, test_id) =
            if ext.manifest().entry_point(EntryPointKind::HoldingDetail) == Some(route.as_str()) {
                let edit = Command::HoldingAction {
                    id: id.clone(),
                    target: HoldingAction::EditHolding {},
                };
                let name = crate::data::finance::holdings_snapshot()
                    .securities
                    .iter()
                    .find(|s| s.id == *id)?
                    .name
                    .clone();
                (
                    edit,
                    name,
                    copy("Edit holding", "编辑持仓"),
                    "extension-action-holding-edit-holding",
                )
            } else if ext.manifest().entry_point(EntryPointKind::AccountDetail)
                == Some(route.as_str())
            {
                let edit = Command::AccountAction {
                    id: id.clone(),
                    target: AccountAction::EditAccount {},
                };
                let account = navi_finance::account::Account::parse(id).ok()?;
                if account.as_str() != id
                    || !account.is_cash()
                    || !crate::data::finance::accounts_snapshot().contains(&account)
                {
                    return None;
                }
                (
                    edit,
                    account.name().to_owned(),
                    copy("Edit account", "编辑账户"),
                    "extension-action-account-edit-account",
                )
            } else {
                return None;
            };
        edit.check_context(
            ext.manifest(),
            &ext.granted,
            &Inputs {
                today: clock::today().to_string(),
                scope: scope.clone(),
                ..Default::default()
            },
        )
        .ok()?;
        Some(ObjectHeader {
            name,
            edit,
            label,
            test_id,
        })
    }

    fn content_page_for(
        id: String,
        scope: navi_extensions::Scope,
        index: Option<usize>,
        slot: Option<nsh_core::element::Slot>,
    ) -> NavPage {
        use navi_extensions::Scope;
        let content = if let Some(slot) = slot {
            slot.element().into_element()
        } else {
            note(copy("Native component unavailable", "原生组件不可用")).into_element()
        };
        let page_owner = id.clone();
        let initial = scope.clone();
        let scope = computed(move || feature_scope(&page_owner, &initial, index));
        let header_owner = id.clone();
        let header = computed(move || object_header(&header_owner, &scope.get()));
        let title_id = id.clone();
        let title = move || {
            if let Some(header) = header.get() {
                return header.name.into();
            }
            extensions::get(&title_id)
                .and_then(|ext| match &scope.get() {
                    Scope::Feature { route, params } => ext
                        .manifest()
                        .route(route, params)
                        .ok()
                        .map(|spec| spec.title.clone()),
                    _ => Some(ext.manifest().name.clone()),
                })
                .unwrap_or_else(|| copy("Extension page", "扩展页面").into())
                .into()
        };
        let status_id = id.clone();
        let trailing = index.map(|_| {
            dynamic(move || {
                use crate::ui::toolbar::{BAR_CONTROL, ToolbarIcon};
                if let Some(object) = header.get() {
                    let owner = id.clone();
                    let label = object.label;
                    let test_id = object.test_id;
                    ToolbarIcon::new(Icon::Pencil, move || label.into())
                        .on_press(move || {
                            if let Err(error) = extensions::native_pages::run_command(
                                owner.clone(),
                                scope.get(),
                                object.edit.clone(),
                            ) {
                                crate::ui::toast::show_toast(error, None);
                            }
                        })
                        .test_id(test_id)
                        .into_element()
                } else {
                    view().size(px(BAR_CONTROL)).into_element()
                }
            })
            .into_element()
        });
        page_with_action(
            title,
            nav::pop,
            view()
                .gap_3()
                .child(dynamic(move || {
                    let problem = match extensions::get(&status_id) {
                        None => Some(copy(
                            "This extension is no longer installed.",
                            "此扩展已卸载。",
                        )),
                        Some(ext) if !ext.enabled => {
                            Some(copy("This extension is disabled.", "此扩展已停用。"))
                        }
                        Some(ext)
                            if !extensions::dependencies_available(&status_id) =>
                        {
                            Some(status(&ext))
                        }
                        Some(ext) if matches!(&scope.get(), Scope::Feature { route, params } if ext.manifest().route(route, params).is_err()) => {
                            Some(copy("This feature page is no longer available.", "此功能页面已不可用。"))
                        }
                        _ => None,
                    };
                    problem
                        .map(note)
                        .map(IntoElement::into_element)
                        .unwrap_or_else(|| view().into_element())
                }))
                .child(content),
            trailing,
        )
    }
    pub fn detail_page(id: String) -> NavPage {
        let ui = ReviewUi::new();
        let export_status = signal(None);
        let disclosures = DetailDisclosures::new();
        let title_id = id.clone();
        page(
            move || {
                ui.title()
                    .map(str::to_owned)
                    .unwrap_or_else(|| {
                        extensions::get(&title_id)
                            .map(|e| e.manifest().name.clone())
                            .unwrap_or_else(|| copy("Extension", "扩展").into())
                    })
                    .into()
            },
            move || ui.back(),
            view()
                .gap_3()
                .child(when(
                    move || ui.prepared.get().is_none() && ui.plan.get().is_none(),
                    move || error_line(ui.error),
                ))
                .child(dynamic(move || {
                    if let Some(p) = ui.prepared.get() {
                        return install_review(p, ui, false);
                    }
                    if let Some(plan) = ui.plan.get() {
                        return store_plan_body(plan);
                    }
                    extensions::get(&id)
                        .map(|e| detail_body(e, ui, export_status, disclosures))
                        .unwrap_or_else(|| {
                            text(copy(
                                "This extension is no longer installed.",
                                "这个扩展已卸载。",
                            ))
                            .typo(Type::Subhead)
                            .text_color(color::muted())
                            .into_element()
                        })
                })),
            review_footer(ui, None),
        )
    }
}

pub use enabled::{
    content_page as extension_content_page, detail_page as extension_detail_page,
    feature_page as extension_feature_page, management_page as extensions_page,
    proposal_page as extension_proposal_page, provider_recovery, provider_recovery_page,
};
pub(crate) use enabled::{permission_description, permission_label, slot_label, tab_label};
