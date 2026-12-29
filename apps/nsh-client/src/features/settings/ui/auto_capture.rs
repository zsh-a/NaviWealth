//! Settings for the three independent Android payment-capture channels.

mod history;

use nsh_base::button;
use nsh_core::{element::NavPage, prelude::*};

use crate::{
    features::{
        import::statement_import::{self, automatic},
        settings::ui::{kit as settings_kit, overview::entry_list_row},
    },
    i18n::catalog::copy,
    infrastructure::{clock, diagnostics},
    platform::{accessibility, payment_notices, sms_capture},
    shell::{nav, nav::Route},
    ui::{
        Btn, Icon, Size, Type, Typo, color,
        surface::hairline,
        toggle::{bound_switch, compact_switch},
    },
};

/// The enabled preference and the operating state are different: in-app
/// consent never implies that Android granted permission or connected a service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CaptureState {
    Unavailable,
    Off,
    PermissionRequired,
    WaitingForService,
    Running,
}

impl CaptureState {
    fn from_parts(available: bool, enabled: bool, granted: bool, active: bool) -> Self {
        if !available {
            Self::Unavailable
        } else if !enabled {
            Self::Off
        } else if !granted {
            Self::PermissionRequired
        } else if !active {
            Self::WaitingForService
        } else {
            Self::Running
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Unavailable => copy("Unavailable", "不可用"),
            Self::Off => copy("Off", "未开启"),
            Self::PermissionRequired => copy("Permission required", "待系统授权"),
            Self::WaitingForService => copy("Waiting for service", "等待服务连接"),
            Self::Running => copy("Running", "运行中"),
        }
    }

    pub(crate) fn tint(self) -> AdaptiveColor {
        match self {
            Self::PermissionRequired | Self::WaitingForService => color::caution(),
            _ => color::muted(),
        }
    }

    fn needs_attention(self) -> bool {
        matches!(self, Self::PermissionRequired | Self::WaitingForService)
    }
}

pub(crate) fn screen_state() -> CaptureState {
    let state = accessibility::status();
    CaptureState::from_parts(
        state.available,
        state.enabled,
        state.service_enabled,
        state.active(),
    )
}

pub(crate) fn notice_state() -> CaptureState {
    let state = payment_notices::status();
    CaptureState::from_parts(
        state.available,
        state.enabled,
        state.permission_granted,
        state.active(),
    )
}

