//! Native consent for one fixed-provider public search. The query is shown
//! exactly as it will be sent; no account credential is disclosed.
use nsh_core::prelude::*;

use crate::{
    extension_host::capabilities::{
        source_tasks,
        source_tasks::{Phase, Review},
    },
    i18n::{catalog::copy, s},
    ui::{
        Btn, Type, Typo, color,
        field::note,
        sheet::{consent_sheet, retained, sheet_header},
    },
};

pub(crate) fn host() -> impl IntoElement {
    source_tasks::watch();
    retained(
        || source_tasks::review().map(|review| review.ticket),
        |ticket| {
            source_tasks::review()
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
    let review = review.details;
    let phase = move || {
        source_tasks::review()
            .filter(|r| r.ticket == ticket)
            .map(|r| r.phase)
    };
    let close = move || source_tasks::cancel(ticket);
    let error = signal(None::<String>);
    let body=view().gap_4()
        .child(text(review.task).typo(Type::Title).text_color(color::ink()))
        .child(field(copy("Extension","扩展"),format!("{} · {} v{}",review.source.name,review.source.id,review.source.version)))
        .child(field(copy("Search provider","搜索服务"),"Brave Search".into()))
        .child(field(copy("Destination URL","发送目标地址"),crate::features::assistant::PUBLIC_SEARCH_DESTINATION.into()))
        .child(field(copy("Query sent to search","发送给搜索服务的查询"),review.query))
        .child(text(copy(
            "Only this query will be sent in one public search request after you choose Search. The extension receives checked public search results, never your search key.",
            "只有点击搜索后，系统才会发送此次查询并执行一次公共搜索。扩展仅接收经过校验的搜索结果，不会获得你的搜索密钥。",
        )).typo(Type::Body).text_color(color::muted()));
    let actions = view()
        .gap_2()
        .child(note(move || error.get().map(Into::into), || true))
        .child(dynamic(move || match phase() {
            Some(Phase::Review) => view()
                .gap_2()
                .child(
                    Btn::primary()
                        .label(|| copy("Search", "搜索").into())
                        .on_press(move || {
                            if let Err(problem) = source_tasks::search(ticket) {
                                error.set(Some(problem));
                            }
                        })
                        .test_id("source-task-search"),
                )
                .child(
                    Btn::secondary()
                        .label(|| s().cancel.into())
                        .on_press(close)
                        .test_id("source-task-cancel"),
                )
                .into_element(),
            Some(Phase::Running) => view()
                .gap_2()
                .child(
                    text(copy("Searching…", "正在搜索…"))
                        .typo(Type::Subhead)
                        .text_color(color::muted()),
                )
                .child(
                    Btn::secondary()
                        .label(|| copy("Stop", "停止").into())
                        .on_press(close)
                        .test_id("source-task-stop"),
                )
                .into_element(),
            Some(Phase::Stopping) => text(copy("Stopping…", "正在停止…"))
                .typo(Type::Subhead)
                .text_color(color::muted())
                .into_element(),
            None => view().into_element(),
        }));
    consent_sheet(
        move || source_tasks::review().is_some_and(|r| r.ticket == ticket),
        close,
        sheet_header(
            || copy("Review source request", "审核公共搜索请求").into(),
            None,
            || s().close.into(),
            close,
        ),
        body,
        actions,
    )
    .into_element()
}
