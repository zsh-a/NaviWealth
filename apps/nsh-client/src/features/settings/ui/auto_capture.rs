//! Settings for the three independent Android payment-capture channels.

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
            Self::Running => color::positive(),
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

    fn label(self) -> String {
        if self.available == 0 {
            return copy("Unavailable on this device", "此设备暂不可用").into();
        }
        if self.running == 0 && self.attention == 0 {
            return copy("Off", "未开启").into();
        }
        let running = format!(
            "{}/{} {}",
            self.running,
            self.available,
            copy("running", "项运行中")
        );
        if self.attention == 0 {
            running
        } else {
            format!(
                "{running} · {} {}",
                self.attention,
                if self.attention == 1 {
                    copy("needs attention", "项待处理")
                } else {
                    copy("need attention", "项待处理")
                }
            )
        }
    }

    fn tint(self) -> AdaptiveColor {
        if self.attention > 0 {
            color::caution()
        } else if self.running > 0 {
            color::positive()
        } else {
            color::muted()
        }
    }
}

fn overview() -> Overview {
    Overview::of([screen_state(), notice_state(), sms_state()])
}

pub(crate) fn needs_attention() -> bool {
    overview().attention > 0
}

fn summary() -> String {
    overview().label()
}

pub(crate) fn auto_capture_row() -> impl IntoElement {
    entry_list_row(
        Icon::Receipt,
        || copy("Auto-capture receipts", "凭证采集"),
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
    recovery: impl IntoElement,
) -> impl IntoElement {
    view()
        .py_3()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_1()
                        .child(text(title).typo(Type::Headline).text_color(color::ink()))
                        .child(
                            text(move || state().label())
                                .typo(Type::Subhead)
                                .text_color(move || state().tint()),
                        ),
                )
                .child(when(
                    move || state() != CaptureState::Unavailable,
                    move || compact_switch(enabled, set_enabled, switch_label),
                )),
        )
        .child(note(description))
        .child(recovery)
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
        .child(note(|| if automatic::enabled() {
            copy("Only confirmed accounts and merchant categories qualify. Possible duplicates and conflicts stay in review.", "仅自动记录账户和商户分类都已确认的付款。疑似重复或有冲突的凭证留待核对。")
        } else {
            copy("Review each payment, or let confirmed accounts and merchant categories match automatically.", "当前逐笔核对。开启后，自动记录账户和商户分类都已确认、无重复或冲突的付款。")
        }))
        .child(dynamic(|| automatic::last().map(|receipt| {
            let count = receipt.entries().len();
            Btn::ghost().size(Size::Small)
                .label(move || format!("{} · {count}{}", copy("Undo last auto-record", "撤销上次自动入账"), copy("", " 笔")).into())
                .on_press(move || crate::features::import::ui::undo_capture(&receipt))
                .self_start()
        })))
}

fn recent_receipts() -> impl IntoElement {
    let recent = signal(None::<Result<Vec<diagnostics::Event>, ()>>);
    let load = move || {
        spawn(async move {
            let result = diagnostics::query(Some("payment.ingest"), None, None, 100)
                .await
                .map(|query| {
                    let mut seen = std::collections::BTreeSet::new();
                    query
                        .events
                        .into_iter()
                        .filter(|event| {
                            (event.event == "queue.inserted"
                                || (matches!(
                                    event.event.as_str(),
                                    "ledger.committed" | "ledger.undone"
                                ) && event.outcome == "success"
                                    && event.trace_id.is_some())
                                || (event.event == "parse.finished" && event.outcome == "failed"))
                                && event
                                    .trace_id
                                    .as_ref()
                                    .is_none_or(|id| seen.insert(id.clone()))
                        })
                        .take(5)
                        .collect()
                });
            recent.try_set(Some(result));
        });
    };
    load();
    settings_kit::section(
        || copy("Recent receipt results", "最近凭证处理"),
        view()
            .gap_2()
            .child(dynamic(move || match recent.get() {
                None => text(copy("Reading results…", "正在读取…"))
                    .typo(Type::Body)
                    .text_color(color::muted())
                    .into_element(),
                Some(Err(())) => text(copy(
                    "Could not read recent results.",
                    "暂时无法读取最近结果。",
                ))
                .typo(Type::Body)
                .text_color(color::muted())
                .into_element(),
                Some(Ok(events)) if events.is_empty() => {
                    text(copy("No receipt results yet.", "还没有凭证处理结果。"))
                        .typo(Type::Body)
                        .text_color(color::muted())
                        .into_element()
                }
                Some(Ok(events)) => {
                    let mut list = view().gap_2();
                    for (index, event) in events.into_iter().enumerate() {
                        let time = clock::zoned(event.ts_ms);
                        let source = match event.source.as_deref() {
                            Some("wechat") => copy("WeChat Pay", "微信支付"),
                            Some("alipay") => copy("Alipay", "支付宝"),
                            Some("bank-sms") => copy("Bank SMS", "银行短信"),
                            _ => copy("Payment receipt", "支付凭证"),
                        };
                        let (label, tone) = match event.outcome.as_str() {
                            "success" if event.event == "ledger.committed" => {
                                (copy("Recorded", "已入账"), color::positive())
                            }
                            "success" => {
                                (copy("Queued for review", "已加入待确认"), color::muted())
                            }
                            "duplicate" => (copy("Duplicate ignored", "已去重"), color::muted()),
                            _ => (copy("Needs attention", "处理失败"), color::caution()),
                        };
                        if index > 0 {
                            list = list.child(hairline(0.0));
                        }
                        list = list.child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .flex_wrap()
                                .child(
                                    view()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .gap_1()
                                        .child(
                                            text(source).typo(Type::Body).text_color(color::ink()),
                                        )
                                        .child(
                                            text(format!(
                                                "{} {:02}:{:02}",
                                                time.date(),
                                                time.hour(),
                                                time.minute()
                                            ))
                                            .typo(Type::Caption)
                                            .text_color(color::muted()),
                                        ),
                                )
                                .child(text(label).typo(Type::Subhead).text_color(tone)),
                        );
                    }
                    list.into_element()
                }
            }))
            .child(
                Btn::ghost()
                    .size(Size::Small)
                    .label(|| copy("Refresh results", "刷新结果").into())
                    .on_press(load),
            ),
    )
}

