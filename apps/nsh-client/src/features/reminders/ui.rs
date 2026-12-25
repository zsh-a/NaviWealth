//! The card in the conversation, ready-made offers, and a read-only list.
//! Nothing here is a form: wording goes through the conversation.
use super::{
    Data, Due, Reminder, Rule, State, all, changed, finish, history, past, remove, rule, set_state,
    upcoming,
};
use crate::{
    features::assistant::{self, studio, studio::CardReceipt as Receipt},
    i18n::catalog::copy,
    infrastructure::{clock, database as db, tasks},
    ui::{
        Btn, Icon, IconBtn, Size, Type, Typo,
        button::suggestion_chip,
        color, icon,
        sheet::{self, SheetMode},
        surface,
        toast::show_toast,
    },
};
use jiff::civil::DateTime;
use navi_finance::{
    account::{AccountKind, defaults},
    holdings::Security,
};
use nsh_core::prelude::*;
use rule::{Condition, Flow, Kind, Measure, Op, Period, Value, When, time_of};
use std::rc::Rc;

#[derive(Clone, Default, PartialEq)]
struct Sheet(bool);
/// The page object the owner opened the conversation from, for its offers.
#[derive(Clone, Default, PartialEq)]
struct Offers(Vec<Rule>);

/// Today's unanswered reminders, in full and answerable in place.
pub(crate) fn due(rows: Memo<Vec<Due>>, limit: Memo<usize>) -> impl IntoElement {
    dynamic(move || {
        view().children(rows.get().into_iter().take(limit.get()).map(|due| {
            let title = due.title.clone();
            let text_line = due.text.clone();
            view()
                .test_id("today-reminder")
                .flex_row()
                .items_center()
                .child(
                    surface::row_button(open)
                        .flex_1()
                        .min_w(px(0.))
                        .min_h(px(56.))
                        .px_0()
                        .gap_2()
                        .child(icon(Icon::Bell, 18., color::accent_ink()))
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.))
                                .child(text(title).typo(Type::Callout).text_color(color::ink()))
                                .child((!text_line.is_empty()).then(|| {
                                    text(text_line)
                                        .typo(Type::Subhead)
                                        .tabular_nums()
                                        .text_color(color::muted())
                                })),
                        ),
                )
                .child(
                    IconBtn::new(Icon::Check, || copy("Mark as done", "标为完成").into()).on_press(
                        move || {
                            if let Err(error) = finish(&due) {
                                show_toast(error, None);
                            }
                        },
                    ),
                )
        }))
    })
}

pub(crate) fn open() {
    global::<Sheet>().set(Sheet(true));
}

