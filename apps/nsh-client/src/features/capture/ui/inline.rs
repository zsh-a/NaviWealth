//! Record review stays in its conversation; saving replaces it with a receipt.
use super::{accounts, summary};
use crate::{
    features::{assistant, assistant::model::RecordStatus, capture::workflow as capture},
    i18n::{catalog::copy, s},
    ui::{
        Btn, Icon, Size, Type, Typo, color, icon,
        surface::{card, hairline},
    },
};
use nsh_core::prelude::*;

pub(crate) fn inline_review(capture_id: String) -> impl IntoElement {
    let id = stored(capture_id);
    let error = signal(None::<String>);
    let available = computed(move || {
        id.with(|id| {
            capture::project(|drafts| {
                drafts.iter().find(|draft| draft.id == *id).map(|draft| {
                    (
                        !draft.records.is_empty(),
                        draft.status == crate::features::capture::model::Status::Failed,
                    )
                })
            })
        })
    });
    let was_editing = stored(false);
    let outcome = computed(move || {
        assistant::with_current(|session| {
            session.and_then(|session| {
                session
                    .record_actions
                    .iter()
                    .find(|action| id.with(|id| action.capture_id == *id))
                    .cloned()
            })
        })
    });
    view()
        .gap_3()
        .child(dynamic(move || {
            if let Some((has_records, failed)) = available.get() {
                if has_records && let Some(snapshot) = untracked(|| id.with(|id| capture::get(id))) {
                    was_editing.replace(true);
                    return untracked(move || editor(snapshot, error)).into_element();
                }
                return if failed {
                    text(copy("The earlier attempt did not finish. Your input is kept; send it again to continue.", "上次识别未完成，输入已保留。重新发送即可继续。"))
                        .typo(Type::Subhead).text_color(color::muted()).into_element()
                } else { view().into_element() };
            }
            let Some(outcome) = outcome.get() else {
                return view().into_element();
            };
            let receipt = inline_receipt(outcome, error, || {}).into_element();
            if was_editing.replace(false) {
                crate::ui::feedback::appear(0,receipt).into_element()
            } else {
                receipt
            }
        }))
        .child(when(
            move || error.get().is_some(),
            move || {
                text(move || error.get().unwrap_or_default())
                    .typo(Type::Subhead)
                    .text_color(color::danger())
            },
        ))
}

pub(crate) fn inline_receipt(
    outcome: assistant::model::RecordAction,
    error: Signal<Option<String>>,
    on_undo: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let id = stored(outcome.capture_id.clone());
    let saved = outcome.status == RecordStatus::Saved;
    let discarded = outcome.status == RecordStatus::Discarded;
    let label = match outcome.status {
        RecordStatus::Saved => s().capture_saved_count(outcome.records.len()),
        RecordStatus::Discarded => format!(
            "{} · {}",
            copy("Draft discarded", "草稿已丢弃"),
            outcome.records.len()
        ),
        RecordStatus::Undone => copy("Save undone", "已撤销保存").into(),
    };
    let (glyph, tint) = match outcome.status {
        RecordStatus::Saved => (Icon::Check, color::positive()),
        RecordStatus::Discarded => (Icon::Trash, color::muted()),
        RecordStatus::Undone => (Icon::Refresh, color::muted()),
    };
    view()
        .rounded(px(crate::ui::theme::radius::FIELD))
        .bg(move || tint.opacity(0.075))
        .px_3()
        .test_id("record-receipt")
        .py_2()
        .gap_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(icon(glyph, 18.0, tint))
                .child(
                    text(label)
                        .typo(Type::Subhead)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tint),
                ),
        )
        .child(
            text(summary::record_brief(&outcome.records))
                .typo(Type::Body)
                .text_color(color::muted()),
        )
        .child(summary::batch_total(&outcome.records).map(|total| {
            text(total)
                .typo(Type::Amount)
                .tabular_nums()
                .text_color(color::ink())
        }))
        .child(when(
            move || discarded && id.with(|id| assistant::can_restore_capture(id)),
            move || {
                view().flex_row().child(
                    Btn::tonal()
                        .size(Size::Small)
                        .icon(Icon::Refresh)
                        .label(|| copy("Restore draft", "恢复草稿").into())
                        .disabled(assistant::busy)
                        .on_press(move || {
                            error.try_set(assistant::restore_capture(&id.get()).err());
                        }),
                )
            },
        ))
        .child(saved.then(|| {
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child(
                    Btn::ghost()
                        .size(Size::Small)
                        .label(|| copy("View", "查看").into())
                        .on_press(move || {
                            error.set(crate::features::assistant::ui::view_capture(&outcome).err())
                        }),
                )
                .child(when(
                    move || id.with(|id| assistant::can_undo_capture(id)),
                    move || {
                        Btn::ghost()
                            .size(Size::Small)
                            .label(|| copy("Undo", "撤销").into())
                            .disabled(assistant::busy)
                            .on_press(move || match assistant::undo_capture(&id.get()) {
                                Ok(()) => on_undo(),
                                Err(problem) => error.set(Some(problem)),
                            })
                    },
                ))
        }))
        .into_element()
}

