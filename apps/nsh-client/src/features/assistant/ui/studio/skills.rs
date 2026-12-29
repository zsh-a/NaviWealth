//! Skills prefill an editable message. Opening one never runs it.
use super::*;
use work::skills::{self, Skill};

pub(super) fn active(skill: skills::Run) -> impl IntoElement {
    view()
        .test_id("active-skill")
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .pt_2()
        .child(icon(Icon::Bolt, 16., color::accent_ink()))
        .child(
            text(skill.title)
                .typo(Type::Subhead)
                .text_color(color::accent_ink())
                .flex_1()
                .min_w(px(0.)),
        )
}

fn details(skill: &Skill) -> impl IntoElement + use<> {
    text(skill.prompt.clone())
        .typo(Type::Body)
        .text_color(color::body())
}

#[derive(Clone, PartialEq)]
struct Editing {
    draft: Skill,
    original: Option<(skills::Revision, String)>,
}

pub(super) fn preview(
    id: String,
    draft: Skill,
    change: Option<skills::Change>,
    history: bool,
) -> impl IntoElement {
    let mut body = crate::ui::surface::card().p_3().gap_2();
    if let Some(c) = &change {
        body = body
            .child(
                text(c.reason.clone())
                    .typo(Type::Body)
                    .text_color(color::ink()),
            )
            .child(note(format!(
                "{} · {} {}",
                c.before.title,
                copy("Version", "版本"),
                c.source.version
            )))
            .child(details(&c.before))
            .child(hairline(0.));
    }
    if let Some(accepted) = change.as_ref().and_then(|c| c.accepted.clone()) {
        return body
            .child(text(accepted.title.clone()).typo(Type::Headline))
            .child(details(&accepted))
            .child(note(
                copy(
                    "Command updated · View history in Saved commands",
                    "指令已更新，可在常用指令中查看历史版本",
                )
                .into(),
            ))
            .child((!history).then(|| {
                action(copy("Open in composer", "填入对话").into(), move || {
                    show(work::start_skill(&accepted))
                })
            }));
    }
    if history {
        return body
            .child(text(draft.title.clone()).typo(Type::Headline))
            .child(details(&draft));
    }
    let title = signal(draft.title.clone());
    let prompt = signal(draft.prompt.clone());
    body.child(dynamic(move || {
        let workspace = work::workspace();
        let items = &workspace.skills;
        let saved = if let Some(c) = &change {
            let item = items.iter().find(|s| s.id == c.source.id);
            match item {
                Some(s) if s.version == c.source.version && s.current == c.before => None,
                _ => {
                    return note(
                        copy(
                            "The command changed or was removed. Request a fresh suggestion.",
                            "指令已变更或移除，请重新提出修改。",
                        )
                        .into(),
                    )
                    .into_element();
                }
            }
        } else {
            items
                .iter()
                .find(|s| s.origin.as_ref() == Some(&id) || s.current == draft)
                .map(|s| s.current.clone())
        };
        if let Some(item) = saved {
            let status = copy("Command saved", "已保存常用指令");
            return view()
                .gap_1()
                .child(text(item.title.clone()).typo(Type::Headline))
                .child(details(&item))
                .child(note(status.into()))
                .child(action(
                    copy("Open in composer", "填入对话").into(),
                    move || show(work::start_skill(&item)),
                ))
                .into_element();
        }
        let source = change.clone();
        let origin = id.clone();
        let update = source.is_some();
        view()
            .gap_2()
            .child(fields(title, prompt))
            .child(
                Btn::primary()
                    .label(move || {
                        if update {
                            copy("Update command", "更新指令")
                        } else {
                            copy("Save command", "保存指令")
                        }
                        .into()
                    })
                    .disabled(move || {
                        assistant::busy()
                            || title.with(|s| s.trim().is_empty())
                            || prompt.with(|s| s.trim().is_empty())
                    })
                    .on_press(move || {
                        let next = from_fields(title, prompt);
                        if source.as_ref().is_some_and(|c| c.before == next) {
                            show_toast(copy("No changes", "内容没有变化"), None);
                            return;
                        }
                        dismiss_keyboard();
                        show(skills::save(
                            &next,
                            source.as_ref().map(|c| (&c.source, c.reason.clone())),
                            Some(&origin),
                            false,
                        ));
                    })
                    .test_id(if update {
                        "accept-skill-update"
                    } else {
                        "save-skill-preview"
                    }),
            )
            .into_element()
    }))
}

