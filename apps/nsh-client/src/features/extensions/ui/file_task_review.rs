//! Native disclosure for explicitly selected text files.
use nsh_core::prelude::*;

use crate::{
    extension_host::capabilities::{
        file_tasks,
        file_tasks::{Phase, Review},
    },
    i18n::{catalog::copy, s},
    ui::{
        Btn, Type, Typo, color,
        field::note,
        sheet::{consent_sheet, retained, sheet_header},
    },
};

pub(crate) fn host() -> impl IntoElement {
    file_tasks::watch();
    retained(
        || file_tasks::review().map(|review| review.ticket),
        |ticket| {
            file_tasks::review()
                .filter(|review| review.ticket == ticket)
                .map_or_else(|| view().into_element(), sheet)
        },
    )
}

fn field(label: &'static str, value: String) -> impl IntoElement {
    view()
        .gap_1()
        .child(text(label).typo(Type::Caption).text_color(color::muted()))
        .child(text(value).typo(Type::Body).text_color(color::ink()))
}

fn sheet(review: Review) -> AnyElement {
    let ticket = review.ticket;
    let phase = move || {
        file_tasks::review()
            .filter(|review| review.ticket == ticket)
            .map(|review| review.phase)
    };
    let close = move || file_tasks::cancel(ticket);
    let error = signal(None::<String>);
    let body=view().gap_4()
        .child(text(review.task.label).typo(Type::Title).text_color(color::ink()))
        .child(field(copy("Extension","扩展"),format!("{} · {} v{}",review.source.name,review.source.id,review.source.version)))
        .child(field(copy("Allowed file types","允许的文件类型"),review.task.extensions.iter().map(|suffix|format!(".{suffix}")).collect::<Vec<_>>().join(", ")))
        .child(field(copy("Maximum file size","最大文件大小"),format!("{} {}",review.task.max_bytes,copy("bytes","字节"))))
        .child(text(copy(
            "Choose one UTF-8 text file. The extension receives only its file name and text. No storage path or file-system access is given.",
            "请选择一个 UTF-8 文本文件。扩展仅接收文件名和文本内容，不获得存储路径或文件系统访问权限。",
        )).typo(Type::Body).text_color(color::muted()));
    let actions = view()
        .gap_2()
        .child(note(move || error.get().map(Into::into), || true))
        .child(dynamic(move || match phase() {
            Some(Phase::Review) => view()
                .gap_2()
                .child(
                    Btn::primary()
                        .label(|| copy("Choose file", "选择文件").into())
                        .on_press(move || {
                            if let Err(problem) = file_tasks::choose(ticket) {
                                error.set(Some(problem));
                            }
                        })
                        .test_id("file-task-choose"),
                )
                .child(
                    Btn::secondary()
                        .label(|| s().cancel.into())
                        .on_press(close)
                        .test_id("file-task-cancel"),
                )
                .into_element(),
            Some(Phase::Picking | Phase::Returning) => text(copy(
                "Waiting for your selected file…",
                "正在等待你选择的文件…",
            ))
            .typo(Type::Subhead)
            .text_color(color::muted())
            .into_element(),
            None => view().into_element(),
        }));
    consent_sheet(
        move || file_tasks::review().is_some_and(|review| review.ticket == ticket),
        close,
        sheet_header(
            || copy("Review file request", "审核文件请求").into(),
            None,
            || s().close.into(),
            close,
        ),
        body,
        actions,
    )
    .into_element()
}
