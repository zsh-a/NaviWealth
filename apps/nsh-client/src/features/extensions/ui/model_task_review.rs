//! Native consent for a single extension model request. Everything about the
//! planned send is disclosed before the owner is offered the Send action.
use nsh_core::prelude::*;

use crate::{
    extension_host::capabilities::{
        model_tasks,
        model_tasks::{Phase, Review},
    },
    i18n::{catalog::copy, s},
    ui::{
        Btn, Type, Typo, color,
        field::note,
        sheet::{consent_sheet, retained, sheet_header},
        surface::hairline,
    },
};

pub(crate) fn host() -> impl IntoElement {
    model_tasks::watch();
    retained(
        || model_tasks::review().map(|review| review.ticket),
        |ticket| {
            model_tasks::review()
                .filter(|data| data.ticket == ticket)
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
    let review = review.details;
    let phase = move || {
        model_tasks::review()
            .filter(|data| data.ticket == ticket)
            .map(|data| data.phase)
    };
    let close = move || model_tasks::cancel(ticket);
    let error = signal(None::<String>);
    let body=view().gap_4()
        .child(text(review.task).typo(Type::Title).text_color(color::ink()))
        .child(field(copy("Extension","扩展"),format!("{} · {} v{}",review.source.name,review.source.id,review.source.version)))
        .child(field(copy("Model","模型"),review.model))
        .child(field(copy("Destination URL","发送目标地址"),review.destination))
        .children(review.cleartext.then(||text(copy("HTTP sends the request without transport encryption.","HTTP 传输未加密。")).typo(Type::Body).text_color(color::danger())))
        .child(hairline(0.0))
        .child(field(copy("Instructions sent to the model","发送给模型的指令"),review.instructions))
        .child(field(copy("Input sent to the model (JSON)","发送给模型的输入（JSON）"),review.input))
        .child(field(copy("Required response schema","要求的返回格式"),review.schema))
        .child(field(copy("Maximum output tokens","最大输出 token 数"),review.max_output_tokens.to_string()))
        .child(text(copy(
            "The host sends one text request to your configured model only after you choose Send. A checked reply is kept in your local conversation history; the extension receives only the checked values.",
            "只有点击发送后，系统才会向已配置模型发送一次文本请求。通过校验的返回将保存在本地对话历史中，扩展仅接收校验后的值。",
        )).typo(Type::Subhead).text_color(color::muted()));
    let actions = view()
        .gap_2()
        .child(note(move || error.get().map(Into::into), || true))
        .child(dynamic(move || match phase() {
            Some(Phase::Review) => view()
                .gap_2()
                .child(
                    Btn::primary()
                        .label(|| copy("Send to model", "发送给模型").into())
                        .on_press(move || {
                            if let Err(problem) = model_tasks::send(ticket) {
                                error.set(Some(problem));
                            }
                        })
                        .test_id("model-task-send"),
                )
                .child(
                    Btn::secondary()
                        .label(|| s().cancel.into())
                        .on_press(close)
                        .test_id("model-task-cancel"),
                )
                .into_element(),
            Some(Phase::Running) => view()
                .gap_2()
                .child(
                    text(copy("Waiting for the model…", "正在等待模型…"))
                        .typo(Type::Subhead)
                        .text_color(color::muted()),
                )
                .child(
                    Btn::secondary()
                        .label(|| copy("Stop", "停止").into())
                        .on_press(close)
                        .test_id("model-task-stop"),
                )
                .into_element(),
            Some(Phase::Stopping) => text(copy("Stopping…", "正在停止…"))
                .typo(Type::Subhead)
                .text_color(color::muted())
                .into_element(),
            None => view().into_element(),
        }));
    consent_sheet(
        move || model_tasks::review().is_some_and(|data| data.ticket == ticket),
        close,
        sheet_header(
            || copy("Review model request", "审核模型请求").into(),
            None,
            || s().close.into(),
            close,
        ),
        body,
        actions,
    )
    .into_element()
}