pub fn auto_capture_page() -> NavPage {
    accessibility::refresh_status();
    sms_capture::refresh_status();
    payment_notices::refresh_status();
    settings_kit::page_with_overlay(
        || copy("Auto-capture receipts", "凭证采集"),
        nav::pop,
        settings_kit::groups()
            .child(view().gap_2()
                .child(text(summary).typo(Type::Headline).text_color(|| overview().tint()))
                .child(when(|| overview().available == 0 && !automatic::enabled(), || note(||
                    copy("Share receipts manually and review them on this phone before saving.", "你仍可手动分享凭证，在本机确认后写入账本。")
                )))
                .child(when(|| overview().available > 0 || automatic::enabled() || automatic::last().is_some(), automatic_recording)))
            .child(when(|| overview().available > 0, || {
                settings_kit::section(|| copy("Capture channels", "采集渠道"),
                    view().overflow_hidden()
                        .child(notice_channel())
                        .child(hairline(0.0))
                        .child(screen_channel())
                        .child(hairline(0.0))
                        .child(sms_channel()))
            }))
            .child(when(|| accessibility::status().available, || {
                settings_kit::section(|| copy("Reminders", "提醒"),
                    view().gap_1()
                        .child(bound_switch(
                            || accessibility::status().notify,
                            |notify| accessibility::set_config(untracked(accessibility::status).enabled, notify),
                            || copy("Screen capture reminders", "支付页面采集提醒").into(),
                        ))
                        .child(note(|| if accessibility::status().enabled {
                            copy("Requires Android notification permission. Payment notices and SMS do not send reminders.", "需系统通知权限；支付通知与短信采集不发送提醒。")
                        } else {
                            copy("Applies only when payment screen capture is enabled.", "开启支付页面采集后才会生效。")
                        })))
            }))
            .child(when(|| overview().available > 0, recent_receipts))
            .child(settings_kit::section(|| copy("Review & troubleshoot", "确认与排查"),
                view().overflow_hidden()
                    .child(when(|| statement_import::receipt_count() > 0, || view().child(entry_list_row(
                        Icon::Archive,
                        || copy("Review captured receipts", "审核待确认交易"),
                        || format!("{} {}", statement_import::receipt_count(), copy("pending", "条待确认")),
                        color::muted,
                        || nav::push(Route::ReceiptReview),
                    )).child(crate::features::settings::ui::overview::row_divider())))
                    .child(entry_list_row(
                        Icon::Pulse,
                        || copy("View capture diagnostics", "查看采集诊断"),
                        || copy("Recent activity", "最近活动").into(),
                        color::muted,
                        || nav::push(Route::Diagnostics(Some("payment".into()))),
                    )))),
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
                "WeChat Pay and Alipay payment-success and bill-detail pages only. Screen text is not saved or uploaded.",
                "仅微信支付、支付宝的支付成功与账单详情页面，不保存或上传原始屏幕内容。",
            )
        },
        when(
            || screen_state().needs_attention(),
            || {
                Btn::tonal()
                    .size(Size::Small)
                    .label(|| {
                        if screen_state() == CaptureState::PermissionRequired {
                            copy("Enable in Accessibility Settings", "前往开启无障碍服务").into()
                        } else {
                            copy("Open Accessibility Settings", "查看系统无障碍设置").into()
                        }
                    })
                    .on_press(accessibility::open_settings)
                    .self_start()
            },
        ),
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
                "Supported completed WeChat Pay and Alipay notices, including renewals. Android grants broad access; only supported new payment notices are processed, never history or original content.",
                "识别微信支付、支付宝支持格式的完成扣款通知（含自动续费）。系统通知使用权范围较广，仅处理指定新支付通知，不读取历史、不保存原文。",
            )
        },
        view()
            .gap_2()
            .child(when(
                || notice_state().needs_attention(),
                || {
                    Btn::tonal()
                        .size(Size::Small)
                        .label(|| copy("Notification access settings", "系统通知使用权设置").into())
                        .on_press(payment_notices::open_settings)
                        .self_start()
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
            )),
    )
}

fn sms_channel() -> impl IntoElement {
    channel(
        || copy("Bank transaction SMS", "银行消费短信"),
        sms_state,
        || sms_capture::status().enabled,
        sms_capture::set_enabled,
        || copy("Capture bank purchase SMS", "开启银行短信采集").into(),
        || copy("Supported RMB purchase alerts from CMB, CCB, ICBC, BOC and ABC. Inbox history, original messages and verification codes are not retained.", "支持招行、建行、工行、中行、农行的部分人民币消费提醒。不读取历史短信，不保存原文或验证码。"),
        view().gap_2()
            .child(when(|| sms_capture::status().available && !sms_capture::status().permission_granted, || note(|| copy(
                "Android SMS access is required. Turn on the switch to request permission, or share a supported message manually.", "需系统短信权限。开启开关以申请权限，或手动分享支持的短信。",
            ))))
            .child(when(|| sms_capture::status().available && sms_capture::status().permission_granted && sms_state() == CaptureState::Off, || note(|| copy(
                "SMS access granted; capture remains off until you enable it.", "短信权限已授权，仍需开启采集开关。",
            )))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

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
