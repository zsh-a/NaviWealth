//! On-device diagnostic activity and trace inspection. No business payloads.

use nsh_base::SelectItem;
use nsh_core::{element::NavPage, prelude::*};

use crate::{
    features::settings::ui::{
        auto_capture as settings_auto_capture, auto_capture::CaptureState, kit as settings_kit,
        overview::entry_list_row,
    },
    i18n::catalog::copy,
    infrastructure::{
        clock, diagnostics,
        diagnostics::{Event, Status},
    },
    shell::{nav, nav::Route},
    ui::{
        Btn, Icon, Size, Type, Typo, color, compact, confirm,
        field::{select_input, text_input},
        icon,
        surface::{group_label, hairline},
    },
};

const MODULES: &[(&str, &str, &str)] = &[
    ("", "All modules", "全部模块"),
    ("payment", "Payment capture", "凭证采集"),
    ("payment.accessibility", "Payment screens", "支付页面"),
    ("payment.notification", "Payment notifications", "支付通知"),
    ("payment.sms", "Bank SMS", "银行短信"),
    ("payment.spool", "Receipt handoff", "凭证暂存"),
    ("payment.ingest", "Receipt queue", "凭证入队"),
    ("assistant", "Personal Agent", "个人助手"),
    ("ocr", "OCR", "OCR"),
    ("ble", "Bluetooth", "蓝牙"),
    ("keyboard", "Keyboard & layout", "键盘与布局"),
    ("market", "Market data", "行情"),
    ("extensions", "Extensions", "扩展"),
    ("backup", "Backup", "备份"),
    ("database", "Database", "数据库"),
    ("app", "App", "应用"),
];
const LEVELS: &[(&str, &str, &str)] = &[
    ("", "All levels", "所有级别"),
    ("DEBUG", "Debug", "调试"),
    ("INFO", "Info", "信息"),
    ("WARN", "Warning", "警告"),
    ("ERROR", "Error", "错误"),
];
const TIMES: &[(&str, &str, &str)] = &[
    ("", "Last 7 days", "最近 7 天"),
    ("day", "Last 24 hours", "最近 24 小时"),
    ("hour", "Last hour", "最近 1 小时"),
];
const LIMIT: u32 = 200;

fn label(choices: &[(&str, &'static str, &'static str)], key: &str) -> String {
    choices
        .iter()
        .find(|(id, _, _)| *id == key)
        .map_or_else(|| key.to_owned(), |(_, en, zh)| copy(en, zh).to_owned())
}

fn filter(
    choices: &'static [(&'static str, &'static str, &'static str)],
    selected: Signal<&'static str>,
    changed: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    select_input(move || label(choices, selected.get()))
        .searchable(choices.len() > 6)
        .items(move || {
            choices
                .iter()
                .map(|(id, en, zh)| SelectItem::new(*id, copy(en, zh)).keywords([*id, *en, *zh]))
                .collect::<Vec<_>>()
        })
        .value(move || Some(SharedString::from(selected.get())))
        .on_change(move |choice: &Option<SharedString>| {
            if let Some((id, _, _)) = choices
                .iter()
                .find(|(id, _, _)| Some(*id) == choice.as_deref())
            {
                selected.set(*id);
                changed();
            }
        })
}

fn nonempty(key: &str) -> Option<&str> {
    (!key.is_empty()).then_some(key)
}

fn supports_detail(module: &str) -> bool {
    matches!(
        module,
        "" | "payment"
            | "payment.accessibility"
            | "payment.notification"
            | "assistant"
            | "ble"
            | "keyboard"
    )
}

fn when_label(ms: i64) -> String {
    let time = clock::zoned(ms);
    format!(
        "{} {:02}:{:02}:{:02}",
        time.date(),
        time.hour(),
        time.minute(),
        time.second()
    )
}

