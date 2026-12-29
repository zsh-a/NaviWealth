//! Logical threads, historical segments and local review/search navigation.
//! A thread stays primary; archived context is a separately readable segment.

use super::{Panel, copy, delete_confirmation, report, title};
use crate::features::settings::preferences;
use crate::{
    features::{assistant, assistant::model::Status},
    i18n::s,
    infrastructure::clock,
    shell::{nav, nav::Route},
    ui::{
        Btn, Icon, IconBtn, Size, Type, Typo, color, icon, space,
        surface::{hairline, inset_hairline, row_button},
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
    if assistant::state().with(|s| s.starting_topic) {
        return copy("New topic", "新建主题").into();
    }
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

pub(super) fn open(
    result: Result<(), String>,
    panel: Signal<Panel>,
    error: Signal<Option<String>>,
    _thread: super::ThreadScroll,
) {
    if result.is_ok() {
        dismiss_keyboard();
        panel.set(Panel::Chat);
    }
    report(error, result);
}

fn heading(label: &'static str) -> impl IntoElement {
    text(label).typo(Type::Headline).text_color(color::ink())
}

fn shortcut(
    glyph: Icon,
    label: &'static str,
    count: impl Fn() -> usize + Copy + 'static,
    action: impl Fn() + 'static,
) -> impl IntoElement {
    row_button(action)
        .min_h(px(48.0))
        .child(icon(glyph, 19.0, color::muted()))
        .child(
            text(label)
                .typo(Type::Body)
                .text_color(color::ink())
                .flex_1(),
        )
        .child(when(
            move || count() > 0,
            move || {
                text(move || count().to_string())
                    .typo(Type::Subhead)
                    .tabular_nums()
                    .text_color(color::muted())
            },
        ))
        .child(icon(Icon::ChevronRight, 16.0, color::muted()))
}

/// The model in use, and the way to change it.
fn model_row(panel: Signal<Panel>) -> impl IntoElement {
    use crate::features::models::ui::model_picker::active_name;
    when(assistant::ready, move || {
        row_button(move || {
            dismiss_keyboard();
            panel.set(Panel::Chat);
            crate::shell::presentation::present(crate::shell::presentation::Task::ModelPicker);
        })
        .disabled(preferences::model_switch_blocked)
        .accessibility_label(|| {
            Some(format!("{}, {}", copy("Switch model", "切换模型"), active_name()).into())
        })
        .min_h(px(48.0))
        .child(icon(Icon::Assistant, 19.0, color::muted()))
        .child(
            text(copy("Model", "模型"))
                .typo(Type::Body)
                .text_color(color::ink()),
        )
        .child(
            text(|| active_name().to_string())
                .typo(Type::Subhead)
                .number_of_lines(1)
                .text_right()
                .text_color(color::muted())
                .flex_1()
                .min_w(px(0.0)),
        )
        .child(icon(Icon::ChevronRight, 16.0, color::muted()))
    })
}

pub(super) fn directory(
    panel: Signal<Panel>,
    error: Signal<Option<String>>,
    start: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let thread_scroll = use_context::<super::ThreadScroll>().expect("conversation scroll context");
    let archived = signal(false);
    let threads = computed(assistant::thread_list);
    let pending = computed(move || {
        threads.with(|items| items.iter().map(|t| t.pending_count).sum::<usize>())
    });
    let archive_count = computed(move || {
        preferences::with(|s| {
            let prefs = &s.topics;
            threads.with(|items| {
                items
                    .iter()
                    .filter(|t| !t.main && prefs.archived.contains(&t.id))
                    .count()
            })
        })
    });
    let topics = computed(move || {
        let prefs = preferences::with(|s| s.topics.clone());
        let show_archive = archived.get();
        let mut rows = threads
            .get()
            .into_iter()
            .filter(|t| !t.main && prefs.archived.contains(&t.id) == show_archive)
            .collect::<Vec<_>>();
        rows.sort_by_key(|t| !prefs.pinned.contains(&t.id));
        rows
    });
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
    let clear = move || {
        generation.with(|ticket| *ticket = ticket.wrapping_add(1));
        query.set(String::new());
        submitted.set(String::new());
        hits.set(Vec::new());
        loading.set(false);
        error.set(None);
    };
    let show_hits =
        move || !submitted.with(String::is_empty) && query.with(|v| v.trim() == submitted.get());
    crate::ui::surface::form_scroll().flex_1().child(
        view()
            .px(px(space::GUTTER))
            .pt_3()
            .pb_safe_area_plus(px(24.0))
            .gap_4()
            .child(crate::ui::field::search_field(
                query,
                "assistant-thread-search",
                || copy("Search messages", "搜索消息"),
                copy("Search all threads", "搜索所有主题"),
                false,
                Some(search),
                clear,
            ))
            .child(
                when(show_hits, move || {
                    view()
                        .gap_2()
                        .child(heading(copy("Search results", "搜索结果")))
                        .child(when(
                            move || loading.get(),
                            || {
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(crate::ui::feedback::spinner(14.0, color::accent_ink()))
                                    .child(
                                        text(copy("Searching messages…", "正在搜索消息…"))
                                            .typo(Type::Subhead)
                                            .text_color(color::muted()),
                                    )
                            },
                        ))
                        .child(when(
                            move || !loading.get() && hits.with(Vec::is_empty),
                            || {
                                crate::ui::feedback::empty_state(Icon::Search, || {
                                    copy("No matching messages.", "没有匹配的消息。").into()
                                })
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
                                                        .text_color(color::ink()),
                                                )
                                                .child(
                                                    text(move || {
                                                        let hit = hit.get();
                                                        let name = threads
                                                            .with(|items| {
                                                                items
                                                                    .iter()
                                                                    .find(|t| t.id == hit.thread_id)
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
                                                    .text_color(color::muted()),
                                                ),
                                        )
                                        .child(icon(
                                            Icon::ChevronRight,
                                            16.0,
                                            color::faint(),
                                        )),
                                    )
                            },
                        ))
                })
                .otherwise(move || {
                    view()
                        .gap_4()
                        .child(view().gap_2().child(each(
                            move || {
                                threads.with(|items| {
                                    items.iter().filter(|t| t.main).cloned().collect::<Vec<_>>()
                                })
                            },
                            |thread| thread.id.clone(),
                            move |thread, _| thread_row(thread, panel, error),
                        )))
                        .child(
                            view()
                                .gap_2()
                                .child(when(
                                    move || archived.get(),
                                    move || {
                                        Btn::ghost()
                                            .size(Size::Small)
                                            .icon(Icon::ChevronLeft)
                                            .label(|| copy("Back to topics", "返回专题").into())
                                            .on_press(move || archived.set(false))
                                    },
                                ))
                                .child(when(
                                    move || !archived.get(),
                                    move || {
                                        Btn::ghost()
                                            .size(Size::Small)
                                            .icon(Icon::Plus)
                                            .label(|| copy("New topic", "新建主题").into())
                                            .disabled(assistant::busy)
                                            .on_press(start)
                                    },
                                ))
                                .child(when(
                                    move || archived.get() && topics.with(Vec::is_empty),
                                    || {
                                        text(copy("No archived topics", "暂无归档"))
                                            .typo(Type::Subhead)
                                            .text_color(color::muted())
                                    },
                                ))
                                .child(super::thread_view::continuous_rows(
                                    move || topics.get(),
                                    |thread| thread.id.clone(),
                                    move |thread, index| {
                                        view()
                                            .child(dynamic(move || {
                                                let section = |t: &assistant::ThreadSummary| {
                                                    if archived.get() {
                                                        copy("Archived", "已归档")
                                                    } else if preferences::with(|s| {
                                                        s.topics.pinned.contains(&t.id)
                                                    }) {
                                                        copy("Pinned", "置顶")
                                                    } else {
                                                        match clock::today().days_since(
                                                            clock::day_of(t.updated_at_ms),
                                                        ) {
                                                            ..=0 => copy("Today", "今天"),
                                                            1 => copy("Yesterday", "昨天"),
                                                            2..=6 => copy("Last 7 days", "近七天"),
                                                            _ => copy("Earlier", "更早"),
                                                        }
                                                    }
                                                };
                                                let label = thread.with(section);
                                                let previous = topics.with(|items| {
                                                    index
                                                        .get()
                                                        .checked_sub(1)
                                                        .and_then(|i| items.get(i))
                                                        .map(section)
                                                });
                                                (previous != Some(label)).then(|| {
                                                    text(label)
                                                        .typo(Type::Label)
                                                        .text_color(color::muted())
                                                        .pt_3()
                                                        .pb_1()
                                                        .px_2()
                                                })
                                            }))
                                            .child(thread_row(thread, panel, error))
                                    },
                                )),
                        )
                        .child(when(
                            move || pending.get() > 0,
                            move || {
                                shortcut(
                                    Icon::Check,
                                    copy("Drafts & approvals", "草稿与待确认"),
                                    move || pending.get(),
                                    move || panel.set(Panel::Pending),
                                )
                            },
                        ))
                        .child(
                            view()
                                .pt_2()
                                .overflow_hidden()
                                .child(when(
                                    move || !archived.get() && archive_count.get() > 0,
                                    move || {
                                        shortcut(
                                            Icon::Archive,
                                            copy("Archived", "已归档"),
                                            move || archive_count.get(),
                                            move || archived.set(true),
                                        )
                                    },
                                ))
                                .child(model_row(panel))
                                .child(shortcut(
                                    Icon::Chart,
                                    copy("Local analysis", "本地分析"),
                                    || 0,
                                    move || {
                                        dismiss_keyboard();
                                        panel.set(Panel::Chat);
                                        nav::push(Route::LocalAnalysis);
                                    },
                                ))
                                .child(shortcut(
                                    Icon::Bolt,
                                    copy("Saved commands", "常用指令"),
                                    || {
                                        let w = assistant::studio::workspace();
                                        w.skills.len() + w.routines.len()
                                    },
                                    move || {
                                        dismiss_keyboard();
                                        panel.set(Panel::Chat);
                                        nav::push(Route::Commands);
                                    },
                                ))
                                .child(
                                    row_button(move || panel.set(Panel::Tasks))
                                        .min_h(px(48.0))
                                        .child(icon(Icon::List, 19.0, color::muted()))
                                        .child(
                                            text(copy("Tasks", "任务"))
                                                .typo(Type::Body)
                                                .text_color(color::ink())
                                                .flex_1(),
                                        )
                                        .child(icon(Icon::ChevronRight, 16.0, color::faint())),
                                )
                                .child(inset_hairline(48.0, space::CARD))
                                .child(shortcut(
                                    Icon::Bookmark,
                                    copy("Saved memories", "已保存的记忆"),
                                    assistant::memory_count,
                                    move || {
                                        panel.set(Panel::Chat);
                                        nav::push(Route::SavedMemories(None))
                                    },
                                ))
                                .child(shortcut(
                                    Icon::Gear,
                                    copy("Settings", "设置"),
                                    || 0,
                                    move || {
                                        panel.set(Panel::Chat);
                                        nav::push(Route::Settings)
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
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .role(AccessibilityRole::Button)
                .active(|s| s.opacity(0.65))
                .on_press(move || {
                    if assistant::busy() {
                        return;
                    }
                    open(
                        assistant::select_thread(&thread.get_untracked().id),
                        panel,
                        error,
                        thread_scroll,
                    )
                })
                .px_3()
                .py_2()
                .on_long_press(move || manage(thread, error))
                .min_h(px(56.0))
                .flex_1()
                .min_w(px(0.0))
                .rounded(px(14.0))
                .style_when(active, |s| s.bg(color::accent_soft()))
                .child(icon(Icon::Conversation, 19.0, move || {
                    if active() {
                        color::accent_ink()
                    } else {
                        color::muted()
                    }
                }))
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
                                        color::accent_ink()
                                    } else {
                                        color::ink()
                                    }
                                }),
                        )
                        .child(when(
                            move || {
                                thread.with(|t| {
                                    !t.main
                                        || t.updated_at_ms > 0
                                        || t.pending_count > 0
                                        || t.status != Status::Idle
                                })
                            },
                            move || {
                                text(move || {
                                    thread.with(|t| {
                                        let mut parts = Vec::new();
                                        if preferences::with(|s| s.topics.pinned.contains(&t.id)) {
                                            parts.push(copy("Pinned", "置顶").into());
                                        }
                                        if t.updated_at_ms > 0 {
                                            parts.push(
                                                s().short_date(clock::day_of(t.updated_at_ms)),
                                            );
                                        }
                                        match t.status {
                                            Status::Running => {
                                                parts.push(copy("Working", "处理中").into())
                                            }
                                            Status::Interrupted => {
                                                parts.push(copy("Stopped", "已中断").into())
                                            }
                                            Status::Failed => {
                                                parts.push(copy("Failed", "失败").into())
                                            }
                                            Status::Idle => {}
                                        }
                                        if t.pending_count > 0 {
                                            parts.push(
                                                if s().lang == navi_health::recognition::Lang::Zh {
                                                    format!("{} 项待处理", t.pending_count)
                                                } else {
                                                    format!("{} pending", t.pending_count)
                                                },
                                            );
                                        }
                                        parts.join(" · ")
                                    })
                                })
                                .typo(Type::Caption)
                                .text_color(color::muted())
                            },
                        )),
                )
                .child(when(active, || {
                    icon(Icon::Check, 16.0, color::accent_ink())
                })),
        )
        .child(when(
            move || !thread.with(|t| t.main),
            move || {
                IconBtn::new(Icon::More, || copy("Topic options", "专题选项").into())
                    .disabled(assistant::busy)
                    .on_press(move || manage(thread, error))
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
    scroll().flex_1().child(
        view()
            .px(px(space::GUTTER))
            .py_3()
            .pb_safe_area_plus(px(24.0))
            .gap_2()
            .child(when(
                move || items.with(Vec::is_empty),
                || {
                    crate::ui::feedback::empty_state(Icon::Check, || {
                        copy("Nothing waiting for review.", "没有待处理内容。").into()
                    })
                },
            ))
            .child(super::thread_view::continuous_rows(
                move || items.get(),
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
                                    .child(
                                        text(item.title).typo(Type::Body).text_color(color::ink()),
                                    )
                                    .child(
                                        text(name).typo(Type::Caption).text_color(color::muted()),
                                    ),
                            )
                            .child(icon(
                                Icon::ChevronRight,
                                16.0,
                                color::muted(),
                            )),
                        )
                },
            )),
    )
}

fn organize(id: String, archive: bool) -> Result<(), String> {
    let live = assistant::thread_list();
    preferences::edit(|s| {
        let order = &mut s.topics;
        let ids = if archive {
            &mut order.archived
        } else {
            &mut order.pinned
        };
        if !ids.remove(&id) {
            ids.insert(id);
        }
        order.archived.retain(|id| live.iter().any(|t| &t.id == id));
        order.pinned.retain(|id| live.iter().any(|t| &t.id == id));
    })
}

fn manage(thread: ReadSignal<assistant::ThreadSummary>, error: Signal<Option<String>>) {
    let selected = thread.get_untracked();
    if selected.main || assistant::busy() {
        return;
    }
    crate::ui::haptics::selection();
    let prefs = untracked(|| preferences::with(|s| s.topics.clone()));
    let id = selected.id;
    let title = thread_name(false, &selected.title);
    let sheet = super::Actions::new(title.clone())
        .action("rename", copy("Rename", "重命名"))
        .action(
            "pin",
            if prefs.pinned.contains(&id) {
                copy("Unpin", "取消置顶")
            } else {
                copy("Pin", "置顶")
            },
        )
        .action(
            "archive",
            if prefs.archived.contains(&id) {
                copy("Unarchive", "移出归档")
            } else {
                copy("Archive", "归档")
            },
        )
        .destructive("delete", copy("Delete topic", "删除专题"))
        .show();
    spawn(async move {
        match sheet.await.ok() {
            Some("pin") => report(error, organize(id, false)),
            Some("archive") => report(error, organize(id, true)),
            Some("rename") => {
                let reply = nsh_base::alert_dialog()
                    .title(copy("Rename topic", "重命名专题"))
                    .input(
                        nsh_base::AlertDialogInput::new()
                            .default_value(title)
                            .required(true)
                            .select_text_on_focus(true),
                    )
                    .action("save", copy("Save", "保存"))
                    .cancel("cancel", s().cancel)
                    .show()
                    .await;
                if let Ok(r) = reply
                    && r.action.as_deref() == Some("save")
                    && let Some(value) = r.value
                {
                    report(
                        error,
                        assistant::directory::rename(&id, value.trim().to_owned()),
                    );
                }
            }
            Some("delete") => delete_confirmation(
                copy("Delete this topic?", "删除此专题？"),
                title,
                move || assistant::delete_topic(&id),
                error,
            ),
            _ => {}
        }
    });
}
