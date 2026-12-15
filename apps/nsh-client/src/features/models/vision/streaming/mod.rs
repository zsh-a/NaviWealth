//! Deliver actual model output to the NSH owner. Only a provider terminal
//! event can return a complete reply. No partial result is displayed.
use super::*;
use futures::{StreamExt, channel::mpsc};
use std::sync::atomic::{AtomicBool, Ordering};

mod host;
static HOST_NETWORK: AtomicBool = AtomicBool::new(false);

/// Headless development seam. Requests still pass through the actual pi-rust
/// provider, with a loopback relay forwarding HTTP to the configured NSH host.
pub fn use_host_model_transport() {
    HOST_NETWORK.store(true, Ordering::Relaxed);
}

fn network() -> Result<&'static tokio::runtime::Runtime, VisionFailure> {
    static NETWORK: OnceLock<Result<tokio::runtime::Runtime, VisionFailure>> = OnceLock::new();
    NETWORK
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
                .map_err(|_| VisionFailure::Offline)
        })
        .as_ref()
        .map_err(Clone::clone)
}

pub(super) struct HostRequest {
    request: nsh_core::platform::HttpRequest,
    reply: futures::channel::oneshot::Sender<Result<nsh_core::prelude::HttpResponse, ()>>,
}

pub(super) async fn run<T, F>(
    account: ModelAccount,
    timeout: Duration,
    call: impl FnOnce(navi_assistant::Config, navi_assistant::CancellationToken) -> F + Send + 'static,
) -> Result<T, VisionFailure>
where
    T: Send + 'static,
    F: Future<Output = Result<T, LlmError>> + Send,
{
    let mut config = configuration(&account, timeout);
    let use_host = HOST_NETWORK.load(Ordering::Relaxed);
    let (send, mut receive) = mpsc::unbounded();
    let worker = network()?.spawn(async move {
        let _relay = if use_host {
            Some(host::relay(&mut config, send.clone()).await?)
        } else {
            None
        };
        let cancel = navi_assistant::CancellationToken::new();
        let _cancel = cancel.clone().drop_guard();
        let result = call(config, cancel).await.map_err(llm_failure);
        drop(send);
        result
    });
    let _cancel = CancelOnDrop(worker.abort_handle());
    while let Some(HostRequest { request, reply }) = receive.next().await {
        let response = match futures::future::select(
            Box::pin(nsh_core::prelude::fetch(request)),
            Box::pin(nsh_core::prelude::timer(timeout)),
        )
        .await
        {
            futures::future::Either::Left((response, _)) => response.map_err(|_| ()),
            futures::future::Either::Right(_) => return Err(VisionFailure::Timeout),
        };
        let _ = reply.send(response);
    }
    worker
        .await
        .map_err(|_| VisionFailure::Response(ResponseFailure::Worker))?
}

pub(super) struct CancelOnDrop(tokio::task::AbortHandle);
impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}
