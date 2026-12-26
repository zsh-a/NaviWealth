//! Saved reminders, local templates and the assistant's confirmation card.
mod local;
use super::{
    Data, Due, Reminder, Rule, State, all, changed, history, past, remove, rule, set_completed,
    set_state, upcoming,
};
use crate::{
    features::assistant::{self, studio, studio::CardReceipt as Receipt},
    i18n::catalog::copy,
    infrastructure::{clock, database as db, tasks},
    ui::{
        Btn, Icon, Size, Type, Typo,
        button::suggestion_chip,
        color, icon,
        sheet::{self, SheetMode},
        surface,
        toast::show_toast,
    },
};
use jiff::civil::DateTime;
use local::{edit, preview};
pub(crate) use local::{holding, host, open};
use navi_finance::{
    account::{AccountKind, defaults},
    holdings::Security,
};
use nsh_core::prelude::*;
use rule::{Condition, Flow, Kind, Measure, Op, Period, Value, When, time_of};
use std::rc::Rc;

/// Navigate by the confirmed rule, never by a guess from its title.
pub(crate) fn follow(due: &Due) {
    use crate::shell::nav::{self, RecordFocus, Route};
    use navi_health::meal::Day;
    let day = Day(due.at.date());
    if let Some(slot) = due.rule.meal_gap() {
        return assistant::ui::log_meal(day, slot);
    }
    match &due.rule.condition {
        Some(Condition::Goal { goal_id }) => crate::features::goals::ui::open(goal_id.clone()),
        Some(Condition::Compare { value, .. }) => match value {
            Value::DaysSince {
                record: Kind::Weight,
            } => crate::features::health::ui::today::log_weight(),
            Value::Balance { account } | Value::Repayment { account } => {
                nav::push(Route::Account(account.to_string()))
            }
            Value::Price { security }
            | Value::PriceChange { security, .. }
            | Value::CostChange { security }
            | Value::Share { security } => nav::push(Route::Holding(security.clone())),
            Value::Income(Flow {
                period: Period::Today,
                ..
            })
            | Value::Spending(Flow {
                period: Period::Today,
                ..
            }) => nav::open_records_day(day, RecordFocus::Transaction),
            Value::BudgetUsed {} => nav::select(nav::Tab::Review),
            _ => local::focus(due.id.clone()),
        },
        _ => local::focus(due.id.clone()),
    }
}

pub(crate) fn complete(due: Due) {
    if let Err(error) = set_completed(&due, true) {
        show_toast(error, None);
        return;
    }
    crate::ui::toast::show_success(
        copy("Reminder marked done", "已处理本次提醒"),
        Some((
            copy("Undo", "撤销").into(),
            Rc::new(move || {
                if let Err(error) = set_completed(&due, false) {
                    show_toast(error, None);
                }
            }),
        )),
    );
}

fn relative_day(day: jiff::civil::Date) -> String {
    let today = clock::today().0;
    if day == today {
        copy("Today", "今天").into()
    } else if today.tomorrow().is_ok_and(|d| d == day) {
        copy("Tomorrow", "明天").into()
    } else {
        rule::day_label(day)
    }
}

fn when_label(at: DateTime) -> String {
    format!("{} {}", relative_day(at.date()), rule::hhmm(at.time()))
}

fn compare(value: Value, op: Op, than: &str) -> Condition {
    Condition::Compare {
        value,
        op,
        than: than.into(),
    }
}
fn offer(title: &str, when: When, condition: Condition) -> Rule {
    Rule {
        title: title.into(),
        when,
        condition: Some(condition),
        once: false,
        until: None,
        silent: false,
    }
}

pub(crate) fn goal_action(goal: &crate::features::goals::Goal) -> impl IntoElement + use<> {
    let id = goal.id.clone();
    let title = goal.plan.label().chars().take(40).collect::<String>();
    dynamic(move || {
        let id = id.clone();
        let title = title.clone();
        let existing = all()
            .into_iter()
            .find(|r| r.state != State::Done && r.rule.goal_id() == Some(&id));
        let exists = existing.is_some();
        Btn::link()
            .icon(Icon::Bell)
            .label(move || {
                if exists {
                    copy("Manage reminder", "管理提醒")
                } else {
                    copy("Set a reminder", "设置提醒")
                }
                .into()
            })
            .on_press(move || {
                if let Some(row) = &existing {
                    local::focus(row.id.clone())
                } else {
                    preview(offer(
                        &title,
                        When::Daily {
                            time: time_of(21, 0),
                        },
                        Condition::Goal {
                            goal_id: id.clone(),
                        },
                    ));
                }
            })
            .test_id("goal-reminder")
    })
}

