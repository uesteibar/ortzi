//! A gateway of canned answers on a loopback port. A test sets what it holds and sends its events.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};

use super::scene::THEN;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::header::SEC_WEBSOCKET_PROTOCOL as PROTOCOLS;
use tokio_tungstenite::tungstenite::http::{HeaderValue, StatusCode};
use tokio_tungstenite::tungstenite::protocol::CloseFrame;

pub const TOKEN: &str = "test-token";
pub const USERNAME: &str = "test-user";
pub const PASSWORD: &str = "test-password";
const SIGN_IN_COOKIE: &str = "hermes_session_pkce=pending";
const CODE: &str = "one-code";
/// The name under which `called` gives the answers of the client to the gateway's own requests.
pub const ANSWER: &str = "(answer)";
/// The id of the session that the gateway creates.
pub const NEW_SESSION: &str = "new-1";

/// What the gateway holds.
#[derive(Default)]
pub struct State {
    pub profiles: Vec<Value>,
    pub sessions: Vec<Value>,
    /// What `sessions` is after so many more pages were read of it: rows that move or go between
    /// two pages of one reading.
    pub becomes: Option<(u32, Vec<Value>)>,
    /// `None`: the route fails.
    pub projects: Option<Vec<Value>>,
    /// Profile → rows of `session.active_list`.
    pub active: HashMap<String, Vec<Value>>,
    pub prompts: Vec<Value>,
    /// The requests of the gateway's own that wait for an answer: `{id, method, params}`.
    pub open_requests: Vec<Value>,
    /// Open `manage_connections` operation returned on `session.resume`.
    pub pending_connection: Option<Value>,
    /// Session id → transcript rows.
    pub rows: HashMap<String, Value>,
    /// Session id → the subagents that run for it, as `subagent.list` gives them.
    pub subagents: HashMap<String, Vec<Value>>,
    /// Subagent id → its own transcript. Of others there is none.
    pub told: HashMap<String, Value>,
    /// How many connections are refused with "still starting".
    pub starting: u32,
    /// The paths that came with a WebSocket, and the headers of the REST calls.
    pub seen: Vec<String>,
    /// While set, a connection that brought a REST call stays open for the next one, as with
    /// the real gateway.
    pub keeps_alive: bool,
    /// The number of the connection that brought each REST call.
    pub rest_over: Vec<u32>,
    /// How many listings were answered with "not changed".
    pub unchanged: u32,
    /// The methods whose answers wait for `release`. `TRANSCRIBE` is one: a slow transcription.
    pub holding: Vec<String>,
    pub held: Vec<String>,
    /// How many times `release` was called: a held transcription answers at the next one.
    pub releases: u32,
    /// Method → the reason with which its calls are refused.
    pub refusals: HashMap<String, String>,
    /// The revision that every session is at, when a mutation has to name it.
    pub revision: Option<u64>,
    /// While set, a new connection is closed at once, as with a gateway that is not there.
    pub down: bool,
    /// While set, the network passes nothing and says nothing: what meets it, a new connection or
    /// a socket that is open, stays dead also when this is over.
    pub hole: bool,
    /// How many open sockets met the hole. A REST call that meets it says nothing of them.
    pub swallowed: u32,
    /// How many connections were tried.
    pub dials: u32,
    /// Each `session.resume`: the number of the connection that asked, and the session.
    pub resumed: Vec<(u32, String)>,
    /// How long a new socket takes to be greeted: a slow line.
    pub slow: Duration,
    /// How many greeted sockets are open.
    pub open: u32,
    /// The gateway is not reached by a host name that it accepts.
    pub refuses_host: bool,
    /// Method → the answer to give in place of the usual one.
    pub answers: HashMap<String, Value>,
    /// Path → the file there, as a data URL. An upload puts it here. By its address, a picture
    /// that the gateway reads from the web.
    pub files: HashMap<String, String>,
    pub sending: Sending,
    /// How many downloads that stall were hung up by the other end.
    pub hung_up: u32,
    /// The methods whose calls get no answer.
    pub unanswered: Vec<String>,
    /// Set: the gateway takes `USERNAME` with this password, and no token.
    pub password: Option<String>,
    /// The bearer that a sign-in gave. A test clears it to end it.
    pub bearer: Option<String>,
    /// Set: a sign-in is answered with "too many requests".
    pub busy: bool,
    /// How many times a username and a password were sent.
    pub sign_ins: u32,
    /// The PKCE challenge of the sign-in under way.
    pub challenge: String,
    /// What the next socket has to offer, once.
    pub ticket: Option<String>,
    /// What a voice note is heard as. `None`: the gateway cannot transcribe.
    pub transcript: Option<String>,
    /// Profile → its stored avatar, as a data URL.
    pub pictures: HashMap<String, String>,
    /// Profile → the rows of `GET /api/sessions/search`, whatever the query. `null`: it fails.
    pub said: HashMap<String, Value>,
    /// Profile → what `model.options` says for it. Others get two models of one provider.
    pub options: HashMap<String, Value>,
    /// Profile → the providers that `model.options` gives with `picker_usage`.
    pub picker_usage: HashMap<String, Value>,
    /// How many calls of `model.options` arrived.
    pub options_asked: u32,
    /// Profile → the rows of `GET /api/analytics/models`: the models that its sessions used.
    pub used: HashMap<String, Value>,
    /// Session id → what it runs with, once a change of the model or the level was taken.
    pub picked: HashMap<String, Value>,
    /// Model → what guards a change to it. Without its token nothing is changed.
    pub guards: HashMap<String, Guard>,
    /// A turn runs: a change of a session is stored for its end, neither guarded nor taken yet.
    pub deferring: bool,
    /// Profile → its approval mode. Others are `manual`.
    pub modes: HashMap<String, String>,
    /// The sessions whose own switch is on: they run without asking.
    pub unasked: HashSet<String>,
}

