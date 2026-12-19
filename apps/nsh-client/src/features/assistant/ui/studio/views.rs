use super::*;
use work::views::{self, Board, Tile};

fn ask(prompt: String, today: bool) {
    match work::start_question(prompt) {
        Ok(()) if today => nav::push(Route::Assistant),
        other => show(other),
    }
}

fn content(board: Board, today: bool, historical: bool) -> impl IntoElement {
    let mut reports = board.reports.into_iter();
    let mut body = view().gap_2();
    for (index, tile) in board.layout.blocks.iter().enumerate() {
        match tile {
            Tile::Reading(spec) => {
                if let Some(r) = reports.next() {
                    if index > 0 {
                        body = body.child(hairline(0.));
                    }
                    body = body.child(reports::reading(r, spec.style));
                }
            }
            Tile::Ask { label, prompt } if !historical => {
                let prompt = prompt.clone();
                let label = label.clone();
                body = body.child(
                    Btn::tonal()
                        .label(move || label.clone().into())
                        .disabled(assistant::busy)
                        .on_press(move || ask(prompt.clone(), today)),
                );
            }
            Tile::Ask { .. } => {}
        }
    }
    if historical {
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
        .on_press(move || show(views::toggle(&layout.get())))
        .test_id("pin-view");
    let adapt = today.then(|| {
        let prompt = copy(
            "Review my pinned Today view against my recent records and goals. Propose a revised view and explain the changes.",
            "结合近期记录和我的目标，看看固定到今天的视图是否合适。请提出新版视图，并说明调整原因。",
        );
        action(copy("Adapt with AI", "让 AI 调整").into(), move || {
            ask(prompt.into(), true)
        })
    });
    body.child(view().flex_row().flex_wrap().child(pin).child(adapt))
}

pub(super) fn card(board: Board, history: bool) -> impl IntoElement {
    crate::ui::surface::card()
        .p_3()
        .test_id("agent-view")
        .child(content(board, false, history))
}

fn pinned() -> Option<views::Layout> {
    assistant::with_current(|s| s.and_then(|s| s.workspace.today_view.clone()))
}

pub(super) fn today() -> impl IntoElement {
    let layout = computed(pinned);
    let open = signal(false);
    // Subscribe only to the pinned queries and their domain data. Other
    // conversation activity, including streaming, must not rerun the queries.
    let live = computed(move || layout.get().map(|spec| spec.render(clock::today())));
    dynamic(move || {
        let Some(result) = live.get() else {
            return assistant::ready().then(|| {
                row_button(|| {
                    ask(work::skills::today_prompt(s().lang).into(), true);
                })
                .test_id("create-today-view")
                .px_0()
                .min_h(px(48.))
                .gap_2()
                .child(icon(Icon::Chart, 18., color::accent_ink()))
                .child(
                    text(copy("Personalize Today with AI", "让 AI 定制今天视图"))
                        .typo(Type::Body)
                        .text_color(color::accent_ink())
                        .flex_1()
                        .min_w(px(0.)),
                )
                .child(icon(Icon::ChevronRight, 16., color::muted()))
                .into_element()
            });
        };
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
            let first = &board.reports[0];
            let request = &first.request;
            let days = request.current.to.days_since(request.current.from) + 1;
            let span = if days == 1 {
                copy("Today", "今天").to_owned()
            } else {
                format!("{} {days} {}", copy("Last", "近"), copy("days", "天"))
            };
            let mut summary = format!("{span} · {}", request.reading_title());
            if matches!(
                request.group,
                Dimension::Nutrition | Dimension::Protein | Dimension::Paired
            ) {
                summary.push_str(copy(" · includes partial days", " · 含部分记录日"));
            }
            if let Some(filter) = request.spending.summary() {
                summary.push_str(&format!(" · {filter}"));
            }
            let figure = first.now.figure(request);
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
                    move || content(board.clone(), true, false),
                ))
                .into_element()
        })
    })
}
