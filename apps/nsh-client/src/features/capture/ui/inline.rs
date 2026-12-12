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
            let saved = outcome.status == RecordStatus::Saved;
            let discarded = outcome.status == RecordStatus::Discarded;
            let label = match outcome.status {
                RecordStatus::Saved => s().capture_saved_count(outcome.records.len()),
                RecordStatus::Discarded => format!("{} · {}", copy("Draft discarded", "草稿已丢弃"), outcome.records.len()),
                RecordStatus::Undone => copy("Save undone", "已撤销保存").into(),
            };
            let (glyph, tint) = match outcome.status {
                RecordStatus::Saved => (Icon::Check, color::positive()),
                RecordStatus::Discarded => (Icon::Trash, color::muted()),
                RecordStatus::Undone => (Icon::Refresh, color::muted()),
            };
            let receipt = view()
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
                                .text_color(color::ink()),
                        ),
                )
                .child(
                    text(summary::record_brief(&outcome.records))
                        .typo(Type::Body)
                        .text_color(color::muted()),
                )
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
                                    error.set(assistant::restore_capture(&id.get()).err())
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
                                    error.set(crate::features::assistant::ui::view_capture(&id.get()).err())
                                }),
                        )
                        .child(when(
                            move || id.with(|id| assistant::can_undo_capture(id)),
                            move || {
                                Btn::ghost()
                                    .size(Size::Small)
                                    .label(|| copy("Undo", "撤销").into())
                                    .disabled(assistant::busy)
                                    .on_press(move || {
                                        error.set(assistant::undo_capture(&id.get()).err())
                                    })
                            },
                        ))
                }))
                .into_element();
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

fn editor(
    snapshot: crate::features::capture::model::Draft,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let id = stored(snapshot.id.clone());
    let draft = signal(snapshot);
    let requested = computed(move || id.with(|id| assistant::capture_day(id)));
    effect(move || {
        if let Some(next) = id.with(|id| capture::get(id))
            && draft.get_untracked() != next
        {
            draft.set(next);
        }
    });
    let choosing = signal(None::<accounts::Choice>);
    let input = signal(String::new());
    summary::track_revisions(draft);
    card()
        .test_id("record-proposal")
        .px_4()
        .pt_1()
        .pb_3()
        .gap_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(copy("Review before saving", "待确认"))
                        .typo(Type::Callout)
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
                                        format!("{} ({count})", copy("Discard draft", "放弃草稿"))
                                            .into()
                                    } else {
                                        copy("Discard draft", "放弃草稿").into()
                                    }
                                })
                                .disabled(assistant::busy)
                                .on_press(move || {
                                    error.set(
                                        assistant::discard_capture(&draft.get_untracked().id).err(),
                                    )
                                })
                                .px_1()
                                .min_h(px(48.0)),
                        )
                    },
                )),
        )
        .child(dynamic(move || {
            let snapshot = draft.get();
            let choice = choosing.get();
            let day = requested.get();
            untracked(move || match choice {
                Some(accounts::Choice::Account { index, destination }) => {
                    accounts::picker(draft, input, error, choosing, index, destination)
                        .into_element()
                }
                Some(accounts::Choice::Category(index)) => {
                    accounts::category_picker(draft, input, error, choosing, index).into_element()
                }
                Some(accounts::Choice::Value(index)) => {
                    super::editor::edit_value(draft, input, error, choosing, index)
                }
                None => summary::records(&snapshot, choosing, draft, input, error, day),
            })
        }))
        .child(when(
            move || choosing.get().is_some(),
            move || {
                Btn::ghost().label(|| s().back.into()).on_press(move || {
                    dismiss_keyboard();
                    error.set(None);
                    choosing.set(None);
                })
            },
        ))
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
                                        error.set(
                                            assistant::confirm_capture(&draft.get_untracked())
                                                .err(),
                                        )
                                    })
                                    .flex_grow(1.0)
                                    .min_h(px(48.0)),
                            ),
                    )
            },
        ))
}
