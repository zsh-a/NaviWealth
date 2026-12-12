//! Confirmation and clarification cards below the conversation.
use super::*;

pub(super) fn pending(error: Signal<Option<String>>) -> impl IntoElement {
    // Comparing in place avoids cloning proposal payloads (which may contain
    // an entire extension package) on every model token.
    let cache = stored(std::rc::Rc::new(Vec::<assistant::PendingAction>::new()));
    let proposals = computed(move || {
        assistant::with_current(|session| {
            let pending = session.map_or(&[][..], |s| s.pending.as_slice());
            cache.with(|old| {
                if old.as_slice() != pending {
                    *old = std::rc::Rc::new(pending.to_vec());
                }
                old.clone()
            })
        })
    });
    each(
        move || proposals.with(|proposals| proposals.as_ref().clone()),
        |proposal| proposal.id.clone(),
        move |proposal, _| {
            dynamic(move || {
                let proposal = proposal.get();
                let confirm_id = proposal.id.clone();
                let dismiss_id = proposal.id.clone();
                if let assistant::PendingKind::Questions { request, answers } = proposal.kind {
                    return untracked(move || questions(proposal.id, request, answers, error))
                        .into_element();
                }
                if let assistant::PendingKind::Extension { proposal: draft } = proposal.kind {
                    return untracked(move || {
                        extension_cards::proposal_card(proposal.id, *draft, error)
                    });
                }
                let suggestion = match &proposal.kind {
                    assistant::PendingKind::Memory { text, rule } => {
                        Some((text.clone(), rule.clone()))
                    }
                    _ => None,
                };
                let (glyph, heading, body, action) = match proposal.kind {
                    assistant::PendingKind::Memory { text, rule } => (
                        Icon::Bookmark,
                        copy("Remember this?", "保存这条记忆？"),
                        if let Some(r) = rule.as_ref() {
                            format!("{text}\n{}", r.label())
                        } else {
                            text
                        },
                        if rule.is_some() {
                            copy("Save default", "保存为默认偏好")
                        } else {
                            copy("Save memory", "保存记忆")
                        },
                    ),
                    assistant::PendingKind::Capture { text } => (
                        Icon::Pencil,
                        copy("Review a new record", "核对新记录"),
                        text,
                        copy("Open record draft", "打开记录草稿"),
                    ),
                    assistant::PendingKind::Records { .. } => (
                        Icon::Pencil,
                        copy("Review proposed records", "核对记录提议"),
                        String::new(),
                        copy("Review and edit", "核对并编辑"),
                    ),
                    assistant::PendingKind::Questions { .. } => unreachable!(),
                    assistant::PendingKind::Extension { .. } => unreachable!(),
                };
                card()
                    .p_3()
                    .gap_2()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(icon(glyph, 16.0, color::accent_ink()))
                            .child(
                                text(heading)
                                    .typo(Type::Headline)
                                    .text_color(color::ink())
                                    .flex_1(),
                            ),
                    )
                    .child(
                        (!body.is_empty())
                            .then(|| text(body).typo(Type::Body).text_color(color::body())),
                    )
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                Btn::tonal()
                                    .size(Size::Small)
                                    .label(move || action.into())
                                    .disabled(assistant::busy)
                                    .on_press(move || {
                                        let id = confirm_id.clone();
                                        let confirm = move |previous| {
                                            report(error, assistant::confirm_pending(&id, previous))
                                        };
                                        if let Some((text, rule)) = &suggestion {
                                            saved::choose_update(text, rule.as_ref(), confirm)
                                        } else {
                                            confirm(None)
                                        }
                                    }),
                            )
                            .child(
                                Btn::ghost()
                                    .size(Size::Small)
                                    .label(|| copy("Dismiss suggestion", "忽略建议").into())
                                    .disabled(assistant::busy)
                                    .on_press(move || {
                                        report(error, assistant::dismiss_pending(&dismiss_id))
                                    }),
                            ),
                    )
                    .into_element()
            })
        },
    )
}

