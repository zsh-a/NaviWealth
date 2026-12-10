//! Settings for Android payment-screen and bank-transaction SMS capture.

use nsh_core::{element::NavPage, prelude::*};

use super::{
    detail_kit,
    settings::entry_list_row,
    settings_connections::{connection_page, status as status_badge},
};
use crate::{
    data::{accessibility, sms_capture, statement_import},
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
    if !state.available && !sms.available {
        return copy("Android only", "仅支持 Android").into();
    }
    if state.active() && sms.active() {
        copy(
            "Active · Payments & bank SMS",
            "运行中 · 支付页面与银行短信",
        )
        .into()
    } else if sms.active() {
        copy("Active · Bank SMS", "运行中 · 银行短信").into()
    } else if state.active() {
        copy("Active · WeChat & Alipay", "运行中 · 微信与支付宝").into()
    } else if state.enabled && !state.service_enabled {
        copy("Enable system service", "待系统开启无障碍服务").into()
    } else {
        copy("Off", "未开启").into()
    }
}

fn tint() -> AdaptiveColor {
    let state = accessibility::status();
    if state.active() || sms_capture::status().active() {
        color::POSITIVE
    } else if state.enabled && !state.service_enabled {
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
        "no_window" => copy("window unavailable", "未获取到应用窗口"),
        "tree_limit" => copy("window too complex", "窗口内容过多"),
        "too_few_nodes" => copy("too few text nodes", "文本节点不足"),
        "rejected_screen" | "non_success_status" => copy("non-expense screen", "非消费完成页"),
        "no_status" => copy("no payment status", "未匹配支付状态"),
        "no_time" | "invalid_time" => copy("no payment time", "未匹配支付时间"),
        "no_amount" => copy("no payment amount", "未匹配金额"),
        other => other,
    };
    format!(
        "{}: {app} · {} {} · {reason}",
        copy("Last check", "最近检测"),
        state.last_nodes,
        copy("nodes", "个节点"),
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
    connection_page(
        || copy("Auto-capture receipts", "自动记账"),
        view()
            .gap_4()
            .child(detail_kit::identity(
                Icon::Bolt,
                copy("Automatic payment capture", "自动记账").into(),
                copy(
                    "Payment screens & bank SMS · local review queue",
                    "支付页面与银行短信 · 本地待确认队列",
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