pub(crate) fn remind_meal(meal: navi_extensions::TodayMeal) {
    use navi_extensions::TodayMeal::*;
    use navi_health::meal::MealSlot;
    let (slot, title, hour) = match meal {
        Breakfast => (MealSlot::Breakfast, copy("Log breakfast", "记一下早餐"), 10),
        Lunch => (MealSlot::Lunch, copy("Log lunch", "记一下午餐"), 14),
        Dinner => (MealSlot::Dinner, copy("Log dinner", "记一下晚餐"), 21),
    };
    preview(offer(
        title,
        When::Daily {
            time: time_of(hour, 30),
        },
        compare(
            Value::Meals {
                period: Period::Today,
                slot: Some(slot),
            },
            Op::Eq,
            "0",
        ),
    ));
}

/// Follow the plan rather than copying its amount or fixed day of month.
pub(crate) fn repayment(account: navi_finance::account::Account) {
    let condition = compare(
        Value::Repayment {
            account: account.clone(),
        },
        Op::Gt,
        "0",
    );
    if let Some(existing) = all()
        .into_iter()
        .find(|r| r.rule.condition.as_ref() == Some(&condition))
    {
        local::focus(existing.id);
        return;
    }
    let title = format!("{}{}", copy("Repay ", "还"), account.name())
        .chars()
        .take(40)
        .collect::<String>();
    preview(offer(
        &title,
        When::Daily {
            time: time_of(9, 0),
        },
        condition,
    ));
}

fn holding_offers(security: &str) -> Vec<Rule> {
    let id = || security.to_owned();
    vec![
        offer(
            copy("5% below cost", "比成本低 5%"),
            When::Change {},
            compare(Value::CostChange { security: id() }, Op::Lte, "-5"),
        ),
        offer(
            copy("Moved 5% down in a week", "一周跌了 5%"),
            When::Change {},
            compare(
                Value::PriceChange {
                    security: id(),
                    days: 7,
                },
                Op::Lte,
                "-5",
            ),
        ),
        offer(
            copy("Above 20% of the portfolio", "仓位超过两成"),
            When::Change {},
            compare(Value::Share { security: id() }, Op::Gt, "20"),
        ),
    ]
}

/// Offers that this owner's records can already answer.
fn general_offers() -> Vec<Rule> {
    use crate::features::finance::ledger;
    let mut rows = Vec::new();
    if let Some(card) = ledger::active_accounts()
        .into_iter()
        .find(|a| a.kind() == AccountKind::Liabilities)
    {
        rows.push(offer(
            &format!("{}{}", copy("Repay ", "还"), card.name())
                .chars()
                .take(40)
                .collect::<String>(),
            When::Monthly {
                day: 8,
                time: time_of(9, 0),
            },
            compare(Value::Balance { account: card }, Op::Ne, "0"),
        ));
    }
    rows.push(offer(
        copy("Log dinner", "记一下晚饭"),
        When::Daily {
            time: time_of(21, 0),
        },
        compare(
            Value::Meals {
                period: Period::Today,
                slot: Some(navi_health::meal::MealSlot::Dinner),
            },
            Op::Eq,
            "0",
        ),
    ));
    if crate::features::health::weights::has_any_data() {
        rows.push(offer(
            copy("Time to weigh in", "该称体重了"),
            When::Daily {
                time: time_of(8, 0),
            },
            compare(
                Value::DaysSince {
                    record: Kind::Weight,
                },
                Op::Gte,
                "3",
            ),
        ));
    }
    if ledger::monthly_budget().is_some_and(|b| b > 0) {
        rows.push(offer(
            copy("Budget is running low", "预算快用完了"),
            When::Change {},
            compare(Value::BudgetUsed {}, Op::Gte, "80"),
        ));
    }
    rows.push(offer(
        copy("Salary arrived", "工资到账"),
        When::Change {},
        compare(
            Value::Income(Flow {
                measure: Measure::Sum,
                period: Period::Today,
                currency: navi_finance::currency::Currency::CNY,
                category: Some(defaults::income("工资")),
                payee: None,
                delivery: false,
            }),
            Op::Gt,
            "0",
        ),
    ));
    rows.truncate(4);
    rows
}

