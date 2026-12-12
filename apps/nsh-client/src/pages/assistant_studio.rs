//! Local reports use native journal typography and disclose their exact rows.
//! No model request is started by a selection, drill-down, or saved routine.
use super::{DisplayRow, copy, report, work};
use crate::{
    data::{assistant, assistant_store::Memory, clock},
    i18n::s,
    nav::{self, Route},
    ui::{
        Btn, Icon, IconBtn, Size, Type, Typo, color,
        field::{field, text_input},
        icon,
        surface::{hairline, row_button},
        toast::show_toast,
    },
};
use navi_finance::currency::Currency;
use nsh_base::alert_dialog;
use nsh_core::{element::NavPage, prelude::*};
use serde_json::json;
use work::{Dimension, Exhibit, Plan, Report, Request, Total};

pub(super) fn open() {
    dismiss_keyboard();
    nav::push(Route::AssistantStudio);
}
fn show(result: Result<(), String>) {
    if let Err(reason) = result {
        show_toast(reason, None);
    }
}
fn finish(result: Result<(), String>) {
    match result {
        Ok(()) => {
            dismiss_keyboard();
            nav::pop();
        }
        Err(e) => show_toast(e, None),
    }
}
fn action(title: String, press: impl Fn() + 'static) -> impl IntoElement {
    Btn::ghost()
        .size(Size::Small)
        .label(move || title.clone().into())
        .on_press(press)
        .min_h(px(48.))
}
fn heading(label: &'static str) -> impl IntoElement {
    text(label).typo(Type::Headline).text_color(color::ink())
}
fn note(label: String) -> impl IntoElement {
    text(label)
        .typo(Type::Caption)
        .text_color(color::muted())
        .tabular_nums()
}
fn choice(
    label: String,
    chosen: impl Fn() -> bool + Copy + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    row_button(press)
        .px_0()
        .min_h(px(48.))
        .child(
            text(label)
                .typo(Type::Body)
                .text_color(color::ink())
                .flex_1()
                .min_w(px(0.)),
        )
        .child(dynamic(move || {
            if chosen() {
                icon(Icon::Check, 18., color::accent_ink())
            } else {
                icon(Icon::Minus, 18., color::muted())
            }
        }))
}
pub(super) fn context_bar(error: Signal<Option<String>>) -> impl IntoElement {
    let ws = computed(work::workspace);
    view().child(dynamic(move || {
        let w = ws.get();
        if w.lens.is_none() && !w.pause_memory && w.plan.is_none() {
            return None;
        }
        let mut parts = Vec::new();
        if let Some(l) = &w.lens {
            parts.push(l.title());
        }
        if let Some(p) = &w.plan {
            parts.push(format!("{} {}/{}", p.title, p.done, p.steps.len()));
        }
        if w.pause_memory {
            parts.push(copy("Memory paused", "记忆已暂停").into());
        }
        let label = parts.join(" · ");
        Some(
            view()
                .flex_row()
                .items_center()
                .pl_3()
                .pr_1()
                .child(
                    row_button(open)
                        .px_1()
                        .min_h(px(48.))
                        .flex_1()
                        .min_w(px(0.))
                        .gap_2()
                        .child(icon(Icon::Chart, 17., color::accent_ink()))
                        .child(
                            text(label)
                                .typo(Type::Subhead)
                                .text_color(color::accent_ink())
                                .number_of_lines(2)
                                .flex_1()
                                .min_w(px(0.)),
                        )
                        .child(icon(Icon::ChevronRight, 14., color::muted()))
                        .test_id("assistant-scope"),
                )
                .child(w.lens.map(|lens| {
                    IconBtn::new(Icon::Close, || copy("Remove context", "移除上下文").into())
                        .disabled(assistant::busy)
                        .on_press(move || {
                            let text = assistant::composer_text();
                            if lens.source == "review"
                                && !lens.selection.is_empty()
                                && let Some(clean) = text.strip_suffix(&lens.selection)
                                && let Err(e) = assistant::set_composer(clean.trim_end().to_owned())
                            {
                                error.set(Some(e));
                                return;
                            }
                            report(error, work::configure(|w| w.lens = None));
                        })
                })),
        )
    }))
}

