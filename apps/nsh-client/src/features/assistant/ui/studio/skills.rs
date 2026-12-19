//! Skills prefill an editable message. Opening one never runs it.
use super::*;
use work::skills::{self, Skill, SkillName};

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
                c.before.name.title,
                copy("Version", "版本"),
                c.source.version
            )))
            .child(details(&c.before))
            .child(hairline(0.));
    }
    if history {
        return body
            .child(text(draft.name.title.clone()).typo(Type::Headline))
            .child(details(&draft));
    }
    let title = signal(draft.name.title.clone());
    let prompt = signal(draft.prompt.clone());
    body.child(dynamic(move || {
        let items = work::workspace().skills;
        let saved = if let Some(c) = &change {
            let item = items.into_iter().find(|s| s.id == c.source.id);
            match item {
                Some(s) if s.version == c.source.version && s.current == c.before => None,
                Some(s)
                    if c.source.version.checked_add(1) == Some(s.version)
                        && s.history
                            .first()
                            .is_some_and(|v| v.skill == c.before && v.reason == c.reason) =>
                {
                    Some(s.current)
                }
                _ => {
                    return note(
                        copy(
                            "The skill changed or was removed. Request a fresh suggestion.",
                            "技能已变更或移除，请重新提出修改。",
                        )
                        .into(),
                    )
                    .into_element();
                }
            }
        } else {
            items
                .into_iter()
                .find(|s| s.origin.as_ref() == Some(&id) || s.current == draft)
                .map(|s| s.current)
        };
        if let Some(item) = saved {
            let status = if change.is_some() {
                copy(
                    "Skill updated · View history in Plans",
                    "技能已更新，可在复盘中查看历史版本",
                )
            } else {
                copy("Saved in Plans", "已保存到复盘")
            };
            return view()
                .gap_1()
                .child(text(item.name.title.clone()).typo(Type::Headline))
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
                            copy("Update skill", "更新技能")
                        } else {
                            copy("Save skill", "保存技能")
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
    let name = &saved.current.name.title;
    let duplicate = work::workspace()
        .skills
        .iter()
        .any(|s| s.id != saved.id && s.current.name.title == *name);
    let target = if duplicate {
        format!("{name} · {}", saved.id)
    } else {
        name.clone()
    };
    if s().lang == navi_health::recognition::Lang::Zh {
        format!(
            "根据对话中的反馈和纠正，改进技能「{target}」。查看当前版本，保留可复用的偏好，去掉一次性细节，说明原因并给我预览。"
        )
    } else {
        format!(
            "Improve the saved skill “{target}” using my feedback and corrections. Inspect the current version, keep reusable preferences, omit one-off details and preview the update with a reason."
        )
    }
}

fn versions(saved: skills::Saved, editing: Signal<Option<Editing>>) -> impl IntoElement {
    let open = signal(false);
    let version = saved.version;
    let improve_request = improve_prompt(&saved);
    let revision = saved.revision();
    let edited = skills::last_edit(&saved);
    let original = saved.current.clone();
    let improve = action(copy("Improve with AI", "让 AI 改进").into(), move || {
        finish(work::start_question(improve_request.clone()));
    });
    let last = edited.map(|prompt| {
        action(
            copy("Review my last wording", "查看上次改写").into(),
            move || {
                let mut draft = original.clone();
                draft.prompt = prompt.clone();
                editing.set(Some(Editing {
                    draft,
                    original: Some((
                        revision.clone(),
                        copy("From last run", "沿用上次改写").into(),
                    )),
                }));
            },
        )
    });
    let history = (!saved.history.is_empty()).then(|| {
        let label = format!(
            "{} · {} {version}",
            copy("Version history", "历史版本"),
            copy("Current", "当前")
        );
        view()
            .child(action(label, move || open.update(|v| *v = !*v)))
            .child(when(
                move || open.get(),
                move || {
                    view()
                        .gap_2()
                        .children(saved.history.iter().enumerate().map(|(i, v)| {
                            let n = version - i as u32 - 1;
                            let previous = v.skill.clone();
                            let current = saved.revision();
                            let restore = action(
                                copy("Restore this version", "恢复此版本").into(),
                                move || {
                                    let reason =
                                        format!("{} {n}", copy("Restored version", "恢复版本"));
                                    editing.set(Some(Editing {
                                        draft: previous.clone(),
                                        original: Some((current.clone(), reason)),
                                    }));
                                },
                            );
                            view()
                                .gap_1()
                                .child(hairline(0.))
                                .child(note(format!(
                                    "{} {n} · {}",
                                    copy("Version", "版本"),
                                    v.skill.name.title
                                )))
                                .child(details(&v.skill))
                                .child(note(format!(
                                    "{}: {}",
                                    copy("Changed because", "修改原因"),
                                    v.reason
                                )))
                                .child(restore)
                        }))
                },
            ))
    });
    view().gap_1().child(improve).child(last).child(history)
}

fn entry(
    skill: Skill,
    saved_entry: Option<skills::Saved>,
    opened: Signal<Option<Skill>>,
    error: Signal<Option<String>>,
    editing: Signal<Option<Editing>>,
) -> impl IntoElement {
    let custom = saved_entry.is_some();
    let revision = saved_entry.as_ref().map(skills::Saved::revision);
    let current = skill.clone();
    let expanded = computed(move || opened.with(|item| item.as_ref() == Some(&current)));
    let item = skill.clone();
    let saved_title = skill.name.title.clone();
    view()
        .gap_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .child(
                    row_button(move || {
                        opened.set((!expanded.get_untracked()).then(|| item.clone()))
                    })
                    .px_0()
                    .flex_1()
                    .min_w(px(0.))
                    .min_h(px(52.))
                    .child(
                        text(skill.name.title.clone())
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
                )
                .child(revision.clone().map(|saved| {
                    IconBtn::new(Icon::Trash, || copy("Remove skill", "移除技能").into())
                        .disabled(assistant::busy)
                        .on_press(move || {
                            let value = saved.clone();
                            let title = saved_title.clone();
                            super::super::delete_confirmation(
                                copy("Remove this skill?", "移除技能？"),
                                title,
                                move || skills::remove(&value),
                                error,
                            )
                        })
                })),
        )
        .child(when(
            move || expanded.get(),
            move || {
                let selected = skill.clone();
                let source = skill.clone();
                let revision = revision.clone();
                let pin = skill.clone();
                let pinned = custom
                    && work::workspace().today_skill.is_some_and(|i| {
                        work::workspace()
                            .skills
                            .get(i)
                            .is_some_and(|v| v.current == pin)
                    });
                view()
                    .gap_2()
                    .pb_3()
                    .child(details(&skill))
                    .child(
                        Btn::tonal()
                            .label(|| copy("Open in composer", "填入对话").into())
                            .disabled(assistant::busy)
                            .on_press(move || finish(work::start_skill(&selected)))
                            .test_id("open-skill"),
                    )
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .child(action(
                                if custom {
                                    copy("Edit skill", "编辑技能")
                                } else {
                                    copy("Customize", "另存为自定义技能")
                                }
                                .into(),
                                move || {
                                    editing.set(Some(Editing {
                                        draft: source.clone(),
                                        original: revision
                                            .clone()
                                            .map(|v| (v, copy("Manual edit", "手动编辑").into())),
                                    }))
                                },
                            ))
                            .child(custom.then(|| {
                                action(
                                    if pinned {
                                        copy("Unpin from Today", "从今天移除")
                                    } else {
                                        copy("Pin to Today", "固定到今天")
                                    }
                                    .into(),
                                    move || {
                                        show(work::configure(|w| {
                                            w.today_skill = w
                                                .skills
                                                .iter()
                                                .position(|s| s.current == pin)
                                                .filter(|i| Some(*i) != w.today_skill);
                                        }));
                                    },
                                )
                            })),
                    )
                    .child(saved_entry.clone().map(|saved| versions(saved, editing)))
            },
        ))
}

fn from_fields(title: Signal<String>, prompt: Signal<String>) -> Skill {
    Skill {
        name: SkillName {
            title: title.get_untracked().trim().into(),
        },
        prompt: prompt.get_untracked().trim().into(),
    }
}

fn editor(
    source: Editing,
    editing: Signal<Option<Editing>>,
    opened: Signal<Option<Skill>>,
) -> impl IntoElement {
    let title = signal(source.draft.name.title);
    let prompt = signal(source.draft.prompt);
    let save = move || {
        let next = from_fields(title, prompt);
        match skills::save(
            &next,
            source.original.as_ref().map(|(v, r)| (v, r.clone())),
            None,
        ) {
            Err(reason) => show_toast(reason, None),
            Ok(()) => {
                dismiss_keyboard();
                opened.set(Some(next));
                editing.set(None);
            }
        }
    };
    view()
        .test_id("skill-editor")
        .gap_3()
        .child(fields(title, prompt))
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(Btn::ghost().label(|| s().cancel.into()).on_press(move || {
                    dismiss_keyboard();
                    editing.set(None);
                }))
                .child(
                    Btn::primary()
                        .label(|| copy("Save skill", "保存技能").into())
                        .disabled(move || {
                            assistant::busy()
                                || title.with(|s| s.trim().is_empty())
                                || prompt.with(|s| s.trim().is_empty())
                        })
                        .on_press(save)
                        .test_id("skill-save")
                        .flex_1(),
                ),
        )
}

fn fields(title: Signal<String>, prompt: Signal<String>) -> impl IntoElement {
    let name = || copy("Skill name", "技能名称");
    let instructions = || copy("Instructions", "指令");
    view()
        .gap_3()
        .child(field(
            name,
            text_input(title).label(name).test_id("skill-name"),
        ))
        .child(field(
            instructions,
            text_input(prompt)
                .label(instructions)
                .test_id("skill-prompt")
                .multiline(true)
                .py_3()
                .min_h(px(96.)),
        ))
}

pub(super) fn today() -> impl IntoElement {
    let pinned = computed(|| {
        let w = work::workspace();
        w.skills.get(w.today_skill?).map(|s| s.current.clone())
    });
    dynamic(move || {
        pinned.get().map(|skill| {
            let label = skill.name.title.clone();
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

pub(super) fn library() -> impl IntoElement {
    let editing = signal(None::<Editing>);
    let opened = signal(None::<Skill>);
    let error = signal(None::<String>);
    view()
        .gap_2()
        .child(hairline(0.))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(heading(copy("Skills", "对话技能")))
                .child(when(
                    move || editing.with(Option::is_none),
                    move || {
                        action(copy("New skill", "新建技能").into(), move || {
                            editing.set(Some(Editing {
                                draft: Skill {
                                    name: SkillName {
                                        title: String::new(),
                                    },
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
                            "Edit the prompt before sending. Skills use the same tools as chat.",
                            "技能和对话使用相同的工具。可先改写问题，点发送才会调用模型。",
                        )
                        .into(),
                    ))
                    .child(dynamic(move || error.get().map(note)))
                    .child(dynamic(move || {
                        view().children(work::workspace().skills.into_iter().map(|item| {
                            entry(item.current.clone(), Some(item), opened, error, editing)
                        }))
                    }))
                    .children(
                        skills::builtins(s().lang)
                            .into_iter()
                            .map(|item| entry(item, None, opened, error, editing)),
                    )
            },
        ))
}
