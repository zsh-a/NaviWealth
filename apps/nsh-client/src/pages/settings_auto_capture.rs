//! Settings for Android payment screens, payment notifications and bank SMS.

use nsh_core::{element::NavPage, prelude::*};

use super::{
    detail_kit,
    settings::entry_list_row,
    settings_connections::{connection_page, status as status_badge},
};
use crate::{
    data::{accessibility, payment_notices, sms_capture, statement_import},
    i18n::catalog::copy,
    nav::{self, Route},
    ui::{
        Btn, Icon, Type, Typo, color, icon,
        surface::{card, hairline},
        theme::space,
        toggle::bound_switch,
    },
};

fn summary() -> String {
    let state = accessibility::status();
    let sms = sms_capture::status();
    let notices = payment_notices::status();
    if !state.available && !sms.available && !notices.available {
        return copy("Android only", "仅支持 Android").into();
    }
    let mut active = Vec::new();
    if state.active() {
        active.push(copy("Payment screens", "支付页面"));
    }
    if notices.active() {
        active.push(copy("Payment notices", "支付通知"));
    }
    if sms.active() {
        active.push(copy("Bank SMS", "银行短信"));
    }
    if !active.is_empty() {
        format!("{} · {}", copy("Active", "运行中"), active.join(" · "))
    } else if notices.enabled && !notices.active() {
        copy("Payment notification access pending", "待开启支付通知读取").into()
    } else if state.enabled && !state.service_enabled {
        copy("Enable system service", "待系统开启无障碍服务").into()
    } else {
        copy("Off", "未开启").into()
    }
}

fn tint() -> AdaptiveColor {
    let state = accessibility::status();
    let notices = payment_notices::status();
    if state.active() || sms_capture::status().active() || notices.active() {
        color::POSITIVE
    } else if (state.enabled && !state.service_enabled) || (notices.enabled && !notices.active()) {
        color::CAUTION
    } else {
        color::MUTED
    }
}

fn diagnostic_summary(state: &accessibility::Status) -> String {
    if state.last_reason.is_empty() || state.last_reason == "idle" {
        return copy(
            "No WeChat or Alipay screen observed yet.",
            "尚未检测到微信或支付宝页面事件。",
        )
        .into();
    }
    let app = match state.last_source.as_str() {
        "wechat" => copy("WeChat", "微信"),
        "alipay" => copy("Alipay", "支付宝"),
        _ => copy("Payment app", "支付应用"),
    };
    let reason = match state.last_reason.as_str() {
        "captured" => copy("captured", "已采集"),
        "duplicate" | "already_spooled" => copy("already captured", "已去重跳过"),
        "disabled" => copy("toggle off", "应用内开关未开启"),
        "no_window" => copy("active window unavailable", "未获取到当前支付应用窗口"),
        "tree_limit" => copy("window too complex", "窗口内容过多"),
        "too_few_nodes" => copy("too few text nodes", "文本节点不足"),
        "rejected_screen" | "non_success_status" => copy("non-expense screen", "非消费完成页"),
        "sensitive_screen" => copy("password or input screen", "密码、验证或输入页面已跳过"),
        "no_status" => copy("no payment status", "未匹配支付状态"),
        "no_success_marker" => copy("no payment success marker", "未匹配即时支付成功状态"),
        "no_time" | "invalid_time" => copy("no payment time", "未匹配支付时间"),
        "no_amount" => copy("no payment amount", "未匹配金额"),
        "invalid_amount" => copy("invalid payment amount", "支付金额无效"),
        "ambiguous_amount" => copy("conflicting payment amounts", "存在多个不同的支付金额"),
        "invalid_receipt" => copy("invalid receipt", "收据校验失败"),
        other => other,
    };
    format!(
        "{}: {app} · {} {} · {reason}",
        copy("Last check", "最近检测"),
        state.last_nodes,
        copy("text fields", "个文本字段"),
    )
}

pub(super) fn auto_capture_row() -> impl IntoElement {
    entry_list_row(
        Icon::Bolt,
        || copy("Auto-capture receipts", "自动记账"),
        summary,
        tint,
        || nav::push(Route::AutoCaptureSettings),
    )
}

