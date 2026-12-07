//! Logical threads, historical segments and local review/search navigation.
//! A thread stays primary; archived context is a separately readable segment.

use super::{Panel, copy, delete_confirmation, report, title};
use crate::{
    data::{assistant, assistant_store::Status, clock},
    i18n::s,
    nav::{self, Route},
    ui::{
        Btn, Icon, IconBtn, Size, Type, Typo, color,
        field::text_input,
        icon, space,
        surface::{hairline, row_button},
    },
};
use nsh_core::prelude::*;

fn thread_name(main: bool, name: &str) -> String {
    if main {
        title().into()
    } else if name.trim().is_empty() {
        copy("New topic", "新建主题").into()
    } else {
        name.to_owned()
    }
}

pub(super) fn selected_title() -> String {
    let selected = assistant::selected_thread();
    assistant::thread_list()
        .into_iter()
        .find(|thread| Some(&thread.id) == selected.as_ref())
        .map_or_else(
            || title().into(),
            |thread| thread_name(thread.main, &thread.title),
        )
}

pub(super) fn latest(error: Signal<Option<String>>) -> bool {
    let result = assistant::segments()
        .into_iter()
        .find(|segment| segment.active)
        .map_or_else(
            || assistant::selected_thread().map_or(Ok(()), |id| assistant::select_thread(&id)),
            |segment| assistant::select_segment(&segment.id),
        );
    let ok = result.is_ok();
    report(error, result);
    ok
}

fn open(
    result: Result<(), String>,
    panel: Signal<Panel>,
    error: Signal<Option<String>>,
    thread: super::ThreadScroll,
) {
    if result.is_ok() {
        dismiss_keyboard();
        thread.offset.set(0.0);
        thread
            .following
            .set(assistant::history_focus().is_none() && assistant::capture_focus().is_none());
        panel.set(Panel::Chat);
    }
    report(error, result);
}

fn heading(label: &'static str) -> impl IntoElement {
    text(label).typo(Type::Headline).text_color(color::INK)
}

fn shortcut(
    glyph: Icon,
    label: &'static str,
    count: impl Fn() -> usize + 'static,
    action: impl Fn() + 'static,
) -> impl IntoElement {
    row_button(action)
        .min_h(px(52.0))
        .px_0()
        .child(icon(glyph, 19.0, color::MUTED))
        .child(text(label).typo(Type::Body).text_color(color::INK).flex_1())
        .child(
            text(move || count().to_string())
                .typo(Type::Subhead)
                .tabular_nums()
                .text_color(color::MUTED),
        )
        .child(icon(Icon::ChevronRight, 16.0, color::MUTED))
}