pub(in crate::features::assistant::ui) fn improve_prompt(saved: &skills::Saved) -> String {
    let name = &saved.current.title;
    let duplicate = work::workspace()
        .skills
        .iter()
        .any(|s| s.id != saved.id && s.current.title == *name);
    let target = if duplicate {
        format!("{name} · {}", saved.id)
    } else {
        name.clone()
    };
    if s().lang == navi_health::recognition::Lang::Zh {
        format!(
            "根据对话中的反馈和纠正，改进指令「{target}」。查看当前版本，保留可复用的偏好，去掉一次性细节，说明原因并给我预览。"
        )
    } else {
        format!(
            "Improve the saved skill “{target}” using my feedback and corrections. Inspect the current version, keep reusable preferences, omit one-off details and preview the update with a reason."
        )
    }
}

fn manage(
    saved: &skills::Saved,
    editing: Signal<Option<Editing>>,
    history: Signal<bool>,
    error: Signal<Option<String>>,
) -> AnyElement {
    use crate::ui::toolbar::{MenuRow, more_menu};
    use std::rc::Rc;
    let current = saved.current.clone();
    let revision = saved.revision();
    let edit = move |draft: Skill, reason: &'static str| {
        editing.set(Some(Editing {
            draft,
            original: Some((revision.clone(), reason.into())),
        }));
    };
    let improve = improve_prompt(saved);
    let mut rows: Vec<MenuRow> = vec![
        (
            Icon::Pencil,
            copy("Edit command", "编辑指令"),
            "edit-command",
            Rc::new({
                let edit = edit.clone();
                move || edit(current.clone(), copy("Manual edit", "手动编辑"))
            }),
        ),
        (
            Icon::Assistant,
            copy("Improve with AI", "让 AI 改进"),
            "improve-command",
            Rc::new(move || finish(work::start_question(improve.clone()))),
        ),
    ];
    if let Some(prompt) = skills::last_edit(saved) {
        let draft = Skill {
            title: saved.current.title.clone(),
            prompt,
        };
        rows.push((
            Icon::Link,
            copy("Review my last wording", "查看上次改写"),
            "last-command",
            Rc::new(move || edit(draft.clone(), copy("From last run", "沿用上次改写"))),
        ));
    }
    if !saved.history.is_empty() {
        rows.push((
            Icon::List,
            copy("Version history", "历史版本"),
            "command-history",
            Rc::new(move || history.update(|show| *show = !*show)),
        ));
    }
    let source = saved.revision();
    let title = saved.current.title.clone();
    rows.push((
        Icon::Trash,
        copy("Remove command", "移除指令"),
        "remove-command",
        Rc::new(move || {
            let value = source.clone();
            super::super::delete_confirmation(
                copy("Remove this command?", "移除指令？"),
                title.clone(),
                move || skills::remove(&value),
                error,
            )
        }),
    ));
    more_menu("command-more", rows)
}

fn versions(saved: &skills::Saved, editing: Signal<Option<Editing>>) -> View {
    view()
        .gap_2()
        .child(note(format!(
            "{} {}",
            copy("Current version", "当前版本"),
            saved.version
        )))
        .children(saved.history.iter().enumerate().map(|(i, v)| {
            let n = saved.version - i as u32 - 1;
            let previous = v.skill.clone();
            let current = saved.revision();
            view()
                .gap_1()
                .child(hairline(0.))
                .child(note(format!(
                    "{} {n} · {}",
                    copy("Version", "版本"),
                    v.skill.title
                )))
                .child(details(&v.skill))
                .child(note(format!(
                    "{}: {}",
                    copy("Changed because", "修改原因"),
                    v.reason
                )))
                .child(action(
                    copy("Restore this version", "恢复此版本").into(),
                    move || {
                        let reason = format!("{} {n}", copy("Restored version", "恢复版本"));
                        editing.set(Some(Editing {
                            draft: previous.clone(),
                            original: Some((current.clone(), reason)),
                        }));
                    },
                ))
        }))
}

