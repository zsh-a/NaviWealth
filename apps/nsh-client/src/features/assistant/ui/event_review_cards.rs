//! Native receipt for an explicitly requested event reading. Figures are
//! filled from the stored snapshot, not model-written Markdown.

use nsh_core::prelude::*;

use crate::{
    features::{assistant, review::event_review::EventReviewReceipt},
    i18n::catalog::copy,
    ui::{
        Btn, Icon, Size, Type, Typo, color, icon,
        surface::{card, hairline},
    },
};

pub(super) fn receipt(receipt: EventReviewReceipt, allow_followups: bool) -> AnyElement {
    let Some(reading) = receipt.reading() else {
        return view().into_element();
    };
    let opened = signal(false);
    let facts = receipt.snapshot.facts.clone();
    let source = format!(
        "{} · v{} · {}",
        receipt.snapshot.source.name, receipt.snapshot.source.version, receipt.model
    );
    let interpretation = receipt.render(&reading.text);
    view()
        .gap_3()
        .child(
            view()
                .flex_row()
                .gap_2()
                .items_center()
                .child(icon(Icon::Pulse, 20.0, color::accent_ink()))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_1()
                        .child(
                            text(copy("Event review", "事件复盘"))
                                .typo(Type::Headline)
                                .text_color(color::ink()),
                        )
                        .child(text(source).typo(Type::Caption).text_color(color::muted())),
                ),
        )
        .child(
            text(interpretation)
                .typo(Type::Body)
                .text_color(color::body()),
        )
        .child(
            view()
                .gap_2()
                .children(reading.highlights.into_iter().map(|item| {
                    view()
                        .gap_1()
                        .child(
                            text(receipt.render(&item.claim))
                                .typo(Type::Headline)
                                .text_color(color::ink()),
                        )
                        .child(
                            text(item.note)
                                .typo(Type::Subhead)
                                .text_color(color::muted()),
                        )
                })),
        )
        .child(
            Btn::tonal()
                .size(Size::Small)
                .label(move || {
                    if opened.get() {
                        copy("Hide recorded figures", "收起记录数字").into()
                    } else {
                        copy("Show recorded figures", "查看记录数字").into()
                    }
                })
                .on_press(move || opened.update(|v| *v = !*v)),
        )
        .child(when(
            move || opened.get(),
            move || {
                card().p_3().gap_2().children(
                    facts
                        .iter()
                        .enumerate()
                        .map(|(i, fact)| {
                            view().children((i > 0).then(|| hairline(0.0))).child(
                                view()
                                    .gap_1()
                                    .py_1()
                                    .child(
                                        text(fact.label.clone())
                                            .typo(Type::Caption)
                                            .text_color(color::muted()),
                                    )
                                    .child(
                                        text(fact.value.clone())
                                            .typo(Type::Body)
                                            .text_color(color::ink())
                                            .tabular_nums(),
                                    ),
                            )
                        })
                        .collect::<Vec<_>>(),
                )
            },
        ))
        .child(
            text(copy(
                "These are observations from your records, not a medical judgment.",
                "以上为记录中的观察，不是医疗判断。",
            ))
            .typo(Type::Caption)
            .text_color(color::muted()),
        )
        .child(allow_followups.then(|| {
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .children(reading.questions.into_iter().map(|question| {
                    let label = question.clone();
                    Btn::ghost()
                        .size(Size::Small)
                        .label(move || label.clone().into())
                        .on_press(move || {
                            if assistant::composer_text().trim().is_empty()
                                && let Err(problem) = assistant::set_composer(question.clone())
                            {
                                crate::ui::toast::show_toast(problem, None);
                            }
                        })
                }))
        }))
        .into_element()
}
