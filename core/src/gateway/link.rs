//! One connection to a gateway: JSON-RPC over a WebSocket, and REST beside it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use futures_util::{SinkExt, StreamExt};
use reqwest::header::{CONTENT_TYPE, ETAG, IF_NONE_MATCH};
use reqwest::{Method as Verb, StatusCode, Url};
use ring::digest;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tokio::task::AbortHandle;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::handshake::client::Request;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::http::header::SEC_WEBSOCKET_PROTOCOL;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::{Bytes, Error as SocketError, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, client_async_tls};

use super::asked;
use super::auth::{self, SignIn};
use super::pulse::{Heard, Pulse};
use super::wire::{EVENT, Event, Frame, Method, RpcError};

const SOCKET_PATH: &str = "api/ws";
const TOKEN_PARAMETER: &str = "token";
const TICKET_PATH: &str = "api/auth/ws-ticket";
/// With a ticket, the gateway selects this subprotocol of the two that are offered.
const PROTOCOL: &str = "hermes-gateway-v1";
/// Followed by the ticket.
const TICKET_PROTOCOL: &str = "hermes-gateway-ticket.";
/// The JSON-RPC code with which a client says that it does not know a method.
const METHOD_NOT_FOUND: i32 = -32601;
pub(crate) const TIMEOUT: Duration = Duration::from_secs(30);
/// How long a connection for REST is held for the next call: less than the 5 seconds after which
/// a stock gateway ends it, so that no call goes out on one that a changed network left dead.
const HELD: Duration = Duration::from_secs(4);
const CLOSE_STARTING: u16 = 4513;
const CLOSE_UNAUTHORIZED: u16 = 4401;
/// The host or the origin of the request is not one that the gateway allows.
const CLOSE_ADDRESS: u16 = 4403;
/// A small REST call, to learn why the socket was refused.
const PROBE_PATH: &str = "api/profiles/sessions?limit=1";

type Socket = WebSocketStream<MaybeTlsStream<Heard<TcpStream>>>;
type Waiting = Arc<Mutex<Option<HashMap<u64, oneshot::Sender<Answer>>>>>;

/// What came back for a call, and what it took to read, for the log.
struct Answer {
    result: Result<Value, LinkError>,
    bytes: usize,
    parsed_in: Duration,
}

/// Why a connection or a call failed. It never carries the address or a credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LinkError {
    Unreachable,
    /// The gateway is up and not ready yet.
    Starting,
    /// The token, or the username and the password, are not taken.
    Unauthorized,
    /// The gateway has no sign-in with a password.
    NoPassword,
    /// The gateway takes no sign-in for a while.
    Busy,
    /// The gateway does not take requests for the name that the address has.
    Address,
    /// The gateway answered with something else than asked for.
    Failed,
    /// No answer came in time. The gateway may have taken the call.
    Unanswered,
    /// The gateway refused the call, with this reason.
    Refused(String),
    /// The call named a state of the session that has passed. These are the present numbers.
    Moved {
        revision: u64,
        generation: u64,
    },
}

fn refusal(error: RpcError) -> LinkError {
    let number = |key: &str| error.data.as_ref().and_then(|data| data[key].as_u64());
    if let (Some(revision), Some(generation)) = (number("revision"), number("execution_generation"))
    {
        return LinkError::Moved {
            revision,
            generation,
        };
    }
    let reason = error.data.as_ref().and_then(|data| data["reason"].as_str());
    reason.map_or(LinkError::Failed, |r| LinkError::Refused(r.to_string()))
}

/// How a gateway is signed in to.
#[derive(Clone)]
pub(crate) enum Credential {
    Token(String),
    Password(Arc<SignIn>),
}

/// Where the gateway is, and what signs in to it.
#[derive(Clone)]
pub(crate) struct Address {
    base: Url,
    credential: Credential,
}

