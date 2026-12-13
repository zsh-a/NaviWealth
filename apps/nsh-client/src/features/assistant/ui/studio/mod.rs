//! Local reports use native journal typography and disclose their exact rows.
//! No model request is started by a selection, drill-down, or saved routine.
use super::{DisplayRow, copy, report, work};
use crate::{
    features::{assistant, assistant::model::Memory},
    i18n::s,
    infrastructure::clock,
    shell::{nav, nav::Route},
    ui::{
        Btn, Icon, IconBtn, Size, Type, Typo, color,
        field::{field, text_input},
        icon,
        segmented::{Segment, segmented},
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
mod skills;

pub(super) fn context_bar(error: Signal<Option<String>>) -> impl IntoElement {
    let ws = computed(work::workspace);
    view()
        .gap_1()
        .child(dynamic(move || ws.get().skill_scope.map(skills::scope)))
        .child(when(
            move || ws.with(|w| !w.references.is_empty()),
            move || {
                crate::ui::surface::form_scroll()
                    .max_h(px(104.))
                    .child(dynamic(move || {
                        view()
                            .gap_1()
                            .children(ws.get().references.into_iter().map(move |lens| {
                                let label = lens.title();
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .pl_3()
                                    .rounded(px(crate::ui::theme::radius::FIELD))
                                    .bg(color::accent_soft())
                                    .child(icon(Icon::Link, 15., color::accent_ink()))
                                    .child(
                                        text(label)
                                            .typo(Type::Subhead)
                                            .text_color(color::accent_ink())
                                            .number_of_lines(2)
                                            .flex_1(),
                                    )
                                    .child(
                                        IconBtn::new(Icon::Close, || {
                                            copy("Remove reference", "移除引用").into()
                                        })
                                        .on_press(
                                            move || {
                                                report(
                                                    error,
                                                    work::configure(|w| {
                                                        w.references.retain(|r| r != &lens)
                                                    }),
                                                )
                                            },
                                        ),
                                    )
                            }))
                    }))
            },
        ))
        .child(dynamic(move || {
            let w = ws.get();
            if w.lens.is_none() && !w.pause_memory && w.plan.is_none() {
                return None;
            }
            let mut parts = Vec::new();
            if let Some(l) = &w.lens {
                parts.push(l.title());
            }
            if let Some(p) = &w.plan {
                let summary = if let Some(next) = p.steps.get(p.done) {
                    format!("{}/{} · {}", p.done, p.steps.len(), next.title())
                } else {
                    format!("{} · {}", p.title, copy("Complete", "已完成"))
                };
                parts.insert(0, summary);
            }
            if w.pause_memory {
                parts.push(copy("Memory paused", "记忆已暂停").into());
            }
            let label = parts.join(" · ");
            Some(
                view()
                    .flex_row()
                    .items_center()
                    .rounded(px(crate::ui::theme::radius::FIELD))
                    .bg(color::accent_soft())
                    .pl_2()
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
                    .child(
                        w.plan
                            .as_ref()
                            .filter(|p| {
                                p.done < p.steps.len()
                                    && !p.unmet()
                                    && p.prerequisite().is_none_or(|cp| cp.leader.is_some())
                            })
                            .map(|_| {
                                Btn::tonal()
                                    .size(Size::Small)
                                    .label(|| copy("Continue", "继续").into())
                                    .disabled(assistant::busy)
                                    .on_press(move || report(error, work::advance()))
                                    .test_id("continue-in-thread")
                            }),
                    )
                    .child(w.lens.map(|lens| {
                        IconBtn::new(Icon::Close, || copy("Remove context", "移除上下文").into())
                            .disabled(assistant::busy)
                            .on_press(move || {
                                let text = assistant::composer_text();
                                if lens.source == "review"
                                    && !lens.selection.is_empty()
                                    && let Some(clean) = text.strip_suffix(&lens.selection)
                                    && let Err(e) =
                                        assistant::set_composer(clean.trim_end().to_owned())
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

impl work::Spending {
    fn summary(&self) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(category) = &self.category {
            parts.push(crate::features::records::record_labels::category_label(
                category,
            ));
        }
        if let Some(name) = &self.merchant {
            parts.push(format!("{} · {name}", copy("Merchant", "商家")));
        }
        if !self.filter.is_empty() {
            parts.push(format!("{} {}", copy("Matching", "包含"), self.filter));
        }
        if !self.exclude.is_empty() {
            parts.push(format!("{} {}", copy("Excluding", "排除"), self.exclude));
        }
        if self.omit_largest {
            parts.push(copy("Largest expense omitted per period", "各期排除最大一笔").into());
        }
        (!parts.is_empty()).then(|| parts.join(" · "))
    }
}

fn focus_name(source: Dimension) -> &'static str {
    match source {
        Dimension::Category => copy("Top category", "支出最高的分类"),
        Dimension::Merchant => copy("Top named merchant", "支出最高的具名商家"),
        _ => unreachable!("only categories and merchants can supply focus"),
    }
}
fn link_label(link: work::Link) -> String {
    if link.when == work::When::Top {
        return focus_name(link.from).into();
    }
    let metric = if link.from.health() {
        link.from.title()
    } else {
        copy("total spending", "支出总额").into()
    };
    let increasing = link.when == work::When::Increased;
    if s().lang == super::Lang::Zh {
        format!("仅当{metric}{}", if increasing { "上升" } else { "下降" })
    } else {
        format!(
            "Only if {metric} {}",
            if increasing { "increases" } else { "decreases" }
        )
    }
}

fn step_label(step: Dimension, parent: Option<work::Link>) -> String {
    match parent {
        None => step.title(),
        Some(link) => format!("{} · {}", step.title(), link_label(link)),
    }
}

fn step_editor(steps: Signal<Vec<Dimension>>, links: Signal<Vec<work::Link>>) -> impl IntoElement {
    let open = signal(None::<Dimension>);
    let adding = signal(false);
    dynamic(move || {
        let order = steps.get();
        let dependencies = links.get();
        let mut list = crate::ui::surface::card().overflow_hidden().px_4();
        for (i, &step) in order.iter().enumerate() {
            let parent = dependencies.iter().find(|l| l.step == step).copied();
            let expanded = open.get() == Some(step);
            let toggle = move || {
                adding.set(false);
                open.set((!expanded).then_some(step));
            };
            list = list.child((i > 0).then(|| hairline(0.))).child(
                row_button(toggle)
                    .expanded(Some(expanded))
                    .min_h(px(crate::ui::compact::ROW))
                    .px_0()
                    .gap_2()
                    .child(note((i + 1).to_string()))
                    .child(
                        text(step_label(step, parent))
                            .typo(Type::Body)
                            .text_color(color::ink())
                            .flex_1()
                            .min_w(px(0.)),
                    )
                    .child(icon(
                        if expanded {
                            Icon::ChevronDown
                        } else {
                            Icon::ChevronRight
                        },
                        16.,
                        color::muted(),
                    )),
            );
            if !expanded {
                continue;
            }
            let in_use = dependencies.iter().any(|l| l.from == step);
            let mut choices = order[..i]
                .iter()
                .map(|&from| work::Link {
                    step,
                    from,
                    when: work::When::Top,
                })
                .filter(|l| {
                    l.valid(&order)
                        && !dependencies
                            .iter()
                            .any(|d| d.step == l.from && d.when != work::When::Top)
                })
                .collect::<Vec<_>>();
            if !in_use
                && i > 0
                && !dependencies
                    .iter()
                    .any(|d| d.step == order[i - 1] && d.when != work::When::Top)
            {
                choices.extend([work::When::Increased, work::When::Decreased].map(|when| {
                    work::Link {
                        step,
                        from: order[i - 1],
                        when,
                    }
                }));
            }
            if !choices.is_empty() {
                let choose = move |link: Option<work::Link>| {
                    links.update(|all| {
                        all.retain(|l| l.step != step);
                        all.extend(link);
                    });
                    open.set(None);
                };
                list = list.child(choice(
                    copy("Full review scope", "复盘原范围").into(),
                    move || parent.is_none(),
                    move || choose(None),
                ));
                for link in choices {
                    list = list.child(choice(
                        link_label(link),
                        move || parent == Some(link),
                        move || choose(Some(link)),
                    ));
                }
            }
            let mut controls = view().flex_row().flex_wrap();
            for (target, title) in [
                (i.checked_sub(1), copy("Move up", "上移")),
                (
                    (i + 1 < order.len()).then_some(i + 1),
                    copy("Move down", "下移"),
                ),
            ] {
                let Some(target) = target else { continue };
                let mut changed = order.clone();
                changed.swap(i, target);
                if dependencies.iter().all(|l| l.valid(&changed)) {
                    controls =
                        controls.child(action(title.into(), move || steps.set(changed.clone())));
                }
            }
            if in_use {
                list = list.child(note(
                    copy(
                        "Remove dependent filters before removing this step.",
                        "其他步骤引用了此结果，请先取消对应筛选。",
                    )
                    .into(),
                ));
            } else {
                controls = controls.child(action(
                    copy("Remove step", "移除步骤").into(),
                    move || {
                        links.update(|all| all.retain(|l| l.step != step));
                        steps.update(|s| s.retain(|d| *d != step));
                        open.set(None);
                    },
                ));
            }
            list = list.child(controls);
        }
        if order.len() < Dimension::ALL.len() {
            list = list.child((!order.is_empty()).then(|| hairline(0.))).child(
                row_button(move || {
                    open.set(None);
                    adding.update(|v| *v = !*v);
                })
                .px_0()
                .expanded(move || Some(adding.get()))
                .child(icon(Icon::Plus, 18., color::accent_ink()))
                .child(
                    text(copy("Add step", "添加步骤"))
                        .typo(Type::Callout)
                        .text_color(color::accent_ink())
                        .flex_1(),
                )
                .child(crate::ui::surface::disclosure_chevron(adding)),
            );
            if adding.get() {
                for step in Dimension::ALL.into_iter().filter(|d| !order.contains(d)) {
                    list = list.child(
                        row_button(move || {
                            adding.set(false);
                            steps.update(|s| s.push(step));
                            open.set(Some(step));
                        })
                        .min_h(px(48.))
                        .pl_3()
                        .child(
                            text(step.title())
                                .typo(Type::Body)
                                .text_color(color::ink())
                                .flex_1()
                                .min_w(px(0.)),
                        ),
                    );
                }
            }
        }
        list
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Reports,
    Plans,
    Insights,
    Memory,
}

pub fn page() -> NavPage {
    let ws = computed(work::workspace);
    let initial = ws.get_untracked();
    let section = signal(if initial.plan.is_some() {
        Section::Plans
    } else {
        Section::Reports
    });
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
        .map(work::Lens::spending)
        .unwrap_or_default();
    let exclude = signal(selection.exclude);
    let title = signal(draft.title.clone());
    let steps = signal(draft.steps.clone());
    let editing = signal(false);
    let filter = signal(selection.filter);
    let category = signal(selection.category);
    let merchant = signal(selection.merchant);
    let omit = signal(selection.omit_largest);
    let links = signal(draft.links);
    let custom = signal(
        !filter.get_untracked().is_empty()
            || !exclude.get_untracked().is_empty()
            || omit.get_untracked()
            || category.get_untracked().is_some()
            || merchant.get_untracked().is_some(),
    );
    let use_lens = signal(
        initial
            .lens
            .as_ref()
            .and_then(|l| l.current)
            .is_some_and(|s| s.to.days_since(s.from) < 366 && s.to <= clock::today()),
    );
    let spending = move || work::Spending {
        filter: filter.get().trim().into(),
        exclude: exclude.get().trim().into(),
        omit_largest: omit.get(),
        category: category.get(),
        merchant: merchant.get(),
    };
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
        let mut r = Request::parse(&args, group)?;
        if !group.health() {
            r.spending = spending();
        }
        Ok(r)
    };
    let selected = move || {
        Plan {
            title: title.get().trim().into(),
            period: period.get(),
            currency: currency.get(),
            steps: steps.get(),
            spending: spending(),
            anchor: None,
            done: 0,
            links: links.get(),
            skipped: vec![],
            checkpoints: vec![],
        }
        .adjusted(ws.get().plan.as_ref())
    };
    let tabs = when(
        move || !editing.get(),
        move || {
            segmented(
                vec![
                    Segment::new(Section::Reports, || copy("Reports", "分析").into()),
                    Segment::new(Section::Plans, || copy("Plans", "复盘").into()),
                    Segment::new(Section::Insights, || copy("Insights", "洞察").into()),
                    Segment::new(Section::Memory, || copy("Memory", "记忆").into()),
                ],
                move || section.get(),
                move |v| {
                    dismiss_keyboard();
                    section.set(v);
                },
            )
        },
    );
    let controls = view()
        .style_when(
            move || {
                section.get() != Section::Reports
                    && !(section.get() == Section::Plans && editing.get())
            },
            |s| s.hidden(),
        )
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
                                    .on_press(move || {
                                        currency.set(c);
                                        if category.get().is_some_and(|a| a.currency() != c) {
                                            category.set(None);
                                        }
                                    })
                                    .style_when(
                                        move || currency.get() == c,
                                        |s| s.bg(color::accent_soft()),
                                    )
                            })),
                    )
                    .child(field(
                        || copy("Only matching", "只看包含"),
                        text_input(filter).test_id("scope-match").placeholder(|| {
                            copy("Merchant, category or account", "商家、分类或账户")
                        }),
                    ))
                    .child(field(
                        || copy("Exclude", "排除"),
                        text_input(exclude)
                            .test_id("scope-exclude")
                            .placeholder(|| copy("Separate terms with commas", "多个词用逗号隔开")),
                    ))
                    .child(choice(
                        copy("Omit largest expense per period", "每期排除最大一笔支出").into(),
                        move || omit.get(),
                        move || omit.update(|v| *v = !*v),
                    ))
                    .child(dynamic(move || {
                        merchant.get().map(|name| {
                            action(
                                format!("{} · {name}", copy("Clear merchant", "清除商家")),
                                move || merchant.set(None),
                            )
                        })
                    }))
                    .child(dynamic(move || {
                        category.get().map(|account| {
                            action(
                                format!(
                                    "{} · {}",
                                    crate::features::records::record_labels::category_label(
                                        &account
                                    ),
                                    copy("Clear category", "清除分类")
                                ),
                                move || category.set(None),
                            )
                        })
                    }))
            },
        ));
    let plan_panel = dynamic(move || {
        ws.get().plan.filter(|_| !editing.get()).map(move |p| {
            let next = p.steps.get(p.done).copied();
            let completed = p.done;
            let prerequisite = p.prerequisite();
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
                .child(p.spending.summary().map(note))
                .child(prerequisite.and_then(|p| p.leader.as_ref()).map(|a| {
                    note(format!(
                        "{} · {}",
                        copy("Next focus", "下一步聚焦"),
                        a.label()
                    ))
                }))
                .children(p.steps.iter().enumerate().map(|(i, step)| {
                    view()
                        .flex_row()
                        .gap_3()
                        .items_center()
                        .py_1()
                        .child(icon(
                            if p.skipped.contains(step){Icon::Minus}else if i < completed {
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
                            text(if p.skipped.contains(step) {
                                format!("{} · {}",step.title(),copy("Skipped","已跳过"))
                            } else {
                                step_label(*step, p.link(*step))
                            })
                                .typo(Type::Body)
                                .text_color(color::body())
                                .flex_1()
                                .min_w(px(0.)),
                        )
                        .child(
                            (i < completed && p.links.iter().any(|l| l.from == *step)).then(|| {
                                let name = step.title();
                                IconBtn::new(Icon::Refresh, move || {
                                    format!("{} · {name}", copy("Return to step", "返回此步"))
                                        .into()
                                })
                                .disabled(assistant::busy)
                                .on_press(move || {
                                    show(work::configure(|w| {
                                        if let Some(p) = w.plan.as_mut() {
                                            p.rewind_to(i)
                                        }
                                    }))
                                })
                            }),
                        )
                }));
            if p.unmet() {
                let explanation = copy(
                    "Condition not met or a period has no entries. Skip this step or remove its condition.",
                    "未满足条件或缺少一期记录。可跳过此步，或移除条件后再运行。",
                );
                body = body
                    .child(note(explanation.into()))
                    .child(Btn::tonal()
                        .label(|| copy("Skip step", "跳过此步").into())
                        .disabled(assistant::busy)
                        .on_press(|| show(work::skip()))
                        .test_id("skip-review"))
                    .child(action(copy("Remove condition","移除条件").into(), || {
                        show(work::configure(|w| {
                            if let Some(p) = w.plan.as_mut() {
                                p.detach_next()
                            }
                        }))
                    }));
            } else if let Some(parent) = prerequisite.filter(|cp| cp.leader.is_none()) {
                let explanation = if parent.source == Dimension::Merchant {
                    copy(
                        "No named merchant has positive net spending.",
                        "没有净支出为正的具名商家。",
                    )
                } else {
                    copy(
                        "No category has positive net spending.",
                        "没有净支出为正的分类。",
                    )
                };
                let unlink = || {
                    show(work::configure(|w| {
                        if let Some(plan) = w.plan.as_mut() {
                            plan.detach_next();
                        }
                    }))
                };
                body = body.child(note(explanation.into())).child(
                    Btn::tonal()
                        .label(|| copy("Use the full review scope", "改用复盘原范围").into())
                        .disabled(assistant::busy)
                        .on_press(unlink),
                );
            } else if let Some(step) = next {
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
                    .child((completed > 0).then(|| {
                        action(copy("Previous step", "上一步").into(), || {
                            show(work::configure(|w| {
                                if let Some(plan) = w.plan.as_mut() {
                                    plan.rewind()
                                }
                            }))
                        })
                    }))
                    .child(action(copy("Adjust", "调整步骤").into(), move || {
                        if let Some(plan) = ws.get().plan {
                            title.set(plan.title);
                            period.set(plan.period);
                            currency.set(plan.currency);
                            filter.set(plan.spending.filter);
                            exclude.set(plan.spending.exclude);
                            omit.set(plan.spending.omit_largest);
                            category.set(plan.spending.category);
                            steps.set(plan.steps);
                            links.set(plan.links);
                            merchant.set(plan.spending.merchant);
                            custom.set(true);
                        }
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
    let notice = when(
        move || section.get() == Section::Insights,
        insights::studio_panel,
    );
    let single = when(
        move || section.get() == Section::Reports,
        move || {
            view()
                .gap_2()
                .child(note(
                    copy(
                        "Uses confirmed records. No model request.",
                        "仅使用已确认的记录，不发送模型请求。",
                    )
                    .into(),
                ))
                .child(
                    row_button(move || {
                        finish(request(Dimension::Category).and_then(work::local_portfolio))
                    })
                    .px_0()
                    .gap_3()
                    .min_h(px(48.))
                    .disabled(assistant::busy)
                    .child(icon(Icon::Wallet, 18., color::accent_ink()))
                    .child(
                        text(copy(
                            "Net worth & allocation · CNY",
                            "净资产与配置 · 人民币",
                        ))
                        .typo(Type::Body)
                        .text_color(color::ink())
                        .flex_1(),
                    )
                    .child(icon(Icon::ChevronRight, 16., color::muted())),
                )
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
                                Dimension::Nutrition | Dimension::Protein => Icon::Utensils,
                                Dimension::Steps | Dimension::Weight => Icon::Pulse,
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
            let save = move || {
                let p = selected();
                finish(work::configure(|w| w.plan = Some(p)));
            };
            let hint = copy(
                "Changing the period, filters or completed steps restarts this review.",
                "周期与支出筛选会一并保存。修改范围或已完成步骤后，复盘将从头开始。",
            );
            view()
                .gap_2()
                .child(field(|| copy("Review name", "复盘名称"), text_input(title)))
                .child(note(hint.into()))
                .child(crate::features::settings::ui::kit::section(
                    || copy("Review steps", "复盘步骤"),
                    step_editor(steps, links),
                ))
                .child(
                    Btn::primary()
                        .label(|| copy("Use this plan", "采用此计划").into())
                        .disabled(move || {
                            steps.get().is_empty()
                                || title.get().trim().is_empty()
                                || use_lens.get()
                        })
                        .on_press(save),
                )
                .child(action(s().cancel.into(), move || editing.set(false)))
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
                                text(format!(
                                    "{} · {} · {}{}",
                                    p.title,
                                    period_label(&p.period),
                                    p.currency,
                                    p.spending
                                        .summary()
                                        .map(|v| format!("\n{v}"))
                                        .unwrap_or_default()
                                ))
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
    let others = signal(None::<Vec<(String, Plan)>>);
    let reuse = dynamic(move || {
        (ws.get().plan.is_none() && !editing.get() && assistant::thread_list().len() > 1).then(
            || {
                let templates = others.get();
                let label = if templates.is_some() {
                    copy("Hide other routines", "收起其他主题")
                } else {
                    copy("Use a routine from another thread", "复用其他主题的复盘")
                };
                let mut picker = view().gap_2().child(action(label.into(), move || {
                    if others.get_untracked().is_some() {
                        others.set(None);
                        return;
                    }
                    match work::other_routines() {
                        Ok(list) => others.set(Some(list)),
                        Err(e) => show_toast(e, None),
                    }
                }));
                if let Some(items) = templates {
                    if items.is_empty() {
                        return picker.child(note(
                            copy(
                                "No saved routines in other threads.",
                                "其他主题还没有常用复盘。",
                            )
                            .into(),
                        ));
                    }
                    picker = picker.child(note(
                        copy(
                            "Copies the steps and filters only. Review before running.",
                            "仅复制步骤和筛选条件，确认后再逐步运行。",
                        )
                        .into(),
                    ));
                    for (source, p) in items {
                        let title = format!("{source} · {}", p.title);
                        let steps = p
                            .steps
                            .iter()
                            .map(|&s| step_label(s, p.link(s)))
                            .collect::<Vec<_>>()
                            .join(" → ");
                        let detail = format!(
                            "{} · {} · {steps}{}",
                            period_label(&p.period),
                            p.currency,
                            p.spending
                                .summary()
                                .map(|v| format!("\n{v}"))
                                .unwrap_or_default()
                        );
                        picker = picker.child(
                            row_button(move || {
                                finish(work::configure(|w| w.plan = Some(p.restart())))
                            })
                            .test_id("reuse-routine")
                            .disabled(assistant::busy)
                            .px_0()
                            .child(
                                view()
                                    .gap_1()
                                    .flex_1()
                                    .child(text(title).typo(Type::Body).text_color(color::ink()))
                                    .child(note(detail)),
                            ),
                        );
                    }
                }
                picker
            },
        )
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
    let memory = view()
        .gap_3()
        .style_when(move || section.get() != Section::Memory, |s| s.hidden())
        .child(heading(copy("This conversation", "当前对话")))
        .child(memory_control)
        .child(note(
            copy(
                "Pausing also stops new memory suggestions. Earlier messages still apply.",
                "暂停后也不会建议保存新记忆。历史消息仍会用于对话。",
            )
            .into(),
        ))
        .child(dynamic(move || {
            let prefs = assistant::active_preferences();
            (!ws.get().pause_memory && !prefs.is_empty()).then(|| {
                view()
                    .gap_2()
                    .child(hairline(0.))
                    .child(heading(copy("Saved preferences", "已确认的偏好")))
                    .children(prefs.into_iter().map(note))
            })
        }))
        .child(action(
            copy("Manage saved memories", "管理已保存的记忆").into(),
            || nav::push(Route::SavedMemories),
        ));
    let plans = crate::features::settings::ui::kit::groups()
        .style_when(move || section.get() != Section::Plans, |s| s.hidden())
        .child(plan_panel)
        .child(editor)
        .child(create)
        .child(routines)
        .child(reuse)
        .child(when(
            move || !editing.get() && section.get() == Section::Plans,
            skills::library,
        ));
    let body = view()
        .gap_3()
        .child(controls)
        .child(single)
        .child(plans)
        .child(notice)
        .child(memory);
    crate::features::settings::ui::kit::page_with_tabs(
        || copy("Analysis & plans", "分析与复盘"),
        Some(tabs),
        body,
    )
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
    let topic = if let Some(rule) = &m.rule {
        format!("{} · {topic}", rule.label())
    } else if m.preference {
        format!("{} · {topic}", copy("Preference", "偏好"))
    } else {
        topic
    };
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
    let mut description = format!("{}\n{}", m.text, memory_scope(&m));
    match assistant::memory_usage(&m) {
        Ok((n, Some(day))) => description.push_str(&format!(
            "\n{} {n} · {} {day}",
            copy("Turns used:", "使用轮次："),
            copy("Last used", "最近使用")
        )),
        Ok(_) => description.push_str(&format!(
            "\n{}",
            copy("No uses in saved chats", "已保存的对话中暂无使用记录")
        )),
        Err(e) => log::warn!("assistant memory usage: {e}"),
    }
    let answer = alert_dialog()
        .title(copy("Memory scope", "记忆使用范围"))
        .description(description)
        .action(
            "scope",
            if m.thread.is_some() {
                copy("Use in all threads", "用于全部主题")
            } else {
                copy("Only this thread", "仅当前主题")
            },
        )
        .action(
            "preference",
            if m.rule.is_some() {
                copy("Remove default", "移除默认规则")
            } else if m.preference {
                copy("Unmark preference", "取消偏好标记")
            } else {
                copy("Mark as preference", "标为偏好")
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
        let action = answer.await.ok().and_then(|r| r.action);
        let mut preference = m.preference;
        let (topic, through) = match action.as_deref() {
            Some("preference") => {
                preference = !preference;
                (m.thread.clone(), m.through)
            }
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
                m.thread.clone(),
                m.through.is_none().then(|| clock::today().plus_days(6)),
            ),
            _ => return,
        };
        report(
            error,
            assistant::set_memory_policy(&m, topic, through, preference),
        );
    });
}

pub(super) fn content(message: ReadSignal<DisplayRow>) -> impl IntoElement {
    let meta = computed(move || {
        message.with(|r| {
            (
                r.message.id.clone(),
                r.message.lens.clone(),
                r.message.recalled.clone(),
                r.message
                    .turn_context
                    .as_ref()
                    .map(|s| s.notes.clone())
                    .unwrap_or_default(),
                r.message.exhibit.clone(),
                r.historical,
            )
        })
    });
    dynamic(move || {
        let (id, lens, recalled, shared, exhibit, history) = meta.get();
        if let Some(item) = exhibit {
            return Some(match *item {
                Exhibit::Skill(skill) => skills::preview(skill, history).into_element(),
                Exhibit::Portfolio(p) => reports::portfolio(*p).into_element(),
                Exhibit::Report(r) | Exhibit::HealthOverview(r) => {
                    analysis(r, history).into_element()
                }
                Exhibit::Edit(e) if e.committed.as_ref().is_some_and(Vec::is_empty) => return None,
                Exhibit::Edit(e) => edits(id, e, history).into_element(),
            });
        }
        (lens.is_some() || !recalled.is_empty() || !shared.is_empty()).then(|| {
            view()
                .items_end()
                .pt_1()
                .child(lens.map(|l| note(l.title())))
                .child((!shared.is_empty()).then(|| {
                    action(
                        copy("Shared observations", "已附带的数据").into(),
                        move || {
                            let _dialog = alert_dialog()
                                .title(copy("Shared observations", "已附带的数据"))
                                .description(shared.join("\n\n"))
                                .cancel("close", s().close)
                                .show();
                        },
                    )
                }))
                .child((!recalled.is_empty()).then(|| {
                    action(
                        format!(
                            "{} · {}",
                            copy("Memories retrieved", "已检索记忆"),
                            recalled.len()
                        ),
                        move || {
                            let mut items = assistant::memories()
                                .into_iter()
                                .filter(|m| recalled.iter().any(|id| id == m.receipt_id()))
                                .map(|m| m.text)
                                .collect::<Vec<_>>();
                            if items.len() < recalled.len() {
                                items.push(format!(
                                    "{} · {}",
                                    copy("Changed or deleted", "已变更或删除"),
                                    recalled.len() - items.len()
                                ));
                            }
                            let answer = alert_dialog()
                                .title(copy("Retrieved memories", "本次检索的记忆"))
                                .description(items.join("\n\n"))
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

mod reports;
use reports::analysis;
fn edits(id: String, e: work::Edit, historical: bool) -> impl IntoElement {
    let pending = e.committed.is_none() && !historical;
    let selected = signal(
        e.committed
            .clone()
            .unwrap_or_else(|| e.rows.iter().map(|t| t.id.clone()).collect()),
    );
    let cancel = id.clone();
    let allow_undo = !historical
        && e.undone_at_ms.is_none()
        && e.committed.as_ref().is_some_and(|v| !v.is_empty())
        && work::can_undo_edit(&id);
    let undo_id = id.clone();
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
        .child(allow_undo.then(|| {
            Btn::ghost()
                .size(Size::Small)
                .label(|| copy("Undo category changes", "撤销分类修改").into())
                .disabled(assistant::busy)
                .on_press(move || {
                    let id = undo_id.clone();
                    let count = selected.get_untracked().len();
                    let answer = alert_dialog()
                        .title(copy("Restore original categories?", "恢复原分类？"))
                        .description(format!(
                            "{} {count}",
                            copy("Expenses affected:", "涉及支出笔数：")
                        ))
                        .action("undo", copy("Restore categories", "恢复分类"))
                        .cancel("cancel", s().cancel)
                        .show();
                    spawn(async move {
                        if answer.await.ok().and_then(|a| a.action).as_deref() == Some("undo") {
                            show(work::undo_edit(&id));
                        }
                    });
                })
        }))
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

mod insights;
pub(crate) use insights::today_notice;