pub(super) fn directory(
    panel: Signal<Panel>,
    error: Signal<Option<String>>,
    start: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let thread_scroll = use_context::<super::ThreadScroll>().expect("conversation scroll context");
    let threads = computed(assistant::thread_list);
    let sections = computed(assistant::segments);
    let shown = signal(40usize);
    let query = signal(String::new());
    let submitted = signal(String::new());
    let hits = signal(Vec::new());
    let loading = signal(false);
    let generation = stored(0u64);
    let search = move || {
        let value = query.get_untracked().trim().to_owned();
        let ticket = generation.with(|next| {
            *next = next.wrapping_add(1);
            *next
        });
        hits.set(Vec::new());
        submitted.set(value.clone());
        if value.is_empty() {
            loading.set(false);
            return;
        }
        loading.set(true);
        error.set(None);
        dismiss_keyboard();
        spawn(async move {
            let result = assistant::search_messages_async(value.clone()).await;
            if generation.try_with(|next| *next) != Some(ticket) {
                return;
            }
            loading.try_set(false);
            if query
                .try_get()
                .is_none_or(|current| current.trim() != value)
            {
                return;
            }
            match result {
                Ok(items) => {
                    hits.try_set(items);
                }
                Err(problem) => {
                    error.try_set(Some(problem));
                }
            }
        });
    };
    let show_hits =
        move || !submitted.with(String::is_empty) && query.with(|v| v.trim() == submitted.get());
    scroll()
        .flex_1()
        .keyboard_dismiss_mode(KeyboardDismissMode::OnDrag)
        .child(
            view()
                .px(px(space::GUTTER))
                .pt_3()
                .pb_safe_area_plus(px(24.0))
                .gap_4()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            text_input(query)
                                .label(|| copy("Search messages", "搜索消息"))
                                .placeholder(|| copy("Search all threads", "搜索所有主题"))
                                .flex_1()
                                .min_w(px(0.0)),
                        )
                        .child(
                            IconBtn::new(Icon::Search, || copy("Search", "搜索").into())
                                .disabled(move || query.with(|s| s.trim().is_empty()))
                                .on_press(search),
                        ),
                )
                .child(
                    when(show_hits, move || {
                        view()
                            .gap_2()
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(heading(copy("Search results", "搜索结果")))
                                    .child(
                                        Btn::ghost()
                                            .size(Size::Small)
                                            .label(|| copy("Clear", "清除").into())
                                            .on_press(move || {
                                                generation.with(|ticket| {
                                                    *ticket = ticket.wrapping_add(1)
                                                });
                                                query.set(String::new());
                                                submitted.set(String::new());
                                                hits.set(Vec::new());
                                                loading.set(false);
                                            }),
                                    ),
                            )
                            .child(when(
                                move || loading.get(),
                                || {
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .child(crate::ui::feedback::spinner(
                                            14.0,
                                            color::ACCENT_INK,
                                        ))
                                        .child(
                                            text(copy("Searching messages…", "正在搜索消息…"))
                                                .typo(Type::Subhead)
                                                .text_color(color::MUTED),
                                        )
                                },
                            ))
                            .child(when(
                                move || !loading.get() && hits.with(Vec::is_empty),
                                || {
                                    text(copy("No matching messages.", "没有匹配的消息。"))
                                        .typo(Type::Subhead)
                                        .text_color(color::MUTED)
                                },
                            ))
                            .child(each(
                                move || hits.get(),
                                |hit| (hit.segment_id.clone(), hit.message_id.clone()),
                                move |hit, index| {
                                    view()
                                        .child(when(move || index.get() > 0, || hairline(0.0)))
                                        .child(
                                            row_button(move || {
                                                let hit = hit.get_untracked();
                                                open(
                                                    assistant::open_history_hit(
                                                        &hit.segment_id,
                                                        &hit.message_id,
                                                    ),
                                                    panel,
                                                    error,
                                                    thread_scroll,
                                                );
                                            })
                                            .px_0()
                                            .disabled(assistant::busy)
                                            .child(
                                                view()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .gap_1()
                                                    .child(
                                                        text(move || hit.get().text)
                                                            .number_of_lines(3)
                                                            .typo(Type::Body)
                                                            .text_color(color::INK),
                                                    )
                                                    .child(
                                                        text(move || {
                                                            let hit = hit.get();
                                                            let name = threads
                                                                .with(|items| {
                                                                    items
                                                                        .iter()
                                                                        .find(|t| {
                                                                            t.id == hit.thread_id
                                                                        })
                                                                        .map(|t| {
                                                                            thread_name(
                                                                                t.main, &t.title,
                                                                            )
                                                                        })
                                                                })
                                                                .unwrap_or_else(|| title().into());
                                                            format!(
                                                                "{name} · {}",
                                                                s().short_date(clock::day_of(
                                                                    hit.created_at_ms
                                                                ))
                                                            )
                                                        })
                                                        .typo(Type::Caption)
                                                        .text_color(color::MUTED),
                                                    ),
                                            )
                                            .child(icon(Icon::ChevronRight, 16.0, color::MUTED)),
                                        )
                                },
                            ))
                    })
                    .otherwise(move || {
                        view()
                            .gap_4()
                            .child(
                                view()
                                    .child(shortcut(
                                        Icon::Check,
                                        copy("Pending review", "待确认"),
                                        move || {
                                            threads.with(|items| {
                                                items.iter().map(|t| t.pending_count).sum()
                                            })
                                        },
                                        move || panel.set(Panel::Pending),
                                    ))
                                    .child(hairline(27.0))
                                    .child(shortcut(
                                        Icon::Bookmark,
                                        copy("Saved memories", "已保存的记忆"),
                                        assistant::memory_count,
                                        || nav::push(Route::SavedMemories),
                                    )),
                            )
                            .child(
                                view()
                                    .gap_2()
                                    .child(heading(copy("Main thread", "主线程")))
                                    .child(each(
                                        move || {
                                            threads.with(|items| {
                                                items
                                                    .iter()
                                                    .filter(|t| t.main)
                                                    .cloned()
                                                    .collect::<Vec<_>>()
                                            })
                                        },
                                        |thread| thread.id.clone(),
                                        move |thread, _| thread_row(thread, panel, error),
                                    )),
                            )
                            .child(when(
                                move || sections.with(Vec::len) > 1,
                                move || {
                                    shortcut(
                                        Icon::Archive,
                                        copy("Current thread history", "当前主题历史"),
                                        move || sections.with(Vec::len).saturating_sub(1),
                                        move || panel.set(Panel::Segments),
                                    )
                                },
                            ))
                            .child(
                                view()
                                    .gap_2()
                                    .child(
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .child(heading(copy("Topics", "专题")))
                                            .child(
                                                Btn::ghost()
                                                    .size(Size::Small)
                                                    .icon(Icon::Plus)
                                                    .label(|| copy("New topic", "新建主题").into())
                                                    .disabled(assistant::busy)
                                                    .on_press(start),
                                            ),
                                    )
                                    .child(when(
                                        move || threads.with(|items| items.iter().all(|t| t.main)),
                                        || {
                                            text(copy("No topics yet.", "还没有专题。"))
                                                .typo(Type::Subhead)
                                                .text_color(color::MUTED)
                                        },
                                    ))
                                    .child(each(
                                        move || {
                                            threads.with(|items| {
                                                items
                                                    .iter()
                                                    .filter(|t| !t.main)
                                                    .take(shown.get())
                                                    .cloned()
                                                    .collect::<Vec<_>>()
                                            })
                                        },
                                        |thread| thread.id.clone(),
                                        move |thread, index| {
                                            view()
                                                .child(when(
                                                    move || index.get() > 0,
                                                    || hairline(0.0),
                                                ))
                                                .child(thread_row(thread, panel, error))
                                        },
                                    ))
                                    .child(when(
                                        move || {
                                            threads.with(|items| {
                                                items.iter().filter(|t| !t.main).count()
                                            }) > shown.get()
                                        },
                                        move || {
                                            Btn::ghost()
                                                .label(|| {
                                                    copy("Show more topics", "显示更多专题").into()
                                                })
                                                .on_press(move || shown.update(|n| *n += 40))
                                        },
                                    )),
                            )
                    }),
                ),
        )
}

