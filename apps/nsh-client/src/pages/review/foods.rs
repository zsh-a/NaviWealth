//! Totals and editable food list for an already saved meal.

use nsh_core::prelude::*;

use super::draft::{Draft, Editing};
use crate::{
    domain::{
        format,
        nutrition::{Food, FoodSource, extras_complete, total},
    },
    i18n::{catalog::copy, s},
    pages::rows::{INSET, PRESS_BLEED},
    ui::{
        Btn, Icon, Size, Type, Typo, color,
        feedback::{Tone, appear, badge},
        figures::{counted, macro_ribbon, stat},
        icon, radius,
        surface::{hairline, row_button, section_header},
    },
};

pub fn foods_section(draft: Draft) -> impl IntoElement {
    // The save action already shows the live total. Put editable portions
    // within reach before the nutrition breakdown, even on a short phone.
    view().gap_4().child(food_list(draft)).child(when(
        move || draft.foods.with(|foods| !foods.is_empty()),
        move || summary(draft),
    ))
}

/// With a single food the row already reports the entire meal's energy.
fn summary(draft: Draft) -> impl IntoElement {
    let sum = computed(move || draft.foods.with(|foods| total(foods)));
    appear(
        0,
        view()
            .pt_4()
            .border_t(px(0.5))
            .border_color(color::line())
            .gap_4()
            .child(
                when(
                    move || draft.foods.with(|foods| foods.len() > 1),
                    move || {
                        view()
                            .gap(px(4.0))
                            .child(
                                text(|| s().total)
                                    .typo(Type::Label)
                                    .text_color(color::muted()),
                            )
                            .child({
                                let shown = counted(move || sum.get().kcal);
                                stat(
                                    move || Some(format::kcal(shown.get())),
                                    || s().kcal.to_owned(),
                                )
                            })
                    },
                )
                .otherwise(|| section_header(|| copy("Nutrition", "营养构成"), None)),
            )
            .child(macro_ribbon(
                [|| s().protein, || s().carbs, || s().fat],
                move || sum.get(),
                || true,
            ))
            .child(when(
                move || sum.get().extra.is_some(),
                move || {
                    text(move || {
                        let extra = sum.get().extra.unwrap_or_default();
                        let complete = draft.foods.with(|foods| extras_complete(foods));
                        s().extras_line(&extra, complete)
                    })
                    .typo(Type::Caption)
                    .tabular_nums()
                    .text_color(color::muted())
                },
            )),
    )
}

fn food_list(draft: Draft) -> impl IntoElement {
    view()
        .gap_3()
        .child(section_header(
            || s().foods,
            Some(
                Btn::ghost()
                    .size(Size::Small)
                    .icon(Icon::Plus)
                    .label(|| s().add_food.into())
                    .on_press(move || draft.editing.set(Some(Editing::New)))
                    .into_element(),
            ),
        ))
        .child(each(
            draft.foods,
            |food: &Food| food.id,
            move |food, index| food_row(draft, food, index),
        ))
}

fn food_row(draft: Draft, food: ReadSignal<Food>, index: ReadSignal<usize>) -> impl IntoElement {
    let id = food.with_untracked(|food| food.id);
    view()
        .child(when(move || index.get() > 0, || hairline(INSET)))
        .child(
            row_button(move || draft.editing.set(Some(Editing::Food(id))))
                .mx(px(-PRESS_BLEED))
                .px(px(INSET + PRESS_BLEED))
                .rounded(px(radius::FIELD))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(6.0))
                        .child(
                            text(move || food.with(|f| f.name.clone()))
                                .typo(Type::Headline)
                                .text_color(color::ink())
                                .number_of_lines(2),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    text(move || {
                                        food.with(|f| {
                                            format!("{} {}", format::grams(f.grams), s().grams_unit)
                                        })
                                    })
                                    .typo(Type::Subhead)
                                    .tabular_nums()
                                    .text_color(color::muted()),
                                )
                                .child(dynamic(move || {
                                    let (source, check) =
                                        food.with(|f| (f.source.clone(), f.needs_check()));
                                    untracked(|| source_badge(&source, check))
                                })),
                        ),
                )
                .child(
                    view()
                        .items_end()
                        .child(
                            text(move || food.with(|f| format::kcal(f.amount().kcal)))
                                .typo(Type::Headline)
                                .tabular_nums()
                                .text_color(color::ink()),
                        )
                        .child(
                            text(|| s().kcal)
                                .typo(Type::Caption)
                                .text_color(color::muted()),
                        ),
                )
                .child(icon(Icon::ChevronRight, 16.0, color::faint())),
        )
}

fn source_badge(source: &FoodSource, check: bool) -> AnyElement {
    match (source, check) {
        (_, true) => badge(|| s().badge_check, Tone::Caution, Some(Icon::Alert)).into_element(),
        (FoodSource::Estimate, false) => {
            badge(|| s().badge_estimate, Tone::Neutral, None).into_element()
        }
        (FoodSource::ExtensionEstimate, false) => badge(
            || crate::i18n::catalog::copy("Extension estimate", "扩展估算"),
            Tone::Neutral,
            None,
        )
        .into_element(),
        (FoodSource::Catalog { .. }, false) => badge("USDA", Tone::Neutral, None).into_element(),
        (FoodSource::Manual, false) => {
            badge(|| s().manual_source, Tone::Neutral, None).into_element()
        }
    }
}
