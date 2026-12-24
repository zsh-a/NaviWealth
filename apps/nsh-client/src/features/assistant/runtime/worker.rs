//! The provider worker owns the network loop; owner-thread events cross this channel.
use super::*;

pub(super) struct Request {
    pub config: navi_assistant::Config,
    pub history: Vec<Value>,
    pub prompt: String,
    pub images: Vec<navi_assistant::ImageInput>,
    pub tools: Vec<navi_assistant::ToolSpec>,
}

pub(super) fn spawn(
    runtime: &tokio::runtime::Runtime,
    request: Request,
    cancel: CancellationToken,
) -> mpsc::UnboundedReceiver<WorkerEvent> {
    let Request {
        config,
        history,
        prompt,
        images,
        tools,
    } = request;
    let (tx, rx) = mpsc::unbounded();
    let callback = tx.clone();
    // rpi's MessageUpdate carries the complete partial message. Queue only the
    // latest snapshot between lifecycle events, even if the UI thread is busy.
    let queued = Mutex::new(None::<QueuedPreview>);
    let started = std::time::Instant::now();
    let first_text = Arc::new(std::sync::OnceLock::new());
    let received = first_text.clone();
    let events = Arc::new(move |event| {
        let mut queued = queued.lock().expect("preview queue");
        match event {
            Event::Agent(native) if matches!(*native, AgentEvent::MessageUpdate { .. }) => {
                if received.get().is_none()
                    && let AgentEvent::MessageUpdate {
                        assistant_message_event: AssistantMessageEvent::TextDelta { delta, .. },
                        ..
                    } = &*native
                    && !delta.is_empty()
                {
                    let _ = received.set(started.elapsed().as_millis() as u64);
                }

                if let Some(slot) = queued.as_ref()
                    && let Some(pending) = slot.lock().expect("preview slot").as_mut()
                {
                    *pending = native;
                    return;
                }
                let slot = Arc::new(Mutex::new(Some(native)));
                *queued = Some(slot.clone());
                let _ = callback.unbounded_send(WorkerEvent::Preview(slot));
            }
            event => {
                *queued = None;
                let _ = callback.unbounded_send(WorkerEvent::Model(event));
            }
        }
    });
    let callback = tx.clone();
    let search = search_config();
    let handler: navi_assistant::ToolHandler = Arc::new(move |name, args| {
        let callback = callback.clone();
        let search = search.clone();
        Box::pin(async move {
            let value = match assistant_tools::handler(&name) {
                Handler::WebSearch => {
                    assistant_web::search(assistant_tools::string(&args, "query", 500)?, &search)
                        .await
                }
                Handler::WebFetch => {
                    assistant_web::fetch(assistant_tools::string(&args, "url", 4096)?).await
                }
                _ => {
                    let (reply, result) = oneshot::channel();
                    callback
                        .unbounded_send(WorkerEvent::Tool { name, args, reply })
                        .map_err(|_| "assistant_cancelled")?;
                    result.await.map_err(|_| "assistant_cancelled".to_owned())?
                }
            }?;
            navi_assistant::ToolOutput::encode(value)
        })
    });
    let handler = orchestration::bind(&tools, handler);
    let control = tx.clone();
    let steering: navi_assistant::Steering = Arc::new(move || {
        let (reply, answer) = oneshot::channel();
        let _ = control.unbounded_send(WorkerEvent::Steering(reply));
        Box::pin(async move { answer.await.ok().flatten() })
    });
    runtime.spawn(async move {
        let result = navi_assistant::run_interactive(
            config,
            history,
            prompt,
            images,
            tools,
            handler,
            events,
            cancel,
            Some(steering),
        )
        .await;
        let metrics = result.as_ref().ok().map(|run| store::RunMetrics {
            requests: run.requests,
            tokens: u64::try_from(run.usage.total_tokens)
                .ok()
                .filter(|n| *n > 0),
            elapsed_ms: started.elapsed().as_millis() as u64,
            first_text_ms: first_text.get().copied(),
        });
        let _ = tx.unbounded_send(WorkerEvent::Finished(result, metrics));
    });
    rx
}