pub fn page() -> NavPage {
    let ws = computed(work::workspace);
    let initial = ws.get_untracked();
    let draft = initial.plan.clone().unwrap_or_else(Plan::standard);
    let period = signal(draft.period.clone());
    let currency = signal(
        initial
            .lens
            .as_ref()
            .and_then(|l| l.currency)
            .unwrap_or(draft.currency),
    );
    let selection = initial
        .lens
        .as_ref()
        .filter(|l| matches!(l.source.as_str(), "records" | "report"))
        .and_then(|l| serde_json::from_str::<serde_json::Value>(&l.selection).ok())
        .unwrap_or_default();
    let exclude = signal(if initial.plan.is_some() {
        draft.exclude.clone()
    } else {
        selection["exclude"].as_str().unwrap_or_default().to_owned()
    });
    let title = signal(draft.title.clone());
    let steps = signal(draft.steps.clone());
    let editing = signal(false);
    let filter = signal(
        selection["filter"]
            .as_str()
            .or(selection["search"].as_str())
            .unwrap_or_default()
            .to_owned(),
    );
    let custom = signal(!filter.get_untracked().is_empty() || !exclude.get_untracked().is_empty());
    let use_lens = signal(
        initial.plan.is_none()
            && initial
                .lens
                .as_ref()
                .and_then(|l| l.current)
                .is_some_and(|s| s.to.days_since(s.from) < 366 && s.to <= clock::today()),
    );
    let request = move |group: Dimension| -> Result<Request, String> {
        let mut args = if period.get() == "quarter" {
            let today = clock::today();
            json!({"from":today.plus_days(-89),"to":today})
        } else {
            json!({"period":period.get()})
        };
        if use_lens.get()
            && let Some(lens) = ws.get().lens
            && let Some(span) = lens.current
        {
            args = json!({"from":span.from,"to":span.to});
            if let Some(before) = lens.previous {
                args["compare_from"] = json!(before.from);
                args["compare_to"] = json!(before.to);
            }
        }
        args["currency"] = json!(currency.get());
        if !group.health() {
            args["filter"] = json!(filter.get());
            args["exclude"] = json!(exclude.get());
        }
        Request::parse(&args, group)
    };
    let selected = move || {
        let mut plan = Plan {
            title: title.get().trim().into(),
            period: period.get(),
            currency: currency.get(),
            steps: steps.get(),
            exclude: exclude.get(),
            anchor: None,
            done: 0,
        };
        if let Some(old) = ws.get().plan
            && plan.period == old.period
            && plan.currency == old.currency
            && plan.exclude == old.exclude
            && plan.steps.starts_with(&old.steps[..old.done])
        {
            plan.done = old.done;
            plan.anchor = old.anchor;
        }
        plan
    };
    let insight = computed(work::insight);
    let controls = view()
        .gap_2()
        .child(heading(copy("Period", "分析范围")))
        .child(dynamic(move || {
            ws.get()
                .lens
                .filter(|_| !editing.get())
                .and_then(|l| l.current)
                .filter(|s| s.to.days_since(s.from) < 366 && s.to <= clock::today())
                .map(move |s| {
                    choice(
                        if s.from == s.to {
                            crate::i18n::s().long_date(s.from)
                        } else {
                            format!("{} – {}", s.from, s.to)
                        },
                        move || use_lens.get(),
                        move || use_lens.set(true),
                    )
                })
        }))
        .child(
            view().flex_row().flex_wrap().gap_1().children(
                [
                    ("week", copy("Week", "本周")),
                    ("month", copy("Month", "本月")),
                    ("quarter", copy("90 days", "近 90 天")),
                ]
                .into_iter()
                .map(move |(key, label)| {
                    Btn::ghost()
                        .size(Size::Small)
                        .label(move || label.into())
                        .on_press(move || {
                            period.set(key.into());
                            use_lens.set(false);
                        })
                        .min_h(px(48.))
                        .style_when(
                            move || !use_lens.get() && period.get() == key,
                            |s| s.bg(color::accent_soft()),
                        )
                }),
            ),
        )
        .child(
            row_button(move || custom.update(|c| *c = !*c))
                .px_0()
                .min_h(px(48.))
                .child(
                    text(move || {
                        format!(
                            "{} · {}",
                            currency.get(),
                            copy("Spending filters", "支出筛选")
                        )
                    })
                    .typo(Type::Body)
                    .text_color(color::ink())
                    .flex_1(),
                )
                .child(icon(Icon::Sliders, 18., color::muted())),
        )
        .child(when(
            move || custom.get(),
            move || {
                view()
                    .gap_3()
                    .child(
                        view()
                            .flex_row()
                            .children(Currency::ALL.into_iter().map(move |c| {
                                Btn::ghost()
                                    .label(move || c.code().into())
                                    .on_press(move || currency.set(c))
                                    .style_when(
                                        move || currency.get() == c,
                                        |s| s.bg(color::accent_soft()),
                                    )
                            })),
                    )
                    .child(field(
                        || copy("Only matching", "只看包含"),
                        text_input(filter).placeholder(|| {
                            copy("Merchant, category or account", "商家、分类或账户")
                        }),
                    ))
                    .child(field(
                        || copy("Exclude", "排除"),
                        text_input(exclude)
                            .placeholder(|| copy("Separate terms with commas", "多个词用逗号隔开")),
                    ))
            },
        ));
    let plan_panel = dynamic(move || {
        ws.get().plan.map(move |p| {
            let next = p.steps.get(p.done).copied();
            let completed = p.done;
            let mut body = view()
                .gap_2()
                .child(
                    text(p.title.clone())
                        .typo(Type::Title)
                        .text_color(color::ink()),
                )
                .child(note(format!(
                    "{} · {} · {}/{}",
                    period_label(&p.period),
                    p.currency,
                    completed,
                    p.steps.len()
                )))
                .child(
                    (!p.exclude.is_empty())
                        .then(|| note(format!("{}: {}", copy("Excluded", "排除"), p.exclude))),
                )
                .children(p.steps.iter().enumerate().map(|(i, step)| {
                    view()
                        .flex_row()
                        .gap_3()
                        .items_center()
                        .py_1()
                        .child(icon(
                            if i < completed {
                                Icon::Check
                            } else if i == completed {
                                Icon::ChevronRight
                            } else {
                                Icon::Minus
                            },
                            18.,
                            if i == completed {
                                color::accent_ink()
                            } else {
                                color::muted()
                            },
                        ))
                        .child(
                            text(step.title())
                                .typo(Type::Body)
                                .text_color(color::body()),
                        )
                }));
            if let Some(step) = next {
                body = body.child(
                    Btn::primary()
                        .label(move || {
                            format!("{} · {}", copy("Continue", "继续"), step.title()).into()
                        })
                        .disabled(assistant::busy)
                        .on_press(|| finish(work::advance()))
                        .test_id("advance-review"),
                );
            }
            let saved = p.restart();
            body.child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .child(action(
                        copy("Save routine", "保存为常用").into(),
                        move || match work::configure(|w| {
                            if !w.routines.contains(&saved) {
                                w.routines.push(saved.clone());
                            }
                        }) {
                            Ok(()) => {
                                show_toast(copy("Saved to routines", "已保存为常用复盘"), None)
                            }
                            Err(err) => show_toast(err, None),
                        },
                    ))
                    .child(action(copy("Adjust", "调整步骤").into(), move || {
                        editing.set(true);
                        use_lens.set(false);
                    }))
                    .child(action(copy("End review", "结束复盘").into(), || {
                        show(work::configure(|w| w.plan = None))
                    })),
            )
            .child(hairline(0.))
        })
    });
    let notice = dynamic(move || {
        insight.get().map(move |r| {
            view()
                .gap_1()
                .child(
                    text(if r.group.health() {
                        copy(
                            "Sleep is down by over 30 minutes on recorded days this week.",
                            "本周有记录的日子，平均睡眠比上周同期少了半小时以上。",
                        )
                    } else {
                        copy(
                            "Recorded CNY spending is up over 25% from this point last week.",
                            "本周已记人民币支出较上周同期增加超过 25%。",
                        )
                    })
                    .typo(Type::Callout)
                    .text_color(color::ink()),
                )
                .child(
                    view()
                        .flex_row()
                        .child(action(
                            copy("Review change", "查看变化").into(),
                            move || finish(work::local_report(r.clone())),
                        ))
                        .child(action(
                            copy("Pause for a week", "暂停一周").into(),
                            || {
                                show(work::configure(|w| {
                                    w.muted_until = Some(clock::today().plus_days(6))
                                }))
                            },
                        )),
                )
        })
    });
    let single = when(
        move || !editing.get(),
        move || {
            view()
                .gap_2()
                .child(heading(copy("Run on this phone", "在本机分析")))
                .child(note(
                    copy(
                        "Uses confirmed records. No model request.",
                        "仅使用已确认的记录，不发送模型请求。",
                    )
                    .into(),
                ))
                .children(Dimension::ALL.into_iter().map(move |group| {
                    row_button(move || finish(request(group).and_then(work::local_report)))
                        .px_0()
                        .min_h(px(48.))
                        .disabled(assistant::busy)
                        .child(icon(
                            match group {
                                Dimension::Category => Icon::Chart,
                                Dimension::Merchant => Icon::Receipt,
                                Dimension::Weekday => Icon::Calendar,
                                Dimension::Day => Icon::List,
                                Dimension::Account => Icon::Wallet,
                                Dimension::Repeat => Icon::Refresh,
                                Dimension::Nutrition => Icon::Utensils,
                                Dimension::Sleep => Icon::Moon,
                                Dimension::Paired => Icon::Pulse,
                            },
                            18.,
                            color::accent_ink(),
                        ))
                        .child(
                            text(group.title())
                                .typo(Type::Body)
                                .text_color(color::ink())
                                .flex_1()
                                .min_w(px(0.)),
                        )
                        .child(icon(Icon::ChevronRight, 16., color::muted()))
                }))
        },
    );
    let editor = when(
        move || editing.get(),
        move || {
            view().gap_2()
            .child(field(||copy("Review name","复盘名称"),text_input(title)))
            .child(note(copy("Period and exclusions repeat. Changing the scope or completed steps restarts the review.","复用所选周期和排除词。修改范围或已完成的步骤会重新开始。").into()))
            .children(Dimension::ALL.into_iter().map(move|d|choice(d.title(),move||steps.with(|s|s.contains(&d)),move||steps.update(|s|if s.contains(&d){s.retain(|v|*v!=d)}else{s.push(d)}))))
            .child(Btn::primary().label(||copy("Use this plan","采用此计划").into()).disabled(move||steps.get().is_empty()||title.get().trim().is_empty()||use_lens.get())
                .on_press(move||{let p=selected();finish(work::configure(|w|w.plan=Some(p)));}))
            .child(action(s().cancel.into(),move||editing.set(false)))
        },
    );
    let create = when(
        move || !editing.get() && ws.get().plan.is_none(),
        move || {
            Btn::tonal()
                .icon(Icon::Plus)
                .label(|| copy("Create review plan", "制定复盘计划").into())
                .on_press(move || {
                    use_lens.set(false);
                    editing.set(true);
                })
        },
    );
    let routine_error = signal(None::<String>);
    let routines = dynamic(move || {
        let w = ws.get();
        let idle = w.plan.is_none();
        (!w.routines.is_empty()).then(|| {
            view()
                .gap_2()
                .child(heading(copy("Saved routines", "常用复盘")))
                .child(dynamic(move || routine_error.get().map(note)))
                .children(w.routines.into_iter().enumerate().map(move |(i, p)| {
                    let plan_source = p.clone();
                    view()
                        .flex_row()
                        .items_center()
                        .child(
                            row_button(move || {
                                let plan = plan_source.restart();
                                finish(work::configure(|w| w.plan = Some(plan)));
                            })
                            .disabled(!idle)
                            .px_0()
                            .flex_1()
                            .child(
                                text(format!("{} · {}", p.title, period_label(&p.period)))
                                    .typo(Type::Body)
                                    .text_color(color::ink()),
                            ),
                        )
                        .child(
                            IconBtn::new(Icon::Trash, || {
                                copy("Remove routine", "移除常用复盘").into()
                            })
                            .on_press(move || {
                                let saved = p.clone();
                                super::delete_confirmation(
                                    copy("Delete this routine?", "删除这项常用复盘？"),
                                    format!(
                                        "{} · {} · {}",
                                        saved.title,
                                        period_label(&saved.period),
                                        saved.currency
                                    ),
                                    move || {
                                        work::configure(|w| {
                                            if w.routines.get(i) == Some(&saved) {
                                                w.routines.remove(i);
                                            }
                                        })
                                    },
                                    routine_error,
                                );
                            }),
                        )
                }))
        })
    });
    let memory_state = move || {
        if ws.get().pause_memory {
            copy(
                "Memory search in this thread: paused",
                "本主题记忆检索：已暂停",
            )
        } else {
            copy("Memory search in this thread: on", "本主题记忆检索：已开启")
        }
    };
    let memory_action = move || {
        if ws.get().pause_memory {
            copy("Resume", "恢复")
        } else {
            copy("Pause", "暂停")
        }
    };
    let memory_control = row_button(|| show(work::configure(|w| w.pause_memory = !w.pause_memory)))
        .px_0()
        .min_h(px(48.))
        .gap_3()
        .disabled(assistant::busy)
        .accessibility_label(move || {
            Some(format!("{}, {}", memory_state(), memory_action()).into())
        })
        .test_id("assistant-memory-toggle")
        .child(
            text(memory_state)
                .typo(Type::Body)
                .text_color(color::ink())
                .flex_1()
                .min_w(px(0.)),
        )
        .child(
            text(memory_action)
                .typo(Type::Callout)
                .text_color(color::accent_ink()),
        );
    let body = view()
        .gap_4()
        .child(plan_panel)
        .child(notice)
        .child(controls)
        .child(hairline(0.))
        .child(single)
        .child(editor)
        .child(create)
        .child(routines)
        .child(hairline(0.))
        .child(heading(copy("Conversation context", "对话上下文")))
        .child(memory_control)
        .child(note(
            copy(
                "Pausing also stops new memory suggestions. Earlier messages still apply.",
                "暂停后也不会建议保存新记忆。历史消息仍会用于对话。",
            )
            .into(),
        ))
        .child(action(
            copy("Manage saved memories", "管理已保存的记忆").into(),
            || nav::push(Route::SavedMemories),
        ));
    crate::pages::settings_kit::page(|| copy("Analysis & plans", "分析与复盘"), body)
}