pub fn auto_capture_page() -> NavPage {
    accessibility::refresh_status();
    sms_capture::refresh_status();
    payment_notices::refresh_status();
    connection_page(
        || copy("Auto-capture receipts", "自动记账"),
        view()
            .gap_4()
            .child(detail_kit::identity(
                Icon::Bolt,
                copy("Automatic payment capture", "自动记账").into(),
                copy(
                    "Payment screens, notices & bank SMS · local review queue",
                    "支付页面、通知与银行短信 · 本地待确认队列",
                )
                .into(),
            ))
            .child(status_badge(summary, tint))
            .child(
                view()
                    .flex_row()
                    .items_start()
                    .gap_2()
                    .child(icon(Icon::Lock, 18.0, color::MUTED))
                    .child(
                        text(|| {
                            copy(
                                "Capture runs on-device. Only validated payment evidence waits in your review queue; nothing enters your ledger before you confirm.",
                                "采集在本地完成。符合条件的支付凭证进入待确认队列，经你确认后才写入账本。",
                            )
                        })
                        .typo(Type::Subhead)
                        .text_color(color::BODY)
                        .flex_1(),
                    ),
            )
            .child(when(|| sms_capture::status().available, bank_sms_group))
            .child(when(|| payment_notices::status().available, payment_notice_group))
            .child(
                card()
                    .p(px(space::CARD))
                    .gap_3()
                    .child(text(|| copy("WeChat Pay & Alipay", "微信支付与支付宝")).typo(Type::Headline))
                    .child(text(|| copy("Observes payment-success and bill-detail screens only. Raw screen text is never saved or uploaded.", "仅采集支付成功与账单详情页面，不保存或上传原始屏幕内容。"))
                        .typo(Type::Subhead).text_color(color::MUTED))
                    .child(bound_switch(
                        || accessibility::status().enabled,
                        |next| {
                            let current = untracked(accessibility::status);
                            accessibility::set_config(next, current.notify);
                        },
                        || copy("Enable auto-capture", "开启无障碍自动记账").into(),
                    ))
                    .child(hairline(0.0))
                    .child(bound_switch(
                        || accessibility::status().notify,
                        |next| {
                            let current = untracked(accessibility::status);
                            accessibility::set_config(current.enabled, next);
                        },
                        || copy("Local capture notifications", "采集后发送本地提醒").into(),
                    )),
            )
            .child(dynamic(|| {
                let state = accessibility::status();
                untracked(move || {
                    let mut actions = view().gap_3();
                    if state.available {
                        let diag = diagnostic_summary(&state);
                        let service_enabled = state.service_enabled;
                        let service_label = if service_enabled {
                            copy(
                                "Android Accessibility service is enabled.",
                                "系统无障碍服务已开启。",
                            )
                        } else {
                            copy(
                                "Turn on NaviWealth in Android Accessibility Settings to capture payments automatically.",
                                "请在系统“无障碍”设置中开启“NaviWealth 自动记账”，支付完成后即可自动采集。",
                            )
                        };
                        actions = actions.child(
                            card()
                                .p(px(space::CARD))
                                .gap_3()
                                .child(
                                    text(service_label)
                                        .typo(Type::Subhead)
                                        .text_color(color::BODY),
                                )
                                .child(text(diag).typo(Type::Subhead).text_color(color::MUTED))
                                .child(
                                    Btn::primary()
                                        .label(move || {
                                            if service_enabled {
                                                copy(
                                                    "Open Accessibility Settings",
                                                    "查看系统无障碍设置",
                                                )
                                            } else {
                                                copy(
                                                    "Enable in Accessibility Settings",
                                                    "前往开启无障碍服务",
                                                )
                                            }
                                            .into()
                                        })
                                        .on_press(accessibility::open_settings),
                                ),
                        );
                    } else {
                        actions = actions.child(
                            card().p(px(space::CARD)).child(
                                text(|| {
                                    copy(
                                        "Automatic accessibility capture is available on Android devices.",
                                        "无障碍自动记账仅在 Android 设备上可用。",
                                    )
                                })
                                .typo(Type::Subhead)
                                .text_color(color::MUTED),
                            ),
                        );
                    }
                    actions
                })
            }))
            .child(when(|| statement_import::receipt_count() > 0, || {
                Btn::secondary()
                    .label(|| {
                        format!(
                            "{} ({})",
                            copy("Review captured receipts", "审核待确认交易"),
                            statement_import::receipt_count(),
                        ).into()
                    })
                    .on_press(|| nav::push(Route::ReceiptReview))
            })),
    )
}