fn when_label(at: DateTime) -> String {
    let today = clock::today().0;
    let time = format!("{:02}:{:02}", at.hour(), at.minute());
    if at.date() == today {
        format!("{} {time}", copy("Today", "今天"))
    } else if today.tomorrow().is_ok_and(|d| d == at.date()) {
        format!("{} {time}", copy("Tomorrow", "明天"))
    } else {
        format!("{} {time}", rule::day_label(at.date()))
    }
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

fn preview(rule: Rule) {
    match studio::offer_reminder(rule) {
        Ok(()) => crate::shell::nav::push(crate::shell::nav::Route::Assistant),
        Err(reason) => show_toast(reason, None),
    }
}

pub(crate) fn goal_action(goal: &crate::features::goals::Goal) -> impl IntoElement + use<> {
    let id = goal.id.clone();
    let title = goal.plan.label().chars().take(40).collect::<String>();
    dynamic(move || {
        let id = id.clone();
        let title = title.clone();
        let exists = all()
            .iter()
            .any(|r| r.state != State::Done && r.rule.goal_id() == Some(&id));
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
            .disabled(assistant::busy)
            .on_press(move || {
                if exists {
                    open()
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

pub(crate) fn meal_action(meal: navi_extensions::TodayMeal) -> impl IntoElement {
    use navi_extensions::TodayMeal::*;
    use navi_health::meal::MealSlot;
    let (slot, title, hour) = match meal {
        Breakfast => (MealSlot::Breakfast, copy("Log breakfast", "记一下早餐"), 10),
        Lunch => (MealSlot::Lunch, copy("Log lunch", "记一下午餐"), 14),
        Dinner => (MealSlot::Dinner, copy("Log dinner", "记一下晚餐"), 21),
    };
    Btn::link()
        .label(|| copy("Daily reminder", "每天提醒").into())
        .disabled(assistant::busy)
        .on_press(move || {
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
        })
        .test_id("remind-missing-meal")
}

fn holding_offers(security: &Security) -> Vec<Rule> {
    let id = || security.id.clone();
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

fn ask(rules: Vec<Rule>, prefill: String, lens: studio::Lens) -> Result<(), String> {
    assistant::ui::ask_context(prefill, lens)?;
    global::<Offers>().set(Offers(rules));
    Ok(())
}
fn ask_general() {
    global::<Sheet>().set(Sheet(false));
    let lens = studio::Lens::object("reminders", copy("Reminders", "提醒").into(), String::new());
    if let Err(reason) = ask(
        untracked(general_offers),
        copy("Remind me ", "提醒我").into(),
        lens,
    ) {
        show_toast(reason, None);
    }
}
pub(crate) fn ask_holding(security: &Security) -> Result<(), String> {
    ask(
        holding_offers(security),
        copy("Remind me when it ", "提醒我，当它").into(),
        studio::Lens::object("holding", security.name.clone(), security.id.clone()),
    )
}
fn ask_change(row: &Reminder) {
    global::<Sheet>().set(Sheet(false));
    let lens = studio::Lens::object("reminder", row.rule.heading(), row.id.clone());
    if let Err(reason) = ask(
        Vec::new(),
        copy("Change this reminder: ", "把这条提醒改成").into(),
        lens,
    ) {
        show_toast(reason, None);
    }
}

/// Ready-made choices under an opened conversation. They need no model.
pub(crate) fn offers(error: Signal<Option<String>>) -> impl IntoElement {
    let offers = global::<Offers>();
    cleanup(move || {
        if offers.with_untracked(|o| !o.0.is_empty()) {
            offers.set(Offers::default());
        }
    });
    when(
        move || offers.with(|o| !o.0.is_empty()) && !assistant::busy(),
        move || {
            view().flex_row().flex_wrap().gap_2().children(
                offers
                    .get()
                    .0
                    .into_iter()
                    .enumerate()
                    .map(move |(index, rule)| {
                        let label: SharedString = rule.heading().into();
                        suggestion_chip(
                            move || label.clone(),
                            || false,
                            move || match studio::offer_reminder(rule.clone()) {
                                Ok(()) => {
                                    // The unsent opening words belonged to the choice just made.
                                    let _ = assistant::set_composer(String::new());
                                    offers.set(Offers::default());
                                }
                                Err(reason) => error.set(Some(reason)),
                            },
                        )
                        .test_id(&format!("reminder-offer-{index}"))
                    }),
            )
        },
    )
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
        (0, _) if zh => format!("过去 {} 天不会触发", past.days),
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
            format!("；{} 次缺少数据", past.unknown)
        } else {
            format!("; {} checks lacked data", past.unknown)
        });
    }
    Some(said)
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
        // Live figures: the card is a question about now, not a stored claim.
        let rule = row.rule.clone();
        body = body.child(dynamic(move || {
            let data = Data::capture();
            let met = rule.when.time().is_none()
                && rule
                    .condition
                    .as_ref()
                    .is_some_and(|c| data.holds(c, data.now) == Ok(true));
            view()
                .gap_1()
                .children(
                    data.facts(&rule, data.now)
                        .into_iter()
                        .map(|(label, value)| {
                            line(format!("{}{label} {value}", copy("Now: ", "目前：")))
                        }),
                )
                .child(past_line(&rule, &data).map(line))
                .child(met.then(|| {
                    line(copy(
                        "Already true. It will speak the next time this happens.",
                        "现在已经满足，下次重新满足时才提醒。",
                    ))
                }))
        }));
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
        State::On => match upcoming(&row.id) {
            Some(at) => format!("{} {}", copy("Next", "下次"), when_label(at)),
            None => copy("Watching", "留意中").into(),
        },
    }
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

fn item(row: Reminder, data: &Data, opened: Signal<Option<String>>) -> impl IntoElement {
    let id = stored(row.id.clone());
    let expanded = move || opened.with(|o| o.as_deref() == Some(id.get().as_str()));
    let facts = data.facts(&row.rule, data.now);
    let past = history(&row.id);
    let status = status(&row);
    let heading = row.rule.heading();
    let sentence = row.rule.sentence();
    let row = stored(row);
    surface::card()
        .child(
            surface::row_button(move || {
                let next = (!expanded()).then(|| id.get());
                opened.set(next);
            })
            .test_id("reminder-row")
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.))
                    .gap_1()
                    .child(text(heading).typo(Type::Headline).text_color(color::ink()))
                    .child(line(sentence))
                    .children(
                        facts
                            .into_iter()
                            .map(|(label, value)| line(format!("{label} {value}"))),
                    )
                    .child(
                        text(status)
                            .typo(Type::Caption)
                            .text_color(color::accent_ink()),
                    ),
            ),
        )
        .child(when(expanded, move || {
            let current = row.get();
            let paused = current.state == State::Paused;
            view()
                .px_3()
                .pb_3()
                .gap_2()
                .children(past.iter().map(|event| {
                    let said = match event.state.as_str() {
                        "done" => copy("Done", "已完成"),
                        "missed" => copy("Missed while the phone was off", "关机时错过"),
                        _ => copy("Reminded", "已提醒"),
                    };
                    let detail = if event.text.is_empty() {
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
                                .on_press(move || ask_change(&row.get())),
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

pub(crate) fn host() -> impl IntoElement {
    on_host_event("reminders.open", |_| open());
    super::watch();
    let state = global::<Sheet>();
    sheet::retained_after_close(
        move || state.get().0.then_some(()),
        move |()| {
            let close = move || state.set(Sheet(false));
            let opened = signal(None::<String>);
            sheet::task_sheet(
                move || state.with(|s| s.0),
                close,
                || SheetMode::Detail,
                sheet::step_header(|| copy("Reminders", "提醒").into(), || false, close),
                dynamic(move || {
                    let rows = all();
                    if rows.is_empty() {
                        return view()
                            .items_center()
                            .gap_2()
                            .py_4()
                            .child(icon(Icon::Bell, 28., color::muted()))
                            .child(line(copy(
                                "Say it in your own words, such as “remind me on the 8th to repay the card”.",
                                "用一句话告诉助手就行，比如“每月 8 号提醒我还信用卡”。",
                            )))
                            .into_element();
                    }
                    let data = Data::capture();
                    view()
                        .gap_3()
                        .child(delivery())
                        .children(rows.into_iter().map(|row| item(row, &data, opened)))
                        .into_element()
                }),
                Btn::primary()
                    .label(|| copy("New reminder", "新提醒").into())
                    .on_press(ask_general)
                    .test_id("reminder-new"),
            )
            .into_element()
        },
        || {},
    )
}
