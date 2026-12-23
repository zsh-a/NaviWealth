//! A user-facing task directory over durable local task and artifact identities.
//! Opening a row never starts a model request; the host resolves its exact source.

use super::{Panel, ThreadScroll, copy, thread_directory, title};
use crate::{
    features::{
        assistant,
        assistant::{ArtifactKind, ArtifactStatus, TaskArtifact, TaskStatus, TaskSummary},
    },
    i18n::s,
    infrastructure::clock,
    ui::{
        Btn, Icon, Size, Type, Typo, color,
        feedback::spinner,
        icon, space,
        surface::{card, hairline, inset_hairline, row_button},
    },
};
use nsh_core::prelude::*;

fn task_status(status: &TaskStatus) -> (&'static str, AdaptiveColor) {
    match status {
        TaskStatus::Running => (copy("In progress", "进行中"), color::accent_ink()),
        TaskStatus::AwaitingInput => (copy("Waiting for input", "等待补充"), color::caution()),
        TaskStatus::AwaitingConfirmation => (copy("Needs review", "待确认"), color::caution()),
        TaskStatus::Completed => (copy("Completed", "已完成"), color::positive()),
        TaskStatus::Failed => (copy("Failed", "失败"), color::danger()),
        TaskStatus::Interrupted => (copy("Interrupted", "已中断"), color::caution()),
        TaskStatus::Cancelled => (copy("Cancelled", "已取消"), color::muted()),
    }
}

fn artifact_status(status: &ArtifactStatus) -> (&'static str, AdaptiveColor) {
    match status {
        ArtifactStatus::Pending => (copy("Pending", "待处理"), color::caution()),
        ArtifactStatus::Completed => (copy("Completed", "已完成"), color::positive()),
        ArtifactStatus::Dismissed => (copy("Dismissed", "已忽略"), color::muted()),
        ArtifactStatus::Undone => (copy("Undone", "已撤销"), color::muted()),
        ArtifactStatus::Unavailable => (copy("Unavailable", "不可用"), color::muted()),
    }
}

fn artifact_glyph(kind: &ArtifactKind) -> Icon {
    match kind {
        ArtifactKind::Question => Icon::Conversation,
        ArtifactKind::MemoryProposal => Icon::Bookmark,
        ArtifactKind::RecordProposal | ArtifactKind::Capture => Icon::Receipt,
        ArtifactKind::ExtensionProposal | ArtifactKind::ExtensionReceipt => Icon::Chip,
        ArtifactKind::EventReviewReceipt => Icon::Pulse,
        ArtifactKind::ModelTaskReceipt => Icon::List,
        ArtifactKind::Response => Icon::Conversation,
    }
}

fn thread_name(id: &str) -> String {
    assistant::thread_list()
        .into_iter()
        .find(|thread| thread.id == id)
        .map(|thread| {
            if thread.main {
                title().into()
            } else {
                thread.title
            }
        })
        .unwrap_or_else(|| title().into())
}

pub(super) fn page(
    panel: Signal<Panel>,
    selected: Signal<Option<TaskSummary>>,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let thread = use_context::<ThreadScroll>().expect("conversation scroll context");
    let was_busy = stored(false);
    effect(move || {
        let busy = assistant::busy();
        if was_busy.replace(busy)
            && !busy
            && let Some(task) = selected
                .get_untracked()
                .filter(|task| task.status == TaskStatus::Running)
        {
            spawn(async move {
                if let Ok(items) =
                    assistant::task_list_page(Some(task.thread_id.clone()), 0, 41).await
                    && selected
                        .try_get()
                        .flatten()
                        .as_ref()
                        .is_some_and(|current| current.id == task.id)
                    && let Some(updated) = items.into_iter().find(|item| item.id == task.id)
                {
                    selected.try_set(Some(updated));
                }
            });
        }
    });
    dynamic(move || {
        if let Some(task) = selected.get() {
            detail(task, panel, error, thread).into_element()
        } else {
            list(selected, error).into_element()
        }
    })
}

