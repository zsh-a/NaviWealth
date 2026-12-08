//! Settings lead with status (V5, 2026-12-05): one summary of the model, Garmin and the last
//! backup, then needs-attention items that open the fix directly. The Data flow page states what
//! each connection sends or receives, and when.

use nsh_core::{element::NavPage, prelude::*};

use crate::{
    data::{backup, clock, garmin, settings},
    i18n::{catalog::copy, s},
    nav::{self, Route},
    ui::{
        Btn, Icon, Size, Type, Typo, color, compact, icon,
        surface::{card, hairline, row_button},
        theme::space,
    },
};

/// A backup older than this many days asks for attention.
const STALE_BACKUP_DAYS: i32 = 30;

fn attention(title: &'static str, detail: &'static str, route: Route) -> impl IntoElement {
    compact::row(move || nav::push(route.clone()))
        .accessibility_label(move || Some(format!("{title}, {detail}").into()))
        .child(
            view()
                .size(px(20.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .child(icon(Icon::Alert, 18.0, color::CAUTION)),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(text(title).typo(Type::Headline).text_color(color::INK))
                .child(text(detail).typo(Type::Subhead).text_color(color::MUTED)),
        )
        .child(icon(Icon::ChevronRight, 15.0, color::FAINT))
}

/// The status summary and what needs attention.
pub fn status_card() -> impl IntoElement {
    dynamic(|| {
        let model = settings::ready_account();
        let garmin_connected = garmin::connected();
        let garmin_sync = garmin::sync_state();
        let garmin_last = garmin::last_sync_ms();
        let last = backup::last_backup_ms().max(backup::last_export_ms());
        let today = clock::today();
        #[cfg(feature = "extensions")]
        let extensions = crate::data::extensions::installed();
        untracked(move || {
            let stale = last.is_none_or(|ms| {
                clock::day_of(ms).days_since(today) > STALE_BACKUP_DAYS
                    || today.days_since(clock::day_of(ms)) > STALE_BACKUP_DAYS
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
            if garmin_connected && let garmin::SyncState::Failed(failure) = garmin_sync {
                let title = match failure {
                    garmin::Failure::KeyRejected => {
                        copy("Garmin key may have expired", "Garmin 密钥可能已过期")
                    }
                    _ => copy("Garmin sync failed", "Garmin 同步失败"),
                };
                needs.push(
                    attention(
                        title,
                        super::settings_garmin::failure_copy(failure),
                        Route::GarminSettings,
                    )
                    .into_element(),
                );
            }
            let mut healthy = Vec::new();
            if let Some(account) = model {
                healthy.push(format!(
                    "{} · {}",
                    copy("Model configured", "模型已配置"),
                    account.model
                ));
            }
            if garmin_connected && garmin_sync == garmin::SyncState::Idle {
                healthy.push(
                    garmin_last
                        .map(|ms| {
                            format!(
                                "Garmin · {} {}",
                                copy("Synced", "已同步"),
                                s().short_date(clock::day_of(ms))
                            )
                        })
                        .unwrap_or_else(|| copy("Garmin connected", "Garmin 已连接").into()),
                );
            }
            if let Some(ms) = last.filter(|_| !stale) {
                healthy.push(format!(
                    "{} · {}",
                    copy("Last backup", "上次备份"),
                    s().short_date(clock::day_of(ms))
                ));
            }
            #[cfg(feature = "extensions")]
            {
                let running = extensions
                    .iter()
                    .filter(|e| {
                        e.enabled
                            && crate::data::extensions::dependencies_available(&e.manifest().id)
                    })
                    .count();
                if !crate::data::extensions::recoverable_packages().is_empty() {
                    needs.push(
                        attention(
                            copy("Check extensions", "检查扩展"),
                            copy(
                                "An extension package needs replacement",
                                "有扩展需要替换安装包",
                            ),
                            Route::Extensions,
                        )
                        .into_element(),
                    );
                }
                healthy.push(format!(
                    "{running}/{} {}",
                    extensions.len(),
                    copy("extensions running", "个扩展运行中")
                ));
            }
            let heading = if needs.is_empty() {
                copy("All good", "一切正常").to_owned()
            } else if needs.len() == 1 {
                copy("1 item needs attention", "1 项需要处理").to_owned()
            } else {
                format!(
                    "{} {}",
                    needs.len(),
                    copy("items need attention", "项需要处理")
                )
            };
            let has_attention = !needs.is_empty();
            let mut group = card().overflow_hidden().test_id("settings-status").child(
                view()
                    .px(px(compact::INSET))
                    .py_3()
                    .gap_1()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(view().size(px(8.0)).rounded_full().flex_shrink_0().bg(
                                if has_attention {
                                    color::CAUTION
                                } else {
                                    color::POSITIVE
                                },
                            ))
                            .child(text(heading).typo(Type::Headline).text_color(
                                if has_attention {
                                    color::CAUTION
                                } else {
                                    color::INK
                                },
                            )),
                    )
                    .child((!healthy.is_empty()).then(|| {
                        text(healthy.join(" · "))
                            .typo(Type::Subhead)
                            .text_color(color::MUTED)
                    })),
            );
            for item in needs {
                group = group.child(hairline(compact::INSET)).child(item);
            }
            group.into_element()
        })
    })
}

/// The Settings row that opens the Data flow page.
pub fn data_flow_row() -> impl IntoElement {
    super::settings::entry_list_row(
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
    icon: Icon,
    name: &'static str,
    direction: &'static str,
    tint: AdaptiveColor,
    sends: &'static str,
    receives: &'static str,
    when: &'static str,
    route: Route,
}

fn flows() -> Vec<Flow> {
    let both = copy("↕ Sends and receives", "↕ 发送与接收");
    vec![
        Flow {
            icon: Icon::Server,
            name: copy("Your model account", "你的模型账户"),
            direction: both,
            tint: color::MUTED,
            sends: copy(
                "Messages and photos you send, approved memories and bounded local context; for a Review reading, that period's summary figures",
                "你发送的消息与照片、已批准的记忆及限定范围的本地数据；回顾解读发送该期汇总数字",
            ),
            receives: copy(
                "Replies and draft cards to confirm",
                "回复与待确认的草稿卡片",
            ),
            when: copy(
                "Only when you press Send or Generate reading",
                "只在你按下发送或生成解读时",
            ),
            route: Route::ModelSettings,
        },
        Flow {
            icon: Icon::Search,
            name: copy("Web search (Brave)", "网页搜索（Brave）"),
            direction: both,
            tint: color::MUTED,
            sends: copy(
                "Search words chosen during a task; the assistant is instructed to exclude private records",
                "对话任务中的搜索词；助手被要求排除私人记录",
            ),
            receives: copy("Public search results and pages", "公开的搜索结果与网页"),
            when: copy(
                "Only with your search key, during a conversation task",
                "仅在配置搜索密钥后、对话任务进行时",
            ),
            route: Route::SearchSettings,
        },
        Flow {
            icon: Icon::Watch,
            name: "Garmin",
            direction: copy("↓ Receives health data", "↓ 接收健康数据"),
            tint: color::POSITIVE,
            sends: copy(
                "Garmin key and requested dates",
                "Garmin 密钥及所请求的日期",
            ),
            receives: copy(
                "Daily sleep, heart rate, steps and activity",
                "每日睡眠、心率、步数与活动",
            ),
            when: copy(
                "On connect, foreground sync or requested history",
                "连接、前台同步或按需补齐历史时",
            ),
            route: Route::GarminSettings,
        },
        Flow {
            icon: Icon::Scale,
            name: copy("Smart scale", "体脂秤"),
            direction: copy("Bluetooth only", "仅蓝牙"),
            tint: color::MUTED,
            sends: copy(
                "Measurement profile over Bluetooth; no internet",
                "测量档案通过蓝牙写入，无需联网",
            ),
            receives: copy(
                "Weight and impedance over Bluetooth",
                "通过蓝牙接收体重和阻抗",
            ),
            when: copy("While you measure", "测量时"),
            route: Route::ScaleSettings,
        },
        Flow {
            icon: Icon::CloudLock,
            name: copy("WebDAV backup", "WebDAV 备份"),
            direction: both,
            tint: color::MUTED,
            sends: copy(
                "Backups encrypted with your passphrase",
                "用你的口令加密的备份",
            ),
            receives: copy("Backups you choose to restore", "你选择恢复的备份"),
            when: copy(
                "During automatic or manual backup, or restore",
                "自动或手动备份、恢复时",
            ),
            route: Route::BackupSettings,
        },
        Flow {
            icon: Icon::Archive,
            name: copy("Extension Store", "扩展商店"),
            direction: both,
            tint: color::MUTED,
            sends: copy(
                "Public catalog request and the selected package ID and version; no personal data",
                "公开目录请求与所选扩展的 ID 和版本；不发送个人数据",
            ),
            receives: copy(
                "Signed extension catalog and installation packages",
                "签名扩展目录与安装包",
            ),
            when: copy(
                "Only when you refresh the Store or request an installation or update",
                "仅在你刷新商店、请求安装或更新时",
            ),
            route: Route::Extensions,
        },
        Flow {
            icon: Icon::Chart,
            name: copy("Market data", "行情数据"),
            direction: both,
            tint: color::MUTED,
            sends: copy(
                "Listing codes of your holdings and currency pairs",
                "持仓代码与货币对",
            ),
            receives: copy("Closing prices and exchange rates", "收盘价与汇率"),
            when: copy("When valuations refresh", "估值刷新时"),
            route: Route::PricesAndRates(None),
        },
    ]
}

fn flow_card(flow: Flow) -> impl IntoElement {
    let adjust = format!("{} {}", copy("Adjust", "调整"), flow.name);
    let name = flow.name;
    let route = flow.route;
    view()
        .gap_2()
        .child(hairline(0.0))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .style_when(|| font_scale() > 1.2, |s| s.flex_wrap())
                .child(compact::glyph(flow.icon))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_1()
                        .child(text(name).typo(Type::Headline).text_color(color::INK))
                        .child(
                            text(flow.direction)
                                .typo(Type::Caption)
                                .text_color(flow.tint),
                        ),
                )
                .child(
                    Btn::ghost()
                        .size(Size::Small)
                        .label(|| copy("Adjust", "调整").into())
                        .on_press(move || nav::push(route.clone()))
                        .min_h(px(48.0))
                        .accessibility_label(move || Some(adjust.clone().into())),
                ),
        )
        .child(kv(copy("Sends", "发送"), flow.sends))
        .child(kv(copy("Receives", "接收"), flow.receives))
        .child(kv(copy("When", "时机"), flow.when))
}

pub fn data_flow_page() -> NavPage {
    super::settings_connections::connection_page(|| copy("Data flow", "数据流向"),
        view().gap_4()
            .child(card().p(px(space::CARD)).gap_2()
                .child(view().flex_row().items_center().gap_3()
                    .child(icon(Icon::Lock, 20.0, color::INK))
                    .child(text(|| copy("This phone", "这台手机")).typo(Type::Headline).text_color(color::INK)))
                .child(text(|| copy("Ledger, meals, body records, conversations and memories are kept in local SQLite. There is no NaviWealth account, server or sync.", "账本、餐食、身体记录、对话与记忆保存在本机 SQLite 中。没有 NaviWealth 账号、服务器或同步。"))
                    .typo(Type::Subhead).text_color(color::BODY)))
            .child(view().gap_4()
                .children(flows().into_iter().map(flow_card))
                .child(extension_flow())))
}

fn kv(label: &'static str, value: &'static str) -> impl IntoElement {
    view()
        .flex_row()
        .gap_2()
        .items_start()
        .style_when(|| font_scale() > 1.2, |s| s.flex_col().gap_1())
        .child(
            text(label)
                .typo(Type::Caption)
                .text_color(color::MUTED)
                .w(px(64.0)),
        )
        .child(
            text(value)
                .typo(Type::Subhead)
                .text_color(color::BODY)
                .flex_1(),
        )
}

#[cfg(feature = "extensions")]
fn extension_flow() -> Option<AnyElement> {
    use navi_extensions::Permission;
    Some(
        dynamic(|| {
            let installed = crate::data::extensions::installed();
            let external_actions = installed.iter().any(|e| {
                e.enabled
                    && (e.granted.contains(&Permission::ModelCalls)
                        || e.granted.contains(&Permission::ModelTasks)
                        || e.granted.contains(&Permission::SourceTasks)
                        || e.granted.contains(&Permission::AssistantTools))
            });
            let rows = installed
                .into_iter()
                .filter(|e| {
                    e.enabled && crate::data::extensions::dependencies_available(&e.manifest().id)
                })
                .map(|e| {
                    let mut grants: Vec<String> = e
                        .granted
                        .iter()
                        .map(|p| {
                            let label = match p {
                                Permission::ReadPortfolio => copy(
                                    "Current portfolio and account balances",
                                    "当前资产与账户余额",
                                ),
                                Permission::ReadValuationRecords
                                | Permission::ReadAssetHistory
                                | Permission::ReadValuationSnapshots
                                | Permission::ReadHoldingDetails
                                | Permission::ReadAccountDetails
                                | Permission::ReadPortfolioHistory
                                | Permission::ReadRecords
                                | Permission::ReadReview
                                | Permission::ReadToday
                                | Permission::ManageGarmin
                                | Permission::ObserveEvents
                                | Permission::PublishServices
                                | Permission::ModelTasks
                                | Permission::FileTasks
                                | Permission::SourceTasks
                                | Permission::ProposeRecords => {
                                    return crate::pages::extensions_page::permission_description(
                                        e.manifest(),
                                        *p,
                                    )
                                    .replace('\n', ": ");
                                }
                                Permission::ReadFinance => {
                                    copy("Recent CNY transactions", "近期人民币交易")
                                }
                                Permission::PublishFacts => {
                                    copy("Publish Review facts", "发布回顾事实")
                                }
                                Permission::WriteEvents => {
                                    copy("Add own event records", "新增自有事件记录")
                                }
                                Permission::ReadHealth => {
                                    copy("Recent Garmin sleep summaries", "近期 Garmin 睡眠摘要")
                                }
                                Permission::ReadHealthSeries => {
                                    copy("Granted recent health series", "授权的近期健康序列")
                                }
                                Permission::ReadHealthRecords => {
                                    copy("Owner-selected health record", "你打开的健康记录")
                                }
                                Permission::ImportHook => {
                                    copy("Recently committed statement rows", "近期已确认账单行")
                                }
                                Permission::EnrichStatement => {
                                    copy("Owner-selected statement row", "你选择的账单行")
                                }
                                Permission::AssistantTools => {
                                    copy("Read-only assistant tool results", "只读对话工具结果")
                                }
                                Permission::ModelCalls => copy(
                                    "Owner-approved event model review",
                                    "你授权的事件模型解读",
                                ),
                                Permission::ReadHoldings => {
                                    copy("Selected holding position", "当前持仓详情")
                                }
                                Permission::ImportFile => {
                                    copy("Owner-picked statement files", "你选择的账单文件")
                                }
                            };
                            label.to_owned()
                        })
                        .collect();
                    for pair in crate::data::extensions::outgoing_pairs(&e.manifest().id)
                        .into_iter()
                        .filter(|pair| pair.granted)
                    {
                        let name = crate::data::extensions::get(&pair.dependency.provider)
                            .map(|ext| ext.manifest().name.clone())
                            .unwrap_or(pair.dependency.provider);
                        let services = pair
                            .dependency
                            .services
                            .iter()
                            .map(|service| format!("{} v{}", service.id, service.version))
                            .collect::<Vec<_>>();
                        grants.push(if services.is_empty() {
                            format!("{} {name}", copy("Shared read from", "共享读取自"))
                        } else {
                            format!(
                                "{} {name} · {}",
                                copy("Shared service from", "共享服务来自"),
                                services.join(", ")
                            )
                        });
                    }
                    (
                        e.manifest().name.clone(),
                        if grants.is_empty() {
                            copy("Own storage only", "仅自有存储").to_owned()
                        } else {
                            grants.join(" · ")
                        },
                    )
                })
                .collect::<Vec<_>>();
            view()
                .gap_2()
                .child(hairline(0.0))
                .child(
                    row_button(|| nav::push(Route::Extensions))
                        .px_0()
                        .gap_2()
                        .min_h(px(44.0))
                        .child(icon(Icon::Bolt, 18.0, color::MUTED))
                        .child(
                            text(if external_actions {
                                copy(
                                    "Extensions · local and approved external actions",
                                    "扩展 · 本机与已授权外部操作",
                                )
                            } else {
                                copy("Extensions · local only", "扩展 · 仅本机")
                            })
                            .typo(Type::Headline)
                            .text_color(color::INK)
                            .flex_1(),
                        )
                        .child(icon(Icon::ChevronRight, 15.0, color::MUTED)),
                )
                .child(if rows.is_empty() {
                    text(|| copy("No extensions running", "没有运行中的扩展"))
                        .typo(Type::Subhead)
                        .text_color(color::MUTED)
                        .into_element()
                } else {
                    view()
                        .gap_2()
                        .children(rows.into_iter().enumerate().map(|(index, (name, grants))| {
                            view()
                                .gap_1()
                                .children((index > 0).then(|| hairline(0.0)))
                                .child(text(name).typo(Type::Subhead).text_color(color::INK))
                                .child(text(grants).typo(Type::Caption).text_color(color::MUTED))
                        }))
                        .into_element()
                })
                .into_element()
        })
        .into_element(),
    )
}

#[cfg(not(feature = "extensions"))]
fn extension_flow() -> Option<AnyElement> {
    None
}