/// As `config.set` of a real gateway, for the two approval switches.
fn set_config(state: &mut State, params: &Value) {
    let value = params["value"].as_str().unwrap_or_default();
    match params["key"].as_str() {
        Some("approvals.mode") => {
            let profile = params["profile"].as_str().unwrap_or_default();
            state.modes.insert(profile.to_string(), value.to_string());
        }
        Some("yolo") => {
            let session = params["session_id"].as_str().unwrap_or_default();
            match value {
                "1" => state.unasked.insert(session.to_string()),
                _ => state.unasked.remove(session),
            };
        }
        _ => {}
    }
}

fn config(state: &State, params: &Value) -> Value {
    match params["key"].as_str() {
        Some("approvals.mode") => {
            let profile = params["profile"].as_str().unwrap_or_default();
            let mode = state.modes.get(profile).map_or("manual", String::as_str);
            json!({"value": mode})
        }
        Some("yolo") => {
            let session = params["session_id"].as_str().unwrap_or_default();
            let on = state.unasked.contains(session);
            json!({"value": if on { "1" } else { "0" }})
        }
        _ => json!({}),
    }
}

impl State {
    /// The prompt is answered: with the last one the session waits no longer.
    fn forget(&mut self, prompt_id: &Value) {
        let before = self.prompts.len();
        self.prompts.retain(|p| p["prompt_id"] != *prompt_id);
        if before > self.prompts.len() && self.prompts.is_empty() {
            self.active.remove("alpha");
        }
    }

    /// The session is listed as one that waits for him.
    pub fn wait(&mut self, session: &str) {
        let row = json!({"id": session, "session_key": session, "status": "waiting"});
        self.active.insert("alpha".into(), vec![row]);
    }
}

/// A selection guard of the gateway: on a price, on terms, or on a long context.
pub struct Guard {
    pub token: String,
    pub message: String,
}

/// The answer to a change that a guard stops, as the real gateway gives it.
fn guarded(state: &State, params: &Value) -> Option<Value> {
    if params["operation"] != "model" {
        return None;
    }
    let payload = &params["payload"];
    let guard = state.guards.get(payload["model"].as_str()?)?;
    if payload["confirm"] == guard.token.as_str() {
        return None;
    }
    Some(json!({
        "status": "confirmation_required",
        "confirm_required": true,
        "confirm": guard.token,
        "target_model": payload["model"],
        "target_provider": payload["provider"],
        "confirm_message": guard.message,
    }))
}

/// What a session runs with: what it started with, and what was taken since.
pub fn runs(state: &State, session: &str) -> Value {
    state.picked.get(session).cloned().unwrap_or_else(
        || json!({"model": "fake-model", "provider": "custom", "reasoning_effort": ""}),
    )
}

/// Takes a change of the model or the level, as the real gateway does before it answers.
fn pick(state: &mut State, params: &Value) {
    let session = params["session_id"].as_str().unwrap_or_default();
    let payload = &params["payload"];
    let mut now = runs(state, session);
    // A pin and a read mark are stored with the session, so the gateway says them from then on.
    if let Some(stored) = state.sessions.iter_mut().find(|s| s["id"] == session) {
        if let Some(pinned) = payload.get("pinned") {
            stored["pinned"] = pinned.clone();
        }
        if let Some(unread) = payload["unread"].as_bool() {
            stored["unread"] = unread.into();
            // As the real gateway: read up to now, or not at all.
            let now = stored["last_active"].as_f64().unwrap_or_default().max(THEN);
            stored["last_read_at"] = if unread { 0.0 } else { now }.into();
        }
    }
    match params["operation"].as_str() {
        Some("model") => {
            now["model"] = payload["model"].clone();
            // With no provider named it is the one of the default endpoint.
            now["provider"] = match payload["provider"].as_str() {
                Some(provider) if !provider.is_empty() => json!(provider),
                _ => json!("custom"),
            };
            if let Some(level) = payload.get("reasoning") {
                now["reasoning_effort"] = level.clone();
            }
        }
        Some("reasoning") => now["reasoning_effort"] = payload["effort"].clone(),
        _ => return,
    }
    // Its row in the listing names the new model too.
    if let Some(row) = state.sessions.iter_mut().find(|s| s["id"] == session) {
        row["model"] = now["model"].clone();
    }
    state.picked.insert(session.to_string(), now);
}

