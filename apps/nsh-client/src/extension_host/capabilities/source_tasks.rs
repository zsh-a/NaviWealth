//! Explicit owner-approved public search, with no generic networking or
//! credential access in the extension sandbox.

use navi_extensions::{SourceInput, SourceResult, SourceTask};
use nsh_core::prelude::*;

use crate::{
    extension_host::bridge::consent,
    features::{assistant, extensions::extension_proposal::ExtensionReceipt},
    i18n::catalog::copy,
};
pub(in crate::extension_host) use consent::Failure;
pub(crate) use consent::Phase;

#[derive(Clone)]
pub(crate) struct Details {
    pub source: ExtensionReceipt,
    pub task: String,
    pub query: String,
    pub provider: String,
    pub endpoint: String,
}
pub(crate) type Review = consent::Review<Details>;

pub(crate) fn busy() -> bool {
    consent::busy::<Details>()
}
pub(crate) fn review() -> Option<Review> {
    consent::review::<Details>()
}
pub(crate) fn watch() {
    consent::watch::<Details>();
}
pub(crate) fn cancel(ticket: u64) {
    consent::cancel::<Details>(ticket);
}
pub(crate) fn discard() {
    consent::discard::<Details>();
}
pub(crate) fn search(ticket: u64) -> Result<(), String> {
    consent::send::<Details>(ticket)
}

pub(in crate::extension_host) async fn request(
    source: ExtensionReceipt,
    task: &SourceTask,
    input: SourceInput,
    guard: impl Fn() -> bool + 'static,
) -> Result<SourceResult, Failure> {
    if crate::extension_host::external_busy() || assistant::busy() {
        return Err(Failure::Failed(
            copy(
                "An extension task is already running.",
                "已有扩展任务正在运行。",
            )
            .into(),
        ));
    }
    let config = assistant::search_config();
    if !config.configured() {
        return Err(Failure::Failed(
            copy("Configure public search first.", "请先配置公共搜索。").into(),
        ));
    }
    task.check_input(&input)
        .map_err(|_| Failure::Failed(consent::stale()))?;
    let details = Details {
        source: source.clone(),
        task: task.label.clone(),
        query: input.query.clone(),
        provider: config.provider.name().into(),
        endpoint: config.endpoint().into(),
    };
    let original = config.clone();
    let expected = original.clone();
    let query = input.query.clone();
    let result = consent::run(
        details,
        move || {
            lifecycle() == nsh_core::platform::Lifecycle::Active
                && !assistant::busy()
                && assistant::search_config() == expected
                && guard()
        },
        || async move {
            crate::extension_host::audit(&source.id, "source-task-requested");
            let value = assistant::run_public_search(input, config)
                .await
                .map_err(|_| {
                    Failure::Failed(
                        copy(
                            "Public search could not complete this request.",
                            "公共搜索未能完成此次请求。",
                        )
                        .into(),
                    )
                })?;
            if value.query != query || task.check_result(&value).is_err() {
                return Err(Failure::Failed(
                    copy(
                        "Public search returned an invalid result.",
                        "公共搜索返回了无效结果。",
                    )
                    .into(),
                ));
            }
            Ok(value)
        },
    )
    .await;
    if result.is_ok() && assistant::search_config() != original {
        return Err(Failure::Discarded);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_extensions::SourceKind;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::{Headless, StubNetwork, StubResponse, StubRoute};
    use std::{sync::Arc, time::Duration};

    #[component]
    fn KeyProbe() -> impl IntoElement {
        crate::infrastructure::database::open().unwrap();
        assistant::load().unwrap();
        assistant::set_search_config(assistant::search::Config {
            key: "first-key".into(),
            ..Default::default()
        })
        .unwrap();
        assistant::use_host_public_search_transport();
        watch();
        let status = signal("Waiting");
        spawn(async move {
            let task = SourceTask {
                id: "search".into(),
                label: "Search".into(),
                source: SourceKind::PublicSearch,
            };
            let result = request(
                ExtensionReceipt {
                    id: "key-probe".into(),
                    name: "Key probe".into(),
                    version: "1.0.0".into(),
                },
                &task,
                SourceInput {
                    query: "key guard".into(),
                },
                || true,
            )
            .await;
            assert!(matches!(result, Err(Failure::Discarded)));
            status.set("Stale key rejected");
        });
        view()
            .child(
                crate::ui::Btn::primary()
                    .label(|| "Approve search".into())
                    .disabled(|| review().is_none())
                    .on_press(|| {
                        search(review().unwrap().ticket).unwrap();
                    }),
            )
            .child(
                crate::ui::Btn::secondary()
                    .label(|| "Replace key".into())
                    .on_press(|| {
                        assistant::set_search_config(assistant::search::Config {
                            key: "replacement-key".into(),
                            ..Default::default()
                        })
                        .unwrap();
                    }),
            )
            .child(text(move || status.get()))
    }

    #[test]
    fn replacing_search_key_cancels_the_running_consent_and_late_reply() {
        let (send, held) = std::sync::mpsc::channel();
        let network = Arc::new(StubNetwork::new([(
            "GET https://api.search.brave.com/res/v1/web/search?q=key+guard&count=5".to_owned(),
            StubRoute::Handler(Arc::new(move |_, reply| send.send(reply).unwrap())),
        )]));
        let mut config = EngineConfig::new(Root::of::<KeyProbe>());
        config.network = Some(network.clone());
        let mut app = Headless::start(config).unwrap();
        app.wait_until("source consent ready", Duration::from_secs(5), |screen| {
            screen.enabled("Approve search").unwrap_or(false)
        })
        .unwrap();
        app.press("Approve search").unwrap();
        let late = held.recv_timeout(Duration::from_secs(5)).unwrap();
        app.press("Replace key").unwrap();
        app.wait_for("Stale key rejected").unwrap();
        let mut response = StubResponse::default();
        response.status = 200;
        response.body = br#"{"web":{"results":[]}}"#.to_vec();
        late.send(response);
        app.wait(Duration::from_millis(100)).unwrap();
        assert_eq!(network.requests().len(), 1);
    }
}
