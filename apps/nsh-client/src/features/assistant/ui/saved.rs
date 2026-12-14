//! Editing and scoping approved memories.
use super::*;
use crate::features::assistant::{memory, model::Memory};
mod history;
use crate::ui::segmented::{Segment, segmented};

/// An approximate match only changes the choice offered to the owner.
pub(super) fn choose_update(
    text: &str,
    rule: Option<&assistant::MemoryRule>,
    save: impl FnOnce(Option<Memory>) + 'static,
) {
    let Some(old) = assistant::related_memory(text, rule) else {
        return save(None);
    };
    let answer = alert_dialog()
        .title(copy("Update a similar memory?", "更新相似记忆？"))
        .description(format!(
            "{}\n{}\n\n{}\n{}",
            studio::memory_scope(&old),
            old.text,
            copy("New text", "新内容"),
            text
        ))
        .action("replace", copy("Update existing", "更新原记忆"))
        .action(
            "keep",
            copy("Save separately in all threads", "另存为全部主题记忆"),
        )
        .cancel("cancel", s().cancel)
        .show();
    spawn(async move {
        match answer.await.ok().and_then(|r| r.action).as_deref() {
            Some("replace") => save(Some(old)),
            Some("keep") => save(None),
            _ => {}
        }
    });
}

#[derive(Clone, Copy, PartialEq)]
enum Filter {
    All,
    Preferences,
    Expired,
}

/// The one management page, opened by Settings or the History shortcut.
#[derive(Clone, Default, PartialEq)]
struct MemoryForm {
    input: String,
    editing: Option<Memory>,
    correction: bool,
}