/// As `model.options` of a real gateway: with `explicit_only`, a provider that he did not set up
/// is left out. A test marks such a provider `ambient`.
fn model_options(state: &State, params: &Value) -> Value {
    let profile = params["profile"].as_str().unwrap_or_default();
    if params["picker_usage"] == true {
        let providers = state.picker_usage.get(profile).cloned();
        return json!({"providers": providers.unwrap_or_else(|| json!([]))});
    }
    let mut options = state.options.get(profile).cloned().unwrap_or_else(|| {
        json!({
            "providers": [{"slug": "custom", "name": "Custom",
                           "models": ["fake-model", "other-model"]}],
            "model": "fake-model",
            "provider": "custom",
        })
    });
    if params["explicit_only"] == true
        && let Some(providers) = options["providers"].as_array_mut()
    {
        providers.retain(|p| p["ambient"] != true);
    }
    options
}

/// The name under which `called` gives a transcription request.
pub const TRANSCRIBE: &str = "transcribe";
/// The name in `holding` under which the reads of one session by its id wait.
pub const READ_MARK: &str = "read mark";
/// The name in `holding` under which the listing of the sessions waits, as it was when asked for.
pub const LISTING: &str = "listing";

/// The names by which the calls of the two file routes are recorded.
pub const IMAGE_UPLOAD: &str = "image upload";
pub const READ_DATA_URL: &str = "read data url";
pub const STAT: &str = "stat";
pub const DOWNLOAD: &str = "download";
pub const PROXY: &str = "proxy";

/// What becomes of a download.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Sending {
    #[default]
    Whole,
    /// The connection ends in the middle.
    BreaksOff,
    /// Nothing comes after the middle.
    Stalls,
}
/// The name by which a search of the messages is recorded, and in `holding` waits, answering as
/// it was when asked for.
pub const SEARCH: &str = "search";

/// What the query of a request says.
fn query(head: &str) -> HashMap<String, String> {
    let target = head.split(' ').nth(1).unwrap_or_default();
    let query = target.split_once('?').map_or("", |(_, query)| query);
    let url = reqwest::Url::parse(&format!("http://gateway/?{query}"));
    url.map(|url| url.query_pairs().into_owned().collect())
        .unwrap_or_default()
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
        self.keep(&frame["params"]);
        self.events.send(Some(frame.to_string())).unwrap();
    }

    /// As the real gateway: a prompt is listed, and its session waits, before the event that
    /// brings it goes out. A core that reads the session again finds it.
    fn keep(&self, params: &Value) {
        let kind = params["type"].as_str().unwrap_or_default();
        let id = &params["payload"]["prompt_id"];
        let mut state = self.state.lock().unwrap();
        match kind {
            "approval.request" | "clarify.request" => {
                state.prompts.retain(|p| p["prompt_id"] != *id);
                state.prompts.push(params["payload"].clone());
                state.wait(params["session_id"].as_str().unwrap_or_default());
            }
            "approval.settled" | "clarify.settled" => state.forget(id),
            _ => {}
        }
    }

    pub fn event(&self, session_id: Option<&str>, kind: &str, payload: Value) {
        self.emit(&json!({
            "jsonrpc": "2.0",
            "method": "event",
            "params": {"type": kind, "session_id": session_id, "payload": payload},
        }));
    }

    /// Asks the clients something, as the real gateway does: a frame with an id of its own, which
    /// a client that comes later finds in `session.resume`.
    pub fn ask(&self, session_id: &str, id: &str, method: &str, mut params: Value) {
        params["session_id"] = json!(session_id);
        let mut frame = json!({"id": id, "method": method, "params": params});
        {
            let mut state = self.state.lock().unwrap();
            state.open_requests.push(frame.clone());
            state.wait(session_id);
        }
        frame["jsonrpc"] = json!("2.0");
        self.emit(&frame);
    }

    /// Asks with a prompt, which an event brings and `session.resume` repeats.
    pub fn prompt(&self, session_id: &str, prompt: Value) {
        let kind = format!("{}.request", prompt["kind"].as_str().unwrap());
        {
            let mut state = self.state.lock().unwrap();
            state.prompts.push(prompt.clone());
            state.wait(session_id);
        }
        self.event(Some(session_id), &kind, prompt);
    }

    /// Another client answered the prompt.
    pub fn settle(&self, session_id: &str, id: &str) {
        let mut state = self.state.lock().unwrap();
        let at = state.prompts.iter().position(|p| p["prompt_id"] == id);
        let prompt = state.prompts.remove(at.unwrap());
        drop(state);
        let kind = format!("{}.settled", prompt["kind"].as_str().unwrap());
        self.event(Some(session_id), &kind, json!({"prompt_id": id}));
    }

    /// The gateway stops waiting for the answer to a request of its own.
    pub fn withdraw(&self, session_id: &str, id: &str, method: &str) {
        let mut state = self.state.lock().unwrap();
        state.open_requests.retain(|open| open["id"] != id);
        drop(state);
        let payload = json!({"id": id, "method": method, "reason": "timeout"});
        self.event(Some(session_id), "request.cancel", payload);
    }

    /// Sends the answers that were held, and holds no more.
    pub fn release(&self) {
        let held = {
            let mut state = self.state.lock().unwrap();
            state.holding.clear();
            state.releases += 1;
            std::mem::take(&mut state.held)
        };
        for frame in held {
            self.events.send(Some(frame)).unwrap();
        }
    }

    /// Sends the answers that are held now, and goes on holding.
    pub fn let_go(&self, newest_first: bool) {
        let mut held = std::mem::take(&mut self.state.lock().unwrap().held);
        if newest_first {
            held.reverse();
        }
        for frame in held {
            self.events.send(Some(frame)).unwrap();
        }
    }

    /// Closes every connection.
    pub fn drop_clients(&self) {
        self.events.send(None).unwrap();
    }

    /// The calls that arrived since the last look, in order.
    pub fn arrived(&self) -> Vec<(String, Value)> {
        self.requests.try_iter().collect()
    }

    /// How many calls of a method arrived since the last look. Forgets all the calls.
    pub fn calls(&self, method: &str) -> usize {
        let arrived = self.arrived().into_iter();
        arrived.filter(|(name, _)| name == method).count()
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

    /// The names of the calls up to the next one of `method`, and what that one was given.
    pub fn calls_to(&self, method: &str) -> (Vec<String>, Value) {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut before = Vec::new();
        loop {
            let (name, params) = self
                .requests
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap_or_else(|_| panic!("{method} was never called"));
            if name == method {
                return (before, params);
            }
            before.push(name);
        }
    }

    /// Waits for `method` and returns all calls received before it, in order.
    pub fn called_until(&self, method: &str) -> Vec<(String, Value)> {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut seen = Vec::new();
        loop {
            let (name, params) = self
                .requests
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap_or_else(|_| panic!("{method} was never called"));
            if name == method {
                return seen;
            }
            seen.push((name, params));
        }
    }
}

