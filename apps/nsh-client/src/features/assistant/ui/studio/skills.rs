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
                if work::workspace().skills.contains(&item) {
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

fn entry(
    skill: Skill,
    custom: bool,
    opened: Signal<Option<Skill>>,
    error: Signal<Option<String>>,
    editing: Signal<Option<(Skill, bool)>>,
) -> impl IntoElement {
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
                    && work::workspace()
                        .today_skill
                        .is_some_and(|i| work::workspace().skills.get(i) == Some(&pin));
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
                                move || editing.set(Some((source.clone(), custom))),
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
                                                .position(|s| s == &pin)
                                                .filter(|i| Some(*i) != w.today_skill);
                                        }));
                                    },
                                )
                            })),
                    )
            },
        ))
}

fn editor(
    skill: Skill,
    replace: bool,
    editing: Signal<Option<(Skill, bool)>>,
    opened: Signal<Option<Skill>>,
) -> impl IntoElement {
    let title = signal(skill.name.title.clone());
    let prompt = signal(skill.prompt.clone());
    let save = move || {
        let next = Skill {
            name: SkillName {
                title: title.get_untracked().trim().into(),
            },
            prompt: prompt.get_untracked().trim().into(),
        };
        match skills::save_as(&next, replace.then_some(&skill)) {
            Err(reason) => show_toast(reason, None),
            Ok(()) => {
                dismiss_keyboard();
                opened.set(Some(next));
                editing.set(None);
            }
        }
    };
    let name = || copy("Skill name", "技能名称");
    let instructions = || copy("Instructions", "指令");
    view()
        .gap_3()
        .test_id("skill-editor")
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

pub(super) fn today() -> impl IntoElement {
    let pinned = computed(|| {
        let w = work::workspace();
        w.skills.get(w.today_skill?).cloned()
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
    let editing = signal(None::<(Skill, bool)>);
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
                            editing.set(Some((
                                Skill {
                                    name: SkillName {
                                        title: String::new(),
                                    },
                                    prompt: String::new(),
                                },
                                false,
                            )));
                        })
                    },
                )),
        )
        .child(dynamic(move || {
            editing
                .get()
                .map(|(skill, replace)| editor(skill, replace, editing, opened))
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
                        view().children(
                            work::workspace()
                                .skills
                                .into_iter()
                                .map(|item| entry(item, true, opened, error, editing)),
                        )
                    }))
                    .children(
                        skills::builtins(s().lang)
                            .into_iter()
                            .map(|item| entry(item, false, opened, error, editing)),
                    )
            },
        ))
}
