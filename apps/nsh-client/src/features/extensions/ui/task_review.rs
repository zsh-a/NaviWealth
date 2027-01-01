use nsh_core::prelude::*;

use crate::{
    extension_host::{
        bridge::consent::{self, Phase},
        capabilities::{model_tasks, source_tasks},
    },
    i18n::{catalog::copy, s},
    ui::{
        Btn, Type, Typo, color,
        field::note,
        sheet::{consent_sheet, retained, sheet_header},
        surface::hairline,
    },
};

fn field(label: &'static str, value: String) -> impl IntoElement {
    view()
        .gap_1()
        .child(text(label).typo(Type::Caption).text_color(color::muted()))
        .child(text(value).typo(Type::Body).text_color(color::ink()))
}

struct Sheet {
    title: fn() -> &'static str,
    submit: fn() -> &'static str,
    running: fn() -> &'static str,
    submit_id: &'static str,
    cancel_id: &'static str,
    stop_id: &'static str,
}

pub(crate) fn model() -> impl IntoElement {
    host(
        &Sheet {
            title: || copy("Review model request", "审核模型请求"),
            submit: || copy("Send to model", "发送给模型"),
            running: || copy("Waiting for the model…", "正在等待模型…"),
            submit_id: "model-task-send",
            cancel_id: "model-task-cancel",
            stop_id: "model-task-stop",
        },
        |review: model_tasks::Details| {
            let disclosure = copy(
                "The host sends one text request to your configured model only after you choose Send. A checked reply is kept in your local conversation history; the extension receives only the checked values.",
                "只有点击发送后，系统才会向已配置模型发送一次文本请求。通过校验的返回将保存在本地对话历史中，扩展仅接收校验后的值。",
            );
            view()
                .gap_4()
                .child(text(review.task).typo(Type::Title).text_color(color::ink()))
                .child(field(
                    copy("Extension", "扩展"),
                    format!(
                        "{} · {} v{}",
                        review.source.name, review.source.id, review.source.version
                    ),
                ))
                .child(field(copy("Model", "模型"), review.model))
                .child(field(
                    copy("Destination URL", "发送目标地址"),
                    review.destination,
                ))
                .children(review.cleartext.then(|| {
                    text(copy(
                        "HTTP sends the request without transport encryption.",
                        "HTTP 传输未加密。",
                    ))
                    .typo(Type::Body)
                    .text_color(color::danger())
                }))
                .child(hairline(0.0))
                .child(field(
                    copy("Instructions sent to the model", "发送给模型的指令"),
                    review.instructions,
                ))
                .child(field(
                    copy("Input sent to the model (JSON)", "发送给模型的输入（JSON）"),
                    review.input,
                ))
                .child(field(
                    copy("Required response schema", "要求的返回格式"),
                    review.schema,
                ))
                .child(field(
                    copy("Maximum output tokens", "最大输出 token 数"),
                    review.max_output_tokens.to_string(),
                ))
                .child(
                    text(disclosure)
                        .typo(Type::Subhead)
                        .text_color(color::muted()),
                )
                .into_element()
        },
    )
}

pub(crate) fn source() -> impl IntoElement {
    host(
        &Sheet {
            title: || copy("Review source request", "审核公共搜索请求"),
            submit: || copy("Search", "搜索"),
            running: || copy("Searching…", "正在搜索…"),
            submit_id: "source-task-search",
            cancel_id: "source-task-cancel",
            stop_id: "source-task-stop",
        },
        |review: source_tasks::Details| {
            let disclosure = copy(
                "Only this query will be sent in one public search request after you choose Search. The extension receives checked public search results, never your search key.",
                "只有点击搜索后，系统才会发送此次查询并执行一次公共搜索。扩展仅接收经过校验的搜索结果，不会获得你的搜索密钥。",
            );
            view()
                .gap_4()
                .child(text(review.task).typo(Type::Title).text_color(color::ink()))
                .child(field(
                    copy("Extension", "扩展"),
                    format!(
                        "{} · {} v{}",
                        review.source.name, review.source.id, review.source.version
                    ),
                ))
                .child(field(copy("Search provider", "搜索服务"), review.provider))
                .child(field(
                    copy("Destination URL", "发送目标地址"),
                    review.endpoint,
                ))
                .child(field(
                    copy("Query sent to search", "发送给搜索服务的查询"),
                    review.query,
                ))
                .child(text(disclosure).typo(Type::Body).text_color(color::muted()))
                .into_element()
        },
    )
}

fn host<T: Clone + 'static>(sheet: &'static Sheet, body: fn(T) -> AnyElement) -> impl IntoElement {
    consent::watch::<T>();
    retained(
        || consent::review::<T>().map(|review| review.ticket),
        move |ticket| {
            let current = move || consent::review::<T>().filter(|review| review.ticket == ticket);
            let Some(review) = current() else {
                return view().into_element();
            };
            let close = move || consent::cancel::<T>(ticket);
            let phase = move || current().map(|review| review.phase);
            let error = signal(None::<String>);
            let body = body(review.details);
            let actions = view()
                .gap_2()
                .child(note(move || error.get().map(Into::into), || true))
                .child(dynamic(move || match phase() {
                    Some(Phase::Review) => view()
                        .gap_2()
                        .child(
                            Btn::primary()
                                .label(move || (sheet.submit)().into())
                                .on_press(move || {
                                    if let Err(problem) = consent::send::<T>(ticket) {
                                        error.set(Some(problem));
                                    }
                                })
                                .test_id(sheet.submit_id),
                        )
                        .child(
                            Btn::secondary()
                                .label(|| s().cancel.into())
                                .on_press(close)
                                .test_id(sheet.cancel_id),
                        )
                        .into_element(),
                    Some(Phase::Running) => view()
                        .gap_2()
                        .child(
                            text((sheet.running)())
                                .typo(Type::Subhead)
                                .text_color(color::muted()),
                        )
                        .child(
                            Btn::secondary()
                                .label(|| copy("Stop", "停止").into())
                                .on_press(close)
                                .test_id(sheet.stop_id),
                        )
                        .into_element(),
                    Some(Phase::Stopping) => text(copy("Stopping…", "正在停止…"))
                        .typo(Type::Subhead)
                        .text_color(color::muted())
                        .into_element(),
                    None => view().into_element(),
                }));
            consent_sheet(
                move || current().is_some(),
                close,
                sheet_header(
                    move || (sheet.title)().into(),
                    None,
                    || s().close.into(),
                    close,
                ),
                body,
                actions,
            )
            .into_element()
        },
    )
}