fn questions(
    id: String,
    request: crate::features::capture::model::AskUser,
    initial_answers: Vec<crate::features::capture::model::AskAnswer>,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    use crate::features::capture::model::AskAnswer;
    let answers = signal(initial_answers);
    let preview = use_context::<Signal<assistant::context::Preview>>().expect("turn context");
    let pending_id = stored(id.clone());
    let submit_id = id.clone();
    let validation = request.clone();
    card()
        .p_4()
        .gap_3()
        .children(request.questions.into_iter().map(move |question| {
            view()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .items_baseline()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(question.text)
                                .flex_1()
                                .min_w(px(0.0))
                                .typo(Type::Headline)
                                .text_color(color::ink()),
                        )
                        .child(
                            text(if question.required {
                                copy("Required", "必选")
                            } else {
                                copy("Optional", "可选")
                            })
                            .typo(Type::Caption)
                            .text_color(if question.required {
                                color::caution()
                            } else {
                                color::muted()
                            }),
                        ),
                )
                .child((!question.reason.is_empty()).then(|| {
                    text(question.reason)
                        .typo(Type::Subhead)
                        .text_color(color::muted())
                }))
                .children(question.options.into_iter().map(move |option| {
                    let question_id = question.id.clone();
                    let checked_question = question_id.clone();
                    let option_id = option.id;
                    let checked_option = option_id.clone();
                    let checked_question = stored(checked_question);
                    let checked_option = stored(checked_option);
                    let checked = move || {
                        answers.with(|answers| {
                            answers.iter().any(|answer| {
                                checked_question.with(|id| answer.question_id == *id)
                                    && checked_option
                                        .with(|id| answer.option_id.as_deref() == Some(id.as_str()))
                            })
                        })
                    };
                    nsh_base::toggle()
                        .pressed(checked)
                        .on_change(move |_: &bool| {
                            let was = checked();
                            answers.update(|answers| {
                                answers.retain(|answer| answer.question_id != question_id);
                                if !was {
                                    answers.push(AskAnswer {
                                        question_id: question_id.clone(),
                                        option_id: Some(option_id.clone()),
                                        text: String::new(),
                                    });
                                }
                            });
                            report(
                                error,
                                assistant::set_question_answers(
                                    &pending_id.get(),
                                    &answers.get_untracked(),
                                ),
                            );
                        })
                        .accessibility_label(Some(option.label.clone().into()))
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .min_h(px(48.0))
                        .px_3()
                        .py_2()
                        .rounded(px(radius::FIELD))
                        .bg(color::surface_2())
                        .border(px(1.0))
                        .border_color(color::line())
                        .transition_colors()
                        .duration(motion::INSTANT)
                        .style_when(checked, |style| {
                            style.bg(color::accent_soft()).border_color(color::accent())
                        })
                        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .gap(px(2.0))
                                .child(text(option.label).typo(Type::Body).text_color(move || {
                                    if checked() {
                                        color::accent_ink()
                                    } else {
                                        color::ink()
                                    }
                                }))
                                .child((!option.description.is_empty()).then(|| {
                                    text(option.description)
                                        .typo(Type::Caption)
                                        .text_color(color::muted())
                                })),
                        )
                        .child(
                            view()
                                .size(px(20.0))
                                .rounded_full()
                                .items_center()
                                .justify_center()
                                .border(px(1.5))
                                .border_color(move || {
                                    if checked() {
                                        color::accent()
                                    } else {
                                        color::line_strong()
                                    }
                                })
                                .style_when(checked, |s| s.bg(color::accent()))
                                .child(when(checked, || {
                                    icon(Icon::Check, 12.0, color::on_action())
                                })),
                        )
                }))
        }))
        .child(
            text(|| {
                copy(
                    "Choose an option, or add your answer in the message below.",
                    "选择选项，或在下方输入补充回答。",
                )
            })
            .typo(Type::Caption)
            .text_color(color::muted()),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    Btn::primary()
                        .size(Size::Small)
                        .label(|| copy("Continue", "继续").into())
                        .disabled(assistant::busy)
                        .on_press(move || {
                            let text = assistant::composer_text();
                            let values = answers.get_untracked();
                            if validation
                                .validate_answers(
                                    &values,
                                    &text,
                                    !assistant::attachments().is_empty(),
                                )
                                .is_err()
                            {
                                error.set(Some(
                                    copy(
                                        "Answer the required questions or add a message.",
                                        "请选择必填问题，或输入补充回答。",
                                    )
                                    .into(),
                                ));
                                return;
                            }
                            report(
                                error,
                                assistant::answer_questions(
                                    &submit_id,
                                    values,
                                    text,
                                    preview.get_untracked().selection(),
                                ),
                            );
                        }),
                )
                .child(
                    Btn::ghost()
                        .size(Size::Small)
                        .label(|| copy("Dismiss suggestion", "忽略建议").into())
                        .disabled(assistant::busy)
                        .on_press(move || report(error, assistant::dismiss_pending(&id))),
                ),
        )
}
