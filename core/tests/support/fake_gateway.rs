//! A gateway of canned answers on a loopback port. A test sets what it holds and sends its events.

#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;

pub const TOKEN: &str = "test-token";
/// The id of the session that the gateway creates.
pub const NEW_SESSION: &str = "new-1";

/// What the gateway holds.
#[derive(Default)]
pub struct State {
    pub profiles: Vec<Value>,
    pub sessions: Vec<Value>,
    /// `None`: the route fails.
    pub projects: Option<Vec<Value>>,
    /// Profile → rows of `session.active_list`.
    pub active: HashMap<String, Vec<Value>>,
    pub prompts: Vec<Value>,
    /// Session id → transcript rows.
    pub rows: HashMap<String, Value>,
    /// How many connections are refused with "still starting".
    pub starting: u32,
    /// The paths that came with a WebSocket, and the headers of the REST calls.
    pub seen: Vec<String>,
    /// While set, transcripts are asked for but not answered.
    pub hold_transcripts: bool,
    pub held: Vec<String>,
    /// Method → the reason with which its calls are refused.
    pub refusals: HashMap<String, String>,
    /// The revision that every session is at, when a mutation has to name it.
    pub revision: Option<u64>,
    /// While set, a new connection is closed at once, as with a gateway that is not there.
    pub down: bool,
    /// The gateway is not reached by a host name that it accepts.
    pub refuses_host: bool,
    /// Method → the answer to give in place of the usual one.
    pub answers: HashMap<String, Value>,
    /// The methods whose calls get no answer.
    pub unanswered: Vec<String>,
}

pub struct FakeGateway {
    pub url: String,
    pub state: Arc<Mutex<State>>,
    requests: mpsc::Receiver<(String, Value)>,
    events: broadcast::Sender<Option<String>>,
}

impl FakeGateway {
    pub fn start(state: State) -> Self {
        let state = Arc::new(Mutex::new(state));
        let (seen, requests) = mpsc::channel();
        let (events, _) = broadcast::channel(256);
        let (address, at) = mpsc::channel();
        let (server_state, server_events) = (state.clone(), events.clone());
        thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async move {
                let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
                address.send(listener.local_addr().unwrap()).unwrap();
                while let Ok((stream, _)) = listener.accept().await {
                    let state = server_state.clone();
                    let seen = seen.clone();
                    let events = server_events.subscribe();
                    tokio::spawn(serve(stream, state, seen, events));
                }
            });
        });
        let url = format!("http://{}", at.recv().unwrap());
        Self {
            url,
            state,
            requests,
            events,
        }
    }

    /// Sends a frame to every connected client.
    pub fn emit(&self, frame: &Value) {
        self.events.send(Some(frame.to_string())).unwrap();
    }

    pub fn event(&self, session_id: Option<&str>, kind: &str, payload: Value) {
        self.emit(&json!({
            "jsonrpc": "2.0",
            "method": "event",
            "params": {"type": kind, "session_id": session_id, "payload": payload},
        }));
    }

    /// Answers the transcripts that were held, and holds no more.
    pub fn release_transcripts(&self) {
        let held = {
            let mut state = self.state.lock().unwrap();
            state.hold_transcripts = false;
            std::mem::take(&mut state.held)
        };
        for frame in held {
            self.events.send(Some(frame)).unwrap();
        }
    }

    /// Closes every connection.
    pub fn drop_clients(&self) {
        self.events.send(None).unwrap();
    }

    /// The parameters of the next call of a method. Calls of other methods are passed over.
    pub fn called(&self, method: &str) -> Value {
        // One deadline for the whole wait: other calls keep coming all the time.
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let (name, params) = self
                .requests
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap_or_else(|_| panic!("{method} was never called"));
            if name == method {
                return params;
            }
        }
    }
}

async fn serve(
    stream: TcpStream,
    state: Arc<Mutex<State>>,
    seen: mpsc::Sender<(String, Value)>,
    events: broadcast::Receiver<Option<String>>,
) {
    if state.lock().unwrap().down {
        return;
    }
    let mut start = [0; 20];
    while stream.peek(&mut start).await.is_ok_and(|n| n < start.len()) {
        tokio::task::yield_now().await;
    }
    if start.starts_with(b"GET /api/profiles") {
        rest(stream, state).await;
    } else {
        socket(stream, state, seen, events).await;
    }
}

async fn rest(mut stream: TcpStream, state: Arc<Mutex<State>>) {
    let mut request = Vec::new();
    let mut part = [0; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read(&mut part).await {
            Ok(n) if n > 0 => request.extend_from_slice(&part[..n]),
            _ => return,
        }
    }
    let request = String::from_utf8_lossy(&request).to_ascii_lowercase();
    let (status, body) = {
        let mut state = state.lock().unwrap();
        state.seen.push(request.clone());
        let signed_in = request.contains(&format!("authorization: bearer {TOKEN}"));
        if !signed_in {
            ("401 Unauthorized", json!({}))
        } else if state.refuses_host {
            ("400 Bad Request", json!({}))
        } else if request.starts_with("get /api/profiles/sessions") {
            // As the real gateway does: the archived ones only when asked for.
            let all = request.contains("archived=include");
            let listed: Vec<&Value> = state
                .sessions
                .iter()
                .filter(|s| all || s["archived"] != true)
                .collect();
            ("200 OK", json!({"sessions": listed}))
        } else {
            match &state.projects {
                Some(projects) => ("200 OK", json!({"projects": projects})),
                None => ("500 Internal Server Error", json!({})),
            }
        }
    };
    let body = body.to_string();
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
}