pub(crate) fn sms_state() -> CaptureState {
    let state = sms_capture::status();
    CaptureState::from_parts(
        state.available,
        state.enabled,
        state.permission_granted,
        state.active(),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Overview {
    available: usize,
    running: usize,
    attention: usize,
}

impl Overview {
    fn of(states: [CaptureState; 3]) -> Self {
        Self {
            available: states
                .iter()
                .filter(|&&s| s != CaptureState::Unavailable)
                .count(),
            running: states
                .iter()
                .filter(|&&s| s == CaptureState::Running)
                .count(),
            attention: states.iter().filter(|s| s.needs_attention()).count(),
        }
    }

    fn label(self, automatic: bool) -> String {
        if self.available == 0 {
            return copy("Unavailable on this device", "此设备暂不可用").into();
        }
        if self.running == 0 {
            return if self.attention > 0 {
                copy("No active channels", "暂无可用渠道")
            } else {
                copy("Off", "未开启")
            }
            .into();
        }
        let channels = if self.running == 1 {
            copy("channel", "个渠道")
        } else {
            copy("channels", "个渠道")
        };
        let mode = if automatic {
            copy("Auto-record", "自动入账")
        } else {
            copy("Review each", "逐笔核对")
        };
        format!("{} {channels} · {mode}", self.running)
    }

    fn tint(self) -> AdaptiveColor {
        if self.attention > 0 {
            color::caution()
        } else {
            color::muted()
        }
    }
}

fn overview() -> Overview {
    Overview::of([screen_state(), notice_state(), sms_state()])
}

pub(super) fn repairs() -> impl Iterator<Item = (&'static str, &'static str, fn())> {
    let rows: [(_, _, fn()); 3] = [
        (
            copy("Payment notifications", "支付通知"),
            notice_state(),
            payment_notices::open_settings,
        ),
        (
            copy("Payment screens", "支付页面"),
            screen_state(),
            accessibility::open_settings,
        ),
        (
            copy("Bank transaction SMS", "银行消费短信"),
            sms_state(),
            || sms_capture::set_enabled(true),
        ),
    ];
    rows.into_iter()
        .filter(|(_, state, _)| state.needs_attention())
        .map(|(title, state, open)| (title, state.label(), open))
}

fn summary() -> String {
    overview().label(automatic::enabled())
}

pub(crate) fn auto_capture_row() -> impl IntoElement {
    entry_list_row(
        Icon::Receipt,
        || copy("Auto-capture receipts", "自动记账"),
        summary,
        || overview().tint(),
        || nav::push(Route::AutoCaptureSettings),
    )
}

fn note(line: impl Fn() -> &'static str + 'static) -> impl IntoElement {
    text(line).typo(Type::Subhead).text_color(color::muted())
}

/// A single surface groups the three capture methods. The switch controls
/// only the user's opt-in; the adjacent status reflects the Android state.
fn channel(
    title: impl Fn() -> &'static str + Copy + 'static,
    state: fn() -> CaptureState,
    enabled: impl Fn() -> bool + Copy + 'static,
    set_enabled: impl Fn(bool) + Copy + 'static,
    switch_label: impl Fn() -> SharedString + Copy + 'static,
    description: impl Fn() -> &'static str + Copy + 'static,
    recovery: impl FnOnce(Signal<bool>) -> View,
) -> impl IntoElement {
    let expanded = signal(untracked(state).needs_attention());

    view()
        .py_3()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    button()
                        .on_press(move || expanded.update(|v| *v = !*v))
                        .expanded(move || Some(expanded.get()))
                        .flex_1()
                        .min_w(px(0.0))
                        .items_start()
                        .gap_1()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(text(title).typo(Type::Callout).text_color(color::ink()))
                                .child(crate::ui::surface::disclosure_chevron(expanded)),
                        )
                        .child(when(
                            move || state() != CaptureState::Off,
                            move || {
                                text(move || state().label())
                                    .typo(Type::Subhead)
                                    .text_color(move || state().tint())
                            },
                        )),
                )
                .child(when(
                    move || state() != CaptureState::Unavailable,
                    move || {
                        compact_switch(
                            enabled,
                            move |on| {
                                expanded.set(on);
                                set_enabled(on)
                            },
                            switch_label,
                        )
                    },
                )),
        )
        .child(when(move || expanded.get(), move || note(description)))
        .child(recovery(expanded))
}

fn change_automatic(on: bool) {
    let apply = |on| {
        if automatic::set_enabled(on).is_err() {
            crate::ui::toast::show_toast(
                copy("Could not save this setting.", "未能保存设置，请重试。"),
                None,
            );
        }
    };
    if !on {
        apply(false);
        return;
    }
    let answer = nsh_base::alert_dialog()
        .title(copy("Auto-record known payments?", "开启自动入账？"))
        .description(copy(
            "New payments from capture channels will skip review only when both the account and merchant category match your saved choices. Possible duplicates, conflicts and manual shares stay in review. You can undo the latest batch or turn this off here.",
            "仅对采集渠道新收到的付款生效。付款账户和商户分类都匹配你确认过的规则时，直接入账。疑似重复、有冲突或手动分享的凭证仍需核对。可在此撤销最近一次自动入账或随时关闭。",
        ))
        .cancel("cancel", crate::i18n::s().cancel)
        .action("enable", copy("Enable", "开启"))
        .show();
    spawn(async move {
        if answer
            .await
            .is_ok_and(|result| result.action.as_deref() == Some("enable"))
        {
            apply(true);
        }
    });
}

