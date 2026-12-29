//! Active step execution and reusable local review sequences.
use super::steps::step_label;
use super::*;

pub(super) fn active(
    editing: Signal<bool>,
    adjust: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let ws = assistant::reads().workspace;
    dynamic(move || {
        ws.get().plan.as_ref().filter(|_| !editing.get()).map(move |p| {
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
                        .on_press_silent(|| finish(work::advance()))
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
                        adjust();
                    }))
                    .child(action(copy("End review", "结束复盘").into(), || {
                        show(work::configure(|w| w.plan = None))
                    })),
            )
            .child(hairline(0.))
        })
    })
}

pub(super) fn saved(editing: Signal<bool>) -> impl IntoElement {
    let ws = assistant::reads().workspace;
    let routine_error = signal(None::<String>);
    let routines = dynamic(move || {
        let w = ws.get();
        let idle = w.plan.is_none();
        (!w.routines.is_empty()).then(|| {
            view()
                .gap_2()
                .child(heading(copy("Saved routines", "常用复盘")))
                .child(dynamic(move || routine_error.get().map(note)))
                .children(w.routines.iter().cloned().enumerate().map(move |(i, p)| {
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
                                super::super::delete_confirmation(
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
        (ws.get().plan.is_none() && !editing.get() && work::routine_sources().next().is_some())
            .then(|| {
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
            })
    });

    crate::features::settings::ui::kit::groups()
        .child(routines)
        .child(reuse)
}

fn period_label(period: &str) -> &'static str {
    match period {
        "week" => copy("Week", "本周"),
        "quarter" => copy("90 days", "近 90 天"),
        _ => copy("Month", "本月"),
    }
}