fn event_label(event: &str) -> String {
    let names = [
        ("event.received", "Event received", "收到事件"),
        ("service.connected", "Service connected", "服务已连接"),
        ("service.disconnected", "Service disconnected", "服务已断开"),
        ("scan.scheduled", "Scan scheduled", "安排扫描"),
        ("scan.started", "Scan started", "开始扫描"),
        ("scan.finished", "Scan result", "扫描结果"),
        ("window.resolved", "Window lookup", "获取窗口"),
        ("tree.collected", "Window tree", "读取窗口节点"),
        ("parse.finished", "Parser result", "解析结果"),
        ("dedup.checked", "Deduplication", "重复检查"),
        ("spool.written", "Receipt staged", "暂存凭证"),
        ("spool.read", "Receipt read", "读取凭证"),
        ("host.delivered", "Host handoff", "主机交接"),
        ("queue.inserted", "Review queue", "待核对队列"),
        ("review.prepared", "Draft prepared", "草稿已生成"),
        ("review.opened", "Review opened", "打开凭证核对"),
        ("review.discarded", "Receipt discarded", "凭证已弃置"),
        ("review.linked", "Linked to saved payment", "已关联原交易"),
        ("ledger.committed", "Ledger commit", "账本提交"),
        (
            "records.refreshed",
            "Record state refreshed",
            "记录状态已刷新",
        ),
        ("ledger.undone", "Ledger undo", "记账撤销"),
        (
            "app.process_initialized",
            "Process initialized",
            "进程初始化",
        ),
        ("app.activity_created", "Activity created", "界面创建"),
        ("app.activity_destroyed", "Activity destroyed", "界面销毁"),
        (
            "app.engine_load_requested",
            "Engine load requested",
            "请求加载引擎",
        ),
        ("app.engine_load_failed", "NSH app load", "NSH 应用加载"),
        (
            "app.engine_uncaught",
            "Uncaught NSH exception",
            "NSH 未捕获异常",
        ),
        (
            "app.engine_stopped",
            "NSH engine stopped",
            "NSH 引擎意外停止",
        ),
        (
            "app.engine_hot_update_failed",
            "NSH hot update",
            "NSH 热更新",
        ),
        ("app.engine_asset_failed", "NSH asset load", "NSH 资源加载"),
        (
            "diagnostics.changed",
            "Diagnostic mode changed",
            "诊断模式变更",
        ),
        ("notification.filtered", "Notice filtering", "通知过滤"),
        ("reminder.posted", "Local reminder", "本地提醒"),
        ("operation.started", "Operation started", "操作开始"),
        ("operation.finished", "Operation finished", "操作结束"),
        ("keyboard.sample", "Keyboard frame sample", "键盘弹出采样"),
        ("permission.requested", "Permission request", "申请权限"),
        ("scan.first_result", "First advertisement", "首次广播"),
        ("scan.first_match", "First matching device", "首次匹配"),
        ("scan.received", "Advertisement count", "扫描广播数"),
        ("connection.gatt", "GATT connection", "GATT 连接"),
        ("connection.services", "Service discovery", "服务发现"),
        (
            "connection.subscribed",
            "Notification subscription",
            "订阅就绪",
        ),
        (
            "connection.first_notification",
            "First notification",
            "首次接收数据",
        ),
        ("connection.closed", "Connection closed", "连接结束"),
        ("host.rejected", "Host request rejected", "设备宿主拒绝请求"),
    ];
    label(&names, event)
}

fn outcome_label(outcome: &str) -> String {
    label(
        &[
            ("success", "Success", "成功"),
            ("failed", "Failed", "失败"),
            ("skipped", "Skipped", "跳过"),
            ("duplicate", "Duplicate", "重复"),
            ("started", "Started", "开始"),
            ("received", "Received", "已接收"),
            ("pending", "Pending", "等待"),
            ("cancelled", "Cancelled", "已取消"),
        ],
        outcome,
    )
}