fn automatic_recording() -> impl IntoElement {
    view().gap_1()
        .child(bound_switch(automatic::enabled, change_automatic, || copy("Auto-record known payments", "自动入账").into()))
        .child(note(|| if automatic::enabled() && overview().running == 0 {
            copy("No channel is running. Enable a channel or check its permissions.", "暂无运行中的渠道。请开启采集渠道或检查系统授权。")
        } else if automatic::enabled() {
            copy("Only confirmed accounts and merchant categories qualify. Conflicts and possible duplicates need review.", "仅自动记录账户和商户分类都已确认的付款。疑似重复或有冲突的凭证留待核对。")
        } else {
            copy("Review each payment, or turn on automatic recording for known accounts and merchants.", "当前逐笔核对。开启后，账户和商户分类都匹配的付款可自动入账。")
        }))
        .child(dynamic(|| automatic::last().map(|receipt| {
            let count = receipt.entries().len();
            Btn::ghost().size(Size::Small)
                .label(move || format!("{} · {count}{}", copy("Undo last auto-record", "撤销上次自动入账"), copy("", " 笔")).into())
                .on_press(move || crate::features::import::ui::undo_capture(&receipt))
                .self_start()
        })))
}

use navi_finance::import::receipts::proof::Activity;

#[derive(Default, Clone, PartialEq)]
struct Quality {
    manual: usize,
    corrected: usize,
    last: Option<i64>,
}

fn quality(events: &[diagnostics::Event]) -> Quality {
    use std::collections::HashSet;
    let mut seen = HashSet::new();
    let mut result = Quality::default();
    // Newest first. Only count a receipt if the sample also contains its
    // successful enqueue. Undo and re-queue supersede earlier outcomes.
    for (i, e) in events.iter().enumerate() {
        let Some(trace) = e.trace_id.as_ref() else {
            continue;
        };
        if e.outcome != "success" {
            continue;
        }
        if e.event == "ledger.committed" {
            result.last.get_or_insert(e.ts_ms);
        }
        if e.event != "queue.inserted" || !seen.insert(trace) {
            continue;
        }
        let mut earlier = events[..i]
            .iter()
            .rev()
            .filter(|v| v.trace_id.as_ref() == Some(trace) && v.outcome == "success");
        let (mut committed, mut edited) = (None, false);
        for v in &mut earlier {
            match v.event.as_str() {
                "ledger.committed" => committed = v.reason.as_deref(),
                "review.corrected" => edited = true,
                "ledger.undone" | "review.discarded" | "review.linked" => {
                    committed = None;
                    edited = false;
                }
                _ => {}
            }
        }
        if committed == Some("manual_record") {
            result.manual += 1;
            result.corrected += usize::from(edited);
        }
    }
    result
}

fn quality_summary(q: Quality, stats: Option<((usize, usize), Activity)>) -> impl IntoElement {
    let mut lines = Vec::new();
    if let Some((_, activity)) = &stats {
        lines.push(format!(
            "{} · {} {} · {} {}",
            copy("Last 30 days", "近 30 天"),
            copy("Auto-posted", "自动入账"),
            activity.auto,
            copy("Reviewed & posted", "人工入账"),
            activity.reviewed
        ));
        let total = activity.auto + activity.reviewed;
        let duplicates = format!(
            "{} {}",
            copy("Duplicate receipts", "重复凭证"),
            activity.duplicates
        );
        lines.push(if total > 0 {
            let rate = (activity.auto * 100 + total / 2) / total;
            format!(
                "{} {rate}% · {duplicates}",
                copy("Auto-posted share", "自动入账占比")
            )
        } else {
            duplicates
        });
    }
    if q.manual > 0 {
        lines.push(format!(
            "{} {}/{}",
            copy("Edited in recent review sample", "近期人工入账样本中有修改"),
            q.corrected,
            q.manual
        ));
    }
    if let Some(ts) = q.last {
        let t = clock::zoned(ts);
        lines.push(format!(
            "{} {} {:02}:{:02}",
            copy("Last posting", "最近入账"),
            t.date(),
            t.hour(),
            t.minute()
        ));
    }
    if let Some(((m, p), _)) = stats
        && m + p > 0
    {
        lines.push(format!(
            "{} · {} {m} · {} {p}",
            copy("Missing exact rules", "待核对中缺少规则"),
            copy("Methods", "付款方式"),
            copy("Merchants", "商户")
        ));
    }
    view().gap_1().children(
        lines
            .into_iter()
            .map(|line| text(line).typo(Type::Subhead).text_color(color::body())),
    )
}