impl Address {
    pub fn parse(url: &str, credential: Credential) -> Option<Self> {
        let mut base = Url::parse(url).ok()?;
        if !matches!(base.scheme(), "http" | "https") || base.host().is_none() {
            return None;
        }
        // So that joined paths stay under a gateway that is served below a path.
        if !base.path().ends_with('/') {
            base.set_path(&format!("{}/", base.path()));
        }
        Some(Self { base, credential })
    }

    pub fn base(&self) -> &Url {
        &self.base
    }

    pub(crate) fn push_auth(&self) -> crate::push::PushAuth {
        match &self.credential {
            Credential::Token(token) => crate::push::PushAuth::Token(token.clone()),
            Credential::Password(sign_in) => crate::push::PushAuth::Password {
                base: self.base.clone(),
                sign_in: sign_in.clone(),
            },
        }
    }

    /// Scheme, host and port: what may be shown.
    pub fn shown(&self) -> String {
        self.base.origin().ascii_serialization()
    }

    pub fn by_password(&self) -> bool {
        matches!(self.credential, Credential::Password(_))
    }

    /// What tells this gateway and user from others, without naming either.
    pub fn identity(&self) -> String {
        let user = match &self.credential {
            Credential::Password(sign_in) => sign_in.username(),
            // A token has no user of its own.
            Credential::Token(_) => "",
        };
        let named = format!("{}\n{user}", self.base);
        let digest = digest::digest(&digest::SHA256, named.as_bytes());
        URL_SAFE_NO_PAD.encode(digest)
    }

    fn socket_url(&self) -> Url {
        let mut url = self.base.join(SOCKET_PATH).expect("a fixed path");
        let scheme = if url.scheme() == "https" { "wss" } else { "ws" };
        url.set_scheme(scheme).expect("a WebSocket scheme");
        url
    }
}

/// The REST side. The engine has one for its life, and its clones share the connections.
#[derive(Clone)]
pub(crate) struct Rest {
    client: reqwest::Client,
    address: Address,
    /// Path → the last answer of it that the gateway tagged, for `get_tagged`.
    tagged: Arc<Mutex<HashMap<String, Tagged>>>,
}

#[derive(Clone)]
struct Tagged {
    tag: HeaderValue,
    body: Arc<[u8]>,
}

impl Rest {
    pub fn new(address: Address) -> Self {
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(TIMEOUT)
            .pool_idle_timeout(HELD)
            .build()
            .expect("an HTTP client");
        Self {
            client,
            address,
            tagged: Arc::default(),
        }
    }

    pub fn address(&self) -> &Address {
        &self.address
    }

    /// A call with the bearer. A bearer that has ended is replaced, and the call made again.
    async fn ask(&self, method: Verb, path: &str) -> Result<reqwest::Response, LinkError> {
        self.call(method, self.url(path)?, None, None, TIMEOUT)
            .await
    }

    fn url(&self, path: &str) -> Result<Url, LinkError> {
        self.address.base.join(path).map_err(|_| LinkError::Failed)
    }

    /// `json` is the body, if the call has one. `held` is the tag of an answer that is held.
    async fn call(
        &self,
        method: Verb,
        url: Url,
        json: Option<String>,
        held: Option<&HeaderValue>,
        patience: Duration,
    ) -> Result<reqwest::Response, LinkError> {
        let send = async |bearer: &str| {
            let mut request = self.client.request(method.clone(), url.clone());
            request = request.timeout(patience);
            if let Some(tag) = held {
                request = request.header(IF_NONE_MATCH, tag.as_bytes());
            }
            if let Some(json) = &json {
                request = request.header(CONTENT_TYPE, auth::JSON).body(json.clone());
            }
            let request = request.bearer_auth(bearer).send().await;
            request.map_err(|error| match error.is_timeout() && !error.is_connect() {
                true => LinkError::Unanswered,
                false => LinkError::Unreachable,
            })
        };
        match &self.address.credential {
            Credential::Token(token) => send(token).await,
            Credential::Password(sign_in) => {
                let bearer = sign_in.bearer(&self.address.base).await?;
                let response = send(&bearer).await?;
                if response.status() != StatusCode::UNAUTHORIZED {
                    return Ok(response);
                }
                sign_in.forget(&bearer).await;
                let bearer = sign_in.bearer(&self.address.base).await?;
                let response = send(&bearer).await?;
                if response.status() == StatusCode::UNAUTHORIZED {
                    sign_in.hold_off(&bearer).await;
                }
                Ok(response)
            }
        }
    }

