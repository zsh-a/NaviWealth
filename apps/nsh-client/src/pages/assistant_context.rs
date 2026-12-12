//! Review the exact one-turn additions without leaving the composer.
use super::*;
use crate::ui::{
    sheet::{SheetMode, retained, sheet_header, task_sheet},
    surface::row_button,
};

pub(super) fn bar(preview: Signal<Preview>) -> impl IntoElement {
    let opened = signal(false);
    let close = move || opened.set(false);
    let entry = dynamic(move || {
        let data = preview.get();
        if data.items.is_empty() && !data.search_off() {
            return None;
        }
        let count = data.selected().count();
        let label = if data.has_conflict() {
            copy("Check conflicting memories", "核对可能冲突的记忆").to_owned()
        } else if count > 0 {
            format!(
                "{} · {count}",
                copy("Included with this message", "随消息发送")
            )
        } else if data.search_off() {
            copy("Memory off for this message", "本次不检索记忆").into()
        } else {
            copy("Add local context", "附上相关数据").into()
        };
        Some(
            row_button(move || {
                dismiss_keyboard();
                opened.set(true);
            })
            .test_id("turn-context")
            .px_4()
            .gap_2()
            .min_h(px(48.))
            .child(icon(Icon::Bookmark, 16., color::accent_ink()))
            .child(
                text(label)
                    .typo(Type::Subhead)
                    .text_color(color::accent_ink())
                    .flex_1(),
            )
            .child(icon(Icon::ChevronRight, 15., color::muted())),
        )
    });
    let sheet = retained(
        move || opened.get().then_some(()),
        move |_| {
            task_sheet(
                move || opened.get(),
                close,
                || SheetMode::Compact,
                sheet_header(
                    || copy("Include with this message", "随本次消息发送").into(),
                    None,
                    || s().close.into(),
                    close,
                ),
                choices(preview),
                Btn::tonal()
                    .label(|| copy("Done", "完成").into())
                    .on_press(close)
                    .test_id("turn-context-done"),
            )
            .into_element()
        },
    );
    view().child(entry).child(sheet)
}

fn choices(preview: Signal<Preview>) -> impl IntoElement {
    dynamic(move || {
        let data = preview.get();
        let mut list = view().gap_2();
        for (index, item) in data.items.iter().enumerate() {
            let enabled = data.checked(item);
            let entry = item.clone();
            let mark = if enabled {
                icon(Icon::Check, 18., color::accent_ink())
            } else {
                icon(Icon::Plus, 18., color::muted())
            };
            let (headline, detail) = if item.is_memory() {
                (item.text.as_str(), None)
            } else {
                item.text
                    .split_once('\n')
                    .map_or((item.text.as_str(), None), |(h, d)| (h, Some(d.to_owned())))
            };
            let label = format!(
                "{} · {}",
                if enabled {
                    copy("Remove", "移除")
                } else {
                    copy("Include", "附上")
                },
                item.text
            );
            list =
                list.child(
                    row_button(move || preview.update(|v| v.toggle(&entry)))
                        .test_id(&format!("turn-source-{index}"))
                        .accessibility_label(move || Some(label.clone().into()))
                        .px_0()
                        .py_2()
                        .min_h(px(52.))
                        .gap_3()
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.))
                                .gap_1()
                                .child(
                                    text(item.label.clone())
                                        .typo(Type::Caption)
                                        .text_color(color::muted()),
                                )
                                .child(
                                    text(headline.to_owned())
                                        .typo(Type::Body)
                                        .text_color(color::ink()),
                                )
                                .child(detail.map(|v| {
                                    text(v).typo(Type::Caption).text_color(color::muted())
                                })),
                        )
                        .child(mark),
                );
        }
        if data.search_off() {
            let note = copy(
                "No additional memory lookup on this turn. Earlier messages still apply.",
                "本次不会再检索其他记忆。对话历史仍会保留。",
            );
            list = list.child(text(note).typo(Type::Subhead).text_color(color::muted()));
            if data.items.is_empty() {
                list = list.child(
                    Btn::ghost()
                        .label(|| copy("Allow memory lookup", "允许检索记忆").into())
                        .on_press(move || preview.update(Preview::restore_memories)),
                );
            }
        }
        list
    })
}
