//! The same editable fields serve a new command, an existing revision and a message.
use super::*;

pub(super) fn from_fields(title: Signal<String>, prompt: Signal<String>) -> Skill {
    Skill {
        title: title.get_untracked().trim().into(),
        prompt: prompt.get_untracked().trim().into(),
    }
}

pub(super) fn editor(
    source: Editing,
    editing: Signal<Option<Editing>>,
    opened: Signal<Option<Skill>>,
) -> impl IntoElement {
    let title = signal(source.draft.title);
    let prompt = signal(source.draft.prompt);
    let save = move || {
        let next = from_fields(title, prompt);
        match skills::save(
            &next,
            source.original.as_ref().map(|(v, r)| (v, r.clone())),
            None,
            false,
        ) {
            Err(reason) => show_toast(reason, None),
            Ok(()) => {
                dismiss_keyboard();
                opened.set(Some(next));
                editing.set(None);
            }
        }
    };
    view()
        .test_id("skill-editor")
        .gap_3()
        .child(fields(title, prompt))
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(Btn::ghost().label(|| s().cancel.into()).on_press(move || {
                    dismiss_keyboard();
                    editing.set(None);
                }))
                .child(
                    Btn::primary()
                        .label(|| copy("Save command", "保存指令").into())
                        .disabled(move || {
                            assistant::busy()
                                || title.with(|s| s.trim().is_empty())
                                || prompt.with(|s| s.trim().is_empty())
                        })
                        .on_press(save)
                        .test_id("skill-save")
                        .flex_1(),
                ),
        )
}

pub(in crate::features::assistant::ui) fn command_sheet(
    text: String,
    open: impl Fn() -> bool + 'static,
    close: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    use crate::ui::sheet::{SheetMode, sheet_header, task_sheet};
    let name = signal(String::new());
    let prompt = signal(text);
    let pin = signal(false);
    let error = signal(None::<String>);
    let replacing = work::workspace().today_skill.is_some();
    task_sheet(
        open,
        close,
        || SheetMode::Editor,
        sheet_header(
            || copy("Save as command", "保存为常用指令").into(),
            None,
            || s().close.into(),
            close,
        ),
        view()
            .gap_3()
            .child(fields(name, prompt))
            .child(crate::ui::toggle::bound_switch(
                move || pin.get(),
                move |v| pin.set(v),
                move || {
                    if replacing {
                        copy("Replace the command on Today", "替换今天已固定的指令")
                    } else {
                        copy("Pin to Today", "固定到今天")
                    }
                    .into()
                },
            ))
            .child(dynamic(move || error.get().map(note))),
        Btn::primary()
            .label(|| copy("Save command", "保存指令").into())
            .disabled(move || {
                assistant::busy()
                    || name.with(|s| s.trim().is_empty())
                    || prompt.with(|s| s.trim().is_empty())
            })
            .on_press(move || {
                match skills::save(&from_fields(name, prompt), None, None, pin.get_untracked()) {
                    Ok(()) => {
                        dismiss_keyboard();
                        close();
                        show_toast(copy("Command saved", "已保存常用指令"), None);
                    }
                    Err(reason) => error.set(Some(reason)),
                }
            })
            .test_id("save-message-command"),
    )
}

pub(super) fn fields(title: Signal<String>, prompt: Signal<String>) -> impl IntoElement {
    let name = || copy("Command name", "指令名称");
    let instructions = || copy("Instructions", "指令");
    view()
        .gap_3()
        .child(field(
            name,
            text_input(title).label(name).test_id("skill-name"),
        ))
        .child(field(
            instructions,
            crate::ui::field::text_area(prompt)
                .label(instructions)
                .test_id("skill-prompt")
                .min_h(px(96.)),
        ))
}