    /// A ticket for one socket. The gateway takes it once, for a short while.
    async fn ticket(&self) -> Result<String, LinkError> {
        #[derive(Deserialize)]
        struct Ticket {
            ticket: String,
        }
        let response = self.ask(Verb::POST, TICKET_PATH).await?;
        if response.status() == StatusCode::BAD_REQUEST {
            return Err(LinkError::Address);
        }
        auth::read::<Ticket>(response).await.map(|t| t.ticket)
    }

    /// Why the socket was refused. It says only that it was; REST says more.
    async fn why_refused(&self) -> LinkError {
        match self.ask(Verb::GET, PROBE_PATH).await {
            Ok(response) => match response.status().as_u16() {
                400 => LinkError::Address,
                // With a password, a refusal of it comes from signing in, not from here.
                401 | 403 if !self.address.by_password() => LinkError::Unauthorized,
                200..300 => LinkError::Refused("socket".to_string()),
                _ => LinkError::Unreachable,
            },
            Err(error) => error,
        }
    }

    /// The status of a GET, for a caller that asks only whether it is allowed.
    pub async fn status(&self, path: &str) -> Result<StatusCode, LinkError> {
        Ok(self.ask(Verb::GET, path).await?.status())
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, LinkError> {
        let asked = Instant::now();
        let body = auth::body(self.ask(Verb::GET, path).await?).await?;
        parsed(path, body.as_ref(), asked)
    }

    /// `get`, of an answer that the gateway tags: one that has not changed is not sent again,
    /// and the held one is read.
    pub async fn get_tagged<T: DeserializeOwned>(&self, path: &str) -> Result<T, LinkError> {
        let asked = Instant::now();
        let held = self.tagged.lock().expect("tags").get(path).cloned();
        let tag = held.as_ref().map(|held| &held.tag);
        let url = self.url(path)?;
        let response = self.call(Verb::GET, url, None, tag, TIMEOUT).await?;
        if let Some(held) = &held
            && response.status() == StatusCode::NOT_MODIFIED
        {
            return parsed(path, &held.body, asked);
        }
        let tag = response.headers().get(ETAG);
        let tag = tag.and_then(|tag| HeaderValue::from_bytes(tag.as_bytes()).ok());
        let body: Arc<[u8]> = auth::body(response).await?.as_ref().into();
        if let Some(tag) = tag {
            let answer = Tagged {
                tag,
                body: body.clone(),
            };
            let mut tagged = self.tagged.lock().expect("tags");
            tagged.insert(path.to_string(), answer);
        }
        parsed(path, &body, asked)
    }

    /// Reads `path`, which has no query of its own.
    pub async fn get_with<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<T, LinkError> {
        let mut url = self.url(path)?;
        url.query_pairs_mut().extend_pairs(query);
        auth::read(self.call(Verb::GET, url, None, None, TIMEOUT).await?).await
    }

    /// Reads `path` like `get_with`, for a caller that takes the answer as it is: its status, and
    /// its body bit by bit within `patience`.
    pub async fn open(
        &self,
        path: &str,
        query: &[(&str, &str)],
        patience: Duration,
    ) -> Result<reqwest::Response, LinkError> {
        let mut url = self.url(path)?;
        url.query_pairs_mut().extend_pairs(query);
        self.call(Verb::GET, url, None, None, patience).await
    }

    /// Posts JSON. `path` has no query of its own. A large body is given longer than `TIMEOUT`.
    pub async fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
        body: &Value,
        patience: Duration,
    ) -> Result<T, LinkError> {
        let mut url = self.url(path)?;
        url.query_pairs_mut().extend_pairs(query);
        let body = Some(body.to_string());
        auth::read(self.call(Verb::POST, url, body, None, patience).await?).await
    }
}