fn loading_row() -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .py_2()
        .child(spinner(14.0, color::accent_ink()))
        .child(
            text(copy("Loading tasks…", "正在加载任务…"))
                .typo(Type::Subhead)
                .text_color(color::muted()),
        )
}

fn list(selected: Signal<Option<TaskSummary>>, error: Signal<Option<String>>) -> impl IntoElement {
    let rows = signal(Vec::<TaskSummary>::new());
    let loading = signal(false);
    let loaded = signal(false);
    let failed = signal(false);
    let more = signal(true);
    let generation = stored(0u64);
    let load = move || {
        if loading.get_untracked() || !more.get_untracked() {
            return;
        }
        let offset = rows.with_untracked(Vec::len);
        let ticket = generation.with(|generation| {
            *generation = generation.wrapping_add(1);
            *generation
        });
        loading.set(true);
        failed.set(false);
        spawn(async move {
            let result = assistant::task_list_page(None, offset, 41).await;
            if generation.try_with(|generation| *generation) != Some(ticket) {
                return;
            }
            loading.try_set(false);
            match result {
                Ok(items) => {
                    more.set(items.len() > 40);
                    rows.update(|rows| rows.extend(items.into_iter().take(40)));
                    loaded.try_set(true);
                    error.try_set(None);
                }
                Err(problem) => {
                    failed.try_set(true);
                    error.try_set(Some(problem));
                }
            }
        });
    };
    // Query once on entry and when a real run completes, never on streaming
    // token deltas. Re-fetch the newest page because completion may reorder it.
    let was_busy = stored(None::<bool>);
    effect(move || {
        let busy = assistant::busy();
        let prior = was_busy.replace(Some(busy));
        if prior.is_none() {
            untracked(load);
        } else if prior == Some(true) && !busy {
            untracked(|| {
                generation.with(|generation| *generation = generation.wrapping_add(1));
                loading.set(false);
                rows.set(Vec::new());
                more.set(true);
                loaded.set(false);
                load();
            });
        }
    });
    let threads = computed(assistant::thread_list);
    scroll().flex_1().child(
        view()
            .px(px(space::GUTTER))
            .py_3()
            .pb_safe_area_plus(px(24.0))
            .gap_2()
            .child(when(
                move || !loading.get() && loaded.get() && rows.with(Vec::is_empty),
                || {
                    crate::ui::feedback::empty_state(Icon::List, || {
                        copy("No tasks yet.", "还没有任务。").into()
                    })
                },
            ))
            .child(
                super::thread_view::continuous_rows(
                    move || rows.get(),
                    |task| task.id.clone(),
                    move |task, index| {
                        view()
                            .child(when(move || index.get() > 0, || hairline(0.0)))
                            .child(
                                crate::ui::compact::row(move || {
                                    selected.set(Some(task.get_untracked()))
                                })
                                .test_id(&format!("assistant-task-{}", index.get_untracked()))
                                .child(
                                    view()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .gap_1()
                                        .child(
                                            text(move || task.get().title)
                                                .typo(Type::Body)
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(color::ink())
                                                .number_of_lines(2),
                                        )
                                        .child(
                                            view()
                                                .flex_row()
                                                .flex_wrap()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    text(move || {
                                                        let task = task.get();
                                                        let name = threads
                                                            .with(|rows| {
                                                                rows.iter()
                                                                    .find(|t| {
                                                                        t.id == task.thread_id
                                                                    })
                                                                    .map(|t| {
                                                                        if t.main {
                                                                            title().into()
                                                                        } else {
                                                                            t.title.clone()
                                                                        }
                                                                    })
                                                            })
                                                            .unwrap_or_else(|| title().into());
                                                        format!(
                                                            "{name} · {}",
                                                            s().short_date(clock::day_of(
                                                                task.updated_at_ms
                                                            ))
                                                        )
                                                    })
                                                    .typo(Type::Caption)
                                                    .text_color(color::muted()),
                                                )
                                                .child(
                                                    text(move || {
                                                        task.with(|t| task_status(&t.status).0)
                                                    })
                                                    .typo(Type::Caption)
                                                    .text_color(move || {
                                                        task.with(|t| task_status(&t.status).1)
                                                    }),
                                                ),
                                        )
                                        .child(when(
                                            move || task.with(|t| t.pending_count > 0),
                                            move || {
                                                text(move || {
                                                    let count = task.get().pending_count;
                                                    if crate::i18n::s().lang
                                                        == navi_health::recognition::Lang::Zh
                                                    {
                                                        format!("{count} 条待处理")
                                                    } else {
                                                        format!("{count} pending")
                                                    }
                                                })
                                                .typo(Type::Caption)
                                                .text_color(color::caution())
                                            },
                                        )),
                                )
                                .child(icon(
                                    Icon::ChevronRight,
                                    16.0,
                                    color::muted(),
                                )),
                            )
                    },
                )
                .on_load_more(move || {
                    if !failed.get_untracked() {
                        load();
                    }
                }),
            )
            .child(when(move || loading.get(), loading_row))
            .child(when(
                move || !loading.get() && failed.get(),
                move || {
                    Btn::ghost()
                        .label(|| copy("Retry", "重试").into())
                        .on_press(load)
                },
            )),
    )
}

