//! A local, editable suggestion. Nothing is placed in chat or used for
//! retrieval until the owner chooses Save memory.
use super::*;
use crate::{
    features::assistant::memory::learning::{self, Offer},
    i18n::format::grams,
    ui::{
        feedback::confirm_discard,
        sheet::{self, SheetMode},
        surface::row_button,
        toast::show_toast,
    },
};

fn summary(offer: &Offer) -> String {
    let n = offer.samples.len();
    let amount = grams(offer.grams);
    let hits = offer.hits;
    let shop = &offer.merchant;
    let food = &offer.food;
    match s().lang {
        Lang::Zh => format!("最近 {n} 次在{shop}，有 {hits} 次把{food}改为 {amount} g。"),
        _ => {
            format!("You changed {food} to {amount} g on {hits} of your last {n} visits to {shop}.")
        }
    }
}

pub(super) fn panel() -> impl IntoElement {
    let candidate = learning::watch();
    let editing = signal(None::<Offer>);
    let prompt = dynamic(move || {
        let offer = candidate.get()?;
        let review = offer.clone();
        Some(
            view()
                .test_id("portion-suggestion")
                .gap_1()
                .child(
                    row_button(move || editing.set(Some(review.clone())))
                        .px_0()
                        .gap_2()
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.))
                                .gap_1()
                                .child(
                                    text(copy("Remember this portion?", "记住这个份量？"))
                                        .typo(Type::Headline)
                                        .text_color(color::ink()),
                                )
                                .child(
                                    text(summary(&offer))
                                        .typo(Type::Callout)
                                        .tabular_nums()
                                        .text_color(color::body()),
                                ),
                        )
                        .child(icon(Icon::ChevronRight, 16., color::muted())),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .child(
                            Btn::link()
                                .label(|| copy("Review examples", "核对样本").into())
                                .on_press(move || editing.set(candidate.get_untracked()))
                                .test_id("review-portion"),
                        )
                        .child(
                            Btn::quiet()
                                .label(|| copy("Ignore", "忽略").into())
                                .disabled(assistant::busy)
                                .on_press(move || {
                                    if let Err(e) = learning::resolve(&offer, None) {
                                        show_toast(e, None)
                                    }
                                })
                                .test_id("ignore-portion"),
                        ),
                ),
        )
    });
    view().child(prompt).child(sheet::retained(
        move || editing.get(),
        move |offer| {
            let draft = signal(offer.wording());
            let text_at_open = stored(offer.wording());
            let error = signal(None::<String>);
            let asking = signal(false);
            let close = move || {
                if draft.get_untracked() != text_at_open.get() {
                    confirm_discard(asking, move || editing.set(None));
                } else {
                    editing.set(None)
                }
            };
            let source = stored(offer.clone());
            let save = move || {
                dismiss_keyboard();
                let input = draft.get_untracked();
                let text = input.clone();
                super::saved::choose_update(&input, None, move |old| {
                    let Some(expected) = editing.try_get().flatten() else {
                        return;
                    };
                    if expected != source.get() {
                        return;
                    }
                    let result = learning::resolve(&expected, Some((&text, old.as_ref())));
                    crate::ui::haptics::outcome(result.is_ok());
                    match result {
                        Ok(()) => {
                            editing.set(None);
                            show_toast(copy("Memory saved", "已保存记忆"), None)
                        }
                        Err(e) => error.set(Some(e)),
                    }
                })
            };
            let body = view()
                .gap_3()
                .child(
                    text(summary(&offer))
                        .typo(Type::Body)
                        .text_color(color::ink()),
                )
                .child(field(
                    || copy("Memory · all topics", "记忆 · 全部话题"),
                    crate::ui::field::text_area(draft)
                        .test_id("portion-memory-text")
                        .min_h(px(100.)),
                ))
                .child(
                    text(copy(
                        "Dining alone · Estimate → saved",
                        "单人堂食 · 估算 → 已保存",
                    ))
                    .typo(Type::Subhead)
                    .text_color(color::muted()),
                )
                .children(offer.samples.into_iter().map(|row| {
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .justify_between()
                        .child(
                            text(s().short_date(row.day))
                                .typo(Type::Callout)
                                .text_color(color::muted()),
                        )
                        .child(
                            text(format!(
                                "{} g → {} g",
                                grams(row.estimated),
                                grams(row.confirmed)
                            ))
                            .typo(Type::Callout)
                            .tabular_nums()
                            .text_color(color::ink()),
                        )
                }));
            sheet::task_sheet(
                move || editing.with(Option::is_some),
                close,
                || SheetMode::Editor,
                sheet::sheet_header(
                    || copy("Review portion", "核对份量").into(),
                    None,
                    || s().cancel.into(),
                    close,
                ),
                body,
                view()
                    .gap_1()
                    .child(dynamic(move || {
                        error
                            .get()
                            .map(|e| text(e).typo(Type::Subhead).text_color(color::danger()))
                    }))
                    .child(
                        Btn::primary()
                            .label(|| copy("Save memory", "保存记忆").into())
                            .disabled(move || {
                                assistant::busy()
                                    || draft.with(|s| s.trim().is_empty())
                                    || candidate.with(|v| v.as_ref() != Some(&source.get()))
                            })
                            .on_press_silent(save)
                            .test_id("save-portion-memory"),
                    ),
            )
            .into_element()
        },
    ))
}