/// Reads the body of a GET. `asked` is when it was asked for.
fn parsed<T: DeserializeOwned>(path: &str, body: &[u8], asked: Instant) -> Result<T, LinkError> {
    let waited = asked.elapsed();
    let read = Instant::now();
    let answer = serde_json::from_slice(body).map_err(|_| LinkError::Failed);
    log::debug!(
        "gateway GET {}: waited {} ms, answer {} bytes, read in {} ms",
        path.split('?').next().unwrap_or_default(),
        waited.as_millis(),
        body.len(),
        read.elapsed().as_millis(),
    );
    answer
}

/// Calls methods of a connected gateway. Cheap to clone.
#[derive(Clone)]
pub(crate) struct Rpc {
    frames: mpsc::UnboundedSender<Message>,
    waiting: Waiting,
    pulse: Pulse,
    /// The tasks that hold the socket.
    tasks: Arc<[AbortHandle; 2]>,
    next_id: Arc<AtomicU64>,
}

impl Rpc {
    /// Asks for a sign of life, unless one is due already. The other end of the socket gives it
    /// whatever the gateway is at.
    pub fn check(&self) {
        if self.pulse.check() {
            let _ = self.frames.send(Message::Ping(Bytes::new()));
        }
    }

    /// Whether nothing at all has come for this long while something is due: `check` after a
    /// check, `silence` otherwise.
    pub fn is_dead(&self, silence: Duration, check: Duration) -> bool {
        self.pulse.is_silent(silence, check)
    }

    /// Ends the connection without waiting for the other side. Every call that waits fails, and
    /// `Incoming::Closed` does not come.
    pub fn close(&self) {
        for task in self.tasks.iter() {
            task.abort();
        }
        self.waiting.lock().expect("the waiting calls").take();
    }

    /// Answers a request of the gateway's own. The gateway does not say whether it took it.
    pub fn answer(&self, id: &str, result: Value) -> Result<(), LinkError> {
        self.frames
            .send(Message::text(response(id, result)))
            .map_err(|_| LinkError::Unreachable)
    }

    pub async fn call<T: DeserializeOwned>(
        &self,
        method: Method,
        params: Value,
    ) -> Result<T, LinkError> {
        self.call_within(method, params, TIMEOUT).await
    }

    /// As `call`, for a call that may take longer than the others.
    pub async fn call_within<T: DeserializeOwned>(
        &self,
        method: Method,
        params: Value,
        patience: Duration,
    ) -> Result<T, LinkError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (answer, response) = oneshot::channel();
        self.waiting
            .lock()
            .expect("the waiting calls")
            .as_mut()
            .ok_or(LinkError::Unreachable)?
            .insert(id, answer);
        self.pulse.expect();
        let asked = Instant::now();
        self.frames
            .send(Message::text(request(id, method, params)))
            .map_err(|_| LinkError::Unreachable)?;
        let Ok(answer) = timeout(patience, response).await else {
            // Nobody waits for it now: it is due no more.
            if let Some(waiting) = &mut *self.waiting.lock().expect("the waiting calls") {
                waiting.remove(&id);
            }
            return Err(LinkError::Unanswered);
        };
        let answer = answer.map_err(|_| LinkError::Unreachable)?;
        let waited = asked.elapsed().saturating_sub(answer.parsed_in);
        let read = Instant::now();
        let value = answer.result?;
        let decoded = serde_json::from_value(value).map_err(|_| LinkError::Failed);
        log::debug!(
            "gateway {}: waited {} ms, answer {} bytes, read in {} ms",
            method.name(),
            waited.as_millis(),
            answer.bytes,
            (answer.parsed_in + read.elapsed()).as_millis(),
        );
        decoded
    }
}