fn answer(state: &State, method: &str, params: &Value) -> Value {
    let session = params["session_id"].as_str().unwrap_or_default();
    if let Some(answer) = state.answers.get(method) {
        return answer.clone();
    }
    match method {
        "profiles.list" => json!({"profiles": state.profiles}),
        "session.active_list" => {
            let profile = params["profile"].as_str().unwrap_or_default();
            json!({"sessions": state.active.get(profile).cloned().unwrap_or_default()})
        }
        "session.resume" => json!({
            "session_id": session,
            "prompts": state.prompts,
            "revision": 1,
            "execution_generation": 1,
            "info": {"model": "fake-model", "provider": "custom", "reasoning_effort": ""},
        }),
        "model.options" => json!({
            "providers": [{"slug": "custom", "name": "Custom", "models": ["fake-model", "other-model"]}],
            "model": "fake-model",
            "provider": "custom",
        }),
        "session.create" => json!({
            "session_id": NEW_SESSION,
            "stored_session_id": NEW_SESSION,
            "execution_generation": 0,
            "info": {"model": "fake-model"},
        }),
        // As the real gateway does: a read of the newest rows replaces what was read before.
        "session.transcript" => json!({
            "session_id": session,
            "reset": true,
            "rows": state.rows.get(session).cloned().unwrap_or_else(|| json!([])),
        }),
        "prompt.submit" | "prompt.replace_queued" => json!({
            "status": "queued",
            "admission_id": format!("adm-{}", params["submission_id"].as_str().unwrap_or_default()),
        }),
        _ => json!({}),
    }
}

async fn socket(
    stream: TcpStream,
    state: Arc<Mutex<State>>,
    seen: mpsc::Sender<(String, Value)>,
    mut events: broadcast::Receiver<Option<String>>,
) {
    let path = Arc::new(Mutex::new(String::new()));
    let asked = path.clone();
    // As the real gateway does with a token: it selects no subprotocol, whatever was offered.
    #[allow(clippy::result_large_err)]
    let refuses_host = state.lock().unwrap().refuses_host;
    let greet = move |request: &Request, response: Response| {
        let uri = request.uri().to_string();
        let signed_in = uri.ends_with(&format!("token={TOKEN}"));
        *asked.lock().unwrap() = uri;
        // As the real gateway does: the one answer for a bad token and for a bad host.
        if refuses_host || !signed_in {
            let mut refused = ErrorResponse::new(None);
            *refused.status_mut() = StatusCode::FORBIDDEN;
            return Err(refused);
        }
        Ok(response)
    };
    let Ok(mut socket) = tokio_tungstenite::accept_hdr_async(stream, greet).await else {
        return;
    };
    let starting = {
        let mut state = state.lock().unwrap();
        state.seen.push(path.lock().unwrap().clone());
        let starting = state.starting > 0;
        state.starting = state.starting.saturating_sub(1);
        starting
    };
    if starting {
        let close = CloseFrame {
            code: 4513.into(),
            reason: "gateway_starting".into(),
        };
        let _ = socket.close(Some(close)).await;
        while socket.next().await.is_some() {}
        return;
    }
    loop {
        tokio::select! {
            message = socket.next() => {
                let Some(Ok(message)) = message else { return };
                let Message::Text(text) = message else { continue };
                let frame: Value = serde_json::from_str(&text).unwrap();
                let method = frame["method"].as_str().unwrap_or_default().to_string();
                let result = answer(&state.lock().unwrap(), &method, &frame["params"]);
                let unanswered = state.lock().unwrap().unanswered.contains(&method);
                let _ = seen.send((method, frame["params"].clone()));
                if unanswered {
                    continue;
                }
                let refusal = state.lock().unwrap().refusals.get(frame["method"].as_str().unwrap_or_default()).cloned();
                // A mutation that names an old revision is told the present one.
                let moved = frame["method"] == "session.mutate"
                    && state.lock().unwrap().revision.is_some_and(|r| frame["params"]["expected_revision"] != r);
                let response = match refusal {
                    None if moved => json!({"jsonrpc": "2.0", "id": frame["id"],
                        "error": {"code": 4001, "message": "revision_conflict", "data": {
                            "reason": "revision_conflict",
                            "revision": state.lock().unwrap().revision, "execution_generation": 9}}}),
                    None => json!({"jsonrpc": "2.0", "id": frame["id"], "result": result}),
                    Some(reason) => json!({"jsonrpc": "2.0", "id": frame["id"],
                        "error": {"code": 4001, "message": reason, "data": {"reason": reason}}}),
                }
                .to_string();
                {
                    let mut state = state.lock().unwrap();
                    if state.hold_transcripts && frame["method"] == "session.transcript" {
                        state.held.push(response);
                        continue;
                    }
                }
                if socket.send(Message::text(response)).await.is_err() {
                    return;
                }
            }
            event = events.recv() => {
                let Ok(Some(event)) = event else { return };
                if socket.send(Message::text(event)).await.is_err() {
                    return;
                }
            }
        }
    }
}