fn recent_receipts() -> impl IntoElement {
    let expanded = signal(false);
    let stats = signal(None);
    let recent = signal(None::<Result<Vec<diagnostics::Event>, ()>>);
    let generation = std::rc::Rc::new(std::cell::Cell::new(0u64));
    effect(move || {
        if !matches!(nav::open().last(), Some(Route::AutoCaptureSettings)) {
            return;
        }
        diagnostics::receipt_activity();
        let request = generation.get() + 1;
        generation.set(request);
        let generation = generation.clone();
        spawn(async move {
            let result = diagnostics::query(Some("payment.ingest"), None, None, 200).await;
            let missing = crate::infrastructure::database::read(|c| {
                let reports = navi_finance::import::receipts::pending_reports(c)
                    .map_err(|e| e.to_string())?;
                let rules = navi_finance::repository::rules(c).map_err(|e| e.to_string())?;
                let activity = navi_finance::import::receipts::proof::activity(c)
                    .map_err(|e| e.to_string())?;
                Ok((
                    navi_finance::import::audit::missing_rules(&reports, &rules),
                    activity,
                ))
            })
            .await
            .ok();
            let sample = result
                .as_ref()
                .map(|r| quality(&r.events))
                .unwrap_or_default();
            let result = result.map(|query| recent_events(query.events));
            if generation.get() == request {
                stats.try_set(Some((sample, missing)));
                recent.try_set(Some(result));
            }
        });
    });
    view()
        .gap_2()
        .child(dynamic(move || match recent.get() {
            None => None,
            Some(Ok(v)) if v.is_empty() => {
                if overview().running == 0 || statement_import::receipt_count() != 0 {
                    return None;
                }
                let hint = note(|| {
                    copy(
                        "No recent receipts. Check the capture channel if a payment is missing.",
                        "近期未收到支付凭证。若已付款，请检查对应的采集渠道。",
                    )
                });
                Some(hint.into_element())
            }
            Some(Err(())) => Some(
                note(|| copy("Could not read recent results.", "暂时无法读取最近结果。"))
                    .into_element(),
            ),
            Some(Ok(events)) => Some(
                settings_kit::section(
                    || copy("Recent receipt results", "最近凭证处理"),
                    view().children(events.into_iter().enumerate().map(|(i, event)| {
                        view()
                            .child((i > 0).then(|| hairline(0.)))
                            .child(activity_row(event))
                    })),
                )
                .into_element(),
            ),
        }))
        .child(dynamic(move || {
            let (q, missing) = stats.get()?;
            if missing.is_none() && q.last.is_none() {
                return None;
            }
            Some(
                crate::ui::surface::group().child(settings_kit::setting_details_row(
                    Icon::Chart,
                    || copy("Recording statistics", "入账统计"),
                    || copy("Last 30 days", "近 30 天").into(),
                    color::muted,
                    expanded,
                    quality_summary(q, missing),
                )),
            )
        }))
}

// The newest outcome wins; earlier events supply the channel, not the result.
fn recent_events(events: Vec<diagnostics::Event>) -> Vec<diagnostics::Event> {
    let mut recent = Vec::<diagnostics::Event>::new();
    for event in events {
        if let Some(previous) = recent
            .iter_mut()
            .find(|e| event.trace_id.is_some() && e.trace_id == event.trace_id)
        {
            if previous.source.is_none() {
                previous.source = event.source;
            }
            continue;
        }
        if recent.len() < 5
            && matches!(
                (event.event.as_str(), event.outcome.as_str()),
                (
                    "ledger.committed" | "ledger.undone" | "review.discarded" | "review.linked",
                    "success"
                ) | ("review.prepared", "pending")
                    | ("queue.inserted", _)
                    | ("parse.finished" | "ledger.committed", "failed")
            )
        {
            recent.push(event);
        }
    }
    recent
}