pub(super) fn reason_label(reason: &str) -> String {
    label(
        &[
            ("assistant.tool_timeout", "Tool timed out", "工具执行超时"),
            ("assistant.dispatch", "Local tool dispatch", "本地工具调度"),
            ("assistant.catalog", "Action catalog", "操作目录"),
            ("assistant.related", "Related records", "关联记录"),
            ("assistant.skills", "Command matching", "指令匹配"),
            ("assistant.memory", "Memory search", "记忆检索"),
            ("assistant.goals", "Related goals", "关联目标"),
            ("assistant.save_session", "Save conversation", "保存对话"),
            ("assistant.start_run", "Register attempt", "登记任务"),
            ("assistant.resolve", "Save answer", "保存回答"),
            ("auto_record", "Recorded automatically", "已自动入账"),
            ("manual_record", "Recorded after review", "核对后入账"),
            (
                "unknown_method",
                "Payment account not matched",
                "付款账户未匹配",
            ),
            (
                "unknown_merchant",
                "Merchant category not confirmed",
                "商户分类未确认",
            ),
            (
                "receipt_conflict",
                "Possible duplicate or conflicting information",
                "疑似重复或信息冲突",
            ),
            (
                "ineligible_payment",
                "Check payment date and type",
                "需检查付款日期和类型",
            ),
            ("tree_limit", "Window too complex", "窗口内容过多"),
            (
                "review_stale",
                "Review changed; confirm again",
                "草稿已变化，需重新确认",
            ),
            ("review_failed", "Review preparation failed", "草稿准备失败"),
            ("review_busy", "Another review is active", "已有待确认草稿"),
            ("commit_failed", "Ledger commit failed", "账本提交失败"),
            ("discard_failed", "Discard failed", "弃置失败"),
            ("refresh_failed", "Record refresh failed", "记录刷新失败"),
            ("undo_failed", "Undo failed", "撤销失败"),
            ("ble.scan_timeout", "Scan window elapsed", "扫描时间到"),
            ("ble.bluetooth_off", "Bluetooth disabled", "蓝牙已关闭"),
            (
                "ble.permission_denied",
                "Bluetooth permission denied",
                "蓝牙权限未授予",
            ),
            (
                "ble.app_background",
                "App moved to background",
                "应用进入后台",
            ),
            ("ble.connect_timeout", "Connection timed out", "连接超时"),
            (
                "ble.service_discovery_failed",
                "Service discovery failed",
                "服务发现失败",
            ),
            ("ble.notify_failed", "Subscription failed", "订阅失败"),
            (
                "ble.unsupported_profile",
                "Unsupported profile",
                "设备协议不匹配",
            ),
            ("ble.gatt_failed", "GATT failure", "GATT 连接失败"),
            ("ble.write_timeout", "Write timed out", "写入超时"),
            ("ble.write_failed", "Write failed", "写入失败"),
            ("ble.write_queue_full", "Write queue full", "写入队列已满"),
            (
                "database.finance_load_slow",
                "Slow ledger load",
                "账本加载较慢",
            ),
            (
                "database.finance_reflect_slow",
                "Slow ledger refresh",
                "账本刷新较慢",
            ),
            (
                "database.finance_save_slow",
                "Slow ledger save",
                "账本保存较慢",
            ),
            ("keyboard.frames", "Sampled frames", "采样帧数"),
            ("keyboard.late_frames", "Late frames", "迟到帧数"),
            (
                "keyboard.worst_frame",
                "Longest frame interval",
                "最长帧间隔",
            ),
            (
                "keyboard.refresh_interval",
                "Estimated refresh interval",
                "估计刷新间隔",
            ),
            (
                "keyboard.height_changes",
                "Keyboard height changes",
                "键盘高度变化次数",
            ),
            (
                "keyboard.window_changes",
                "Window size changes",
                "窗口尺寸变化次数",
            ),
            (
                "keyboard.inset_changes",
                "Safe-area changes",
                "安全区变化次数",
            ),
            ("too_few_nodes", "Too few text nodes", "文本节点不足"),
            ("no_window", "Payment window unavailable", "未获取支付窗口"),
            (
                "no_success_marker",
                "No success marker",
                "未匹配支付成功标记",
            ),
            ("no_amount", "Amount unavailable", "未匹配金额"),
            ("no_status", "No payment status", "未匹配支付状态"),
            ("invalid_amount", "Invalid amount", "支付金额无效"),
            (
                "non_success_status",
                "Payment not completed",
                "非支付完成状态",
            ),
            ("rejected_screen", "Not an expense screen", "非消费页面"),
            (
                "group_summary",
                "Notification group summary",
                "通知分组摘要",
            ),
            ("ongoing", "Ongoing notification", "持续通知"),
            ("missing_title", "No notification title", "通知缺少标题"),
            ("missing_body", "No notification body", "通知缺少正文"),
            (
                "missing_extras",
                "No notification fields",
                "通知缺少内容字段",
            ),
            (
                "stale",
                "Notification outside live window",
                "通知已超出实时采集范围",
            ),
            (
                "permission_denied",
                "Permission not granted",
                "系统权限未授予",
            ),
            (
                "bank_signature_missing",
                "Bank signature not recognized",
                "银行签名未匹配",
            ),
            ("invalid_fields", "Invalid fields", "字段无效"),
            ("duplicate", "Already captured", "已去重"),
            ("already_spooled", "Already staged", "已暂存"),
            (
                "sensitive_screen",
                "Input or verification screen",
                "输入或验证页面",
            ),
            ("unsupported", "Unsupported format", "格式不支持"),
            ("parser_failed", "Receipt parsing failed", "凭证解析失败"),
            ("enqueue_failed", "Queue write failed", "入队失败"),
            ("storage_failed", "Storage write failed", "存储写入失败"),
            (
                "invalid_envelope",
                "Invalid handoff metadata",
                "交接元数据无效",
            ),
            ("disabled", "Capture disabled", "采集未开启"),
            (
                "unsupported_title",
                "Unsupported notice title",
                "通知标题不支持",
            ),
            (
                "unsupported_line",
                "Unsupported notice text structure",
                "通知正文结构不支持",
            ),
            (
                "blocked_pattern",
                "Disallowed notification category",
                "通知包含不支持的类别",
            ),
            (
                "no_completion",
                "No completed payment marker",
                "未匹配扣款完成状态",
            ),
            ("ambiguous_amount", "Conflicting amounts", "支付金额冲突"),
            (
                "messaging_style",
                "Conversational notification",
                "消息式通知已跳过",
            ),
            (
                "service_disconnected",
                "Service disconnected",
                "采集服务已断开",
            ),
            (
                "not_sent",
                "No reminder for this capture source",
                "该采集来源未发送本地提醒",
            ),
        ],
        reason,
    )
}