fn thread_row(
    thread: ReadSignal<assistant::ThreadSummary>,
    panel: Signal<Panel>,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let thread_scroll = use_context::<super::ThreadScroll>().expect("conversation scroll context");
    let active = move || {
        assistant::selected_thread().as_deref() == Some(thread.with(|t| t.id.clone()).as_str())
    };
    let name = move || thread.with(|t| thread_name(t.main, &t.title));
    view()
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            row_button(move || {
                open(
                    assistant::select_thread(&thread.get_untracked().id),
                    panel,
                    error,
                    thread_scroll,
                )
            })
            .px_3()
            .py_2()
            .min_h(px(62.0))
            .flex_1()
            .min_w(px(0.0))
            .rounded(px(14.0))
            .style_when(active, |s| s.bg(color::ACCENT_SOFT))
            .disabled(assistant::busy)
            .child(icon(Icon::Conversation, 19.0, color::MUTED))
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .gap(px(2.0))
                    .child(
                        text(name)
                            .number_of_lines(2)
                            .typo(Type::Body)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || {
                                if active() {
                                    color::ACCENT_INK
                                } else {
                                    color::INK
                                }
                            }),
                    )
                    .child(
                        text(move || {
                            thread.with(|t| {
                                let mut parts = Vec::new();
                                if t.main {
                                    parts.push(copy("Everyday thread", "日常对话").to_owned());
                                }
                                if t.updated_at_ms > 0 {
                                    parts.push(s().short_date(clock::day_of(t.updated_at_ms)));
                                }
                                match t.status {
                                    Status::Running => parts.push(copy("Working", "处理中").into()),
                                    Status::Interrupted => {
                                        parts.push(copy("Stopped", "已中断").into())
                                    }
                                    Status::Failed => parts.push(copy("Failed", "失败").into()),
                                    Status::Idle => {}
                                }
                                if t.pending_count > 0 {
                                    parts.push(
                                        if s().lang == crate::domain::recognition::Lang::Zh {
                                            format!("{} 条待确认", t.pending_count)
                                        } else {
                                            format!("{} pending", t.pending_count)
                                        },
                                    );
                                }
                                parts.join(" · ")
                            })
                        })
                        .typo(Type::Caption)
                        .text_color(color::MUTED),
                    ),
            )
            .child(when(active, || icon(Icon::Check, 16.0, color::ACCENT_INK))),
        )
        .child(when(
            move || !thread.with(|t| t.main),
            move || {
                IconBtn::new(Icon::Trash, || copy("Delete topic", "删除专题").into())
                    .disabled(assistant::busy)
                    .on_press(move || {
                        let selected = thread.get_untracked();
                        delete_confirmation(
                            copy("Delete this topic?", "删除此专题？"),
                            thread_name(false, &selected.title),
                            move || assistant::delete_topic(&selected.id),
                            error,
                        )
                    })
            },
        ))
}

