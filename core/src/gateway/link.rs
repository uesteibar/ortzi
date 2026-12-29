//! One connection to a gateway: JSON-RPC over a WebSocket, and REST beside it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use reqwest::Url;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::{Error as SocketError, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use super::wire::{EVENT, Event, Frame, Method, RpcError};

const SOCKET_PATH: &str = "api/ws";
const TOKEN_PARAMETER: &str = "token";
const TIMEOUT: Duration = Duration::from_secs(30);
const CLOSE_STARTING: u16 = 4513;
const CLOSE_UNAUTHORIZED: u16 = 4401;
/// The host or the origin of the request is not one that the gateway allows.
const CLOSE_ADDRESS: u16 = 4403;
/// A small REST call, to learn why the socket was refused.
const PROBE_PATH: &str = "api/profiles/sessions?limit=1";

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
type Waiting = Arc<Mutex<Option<HashMap<u64, oneshot::Sender<Result<Value, LinkError>>>>>>;

/// Why a connection or a call failed. It never carries the address or the token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LinkError {
    Unreachable,
    /// The gateway is up and not ready yet.
    Starting,
    /// The token is not taken.
    Unauthorized,
    /// The gateway does not take requests for the name that the address has.
    Address,
    /// The gateway answered with something else than asked for.
    Failed,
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

/// Where the gateway is, and the token for it.
#[derive(Clone)]
pub(crate) struct Address {
    base: Url,
    token: String,
}

impl Address {
    pub fn parse(url: &str, token: &str) -> Option<Self> {
        let mut base = Url::parse(url).ok()?;
        if !matches!(base.scheme(), "http" | "https") || base.host().is_none() || token.is_empty() {
            return None;
        }
        // So that joined paths stay under a gateway that is served below a path.
        if !base.path().ends_with('/') {
            base.set_path(&format!("{}/", base.path()));
        }
        Some(Self {
            base,
            token: token.to_string(),
        })
    }

    /// Scheme, host and port: what may be shown.
    pub fn shown(&self) -> String {
        self.base.origin().ascii_serialization()
    }

    fn socket_url(&self) -> String {
        let mut url = self.base.join(SOCKET_PATH).expect("a fixed path");
        let scheme = if url.scheme() == "https" { "wss" } else { "ws" };
        url.set_scheme(scheme).expect("a WebSocket scheme");
        url.query_pairs_mut()
            .append_pair(TOKEN_PARAMETER, &self.token);
        url.into()
    }
}

/// The REST side.
#[derive(Clone)]
pub(crate) struct Rest {
    client: reqwest::Client,
    address: Address,
}

impl Rest {
    pub fn new(address: Address) -> Self {
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(TIMEOUT)
            .build()
            .expect("an HTTP client");
        Self { client, address }
    }

    async fn ask(&self, path: &str) -> Result<reqwest::Response, LinkError> {
        let url = self
            .address
            .base
            .join(path)
            .map_err(|_| LinkError::Failed)?;
        self.client
            .get(url)
            .bearer_auth(&self.address.token)
            .send()
            .await
            .map_err(|_| LinkError::Unreachable)
    }

    /// Why the socket was refused. It says only that it was; REST says more.
    async fn why_refused(&self) -> LinkError {
        match self.ask(PROBE_PATH).await {
            Ok(response) => match response.status().as_u16() {
                400 => LinkError::Address,
                401 | 403 => LinkError::Unauthorized,
                200..300 => LinkError::Refused("socket".to_string()),
                _ => LinkError::Unreachable,
            },
            Err(error) => error,
        }
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, LinkError> {
        let response = self.ask(path).await?;
        if !response.status().is_success() {
            return Err(LinkError::Failed);
        }
        let body = response.bytes().await.map_err(|_| LinkError::Failed)?;
        serde_json::from_slice(&body).map_err(|_| LinkError::Failed)
    }
}

/// Calls methods of a connected gateway. Cheap to clone.
#[derive(Clone)]
pub(crate) struct Rpc {
    frames: mpsc::UnboundedSender<String>,
    waiting: Waiting,
    next_id: Arc<AtomicU64>,
}

impl Rpc {
    pub async fn call<T: DeserializeOwned>(
        &self,
        method: Method,
        params: Value,
    ) -> Result<T, LinkError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (answer, response) = oneshot::channel();
        self.waiting
            .lock()
            .expect("the waiting calls")
            .as_mut()
            .ok_or(LinkError::Unreachable)?
            .insert(id, answer);
        self.frames
            .send(request(id, method, params))
            .map_err(|_| LinkError::Unreachable)?;
        let value = timeout(TIMEOUT, response)
            .await
            .map_err(|_| LinkError::Failed)?
            .map_err(|_| LinkError::Unreachable)??;
        serde_json::from_value(value).map_err(|_| LinkError::Failed)
    }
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

async fn open(address: &Address) -> Result<Socket, LinkError> {
    // No subprotocol: with a token the gateway selects none, and the client library then
    // rejects a handshake that offered one.
    let url = address.socket_url();
    let mut socket = match connect_async(url).await {
        Ok((socket, _)) => socket,
        Err(SocketError::Http(response))
            if matches!(response.status().as_u16(), 400 | 401 | 403) =>
        {
            return Err(Rest::new(address.clone()).why_refused().await);
        }
        Err(_) => return Err(LinkError::Unreachable),
    };
    // The gateway may ask the client things, such as a password for sudo. Declaring it keeps
    // those questions from failing; a later increment answers them.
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
    address: &Address,
    incoming: impl Fn(Incoming) -> bool + Send + 'static,
) -> Result<Rpc, LinkError> {
    let socket = timeout(TIMEOUT, open(address))
        .await
        .map_err(|_| LinkError::Unreachable)??;
    let (mut sink, mut stream) = socket.split();
    let (frames, mut outgoing) = mpsc::unbounded_channel::<String>();
    let waiting: Waiting = Arc::new(Mutex::new(Some(HashMap::new())));

    tokio::spawn(async move {
        while let Some(frame) = outgoing.recv().await {
            if sink.send(Message::text(frame)).await.is_err() {
                break;
            }
        }
    });
    let answers = waiting.clone();
    tokio::spawn(async move {
        while let Some(Ok(message)) = stream.next().await {
            let Message::Text(text) = message else {
                continue;
            };
            let Ok(frame) = serde_json::from_str::<Frame>(&text) else {
                continue;
            };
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
                        let _ = answer.send(result);
                    }
                }
                // A request of the gateway. It stays unanswered until Ortzi can ask him.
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
        next_id: Arc::new(AtomicU64::new(3)),
    })
}
