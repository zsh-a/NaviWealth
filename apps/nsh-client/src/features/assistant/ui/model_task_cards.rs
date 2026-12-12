//! A checked extension AI task remains readable without the extension or
//! another model invocation. Show typed data as plain text, not executable UI.
use nsh_core::prelude::*;
use serde_json::{Map, Value};

use crate::{
    features::extensions::extension_model::ModelTaskReceipt,
    i18n::catalog::copy,
    ui::{
        Btn, Icon, Size, Type, Typo, color, icon,
        surface::{card, hairline},
    },
};

fn fields(spec: &[navi_extensions::ModelField], values: &Map<String, Value>) -> AnyElement {
    view()
        .gap_3()
        .children(spec.iter().enumerate().map(|(i, field)| {
            let value = match values.get(&field.name) {
                Some(Value::String(text)) => text.clone(),
                Some(Value::Null) | None => copy("Not provided", "未提供").into(),
                Some(value) => value.to_string(),
            };
            view()
                .gap_1()
                .children((i > 0).then(|| hairline(0.0)))
                .child(
                    text(field.name.clone())
                        .typo(Type::Caption)
                        .text_color(color::muted()),
                )
                .child(text(value).typo(Type::Body).text_color(color::ink()))
        }))
        .into_element()
}

pub(super) fn receipt(receipt: ModelTaskReceipt) -> AnyElement {
    if !receipt.check() {
        return view().into_element();
    }
    let opened = signal(false);
    let provenance = format!(
        "{} · v{} · {}",
        receipt.source.name, receipt.source.version, receipt.model
    );
    let result = fields(&receipt.task.output, &receipt.value);
    view()
        .gap_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(icon(Icon::Conversation, 20.0, color::accent_ink()))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_1()
                        .child(
                            text(receipt.task.label.clone())
                                .typo(Type::Headline)
                                .text_color(color::ink()),
                        )
                        .child(
                            text(provenance)
                                .typo(Type::Caption)
                                .text_color(color::muted()),
                        ),
                ),
        )
        .child(result)
        .child(
            Btn::tonal()
                .size(Size::Small)
                .label(move || {
                    if opened.get() {
                        copy("Hide task input", "收起任务输入")
                    } else {
                        copy("Show task input", "查看任务输入")
                    }
                    .into()
                })
                .on_press(move || opened.update(|value| *value = !*value)),
        )
        .child(when(
            move || opened.get(),
            move || {
                card()
                    .p_3()
                    .gap_3()
                    .child(
                        text(copy("Task instructions", "任务提示词"))
                            .typo(Type::Caption)
                            .text_color(color::muted()),
                    )
                    .child(
                        text(receipt.task.instructions.clone())
                            .typo(Type::Body)
                            .text_color(color::ink()),
                    )
                    .child(hairline(0.0))
                    .child(fields(&receipt.task.input, &receipt.input))
            },
        ))
        .child(
            text(copy(
                "AI-generated result · recorded in this task",
                "AI 生成结果 · 已记录于此任务",
            ))
            .typo(Type::Caption)
            .text_color(color::muted()),
        )
        .into_element()
}