pub(super) fn pending(panel: Signal<Panel>, error: Signal<Option<String>>) -> impl IntoElement {
    let thread = use_context::<super::ThreadScroll>().expect("conversation scroll context");
    let threads = assistant::thread_list();
    let result = assistant::pending_items();
    let items = match result {
        Ok(items) => items,
        Err(problem) => {
            error.set(Some(problem));
            Vec::new()
        }
    };
    let items = signal(items);
    let shown = signal(40usize);
    scroll().flex_1().child(
        view()
            .px(px(space::GUTTER))
            .py_3()
            .pb_safe_area_plus(px(24.0))
            .gap_2()
            .child(when(
                move || items.with(Vec::is_empty),
                || {
                    text(copy("Nothing waiting for review.", "没有待确认内容。"))
                        .typo(Type::Body)
                        .text_color(color::MUTED)
                },
            ))
            .child(each(
                move || {
                    items.with(|rows| rows.iter().take(shown.get()).cloned().collect::<Vec<_>>())
                },
                |item| (item.segment_id.clone(), item.id.clone()),
                move |item, index| {
                    let item = item.get_untracked();
                    let segment = item.segment_id.clone();
                    let id = item.id.clone();
                    let name = threads
                        .iter()
                        .find(|t| t.id == item.thread_id)
                        .map(|t| thread_name(t.main, &t.title))
                        .unwrap_or_else(|| title().into());
                    view()
                        .child(when(move || index.get() > 0, || hairline(0.0)))
                        .child(
                            row_button(move || {
                                let result = assistant::open_pending_item(&segment, &id);
                                open(result, panel, error, thread)
                            })
                            .test_id(&format!("assistant-pending-{}", index.get_untracked()))
                            .px_0()
                            .disabled(assistant::busy)
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .gap_1()
                                    .child(text(item.title).typo(Type::Body).text_color(color::INK))
                                    .child(text(name).typo(Type::Caption).text_color(color::MUTED)),
                            )
                            .child(icon(
                                Icon::ChevronRight,
                                16.0,
                                color::MUTED,
                            )),
                        )
                },
            ))
            .child(when(
                move || items.with(Vec::len) > shown.get(),
                move || {
                    Btn::ghost()
                        .label(|| copy("Show more pending items", "显示更多待处理内容").into())
                        .on_press(move || shown.update(|n| *n += 40))
                },
            )),
    )
}

pub(super) fn segments(panel: Signal<Panel>, error: Signal<Option<String>>) -> impl IntoElement {
    let thread_scroll = use_context::<super::ThreadScroll>().expect("conversation scroll context");
    let segments = computed(|| {
        let mut segments = assistant::segments();
        segments.sort_by_key(|segment| (!segment.active, std::cmp::Reverse(segment.updated_at_ms)));
        segments
    });
    let shown = signal(40usize);
    scroll().flex_1().child(
        view().px(px(space::GUTTER)).py_3().pb_safe_area_plus(px(24.0)).gap_2()
            .child(text(selected_title).typo(Type::Title).text_color(color::INK))
            .child(text(copy("Earlier sections remain part of this thread. Open one to read or review its pending items.", "历史段仍属于这个主题，可打开查看消息或处理待确认内容。"))
                .typo(Type::Subhead).text_color(color::MUTED))
            .child(each(
                move || segments.with(|rows| rows.iter().take(shown.get()).cloned().collect::<Vec<_>>()),
                |segment| segment.id.clone(),
                move |segment, index| {
                    view()
                        .child(when(move || index.get() > 0, || hairline(0.0)))
                        .child(row_button(move || open(assistant::select_segment(&segment.get_untracked().id), panel, error, thread_scroll))
                            .px_0().disabled(assistant::busy)
                            .child(view().flex_1().min_w(px(0.0)).gap_1()
                                .child(text(move || segment.with(|s| {
                                    if s.active { copy("Latest section", "最新段").into() }
                                    else if s.title.trim().is_empty() { copy("Earlier section", "历史段").into() }
                                    else { s.title.clone() }
                                })).number_of_lines(2).typo(Type::Body).text_color(color::INK))
                                .child(text(move || segment.with(|segment| {
                                    s().long_date(clock::day_of(segment.updated_at_ms))
                                })).typo(Type::Caption).text_color(color::MUTED)))
                            .child(icon(Icon::ChevronRight, 16.0, color::MUTED)))
                },
            ))
            .child(when(move || segments.with(Vec::len) > shown.get(), move || {
                Btn::ghost().label(|| copy("Show more sections", "显示更多历史段").into())
                    .on_press(move || shown.update(|n| *n += 40))
            })),
    )
}
