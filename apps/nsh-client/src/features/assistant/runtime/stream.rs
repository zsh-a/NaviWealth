//! Streaming display state is local to a single attempt, never a future retry.
use super::*;

pub(super) struct Progress {
    pub new_reply: bool,
    pub settled_steps: usize,
    pub settled_rounds: usize,
}
impl Progress {
    pub fn preview(&mut self, session_id: &str, activity_message: &str, slot: QueuedPreview) {
        let native = slot
            .lock()
            .expect("preview slot")
            .take()
            .expect("queued snapshot");
        let AgentEvent::MessageUpdate {
            message,
            assistant_message_event,
            ..
        } = *native
        else {
            unreachable!()
        };
        state().update(|state| {
            let Some(session) = state.sessions.iter_mut().find(|s| s.id == session_id) else {
                return;
            };
            // A partial sentence can become numeric with the next token.
            // Publish commentary on a structured report only once complete.
            let text = if state
                .active
                .as_ref()
                .is_some_and(|a| a.fact_source.is_some())
            {
                String::new()
            } else {
                Content::text_only(&message.content, "\n")
            };
            if let Some(attempt) = session
                .messages
                .iter_mut()
                .rev()
                .find(|m| m.id == activity_message)
            {
                store::append_live_preview(
                    &mut attempt.run_steps,
                    self.settled_steps,
                    self.settled_rounds + 1,
                    &message.content,
                    text.trim().chars().count(),
                );
            }
            state.activity = match assistant_message_event {
                AssistantMessageEvent::TextDelta { .. } => {
                    copy("Receiving reply…", "正在接收回复…")
                }
                AssistantMessageEvent::ThinkingStart { .. }
                | AssistantMessageEvent::ThinkingDelta { .. } => {
                    copy("Model is thinking…", "模型正在思考…")
                }
                _ => copy("Waiting for the model…", "等待模型响应…"),
            };
            if text.is_empty() {
                return;
            }
            if !self.new_reply
                && let Some(last) = session
                    .messages
                    .last_mut()
                    .filter(|m| m.role == Role::Assistant && m.capture_id.is_none())
            {
                last.text = text;
            } else {
                session.messages.push(Message {
                    id: id(),
                    role: Role::Assistant,
                    text,
                    created_at_ms: clock::now_ms(),
                    ..Default::default()
                });
            }
            self.new_reply = false;
        });
    }
    pub fn agent(
        &mut self,
        session_id: &str,
        activity_message: &str,
        diagnostics: &Operation,
        native: AgentEvent,
    ) {
        match native {
            AgentEvent::ToolExecutionStart {
                tool_call_id,
                tool_name,
                args,
                ..
            } => {
                diagnostics.stage("started", "assistant.tool");
                self.new_reply = true;
                let (tool_name, _) = assistant_tools::target(&tool_name, &args);
                let label = assistant_tools::label(tool_name);
                state().update(|s| {
                    if let Some(session) = s.sessions.iter_mut().find(|v| v.id == session_id)
                        && let Some(attempt) = session
                            .messages
                            .iter_mut()
                            .rev()
                            .find(|m| m.id == activity_message)
                    {
                        store::mark_tool_running(&mut attempt.run_steps, &tool_call_id, tool_name);
                    }
                    s.activity = label;
                });
            }
            AgentEvent::ToolExecutionEnd {
                tool_call_id,
                is_error,
                ..
            } => {
                diagnostics.stage(
                    if is_error { "failed" } else { "success" },
                    "assistant.tool",
                );
                state().update(|s| {
                    if let Some(session) = s.sessions.iter_mut().find(|v| v.id == session_id)
                        && let Some(attempt) = session
                            .messages
                            .iter_mut()
                            .rev()
                            .find(|m| m.id == activity_message)
                    {
                        store::mark_tool_finished(&mut attempt.run_steps, &tool_call_id, is_error);
                    }
                    s.activity = copy("Waiting for the model…", "等待模型响应…");
                });
            }
            _ => {}
        }
    }
}