pub(crate) fn memories_page() -> NavPage {
    use crate::ui::sheet::{SheetMode, initial_focus, retained, sheet_header, task_sheet};

    // Only an explicit Save changes durable memory. Closing the editor or
    // leaving this page preserves the draft for this app lifetime.
    let filter = signal(Filter::All);
    let form = global::<MemoryForm>();
    let previous = form.get_untracked();
    let input = signal(previous.input);
    let editing = signal(previous.editing);
    let correction = signal(previous.correction);
    let inspecting = signal(None::<Memory>);
    let error = signal(None::<String>);
    let editor_error = signal(None::<String>);
    let open = signal(false);
    let has_draft = move || editing.get().is_some() || input.with(|s| !s.is_empty());
    effect(move || {
        form.set(MemoryForm {
            input: input.get(),
            editing: editing.get(),
            correction: correction.get(),
        });
    });
    let close = move || {
        dismiss_keyboard();
        open.set(false);
        editor_error.set(None);
    };
    let discard = move || {
        input.set(String::new());
        editing.set(None);
        correction.set(false);
        close();
    };
    let back = move || {
        if open.get_untracked() {
            close();
        } else if inspecting.get_untracked().is_some() {
            inspecting.set(None);
            error.set(None);
        } else {
            nav::pop();
        }
    };
    let title = move || {
        if editing.get().is_some() {
            copy("Edit memory", "编辑记忆")
        } else {
            copy("Add memory", "添加记忆")
        }
    };
    crate::features::settings::ui::kit::page_with_overlay(
        move || {
            if inspecting.get().is_some() {
                copy("Version history", "版本历史")
            } else {
                copy("Saved memories", "已保存的记忆")
            }
        },
        back,
        view()
            .gap_3()
            .child(when(
                move || error.get().is_some(),
                move || {
                    text(move || error.get().unwrap_or_default())
                        .typo(Type::Subhead)
                        .text_color(color::danger())
                },
            ))
            .child(
                when(
                    move || inspecting.get().is_none(),
                    move || memory_list(error, input, editing, open, filter, inspecting),
                )
                .otherwise(move || history::panel(inspecting, error)),
            ),
        retained(
            move || open.get().then_some(()),
            move |_| {
                let focus = initial_focus();
                task_sheet(
                    move || open.get(),
                    close,
                    || SheetMode::Compact,
                    sheet_header(move || title().into(), None, || s().close.into(), close),
                    view()
                        .gap_3()
                        .child(when(move || editing.get().is_some(), move || {
                            view().gap_1().child(segmented(
                                vec![
                                    Segment::new(false, || copy("Update","更新").into()),
                                    Segment::new(true, || copy("Correct","纠错").into()),
                                ],
                                move || correction.get(),
                                move |v| correction.set(v),
                            )).child(text(move || if correction.get() {
                                copy("Correct the original fact from its effective date.","从原生效日起更正这条记忆。")
                            } else {
                                copy("The change takes effect today.","从今天起使用新内容。")
                            }).typo(Type::Caption).text_color(color::muted()))
                        }))
                        .child(field(
                            || copy("Memory text", "记忆内容"),
                            text_input(input)
                                .label(|| copy("Memory text", "记忆内容"))
                                .placeholder(|| {
                                    copy("A preference or useful fact", "偏好或有用的信息")
                                })
                                .multiline(true)
                                .min_h(px(112.0))
                                .element_ref(&focus),
                        ))
                        .child(dynamic(move || {
                            editing.get().and_then(|m| m.rule).map(|rule| {
                                let warning = copy(
                                    "Editing the text removes this default.",
                                    "修改内容后将移除这条默认规则。",
                                );
                                text(format!("{}\n{warning}", rule.label()))
                                    .typo(Type::Subhead)
                                    .text_color(color::muted())
                            })
                        }))
                        .child(when(
                            move || editor_error.get().is_some(),
                            move || {
                                text(move || editor_error.get().unwrap_or_default())
                                    .typo(Type::Subhead)
                                    .text_color(color::danger())
                            },
                        )),
                    view()
                        .gap_2()
                        .child(
                            Btn::primary()
                                .label(|| copy("Save memory", "保存记忆").into())
                                .disabled(move || {
                                    input.with(|s| s.trim().is_empty()) || assistant::busy()
                                })
                                .on_press(move || {
                                    let text = input.get_untracked();
                                    let save = move |previous: Option<Memory>| {
                                        let result = match previous {
                                            Some(ref old) if correction.get_untracked() => memory::correct_memory(old, text),
                                            _ => assistant::save_memory(text, previous),
                                        };
                                        match result {
                                            Ok(()) => {
                                                filter.set(Filter::All);
                                                discard()
                                            }
                                            Err(problem) => editor_error.set(Some(problem)),
                                        }
                                    };
                                    if let Some(old) = editing.get_untracked() {
                                        save(Some(old))
                                    } else {
                                        choose_update(&input.get_untracked(), None, save)
                                    }
                                }),
                        )
                        .child(when(has_draft, move || {
                            Btn::ghost()
                                .label(|| copy("Discard draft", "放弃草稿").into())
                                .on_press(discard)
                        })),
                )
                .into_element()
            },
        ),
    )
}

fn overlap_control(error: Signal<Option<String>>) -> impl IntoElement {
    let ignored = signal(Vec::<(String, String)>::new());
    let scanning = signal(false);
    Btn::ghost()
        .label(move || {
            if scanning.get() {
                copy("Comparing…", "正在对比…").into()
            } else {
                copy("Check similar memories", "核对相似记忆").into()
            }
        })
        .disabled(move || scanning.get() || assistant::busy())
        .on_press(move || {
            scanning.set(true);
            error.set(None);
            spawn(async move {
                let pair = assistant::review_overlap(ignored.get_untracked()).await;
                scanning.set(false);
                let (new, old) = match pair {
                    Err(e) => {
                        error.set(Some(e));
                        return;
                    }
                    Ok(None) => {
                        crate::ui::toast::show_toast(
                            copy(
                                "No more similar memories in this thread.",
                                "当前主题没有其他相似记忆。",
                            ),
                            None,
                        );
                        return;
                    }
                    Ok(Some(pair)) => pair,
                };
                let answer = alert_dialog()
                    .title(copy(
                        "Possible overlap · deletion removes all versions",
                        "可能重复 · 删除将移除全部版本",
                    ))
                    .description(format!(
                        "{}\n\n{}\n{}\n\n{}\n{}",
                        studio::memory_scope(&new),
                        copy("Newer", "较新"),
                        new.text,
                        copy("Older", "较早"),
                        old.text
                    ))
                    .destructive("old", copy("Delete older", "删除较早的一条"))
                    .destructive("new", copy("Delete newer", "删除较新的一条"))
                    .cancel("keep", copy("Keep both", "都保留"))
                    .show();
                match answer.await.ok().and_then(|r| r.action).as_deref() {
                    Some("old") => report(error, assistant::resolve_overlap(&new, &old)),
                    Some("new") => report(error, assistant::resolve_overlap(&old, &new)),
                    Some("keep") => ignored.update(|list| list.push((new.id, old.id))),
                    _ => {}
                }
            });
        })
        .test_id("review-memories")
}