fn period_label(period: &str) -> &'static str {
    match period {
        "week" => copy("Week", "本周"),
        "quarter" => copy("90 days", "近 90 天"),
        _ => copy("Month", "本月"),
    }
}

pub(super) fn memory_scope(m: &Memory) -> String {
    let topic = m
        .thread
        .as_ref()
        .map(|id| {
            assistant::thread_list()
                .into_iter()
                .find(|t| t.id == *id)
                .map(|t| {
                    if t.main {
                        super::title().into()
                    } else {
                        t.title
                    }
                })
                .unwrap_or_else(|| copy("Deleted topic", "主题已删除").into())
        })
        .unwrap_or_else(|| copy("All threads", "全部主题").into());
    match m.through {
        None => topic,
        Some(day) => format!(
            "{topic} · {} {day}",
            if day < clock::today() {
                copy("Expired", "已过期")
            } else {
                copy("Through", "截至")
            }
        ),
    }
}
pub(super) fn memory_policy(m: Memory, error: Signal<Option<String>>) {
    let answer = alert_dialog()
        .title(copy("Memory scope", "记忆使用范围"))
        .description(format!("{}\n{}", m.text, memory_scope(&m)))
        .action(
            "scope",
            if m.thread.is_some() {
                copy("Use in all threads", "用于全部主题")
            } else {
                copy("Only this thread", "仅当前主题")
            },
        )
        .action(
            "expiry",
            if m.through.is_some() {
                copy("Remove expiry", "取消有效期")
            } else {
                copy("Keep for 7 days", "仅使用 7 天")
            },
        )
        .cancel("cancel", s().cancel)
        .show();
    spawn(async move {
        let (topic, through) = match answer.await.ok().and_then(|r| r.action).as_deref() {
            Some("scope") => (
                if m.thread.is_some() {
                    None
                } else {
                    Some(
                        assistant::selected_thread()
                            .unwrap_or_else(|| assistant::MAIN_THREAD_ID.into()),
                    )
                },
                m.through,
            ),
            Some("expiry") => (
                m.thread,
                m.through.is_none().then(|| clock::today().plus_days(6)),
            ),
            _ => return,
        };
        report(error, assistant::recall::policy(&m.id, topic, through));
    });
}