fn activity_row(event: diagnostics::Event) -> impl IntoElement {
    let time = clock::zoned(event.ts_ms);
    let source = event
        .source
        .as_deref()
        .map(crate::i18n::statement_import::provider_name)
        .unwrap_or_else(|| copy("Receipt", "支付凭证").into());
    let (label, was_pending) = match (event.event.as_str(), event.outcome.as_str()) {
        ("ledger.committed", "success") => (
            match event.reason.as_deref() {
                Some("auto_record") => copy("Recorded automatically", "已自动入账"),
                Some("manual_record") => copy("Recorded after review", "核对后入账"),
                _ => copy("Recorded", "已入账"),
            },
            false,
        ),
        ("ledger.undone", _) => (copy("Undone", "已撤销"), true),
        ("review.linked", _) => (copy("Linked to saved payment", "已关联原交易"), false),
        ("review.discarded", _) => (copy("Dismissed", "已移出"), false),
        (_, "duplicate") => (copy("Duplicate ignored", "已去重"), false),
        ("parse.finished", _) => (copy("Not recognized", "未识别"), false),
        (_, "failed") => (copy("Failed", "处理失败"), false),
        _ => (copy("Review", "待核对"), true),
    };
    use statement_import::ReceiptTarget;
    let target = event
        .trace_id
        .as_deref()
        .and_then(statement_import::receipt_target);
    let label = match target {
        Some(ReceiptTarget::Pending) if !was_pending => copy("Review", "待核对"),
        Some(ReceiptTarget::Recorded(_))
            if !matches!(event.event.as_str(), "ledger.committed" | "review.linked")
                || event.outcome != "success" =>
        {
            copy("Recorded", "已入账")
        }
        Some(ReceiptTarget::Gone) if was_pending => copy("No longer pending", "已处理"),
        _ => label,
    };
    let detail = match event.reason.as_deref() {
        None | Some("manual_record" | "auto_record" | "duplicate") => String::new(),
        Some(code) => format!(" · {}", super::diagnostics::reason_label(code)),
    };
    crate::ui::compact::row(move || {
        let Some(trace) = event.trace_id.clone() else {
            nav::push(Route::Diagnostics(Some("payment".into())));
            return;
        };
        let target = statement_import::receipt_target(&trace);
        if let Some(ReceiptTarget::Recorded(id)) = target {
            crate::features::finance::ui::transactions::open_record(id);
        } else if matches!(target, Some(ReceiptTarget::Pending)) {
            spawn(async move {
                use statement_import::FocusError;
                let result = statement_import::focus_receipt(trace).await;
                if !matches!(nav::open().last(), Some(Route::AutoCaptureSettings)) {
                    return;
                }
                match result {
                    Ok(index) => nav::push(Route::FocusedReceipt(index)),
                    Err(err) => crate::ui::toast::show_toast(
                        match err {
                            FocusError::Busy => {
                                copy("Finish the open review first.", "请先完成正在核对的账单。")
                            }
                            FocusError::Missing => copy(
                                "This receipt is no longer pending.",
                                "这张凭证已不在待核对列表中。",
                            ),
                            FocusError::Failed => {
                                copy("Could not open this receipt.", "暂时无法打开这张凭证。")
                            }
                        },
                        None,
                    ),
                }
            });
        } else {
            nav::push(Route::DiagnosticTrace(trace));
        }
    })
    .child(
        view()
            .flex_1()
            .min_w(px(0.))
            .gap_1()
            .child(
                text(format!("{source} · {label}"))
                    .typo(Type::Callout)
                    .text_color(color::ink()),
            )
            .child(
                text(format!(
                    "{} {:02}:{:02}{detail}",
                    time.date(),
                    time.hour(),
                    time.minute()
                ))
                .typo(Type::Subhead)
                .text_color(color::muted()),
            ),
    )
    .child(crate::ui::icon(Icon::ChevronRight, 15., color::faint()))
}

