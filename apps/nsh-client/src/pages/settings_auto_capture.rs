//! Settings page for local Android Accessibility auto-capture of WeChat Pay
//! and Alipay payment receipts.

use nsh_core::{element::NavPage, prelude::*};

use super::{
    detail_kit,
    settings::entry_list_row,
    settings_connections::{connection_page, status as status_badge},
};
use crate::{
    data::{accessibility, statement_import},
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
    if !state.available {
        return copy("Android only", "仅支持 Android").into();
    }
    if state.active() {
        copy("Active · WeChat & Alipay", "运行中 · 微信与支付宝").into()
    } else if state.enabled && !state.service_enabled {
        copy("Enable system service", "待系统开启无障碍服务").into()
    } else {
        copy("Off", "未开启").into()
    }
}

fn tint() -> AdaptiveColor {
    let state = accessibility::status();
    if state.active() {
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
        || copy("Auto-capture receipts", "无障碍自动记账"),
        summary,
        tint,
        || nav::push(Route::AutoCaptureSettings),
    )
}

pub fn auto_capture_page() -> NavPage {
    accessibility::refresh_status();
    connection_page(
        || copy("Auto-capture receipts", "无障碍自动记账"),
        view()
            .gap_4()
            .child(detail_kit::identity(
                Icon::Bolt,
                copy("Automatic payment capture", "无障碍自动记账").into(),
                copy(
                    "WeChat Pay & Alipay · local pending queue",
                    "微信支付与支付宝 · 本地待确认队列",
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
                                "Runs strictly on-device and observes only WeChat and Alipay payment screens. Raw screen text is never uploaded or saved. Captured payments wait in your local review queue until you confirm.",
                                "仅在本地运行，且只监听微信支付与支付宝的支付成功和账单详情页面。不会上传或保存原始屏幕内容，采集到的交易会进入本地待确认队列，经你确认后才写入账本。",
                            )
                        })
                        .typo(Type::Subhead)
                        .text_color(color::BODY)
                        .flex_1(),
                    ),
            )
            .child(
                card()
                    .p(px(space::CARD))
                    .gap_3()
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
                let pending = statement_import::receipt_count();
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
                    if pending > 0 {
                        actions = actions.child(
                            Btn::secondary()
                                .label(move || {
                                    format!(
                                        "{} ({pending})",
                                        copy("Review captured receipts", "审核待确认交易")
                                    )
                                    .into()
                                })
                                .on_press(|| nav::push(Route::ReceiptReview)),
                        );
                    }
                    actions
                })
            })),
    )
}