fn line(content: impl Into<SharedString>) -> impl IntoElement {
    text(content.into())
        .typo(Type::Subhead)
        .text_color(color::muted())
}

fn past_line(rule: &Rule, data: &Data) -> Option<String> {
    let past = past(rule, data)?;
    if past.known == 0 {
        return None;
    }
    let zh = crate::i18n::catalog::is_zh();
    let mut said = match (past.times, past.last) {
        (0, _) if zh => format!("按过去 {} 天的记录推算，不会提醒", past.days),
        (0, _) => format!("Would not have fired in the past {} days", past.days),
        (n, Some(last)) if zh => {
            format!(
                "过去 {} 天会提醒 {n} 次，最近是 {}",
                past.days,
                rule::day_label(last)
            )
        }
        (n, last) => format!(
            "Would have fired {n} times in the past {} days, last on {}",
            past.days,
            last.map(rule::day_label).unwrap_or_default()
        ),
    };
    if past.unknown > 0 {
        said.push_str(&if zh {
            format!("；有 {} 次数据不足", past.unknown)
        } else {
            format!("; {} checks lacked data", past.unknown)
        });
    }
    Some(said)
}

/// A live check, shared by local previews and pending (never historical) cards.
fn facts(rule: &Rule) -> View {
    let data = Data::capture();
    let met = rule.when.time().is_none()
        && rule
            .condition
            .as_ref()
            .is_some_and(|c| data.holds(c, data.now) == Ok(true));
    view()
        .gap_1()
        .children(
            data.facts(rule, data.now)
                .into_iter()
                .map(|(label, value)| line(format!("{}{label} {value}", copy("Now: ", "目前：")))),
        )
        .child(past_line(rule, &data).map(line))
        .child(met.then(|| {
            line(copy(
                "Already true. It will speak the next time this happens.",
                "现在已经满足，下次重新满足时才提醒。",
            ))
        }))
}

pub(crate) fn card(id: String, card: studio::ReminderCard, historical: bool) -> impl IntoElement {
    let pending = card.receipt == Receipt::Pending && !historical;
    let undo = card.receipt == Receipt::Completed && !historical;
    let error = signal(None::<String>);
    let row = card.after.as_ref().or(card.before.as_ref()).cloned();
    let Some(row) = row else {
        return view().into_element();
    };
    let removing = card.after.is_none();
    let paused = row.state == State::Paused;
    let decide = {
        let id = id.clone();
        Rc::new(
            move |next: Receipt| match studio::decide_reminder(&id, next) {
                Ok(()) => {
                    if next == Receipt::Completed {
                        crate::ui::haptics::outcome(true);
                    }
                    true
                }
                Err(reason) => {
                    error.set(Some(reason));
                    false
                }
            },
        )
    };
    let mut body = surface::card()
        .p_3()
        .gap_2()
        .child(
            text(row.rule.heading())
                .typo(Type::Headline)
                .text_color(color::ink()),
        )
        .child(
            text(row.rule.sentence())
                .typo(Type::Body)
                .text_color(color::body()),
        );
    if paused {
        body = body.child(line(row.resume_on.map_or_else(
            || copy("Paused until you resume it", "暂停，直到你恢复").to_owned(),
            |d| format!("{} {}", copy("Resumes on", "恢复日期"), rule::day_label(d)),
        )));
    } else if pending && !removing {
        let rule = row.rule.clone();
        body = body.child(dynamic(move || facts(&rule)));
    }
    if pending && !removing && !paused {
        let tweak_id = id.clone();
        body = body.child(
            view().flex_row().flex_wrap().gap_2().children(
                row.rule
                    .tweaks()
                    .into_iter()
                    .enumerate()
                    .map(move |(index, (label, rule))| {
                        let id = tweak_id.clone();
                        let label: SharedString = label.into();
                        suggestion_chip(
                            move || label.clone(),
                            || false,
                            move || {
                                if let Err(reason) = studio::adjust_reminder(&id, rule.clone()) {
                                    error.set(Some(reason));
                                }
                            },
                        )
                        .test_id(&format!("reminder-tweak-{index}"))
                    }),
            ),
        );
    }
    body = body.child(dynamic(move || {
        error
            .get()
            .map(|reason| text(reason).typo(Type::Body).text_color(color::danger()))
    }));
    if pending {
        let confirm = decide.clone();
        let rings = !removing && !paused && !row.rule.silent;
        let label = if removing {
            copy("Remove", "删除")
        } else if paused {
            copy("Pause", "暂停")
        } else {
            copy("Turn on", "开启")
        };
        body = body.child(
            view()
                .flex_row()
                .gap_2()
                .child(
                    Btn::primary()
                        .size(Size::Small)
                        .label(move || label.into())
                        .disabled(assistant::busy)
                        .on_press(move || {
                            if confirm(Receipt::Completed) && rings {
                                request_permission();
                            }
                        })
                        .test_id("reminder-confirm"),
                )
                .child(
                    Btn::ghost()
                        .size(Size::Small)
                        .label(|| copy("Not now", "先不用").into())
                        .disabled(assistant::busy)
                        .on_press(move || {
                            decide(Receipt::Dismissed);
                        }),
                ),
        );
    } else if undo {
        body = body.child(
            view()
                .flex_row()
                .gap_2()
                .child(
                    Btn::ghost()
                        .size(Size::Small)
                        .label(|| copy("Undo", "撤销").into())
                        .disabled(assistant::busy)
                        .on_press(move || {
                            decide(Receipt::Undone);
                        }),
                )
                .child(
                    Btn::ghost()
                        .size(Size::Small)
                        .label(|| copy("All reminders", "全部提醒").into())
                        .on_press(open),
                ),
        );
    } else if card.receipt == Receipt::Undone {
        body = body.child(line(copy("Undone", "已撤销")));
    }
    body.into_element()
}