fn editor(
    snapshot: crate::features::capture::model::Draft,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let id = stored(snapshot.id.clone());
    let draft = signal(snapshot);
    let expanded = signal(true);
    let requested = computed(move || id.with(|id| assistant::capture_day(id)));
    let attention = computed(move || draft.with(|d| capture::attention_rows(d, requested.get())));
    effect(move || {
        if let Some(next) = id.with(|id| capture::get(id))
            && draft.get_untracked() != next
        {
            draft.set(next);
        }
    });
    let choosing = signal(None::<accounts::Choice>);
    let input = signal(String::new());
    let save = accounts::commit_choice(draft, input, error, choosing);
    summary::track_revisions(draft);
    let proposal = element_ref();
    let previous = stored(None);
    let shift = animated_value(0.0);
    effect(move || {
        let next = choosing.get();
        let old = previous.replace(next);
        if reduce_motion() {
            shift.set(0.0);
        } else if old != next {
            // Keep the card anchored in the conversation while its contents
            // move forward into a picker or back to the reviewed values.
            shift.set(if next.is_some() { 12.0 } else { -12.0 });
            shift.timing(0.0, crate::ui::motion::REFLOW, crate::ui::motion::SETTLE);
            proposal.animate_layout(nsh_core::element::LayoutTransition::new(
                nsh_core::element::LayoutCurve::EaseOut,
                crate::ui::motion::REFLOW,
            ));
        }
    });
    card()
        .element_ref(&proposal)
        .test_id("record-proposal")
        .bg(move || {
            if choosing.get().is_some() {
                color::surface()
            } else {
                crate::ui::theme::active().group()
            }
        })
        .border_color(move || {
            if choosing.get().is_some() {
                color::accent().opacity(0.36)
            } else {
                crate::ui::material::edge()
            }
        })
        .transition_colors()
        .duration(crate::ui::motion::FAST)
        .px_4()
        .pt_1()
        .pb_3()
        .gap_1()
        .child(when(
            move || !matches!(choosing.get(), Some(accounts::Choice::Value(_))),
            move || {
                view()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                text(move || match choosing.get() {
                                    Some(accounts::Choice::Category(_)) => s().category,
                                    Some(accounts::Choice::Account {
                                        destination: true, ..
                                    }) => s().to_account,
                                    Some(accounts::Choice::Account { .. }) => s().own_account,
                                    None | Some(accounts::Choice::Value(_)) => {
                                        copy("Review before saving", "待确认")
                                    }
                                })
                                .typo(Type::Label)
                                .flex_1()
                                .min_w(px(0.0))
                                .text_color(color::accent_ink()),
                            )
                            .child(when(
                                move || choosing.get().is_none(),
                                move || {
                                    view().child(
                                        Btn::ghost()
                                            .size(Size::Small)
                                            .label(move || {
                                                let count = draft.with(|d| d.records.len());
                                                if count > 1 {
                                                    format!(
                                                        "{} ({count})",
                                                        copy("Discard draft", "放弃草稿")
                                                    )
                                                    .into()
                                                } else {
                                                    copy("Discard draft", "放弃草稿").into()
                                                }
                                            })
                                            .disabled(assistant::busy)
                                            .on_press(move || {
                                                error.set(
                                                    assistant::discard_capture(
                                                        &draft.get_untracked().id,
                                                    )
                                                    .err(),
                                                )
                                            })
                                            .px_1()
                                            .min_h(px(48.0)),
                                    )
                                },
                            ))
                            .child(when(
                                move || choosing.get().is_some(),
                                move || {
                                    Btn::ghost()
                                        .size(Size::Small)
                                        .label(|| s().back.into())
                                        .on_press(move || {
                                            dismiss_keyboard();
                                            error.set(None);
                                            choosing.set(None);
                                        })
                                        .min_h(px(48.0))
                                        .px_1()
                                },
                            )),
                    )
                    .child(hairline(0.0))
            },
        ))
        .child(when(
            move || choosing.get().is_none() && draft.with(|d| d.records.len() > 1),
            move || {
                crate::ui::surface::disclosure(expanded, move || {
                    draft.with(|d| {
                        let count = d.records.len();
                        let label = format!("{} {}", count, copy("records", "条记录"));
                        summary::batch_total(&d.records)
                            .map_or(label.clone(), |value| format!("{label} · {value}"))
                            .into()
                    })
                })
            },
        ))
        .child(dynamic(move || {
            let rows = attention.get();
            if choosing.get().is_some() || rows.is_empty() {
                return None;
            }
            let numbers = rows
                .into_iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            Some(
                text(format!(
                    "{} {numbers}",
                    copy("Check records:", "请核对以下记录：")
                ))
                .typo(Type::Subhead)
                .text_color(color::caution())
                .pb_1(),
            )
        }))
        .child(
            view()
                .style_when(
                    move || {
                        choosing.get().is_none()
                            && draft.with(|d| d.records.len() > 1)
                            && !expanded.get()
                    },
                    |s| s.hidden(),
                )
                .bind_translate_x(&shift)
                .child(dynamic(move || {
                    let snapshot = draft.get();
                    let choice = choosing.get();
                    let day = requested.get();
                    untracked(move || match choice {
                        Some(accounts::Choice::Account { index, destination }) => {
                            accounts::picker(draft, save, index, destination).into_element()
                        }
                        Some(accounts::Choice::Category(index)) => {
                            accounts::category_picker(draft, save, index).into_element()
                        }
                        Some(accounts::Choice::Value(index)) => {
                            super::editor::edit_value(draft, input, error, choosing, index)
                        }
                        None => summary::records(&snapshot, choosing, draft, input, error, day),
                    })
                })),
        )
        .child(when(
            move || choosing.get().is_none(),
            move || {
                view()
                    .gap_2()
                    .child(dynamic(move || {
                        let hits = draft.with(|d| assistant::studio::duplicate(&d.records));
                        (!hits.is_empty()).then(|| {
                            view()
                                .gap_1()
                                .child(
                                    text(copy(
                                        "Possible duplicate · check before saving",
                                        "疑似重复，请先核对已有记录",
                                    ))
                                    .typo(Type::Callout)
                                    .text_color(color::caution()),
                                )
                                .children(hits.into_iter().map(|t| {
                                    let label = format!(
                                        "{} · {} · {}",
                                        t.at.date(),
                                        crate::features::records::record_labels::transaction_title(
                                            &t
                                        ),
                                        t.own_postings()
                                            .next()
                                            .map(|p| crate::i18n::money_format::format(
                                                p.amount,
                                                p.account.currency()
                                            ))
                                            .unwrap_or_default()
                                    );
                                    Btn::ghost()
                                        .size(Size::Small)
                                        .label(move || label.clone().into())
                                        .on_press(move || {
                                            crate::features::finance::ui::transactions::open_record(
                                                t.id.clone(),
                                            )
                                        })
                                }))
                        })
                    }))
                    .child(hairline(0.0))
                    .child(
                        view()
                            .flex_row()
                            .gap_2()
                            .style_when(
                                || {
                                    let threshold =
                                        if s().lang == navi_health::recognition::Lang::Zh {
                                            312.0
                                        } else {
                                            370.0
                                        };
                                    window().width.0 / font_scale() < threshold
                                },
                                |s| s.flex_col(),
                            )
                            .child(
                                Btn::ghost()
                                    .size(Size::Small)
                                    .label(|| copy("Edit in chat", "用对话修改").into())
                                    .disabled(assistant::busy)
                                    .on_press(move || {
                                        error.set(
                                            assistant::edit_capture(&draft.get_untracked().id)
                                                .err(),
                                        )
                                    })
                                    .px_2()
                                    .min_h(px(48.0)),
                            )
                            .child(
                                Btn::primary()
                                    .size(Size::Small)
                                    .label(move || {
                                        let count = draft.with(|d| d.records.len());
                                        if count > 1 {
                                            format!(
                                                "{} ({count})",
                                                copy("Confirm and save", "确认保存")
                                            )
                                            .into()
                                        } else {
                                            copy("Confirm and save", "确认保存").into()
                                        }
                                    })
                                    .disabled(move || {
                                        assistant::busy()
                                            || draft.with(|d| {
                                                d.needs_day_choice(requested.get())
                                                    || !capture::ready(d)
                                            })
                                    })
                                    .on_press(move || {
                                        let result =
                                            assistant::confirm_capture(&draft.get_untracked());
                                        if result.is_ok() {
                                            haptic(nsh_core::Haptic::Notification(
                                                nsh_core::HapticNotification::Success,
                                            ));
                                        }
                                        error.try_set(result.err());
                                    })
                                    .flex_grow(1.0)
                                    .min_h(px(48.0)),
                            ),
                    )
            },
        ))
}