fn entry(
    skill: Skill,
    saved_entry: Option<skills::Saved>,
    opened: Signal<Option<Skill>>,
    error: Signal<Option<String>>,
    editing: Signal<Option<Editing>>,
) -> impl IntoElement {
    let current = skill.clone();
    let expanded = computed(move || opened.with(|item| item.as_ref() == Some(&current)));
    let item = skill.clone();
    view()
        .gap_1()
        .child(
            view().flex_row().items_center().child(
                row_button(move || opened.set((!expanded.get_untracked()).then(|| item.clone())))
                    .px_0()
                    .flex_1()
                    .min_w(px(0.))
                    .min_h(px(52.))
                    .child(
                        text(skill.title.clone())
                            .typo(Type::Body)
                            .text_color(color::ink())
                            .flex_1()
                            .min_w(px(0.)),
                    )
                    .child(dynamic(move || {
                        icon(
                            if expanded.get() {
                                Icon::ChevronDown
                            } else {
                                Icon::ChevronRight
                            },
                            16.,
                            color::muted(),
                        )
                    })),
            ),
        )
        .child(when(
            move || expanded.get(),
            move || {
                let selected = skill.clone();
                let controls = if let Some(saved) = saved_entry.clone() {
                    let history = signal(false);
                    let id = saved.id.clone();
                    let pinned = work::workspace().today_skill.as_ref() == Some(&id);
                    let pin = action(
                        if pinned {
                            copy("Unpin from Today", "从今天移除")
                        } else if work::workspace().today_skill.is_some() {
                            copy("Replace on Today", "替换今天的指令")
                        } else {
                            copy("Pin to Today", "固定到今天")
                        }
                        .into(),
                        move || {
                            show(work::configure(|w| {
                                w.today_skill = (!pinned).then(|| id.clone());
                            }))
                        },
                    );
                    view()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(pin)
                                .child(manage(&saved, editing, history, error)),
                        )
                        .child(when(
                            move || history.get(),
                            move || versions(&saved, editing),
                        ))
                } else {
                    let source = skill.clone();
                    view().child(action(
                        copy("Customize", "另存为自定义指令").into(),
                        move || {
                            editing.set(Some(Editing {
                                draft: source.clone(),
                                original: None,
                            }));
                        },
                    ))
                };
                view()
                    .gap_1()
                    .pb_3()
                    .child(details(&skill))
                    .child(
                        Btn::link()
                            .label(|| copy("Open in composer", "填入对话").into())
                            .disabled(assistant::busy)
                            .on_press(move || finish(work::start_skill(&selected)))
                            .test_id("open-skill"),
                    )
                    .child(controls)
            },
        ))
}

mod editor;
pub(in crate::features::assistant::ui) use editor::command_sheet;
use editor::{editor, fields, from_fields};

pub(super) fn today() -> impl IntoElement {
    let pinned = computed(|| {
        let w = work::workspace();
        let pin = w.today_skill.as_ref()?;
        w.skills
            .iter()
            .find(|s| &s.id == pin)
            .map(|s| s.current.clone())
    });
    dynamic(move || {
        pinned.get().map(|skill| {
            let label = skill.title.clone();
            row_button(move || match work::start_skill(&skill) {
                Ok(()) => nav::push(Route::Assistant),
                Err(reason) => show_toast(reason, None),
            })
            .test_id("today-skill")
            .min_h(px(52.))
            .gap_2()
            .px_0()
            .child(icon(Icon::Bolt, 18., color::accent_ink()))
            .child(
                text(label)
                    .typo(Type::Body)
                    .text_color(color::ink())
                    .flex_1()
                    .min_w(px(0.)),
            )
            .child(icon(Icon::ChevronRight, 16., color::muted()))
        })
    })
}

pub(super) fn library() -> View {
    let editing = signal(None::<Editing>);
    let opened = signal(None::<Skill>);
    let error = signal(None::<String>);
    view()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(heading(copy("My prompts", "我的提问")))
                .child(when(
                    move || editing.with(Option::is_none),
                    move || {
                        action(copy("New command", "新建指令").into(), move || {
                            editing.set(Some(Editing {
                                draft: Skill {
                                    title: String::new(),
                                    prompt: String::new(),
                                },
                                original: None,
                            }));
                        })
                    },
                )),
        )
        .child(dynamic(move || {
            editing.get().map(|source| editor(source, editing, opened))
        }))
        .child(when(
            move || editing.with(Option::is_none),
            move || {
                view()
                    .gap_2()
                    .child(note(
                        copy(
                            "Choose a prompt, edit it, then send when ready.",
                            "选好提问后可继续编辑，点发送才会请求模型。",
                        )
                        .into(),
                    ))
                    .child(dynamic(move || error.get().map(note)))
                    .child(dynamic(move || {
                        view().children(work::workspace().skills.iter().cloned().map(|item| {
                            entry(item.current.clone(), Some(item), opened, error, editing)
                        }))
                    }))
                    .child(heading(copy("Examples", "示例提问")))
                    .children(
                        skills::builtins(s().lang)
                            .into_iter()
                            .map(|item| entry(item, None, opened, error, editing)),
                    )
            },
        ))
}