fn request_permission() {
    tasks::spawn_app(async {
        let _ = host_call("reminders.request", serde_json::Value::Null).await;
    });
}

fn status(row: &Reminder) -> String {
    match row.state {
        State::Done => copy("Finished", "已结束").into(),
        State::Paused => row.resume_on.map_or_else(
            || copy("Paused", "已暂停").into(),
            |d| format!("{} {}", copy("Paused until", "暂停到"), rule::day_label(d)),
        ),
        State::On if matches!(row.rule.when, When::Change {}) => copy("Watching", "监测中").into(),
        State::On => row.rule.when.label(),
    }
}

/// The time is already visible next to the date or cadence. Preserve the
/// trigger and the end date, including for rules with an owner-given name.
fn condition_text(rule: &Rule) -> Option<String> {
    let mut lines = Vec::new();
    if let Some(condition) = &rule.condition
        && !rule.title.trim().is_empty()
    {
        let label = condition.label();
        let text = if let Some(slot) = rule.meal_gap()
            && crate::i18n::catalog::is_zh()
        {
            let name = crate::features::health::meal_labels::slot_name(crate::i18n::s(), slot);
            format!("当天还没记录{name}时提醒")
        } else if matches!(rule.when, When::Change {}) {
            format!("{}{label}", copy("As soon as ", "一旦"))
        } else if crate::i18n::catalog::is_zh() {
            format!("{label}时提醒")
        } else {
            format!("If {label}")
        };
        lines.push(text);
    }
    if let Some(day) = rule.until {
        lines.push(format!(
            "{}{}",
            copy("Until ", "截至 "),
            rule::day_label(day)
        ));
    }
    (!lines.is_empty()).then(|| lines.join(" · "))
}

fn delete(row: &Reminder) {
    let before = row.clone();
    if !matches!(db::with(|c| remove(c, &row.id)), Some(Ok(1))) {
        crate::ui::feedback::show_storage_error("reminder");
        return;
    }
    changed();
    show_toast(
        copy("Reminder removed", "提醒已删除"),
        Some((
            copy("Undo", "撤销").into(),
            Rc::new(move || {
                let data = untracked(Data::capture);
                if matches!(db::with(|c| super::put(c, &before, &data)), Some(Ok(()))) {
                    changed();
                }
            }),
        )),
    );
}