/// The answer to a request of the gateway's own.
fn response(id: &str, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

/// Says that this client has no such thing. The gateway then goes on waiting for the others.
fn decline(id: &str) -> String {
    let error = json!({"code": METHOD_NOT_FOUND, "message": "Method not found"});
    json!({"jsonrpc": "2.0", "id": id, "error": error}).to_string()
}

fn request(id: u64, method: Method, params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method.name(), "params": params}).to_string()
}

fn closed(frame: Option<CloseFrame>) -> LinkError {
    match frame.map(|f| u16::from(f.code)) {
        Some(CLOSE_STARTING) => LinkError::Starting,
        Some(CLOSE_UNAUTHORIZED) => LinkError::Unauthorized,
        Some(CLOSE_ADDRESS) => LinkError::Address,
        _ => LinkError::Unreachable,
    }
}

/// One call before the connection is split into its two tasks.
async fn greet(
    socket: &mut Socket,
    id: u64,
    method: Method,
    params: Value,
) -> Result<(), LinkError> {
    socket
        .send(Message::text(request(id, method, params)))
        .await
        .map_err(|_| LinkError::Unreachable)?;
    loop {
        match socket.next().await {
            Some(Ok(Message::Text(text))) => {
                let Ok(frame) = serde_json::from_str::<Frame>(&text) else {
                    continue;
                };
                if frame.method.is_some() || frame.id.as_ref().and_then(Value::as_u64) != Some(id) {
                    continue;
                }
                return match frame.error {
                    None => Ok(()),
                    Some(_) => Err(LinkError::Failed),
                };
            }
            Some(Ok(Message::Close(frame))) => return Err(closed(frame)),
            Some(Ok(_)) => {}
            Some(Err(_)) | None => return Err(LinkError::Unreachable),
        }
    }
}

/// As the library connects, over a stream that notes what passes.
async fn dial(url: &Url, request: Request, pulse: &Pulse) -> Result<Socket, SocketError> {
    let host = url.host_str().unwrap_or_default();
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let port = url.port_or_known_default().unwrap_or_default();
    let stream = TcpStream::connect((host, port)).await?;
    let (socket, _) = client_async_tls(request, Heard::new(stream, pulse.clone())).await?;
    Ok(socket)
}

async fn open(rest: &Rest, pulse: &Pulse) -> Result<Socket, LinkError> {
    let address = rest.address();
    let mut url = address.socket_url();
    let mut protocols = None;
    match &address.credential {
        // No subprotocol: with a token the gateway selects none, and the client library then
        // rejects a handshake that offered one.
        Credential::Token(token) => {
            url.query_pairs_mut().append_pair(TOKEN_PARAMETER, token);
        }
        Credential::Password(_) => {
            let ticket = rest.ticket().await?;
            protocols = Some(format!("{PROTOCOL}, {TICKET_PROTOCOL}{ticket}"));
        }
    }
    let mut request = url
        .as_str()
        .into_client_request()
        .map_err(|_| LinkError::Unreachable)?;
    if let Some(protocols) = protocols {
        let protocols = HeaderValue::from_str(&protocols).map_err(|_| LinkError::Failed)?;
        request
            .headers_mut()
            .insert(SEC_WEBSOCKET_PROTOCOL, protocols);
    }
    let mut socket = match dial(&url, request, pulse).await {
        Ok(socket) => socket,
        Err(SocketError::Http(response))
            if matches!(response.status().as_u16(), 400 | 401 | 403) =>
        {
            return Err(rest.why_refused().await);
        }
        Err(_) => return Err(LinkError::Unreachable),
    };
    // The gateway may ask the client things, such as a password for sudo.
    let capabilities = json!({"server_requests": true});
    greet(
        &mut socket,
        1,
        Method::Hello,
        json!({"capabilities": capabilities}),
    )
    .await?;
    let client = json!({"name": "ortzi", "version": env!("CARGO_PKG_VERSION"), "kind": "app"});
    greet(
        &mut socket,
        2,
        Method::Capabilities,
        json!({"server_requests": true, "client": client}),
    )
    .await?;
    Ok(socket)
}

