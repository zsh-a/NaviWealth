use super::*;

use extensions::access::Access;

pub(super) struct Capability {
    pub access: Access,
    pub label: &'static str,
    pub permissions: Vec<Permission>,
}

impl Capability {
    pub fn enabled(&self, grants: &[Permission]) -> bool {
        self.permissions.iter().all(|p| grants.contains(p))
    }

    fn single(&self) -> Option<Permission> {
        match self.permissions.as_slice() {
            [permission] if self.access != Access::Assistant => Some(*permission),
            _ => None,
        }
    }

    pub fn installation(&self, manifest: &Manifest) -> String {
        if let Some(permission) = self.single() {
            return permission_description(manifest, permission);
        }
        format!("{}\n{}", self.label, self.description(manifest))
    }

    fn description(&self, manifest: &Manifest) -> String {
        self.permissions
            .iter()
            .map(|p| permission_description(manifest, *p))
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn detail(&self, manifest: &Manifest) -> Option<String> {
        if let Some(p) = self.single() {
            let scope = permission_scope(manifest, p);
            return (!scope.is_empty()).then_some(scope);
        }
        Some(
            self.device_prompt(manifest)
                .map(|(_, text)| text)
                .unwrap_or_else(|| self.description(manifest)),
        )
    }

    fn device_prompt(&self, manifest: &Manifest) -> Option<(&'static str, String)> {
        use Permission::*;
        let contains = |a, b| self.permissions.contains(&a) && self.permissions.contains(&b);
        match self.access {
            Access::Sync if contains(RunIntegration, WriteHealthObservations) => {
                let spec = manifest.integration.as_ref()?;
                let action = if spec.foreground {
                    copy(
                        "Sync while the app is open and save health data from this service.",
                        "应用打开时自动同步，保存来自以下服务的健康数据。",
                    )
                } else {
                    copy(
                        "Fetch and save health data from this service.",
                        "获取并保存来自以下服务的健康数据。",
                    )
                };
                Some((
                    copy("Allow health sync", "允许同步健康数据"),
                    format!("{action}\n{}", spec.origins.join("\n")),
                ))
            }
            Access::Measure if contains(UseBle, WriteMeasurementDrafts) => {
                let ble = manifest.ble.as_ref()?;
                let prefixes = ble
                    .profiles
                    .iter()
                    .flat_map(|profile| profile.name_prefixes.iter().cloned())
                    .collect::<Vec<_>>()
                    .join(", ");
                Some((
                    copy("Allow Bluetooth measurements", "允许蓝牙测量"),
                    format!(
                        "{}: {prefixes}\n{}",
                        copy("Nearby devices", "附近设备"),
                        copy(
                            "Connect while the extension is open. Review each measurement before saving.",
                            "仅在扩展打开时连接，测量结果经你确认后保存。",
                        )
                    ),
                ))
            }
            _ => None,
        }
    }
}

pub(super) fn capabilities(permissions: &[Permission]) -> Vec<Capability> {
    let mut rows: Vec<Capability> = Vec::new();
    for &p in permissions {
        let access = Access::of(p);
        if rows.iter().any(|row| row.access == access) {
            continue;
        }
        let scopes = access.scopes(permissions);
        let label = match access {
            Access::Assistant => copy("Allow AI to use this extension", "允许 AI 使用此扩展"),
            _ if scopes.len() == 1 => permission_label(p),
            Access::Assets => copy("Accounts, holdings and valuations", "账户、持仓与估值"),
            Access::Health => copy("Health records", "健康记录"),
            Access::Measure => copy("Bluetooth measurements", "蓝牙测量"),
            Access::Sync => copy("Health sync", "健康同步"),
            Access::Single(_) => permission_label(p),
        };
        rows.push(Capability {
            access,
            label,
            permissions: scopes,
        });
    }
    rows
}

/// Show device access where the owner starts using it. Reading saved health
/// history remains independent of network sync.
pub(super) fn device_access(ext: &Extension, settings: bool) -> Option<AnyElement> {
    if !ext.enabled {
        return None;
    }
    let manifest = ext.manifest();
    let mut prompts = Vec::new();
    let mut request = |label: &'static str, permissions: Vec<Permission>, description: String| {
        let expected = ext.clone();
        prompts.push(
            card()
                .p_4()
                .gap_3()
                .child(
                    text(description)
                        .typo(Type::Subhead)
                        .text_color(color::body()),
                )
                .child(Btn::tonal().label(move || label.into()).on_press(move || {
                    if extensions::set_grants(&expected, &permissions, true).is_err() {
                        crate::ui::toast::show_toast(
                            copy(
                                "Could not grant access. Reopen the extension.",
                                "授权失败，请重新打开扩展。",
                            ),
                            None,
                        );
                    }
                })),
        );
    };
    if manifest.integration.is_some()
        && manifest.permissions.contains(&Permission::ReadHealthSeries)
        && !ext.granted.contains(&Permission::ReadHealthSeries)
    {
        request(
            copy("Allow health history", "允许读取健康历史"),
            vec![Permission::ReadHealthSeries],
            permission_description(manifest, Permission::ReadHealthSeries),
        );
    }
    for capability in capabilities(&manifest.permissions)
        .into_iter()
        .filter(|c| !c.enabled(&ext.granted))
    {
        if (settings || capability.access != Access::Sync)
            && let Some((label, description)) = capability.device_prompt(manifest)
        {
            request(label, capability.permissions, description);
        }
    }
    (!prompts.is_empty()).then(|| view().gap_3().pb_3().children(prompts).into_element())
}