/// Never comes back while the network passes nothing.
async fn hole(state: &Mutex<State>) {
    let hole = state.lock().unwrap().hole;
    if hole {
        std::future::pending::<()>().await;
    }
}

/// The same for a socket that is open.
async fn socket_hole(state: &Mutex<State>) {
    let hole = {
        let mut state = state.lock().unwrap();
        state.swallowed += u32::from(state.hole);
        state.hole
    };
    if hole {
        std::future::pending::<()>().await;
    }
}

/// Counts a greeted socket for as long as it is open.
struct Open(Arc<Mutex<State>>);

impl Open {
    fn new(state: Arc<Mutex<State>>) -> Self {
        state.lock().unwrap().open += 1;
        Self(state)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        self.0.lock().unwrap().open -= 1;
    }
}

async fn serve(
    stream: TcpStream,
    state: Arc<Mutex<State>>,
    seen: mpsc::Sender<(String, Value)>,
    events: broadcast::Receiver<Option<String>>,
) {
    let number = {
        let mut state = state.lock().unwrap();
        state.dials += 1;
        state.dials
    };
    if state.lock().unwrap().down {
        return;
    }
    hole(&state).await;
    let mut start = [0; 20];
    while stream.peek(&mut start).await.is_ok_and(|n| n < start.len()) {
        tokio::task::yield_now().await;
    }
    if start.starts_with(b"GET /api/ws") {
        socket(stream, state, seen, events, number).await;
    } else {
        let mut stream = stream;
        while http(&mut stream, &state, &seen, number).await {}
    }
}

/// The head and the body of one request.
async fn read_request(stream: &mut TcpStream) -> Option<(String, String)> {
    let mut request = Vec::new();
    let mut part = [0; 1024];
    loop {
        let text = String::from_utf8_lossy(&request);
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length = head.lines().find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().ok())?
            });
            if body.len() >= length.unwrap_or_default() {
                return Some((head.to_string(), body.to_string()));
            }
        }
        match stream.read(&mut part).await {
            Ok(n) if n > 0 => request.extend_from_slice(&part[..n]),
            _ => return None,
        }
    }
}

