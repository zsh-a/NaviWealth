//! Figures: the one way numbers are shown (whole part, quieter decimals,
//! muted unit), numbers that count to their new value, and the macro tiles
//! that show where the energy comes from.

use std::time::Duration;

use nsh_core::prelude::*;

use super::{
    Typo,
    theme::{Type, color, motion},
};
use crate::i18n::format;
use navi_health::nutrition::Nutrients;

/// A number that eases from what it showed to each new `value`; it jumps
/// with reduced motion.
pub fn counted(value: impl Fn() -> f64 + 'static) -> Signal<f64> {
    let target = computed(value);
    // Existing data must be readable on the first frame. Only a later edit
    // earns a brief transition; mounting a page never counts up from zero.
    let shown = signal(untracked(|| target.get()));
    effect(move || {
        let to = target.get();
        let from = shown.get_untracked();
        if untracked(reduce_motion) || from == 0.0 || (to - from).abs() < 0.5 {
            shown.set(to);
            return;
        }
        // The effect's next run (a newer value) cancels this count.
        spawn(async move {
            let started = nsh_core::time::now();
            loop {
                timer(Duration::from_millis(16)).await;
                let t =
                    (started.elapsed().as_secs_f64() * 1000.0 / f64::from(motion::FAST)).min(1.0);
                let eased = 1.0 - (1.0 - t).powi(3);
                shown.set(from + (to - from) * eased);
                if t >= 1.0 {
                    break;
                }
            }
        });
    });
    shown
}

/// Splits a written number into its whole part and its decimals
/// (`72.9` → `72`, `.9`); grouping commas stay with the whole part.
pub fn split_decimals(written: &str) -> (&str, &str) {
    match written.rfind('.') {
        Some(at)
            if written[at + 1..].chars().all(|c| c.is_ascii_digit()) && at + 1 < written.len() =>
        {
            written.split_at(at)
        }
        _ => (written, ""),
    }
}

/// Every number the app shows on its own: the whole part in ink, decimals
/// one step quieter, the unit muted on the same baseline. A faint dash and
/// no unit when there is no value, so a missing record never reads as zero.
pub fn stat(
    value: impl Fn() -> Option<String> + Copy + 'static,
    unit: impl Fn() -> String + Copy + 'static,
) -> View {
    let part = move |decimals: bool| {
        move || match value() {
            Some(written) => {
                let (whole, rest) = split_decimals(&written);
                if decimals {
                    rest.to_owned()
                } else {
                    whole.to_owned()
                }
            }
            None if decimals => String::new(),
            None => "—".to_owned(),
        }
    };
    view()
        .flex_row()
        .items_baseline()
        .min_w(px(0.0))
        .child(
            text(part(false))
                .typo(Type::Display)
                .tabular_nums()
                .number_of_lines(1)
                .text_color(move || {
                    if value().is_some() {
                        color::ink()
                    } else {
                        color::muted()
                    }
                }),
        )
        .child(
            text(part(true))
                .typo(Type::Display)
                .text_size(px(Type::Display.metrics().0 * 0.74))
                .tabular_nums()
                .number_of_lines(1)
                .text_color(color::muted()),
        )
        .child(
            text(move || match value() {
                Some(_) => unit(),
                None => String::new(),
            })
            .typo(Type::Callout)
            .text_color(color::muted())
            .number_of_lines(1)
            .ml(px(4.0)),
        )
}

/// Match the allocation ribbon. On a narrow sheet put each nutrient and its
/// amount on one row so all three shares stay visible above the actions.
pub fn macro_ribbon(
    labels: [fn() -> &'static str; 3],
    total: impl Fn() -> Nutrients + Copy + 'static,
    logged: impl Fn() -> bool + Copy + 'static,
) -> impl IntoElement {
    let p = super::theme::active();
    let tints = [p.protein, p.carbs, p.fat];
    let stacked = || font_scale() > 1.2 || window().width.0 / font_scale() < 345.0;
    view()
        .gap(px(10.0))
        .child(
            view()
                .flex_row()
                .h(px(6.0))
                .gap(px(2.0))
                .rounded_full()
                .overflow_hidden()
                .bg(color::track())
                .accessibility_elements_hidden(true)
                .children((0..3).map(move |part| {
                    let share = move || {
                        if logged() {
                            total().energy_split().shares()[part] as f32
                        } else {
                            0.0
                        }
                    };
                    view().h_full().w(px(0.0)).flex_grow(share).bg(tints[part])
                })),
        )
        .child(
            view()
                .flex_row()
                .gap_3()
                .style_when(stacked, |s| s.flex_col().gap_2())
                .children((0..3).map(move |part| {
                    let grams = move || {
                        let t = total();
                        [t.protein, t.carbs, t.fat][part]
                    };
                    let percent = move || total().energy_split().percents()[part];
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(2.0))
                        .style_when(stacked, |s| {
                            s.flex_grow(0.0)
                                .basis(auto())
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .flex_wrap()
                                .gap_2()
                        })
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .child(view().size(px(6.0)).rounded_full().bg(tints[part]))
                                .child(
                                    text(labels[part])
                                        .typo(Type::Caption)
                                        .text_color(color::muted())
                                        .number_of_lines(1),
                                ),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_baseline()
                                .gap(px(4.0))
                                .flex_wrap()
                                .child(
                                    text(move || {
                                        if logged() {
                                            format!("{} g", format::grams(grams()))
                                        } else {
                                            "—".into()
                                        }
                                    })
                                    .typo(Type::Subhead)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .tabular_nums()
                                    .text_color(color::ink())
                                    .number_of_lines(1),
                                )
                                .child(
                                    text(move || {
                                        if logged() {
                                            format::percent(percent())
                                        } else {
                                            String::new()
                                        }
                                    })
                                    .typo(Type::Caption)
                                    .tabular_nums()
                                    .text_color(color::muted())
                                    .number_of_lines(1),
                                ),
                        )
                })),
        )
}