pub(crate) fn permission_label(p: Permission) -> &'static str {
    match p {
        Permission::ReadPortfolio => copy(
            "Read current portfolio (account balances and holdings)",
            "读取当前资产（账户余额与持仓）",
        ),
        Permission::ReadCashFlow => copy("Read cash forecasts", "读取账户现金流预测"),
        Permission::PublishCashPlans => copy(
            "Include fixed payments in cash forecasts",
            "将固定收付计入现金流预测",
        ),
        Permission::ReadAccountDetails => copy("Read selected account details", "读取所选账户详情"),
        Permission::ReadHoldingDetails => copy("Read selected holding details", "读取所选持仓详情"),
        Permission::ReadValuationRecords => copy("Read exchange rates", "读取汇率记录"),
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
        Permission::ReadReview => copy("Read selected period summaries", "读取所选周期回顾汇总"),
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
            "Provide figures for Today and Review",
            "为今天和回顾提供数字",
        ),
        Permission::ReadHealth => copy("Read health summary", "读取健康摘要"),
        Permission::ReadHealthSeries => copy("Read recent health series", "读取近期健康序列"),
        Permission::RunIntegration => copy("Run external integration", "运行外部集成"),
        Permission::UseBle => copy("Use Bluetooth device profiles", "使用蓝牙设备配置"),
        Permission::WriteMeasurementDrafts => copy("Prepare measurement drafts", "准备测量草稿"),
        Permission::WriteHealthObservations => {
            copy("Save source health observations", "保存来源健康观测")
        }
        Permission::ReadHealthRecords => copy("Read selected health record", "读取当前健康记录"),
        Permission::ReadHoldings => copy("Read selected holding position", "读取当前持仓详情"),
        Permission::ImportHook => copy("Check committed statement imports", "检查已确认的账单导入"),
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
        Permission::FileTasks => copy("Read text files you pick", "读取你选择的文本文件"),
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
pub(super) fn draft_kind_label(kind: DraftKind) -> &'static str {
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
pub(super) fn event_label(kind: ForegroundEventKind) -> &'static str {
    match kind {
        ForegroundEventKind::AppForeground => copy("App enters foreground", "应用进入前台"),
        ForegroundEventKind::PageOpened => copy("Opened page category", "打开页面类别"),
        ForegroundEventKind::RecordConfirmed => {
            copy("Confirmed record kinds and count", "确认记录类别和数量")
        }
        ForegroundEventKind::ImportCommitted => copy("Confirmed import row count", "确认导入行数"),
        ForegroundEventKind::HoldingUpdated => copy("Holding change type", "持仓变更类别"),
        ForegroundEventKind::PeriodClosed => {
            copy("Closed calendar week or month", "已结束自然周或月")
        }
    }
}
pub(super) fn service_fields(fields: &[PrivateField]) -> String {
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
pub(super) fn service_description(service: &ServiceSpec) -> String {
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
pub(super) fn service_dependency_issue(dep: &Dependency) -> Option<&'static str> {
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
pub(super) fn file_task_description(task: &navi_extensions::FileTask) -> String {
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
pub(crate) fn permission_description(manifest: &Manifest, permission: Permission) -> String {
    let label = permission_label(permission);
    let scope = permission_scope(manifest, permission);
    if scope.is_empty() {
        label.to_owned()
    } else {
        format!("{label}\n{scope}")
    }
}

fn permission_scope(manifest: &Manifest, p: Permission) -> String {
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
            "{}\n{}",
            copy(
                "Connect only while this extension is in the foreground, using the reviewed profiles.",
                "仅在本扩展位于前台时使用已审核的配置连接设备。"
            ),
            profiles
        );
    }
    if p == Permission::WriteMeasurementDrafts {
        return copy(
                "Prepare device measurements for your native review. Saving requires your confirmation.",
                "准备设备测量供你在原生页面核对，保存须你确认。"
            ).to_owned();
    }
    if p == Permission::RunIntegration {
        let origins = manifest
            .integration
            .as_ref()
            .map(|s| s.origins.join(" · "))
            .unwrap_or_default();
        return format!(
            "{}\n{}",
            copy(
                "Authorize requests to the listed origins and foreground tasks if declared. The host keeps the key private.",
                "授权访问以下服务；若声明前台任务则自动运行。密钥由宿主保管。"
            ),
            origins
        );
    }
    if p == Permission::WriteHealthObservations {
        return copy(
                "Save bounded dated observations under this package's own source. Existing records from other providers are not changed.",
                "仅在本扩展来源下保存限定日期的观测，不修改其他来源的记录。"
            ).to_owned();
    }
    if p == Permission::PublishCashPlans {
        return copy("Share confirmed amounts, names, dates and funding accounts with Assets and Today on this device. Does not post to the ledger.",
            "在本机向资产与今天提供已确认的名称、金额、日期和收付账户。不会记账。").to_owned();
    }
    if p == Permission::ReadCashFlow {
        return copy("Scheduled payments, reserves, projected balances and shortfalls by account, up to 90 days ahead.",
            "各账户的计划收付、预留、预计余额及缺口，最远 90 天。").to_owned();
    }
    if p == Permission::ReadAssetHistory {
        return copy(
                "All saved dates of recalculated net worth, missing rates and attributed change details. Native refresh and record navigation require your tap.",
                "全部留存日期的重新估算净值、缺失汇率和变化归因明细。原生刷新与记录导航须你点击。"
            ).to_owned();
    }
    if p == Permission::ReadValuationSnapshots {
        return copy(
                "Immutable recorded net worth, captured account balances, holdings and exchange rates. Does not read raw journal entries or alter snapshots.",
                "已留存净值及当时账户余额、持仓和汇率。不读取原始账本交易，也不会改写快照。"
            ).to_owned();
    }
    if p == Permission::ReadValuationRecords {
        return copy(
                "Saved exchange rates, their change history and the names affected by missing rates. Native manual-rate and refresh workflows require your tap.",
                "已保存汇率及其修改记录、缺少汇率影响的资产名称。手工汇率录入和刷新须你点击。",
            ).to_owned();
    }
    if p == Permission::ReadHoldingDetails {
        return copy(
                "Selected holding only: cost, quantity, gain, dividends, listing and quote provenance, complete paged trades, daily prices, their saved versions and changes. Opens native edit, receipt and explicit price-refresh workflows on your tap.",
                "仅所选持仓：成本、数量、盈亏、股息、证券绑定及报价来源、完整分页交易，每日价格及其留存版本与修改记录。点击时才打开原生编辑、凭证或价格刷新流程。",
            ).to_owned();
    }
    if p == Permission::ReadAccountDetails {
        return copy(
                "Selected account only: opening and current balance, 30-day trend, complete paged transaction amounts, titles and note excerpts, balance-check history and correction identities. Native edit and recording require your tap.",
                "仅所选账户：期初及当前余额、30 天趋势、完整分页流水金额、名称和备注摘要、核对历史及关联凭证标识。编辑与记录须你点击。",
            ).to_owned();
    }
    if p == Permission::ReadToday {
        return copy(
                "Current-day nutrition, spending by currency, Garmin and goal; latest dated weight and weekly change; pending draft count and brief labels, setup and Review status. Opens native workflows only on your tap.",
                "今日营养、分币种支出、Garmin 和目标；最近有日期的体重及每周变化；待确认草稿数量与简短标签、设置和回顾状态。仅在你点击时打开原生流程。",
            ).to_owned();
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
            "{} {}\n{}\n{}",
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
            "{}\n{}",
            copy(
                "Every query is reviewed before sending to your configured web search connection.",
                "每次向已配置的网页搜索服务发送查询前均须审核。"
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
        return manifest
            .file_tasks
            .iter()
            .map(file_task_description)
            .collect::<Vec<_>>()
            .join("\n");
    }
    if p == Permission::AssistantTools {
        let mut declared = manifest
            .tools
            .iter()
            .map(|tool| format!("{} · {}", tool.label, tool.description))
            .collect::<Vec<_>>();
        declared.extend(manifest.agent_contexts.iter().map(|context| {
            let kind = context_kind(context.kind);
            if context.label == kind {
                context.label.clone()
            } else {
                format!("{} · {kind}", context.label)
            }
        }));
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
        return declared.join("\n");
    }
    if p == Permission::ModelTasks {
        return format!(
            "{}\n{}",
            copy(
                "Standalone tasks show their exact input and model before sending. Tasks marked for conversation can be completed within your requested assistant turn.",
                "独立任务发送前会展示输入与模型。对话任务可在当前对话中完成。"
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
            "{}\n{}",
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
            "{}\n{}",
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
        return manifest
            .draft_kinds
            .iter()
            .copied()
            .map(draft_kind_label)
            .collect::<Vec<_>>()
            .join(" · ");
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
    match scope {
        Some((days, kinds)) => format!(
            "{days} {} · {}",
            copy("calendar days", "个自然日"),
            kinds.join(" · ")
        ),
        None => String::new(),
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