/// What a connection hears.
#[derive(Debug)]
pub(crate) enum Incoming {
    Event(Event),
    Closed,
}

/// Connects and says hello. What the gateway says then goes to `incoming`, which answers
/// whether to go on. `Closed` is the last of it.
pub(crate) async fn connect(
    rest: &Rest,
    incoming: impl Fn(Incoming) -> bool + Send + 'static,
) -> Result<Rpc, LinkError> {
    let pulse = Pulse::default();
    let socket = timeout(TIMEOUT, open(rest, &pulse))
        .await
        .map_err(|_| LinkError::Unreachable)??;
    let (mut sink, mut stream) = socket.split();
    let (frames, mut outgoing) = mpsc::unbounded_channel::<Message>();
    let waiting: Waiting = Arc::new(Mutex::new(Some(HashMap::new())));

    let writer = tokio::spawn(async move {
        while let Some(frame) = outgoing.recv().await {
            if sink.send(frame).await.is_err() {
                break;
            }
        }
    });
    let answers = waiting.clone();
    let declining = frames.downgrade();
    let heard = pulse.clone();
    let reader = tokio::spawn(async move {
        loop {
            let answered = {
                let calls = answers.lock().expect("the waiting calls");
                calls.as_ref().is_none_or(HashMap::is_empty)
            };
            if answered {
                heard.nothing_due();
            }
            let Some(Ok(message)) = stream.next().await else {
                break;
            };
            let Message::Text(text) = message else {
                continue;
            };
            let received = Instant::now();
            let Ok(frame) = serde_json::from_str::<Frame>(&text) else {
                continue;
            };
            let parsed_in = received.elapsed();
            match (frame.method, frame.id) {
                (Some(method), None) if method == EVENT => {
                    let event = frame.params.and_then(|p| serde_json::from_value(p).ok());
                    if let Some(event) = event
                        && !incoming(Incoming::Event(event))
                    {
                        break;
                    }
                }
                (None, Some(id)) => {
                    let answer = id.as_u64().and_then(|id| {
                        let mut waiting = answers.lock().expect("the waiting calls");
                        waiting.as_mut()?.remove(&id)
                    });
                    if let Some(answer) = answer {
                        let result = match frame.error {
                            None => Ok(frame.result.unwrap_or_default()),
                            Some(error) => Err(refusal(error)),
                        };
                        let _ = answer.send(Answer {
                            result,
                            bytes: text.len(),
                            parsed_in,
                        });
                    }
                }
                (Some(method), Some(id)) => {
                    let Some(id) = id.as_str() else {
                        continue;
                    };
                    if asked::is_for_the_desktop_app(&method) {
                        if let Some(frames) = declining.upgrade() {
                            let _ = frames.send(Message::text(decline(id)));
                        }
                        continue;
                    }
                    let params = frame.params.unwrap_or_default();
                    let event = Event::of_request(id.to_string(), method, params);
                    if !incoming(Incoming::Event(event)) {
                        break;
                    }
                }
                _ => {}
            }
        }
        // Every call that waits fails, and no new one waits.
        answers.lock().expect("the waiting calls").take();
        incoming(Incoming::Closed);
    });

    Ok(Rpc {
        frames,
        waiting,
        pulse,
        tasks: Arc::new([writer.abort_handle(), reader.abort_handle()]),
        next_id: Arc::new(AtomicU64::new(3)),
    })
}