fn service_status(name: &'static str, state: fn() -> CaptureState) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .style_when(
            || font_scale() > 1.2,
            |s| s.flex_col().items_start().gap_1(),
        )
        .child(
            text(name)
                .typo(Type::Subhead)
                .text_color(color::body())
                .flex_1()
                .min_w(px(0.0)),
        )
        .child(
            text(move || state().label())
                .typo(Type::Subhead)
                .text_color(move || state().tint()),
        )
}

fn payment_services() -> impl IntoElement {
    settings_kit::section(
        || copy("Capture services", "采集服务"),
        view()
            .gap_2()
            .child(service_status(
                copy("Payment screens", "支付页面"),
                settings_auto_capture::screen_state,
            ))
            .child(service_status(
                copy("Payment notifications", "支付通知"),
                settings_auto_capture::notice_state,
            ))
            .child(service_status(
                copy("Bank SMS", "银行短信"),
                settings_auto_capture::sms_state,
            ))
            .child(
                Btn::ghost()
                    .size(Size::Small)
                    .label(|| copy("Capture settings", "凭证采集设置").into())
                    .on_press(|| nav::push(Route::AutoCaptureSettings))
                    .self_start(),
            ),
    )
}

fn event_content(event: &Event, show_details: bool) -> impl IntoElement {
    let title = event_label(&event.event);
    let module = label(MODULES, &event.module);
    let outcome = outcome_label(&event.outcome);
    let tint = match event.outcome.as_str() {
        "failed" => color::danger(),
        "skipped" => color::caution(),
        "success" => color::positive(),
        _ => color::muted(),
    };
    let mut meta = vec![event.runtime.clone()];
    if let Some(source) = &event.source {
        meta.push(source.clone());
    }
    if let Some(ms) = event.duration_ms {
        meta.push(format!("{ms} ms"));
    }
    if let Some(count) = event.count {
        meta.push(format!("{count} ×"));
    }
    view()
        .gap_1()
        .flex_1()
        .min_w(px(0.0))
        .child(
            view()
                .flex_row()
                .items_start()
                .gap_2()
                .style_when(|| font_scale() > 1.2, |s| s.flex_col().gap_1())
                .child(
                    text(title)
                        .typo(Type::Subhead)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color::ink())
                        .flex_1()
                        .min_w(px(0.0)),
                )
                .child(text(outcome).typo(Type::Caption).text_color(tint)),
        )
        .child(
            text(format!("{} · {module}", when_label(event.ts_ms)))
                .typo(Type::Caption)
                .text_color(color::muted()),
        )
        .children(event.reason.as_ref().map(|reason| {
            text(reason_label(reason))
                .typo(Type::Subhead)
                .text_color(color::body())
        }))
        .children(show_details.then(|| {
            text(meta.join(" · "))
                .typo(Type::Caption)
                .text_color(color::muted())
        }))
        .children((show_details && !event.details.is_empty()).then(|| {
            let details = event
                .details
                .iter()
                .map(|(key, value)| {
                    let value = value
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| value.to_string());
                    format!("{key}: {value}")
                })
                .collect::<Vec<_>>()
                .join(" · ");
            text(details).typo(Type::Caption).text_color(color::muted())
        }))
}