pub(super) fn content(message: ReadSignal<DisplayRow>) -> impl IntoElement {
    let meta = computed(move || {
        message.with(|r| {
            (
                r.message.id.clone(),
                r.message.lens.clone(),
                r.message.recalled.clone(),
                r.message.exhibit.clone(),
                r.historical,
            )
        })
    });
    dynamic(move || {
        let (id, lens, recalled, exhibit, history) = meta.get();
        if let Some(item) = exhibit {
            return Some(match *item {
                Exhibit::Report(r) => analysis(r).into_element(),
                Exhibit::Edit(e) if e.committed.as_ref().is_some_and(Vec::is_empty) => return None,
                Exhibit::Edit(e) => edits(id, e, history).into_element(),
            });
        }
        (lens.is_some() || !recalled.is_empty()).then(|| {
            view()
                .items_end()
                .pt_1()
                .child(lens.map(|l| note(l.title())))
                .child((!recalled.is_empty()).then(|| {
                    action(
                        format!(
                            "{} · {}",
                            copy("Memories retrieved", "已检索记忆"),
                            recalled.len()
                        ),
                        move || {
                            let items = assistant::memories()
                                .into_iter()
                                .filter(|m| recalled.contains(&m.id))
                                .map(|m| m.text)
                                .collect::<Vec<_>>();
                            let answer = alert_dialog()
                                .title(copy("Retrieved memories", "本次检索的记忆"))
                                .description(if items.is_empty() {
                                    copy("No longer saved", "相关记忆已删除").into()
                                } else {
                                    items.join("\n\n")
                                })
                                .action("manage", copy("Manage", "管理"))
                                .cancel("close", s().close)
                                .show();
                            spawn(async move {
                                if answer.await.ok().and_then(|a| a.action).as_deref()
                                    == Some("manage")
                                {
                                    nav::push(Route::SavedMemories);
                                }
                            });
                        },
                    )
                }))
                .into_element()
        })
    })
}