fn memory_list(
    error: Signal<Option<String>>,
    input: Signal<String>,
    editing: Signal<Option<Memory>>,
    open: Signal<bool>,
    filter: Signal<Filter>,
    inspecting: Signal<Option<Memory>>,
) -> impl IntoElement {
    let saved = computed(assistant::memories);

    let visible = computed(move || {
        saved
            .get()
            .into_iter()
            .filter(|m| {
                let expired = m.through.is_some_and(|d| d < clock::today());
                match filter.get() {
                    Filter::All => true,
                    Filter::Preferences => m.preference && !expired,
                    Filter::Expired => expired,
                }
            })
            .collect::<Vec<_>>()
    });

    let has_draft = move || editing.get().is_some() || input.with(|text| !text.is_empty());
    let add = move || {
        Btn::tonal()
            .icon(Icon::Plus)
            .label(move || {
                if has_draft() {
                    copy("Resume draft", "继续草稿")
                } else {
                    copy("Add memory", "添加记忆")
                }
                .into()
            })
            .disabled(assistant::busy)
            .on_press(move || open.set(true))
    };
    crate::features::settings::ui::kit::groups()
        .child(when(move || saved.with(Vec::is_empty), move || {
            crate::ui::feedback::empty_state(Icon::Bookmark, || copy("No saved memories.", "还没有保存的记忆。").into()).action(add())
        }).otherwise(move || {
            view().gap_2().items_start()
                .style_when(|| window().width.0 >= 340.0 && font_scale() <= 1.2, |v| v.flex_row().items_center().justify_between())
                .child(text(move || format!("{} {}", saved.with(Vec::len), copy("saved", "条已保存"))).typo(Type::Headline).text_color(color::ink()))
                .child(add())
        }))
        .child(when(
            move || has_draft() && !open.get(),
            || {
                text(|| {
                    copy(
                        "Resume or discard your draft before editing another memory.",
                        "继续或放弃草稿后即可编辑其他记忆。",
                    )
                })
                .typo(Type::Caption)
                .text_color(color::muted())
            },
        ))
        .child(when(
            move || saved.with(|items| !items.is_empty()),
            move || {
                view()
                    .gap_2()
                    .child(
                        text(|| {
                            copy(
                                "Use recall settings to mark preferences, limit a memory to one thread or set an expiry.",
                                "点记忆旁的设置，标记偏好、限定主题或设置有效期。",
                            )
                        })
                        .typo(Type::Subhead)
                        .text_color(color::muted()),
                    )
                    .child(segmented(
                        vec![
                            Segment::new(Filter::All, || copy("All", "全部").into()),
                            Segment::new(Filter::Preferences, || {
                                copy("Preferences", "偏好").into()
                            }),
                            Segment::new(Filter::Expired, || copy("Expired", "已过期").into()),
                        ],
                        move || filter.get(),
                        move |f| filter.set(f),
                    ))
                    .child(when(move ||filter.get()==Filter::All && saved.with(|items|items.len()>1),move ||overlap_control(error)))
                    .child(when(move ||filter.get()==Filter::Expired && !visible.with(Vec::is_empty),move ||{
                        Btn::ghost().label(||copy("Clear expired memories","清理已过期记忆").into())
                            .disabled(assistant::busy)
                            .on_press(move ||{
                                let rows=visible.get();
                                delete_confirmation(copy("Delete expired memories and all their versions?","删除已过期记忆及其全部版本？"),
                                    format!("{} {}",rows.len(),copy("expired memories across all threads","条已过期记忆，包含所有主题")),
                                    move ||assistant::clear_expired(&rows),error)
                            })
                    }))
                    .child(when(
                        move || visible.with(Vec::is_empty),
                        move || {
                            text(move || match filter.get() {
                                Filter::Preferences => copy(
                                    "Mark a memory as a preference in its settings.",
                                    "在记忆设置中将常用习惯标为偏好。",
                                ),
                                _ => copy("No expired memories.", "没有已过期的记忆。"),
                            })
                            .typo(Type::Subhead)
                            .text_color(color::muted())
                        },
                    ))
                    .child(card().overflow_hidden().child(thread_view::continuous_rows(
                        move || visible.get(),
                        |memory| memory.id.clone(),
                        move |memory, index| {
                            view()
                                .child(when(move || index.get() > 0, || hairline(space::CARD)))
                                .child(
                                    view()
                                        .flex_row()
                                        .items_start()
                                        .gap_2()
                                        .pl(px(space::CARD))
                                        .pr_2()
                                        .py_3()
                                        .child(
                                            view()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .gap(px(3.0))
                                                .pt_2()
                                                .child(
                                                    text(move || memory.get().text)
                                                        .typo(Type::Body)
                                                        .text_color(color::body()),
                                                )
                                                .child(
                                                    text(move || {
                                                        studio::memory_scope(&memory.get())
                                                    })
                                                    .typo(Type::Caption)
                                                    .text_color(color::accent_ink()),
                                                )
                                                .child(
                                                    text(move || {
                                                        let m = memory.get();
                                                        let date = s().short_date(clock::day_of(
                                                            m.updated_at_ms,
                                                        ));
                                                        let source = m
                                                            .source_session
                                                            .as_deref()
                                                            .and_then(
                                                                assistant::thread_title_for_segment,
                                                            )
                                                            .filter(|t| !t.trim().is_empty());
                                                        match source {
                                                            Some(title) => format!(
                                                                "{date} · {} {title}",
                                                                copy("From", "来自")
                                                            ),
                                                            None => format!(
                                                                "{date} · {}",
                                                                copy("Manual", "手动添加")
                                                            ),
                                                        }
                                                    })
                                                    .typo(Type::Caption)
                                                    .tabular_nums()
                                                    .text_color(color::muted())
                                                    .number_of_lines(1),
                                                )
                                                .child(view().items_start().child(
                                                    Btn::ghost()
                                                        .label(|| copy("History", "历史版本").into())
                                                        .disabled(move || assistant::busy() || has_draft())
                                                        .on_press(move || inspecting.set(Some(memory.get_untracked()))),
                                                )),
                                        )
                                        .child(
                                            IconBtn::new(Icon::Sliders, || {
                                                copy("Recall settings", "使用范围").into()
                                            })
                                            .disabled(assistant::busy)
                                            .on_press(move || {
                                                studio::memory_policy(memory.get_untracked(), error)
                                            }),
                                        )
                                        .child(
                                            IconBtn::new(Icon::Pencil, || {
                                                copy("Edit memory", "编辑记忆").into()
                                            })
                                            .on_press(move || {
                                                let memory = memory.get_untracked();
                                                input.set(memory.text.clone());
                                                editing.set(Some(memory));
                                                open.set(true);
                                            })
                                            .disabled(move || assistant::busy() || has_draft()),
                                        )
                                        .child(
                                            IconBtn::new(Icon::Trash, || {
                                                copy("Delete memory", "删除记忆").into()
                                            })
                                            .on_press(move || {
                                                let memory = memory.get_untracked();
                                                delete_confirmation(
                                                    copy("Delete this memory?", "删除这条记忆？"),
                                                    history::forget_notice(&memory),
                                                    move || assistant::delete_memory(&memory),
                                                    error,
                                                );
                                            })
                                            .disabled(move || {
                                                assistant::busy()
                                                    || editing.with(|id| {
                                                        id.as_ref().map(|m| m.id.as_str())
                                                            == Some(memory.get().id.as_str())
                                                    })
                                            }),
                                        ),
                                )
                        },
                    )))
            },
        ))
    .child(history::revoked(inspecting, error, has_draft))
}
