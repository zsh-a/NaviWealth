//! Skills prefill an editable message. Opening one never runs it.
use super::*;
use work::skills::{self, Skill, SkillName};

pub(super) fn active(skill: SkillName) -> impl IntoElement {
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

pub(super) fn preview(skill: Skill, history: bool) -> impl IntoElement {
    let copy_for_save = skill.clone();
    view()
        .gap_2()
        .child(
            text(skill.name.title.clone())
                .typo(Type::Headline)
                .text_color(color::ink()),
        )
        .child(details(&skill))
        .child((!history).then(|| {
            dynamic(move || {
                let item = copy_for_save.clone();
                if work::workspace().skills.iter().any(|v| v.current == item) {
                    view()
                        .gap_1()
                        .child(note(copy("Saved in Plans", "已保存到复盘").into()))
                        .child(action(
                            copy("Open in composer", "填入对话").into(),
                            move || show(work::start_skill(&item)),
                        ))
                        .into_element()
                } else {
                    action(copy("Save skill", "保存技能").into(), move || {
                        show(skills::save(&item))
                    })
                    .into_element()
                }
            })
        }))
}

#[derive(Clone, PartialEq)]
struct Editing {
    draft: Skill,
    original: Option<(Skill, u32, String)>,
}

#[derive(Clone, PartialEq)]
enum UpdateState {
    Pending,
    Saved(Skill),
    Stale,
}

pub(super) fn revision(change: skills::Change, history: bool) -> impl IntoElement {
    let title = signal(change.next.name.title.clone());
    let prompt = signal(change.next.prompt.clone());
    let reason = change.reason.clone();
    let before = change.before.clone();
    let version = change.version;
    let status = computed(move || {
        let saved = work::workspace().skills;
        if saved
            .iter()
            .any(|s| s.current == before && s.version == version)
        {
            return UpdateState::Pending;
        }
        if let Some(item) = saved.into_iter().find(|s| {
            s.version == version.saturating_add(1)
                && s.history
                    .first()
                    .is_some_and(|v| v.skill == before && v.reason == reason)
        }) {
            return UpdateState::Saved(item.current);
        }
        UpdateState::Stale
    });
    let mut body = crate::ui::surface::card()
        .p_3()
        .gap_2()
        .child(
            text(change.reason.clone())
                .typo(Type::Body)
                .text_color(color::ink()),
        )
        .child(note(format!(
            "{} · {} {}",
            change.before.name.title,
            copy("Version", "版本"),
            change.version
        )))
        .child(details(&change.before))
        .child(hairline(0.));
    if history {
        return body
            .child(text(change.next.name.title.clone()).typo(Type::Headline))
            .child(details(&change.next));
    }
    body = body.child(dynamic(move || {
        let previous = change.before.clone();
        let reason = change.reason.clone();
        match status.get() {
            UpdateState::Pending => view()
                .gap_2()
                .child(fields(title, prompt))
                .child(
                    Btn::primary()
                        .label(|| copy("Update skill", "更新技能").into())
                        .disabled(move || {
                            assistant::busy()
                                || title.get().trim().is_empty()
                                || prompt.get().trim().is_empty()
                        })
                        .on_press(move || {
                            let next = from_fields(title, prompt);
                            if next == previous {
                                show_toast(copy("No changes", "内容没有变化"), None);
                                return;
                            }
                            dismiss_keyboard();
                            show(skills::save_as(
                                &next,
                                Some((&previous, version, reason.clone())),
                            ));
                        })
                        .test_id("accept-skill-update"),
                )
                .into_element(),
            UpdateState::Saved(skill) => view()
                .gap_1()
                .child(
                    text(skill.name.title.clone())
                        .typo(Type::Headline)
                        .text_color(color::ink()),
                )
                .child(details(&skill))
                .child(note(
                    copy(
                        "Skill updated · View history in Plans",
                        "技能已更新，可在复盘中查看历史版本",
                    )
                    .into(),
                ))
                .into_element(),
            UpdateState::Stale => note(
                copy(
                    "The skill changed or was removed. Request a fresh suggestion.",
                    "技能已变更或移除，请重新提出修改。",
                )
                .into(),
            )
            .into_element(),
        }
    }));
    body
}

pub(in crate::features::assistant::ui) fn improve_prompt(name: &str) -> String {
    if s().lang == navi_health::recognition::Lang::Zh {
        format!(
            "根据这段对话中我的反馈和纠正，改进技能「{name}」。查看当前版本，保留可复用的偏好，去掉只适用这一次的细节，说明原因并给我预览。"
        )
    } else {
        format!(
            "Improve the saved skill “{name}” using my feedback and corrections in this conversation. Inspect the current version, keep reusable preferences, omit one-off details and preview the update with a reason."
        )
    }
}

fn versions(saved: skills::Saved, editing: Signal<Option<Editing>>) -> impl IntoElement {
    let open = signal(false);
    let version = saved.version;
    let name = saved.current.name.title.clone();
    let edited = skills::last_edit(&saved.current);
    let original = saved.current.clone();
    let improve = action(copy("Improve with AI", "让 AI 改进").into(), move || {
        finish(work::start_question(improve_prompt(&name)));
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
                        original.clone(),
                        version,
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
                            let current = saved.current.clone();
                            let restore = action(
                                copy("Restore this version", "恢复此版本").into(),
                                move || {
                                    let reason =
                                        format!("{} {n}", copy("Restored version", "恢复版本"));
                                    editing.set(Some(Editing {
                                        draft: previous.clone(),
                                        original: Some((current.clone(), version, reason)),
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
    let version = saved_entry.as_ref().map(|s| s.version);
    let current = skill.clone();
    let expanded = computed(move || opened.with(|item| item.as_ref() == Some(&current)));
    let item = skill.clone();
    let saved = skill.clone();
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
                .child(custom.then(|| {
                    IconBtn::new(Icon::Trash, || copy("Remove skill", "移除技能").into())
                        .disabled(assistant::busy)
                        .on_press(move || {
                            let value = saved.clone();
                            super::super::delete_confirmation(
                                copy("Remove this skill?", "移除技能？"),
                                value.name.title.clone(),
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
                                        original: version.map(|v| {
                                            (
                                                source.clone(),
                                                v,
                                                copy("Manual edit", "手动编辑").into(),
                                            )
                                        }),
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
        match skills::save_as(
            &next,
            source.original.as_ref().map(|(s, v, r)| (s, *v, r.clone())),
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