fn analysis(r: Report) -> impl IntoElement {
    let request = r.request.clone();
    let figure = r.now.figure(&request);
    let current = request.current;
    let previous = request.previous;
    let mut comparison = format!(
        "{} – {}   ·   {}",
        previous.from,
        previous.to,
        r.before.figure(&request)
    );
    if !request.group.health() && r.now.count > 0 && r.before.count > 0 {
        let delta = i128::from(r.now.value) - i128::from(r.before.value);
        comparison.push_str(&format!(
            "   ({}{})",
            if delta > 0 { "+" } else { "" },
            crate::domain::money_format::format_wide(delta, request.currency)
        ));
    }
    let open = signal(false);
    let prior = signal(false);
    let key = signal(None::<String>);
    let limit = signal(10usize);
    let report = stored(r.clone());
    let health_scale = request.group.health();
    let magnitude = move |v: &Total| {
        if health_scale {
            v.value.unsigned_abs() / v.count.max(1) as u64
        } else {
            v.value.unsigned_abs()
        }
    };
    let scale = r
        .groups
        .iter()
        .map(|g| magnitude(&g.now))
        .max()
        .unwrap_or(0)
        .max(1);
    let sources = if request.group.health() {
        copy("days logged", "个记录日")
    } else {
        copy("entries", "笔记录")
    };
    let mut label = format!(
        "{} – {} · {} {}",
        current.from, current.to, r.now.count, sources
    );
    if !request.filter.is_empty() {
        label.push_str(&format!(" · {}", request.filter));
    }
    if !request.exclude.is_empty() {
        label.push_str(&format!(
            " · {} {}",
            copy("Excluding", "排除"),
            request.exclude
        ));
    }
    if request.omit_largest {
        label.push_str(copy(
            " · Largest expense omitted per period",
            " · 各期排除最大一笔",
        ));
    }
    let large = signal(false);
    let alternate = if request.group == Dimension::Paired {
        Dimension::Sleep
    } else if request.group.health() {
        Dimension::Paired
    } else if request.group == Dimension::Merchant {
        Dimension::Category
    } else {
        Dimension::Merchant
    };
    let next = Request {
        group: alternate,
        ..request.clone()
    };
    let health = request.group.health();
    let missing = r.now.count == 0 && r.before.count == 0;
    let omit = request.clone();
    let bar_rows = view()
        .gap_1()
        .children(r.groups.into_iter().enumerate().map(move |(i, g)| {
            let mut line = g.now.figure(&request);
            if matches!(request.group, Dimension::Repeat | Dimension::Paired) {
                line = format!(
                    "{} {}  ·  {line}",
                    g.now.count,
                    if health {
                        copy("days", "天")
                    } else {
                        copy("visits", "笔")
                    }
                );
            }
            let name = if g.name.is_empty() {
                copy("Unspecified", "未填写").to_owned()
            } else {
                g.name.clone()
            };
            let amount = magnitude(&g.now) as f32 / scale as f32;
            let percent = relative(amount);
            let name_key = g.name.clone();
            let day_group = matches!(
                request.group,
                Dimension::Day | Dimension::Nutrition | Dimension::Sleep
            );
            let before = (!day_group && g.before.count > 0)
                .then(|| format!("{} {}", copy("Previous", "上期"), g.before.figure(&request)));
            when(
                move || i < 4 || large.get(),
                move || {
                    row_button({
                        let name_key = name_key.clone();
                        move || {
                            key.set(Some(name_key.clone()));
                            open.set(true);
                            prior.set(g.now.count == 0);
                            limit.set(10);
                        }
                    })
                    .px_0()
                    .py_1()
                    .min_h(px(48.))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.))
                            .gap_1()
                            .child(
                                view()
                                    .flex_row()
                                    .gap_2()
                                    .items_center()
                                    .justify_between()
                                    .style_when(
                                        || window().width.0 / font_scale() < 350.,
                                        |s| s.flex_col().items_start(),
                                    )
                                    .child(
                                        text(name.clone())
                                            .typo(Type::Body)
                                            .text_color(color::ink())
                                            .flex_shrink(1.)
                                            .min_w(px(0.)),
                                    )
                                    .child(
                                        text(line.clone())
                                            .typo(Type::Amount)
                                            .tabular_nums()
                                            .text_color(color::ink()),
                                    ),
                            )
                            .child(before.clone().map(note))
                            .child((g.now.count > 0).then(|| {
                                view()
                                    .h(px(4.))
                                    .bg(color::surface_2())
                                    .rounded(px(2.))
                                    .child(
                                        view()
                                            .h_full()
                                            .w(percent)
                                            .min_w(px(2.))
                                            .rounded(px(2.))
                                            .bg(color::accent()),
                                    )
                            })),
                    )
                },
            )
        }));
    let info = match omit.group {
        Dimension::Repeat => copy(
            "Total includes all matches. Only merchants with multiple entries are listed.",
            "总额包含全部匹配记录，仅列出任一期有多笔记录的商家。",
        ),
        Dimension::Paired => copy(
            "Only days with both observations. Grouped by sleep duration, not causality.",
            "只比较同时有饮食与睡眠记录的日期，分组差异不代表因果。",
        ),
        Dimension::Nutrition | Dimension::Sleep => copy(
            "Unlogged days are excluded from the average.",
            "仅按有记录的天数计算日均值。",
        ),
        _ => copy(
            "Refunds reduce spending. Missing records are not zero.",
            "退款抵减支出，未记录不代表零支出。",
        ),
    };
    view()
        .gap_2()
        .test_id("assistant-report")
        .child(note(label))
        .child(
            row_button(move || {
                key.set(None);
                open.update(|v| *v = !*v);
            })
            .min_h(px(48.))
            .px_0()
            .child(
                text(figure)
                    .typo(Type::Lead)
                    .tabular_nums()
                    .text_color(color::ink())
                    .flex_1()
                    .min_w(px(0.))
                    .shrink_to_fit(0.75),
            )
            .child(crate::ui::surface::disclosure_chevron(open)),
        )
        .child(note(format!("{}  {comparison}", copy("Previous", "上期"))))
        .child(note(
            if missing {
                copy(
                    "No matching records in either period. Try a wider range.",
                    "两个期间都没有匹配的记录，请扩大范围。",
                )
            } else {
                info
            }
            .into(),
        ))
        .child(bar_rows)
        .child((r.group_count > 4).then(|| {
            Btn::ghost()
                .size(Size::Small)
                .label(move || {
                    if large.get() {
                        copy("Show less", "收起")
                    } else {
                        copy("Show more", "展开更多")
                    }
                    .into()
                })
                .on_press(move || large.update(|v| *v = !*v))
                .min_h(px(48.))
        }))
        .child((r.group_count > 20).then(|| {
            note(format!(
                "{} 20 / {}",
                copy("Shown", "已展示"),
                r.group_count
            ))
        }))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .child(action(
                    copy("Source records", "原始记录").into(),
                    move || {
                        key.set(None);
                        open.update(|v| *v = !*v);
                    },
                ))
                .child(action(alternate.title(), move || {
                    show(work::local_report(next.clone()))
                }))
                .child((!health && !omit.omit_largest && r.now.count > 1).then(|| {
                    action(
                        copy("Omit largest", "排除最大一笔").into(),
                        move || {
                            show(work::local_report(Request {
                                omit_largest: true,
                                ..omit.clone()
                            }))
                        },
                    )
                })),
        )
        .child(when(
            move || open.get(),
            move || {
                view()
                    .gap_1()
                    .child(hairline(0.))
                    .child(
                        view()
                            .flex_row()
                            .child(action(copy("Current", "本期").into(), move || {
                                prior.set(false);
                                limit.set(10);
                            }))
                            .child(action(copy("Previous", "上期").into(), move || {
                                prior.set(true);
                                limit.set(10);
                            })),
                    )
                    .child(dynamic(move || {
                        report.with(|r| {
                            let req = &r.request;
                            if req.calculate().as_ref() != Ok(r) {
                                let req = req.clone();
                                return view()
                                    .child(note(
                                        copy(
                                            "Records have changed since this report.",
                                            "报告生成后，相关记录已变化。",
                                        )
                                        .into(),
                                    ))
                                    .child(action(
                                        copy("Recalculate", "重新计算").into(),
                                        move || show(work::local_report(req.clone())),
                                    ))
                                    .into_element();
                            }
                            let span = if prior.get() {
                                req.previous
                            } else {
                                req.current
                            };
                            let selected = key.get();
                            let rows = req
                                .rows(span)
                                .into_iter()
                                .filter(|row| selected.as_ref().is_none_or(|k| k == &row.key))
                                .collect::<Vec<_>>();
                            let count = rows.len();
                            view()
                                .gap_1()
                                .child(heading(if prior.get() {
                                    copy("Previous period", "上期明细")
                                } else {
                                    copy("Current period", "本期明细")
                                }))
                                .child(selected.filter(|s| !s.is_empty()).map(note))
                                .child(note(format!("{} – {} · {count}", span.from, span.to)))
                                .children(rows.into_iter().take(limit.get()).map(|row| {
                                    let amount = Total {
                                        count: 1,
                                        value: row.value,
                                    }
                                    .figure(req);
                                    let label = if health {
                                        format!("{} · {amount}", row.day)
                                    } else {
                                        format!("{} · {} · {amount}", row.day, row.label)
                                    };
                                    row_button(move || {
                                        if let Some(id) = &row.id {
                                            crate::pages::finance::open_record(id.clone())
                                        } else {
                                            nav::open_records_day(row.day, nav::RecordsFocus::All)
                                        }
                                    })
                                    .px_0()
                                    .child(
                                        text(label)
                                            .typo(Type::Body)
                                            .text_color(color::ink())
                                            .min_w(px(0.))
                                            .flex_1(),
                                    )
                                    .child(icon(
                                        Icon::ChevronRight,
                                        16.,
                                        color::muted(),
                                    ))
                                }))
                                .child((limit.get() < count).then(|| {
                                    action(copy("Show more", "加载更多").into(), move || {
                                        limit.update(|n| *n += 10)
                                    })
                                }))
                                .into_element()
                        })
                    }))
            },
        ))
}
fn edits(id: String, e: work::Edit, historical: bool) -> impl IntoElement {
    let pending = e.committed.is_none() && !historical;
    let selected = signal(
        e.committed
            .clone()
            .unwrap_or_else(|| e.rows.iter().map(|t| t.id.clone()).collect()),
    );
    let cancel = id.clone();
    crate::ui::surface::card()
        .p_3()
        .gap_2()
        .children(
            e.rows
                .iter()
                .filter(|t| e.committed.as_ref().is_none_or(|ids| ids.contains(&t.id)))
                .map(|t| {
                    if !pending {
                        return text(e.label(t))
                            .typo(Type::Body)
                            .text_color(color::ink())
                            .into_element();
                    }
                    let key = stored(t.id.clone());
                    choice(
                        e.label(t),
                        move || selected.with(|s| s.contains(&key.get())),
                        move || {
                            selected.update(|s| {
                                let k = key.get();
                                if s.contains(&k) {
                                    s.retain(|id| *id != k)
                                } else {
                                    s.push(k)
                                }
                            })
                        },
                    )
                    .into_element()
                }),
        )
        .child(pending.then(|| {
            view()
                .gap_2()
                .child(
                    Btn::primary()
                        .label(move || {
                            format!(
                                "{} ({})",
                                copy("Confirm changes", "确认修改"),
                                selected.get().len()
                            )
                            .into()
                        })
                        .disabled(move || assistant::busy() || selected.get().is_empty())
                        .on_press(move || show(work::apply(&id, selected.get_untracked()))),
                )
                .child(action(copy("Discard", "放弃修改").into(), move || {
                    show(work::apply(&cancel, Vec::new()))
                }))
        }))
}

