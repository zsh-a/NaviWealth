//! Drill-down and filtering never submit a model request. Only the owner can
//! replace a recipe, and the saved value is rechecked after the dialog.
use super::*;
use crate::{
    features::{goals, metrics::Metric},
    shell::components::parts::{status_bar, top_bar},
    ui::{
        confirm,
        field::form_picker,
        space,
        surface::{form_scroll, viewport},
        toolbar::{MenuRow, more_menu},
    },
};
use nsh_base::nav_page;
use std::rc::Rc;
use views::Period;

pub(super) fn summary(board: &Board) -> (String, String) {
    let period = board.layout.default_period().label();
    let unavailable = || {
        (
            copy("Source unavailable", "数据源不可用").into(),
            String::new(),
        )
    };
    let Some(tile) = board
        .layout
        .blocks
        .iter()
        .find(|t| !matches!(t, Tile::Ask { .. }))
    else {
        return unavailable();
    };
    match tile {
        Tile::Reading(_) => {
            let Some(Some(r)) = board.reports.first() else {
                return unavailable();
            };
            let request = &r.request;
            if views::wearable(request.group)
                && (board.provider.is_none() || board.provider != views::health_provider())
            {
                return unavailable();
            }
            let mut label = format!("{period} · {}", request.reading_title());
            if matches!(
                request.group,
                Dimension::Nutrition | Dimension::Protein | Dimension::Paired
            ) {
                label.push_str(copy(" · includes partial days", " · 含部分记录日"));
            }
            if let Some(filter) = request.spending.summary() {
                label.push_str(&format!(" · {filter}"));
            }
            (label, r.now.figure(request))
        }
        Tile::Metrics { readings, .. } => {
            let Some(Snapshot::Metrics(rows)) = board.snapshots.first() else {
                return unavailable();
            };
            let Some((spec, r)) = readings.iter().zip(rows).find(|(s, r)| r.allowed(s)) else {
                return unavailable();
            };
            let Ok(spans) = board.spans() else {
                return unavailable();
            };
            (
                format!("{period} · {}", spec.reading_title(spans.current)),
                r.point.display(spec.unit()),
            )
        }
        Tile::Progress { .. } => {
            let Some(Snapshot::Progress(Some(p))) = board.snapshots.first() else {
                return unavailable();
            };
            if !goals::all().is_ok_and(|items| p.allowed(&items)) {
                return unavailable();
            }
            (
                p.goal.plan.label(),
                p.progress
                    .as_ref()
                    .map_or_else(|| "—".into(), |r| r.point.display(p.goal.plan.spec.unit())),
            )
        }
        _ => unavailable(),
    }
}