fn detail(
    task: TaskSummary,
    panel: Signal<Panel>,
    error: Signal<Option<String>>,
    thread: ThreadScroll,
) -> impl IntoElement {
    let artifacts = signal(Vec::<TaskArtifact>::new());
    let loading = signal(true);
    let loaded = signal(false);
    let retry = signal(0u64);
    let task_id = task.id.clone();
    effect(move || {
        retry.get();
        let id = task_id.clone();
        loading.set(true);
        spawn(async move {
            let result = assistant::task_artifacts(id).await;
            if loading.try_set(false) {
                match result {
                    Ok(mut items) => {
                        // Keep source order within each group, with reviewable results first.
                        items.sort_by_key(|item| item.status != ArtifactStatus::Pending);
                        artifacts.try_set(items);
                        loaded.try_set(true);
                        error.try_set(None);
                    }
                    Err(problem) => {
                        loaded.try_set(false);
                        error.try_set(Some(problem));
                    }
                }
            }
        });
    });
    let status = task_status(&task.status);
    let completed = task.status == TaskStatus::Completed;
    let metadata = format!(
        "{} · {}",
        thread_name(&task.thread_id),
        s().long_date(clock::day_of(task.updated_at_ms))
    );
    let open_task = task.clone();
    scroll().flex_1().child(
        view()
            .px(px(space::GUTTER))
            .py_3()
            .pb_safe_area_plus(px(24.0))
            .gap_3()
            .child(
                view()
                    .gap_2()
                    .child(
                        text(task.title.clone())
                            .typo(Type::LargeTitle)
                            .text_color(color::ink()),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                view()
                                    .size(px(6.0))
                                    .rounded_full()
                                    .bg(status.1)
                                    .accessibility_elements_hidden(true),
                            )
                            .child(text(status.0).typo(Type::Subhead).text_color(status.1)),
                    )
                    .child(
                        text(metadata)
                            .typo(Type::Caption)
                            .text_color(color::muted()),
                    )
                    .child((task.attempt_count > 1 || task.turn_count > 1).then(|| {
                        text(
                            if crate::i18n::s().lang == navi_health::recognition::Lang::Zh {
                                format!("{} 轮 · {} 次尝试", task.turn_count, task.attempt_count)
                            } else {
                                format!(
                                    "{} {} · {} {}",
                                    task.turn_count,
                                    if task.turn_count == 1 {
                                        "turn"
                                    } else {
                                        "turns"
                                    },
                                    task.attempt_count,
                                    if task.attempt_count == 1 {
                                        "attempt"
                                    } else {
                                        "attempts"
                                    }
                                )
                            },
                        )
                        .typo(Type::Subhead)
                        .text_color(color::body())
                    }))
                    .child(
                        Btn::tonal()
                            .size(Size::Small)
                            .icon(Icon::Conversation)
                            .label(|| copy("View in thread", "在对话中查看").into())
                            .disabled(assistant::busy)
                            .on_press(move || {
                                thread_directory::open(
                                    assistant::open_task(&open_task),
                                    panel,
                                    error,
                                    thread,
                                )
                            })
                            .self_start(),
                    ),
            )
            .child(hairline(0.0))
            .child(
                text(copy("Outputs and actions", "结果与操作"))
                    .typo(Type::Headline)
                    .text_color(color::ink()),
            )
            .child(when(
                move || loaded.get() && artifacts.with(Vec::is_empty),
                || {
                    text(copy(
                        "No saved outputs for this task.",
                        "此任务还没有结果。",
                    ))
                    .typo(Type::Subhead)
                    .text_color(color::muted())
                },
            ))
            .child(when(
                move || !artifacts.with(Vec::is_empty),
                move || {
                    card()
                        .overflow_hidden()
                        .child(super::thread_view::continuous_rows(
                            move || artifacts.get(),
                            |artifact| artifact.id.clone(),
                            move |artifact, index| {
                                view()
                                    .child(when(
                                        move || index.get() > 0,
                                        || inset_hairline(46.0, space::CARD),
                                    ))
                                    .child(
                                        row_button(move || {
                                            thread_directory::open(
                                                assistant::open_task_artifact(
                                                    &artifact.get_untracked(),
                                                ),
                                                panel,
                                                error,
                                                thread,
                                            )
                                        })
                                        .test_id(&artifact.with_untracked(|a| {
                                            format!(
                                                "assistant-task-artifact-{:?}-{}",
                                                a.kind, a.source_id
                                            )
                                        }))
                                        .disabled(move || {
                                            assistant::busy()
                                                || artifact.with(|a| {
                                                    a.status == ArtifactStatus::Unavailable
                                                })
                                        })
                                        .child(dynamic(move || {
                                            icon(
                                                artifact_glyph(&artifact.get().kind),
                                                18.0,
                                                artifact.with(|a| artifact_status(&a.status).1),
                                            )
                                            .into_element()
                                        }))
                                        .child(
                                            view()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .gap_1()
                                                .child(
                                                    text(move || artifact.get().label)
                                                        .typo(Type::Body)
                                                        .text_color(color::ink()),
                                                )
                                                .child(when(
                                                    move || {
                                                        !completed
                                                            || artifacts.with(|rows| rows.len()) > 1
                                                            || artifact.with(|a| {
                                                                a.status
                                                                    != ArtifactStatus::Completed
                                                            })
                                                    },
                                                    move || {
                                                        text(move || {
                                                            artifact.with(|a| {
                                                                artifact_status(&a.status).0
                                                            })
                                                        })
                                                        .typo(Type::Caption)
                                                        .text_color(move || {
                                                            artifact.with(|a| {
                                                                artifact_status(&a.status).1
                                                            })
                                                        })
                                                    },
                                                )),
                                        )
                                        .child(when(
                                            move || {
                                                artifact.with(|a| {
                                                    a.status != ArtifactStatus::Unavailable
                                                })
                                            },
                                            || icon(Icon::ChevronRight, 16.0, color::muted()),
                                        )),
                                    )
                            },
                        ))
                },
            ))
            .child(when(move || loading.get(), loading_row))
            .child(when(
                move || !loading.get() && !loaded.get(),
                move || {
                    Btn::ghost()
                        .label(|| copy("Retry", "重试").into())
                        .on_press(move || retry.update(|n| *n += 1))
                },
            )),
    )
}
