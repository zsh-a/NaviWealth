//! Settings lead with status (V5, 2026-12-05): one summary of the model, Garmin and the last
//! backup, then needs-attention items that open the fix directly. The Data flow page states what
//! each connection sends or receives, and when.

use nsh_base::nav_page;
use nsh_core::{element::NavPage, prelude::*};

use super::parts::top_bar;
use crate::{
    data::{backup, clock, garmin, settings},
    i18n::{catalog::copy, s},
    nav::{self, Route},
    ui::{
        Icon, Type, Typo, color, icon,
        surface::{card, row_button},
        theme::space,
    },
};

/// A backup older than this many days asks for attention.
const STALE_BACKUP_DAYS: i32 = 30;

fn line(label: &'static str, value: String, ok: bool) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .min_h(px(28.0))
        .child(view().w(px(8.0)).h(px(8.0)).rounded_full().bg(if ok {
            color::POSITIVE
        } else {
            color::FAINT
        }))
        .child(
            text(label)
                .typo(Type::Subhead)
                .text_color(color::MUTED)
                .w(px(96.0)),
        )
        .child(
            text(value)
                .typo(Type::Subhead)
                .text_color(color::INK)
                .flex_1()
                .number_of_lines(1),
        )
}

fn attention(title: &'static str, detail: &'static str, route: Route) -> impl IntoElement {
    row_button(move || nav::push(route.clone()))
        .min_h(px(52.0))
        .gap_3()
        .accessibility_label(move || Some(format!("{title}, {detail}").into()))
        .child(icon(Icon::Alert, 18.0, color::CAUTION))
        .child(
            view()
                .flex_1()
                .gap(px(2.0))
                .child(text(title).typo(Type::Subhead).text_color(color::INK))
                .child(text(detail).typo(Type::Caption).text_color(color::MUTED)),
        )
        .child(icon(Icon::ChevronRight, 15.0, color::FAINT))
}

/// The status summary and what needs attention.
pub fn status_card() -> impl IntoElement {
    dynamic(|| {
        let model = settings::ready_account();
        let garmin = garmin::connected();
        let last = backup::last_backup_ms().or_else(backup::last_export_ms);
        untracked(move || {
            let stale = last.is_none_or(|ms| {
                clock::day_of(ms).days_since(clock::today()) > STALE_BACKUP_DAYS
                    || clock::today().days_since(clock::day_of(ms)) > STALE_BACKUP_DAYS
            });
            let mut needs: Vec<AnyElement> = Vec::new();
            if model.is_none() {
                needs.push(
                    attention(
                        copy("Connect a model account", "连接模型账户"),
                        copy(
                            "Recording, readings and questions use your own model",
                            "记录、解读和提问需要你自己的模型",
                        ),
                        Route::ModelSettings,
                    )
                    .into_element(),
                );
            }
            if stale {
                needs.push(
                    attention(
                        copy("Back up your data", "备份你的数据"),
                        copy("No backup in the last thirty days", "最近三十天没有备份"),
                        Route::BackupSettings,
                    )
                    .into_element(),
                );
            }
            card()
                .test_id("settings-status")
                .p(px(space::CARD))
                .gap_1()
                .child(line(
                    copy("Model", "模型"),
                    model
                        .as_ref()
                        .map(|a| a.model.clone())
                        .unwrap_or_else(|| s().not_set_up.into()),
                    model.is_some(),
                ))
                .child(line(
                    "Garmin",
                    if garmin {
                        copy("Connected", "已连接").into()
                    } else {
                        copy("Not connected", "未连接").into()
                    },
                    garmin,
                ))
                .child(line(
                    copy("Last backup", "上次备份"),
                    last.map(|ms| s().short_date(clock::day_of(ms)))
                        .unwrap_or_else(|| copy("Never", "从未").into()),
                    !stale,
                ))
                .child((!needs.is_empty()).then(|| {
                    view()
                        .pt_2()
                        .gap_1()
                        .child(
                            text(copy("Needs attention", "需要处理"))
                                .typo(Type::Label)
                                .text_color(color::CAUTION),
                        )
                        .children(needs)
                }))
                .into_element()
        })
    })
}

