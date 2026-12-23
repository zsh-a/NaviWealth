//! Shared real loopback model fixture for production conversation flows.
use super::*;
use std::{
    collections::VecDeque,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
};

pub enum Reply {
    Tool(&'static str, &'static str, Value),
    Text(&'static str),
    ThinkingThenTool(&'static str, &'static str, &'static str, Value),
    DraftLinks,
    Revise(Value),
    ReviseAndRead(Value),
    ReviseSkill(&'static str, Value),
    InspectPendingExtension,
    ReviseExtension(&'static str, Value),
    Batch(Vec<(&'static str, &'static str, Value)>),
    /// Keep the model request outstanding while the user presses Stop.
    Wait,
    StreamAndWait,
    HttpError(u16),
    Disconnect,
    Delayed(Box<Reply>, Duration),
    /// Hold one reply until the test has completed a state change.
    AfterSignal(Box<Reply>, std::sync::mpsc::Receiver<()>),
    Responses(Vec<Value>),
}

pub struct Provider {
    base: String,
    responses: bool,
    requests: Arc<Mutex<Vec<Value>>>,
    authorization: Arc<Mutex<Vec<Option<String>>>>,
    received: Arc<Condvar>,
    stopped: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Provider {
    pub fn new(replies: Vec<Reply>) -> Self {
        Self::start(replies, false)
    }

    pub fn responses(replies: Vec<Reply>) -> Self {
        Self::start(replies, true)
    }

    fn start(replies: Vec<Reply>, responses: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let base = format!("http://{}/v1", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = requests.clone();
        let authorization = Arc::new(Mutex::new(Vec::new()));
        let seen_authorization = authorization.clone();
        let received = Arc::new(Condvar::new());
        let notify = received.clone();
        let stopped = Arc::new(AtomicBool::new(false));
        let shutdown = stopped.clone();
        let worker = std::thread::spawn(move || {
            let mut replies: VecDeque<_> = replies.into();
            let mut held = Vec::new();
            while !shutdown.load(Ordering::SeqCst) {
                let (mut stream, _) = match listener.accept() {
                    Ok(stream) => stream,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(2));
                        continue;
                    }
                    Err(error) => panic!("fixture accept failed: {error}"),
                };
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let (request, authorization) = read_request(&mut stream, responses);
                seen_authorization.lock().unwrap().push(authorization);
                seen.lock().unwrap().push(request.clone());
                notify.notify_all();
                let reply = replies.pop_front().expect("no unexpected model requests");
                let reply = match reply {
                    Reply::Delayed(next, delay) => {
                        std::thread::sleep(delay);
                        *next
                    }
                    Reply::AfterSignal(next, gate) => {
                        gate.recv_timeout(Duration::from_secs(10))
                            .expect("test released model reply");
                        *next
                    }
                    other => other,
                };
                if let Reply::HttpError(status) = reply {
                    let body = r#"{"error":{"message":"private fixture diagnostics"}}"#;
                    let _ = write!(
                        stream,
                        "HTTP/1.1 {status} Error\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    continue;
                }
                if matches!(reply, Reply::Disconnect) {
                    continue;
                }
                if matches!(reply, Reply::StreamAndWait) {
                    // Keep the SSE response open. The text block flushes the provider's
                    // preceding thinking block, before any terminal message or checkpoint.
                    stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n").unwrap();
                    for delta in [
                        json!({"reasoning_content":"Checking the image."}),
                        json!({"content":"Reviewing."}),
                    ] {
                        let event = json!({"id":"live","object":"chat.completion.chunk","model":"assistant-fixture",
                            "choices":[{"index":0,"delta":delta,"finish_reason":null}]});
                        write!(stream, "data: {event}\n\n").unwrap();
                    }
                    held.push(stream);
                    continue;
                }
                if matches!(reply, Reply::Wait) {
                    // Keep accepting so an unexpected restart request is
                    // observable even while the previous reply is held open.
                    held.push(stream);
                    continue;
                }
                let batch = matches!(&reply, Reply::ReviseAndRead(_));
                let pending_draft = || {
                    let system = request["messages"][0]["content"].as_str().unwrap();
                    let context = system
                        .lines()
                        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
                        .find(|value| value.get("pending_record_drafts").is_some())
                        .unwrap();
                    context["pending_record_drafts"][0].clone()
                };
                let reply = match reply {
                    Reply::DraftLinks => {
                        let draft = pending_draft();
                        let actions=["draft.review","draft.discard"].map(|name|json!({
                            "name":name,"kind":"draft","id":draft["capture_id"],"day":draft["created_day"]
                        }));
                        Reply::Tool("links", "prepare_actions", json!({"actions":actions}))
                    }
                    Reply::Revise(proposal) | Reply::ReviseAndRead(proposal) => {
                        let args =
                            json!({"capture_id":pending_draft()["capture_id"],"proposal":proposal});
                        if batch {
                            Reply::Batch(vec![
                                ("call-revise", "revise_record", args),
                                ("call-read", "read_records", json!({"kind":"weights"})),
                            ])
                        } else {
                            Reply::Tool("call-revise", "revise_record", args)
                        }
                    }
                    Reply::ReviseSkill(call, mut args) => {
                        let workspace = request["messages"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .filter(|m| m["role"] == "tool")
                            .filter_map(|m| {
                                serde_json::from_str::<Value>(m["content"].as_str()?).ok()
                            })
                            .find(|v| v["skills"].is_array())
                            .unwrap();
                        args["replace"]["id"] = workspace["skills"][0]["id"].clone();
                        Reply::Tool(call, "propose_skill", args)
                    }
                    Reply::InspectPendingExtension => Reply::Tool(
                        "call-inspect-pending-extension",
                        "inspect_extensions",
                        json!({"proposal_id":pending_extension_id(&request)}),
                    ),
                    Reply::ReviseExtension(call_id, package) => Reply::Tool(
                        call_id,
                        "propose_extension",
                        json!({"proposal_id":pending_extension_id(&request),"summary":"Revise the tracker.","source_json":package.to_string()}),
                    ),
                    other => other,
                };
                let body = match reply {
                    Reply::Responses(output) => format!(
                        "event: response.completed\ndata: {}\n\n",
                        json!({"type":"response.completed","response":{"id":"resp_fixture","model":"assistant-fixture","status":"completed","output":output,"usage":{"input_tokens":12,"output_tokens":5,"total_tokens":17}}})
                    ),
                    other => sse(other),
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                // Cancellation may close the socket between reading and reply.
                let _ = stream.write_all(response.as_bytes());
            }
        });
        Self {
            base,
            responses,
            requests,
            authorization,
            received,
            stopped,
            worker: Some(worker),
        }
    }

    pub fn service_key(&self) -> String {
        json!([
            if self.responses {
                "openai_responses"
            } else {
                "openai"
            },
            self.base
        ])
        .to_string()
    }

    pub fn account(&self) -> Vec<(String, String)> {
        vec![
            ("fixture.settings".into(), super::model_settings(json!({
                "provider":if self.responses {"open_ai_responses"} else {"open_ai_compatible"}, "base_url":self.base, "model":"assistant-fixture"
            })).to_string()),
            (super::FIRST_SLOT.into(), "synthetic-owner-key".into()),
            ("nw.1.assistant.access".into(), json!({(self.service_key()):"chat"}).to_string()),
        ]
    }

    /// The test-only Authorization header received at this loopback endpoint.
    pub fn authorization_headers(&self) -> Vec<Option<String>> {
        self.authorization.lock().unwrap().clone()
    }

    pub fn requests(&self) -> Vec<Value> {
        self.requests.lock().unwrap().clone()
    }

    pub fn wait_for_requests(&self, count: usize) -> Result<(), String> {
        // HTTP arrival does not schedule a UI frame. Wait on the fixture's own
        // notification so a held response can reliably be stopped by the UI.
        let (requests, _) = self
            .received
            .wait_timeout_while(self.requests.lock().unwrap(), GONE, |seen| {
                seen.len() < count
            })
            .unwrap();
        if requests.len() == count {
            Ok(())
        } else {
            Err(format!(
                "Expected {count} model requests, received {}",
                requests.len()
            ))
        }
    }
}

fn pending_extension_id(request: &Value) -> String {
    let system = request["messages"][0]["content"].as_str().unwrap();
    let context = system
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|value| value.get("extension_proposals").is_some())
        .unwrap();
    context["extension_proposals"][0]["proposal_id"]
        .as_str()
        .unwrap()
        .to_owned()
}

impl Drop for Provider {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            worker.join().expect("provider fixture did not panic");
        }
    }
}

fn read_request(stream: &mut TcpStream, responses: bool) -> (Value, Option<String>) {
    let mut bytes = Vec::new();
    let mut buffer = [0; 4096];
    loop {
        let count = stream.read(&mut buffer).unwrap();
        assert_ne!(count, 0, "complete HTTP request");
        bytes.extend_from_slice(&buffer[..count]);
        assert!(bytes.len() < 1_000_000);
        if let Some(end) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
            let headers = String::from_utf8_lossy(&bytes[..end]);
            assert!(headers.starts_with(if responses {
                "POST /v1/responses HTTP/1.1"
            } else {
                "POST /v1/chat/completions HTTP/1.1"
            }));
            let length = headers
                .lines()
                .find_map(|line| {
                    let (key, value) = line.split_once(':')?;
                    key.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().unwrap())
                })
                .expect("JSON content length");
            if bytes.len() >= end + 4 + length {
                let authorization = headers.lines().find_map(|line| {
                    let (key, value) = line.split_once(':')?;
                    key.eq_ignore_ascii_case("authorization")
                        .then(|| value.trim().to_owned())
                });
                return (
                    serde_json::from_slice(&bytes[end + 4..end + 4 + length]).unwrap(),
                    authorization,
                );
            }
        }
    }
}

fn function(name: &str, args: Value) -> Value {
    if matches!(
        name,
        "find_actions" | "prepare_actions" | "ask_user" | "check_connection"
    ) {
        json!({"name":name,"arguments":args.to_string()})
    } else {
        json!({"name":"call_tool","arguments":json!({"name":name,"arguments":args}).to_string()})
    }
}

fn sse(reply: Reply) -> String {
    let mut thinking = None;
    let reply = match reply {
        Reply::ThinkingThenTool(summary, id, name, args) => {
            thinking = Some(summary);
            Reply::Tool(id, name, args)
        }
        other => other,
    };
    let (delta, finish) = match reply {
        Reply::Tool(id, name, args) => (
            json!({"role":"assistant","tool_calls":[{
                "index":0,"id":id,"type":"function","function":function(name,args)
            }]}),
            "tool_calls",
        ),
        Reply::Text(text) => (json!({"role":"assistant","content":text}), "stop"),
        Reply::Batch(calls) => (
            json!({"role":"assistant","tool_calls":calls.into_iter().enumerate().map(|(index,(id,name,args))|json!({"index":index,"id":id,"type":"function","function":function(name,args)})).collect::<Vec<_>>()}),
            "tool_calls",
        ),
        Reply::Wait
        | Reply::StreamAndWait
        | Reply::HttpError(_)
        | Reply::Disconnect
        | Reply::Delayed(..)
        | Reply::AfterSignal(..)
        | Reply::Responses(_)
        | Reply::DraftLinks
        | Reply::Revise(_)
        | Reply::ReviseAndRead(_)
        | Reply::ReviseSkill(..)
        | Reply::InspectPendingExtension
        | Reply::ReviseExtension(..)
        | Reply::ThinkingThenTool(..) => {
            unreachable!()
        }
    };
    let chunk = |delta: Value, reason: Option<&str>| {
        json!({
            "id":"response-fixture","object":"chat.completion.chunk","model":"assistant-fixture",
            "choices":[{"index":0,"delta":delta,"finish_reason":reason}]
        })
    };
    let prefix = thinking
        .map(|summary| {
            format!(
                "data: {}\n\n",
                chunk(json!({"reasoning_content":summary}), None)
            )
        })
        .unwrap_or_default();
    format!(
        "{prefix}data: {}\n\ndata: {}\n\ndata: [DONE]\n\n",
        chunk(delta, None),
        chunk(json!({}), Some(finish))
    )
}

/// Inspect the normalized durable store independently of the application's
/// in-memory projections. Flow assertions still use one logical chat value.
pub fn assistant_records(connection: &rusqlite::Connection) -> Vec<Value> {
    let mut query=connection.prepare("SELECT id,title,created_at_ms,updated_at_ms,status FROM assistant_sessions ORDER BY id").unwrap();
    query.query_map([], |row| {
        let id: String=row.get(0)?;
        let mut session=json!({"id":id,"title":row.get::<_,String>(1)?,
            "created_at_ms":row.get::<_,i64>(2)?,"updated_at_ms":row.get::<_,i64>(3)?,"status":row.get::<_,String>(4)?});
        let single=|table:&str|->rusqlite::Result<Value>{
            let text:String=connection.query_row(&format!("SELECT body FROM {table} WHERE session_id=?1"),[&id],|r|r.get(0))?;
            Ok(serde_json::from_str(&text).unwrap())
        };
        let draft=single("assistant_composers")?;
        let run=single("assistant_runs")?;
        session["composer"]=draft["text"].clone();
        for field in ["attachments","editing_capture","editing_extension"] {
            session[field]=draft[field].clone();
        }
        for field in ["model_target","context_summary"] {
            session[field]=run[field].clone();
        }
        for &(table,field) in CHAT_ROW_FIELDS {
            let mut q=connection.prepare(&format!("SELECT body FROM {table} WHERE session_id=?1 ORDER BY position"))?;
            session[field]=Value::Array(q.query_map([&id],|r|r.get::<_,String>(0))?.map(|body|body.map(|body|serde_json::from_str(&body).unwrap())).collect::<rusqlite::Result<_>>()?);
        }
        let mut q=connection.prepare("SELECT message_id,body FROM assistant_prior_attempts WHERE session_id=?1")?;
        let prior=q.query_map([&id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?
            .map(|row|row.map(|(key,body)|(key,serde_json::from_str(&body).unwrap())))
            .collect::<rusqlite::Result<serde_json::Map<String,Value>>>()?;
        if !prior.is_empty(){session["prior_attempts"]=Value::Object(prior);}
        Ok(session)
    }).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

const CHAT_ROW_FIELDS: &[(&str, &str)] = &[
    ("assistant_messages", "messages"),
    ("assistant_history", "history"),
    ("assistant_proposals", "pending"),
    ("assistant_outcomes", "action_outcomes"),
    ("assistant_record_actions", "record_actions"),
];

/// Seed or reshape a chat from a fixture while the app is stopped. The
/// fixtures exercise the actual split storage tables, not a compatibility view.
pub fn write_assistant_record(connection: &rusqlite::Connection, value: &Value) {
    use rusqlite::params;
    let id = value["id"].as_str().unwrap();
    let title = value["title"].as_str().unwrap();
    let tx = connection.unchecked_transaction().unwrap();
    tx.execute("INSERT INTO assistant_sessions VALUES(?1,?2,?3,?4,?5,0)
        ON CONFLICT(id) DO UPDATE SET updated_at_ms=excluded.updated_at_ms,created_at_ms=excluded.created_at_ms,title=excluded.title,status=excluded.status",
        params![id,value["updated_at_ms"].as_i64().unwrap(),value["created_at_ms"].as_i64().unwrap(),title,value["status"].as_str().unwrap()]).unwrap();
    // A seeded context must belong to a durable logical thread just like a
    // native session. Existing memberships survive fixture edits.
    let exists: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM assistant_thread_segments WHERE session_id=?1)",
            [id],
            |row| row.get(0),
        )
        .unwrap();
    if !exists {
        let main_empty: bool = tx.query_row(
            "SELECT NOT EXISTS(SELECT 1 FROM assistant_thread_segments WHERE thread_id='assistant:main')",
            [],
            |row| row.get(0),
        ).unwrap();
        let thread = if main_empty {
            "assistant:main".to_owned()
        } else {
            format!("topic:{id}")
        };
        tx.execute(
            "INSERT OR IGNORE INTO assistant_threads(id) VALUES(?1)",
            [&thread],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO assistant_thread_segments(thread_id,session_id,ordinal) VALUES(?1,?2,0)",
            params![thread, id],
        )
        .unwrap();
    }
    let draft = json!({"text":value["composer"].as_str().unwrap_or_default(),"attachments":value["attachments"].as_array().cloned().unwrap_or_default(),"editing_capture":value["editing_capture"],"editing_extension":value["editing_extension"]});
    let run =
        json!({"model_target":value["model_target"],"context_summary":value["context_summary"]});
    let mut bytes = id.len() + title.len();
    for (table, body) in [("assistant_composers", draft), ("assistant_runs", run)] {
        let body = body.to_string();
        bytes += body.len();
        tx.execute(&format!("INSERT INTO {table} VALUES(?1,?2) ON CONFLICT(session_id) DO UPDATE SET body=excluded.body"),params![id,body]).unwrap();
    }
    for &(table, field) in CHAT_ROW_FIELDS {
        tx.execute(&format!("DELETE FROM {table} WHERE session_id=?1"), [id])
            .unwrap();
        if let Some(rows) = value[field].as_array() {
            for (i, row) in rows.iter().enumerate() {
                let body = row.to_string();
                bytes += body.len();
                tx.execute(
                    &format!("INSERT INTO {table} VALUES(?1,?2,?3)"),
                    params![id, i as i64, body],
                )
                .unwrap();
            }
        }
    }
    tx.execute(
        "DELETE FROM assistant_prior_attempts WHERE session_id=?1",
        [id],
    )
    .unwrap();
    if let Some(prior) = value["prior_attempts"].as_object() {
        for (key, value) in prior {
            let body = value.to_string();
            bytes += body.len();
            tx.execute(
                "INSERT INTO assistant_prior_attempts VALUES(?1,?2,?3)",
                params![id, key, body],
            )
            .unwrap();
        }
    }
    tx.execute(
        "UPDATE assistant_sessions SET stored_bytes=?2 WHERE id=?1",
        params![id, bytes as i64],
    )
    .unwrap();
    tx.commit().unwrap();
}

pub fn records(dir: &Path, table: &str) -> Vec<Value> {
    let connection = rusqlite::Connection::open(database_in(dir)).unwrap();
    if table == "assistant_sessions" {
        return assistant_records(&connection);
    }
    let mut query = connection
        .prepare(&format!("SELECT body FROM {table} ORDER BY id"))
        .unwrap();
    query
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .map(|body| serde_json::from_str(&body.unwrap()).unwrap())
        .collect()
}

pub fn settle() {
    // The engine and Tokio workers use real clocks on their own threads. Give
    // them a quiet interval to catch unexpected restart requests; wait_until
    // only rechecks its predicate on UI frames and a quiescent UI has none.
    std::thread::sleep(Duration::from_millis(100));
}

pub fn send(app: &mut Headless, text: &str) -> Result<(), String> {
    app.type_ready("label:Message", text)?;
    app.press_ready("label:Send message")
}

/// Old fixture record shapes contain evidence owned by the host, not model tools.
pub fn proposal(mut rows: Vec<Value>) -> Value {
    for row in &mut rows {
        if let Some(object) = row.as_object_mut() {
            object.remove("evidence");
        }
    }
    json!({"text":"Review these proposed records.","records":rows})
}
pub fn propose(rows: Vec<Value>) -> Reply {
    Reply::Tool("call-propose", "propose_record", proposal(rows))
}
pub fn attach_photo(app: &mut Headless) -> Result<(), String> {
    picks_a_photo(app);
    app.press_ready("label:Add to conversation")?;
    app.press_ready("text:Add photos")?;
    app.wait_for("label:Remove photo")
}
pub fn wait_card(app: &mut Headless) -> Result<(), String> {
    app.wait_for("Review before saving")?;
    app.wait_for_gone("text:Stop", GONE)
}