/// Only the local domain is consulted. A tap opens a native comparison,
/// without activating an LLM, creating a task or writing to the ledger.
pub(crate) fn today_notice() -> impl IntoElement {
    let change = computed(work::insight);
    dynamic(move || {
        change.get().map(|request| {
            let label = if request.group.health() {
                copy(
                    "Sleep is down by over 30 min on recorded days",
                    "本周有记录的日子，平均睡眠减少超过半小时",
                )
            } else {
                copy(
                    "CNY spending is up over 25% this week",
                    "本周已记人民币支出增加超过 25%",
                )
            };
            view()
                .flex_row()
                .items_center()
                .child(
                    row_button(move || {
                        if !assistant::busy() {
                            match work::local_report(request.clone()) {
                                Ok(()) => nav::push(Route::Assistant),
                                Err(err) => show_toast(err, None),
                            }
                        }
                    })
                    .disabled(assistant::busy)
                    .flex_1()
                    .min_w(px(0.))
                    .px_0()
                    .child(icon(Icon::Chart, 18., color::accent_ink()))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.))
                            .gap_1()
                            .child(text(label).typo(Type::Callout).text_color(color::ink()))
                            .child(note(
                                copy(
                                    "Compared with last week so far · See records",
                                    "与上周同期相比 · 查看依据",
                                )
                                .into(),
                            )),
                    ),
                )
                .child(
                    IconBtn::new(Icon::Close, || {
                        copy("Pause for seven days", "暂停七天").into()
                    })
                    .on_press(|| {
                        show(work::configure(|w| {
                            w.muted_until = Some(clock::today().plus_days(6))
                        }))
                    }),
                )
        })
    })
}
