//! Per-thread controls appear only when opening memories from a conversation.
use super::*;

pub(in crate::features::assistant::ui) fn controls() -> impl IntoElement {
    let ws = assistant::reads().workspace;
    let memory_state = move || {
        if ws.get().pause_memory {
            copy(
                "Memory search in this thread: paused",
                "本主题记忆检索：已暂停",
            )
        } else {
            copy("Memory search in this thread: on", "本主题记忆检索：已开启")
        }
    };
    let memory_action = move || {
        if ws.get().pause_memory {
            copy("Resume", "恢复")
        } else {
            copy("Pause", "暂停")
        }
    };
    let memory_control = row_button(|| show(work::configure(|w| w.pause_memory = !w.pause_memory)))
        .px_0()
        .min_h(px(48.))
        .gap_3()
        .disabled(assistant::busy)
        .accessibility_label(move || {
            Some(format!("{}, {}", memory_state(), memory_action()).into())
        })
        .test_id("assistant-memory-toggle")
        .child(
            text(memory_state)
                .typo(Type::Body)
                .text_color(color::ink())
                .flex_1()
                .min_w(px(0.)),
        )
        .child(
            text(memory_action)
                .typo(Type::Callout)
                .text_color(color::accent_ink()),
        );
    view().gap_3().child(memory_control).child(note(
        copy(
            "Pausing also stops new memory suggestions. Earlier messages still apply.",
            "暂停后也不会建议保存新记忆。历史消息仍会用于对话。",
        )
        .into(),
    ))
}