/// The native sign-in with a username and a password, as a real gateway answers it.
fn sign_in(state: &mut State, head: &str, body: &str) -> (&'static str, String, Value) {
    let line = head.lines().next().unwrap_or_default();
    let target = line.split(' ').nth(1).unwrap_or_default();
    let body: Value = serde_json::from_str(body).unwrap_or_default();
    let ok = |body| ("200 OK", String::new(), body);
    let refused = ("401 Unauthorized", String::new(), json!({}));
    if target.starts_with("/api/auth/providers") {
        ok(json!({"providers": [{"name": "basic", "supports_password": true}]}))
    } else if target.starts_with("/auth/native/authorize") {
        let challenge = target.split("code_challenge=").nth(1).unwrap_or_default();
        state.challenge = challenge.split('&').next().unwrap_or_default().to_string();
        let headers = format!("Location: /login\r\nSet-Cookie: {SIGN_IN_COOKIE}; Path=/\r\n");
        ("302 Found", headers, json!({}))
    } else if target == "/auth/password-login" {
        if state.busy {
            return ("429 Too Many Requests", String::new(), json!({}));
        }
        state.sign_ins += 1;
        let right = head.contains(SIGN_IN_COOKIE)
            && body["provider"] == "basic"
            && body["username"] == USERNAME
            && body["password"].as_str() == state.password.as_deref();
        if !right {
            return refused;
        }
        ok(json!({"ok": true, "next": format!("http://127.0.0.1:1/callback?code={CODE}")}))
    } else if target == "/auth/native/token" {
        let verifier = body["code_verifier"].as_str().unwrap_or_default();
        let hash = ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes());
        if body["code"] != CODE || URL_SAFE_NO_PAD.encode(hash) != state.challenge {
            return ("400 Bad Request", String::new(), json!({}));
        }
        let bearer = format!("bearer-{}", state.sign_ins);
        state.bearer = Some(bearer.clone());
        ok(json!({"access_token": bearer, "refresh_token": "refresh"}))
    } else {
        // `/api/auth/ws-ticket`
        if !bears(state, head) {
            return refused;
        }
        let ticket = format!("ticket-{}", state.sign_ins);
        state.ticket = Some(ticket.clone());
        ok(json!({"ticket": ticket, "ttl_seconds": 30}))
    }
}

/// Whether the request carries what the gateway takes now.
fn bears(state: &State, head: &str) -> bool {
    let taken = match &state.password {
        None => Some(TOKEN),
        Some(_) => state.bearer.as_deref(),
    };
    let head = head.to_ascii_lowercase();
    taken.is_some_and(|taken| head.contains(&format!("authorization: bearer {taken}")))
}