pub fn auto_capture_page() -> NavPage {
    accessibility::refresh_status();
    sms_capture::refresh_status();
    payment_notices::refresh_status();
    settings_kit::page_with_overlay(
        || copy("Auto-capture receipts", "自动记账"),
        nav::pop,
        settings_kit::groups()
            .child(when(
                || statement_import::receipt_count() > 0,
                || {
                    view().child(entry_list_row(
                        Icon::Archive,
                        || copy("Review captured receipts", "核对支付凭证"),
                        || {
                            format!(
                                "{} {}",
                                statement_import::receipt_count(),
                                copy("pending", "张待核对")
                            )
                        },
                        color::muted,
                        || nav::push(Route::ReceiptReview),
                    ))
                },
            ))
            .child(when(
                || overview().available == 0 && !automatic::enabled(),
                || {
                    crate::ui::feedback::empty_state(Icon::Receipt, || {
                        copy("Auto-capture unavailable", "自动采集不可用").into()
                    })
                    .body(|| {
                        copy(
                            "Share receipts manually and review them before saving.",
                            "可手动分享凭证，核对后入账。",
                        )
                        .into()
                    })
                },
            ))
            .child(when(
                || overview().available > 0 || automatic::enabled() || automatic::last().is_some(),
                automatic_recording,
            ))
            .child(when(
                || overview().available > 0,
                || {
                    settings_kit::section(
                        || copy("Capture channels", "采集渠道"),
                        view()
                            .overflow_hidden()
                            .child(notice_channel())
                            .child(hairline(0.0))
                            .child(screen_channel())
                            .child(hairline(0.0))
                            .child(sms_channel()),
                    )
                },
            ))
            .child(when(|| overview().available > 0, recent_receipts))
            .child(super::rules::group())
            .child(history::section())
            .child(entry_list_row(
                Icon::Pulse,
                || copy("View capture diagnostics", "查看采集诊断"),
                String::new,
                color::muted,
                || nav::push(Route::Diagnostics(Some("payment".into()))),
            )),
        crate::ui::toast::toast_view(|| safe_area().bottom.0 + 16.0),
    )
}

fn screen_channel() -> impl IntoElement {
    channel(
        || copy("Payment screens", "支付页面"),
        screen_state,
        || accessibility::status().enabled,
        |enabled| accessibility::set_config(enabled, untracked(accessibility::status).notify),
        || copy("Enable auto-capture", "开启支付页面采集").into(),
        || {
            copy(
                "WeChat Pay, Alipay and JD shopping app payment-success and bill-detail pages only. Screen text is not saved or uploaded.",
                "仅微信支付、支付宝、京东商城的支付成功与账单详情页面，不保存或上传原始屏幕内容。",
            )
        },
        |_| {
            view()
                .gap_2()
                .child(when(
                    || screen_state().needs_attention(),
                    || {
                        Btn::link()
                            .label(|| {
                                if screen_state() == CaptureState::PermissionRequired {
                                    copy("Enable in Accessibility Settings", "前往开启无障碍服务")
                                        .into()
                                } else {
                                    copy("Open Accessibility Settings", "查看系统无障碍设置").into()
                                }
                            })
                            .on_press(accessibility::open_settings)
                    },
                ))
                .child(when(
                    || screen_state() == CaptureState::Running,
                    || {
                        view()
                            .child(bound_switch(
                                || accessibility::status().notify,
                                |notify| accessibility::set_config(true, notify),
                                || copy("Screen capture reminders", "支付页面采集提醒").into(),
                            ))
                            .child(note(|| {
                                copy(
                                    "Requires Android notification permission.",
                                    "需系统通知权限。",
                                )
                            }))
                    },
                ))
        },
    )
}

fn notice_channel() -> impl IntoElement {
    channel(
        || copy("Payment notifications", "支付通知"),
        notice_state,
        || payment_notices::status().enabled,
        payment_notices::set_enabled,
        || copy("Capture payment notifications", "开启支付通知采集").into(),
        || {
            copy(
                "Completed payments from WeChat Pay, Alipay, JD and JD Finance, including Baitiao purchases. Android grants broad access; only supported new payment notices are processed, never history or original content.",
                "识别微信支付、支付宝、京东商城和京东金融的成功扣款通知（含白条消费、自动续费）。系统通知使用权范围较广，仅处理指定新支付通知，不读取历史、不保存原文。",
            )
        },
        |_| {
            view()
                .gap_2()
                .child(when(
                    || notice_state().needs_attention(),
                    || {
                        Btn::link()
                            .label(|| {
                                copy("Notification access settings", "系统通知使用权设置").into()
                            })
                            .on_press(payment_notices::open_settings)
                    },
                ))
                .child(when(
                    || notice_state() == CaptureState::Running,
                    || {
                        note(|| {
                            copy(
                                "Check the observed time and payment account before saving.",
                                "入账前请核对通知时间及付款账户。",
                            )
                        })
                    },
                ))
        },
    )
}