/// The Settings row that opens the Data flow page.
pub fn data_flow_row() -> impl IntoElement {
    super::settings::entry_row(
        Icon::Link,
        || copy("Data flow", "数据流向"),
        || {
            copy(
                "What each connection sends and receives",
                "每个连接发送和接收什么",
            )
            .into()
        },
        || color::MUTED,
        || nav::push(Route::DataFlow),
    )
}

struct Flow {
    name: &'static str,
    sends: &'static str,
    receives: &'static str,
    when: &'static str,
}

fn flows() -> Vec<Flow> {
    vec![
        Flow {
            name: copy("Your model account", "你的模型账户"),
            sends: copy(
                "Messages and photos you send; for a Review reading, that period's summary figures only",
                "你发送的消息与照片；回顾解读只发送该期的汇总数字",
            ),
            receives: copy(
                "Replies and draft cards to confirm",
                "回复与待确认的草稿卡片",
            ),
            when: copy(
                "Only when you press Send or Generate reading",
                "只在你按下发送或生成解读时",
            ),
        },
        Flow {
            name: copy("Web search (Brave)", "网页搜索（Brave）"),
            sends: copy(
                "Search words the assistant chooses, never your records",
                "助手选择的搜索词，从不包含你的记录",
            ),
            receives: copy("Public search results and pages", "公开的搜索结果与网页"),
            when: copy(
                "Only with your search key, during a conversation task",
                "仅在配置搜索密钥后、对话任务进行时",
            ),
        },
        Flow {
            name: "Garmin",
            sends: copy("Your Garmin key", "你的 Garmin 密钥"),
            receives: copy(
                "Daily sleep, heart rate, steps and activity",
                "每日睡眠、心率、步数与活动",
            ),
            when: copy("When you connect or sync", "连接或同步时"),
        },
        Flow {
            name: copy("Smart scale", "智能体重秤"),
            sends: copy("Nothing leaves the phone", "不离开手机"),
            receives: copy("Measurements over Bluetooth", "通过蓝牙接收测量"),
            when: copy("While you measure", "测量时"),
        },
        Flow {
            name: copy("WebDAV backup", "WebDAV 备份"),
            sends: copy(
                "Backups encrypted with your passphrase",
                "用你的口令加密的备份",
            ),
            receives: copy("Backups you choose to restore", "你选择恢复的备份"),
            when: copy("When you back up or restore", "备份或恢复时"),
        },
        Flow {
            name: copy("Market data", "行情数据"),
            sends: copy(
                "Listing codes of your holdings and currency pairs",
                "持仓代码与货币对",
            ),
            receives: copy("Closing prices and exchange rates", "收盘价与汇率"),
            when: copy("When valuations refresh", "估值刷新时"),
        },
    ]
}

pub fn data_flow_page() -> NavPage {
    nav_page()
        .title(|| SharedString::from(copy("Data flow", "数据流向")))
        .header_visible(false)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(top_bar(|| copy("Data flow", "数据流向").into(), nav::pop, None))
                .child(
                    scroll().flex_1().child(
                        view()
                            .px(px(space::GUTTER))
                            .pt_2()
                            .pb(move || px(safe_area().bottom.0 + 32.0))
                            .gap_3()
                            .child(
                                text(|| copy(
                                    "Everything stays on this phone unless a connection below sends it. There is no NaviWealth server.",
                                    "除下列连接外，所有数据都留在这部手机上。没有 NaviWealth 服务器。",
                                ))
                                .typo(Type::Subhead)
                                .text_color(color::BODY),
                            )
                            .children(flows().into_iter().map(|f| {
                                card()
                                    .p(px(space::CARD))
                                    .gap_1()
                                    .child(text(f.name).typo(Type::Headline).text_color(color::INK))
                                    .child(kv(copy("Sends", "发送"), f.sends))
                                    .child(kv(copy("Receives", "接收"), f.receives))
                                    .child(kv(copy("When", "何时"), f.when))
                            })),
                    ),
                ),
        )
}

fn kv(label: &'static str, value: &'static str) -> impl IntoElement {
    view()
        .flex_row()
        .gap_2()
        .child(
            text(label)
                .typo(Type::Caption)
                .text_color(color::MUTED)
                .w(px(64.0)),
        )
        .child(
            text(value)
                .typo(Type::Caption)
                .text_color(color::BODY)
                .flex_1(),
        )
}