/// Answers one request of the connection numbered `number`, and says whether it stays open.
async fn http(
    stream: &mut TcpStream,
    state: &Mutex<State>,
    seen: &mpsc::Sender<(String, Value)>,
    number: u32,
) -> bool {
    let Some((head, sent)) = read_request(stream).await else {
        return false;
    };
    let request = head.to_ascii_lowercase();
    // Set for a transcription that is held: it answers at the next release.
    let mut slow = None;
    // The content of a file, and what becomes of its sending.
    let mut raw: Option<(Vec<u8>, Sending)> = None;
    let mut keeps_alive = false;
    let (status, headers, body) = {
        let mut state = state.lock().unwrap();
        state.seen.push(request.clone());
        state.rest_over.push(number);
        keeps_alive |= state.keeps_alive;
        let line = request.lines().next().unwrap_or_default();
        if line.contains("/auth/") {
            sign_in(&mut state, &head, &sent)
        } else if !bears(&state, &head) {
            ("401 Unauthorized", String::new(), json!({}))
        } else if state.refuses_host {
            ("400 Bad Request", String::new(), json!({}))
        } else if request.starts_with("get /api/profiles/sessions") {
            // As the real gateway does: the archived ones only when asked for.
            let all = request.contains("archived=include");
            let held = state.holding.iter().any(|held| held == LISTING);
            slow = held.then_some(state.releases);
            // Of all profiles, or of the one that is named, and of the sources that are named.
            let params = query(&head);
            let profile = params.get("profile").map_or("", String::as_str);
            let sources = params.get("sources").map(|sources| sources.split(','));
            let sources: Option<Vec<&str>> = sources.map(Iterator::collect);
            let mut listed: Vec<&Value> = state
                .sessions
                .iter()
                .filter(|s| all || s["archived"] != true)
                .filter(|s| profile == "all" || s["profile"] == profile)
                .filter(|s| {
                    let named = sources.as_ref();
                    named.is_none_or(|named| named.iter().any(|one| s["source"] == *one))
                })
                .collect();
            // The latest activity first, one page of it, and the pinned ones that come after it.
            let active = |s: &Value| s["last_active"].as_f64().unwrap_or_default();
            listed.sort_by(|a, b| active(b).total_cmp(&active(a)));
            let number = |name| params.get(name).and_then(|n| n.parse::<usize>().ok());
            let limit = number("limit").unwrap_or(20).min(500);
            let offset = number("offset").unwrap_or_default();
            let page: Vec<&Value> = (listed.into_iter().enumerate())
                .filter(|(n, s)| *n >= offset && (*n < offset + limit || s["pinned"] == true))
                .map(|(_, s)| s)
                .collect();
            let listing = json!({"sessions": page});
            if let Some((pages, sessions)) = state.becomes.take() {
                if pages > 1 {
                    state.becomes = Some((pages - 1, sessions));
                } else {
                    state.sessions = sessions;
                }
            }
            // As the real gateway does: a tag of the content, and nothing when it is held.
            let mut tag = DefaultHasher::new();
            listing.to_string().hash(&mut tag);
            let tag = format!("\"{:x}\"", tag.finish());
            let header = format!("ETag: {tag}\r\n");
            if request.contains(&format!("if-none-match: {tag}")) {
                state.unchanged += 1;
                ("304 Not Modified", header, Value::Null)
            } else {
                ("200 OK", header, listing)
            }
        } else if request.starts_with("get /api/sessions/search") {
            let params = query(&head);
            let _ = seen.send((SEARCH.to_string(), json!(params)));
            let held = state.holding.iter().any(|held| held == SEARCH);
            slow = held.then_some(state.releases);
            let profile = params.get("profile").map(String::as_str);
            match profile.map(|profile| state.said.get(profile)) {
                // As the real gateway: without a profile it searches the default one.
                None => ("404 Not Found", String::new(), json!({})),
                Some(Some(Value::Null)) => ("500 Internal Server Error", String::new(), json!({})),
                Some(rows) => {
                    let rows = rows.cloned().unwrap_or_else(|| json!([]));
                    ("200 OK", String::new(), json!({"results": rows}))
                }
            }
        } else if let Some(one) = request.strip_prefix("get /api/sessions/") {
            // One session by its id, the hidden ones too.
            let id = one.split('?').next().unwrap_or_default();
            let held = state.holding.iter().any(|held| held == READ_MARK);
            slow = held.then_some(state.releases);
            match state.sessions.iter().find(|s| s["id"] == id) {
                Some(session) => ("200 OK", String::new(), session.clone()),
                None => ("404 Not Found", String::new(), json!({})),
            }
        } else if request.starts_with("post /api/chat/image-upload") {
            let target = head.split(' ').nth(1).unwrap_or_default();
            let mut params: Value = serde_json::from_str(&sent).unwrap_or_default();
            params["profile"] = target.split("profile=").nth(1).into();
            let _ = seen.send((IMAGE_UPLOAD.to_string(), params.clone()));
            upload(&mut state, &params)
        } else if request.starts_with("get /api/analytics/models") {
            let profile = request.split("profile=").nth(1).unwrap_or_default();
            let profile = profile.split([' ', '&']).next().unwrap_or_default();
            let rows = state
                .used
                .get(profile)
                .cloned()
                .unwrap_or_else(|| json!([]));
            ("200 OK", String::new(), json!({"models": rows}))
        } else if request.starts_with("get /api/fs/") {
            let (status, body, bytes) = file(&state, &head, seen);
            if bytes.is_some() && state.holding.iter().any(|held| held == DOWNLOAD) {
                slow = Some(state.releases);
            }
            raw = bytes;
            (status, String::new(), body)
        } else if request.starts_with("get /api/media/proxy") {
            let params = query(&head);
            let _ = seen.send((PROXY.to_string(), json!(params)));
            match params.get("url").and_then(|url| state.files.get(url)) {
                Some(data) => ("200 OK", String::new(), json!({"data_url": data})),
                None => ("502 Bad Gateway", String::new(), json!({})),
            }
        } else if request.starts_with("post /api/audio/transcribe") {
            let target = head.split(' ').nth(1).unwrap_or_default();
            let mut params: Value = serde_json::from_str(&sent).unwrap_or_default();
            params["profile"] = target.split("profile=").nth(1).into();
            let _ = seen.send((TRANSCRIBE.to_string(), params));
            let held = state.holding.iter().any(|held| held == TRANSCRIBE);
            slow = held.then_some(state.releases);
            match &state.transcript {
                Some(text) => {
                    let body = json!({"ok": true, "transcript": text, "provider": "command"});
                    ("200 OK", String::new(), body)
                }
                None => (
                    "400 Bad Request",
                    String::new(),
                    json!({"detail": "disabled"}),
                ),
            }
        } else {
            // The tree of one profile: its own projects, as the gateway reads them.
            let target = head.split(' ').nth(1).unwrap_or_default();
            let profile = target.split("profile=").nth(1);
            match &state.projects {
                Some(projects) => {
                    let own: Vec<&Value> = projects
                        .iter()
                        .filter(|p| profile.is_none_or(|name| p["profile"] == name))
                        .collect();
                    ("200 OK", String::new(), json!({"projects": own}))
                }
                None => ("500 Internal Server Error", String::new(), json!({})),
            }
        }
    };
    if let Some(releases) = slow {
        while state.lock().unwrap().releases == releases {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
    if let Some((bytes, sending)) = raw {
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            bytes.len()
        );
        let sent = match sending {
            Sending::Whole => &bytes[..],
            Sending::BreaksOff | Sending::Stalls => &bytes[..bytes.len() / 2],
        };
        let _ = stream.write_all(head.as_bytes()).await;
        let _ = stream.write_all(sent).await;
        if sending == Sending::Stalls {
            // Until the other end hangs up.
            let _ = stream.read(&mut [0; 1]).await;
            state.lock().unwrap().hung_up += 1;
        }
        return false;
    }
    // An answer that says "not changed" has no body.
    let body = match body {
        Value::Null if status.starts_with("304") => String::new(),
        body => body.to_string(),
    };
    let connection = if keeps_alive { "keep-alive" } else { "close" };
    let response = format!(
        "HTTP/1.1 {status}\r\n{headers}Content-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: {connection}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await.is_ok() && keeps_alive
}

/// As the file routes of a real gateway: each by the path, a secret refused, a name that it does
/// not have not found. The content goes as it is with a download, else within JSON.
fn file(
    state: &State,
    head: &str,
    seen: &mpsc::Sender<(String, Value)>,
) -> (&'static str, Value, Option<(Vec<u8>, Sending)>) {
    let params = query(head);
    let route = head.split(['?', ' ']).nth(1).unwrap_or_default();
    let name = match route {
        "/api/fs/stat" => STAT,
        "/api/fs/download" => DOWNLOAD,
        _ => READ_DATA_URL,
    };
    let _ = seen.send((name.to_string(), json!(params)));
    let path = params.get("path").map(String::as_str).unwrap_or_default();
    if state.refusals.contains_key(name) {
        return ("500 Internal Server Error", json!({}), None);
    }
    if path.ends_with("/.env") {
        return ("403 Forbidden", json!({}), None);
    }
    let Some(data) = state.files.get(path) else {
        return ("404 Not Found", json!({}), None);
    };
    let (_, encoded) = data.split_once(',').unwrap();
    let bytes = STANDARD.decode(encoded).unwrap();
    match name {
        STAT => ("200 OK", json!({"path": path, "size": bytes.len()}), None),
        DOWNLOAD => ("200 OK", Value::Null, Some((bytes, state.sending))),
        _ => ("200 OK", json!({"dataUrl": data}), None),
    }
}

/// As the image upload of a real gateway: it keeps the picture under a name of its own.
fn upload(state: &mut State, params: &Value) -> (&'static str, String, Value) {
    if let Some(reason) = state.refusals.get(IMAGE_UPLOAD) {
        return ("400 Bad Request", String::new(), json!({"detail": reason}));
    }
    let name = params["filename"].as_str().unwrap_or_default();
    let path = kept_picture(name);
    let data = params["data_url"].as_str().unwrap_or_default().to_string();
    state.files.insert(path.clone(), data);
    let body = json!({"ok": true, "path": path, "name": name, "mime_type": "image/png"});
    ("200 OK", String::new(), body)
}

/// As `file.attach` of a real gateway: the file is kept, and a message refers to it by `ref_text`.
fn attached(params: &Value) -> Value {
    let name = params["name"].as_str().unwrap_or_default();
    let path = format!("/cache/documents/{name}");
    let written = if name.contains(' ') {
        format!("`{path}`")
    } else {
        path.clone()
    };
    json!({"attached": true, "name": name, "path": path, "ref_path": path,
        "ref_text": format!("@file:{written}")})
}

/// Where the fake gateway keeps a picture of that name.
pub fn kept_picture(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let stem = stem.replace(' ', "_");
    format!("/cache/images/dashboard_20261230_120000_0a1b2c3d_{stem}.png")
}

/// As the real gateway does, newest first: at most `limit` rows, oldest first among them, and a
/// cursor to the ones before them. A read without a cursor replaces what was read before.
fn page(rows: Option<&Value>, params: &Value) -> Value {
    let all = rows.and_then(Value::as_array).cloned().unwrap_or_default();
    let cursor = params["cursor"].as_str().and_then(|c| c.parse().ok());
    let end = cursor.unwrap_or(all.len()).min(all.len());
    let limit = params["limit"].as_u64().unwrap_or(100) as usize;
    let start = end.saturating_sub(limit);
    json!({
        "session_id": params["session_id"],
        "reset": cursor.is_none(),
        "rows": all[start..end],
        "next_cursor": (start > 0).then(|| start.to_string()),
    })
}

/// The sessions of a profile that something runs for, attached or not.
fn at_work(state: &State, params: &Value) -> Vec<Value> {
    let of_profile = |id: &str| {
        let mut sessions = state.sessions.iter();
        sessions.any(|s| s["id"] == id && s["profile"] == params["profile"])
    };
    let running = state.subagents.iter().filter(|(id, _)| of_profile(id));
    running
        .map(|(id, subagents)| {
            json!({"session_id": id, "subagents": subagents.len(), "background": 1})
        })
        .collect()
}

fn answer(state: &State, method: &str, params: &Value) -> Value {
    let session = params["session_id"].as_str().unwrap_or_default();
    if let Some(answer) = state.answers.get(method) {
        return answer.clone();
    }
    match method {
        "profiles.list" => json!({"profiles": state.profiles}),
        "profiles.get_asset" => {
            match state
                .pictures
                .get(params["name"].as_str().unwrap_or_default())
            {
                Some(data) => json!({"found": true, "data": data}),
                None => json!({"found": false}),
            }
        }
        "session.active_list" => {
            let profile = params["profile"].as_str().unwrap_or_default();
            json!({"sessions": state.active.get(profile).cloned().unwrap_or_default()})
        }
        "session.resume" => json!({
            "session_id": session,
            "prompts": state.prompts,
            "open_requests": state.open_requests,
            "pending_connection": state.pending_connection,
            "revision": 1,
            "execution_generation": 1,
            "info": runs(state, session),
        }),
        "connection.respond" => json!({"status": "ok", "settled": false}),
        "model.options" => model_options(state, params),
        "config.get" => config(state, params),
        "session.create" => json!({
            "session_id": NEW_SESSION,
            "stored_session_id": NEW_SESSION,
            "execution_generation": 0,
            "info": {"model": "fake-model"},
        }),
        "session.transcript" => match params["subagent_id"].as_str() {
            Some(subagent) => state
                .told
                .get(subagent)
                .cloned()
                .unwrap_or_else(|| json!({"available": false, "rows": []})),
            None => page(state.rows.get(session), params),
        },
        "subagent.list" => {
            json!({"subagents": state.subagents.get(session).cloned().unwrap_or_default()})
        }
        "subagent.roster" => json!({"sessions": at_work(state, params)}),
        "file.attach" => attached(params),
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
    number: u32,
) {
    let slow = state.lock().unwrap().slow;
    tokio::time::sleep(slow).await;
    let path = Arc::new(Mutex::new(String::new()));
    let asked = path.clone();
    let (refuses_host, gated, ticket) = {
        let mut state = state.lock().unwrap();
        let gated = state.password.is_some();
        (state.refuses_host, gated, state.ticket.take())
    };
    // As the real gateway does: with a token it selects no subprotocol, whatever was offered;
    // with a ticket, which is good once, it selects the protocol of the gateway.
    #[allow(clippy::result_large_err)]
    let greet = move |request: &Request, mut response: Response| {
        let uri = request.uri().to_string();
        let offered = request
            .headers()
            .get(PROTOCOLS)
            .and_then(|v| v.to_str().ok());
        let signed_in = match ticket {
            _ if !gated => uri.ends_with(&format!("token={TOKEN}")),
            Some(ticket) => offered.is_some_and(|offered| {
                let ticket = format!("hermes-gateway-ticket.{ticket}");
                offered.split(',').any(|one| one.trim() == ticket)
            }),
            None => false,
        };
        *asked.lock().unwrap() = uri;
        // As the real gateway does: the one answer for a bad token and for a bad host.
        if refuses_host || !signed_in {
            let mut refused = ErrorResponse::new(None);
            *refused.status_mut() = StatusCode::FORBIDDEN;
            return Err(refused);
        }
        if gated {
            let protocol = HeaderValue::from_static("hermes-gateway-v1");
            response.headers_mut().insert(PROTOCOLS, protocol);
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
    let _open = Open::new(state.clone());
    loop {
        tokio::select! {
            message = socket.next() => {
                socket_hole(&state).await;
                let Some(Ok(message)) = message else { return };
                let Message::Text(text) = message else { continue };
                let frame: Value = serde_json::from_str(&text).unwrap();
                if frame.get("method").is_none() {
                    let id = &frame["id"];
                    state.lock().unwrap().open_requests.retain(|open| open["id"] != *id);
                    let _ = seen.send((ANSWER.to_string(), frame));
                    continue;
                }
                let method = frame["method"].as_str().unwrap_or_default().to_string();
                state.lock().unwrap().options_asked += u32::from(method == "model.options");
                if method == "session.resume" {
                    let session = frame["params"]["session_id"].as_str().unwrap_or_default();
                    state.lock().unwrap().resumed.push((number, session.to_string()));
                }
                if method == "approval.respond" || method == "clarify.respond" {
                    state.lock().unwrap().forget(&frame["params"]["prompt_id"]);
                }
                let result = answer(&state.lock().unwrap(), &method, &frame["params"]);
                let unanswered = state.lock().unwrap().unanswered.contains(&method);
                let _ = seen.send((method, frame["params"].clone()));
                if unanswered {
                    continue;
                }
                let refusal = {
                    let refusals = &state.lock().unwrap().refusals;
                    let method = frame["method"].as_str().unwrap_or_default();
                    // One operation of a method can be refused alone, as `method/operation`.
                    let one = format!("{method}/{}", frame["params"]["operation"].as_str().unwrap_or_default());
                    refusals.get(method).or_else(|| refusals.get(&one)).cloned()
                };
                if refusal.is_none() && frame["method"] == "config.set" {
                    set_config(&mut state.lock().unwrap(), &frame["params"]);
                }
                // A mutation that names an old revision is told the present one.
                let moved = frame["method"] == "session.mutate"
                    && state.lock().unwrap().revision.is_some_and(|r| frame["params"]["expected_revision"] != r);
                let mut result = result;
                if refusal.is_none() && !moved && frame["method"] == "session.mutate" {
                    let mut state = state.lock().unwrap();
                    match guarded(&state, &frame["params"]) {
                        _ if state.deferring => result = json!({"status": "deferred"}),
                        Some(question) => result = question,
                        None => {
                            pick(&mut state, &frame["params"]);
                            // A taken write moves the session on, and is answered where to.
                            if let Some(revision) = state.revision.as_mut() {
                                *revision += 1;
                                result = json!({"revision": *revision, "execution_generation": 9});
                            }
                        }
                    }
                }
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
                    if state.holding.iter().any(|held| frame["method"] == held.as_str()) {
                        state.held.push(response);
                        continue;
                    }
                }
                if socket.send(Message::text(response)).await.is_err() {
                    return;
                }
            }
            event = events.recv() => {
                socket_hole(&state).await;
                let Ok(Some(event)) = event else { return };
                if socket.send(Message::text(event)).await.is_err() {
                    return;
                }
            }
        }
    }
}
