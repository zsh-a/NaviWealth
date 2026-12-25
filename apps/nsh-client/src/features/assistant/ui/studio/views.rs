use super::*;
use work::views::{self, Board, Layout, Snapshot, Tile};
mod library;
mod readings;
pub(crate) use library::page;

fn ask(prompt: String, today: bool) {
    match work::start_question(prompt) {
        Ok(()) if today => nav::push(Route::Assistant),
        other => show(other),
    }
}

fn content(board: Board, today: bool, historical: bool, library: bool) -> impl IntoElement {
    let Ok(spans) = board.spans() else {
        return view().child(note(copy("View unavailable", "视图暂不可用").into()));
    };
    let mut reports = board.reports.into_iter();
    let mut snapshots = board.snapshots.into_iter();
    let mut body = view().gap_2();
    for (index, tile) in board.layout.blocks.iter().enumerate() {
        if index > 0 && !matches!(tile, Tile::Ask { .. }) {
            body = body.child(hairline(0.));
        }
        match tile {
            Tile::Reading(spec) => {
                let report = reports.next().flatten();
                let provider = board.provider.clone();
                let style = spec.style;
                body = body.child(dynamic(move || match report.as_ref() {
                    Some(r)
                        if !views::wearable(r.request.group)
                            || (provider.is_some() && provider == views::health_provider()) =>
                    {
                        reports::reading(r.clone(), style).into_element()
                    }
                    _ => readings::unavailable(Route::Extensions),
                }));
            }
            Tile::Metrics { readings, style } => {
                if let Some(Snapshot::Metrics(rows)) = snapshots.next() {
                    for (spec, row) in readings.iter().zip(rows) {
                        body = body.child(readings::observation(spec.clone(), row, *style, spans));
                    }
                }
            }
            Tile::Progress { .. } => {
                if let Some(Snapshot::Progress(p)) = snapshots.next() {
                    body = body.child(readings::progress(p))
                }
            }
            Tile::Ask { label, prompt } if !historical => {
                let prompt = prompt.clone();
                let label = label.clone();
                body = body.child(
                    Btn::link()
                        .label(move || label.clone().into())
                        .disabled(assistant::busy)
                        .on_press(move || ask(prompt.clone(), today)),
                );
            }
            Tile::Ask { .. } => {}
        }
    }
    if historical || library {
        return body;
    }
    let layout = stored(board.layout);
    let selected = computed(pinned);
    let pin = Btn::ghost()
        .size(Size::Small)
        .label(move || {
            match selected.get() {
                Some(ref pinned) if pinned == &layout.get() => {
                    copy("Unpin from Today", "从今天移除")
                }
                Some(_) => copy("Replace Today view", "替换今天视图"),
                None => copy("Pin view to Today", "固定视图到今天"),
            }
            .into()
        })
        .disabled(assistant::busy)
        .on_press(move || library::pin(layout.get()))
        .test_id("pin-view");
    let detail = Btn::link()
        .size(Size::Small)
        .label(|| copy("Open view", "打开视图").into())
        .on_press(move || nav::push(Route::SavedViews(Some(layout.get()))))
        .test_id("open-live-view");
    let adapt = today.then(|| {
        let prompt = copy(
            "Review my pinned Today view against my recent records and goals. Propose a revised view and explain the changes.",
            "结合近期记录和我的目标，看看固定到今天的视图是否合适。请提出新版视图，并说明调整原因。",
        );
        action(copy("Adapt with AI", "让 AI 调整").into(), move || ask(prompt.into(), true))
    });
    body.child(
        view()
            .flex_row()
            .flex_wrap()
            .child(detail)
            .child(pin)
            .child(adapt),
    )
}

pub(super) fn card(board: Board, history: bool) -> impl IntoElement {
    let span = board.spans().ok().map(|s| s.current.label());
    crate::ui::surface::card()
        .p_3()
        .test_id("agent-view")
        .child(span.map(note))
        .child(content(board, false, history, false))
}

fn pinned() -> Option<views::Layout> {
    work::workspace().today_view.clone()
}

/// Settings offers this until the owner pins a view.
pub(crate) fn can_personalize_today() -> bool {
    assistant::ready() && pinned().is_none()
}

pub(crate) fn today_view_row() -> impl IntoElement {
    crate::features::settings::ui::kit::entry_list_row(
        Icon::Chart,
        || copy("Today view", "今天视图"),
        || copy("Personalize with AI", "让 AI 定制").into(),
        color::muted,
        || ask(work::skills::today_prompt(s().lang).into(), true),
    )
    .test_id("create-today-view")
}

pub(super) fn today() -> impl IntoElement {
    let layout = computed(pinned);
    let open = signal(false);
    // Subscribe only to the pinned queries and their domain data. Other
    // conversation activity, including streaming, must not rerun the queries.
    let live = computed(move || layout.get().map(|spec| spec.render(clock::today())));
    dynamic(move || {
        let result = live.get()?;
        Some({
            let board = match result {
                Ok(board) => board,
                Err(_) => {
                    return Some(
                        action(
                            copy("Unable to refresh · Remove view", "刷新失败 · 移除视图").into(),
                            || show(work::configure(|w| w.today_view = None)),
                        )
                        .into_element(),
                    );
                }
            };
            let title = board.layout.title.clone();
            let (summary, figure) = library::summary(&board);
            crate::ui::surface::card()
                .p_3()
                .test_id("today-view")
                .child(
                    row_button(move || open.update(|v| *v = !*v))
                        .px_0()
                        .min_h(px(52.))
                        .gap_2()
                        .test_id("expand-today-view")
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.))
                                .gap_1()
                                .child(text(title).typo(Type::Headline).text_color(color::ink()))
                                .child(when(move || !open.get(), move || note(summary.clone()))),
                        )
                        .child(when(
                            move || !open.get(),
                            move || {
                                text(figure.clone())
                                    .typo(Type::Headline)
                                    .tabular_nums()
                                    .text_color(color::accent_ink())
                            },
                        ))
                        .child(crate::ui::surface::disclosure_chevron(open)),
                )
                .child(when(
                    move || open.get(),
                    move || content(board.clone(), true, false, false),
                ))
                .into_element()
        })
    })
}