fn sms_channel() -> impl IntoElement {
    channel(
        || copy("Bank transaction SMS", "银行消费短信"),
        sms_state,
        || sms_capture::status().enabled,
        sms_capture::set_enabled,
        || copy("Capture bank purchase SMS", "开启银行短信采集").into(),
        || {
            copy(
                "Supported RMB purchase alerts from CMB, CCB, ICBC, BOC and ABC. Inbox history, original messages and verification codes are not retained.",
                "支持招行、建行、工行、中行、农行的部分人民币消费提醒。不读取历史短信，不保存原文或验证码。",
            )
        },
        |expanded| {
            view().gap_2()
            .child(when(move|| expanded.get() && sms_capture::status().available && !sms_capture::status().permission_granted, || note(|| copy(
                "Android SMS access is required. Turn on the switch to request permission, or share a supported message manually.", "需系统短信权限。开启开关以申请权限，或手动分享支持的短信。",
            ))))
            .child(when(|| sms_capture::status().available && sms_capture::status().permission_granted && sms_state() == CaptureState::Off, || note(|| copy(
                "SMS access granted; capture remains off until you enable it.", "短信权限已授权，仍需开启采集开关。",
            ))))
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_results_keep_the_decision_and_recover_the_channel() {
        let event =
            |trace: &str, kind: &str, outcome: &str, reason: Option<&str>, source: Option<&str>| {
                serde_json::from_value::<diagnostics::Event>(serde_json::json!({
                    "schema_version":1,"session_id":"demo","ts_ms":0,"runtime":"rust",
                    "level":"INFO","module":"payment.ingest","event":kind,"outcome":outcome,
                    "trace_id":trace,"reason":reason,"source":source
                }))
                .unwrap()
            };
        let sample = vec![
            event(
                "orphan",
                "ledger.committed",
                "success",
                Some("auto_record"),
                None,
            ),
            event(
                "d",
                "ledger.committed",
                "success",
                Some("auto_record"),
                None,
            ),
            event("d", "queue.inserted", "success", None, None),
            event("d", "queue.inserted", "success", None, None),
            event("a", "ledger.undone", "success", None, None),
            event(
                "a",
                "ledger.committed",
                "success",
                Some("auto_record"),
                None,
            ),
            event("a", "queue.inserted", "success", None, None),
            event(
                "b",
                "ledger.committed",
                "success",
                Some("manual_record"),
                None,
            ),
            event("b", "review.corrected", "success", None, None),
            event("b", "queue.inserted", "success", None, None),
            event("c", "queue.inserted", "failed", None, None),
        ];
        let result = quality(&sample);
        assert_eq!((result.manual, result.corrected), (1, 1));
        let rows = recent_events(vec![
            event("a", "ledger.undone", "success", None, None),
            event(
                "a",
                "ledger.committed",
                "success",
                Some("auto_record"),
                None,
            ),
            event(
                "b",
                "ledger.committed",
                "success",
                Some("manual_record"),
                None,
            ),
            event(
                "c",
                "review.prepared",
                "pending",
                Some("unknown_method"),
                None,
            ),
            event("a", "queue.inserted", "success", None, Some("wechat")),
            event("b", "queue.inserted", "success", None, Some("alipay")),
            event("c", "queue.inserted", "success", None, Some("bank-sms")),
        ]);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].event, "ledger.undone");
        assert_eq!(rows[0].source.as_deref(), Some("wechat"));
        assert_eq!(rows[1].reason.as_deref(), Some("manual_record"));
        assert_eq!(rows[2].reason.as_deref(), Some("unknown_method"));
    }

    #[test]
    fn one_running_channel_does_not_hide_failed_peer_permissions() {
        let running = CaptureState::from_parts(true, true, true, true);
        let permission = CaptureState::from_parts(true, true, false, true);
        let waiting = CaptureState::from_parts(true, true, true, false);
        let status = Overview::of([running, permission, waiting]);
        assert_eq!(
            status,
            Overview {
                available: 3,
                running: 1,
                attention: 2
            }
        );
        assert_eq!(status.tint(), color::caution());
        assert_eq!(
            CaptureState::from_parts(true, false, false, false),
            CaptureState::Off
        );
        assert_eq!(
            CaptureState::from_parts(false, true, true, true),
            CaptureState::Unavailable
        );
    }
}
