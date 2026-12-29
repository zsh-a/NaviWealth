//! Step ordering and dependencies for a local review.
use super::*;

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
    if s().lang == super::super::Lang::Zh {
        format!("仅当{metric}{}", if increasing { "上升" } else { "下降" })
    } else {
        format!(
            "Only if {metric} {}",
            if increasing { "increases" } else { "decreases" }
        )
    }
}

pub(super) fn step_label(step: Dimension, parent: Option<work::Link>) -> String {
    match parent {
        None => step.title(),
        Some(link) => format!("{} · {}", step.title(), link_label(link)),
    }
}

pub(super) fn step_editor(
    steps: Signal<Vec<Dimension>>,
    links: Signal<Vec<work::Link>>,
) -> impl IntoElement {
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
