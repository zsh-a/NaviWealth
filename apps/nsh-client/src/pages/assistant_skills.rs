//! Read-only skill previews. The full prompt remains editable before Send.
use super::*;
use work::skills::{self, Scope, Skill};

pub(super) fn scope(active: Scope) -> impl IntoElement {
    let label = format!("{} · {}", copy("Read only", "只读"), active.title);
    row_button(move || {
        let answer = alert_dialog()
            .title(active.title.clone())
            .description(format!(
                "{}\n{}",
                copy("Tools for this message", "本次可用工具"),
                active.summary()
            ))
            .action("clear", copy("Clear skill and draft", "清空技能与草稿"))
            .cancel("cancel", s().cancel)
            .show();
        let expected = active.clone();
        spawn(async move {
            if answer.await.ok().and_then(|r| r.action).as_deref() == Some("clear")
                && work::workspace().skill_scope.as_ref() == Some(&expected)
            {
                show(assistant::set_composer(String::new()));
            }
        });
    })
    .test_id("skill-scope")
    .min_h(px(48.))
    .gap_2()
    .child(icon(Icon::Sliders, 16., color::accent_ink()))
    .child(
        text(label)
            .typo(Type::Subhead)
            .text_color(color::accent_ink())
            .flex_1()
            .min_w(px(0.)),
    )
    .child(icon(Icon::ChevronRight, 14., color::muted()))
}

fn details(skill: &Skill) -> impl IntoElement + use<> {
    view()
        .gap_2()
        .child(
            text(skill.prompt.clone())
                .typo(Type::Body)
                .text_color(color::body()),
        )
        .child(note(format!(
            "{} · {}",
            copy("Read-only tools", "只读工具"),
            skill.scope.summary()
        )))
}

pub(super) fn preview(skill: Skill, history: bool) -> impl IntoElement {
    let copy_for_save = skill.clone();
    view()
        .gap_2()
        .child(
            text(skill.scope.title.clone())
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
                        text(skill.scope.title.clone())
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
                                value.scope.title.clone(),
                                move || work::configure(|w| w.skills.retain(|s| s != &value)),
                                error,
                            )
                        })
                })),
        )
        .child(when(
            move || expanded.get(),
            move || {
                let selected = skill.clone();
                view().gap_2().pb_3().child(details(&skill)).child(
                    Btn::tonal()
                        .label(|| copy("Open in composer", "填入对话").into())
                        .disabled(assistant::busy)
                        .on_press(move || finish(work::start_skill(&selected)))
                        .test_id("open-skill"),
                )
            },
        ))
}

pub(super) fn library() -> impl IntoElement {
    let opened = signal(None::<Skill>);
    let error = signal(None::<String>);
    view()
        .gap_2()
        .child(hairline(0.))
        .child(heading(copy("Skills", "对话技能")))
        .child(note(
            copy(
                "Review the prompt and tools, then send with your model.",
                "选好技能后可编辑问题，点发送才会调用模型。",
            )
            .into(),
        ))
        .child(dynamic(move || error.get().map(note)))
        .child(dynamic(move || {
            view().children(
                work::workspace()
                    .skills
                    .into_iter()
                    .map(|item| entry(item, true, opened, error)),
            )
        }))
        .children(
            skills::builtins(s().lang)
                .into_iter()
                .map(|item| entry(item, false, opened, error)),
        )
}
