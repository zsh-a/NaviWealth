//! Bounded Review and connection calls exercised through the real pi providers.
use navi_assistant::{
    CancellationToken, Config, Limits, Provider,
    recognition::{self, LlmRequest, LlmResponse},
};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::mpsc,
    time::Duration,
};

fn server(bodies: Vec<String>) -> (String, mpsc::Receiver<Value>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        for body in bodies {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut bytes = Vec::new();
            let mut buffer = [0; 4096];
            loop {
                let count = stream.read(&mut buffer).unwrap();
                assert!(count > 0);
                bytes.extend_from_slice(&buffer[..count]);
                assert!(bytes.len() < 1_000_000);
                if let Some(end) = bytes.windows(4).position(|v| v == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&bytes[..end]);
                    let length = headers
                        .lines()
                        .find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            name.eq_ignore_ascii_case("content-length")
                                .then(|| value.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or_default();
                    if bytes.len() >= end + 4 + length {
                        send.send(
                            serde_json::from_slice(&bytes[end + 4..end + 4 + length]).unwrap(),
                        )
                        .unwrap();
                        break;
                    }
                }
            }
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
        }
    });
    (format!("http://{address}/v1"), receive)
}
fn event(kind: &str, value: Value) -> String {
    format!("event: {kind}\ndata: {value}\n\n")
}
fn response(provider: Provider, calls: Vec<(&str, &str, Value)>, signed: bool) -> String {
    match provider {
        Provider::Anthropic => {
            let mut events = vec![event(
                "message_start",
                json!({"type":"message_start","message":{"id":"message-1","type":"message","role":"assistant","model":"provider-actual-model","content":[],"stop_reason":null,"usage":{"input_tokens":12,"output_tokens":0}}}),
            )];
            let mut blocks = Vec::new();
            if signed {
                blocks.extend([json!({"type":"thinking","thinking":"Private reasoning","signature":"signed-opaque"}),json!({"type":"redacted_thinking","data":"redacted-opaque"})]);
            }
            blocks.extend(calls.into_iter().map(
                |(id, name, input)| json!({"type":"tool_use","id":id,"name":name,"input":input}),
            ));
            for (index, mut block) in blocks.into_iter().enumerate() {
                let arguments = (block["type"] == "tool_use").then(|| block["input"].to_string());
                if arguments.is_some() {
                    block["input"] = json!({});
                }
                events.push(event(
                    "content_block_start",
                    json!({"type":"content_block_start","index":index,"content_block":block}),
                ));
                if let Some(arguments) = arguments {
                    events.push(event("content_block_delta",json!({"type":"content_block_delta","index":index,"delta":{"type":"input_json_delta","partial_json":arguments}})));
                }
                events.push(event(
                    "content_block_stop",
                    json!({"type":"content_block_stop","index":index}),
                ));
            }
            events.push(event("message_delta",json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":5}})));
            events.push(event("message_stop", json!({"type":"message_stop"})));
            events.join("")
        }
        Provider::OpenAiCompatible => {
            let calls=calls.into_iter().enumerate().map(|(index,(id,name,input))|json!({"index":index,"id":id,"type":"function","function":{"name":name,"arguments":input.to_string()}})).collect::<Vec<_>>();
            format!(
                "data: {}\n\ndata: {}\n\ndata: [DONE]\n\n",
                json!({"model":"provider-actual-model","choices":[{"index":0,"delta":{"role":"assistant","tool_calls":calls}}]}),
                json!({"choices":[{"index":0,"delta":{},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":12,"completion_tokens":5,"total_tokens":17}})
            )
        }
        Provider::OpenAiResponses => {
            let mut output = Vec::new();
            if signed {
                output.extend([json!({"type":"reasoning","id":"rs_1","summary":[],"encrypted_content":"encrypted-opaque"}),json!({"type":"message","id":"msg_1","role":"assistant","phase":"commentary","status":"completed","content":[{"type":"output_text","text":"Clarification","annotations":[]}]})]);
            }
            output.extend(calls.into_iter().map(|(id,name,input)|json!({"type":"function_call","id":format!("fc_{id}"),"call_id":id,"name":name,"arguments":input.to_string(),"status":"completed"})));
            event(
                "response.completed",
                json!({"type":"response.completed","response":{"id":"resp_1","model":"provider-actual-model","status":"completed","output":output,"usage":{"input_tokens":12,"output_tokens":5,"total_tokens":17}}}),
            )
        }
    }
}
fn text_response(provider: Provider, text: &str) -> String {
    match provider {
        Provider::Anthropic => [
            event("message_start", json!({"type":"message_start","message":{"id":"message-1","type":"message","role":"assistant","model":"provider-actual-model","content":[],"stop_reason":null,"usage":{"input_tokens":12,"output_tokens":0}}})),
            event("content_block_start", json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}})),
            event("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":text}})),
            event("content_block_stop", json!({"type":"content_block_stop","index":0})),
            event("message_delta", json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":5}})),
            event("message_stop", json!({"type":"message_stop"})),
        ].concat(),
        Provider::OpenAiCompatible => format!(
            "data: {}\n\ndata: {}\n\ndata: [DONE]\n\n",
            json!({"model":"provider-actual-model","choices":[{"index":0,"delta":{"role":"assistant","content":text}}]}),
            json!({"choices":[{"index":0,"delta":{},"finish_reason":"stop"}]})
        ),
        Provider::OpenAiResponses => event("response.completed", json!({"type":"response.completed","response":{
            "id":"resp_1","model":"provider-actual-model","status":"completed","output":[{"type":"message","id":"msg_1","role":"assistant","status":"completed","content":[{"type":"output_text","text":text,"annotations":[]}]}]
        }})),
    }
}
fn config(provider: Provider, base_url: String) -> Config {
    Config {
        provider,
        base_url,
        api_key: "owner-key".into(),
        model: "owner-model".into(),
        system_prompt: String::new(),
        limits: Limits {
            timeout: Duration::from_secs(5),
            ..Limits::default()
        },
        context_summary: None,
        earlier_context: None,
        session: None,
    }
}
fn expected_model(provider: Provider) -> &'static str {
    // The pinned Anthropic SSE mapper does not expose message_start.model,
    // so the configured identity is the only available model name there.
    if provider == Provider::Anthropic {
        "owner-model"
    } else {
        "provider-actual-model"
    }
}
fn request() -> LlmRequest {
    LlmRequest {
        system: Some("Review trusted period facts.".into()),
        user: "Estimate".into(),
        max_output_tokens: 1000,
        response_schema: Some(
            json!({"type":"object","additionalProperties":false,"required":["value"],"properties":{"value":{"type":"integer"}}}),
        ),
    }
}
async fn call(config: &Config, request: LlmRequest) -> Result<LlmResponse, recognition::LlmError> {
    recognition::complete(config, request, CancellationToken::new()).await
}
#[tokio::test]
async fn text_and_structured_result_reach_all_three_provider_wires() {
    for provider in [
        Provider::Anthropic,
        Provider::OpenAiCompatible,
        Provider::OpenAiResponses,
    ] {
        let (base, wire) = server(vec![response(
            provider,
            vec![("call_result_1", "emit_result", json!({"value":7}))],
            true,
        )]);
        let result = call(&config(provider, base), request()).await.unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&result.content).unwrap(),
            json!({"value":7}),
            "{provider:?}"
        );
        assert_eq!(result.model, expected_model(provider), "{provider:?}");
        assert_eq!(result.usage.input, 12, "{provider:?}");
        assert_eq!(result.usage.output, 5, "{provider:?}");
        let wire = wire.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(wire.to_string().contains("Estimate"));
        assert!(wire.to_string().contains("Review trusted period facts."));
        assert!(!wire.to_string().contains("ask_user"));
        assert!(!wire.to_string().contains("tool_result"));
        assert!(!wire.to_string().contains("image"));
        assert_eq!(wire["tools"].as_array().unwrap().len(), 1);
        let tool = wire["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["name"] == "emit_result" || tool["function"]["name"] == "emit_result")
            .unwrap();
        let schema = match provider {
            Provider::Anthropic => &tool["input_schema"],
            Provider::OpenAiCompatible => &tool["function"]["parameters"],
            Provider::OpenAiResponses => &tool["parameters"],
        };
        assert_eq!(schema["properties"]["value"]["type"], "integer");
        assert_eq!(schema["additionalProperties"], false);
        if provider == Provider::OpenAiResponses {
            assert_eq!(wire["store"], false);
        }
    }
}