fn item(row: Reminder, opened: Signal<Option<String>>) -> impl IntoElement {
    let id = stored(row.id.clone());
    let expanded = move || opened.with(|o| id.with(|id| o.as_ref() == Some(id)));
    let status = status(&row);
    let heading = row.rule.heading();
    let stack = move || window().width.0 / font_scale() < 350.;
    let row = stored(row);
    view()
        .child(
            surface::row_button(move || {
                opened.set((!expanded()).then(|| id.get()));
            })
            .px_0()
            .test_id("reminder-row")
            .expanded(move || Some(expanded()))
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.))
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .style_when(stack, |s| s.flex_col().items_stretch().gap_1())
                    .child(
                        text(heading)
                            .typo(Type::Callout)
                            .text_color(color::ink())
                            .style_when(move || !stack(), |s| s.flex_1()),
                    )
                    .child(
                        text(status)
                            .typo(Type::Subhead)
                            .tabular_nums()
                            .text_color(color::muted())
                            .style_when(move || !stack(), |s| s.max_w(relative(0.48))),
                    ),
            )
            .child(dynamic(move || {
                icon(
                    if expanded() {
                        Icon::ChevronDown
                    } else {
                        Icon::ChevronRight
                    },
                    15.,
                    color::muted(),
                )
            })),
        )
        .child(when(expanded, move || {
            let current = row.get();
            let paused = current.state == State::Paused;
            let rule = &current.rule;
            let mut meta = Vec::new();
            if current.state != State::On {
                meta.push(rule.when.label());
            }
            if let Some(detail) = condition_text(rule) {
                meta.push(detail);
            }
            if rule.once {
                meta.push(copy("Only once", "只提醒一次").into());
            }
            if rule.silent {
                meta.push(copy("In app only", "仅应用内").into());
            }
            let data = Data::capture();
            let readings = data
                .facts(rule, data.now)
                .into_iter()
                .map(|(label, value)| format!("{label} {value}"))
                .collect::<Vec<_>>()
                .join(" · ");
            let next = upcoming(&current.id)
                .filter(|_| current.state == State::On && !matches!(rule.when, When::Once { .. }))
                .map(|at| {
                    // The schedule in the row already names the usual time.
                    let date = if rule.when.time() == Some(at.time()) {
                        relative_day(at.date())
                    } else {
                        when_label(at)
                    };
                    format!("{}{date}", copy("Next reminder: ", "下次提醒："))
                });
            view()
                .pb_2()
                .gap_2()
                .child((!meta.is_empty()).then(|| line(meta.join(" · "))))
                .child(
                    (!readings.is_empty())
                        .then(|| line(format!("{}{readings}", copy("Now: ", "目前：")))),
                )
                .child(next.map(line))
                .children(history(&current.id).into_iter().map(|event| {
                    let said = match event.state.as_str() {
                        "done" => copy("Done", "已完成"),
                        "missed" => copy("Missed while the phone was off", "关机时错过"),
                        _ => copy("Reminded", "已提醒"),
                    };
                    let detail = if event.text.is_empty() || event.text == readings {
                        String::new()
                    } else {
                        format!(" · {}", event.text)
                    };
                    line(format!("{} {said}{detail}", when_label(event.at)))
                }))
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Btn::tonal()
                                .size(Size::Small)
                                .label(|| copy("Change", "修改").into())
                                .on_press(move || edit(row.get())),
                        )
                        .child((current.state != State::Done).then(|| {
                            Btn::ghost()
                                .size(Size::Small)
                                .label(move || {
                                    if paused {
                                        copy("Resume", "恢复")
                                    } else {
                                        copy("Pause", "暂停")
                                    }
                                    .into()
                                })
                                .on_press(move || {
                                    set_state(
                                        &row.get().id,
                                        if paused { State::On } else { State::Paused },
                                    );
                                })
                        }))
                        .child(
                            Btn::ghost()
                                .size(Size::Small)
                                .label(|| copy("Remove", "删除").into())
                                .on_press(move || delete(&row.get())),
                        ),
                )
        }))
}

/// What the phone's settings do to delivery. Desktop has no such host.
fn delivery() -> impl IntoElement {
    let problem = signal(None::<&'static str>);
    effect(move || {
        if lifecycle() != nsh_core::platform::Lifecycle::Active {
            return;
        }
        spawn(async move {
            let Ok(status) = host_call("reminders.status", serde_json::Value::Null).await else {
                return;
            };
            let off = |key: &str| status[key].as_bool() == Some(false);
            let _ = problem.try_set(if off("allowed") {
                Some(copy(
                    "Notifications are off. Tap to allow them.",
                    "系统通知未开启，点这里允许。",
                ))
            } else if off("exact") {
                Some(copy(
                    "Reminders may arrive late. Tap to allow exact times.",
                    "提醒可能晚到几分钟，点这里允许准点提醒。",
                ))
            } else {
                None
            });
        });
    });
    dynamic(move || {
        problem.get().map(|label| {
            Btn::ghost()
                .size(Size::Small)
                .label(move || label.into())
                .on_press(|| {
                    tasks::spawn_app(async {
                        let _ = host_call("reminders.settings", serde_json::Value::Null).await;
                    })
                })
        })
    })
}