fn preview(layout: &Layout) -> String {
    use views::{Display, Style};
    let mut rows = vec![format!(
        "{} · {}",
        layout.title,
        layout.default_period().label()
    )];
    for tile in &layout.blocks {
        rows.push(match tile {
            Tile::Reading(r) => {
                let style = match r.style {
                    Style::Metric => copy("Metric", "指标"),
                    Style::Comparison => copy("Comparison", "对比"),
                    Style::Breakdown => copy("Breakdown", "分布"),
                    Style::Ranking => copy("Ranking", "排名"),
                    Style::Trend => copy("Trend", "趋势"),
                };
                let mut parts = vec![style.to_owned(), r.group.title()];
                if !r.group.health() {
                    parts.push(r.currency.code().to_owned());
                }
                if !r.filter.is_empty() {
                    parts.push(format!("{} {}", copy("Include", "包含"), r.filter));
                }
                if !r.exclude.is_empty() {
                    parts.push(format!("{} {}", copy("Exclude", "排除"), r.exclude));
                }
                let period = Period::RollingDays { days: r.days };
                if layout.period.is_none() && layout.default_period() != period {
                    parts.push(period.label());
                }
                parts.join(" · ")
            }
            Tile::Metrics { readings, style } => {
                let style = match style {
                    Display::Metric => copy("Metric", "指标"),
                    Display::Comparison => copy("Comparison", "对比"),
                    Display::Trend => copy("Trend", "趋势"),
                    Display::Table => copy("Daily table", "每日明细"),
                    Display::Insight => copy("Insight", "洞察"),
                };
                let labels = readings
                    .iter()
                    .map(|s| {
                        let name = s.title();
                        match s.currency {
                            Some(currency) => format!("{name} ({})", currency.code()),
                            None => name,
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" · ");
                format!("{style} · {labels}")
            }
            Tile::Progress { goal_id } => goals::all()
                .unwrap_or_default()
                .into_iter()
                .find(|g| {
                    g.id == *goal_id
                        && g.plan.state != goals::State::Archived
                        && g.plan.spec.available()
                })
                .map_or_else(
                    || copy("Goal unavailable", "目标不可用").to_owned(),
                    |g| {
                        format!(
                            "{} · {} · {}",
                            copy("Goal", "目标"),
                            g.plan.label(),
                            g.plan.condition()
                        )
                    },
                ),
            Tile::Ask { label, prompt } => format!("{label} · {prompt}"),
        });
    }
    rows.join("\n")
}

async fn replace(old: &Layout, new: &Layout, title: &'static str) -> bool {
    alert_dialog()
        .title(title)
        .description(format!(
            "{}\n{}\n\n{}\n{}",
            copy("Current", "当前"),
            preview(old),
            copy("New", "修改后"),
            preview(new)
        ))
        .action("replace", copy("Replace", "替换"))
        .cancel("cancel", s().cancel)
        .show()
        .await
        .is_ok_and(|r| r.action.as_deref() == Some("replace"))
}

pub(super) fn pin(layout: Layout) {
    let previous = untracked(pinned);
    spawn(async move {
        if let Some(before) = &previous
            && before != &layout
            && !replace(
                before,
                &layout,
                copy("Replace the Today view?", "替换今天视图？"),
            )
            .await
        {
            return;
        }
        if untracked(pinned) != previous {
            show_toast(copy("View has changed", "视图已变化"), None);
            return;
        }
        show(views::toggle(&layout))
    });
}

fn save(layout: Layout) {
    let before = work::workspace()
        .saved_views
        .iter()
        .find(|v| v.title == layout.title)
        .cloned();
    spawn(async move {
        if let Some(old) = &before
            && old != &layout
            && !replace(old, &layout, copy("Replace saved view?", "覆盖已存视图？")).await
        {
            return;
        }
        match views::save(before.as_ref(), Some(layout)) {
            Ok(()) => show_toast(copy("Saved in Review", "已保存到回顾"), None),
            Err(e) => show_toast(e, None),
        }
    });
}

fn remove(layout: Layout) {
    spawn(async move {
        let also_pinned = untracked(pinned).as_ref() == Some(&layout);
        let title = if also_pinned {
            copy("Remove from Review and Today?", "从回顾和今天移除？")
        } else {
            copy("Remove saved view?", "移除已存视图？")
        };
        if confirm::destructive(
            title,
            layout.title.clone(),
            s().cancel,
            copy("Remove", "移除"),
        )
        .await
            && also_pinned == (untracked(pinned).as_ref() == Some(&layout))
        {
            match views::save(Some(&layout), None) {
                Ok(()) => nav::pop(),
                Err(e) => show_toast(e, None),
            }
        }
    });
}

fn list() -> impl IntoElement {
    dynamic(|| {
        let workspace = work::workspace();
        let pinned = workspace.today_view.as_ref();
        let mut rows = workspace.saved_views.clone();
        if let Some(layout) = pinned.filter(|l| !rows.contains(l)) {
            rows.insert(0, layout.clone())
        }
        let empty = rows.is_empty();
        view()
            .child(empty.then(|| {
                note(
                    copy(
                        "Open a view from the conversation to save it here.",
                        "打开对话里的视图，即可保存到这里。",
                    )
                    .into(),
                )
            }))
            .children(rows.into_iter().map(|layout| {
                let title = layout.title.clone();
                let subtitle = layout.default_period().label();
                let active = pinned == Some(&layout);
                row_button(move || nav::push(Route::SavedViews(Some(layout.clone()))))
                    .test_id("saved-view")
                    .px_0()
                    .py_3()
                    .gap_3()
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.))
                            .gap_1()
                            .child(text(title).typo(Type::Headline).text_color(color::ink()))
                            .child(note(subtitle)),
                    )
                    .child(active.then(|| icon(Icon::TabTodayFilled, 18., color::accent_ink())))
                    .child(icon(Icon::ChevronRight, 16., color::muted()))
            }))
    })
}

fn filters(layout: Signal<Layout>) -> impl IntoElement {
    let initial = layout.get_untracked();
    let mut body = view().gap_2();
    let title = signal(initial.title.clone());
    body = body.child(field(
        || copy("Name", "视图名称"),
        crate::ui::field::editing_input(title, move |name| {
            layout.update(|l| l.title = name.trim().to_owned())
        })
        .test_id("view-name"),
    ));
    for (i, tile) in initial.blocks.into_iter().enumerate() {
        match tile {
            Tile::Reading(r) if !r.group.health() => {
                body = body.child(field(
                    r.group.title(),
                    crate::ui::field::editing_input(signal(r.filter), move |q| {
                        layout.update(|l| {
                            if let Tile::Reading(r) = &mut l.blocks[i] {
                                r.filter = q.trim().to_owned()
                            }
                        })
                    })
                    .placeholder(copy("Merchant or category", "商户或分类"))
                    .test_id("view-filter"),
                ));
            }
            Tile::Metrics { readings, .. } => {
                let period = computed(move || layout.with(Layout::default_period));
                for (index, spec) in readings.into_iter().enumerate() {
                    let id = if spec.metric == Metric::Spending {
                        "view-category"
                    } else {
                        "view-payee"
                    };
                    body = body.child(dynamic(move || {
                        let span = period
                            .get()
                            .spans(clock::today(), s().week_start())
                            .ok()?
                            .current;
                        let Tile::Metrics { readings, .. } = &layout.get_untracked().blocks[i]
                        else {
                            return None;
                        };
                        readings[index]
                            .clone()
                            .filter_picker(span, move |reading| {
                                layout.update(|l| {
                                    if let Tile::Metrics { readings, .. } = &mut l.blocks[i] {
                                        readings[index] = reading;
                                    }
                                });
                            })
                            .map(|picker| picker.test_id(id))
                    }));
                }
            }
            _ => {}
        }
    }
    body
}