fn event_row(event: Event, linked: bool) -> AnyElement {
    if linked && let Some(trace) = event.trace_id.clone() {
        return compact::row(move || nav::push(Route::DiagnosticTrace(trace.clone())))
            .child(event_content(&event, false))
            .child(icon(Icon::ChevronRight, 15.0, color::faint()))
            .into_element();
    }
    view()
        .py_3()
        .child(event_content(&event, true))
        .into_element()
}

pub(crate) fn row() -> impl IntoElement {
    entry_list_row(
        Icon::Pulse,
        || copy("Diagnostics & logs", "诊断与日志"),
        || copy("On-device", "本地记录").into(),
        color::muted,
        || nav::push(Route::Diagnostics(None)),
    )
}

pub fn page(initial: Option<&str>) -> NavPage {
    let initial = MODULES
        .iter()
        .find(|(id, _, _)| Some(*id) == initial)
        .map(|(id, _, _)| *id)
        .unwrap_or("");
    let module = signal(initial);
    let level = signal("");
    let time_range = signal("");
    let trace_open = signal(false);
    let trace_search = signal(String::new());
    let status = signal(None::<Status>);
    let events = signal(Vec::<Event>::new());
    let busy = signal(false);
    let query_failed = signal(false);
    let generation = signal(0u64);
    let message = signal(None::<String>);
    let refresh = move || {
        crate::platform::accessibility::refresh_status();
        crate::platform::payment_notices::refresh_status();
        crate::platform::sms_capture::refresh_status();
        let request = generation.get_untracked().wrapping_add(1);
        generation.set(request);
        busy.set(true);
        let module = module.get_untracked();
        let level = level.get_untracked();
        let cutoff = match time_range.get_untracked() {
            "hour" => clock::now_ms() - 3_600_000,
            "day" => clock::now_ms() - 86_400_000,
            _ => i64::MIN,
        };
        spawn(async move {
            let result = diagnostics::status().await;
            let available = result.as_ref().is_ok_and(|s| s.available);
            let query = if available {
                diagnostics::query(nonempty(module), None, nonempty(level), LIMIT).await
            } else {
                Err(())
            };
            if generation.get_untracked() != request {
                return;
            }
            status.set(result.ok());
            query_failed.set(available && query.is_err());
            message.set(None);
            match query {
                Ok(query) => {
                    events.set(
                        query
                            .events
                            .into_iter()
                            .filter(|event| event.ts_ms >= cutoff)
                            .collect(),
                    );
                }
                Err(()) => events.set(Vec::new()),
            }
            busy.set(false);
        });
    };
    refresh();
    let action = move |enabled: bool| {
        busy.set(true);
        let target = module.get_untracked();
        spawn(async move {
            if diagnostics::detail(enabled, nonempty(target))
                .await
                .is_err()
            {
                message.set(Some(
                    copy("Could not change recording mode", "无法修改诊断模式").into(),
                ));
                busy.set(false);
            } else {
                refresh();
            }
        });
    };
    let available = move || status.get().is_some_and(|s| s.available);
    let recording = move || status.get().is_some_and(|s| s.detailed_until_ms > 0);
    settings_kit::page(|| copy("Diagnostics & logs", "诊断与日志"),
        view().gap_4()
            .child(when(move || !available() && !busy.get(), move || crate::ui::feedback::empty_state(Icon::Pulse, || copy("Diagnostics unavailable", "诊断服务暂不可用").into())
                .body(|| copy("Your records are not affected.", "不影响你的记录。").into())
                .action(Btn::secondary().icon(Icon::Refresh).label(|| copy("Retry", "重试").into()).on_press(refresh))))
            .child(when(move || available() || busy.get(), move || view().gap_2()
                .child(text(move || match status.get() {
                    Some(s) if s.available && s.detailed_until_ms > 0 => format!("{} · {}", copy("Detailed until", "详细记录截止"), when_label(s.detailed_until_ms)),
                    Some(s) if s.available => copy("Standard · always on", "标准模式 · 持续记录").into(),
                    _ => copy("Reading diagnostics…", "正在读取诊断…").into(),
                }).typo(Type::Headline).text_color(move || if recording() { color::accent_ink() } else { color::ink() }))
                .child(text(|| copy("No payment text, amounts, credentials, or conversations are recorded.", "不记录支付原文、金额、账号凭据或对话内容。"))
                    .typo(Type::Subhead).text_color(color::body()))))
            .child(when(move || message.get().is_some(), move || text(move || message.get().unwrap_or_default()).typo(Type::Subhead).text_color(color::muted())))
            .child(when(available, move || {
                settings_kit::groups()
                    .child(Btn::secondary().icon(Icon::Send).label(|| copy("Export report", "导出报告").into())
                        .disabled(move || busy.get()).on_press(move || {
                            busy.set(true);
                            spawn(async move {
                                let result = diagnostics::export().await;
                                message.set(match result { Ok(true) => Some(copy("Report shared", "诊断报告已分享").into()), Ok(false) => None, Err(()) => Some(copy("Could not export report", "导出诊断报告失败").into()) });
                                busy.set(false);
                            });
                        }))
                    .child(when(move||module.get().is_empty(),move||{
                        let mut rows=view();
                        for (i,(title,key)) in [
                            (copy("Payment not recorded","付款没有入账"),"payment"),
                            (copy("Model request failed","模型请求失败"),"assistant"),
                            (copy("Backup failed","备份失败"),"backup"),
                        ].into_iter().enumerate(){
                            rows=rows.child((i>0).then(settings_kit::row_divider)).child(compact::row(move||{
                                module.set(key);level.set("");time_range.set("");refresh();
                            }).child(text(title).typo(Type::Body).text_color(color::ink()).flex_1())
                                .child(icon(Icon::ChevronRight,15.,color::faint())));
                        }
                        settings_kit::section(||copy("Troubleshoot","排查问题"),rows)
                    }))
                    .child(settings_kit::section(|| copy("Recording", "诊断记录"),
                        view().gap_2()
                            .child(text(|| copy("Module", "模块")).typo(Type::Label).text_color(color::muted()))
                            .child(filter(MODULES, module, refresh))
                            .child(when(move||module.get()=="market",||text(copy("Price refreshes send holding symbols and currency pairs.","刷新行情时会发送持仓代码与货币对。")).typo(Type::Subhead).text_color(color::muted())))
                            .child(when(recording, move || text(move || {
                                let active_module = status.get().and_then(|s| s.detailed_module).unwrap_or_default();
                                format!("{} · {}", copy("Detailed module", "详细记录模块"), label(MODULES, &active_module))
                            }).typo(Type::Subhead).text_color(color::muted())))
                             .child(when(move || recording() || supports_detail(module.get()), move ||
                                Btn::secondary().icon(Icon::Pulse)
                                    .label(move || if recording() { copy("Stop detailed recording", "停止详细诊断").into() } else { copy("Detailed recording · 15 min", "详细诊断 · 15 分钟").into() })
                                    .disabled(move || busy.get())
                                    .on_press(move || action(!untracked(recording)))))
                            .child(text(|| copy("7 days · 10 MiB · Manual export only", "保留最多 7 天 · 10 MiB · 仅主动导出"))
                                .typo(Type::Subhead).text_color(color::muted()))))
                    .child(when(move || module.get() == "payment" || module.get().starts_with("payment."), payment_services))
                    .child(view().gap_2()
                        .child(view().flex_row().items_center().gap_2()
                            .style_when(|| font_scale() > 1.2, |s| s.flex_col().items_start())
                            .child(text(|| copy("Recent activity", "最近活动")).typo(Type::Headline).text_color(color::ink()).flex_1())
                            .child(Btn::ghost().size(Size::Small).icon(Icon::Refresh).label(|| copy("Refresh", "刷新").into()).busy(move || busy.get()).on_press(refresh)))
                        .child(view().flex_row().gap_2()
                            .style_when(|| font_scale() > 1.2 || window().width.0 < 350.0, |s| s.flex_col())
                            .child(view().flex_1().min_w(px(0.0)).child(filter(LEVELS, level, refresh)))
                            .child(view().flex_1().min_w(px(0.0)).child(filter(TIMES, time_range, refresh))))
                        .child(crate::ui::surface::reveal(trace_open,
                            view().flex_row().items_center().gap_2()
                            .style_when(|| font_scale() > 1.2 || window().width.0 < 350.0, |s| s.flex_col().items_stretch())
                            .child(text_input(trace_search).placeholder(|| copy("Trace ID", "链路标识").to_owned()).flex_1().min_w(px(0.0)))
                            .child(Btn::secondary().icon(Icon::Search).label(|| copy("Find trace", "查找").into())
                                .disabled(move || !diagnostics::valid_trace(trace_search.get().trim()))
                                .on_press(move || nav::push(Route::DiagnosticTrace(trace_search.get_untracked().trim().to_owned())))),
                            crate::ui::surface::disclosure(trace_open, || copy("Find by trace ID", "按链路标识查找").into())))
                        .child(dynamic(move || {
                            let items = events.get();
                            let total = items.len();
                            if total == 0 {
                                return view().child(text(move || if busy.get() { copy("Loading…", "正在读取…") } else if query_failed.get() { copy("Could not read diagnostic history. Refresh to retry.", "无法读取诊断历史，请刷新重试。") } else { copy("No events in this filter", "该条件下暂无记录") }).typo(Type::Subhead).text_color(color::muted())).into_element();
                            }
                            view().overflow_hidden().children(items.into_iter().enumerate().map(move |(index, item)| {
                                view().child(event_row(item, true)).children((index + 1 < total).then(|| hairline(0.0)))
                            })).into_element()
                        }))
                        .child(when(move || status.get().is_some_and(|s| s.dropped > 0 || s.suppressed > 0), move || text(move || {
                            let s = status.get().unwrap_or_default();
                            format!("{} {} · {} {}", copy("Dropped", "拥塞丢弃"), s.dropped, copy("Repeated", "重复合并"), s.suppressed)
                        }).typo(Type::Caption).text_color(color::muted()))))
                    .child(settings_kit::section(|| copy("Log management", "日志管理"),
                        view().gap_2()
                            .child(Btn::ghost().icon(Icon::Trash).label(|| copy("Clear logs", "清除日志").into())
                                .disabled(move || busy.get()).on_press(move || {
                                    spawn(async move {
                                        if !confirm::destructive(copy("Clear diagnosis history?", "清除诊断历史？"), copy("Only diagnostic logs will be removed. Your records are unchanged.", "仅删除诊断日志，业务记录不受影响。"), copy("Cancel", "取消"), copy("Clear", "清除")).await { return; }
                                        busy.set(true);
                                        if diagnostics::clear().await.is_ok() { refresh(); } else {
                                            busy.set(false);
                                            message.set(Some(copy("Could not clear logs", "清除日志失败").into()));
                                        }
                                    });
                                }))))


            })),
    )
}

