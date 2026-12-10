//! Record review stays in its conversation; saving replaces it with a receipt.
use super::{accounts, summary};
use crate::{
    data::{assistant, assistant_store::RecordStatus, capture},
    i18n::{catalog::copy, s},
    ui::{
        Btn, Icon, Size, Type, Typo, color, icon,
        surface::{card, hairline},
        theme::radius,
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
                        draft.status == crate::domain::capture::Status::Failed,
                    )
                })
            })
        })
    });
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
            crate::ui::surface::card()
                .rounded(px(radius::WELL))
                .px_4()
                .py_3()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(icon(glyph, 15.0, tint))
                        .child(
                            text(label)
                                .typo(Type::Subhead)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color::ink()),
                        ),
                )
                .child(
                    text(summary::record_brief(&outcome.records))
                        .typo(Type::Caption)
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
                            Btn::tonal()
                                .size(Size::Small)
                                .label(|| copy("View", "查看").into())
                                .on_press(move || {
                                    error.set(assistant::view_capture(&id.get()).err())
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
                .into_element()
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
    snapshot: crate::domain::capture::Draft,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let id = stored(snapshot.id.clone());
    let draft = signal(snapshot);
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
        .p_3()
        .gap_2()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(view().size(px(8.0)).rounded_full().bg(color::caution()))
                        .child(
                            text(move || {
                                let count = draft.with(|d| d.records.len());
                                if s().lang == crate::domain::recognition::Lang::Zh {
                                    format!("待确认 · {count} 条记录")
                                } else if count == 1 {
                                    "Pending · 1 record".to_owned()
                                } else {
                                    format!("Pending · {count} records")
                                }
                            })
                            .typo(Type::Subhead)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::ink()),
                        ),
                )
                .child(
                    text(|| copy("Review before saving", "确认后才会写入"))
                        .typo(Type::Caption)
                        .text_color(color::muted()),
                ),
        )
        .child(hairline(0.0))
        .child(dynamic(move || {
            let snapshot = draft.get();
            let choice = choosing.get();
            untracked(move || match choice {
                Some(accounts::Choice::Account { index, destination }) => {
                    accounts::picker(draft, input, error, choosing, index, destination)
                        .into_element()
                }
                Some(accounts::Choice::Category(index)) => {
                    accounts::category_picker(draft, input, error, choosing, index).into_element()
                }
                Some(accounts::Choice::Value(index)) => {
                    summary::edit_value(draft, input, error, choosing, index)
                }
                None => summary::records(&snapshot, choosing, draft, input, error),
            })
        }))
        .child(when(
            move || choosing.get().is_some(),
            move || {
                Btn::ghost()
                    .label(|| s().back.into())
                    .on_press(move || choosing.set(None))
            },
        ))
        .child(when(
            move || choosing.get().is_none(),
            move || {
                view()
                    .gap_2()
                    .child(hairline(0.0))
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .style_when(|| font_scale() > 1.2, |s| s.flex_col())
                            .child(
                                Btn::ghost()
                                    .size(Size::Small)
                                    .label(move || {
                                        let count = draft.with(|d| d.records.len());
                                        if count > 1 {
                                            format!(
                                                "{} ({count})",
                                                copy("Discard draft", "丢弃草稿")
                                            )
                                            .into()
                                        } else {
                                            copy("Discard draft", "丢弃草稿").into()
                                        }
                                    })
                                    .disabled(assistant::busy)
                                    .on_press(move || {
                                        error.set(
                                            assistant::discard_capture(&draft.get_untracked().id)
                                                .err(),
                                        )
                                    })
                                    .flex_grow(1.0)
                                    .min_h(px(44.0)),
                            )
                            .child(
                                Btn::tonal()
                                    .size(Size::Small)
                                    .label(|| copy("Modify this record", "修改这条记录").into())
                                    .disabled(assistant::busy)
                                    .on_press(move || {
                                        error.set(
                                            assistant::edit_capture(&draft.get_untracked().id)
                                                .err(),
                                        )
                                    })
                                    .flex_grow(1.0)
                                    .min_h(px(44.0)),
                            ),
                    )
                    .child(
                        Btn::primary()
                            .size(Size::Small)
                            .label(move || {
                                let count = draft.with(|d| d.records.len());
                                if count > 1 {
                                    format!("{} ({count})", copy("Confirm and save", "确认保存"))
                                        .into()
                                } else {
                                    copy("Confirm and save", "确认保存").into()
                                }
                            })
                            .disabled(move || assistant::busy() || !capture::ready(&draft.get()))
                            .on_press(move || {
                                error.set(assistant::confirm_capture(&draft.get_untracked()).err())
                            })
                            .flex_grow(1.0)
                            .min_h(px(44.0)),
                    )
            },
        ))
}