#[tokio::test]
async fn bare_json_and_plain_text_work_on_every_provider() {
    for provider in [
        Provider::Anthropic,
        Provider::OpenAiCompatible,
        Provider::OpenAiResponses,
    ] {
        let (base, _wire) = server(vec![text_response(provider, r#"{"value":7}"#)]);
        let result = call(&config(provider, base), request()).await.unwrap();
        assert_eq!(result.content, r#"{"value":7}"#);
        assert_eq!(result.model, expected_model(provider), "{provider:?}");
        let (base, _wire) = server(vec![text_response(provider, r#"{"value":"bad"}"#)]);
        assert_eq!(
            call(&config(provider, base), request())
                .await
                .unwrap_err()
                .record
                .code,
            "recognition_schema_mismatch"
        );

        let (base, wire) = server(vec![text_response(provider, "OK")]);
        let req = LlmRequest {
            system: None,
            user: "Reply with OK.".into(),
            max_output_tokens: 32,
            response_schema: None,
        };
        let result = call(&config(provider, base), req).await.unwrap();
        assert_eq!(result.content, "OK");
        assert_eq!(result.model, expected_model(provider), "{provider:?}");
        let wire = wire.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(
            wire.get("tools")
                .is_none_or(|tools| tools.as_array().is_some_and(Vec::is_empty))
        );
        assert!(wire.to_string().contains("Reply with OK."));
        assert!(!wire.to_string().contains("emit_result"));
    }
}

#[tokio::test]
async fn model_check_uses_one_inert_tool_and_only_reports_wire_identity() {
    for provider in [
        Provider::Anthropic,
        Provider::OpenAiCompatible,
        Provider::OpenAiResponses,
    ] {
        let (base, wire) = server(vec![response(
            provider,
            vec![("call_probe", "check_connection", json!({"status":"OK"}))],
            false,
        )]);
        let reported = recognition::check_model(&config(provider, base), CancellationToken::new())
            .await
            .unwrap();
        // The pinned Anthropic stream does not expose message_start.model.
        let expected = (provider != Provider::Anthropic).then_some("provider-actual-model");
        assert_eq!(reported.as_deref(), expected, "{provider:?}");
        let wire = wire.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(wire["model"], "owner-model");
        let tools = wire["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 1);
        assert!(
            tools[0]["name"] == "check_connection"
                || tools[0]["function"]["name"] == "check_connection"
        );
        assert!(!wire.to_string().contains("tool_result"));

        let (base, _wire) = server(vec![text_response(provider, r#"{"status":"OK"}"#)]);
        let error = recognition::check_model(&config(provider, base), CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(error.record.code, "model_check_tool");
    }
}

#[tokio::test]
async fn model_check_rejects_wrong_tools_and_arguments() {
    let provider = Provider::OpenAiCompatible;
    for (name, args) in [
        ("propose_record", json!({"status":"OK"})),
        ("check_connection", json!({"status":"failed"})),
        ("check_connection", json!({"status":"OK","extra":1})),
    ] {
        let (base, _wire) = server(vec![response(
            provider,
            vec![("call_probe", name, args)],
            false,
        )]);
        let error = recognition::check_model(&config(provider, base), CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(error.record.code, "model_check_tool");
    }
}

#[tokio::test]
async fn ambiguous_or_unknown_tool_calls_never_produce_a_result() {
    for calls in [
        vec![
            ("one", "emit_result", json!({"value":1})),
            ("two", "ask_user", json!({"question":"Why?"})),
        ],
        vec![
            ("one", "emit_result", json!({"value":1})),
            ("two", "emit_result", json!({"value":2})),
        ],
        vec![("one", "write_records", json!({"value":1}))],
        vec![("one", "ask_user", json!({"question":"Why?"}))],
    ] {
        let (base, _wire) = server(vec![response(Provider::Anthropic, calls, false)]);
        assert!(
            call(&config(Provider::Anthropic, base), request())
                .await
                .is_err()
        );
    }
}

#[tokio::test]
async fn provider_truncation_refusal_and_oversized_output_fail_closed() {
    for (provider, from, to) in [
        (
            Provider::Anthropic,
            "\"stop_reason\":\"tool_use\"",
            "\"stop_reason\":\"max_tokens\"",
        ),
        (
            Provider::Anthropic,
            "\"stop_reason\":\"tool_use\"",
            "\"stop_reason\":\"refusal\"",
        ),
        (
            Provider::OpenAiCompatible,
            "\"finish_reason\":\"tool_calls\"",
            "\"finish_reason\":\"length\"",
        ),
        (
            Provider::OpenAiResponses,
            "\"status\":\"completed\"",
            "\"status\":\"incomplete\"",
        ),
    ] {
        let body = response(
            provider,
            vec![("call_result_1", "emit_result", json!({"value":7}))],
            false,
        )
        .replace(from, to);
        let (base, _wire) = server(vec![body]);
        assert!(
            call(&config(provider, base), request()).await.is_err(),
            "{provider:?} {to}"
        );
    }
    let body = format!(
        "data: {}\n\ndata: {}\n\ndata: [DONE]\n\n",
        json!({"choices":[{"index":0,"delta":{"content":"x".repeat(100_001)}}]}),
        json!({"choices":[{"index":0,"delta":{},"finish_reason":"stop"}]})
    );
    let (base, _wire) = server(vec![body]);
    let error = call(&config(Provider::OpenAiCompatible, base), request())
        .await
        .unwrap_err();
    assert_eq!(error.record.code, "recognition_output_limit");
}

fn stalled_response() -> (
    String,
    tokio::sync::oneshot::Receiver<()>,
    mpsc::Receiver<bool>,
) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    let (closed_send, closed_receive) = mpsc::channel();
    let (partial_send, partial_receive) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut bytes = Vec::new();
        let mut buffer = [0; 4096];
        loop {
            let count = socket.read(&mut buffer).unwrap();
            assert!(count > 0);
            bytes.extend_from_slice(&buffer[..count]);
            if let Some(end) = bytes.windows(4).position(|v| v == b"\r\n\r\n") {
                let headers = String::from_utf8_lossy(&bytes[..end]);
                let length = headers
                    .lines()
                    .find_map(|line| {
                        let (name, value) = line.split_once(':')?;
                        name.eq_ignore_ascii_case("content-length")
                            .then(|| value.trim().parse::<usize>().unwrap())
                    })
                    .unwrap_or_default();
                if bytes.len() >= end + 4 + length {
                    break;
                }
            }
        }
        let delta = json!({"choices":[{"index":0,"delta":{"content":"x".repeat(8192)}}]});
        write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {delta}\n\n").unwrap();
        socket.flush().unwrap();
        partial_send.send(()).unwrap();
        let closed = match socket.read(&mut [0; 1]) {
            Ok(0) => true,
            Err(error) => matches!(
                error.kind(),
                std::io::ErrorKind::ConnectionReset
                    | std::io::ErrorKind::ConnectionAborted
                    | std::io::ErrorKind::BrokenPipe
            ),
            _ => false,
        };
        closed_send.send(closed).unwrap();
    });
    (base, partial_receive, closed_receive)
}

async fn assert_closed(closed: mpsc::Receiver<bool>) {
    assert!(
        tokio::task::spawn_blocking(move || closed.recv_timeout(Duration::from_secs(4)).unwrap())
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn cancellation_after_partial_output_closes_the_provider_connection() {
    let (base, partial_receive, closed_receive) = stalled_response();
    let cancel = CancellationToken::new();
    let trigger = cancel.clone();
    let stop = tokio::spawn(async move {
        partial_receive.await.unwrap();
        trigger.cancel();
    });
    let error = recognition::complete(&config(Provider::OpenAiCompatible, base), request(), cancel)
        .await
        .unwrap_err();
    stop.await.unwrap();
    assert_eq!(error.record.code, "recognition_cancelled");
    assert_closed(closed_receive).await;
}

#[tokio::test]
async fn total_deadline_closes_the_unterminated_provider_stream() {
    let (base, partial, closed) = stalled_response();
    let mut config = config(Provider::OpenAiCompatible, base);
    config.limits.timeout = Duration::from_millis(600);
    let error = call(&config, request()).await.unwrap_err();
    partial.await.unwrap();
    assert_eq!(error.record.code, "recognition_timeout");
    assert_closed(closed).await;
}

#[tokio::test]
async fn dropping_the_call_closes_the_unterminated_provider_stream() {
    let (base, partial, closed) = stalled_response();
    let config = config(Provider::OpenAiCompatible, base);
    let task = tokio::spawn(async move { call(&config, request()).await });
    partial.await.unwrap();
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    assert_closed(closed).await;
}

#[tokio::test]
async fn responses_noncanonical_result_ids_fail_closed() {
    let provider = Provider::OpenAiResponses;
    let (base, _wire) = server(vec![response(
        provider,
        vec![("custom-id", "emit_result", json!({"value":1}))],
        false,
    )]);
    let error = call(&config(provider, base), request()).await.unwrap_err();
    assert_eq!(error.record.code, "recognition_unsupported_call_id");
}