pub(crate) fn page(initial: Option<Layout>) -> NavPage {
    let title = copy("Saved views", "已存视图");
    let Some(initial) = initial else {
        return nav_page()
            .title(title)
            .header_visible(false)
            .status_bar(status_bar)
            .child(
                viewport()
                    .child(top_bar(move || title.into(), nav::pop, None))
                    .child(
                        form_scroll().flex_1().child(
                            view()
                                .px(px(space::GUTTER))
                                .pb_safe_area_plus(px(24.))
                                .child(list()),
                        ),
                    ),
            );
    };
    let period = initial.default_period();
    let has_period = initial
        .blocks
        .iter()
        .any(|t| matches!(t, Tile::Reading(_) | Tile::Metrics { .. }));
    let mut choices = vec![
        Period::RollingDays { days: 7 },
        Period::MONTH,
        Period::CurrentWeek,
        Period::CurrentMonth,
        Period::LastWeek,
        Period::LastMonth,
    ];
    if !choices.contains(&period) {
        choices.push(period)
    }
    let layout = signal(initial);
    let editing = signal(false);
    let saved = computed(move || work::workspace().saved_views.contains(&layout.get()));
    let menu = dynamic(move || {
        let can_remove = saved.get();
        let active = pinned().as_ref() == Some(&layout.get());
        let mut rows: Vec<MenuRow> = vec![
            (
                Icon::List,
                copy("Name and filters", "名称与筛选"),
                "edit-view",
                Rc::new(move || editing.update(|v| *v = !*v)),
            ),
            (
                Icon::TabToday,
                if active {
                    copy("Unpin from Today", "从今天移除")
                } else {
                    copy("Pin to Today", "固定到今天")
                },
                "pin-live-view",
                Rc::new(move || {
                    if layout.with_untracked(Layout::valid) {
                        pin(layout.get_untracked())
                    }
                }),
            ),
        ];
        if can_remove {
            rows.push((
                Icon::Trash,
                copy("Remove view", "移除视图"),
                "remove-saved-view",
                Rc::new(move || remove(layout.get_untracked())),
            ));
        }
        more_menu("live-view-menu", rows)
    });
    let back = move || {
        dismiss_keyboard();
        nav::pop()
    };
    let live = computed(move || layout.get().render(clock::today()));
    let heading = move || layout.with(|l| l.title.clone()).into();
    nav_page()
        .title(heading)
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            viewport()
                .child(top_bar(heading, back, Some(menu.into_element())))
                .child(
                    form_scroll()
                        .test_id("live-view-scroll")
                        .flex_1()
                        .min_h(px(0.))
                        .child(
                            view()
                                .px(px(space::GUTTER))
                                .pt_2()
                                .gap_3()
                                .pb_safe_area_plus(px(24.))
                                .child(has_period.then(|| {
                                    form_picker(
                                        || copy("Period", "周期"),
                                        choices,
                                        move || layout.with(Layout::default_period),
                                        |p| p.label().into(),
                                        move |period| layout.update(|l| l.period = Some(period)),
                                    )
                                    .test_id("view-period")
                                }))
                                .child(when(move || editing.get(), move || filters(layout)))
                                .child(dynamic(move || match live.get() {
                                    Ok(board) => view()
                                        .test_id("live-view")
                                        .child(content(board, true, false, true))
                                        .into_element(),
                                    Err(_) => note(
                                        copy(
                                            "Check the title, period or filters.",
                                            "请核对名称、周期与筛选条件。",
                                        )
                                        .into(),
                                    )
                                    .into_element(),
                                }))
                                .child(when(
                                    move || !saved.get(),
                                    move || {
                                        Btn::primary()
                                            .label(|| copy("Save to Review", "保存到回顾").into())
                                            .disabled(move || {
                                                assistant::busy() || !layout.with(Layout::valid)
                                            })
                                            .on_press(move || {
                                                dismiss_keyboard();
                                                save(layout.get_untracked())
                                            })
                                            .test_id("save-live-view")
                                    },
                                ))
                                .child(when(
                                    move || saved.get() && assistant::ready(),
                                    move || {
                                        action(
                                            copy("Adapt with AI", "让 AI 调整").into(),
                                            move || {
                                                let title =
                                                    layout.with_untracked(|l| l.title.clone());
                                                ask(
                                                    format!(
                                                        "{}「{title}」：",
                                                        copy("Edit my saved view ", "修改已存视图")
                                                    ),
                                                    true,
                                                )
                                            },
                                        )
                                    },
                                )),
                        ),
                ),
        )
}