pub fn trace_page(trace: String) -> NavPage {
    let activity = signal(None::<Result<Vec<Event>, ()>>);
    let query_id = trace.clone();
    spawn(async move {
        activity.set(Some(
            diagnostics::query(None, Some(&query_id), None, LIMIT)
                .await
                .map(|mut q| {
                    q.events.reverse();
                    q.events
                }),
        ));
    });
    let copy_id = trace.clone();
    settings_kit::page(
        || copy("Activity trace", "执行链路"),
        view()
            .gap_4()
            .child(
                view()
                    .gap_2()
                    .child(group_label(|| copy("Trace ID", "链路标识")))
                    .child(text(trace).typo(Type::Body).text_color(color::ink()))
                    .child(
                        Btn::secondary()
                            .size(Size::Small)
                            .label(|| copy("Copy ID", "复制标识").into())
                            .on_press(move || {
                                drop(set_clipboard_text(copy_id.clone()));
                            })
                            .self_start(),
                    ),
            )
            .child(dynamic(move || match activity.get() {
                Some(Ok(items)) if !items.is_empty() => {
                    let total = items.len();
                    view()
                        .overflow_hidden()
                        .children(items.into_iter().enumerate().map(move |(index, item)| {
                            view()
                                .child(event_row(item, false))
                                .children((index + 1 < total).then(|| hairline(0.0)))
                        }))
                        .into_element()
                }
                other => view()
                    .child(
                        text(match other {
                            None => copy("Loading…", "正在读取…"),
                            Some(Ok(_)) => copy("Trace no longer retained", "链路已过保留期限"),
                            Some(Err(())) => copy("Could not read trace", "无法读取链路"),
                        })
                        .typo(Type::Subhead)
                        .text_color(color::muted()),
                    )
                    .into_element(),
            })),
    )
}