fn payment_notice_group() -> impl IntoElement {
    card()
        .p(px(space::CARD))
        .gap_2()
        .child(text(|| copy("Payment notifications", "支付通知")).typo(Type::Headline))
        .child(text(|| copy(
            "Recognizes supported completed WeChat Pay and Alipay deduction notices, including automatic renewals. Android grants broad notification access; NaviWealth only processes supported payment notices, never reads history or saves original content.",
            "识别微信支付与支付宝支持格式的已完成扣款通知，包括自动续费。系统通知使用权范围较广，NaviWealth 仅处理指定支付通知，不读取历史、不保存原文。",
        )).typo(Type::Subhead).text_color(color::MUTED))
        .child(bound_switch(
            || payment_notices::status().enabled,
            payment_notices::set_enabled,
            || copy("Capture payment notifications", "开启支付通知记账").into(),
        ))
        .child(text(|| {
            let state = payment_notices::status();
            if !state.permission_granted {
                copy("Grant notification access in Android settings.", "请在系统设置中授权通知使用权。")
            } else if !state.enabled {
                copy("Access granted; capture is off.", "系统已授权，采集已关闭。")
            } else if !state.connected {
                copy("Access granted; waiting for Android to connect.", "系统已授权，等待通知服务连接。")
            } else {
                copy("Listening for new payment notices only. Review the observed time and account before saving.", "只接收新支付通知；入账前请核对通知时间和付款账户。")
            }
        }).typo(Type::Caption).text_color(color::MUTED))
        .child(when(|| payment_notices::status().enabled || payment_notices::status().permission_granted, || {
            Btn::secondary().label(|| copy("Notification access settings", "系统通知使用权设置").into())
                .on_press(payment_notices::open_settings)
        }))
        .child(when(|| payment_notices::status().active(), || {
            text(|| {
                let state = payment_notices::status();
                let reason = match state.last_reason.as_str() {
                    "captured" => copy("Captured", "已采集"),
                    "unsupported" => copy("Unsupported notice", "不符合支付通知格式"),
                    "already_spooled_or_unavailable" => copy("Already pending or unavailable", "已在队列中或暂无法采集"),
                    _ => copy("No payment notice checked yet", "尚无支付通知检测记录"),
                };
                let source = match state.last_source.as_str() {
                    "alipay" => copy("Alipay", "支付宝"),
                    "wechat" => copy("WeChat", "微信"),
                    _ => return reason.to_owned(),
                };
                format!("{}: {source} · {reason}", copy("Last check", "最近检测"))
            }).typo(Type::Caption).text_color(color::MUTED)
        }))
}

fn bank_sms_group() -> impl IntoElement {
    card()
        .p(px(space::CARD))
        .gap_2()
        .child(text(|| copy("Bank transaction SMS", "银行消费短信")).typo(Type::Headline))
        .child(text(|| copy(
            "Supported RMB purchase formats from CMB, CCB, ICBC, BOC and ABC. No inbox history is read; original messages and verification codes are not retained.",
            "支持招行、建行、工行、中行、农行的部分人民币消费提醒。不读取历史短信，不保存原文或验证码。",
        )).typo(Type::Subhead).text_color(color::MUTED))
        .child(bound_switch(
            || sms_capture::status().active(),
            sms_capture::set_enabled,
            || copy("Capture bank purchase SMS", "开启短信自动记账").into(),
        ))
        .child(text(|| {
            let state = sms_capture::status();
            if state.permission_granted {
                copy("SMS access granted. Turning off stops automatic capture.", "短信权限已授权，关闭后停止自动采集。")
            } else {
                copy("Android SMS access is required for incoming messages. If permission is unavailable, share a supported message to NaviWealth manually.", "自动采集需要系统接收新短信的权限；若无法授权，可手动分享支持格式的短信到 NaviWealth。")
            }
        }).typo(Type::Caption).text_color(color::MUTED))
}
