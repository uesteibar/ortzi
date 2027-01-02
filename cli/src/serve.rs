//! The dev bridge: one core, any number of WebSocket clients. Every client gets the roster. It
//! gets snapshots and patches only for the conversations it opened.

use std::collections::{HashMap, HashSet};
use std::io;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use futures_util::{SinkExt, StreamExt};
use ortzi_core::bridge::Call;
use ortzi_core::keep::{self, FileOf, Kept, Played, Widgets};
use ortzi_core::locked::WidgetTheme;
use ortzi_core::{
    Conversation, ConversationPatch, CoreListener, FoundMessages, ModelPrefs, Notice, OrtziCore,
    OrtziError, Push, Roster,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::http::header::ORIGIN;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

/// A browser sends a message as one frame. It has room for the most files that one message may
/// have, as base64.
const LARGEST_REQUEST: usize = 192 * 1024 * 1024;

struct Client {
    outbox: UnboundedSender<String>,
    /// Conversations it asked for. `true` once it has their snapshot.
    open: HashMap<String, bool>,
}

/// The core's listener: sends each push to the clients it is for.
///
/// Its lock is never held while the core is called: the core calls back on the same thread.
#[derive(Default)]
struct Hub {
    clients: Mutex<HashMap<u64, Client>>,
    next_client: AtomicU64,
}

fn text(push: &Push) -> String {
    serde_json::to_string(push).expect("view models serialise")
}

impl Hub {
    fn clients(&self) -> MutexGuard<'_, HashMap<u64, Client>> {
        self.clients.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(&self, outbox: UnboundedSender<String>) -> u64 {
        let id = self.next_client.fetch_add(1, Ordering::Relaxed);
        let open = HashMap::new();
        self.clients().insert(id, Client { outbox, open });
        id
    }

    /// Marks that a client wants a conversation. Returns whether it already did.
    fn want(&self, client: u64, conversation_id: &str) -> bool {
        let mut clients = self.clients();
        let Some(client) = clients.get_mut(&client) else {
            return false;
        };
        let had = client.open.contains_key(conversation_id);
        client
            .open
            .entry(conversation_id.to_string())
            .or_insert(false);
        had
    }

    /// Removes a client's conversations. Returns those that no other client has open.
    fn release(&self, client: u64, conversation_ids: &HashSet<String>) -> Vec<String> {
        let mut clients = self.clients();
        if let Some(client) = clients.get_mut(&client) {
            client.open.retain(|id, _| !conversation_ids.contains(id));
        }
        conversation_ids
            .iter()
            .filter(|id| !clients.values().any(|c| c.open.contains_key(*id)))
            .cloned()
            .collect()
    }

    /// Forgets a client. Returns the conversations that no other client has open.
    fn remove(&self, client: u64) -> Vec<String> {
        let open: HashSet<String> = self
            .clients()
            .get(&client)
            .map(|c| c.open.keys().cloned().collect())
            .unwrap_or_default();
        let orphaned = self.release(client, &open);
        self.clients().remove(&client);
        orphaned
    }
}

impl CoreListener for Hub {
    fn roster_changed(&self, roster: Roster) {
        let message = text(&Push::Roster(roster));
        for client in self.clients().values() {
            let _ = client.outbox.send(message.clone());
        }
    }

    fn conversation_opened(&self, conversation: Conversation) {
        let id = conversation.id.clone();
        let message = text(&Push::Conversation(conversation));
        for client in self.clients().values_mut() {
            if let Some(has_snapshot) = client.open.get_mut(&id) {
                *has_snapshot = true;
                let _ = client.outbox.send(message.clone());
            }
        }
    }

    fn model_prefs_changed(&self, prefs: ModelPrefs) {
        let message = text(&Push::ModelPrefsChanged(prefs));
        for client in self.clients().values() {
            let _ = client.outbox.send(message.clone());
        }
    }

    fn messages_found(&self, found: FoundMessages) {
        let message = text(&Push::MessagesFound(found));
        for client in self.clients().values() {
            let _ = client.outbox.send(message.clone());
        }
    }

    fn notice_changed(&self, notice: Notice) {
        let message = text(&Push::Notice(notice));
        for client in self.clients().values() {
            let _ = client.outbox.send(message.clone());
        }
    }

    fn conversation_changed(&self, patch: ConversationPatch) {
        let id = patch.conversation_id.clone();
        let message = text(&Push::Patch(patch));
        for client in self.clients().values() {
            if client.open.get(&id) == Some(&true) {
                let _ = client.outbox.send(message.clone());
            }
        }
    }
}

fn run(
    core: &Arc<OrtziCore>,
    hub: &Hub,
    client: u64,
    request: &Value,
) -> Result<Value, OrtziError> {
    match Call::parse(request)? {
        Call::OpenConversation { conversation_id } => {
            let had = hub.want(client, &conversation_id);
            let result = core.open_conversation(conversation_id.clone());
            if result.is_err() && !had {
                hub.release(client, &HashSet::from([conversation_id]));
            }
            result.map(|()| Value::Null)
        }
        Call::CloseConversation { conversation_id } => {
            for id in hub.release(client, &HashSet::from([conversation_id])) {
                core.close_conversation(id)?;
            }
            Ok(Value::Null)
        }
        call @ Call::CreateSession { .. } => {
            let result = call.run(core)?;
            // The core opened it before the client could ask for it: send the snapshot again.
            if let Some(id) = result.as_str() {
                hub.want(client, id);
                core.open_conversation(id.to_string())?;
            }
            Ok(result)
        }
        call => call.run(core),
    }
}

/// What the desktop app does with the files of a message, for a page in a browser. Nothing opens
/// here: a file that would is got, and that is all.
struct Desk {
    kept: Kept,
    saved: PathBuf,
    played: Played,
    widgets: Widgets,
    /// Where the page asks for the bytes of a file that plays, and for a locked page.
    media: String,
}

/// What a page asks a bot's HTML for: the file and how to show it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WidgetOf {
    #[serde(flatten)]
    of: FileOf,
    theme: WidgetTheme,
    #[serde(default)]
    allowed: Vec<String>,
}

/// Where a locked page is served, on the port of the players.
const WIDGET_PATH: &str = "/w/";

/// The commands of the desktop app about files. They are not part of the seam.
#[derive(Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "camelCase")]
enum FileCall {
    #[serde(rename = "openFile")]
    Open(FileOf),
    #[serde(rename = "saveFile")]
    Save(FileOf),
    /// Gets a file that plays in the chat, and says where the page asks for its bytes.
    #[serde(rename = "mediaFile")]
    Media(FileOf),
    /// Gets a bot's HTML anew, locked, and says where a frame loads it.
    #[serde(rename = "widgetPage")]
    Widget(WidgetOf),
}

impl Desk {
    fn new(saved: Option<PathBuf>, media: String) -> Self {
        let own = std::env::temp_dir().join(format!("ortzi-serve-{}", std::process::id()));
        Self {
            kept: Kept::new(own.join("opened")),
            saved: saved.unwrap_or_else(|| own.join("saved")),
            played: Played::new(own.join("played")),
            widgets: Widgets::new(own.join("widgets")),
            media,
        }
    }

    fn run(&self, core: &OrtziCore, call: FileCall) -> Result<Value, OrtziError> {
        match call {
            FileCall::Open(of) => self.kept.get_to_open(core, &of)?,
            FileCall::Media(of) => {
                let token = self.played.get(core, &of)?;
                return Ok(json!({"url": format!("{}/{token}", self.media)}));
            }
            FileCall::Widget(asked) => {
                let shown = self
                    .widgets
                    .get(core, &asked.of, asked.theme, asked.allowed)?;
                let url = format!("{}{WIDGET_PATH}{}", self.media, shown.token);
                return Ok(json!({"url": url, "digest": shown.digest}));
            }
            FileCall::Save(of) => {
                let got = self.kept.get(core, &of)?;
                keep::put(&got, &self.saved).map_err(|error| OrtziError::Refused {
                    reason: error.to_string(),
                })?
            }
        };
        Ok(Value::Null)
    }
}

/// The response to one request, with the request's `id`.
fn respond(request: &Value, answer: Result<Value, OrtziError>) -> String {
    let id = &request["id"];
    let response = match answer {
        Ok(result) => json!({"id": id, "result": result}),
        Err(error) => json!({"id": id, "error": error}),
    };
    response.to_string()
}

/// The hosts of pages that this machine serves, a Tauri shell's included.
const LOCAL_HOSTS: [&str; 4] = ["localhost", "127.0.0.1", "[::1]", "tauri.localhost"];

/// Whether the `Origin` that a browser sent is a page of this machine.
fn is_local(origin: &str) -> bool {
    let Some((_, address)) = origin.split_once("://") else {
        return false;
    };
    let host = match address.rsplit_once(':') {
        // The last colon of `[::1]` is part of the host.
        Some((host, port)) if !port.ends_with(']') => host,
        _ => address,
    };
    LOCAL_HOSTS.contains(&host)
}

/// Refuses a browser that carries another page to the bridge. A client that names no origin is no
/// browser.
#[allow(clippy::result_large_err)]
fn greet(request: &Request, response: Response) -> Result<Response, ErrorResponse> {
    match request.headers().get(ORIGIN) {
        Some(origin) if !origin.to_str().is_ok_and(is_local) => {
            let mut refused = ErrorResponse::new(None);
            *refused.status_mut() = StatusCode::FORBIDDEN;
            Err(refused)
        }
        _ => Ok(response),
    }
}

async fn client(stream: TcpStream, core: Arc<OrtziCore>, hub: Arc<Hub>, desk: Arc<Desk>) {
    let limits = WebSocketConfig::default()
        .max_message_size(Some(LARGEST_REQUEST))
        .max_frame_size(Some(LARGEST_REQUEST));
    let accepted = tokio_tungstenite::accept_hdr_async_with_config(stream, greet, Some(limits));
    let Ok(socket) = accepted.await else {
        return;
    };
    let (mut sink, mut stream) = socket.split();
    let (outbox, mut inbox) = unbounded_channel::<String>();
    let id = hub.add(outbox.clone());
    let _ = outbox.send(text(&Push::Roster(core.roster())));

    let writer = tokio::spawn(async move {
        while let Some(message) = inbox.recv().await {
            if sink.send(Message::text(message)).await.is_err() {
                break;
            }
        }
    });

    while let Some(Ok(message)) = stream.next().await {
        if let Message::Text(message) = message {
            let request: Value = serde_json::from_str(&message).unwrap_or(Value::Null);
            if let Ok(call) = serde_json::from_value::<FileCall>(request.clone()) {
                let (core, desk, outbox) = (core.clone(), desk.clone(), outbox.clone());
                tokio::task::spawn_blocking(move || {
                    let _ = outbox.send(respond(&request, desk.run(&core, call)));
                });
                continue;
            }
            // The next call can end this one, or does not need it: it must not wait for it.
            if let Ok(call @ (Call::FindOlder { .. } | Call::Picture { .. })) =
                Call::parse(&request)
            {
                let (begun, outbox) = (call.begin(&core), outbox.clone());
                tokio::task::spawn_blocking(move || {
                    let _ = outbox.send(respond(&request, begun.finish()));
                });
                continue;
            }
            // An intent may wait for the gateway, a voice note for up to 30 seconds.
            let answer = tokio::task::block_in_place(|| run(&core, &hub, id, &request));
            let _ = outbox.send(respond(&request, answer));
        }
    }

    for conversation_id in hub.remove(id) {
        let _ = core.close_conversation(conversation_id);
    }
    writer.abort();
}

/// The longest head of a request for the bytes of a file.
const LONGEST_HEAD: usize = 8 * 1024;

/// Answers a player's request for a piece of a file that plays: `GET /<token>`, with a `Range`.
async fn media(mut stream: TcpStream, desk: Arc<Desk>) {
    let mut head = Vec::new();
    let mut buffer = [0u8; 1024];
    while !head.windows(4).any(|end| end == b"\r\n\r\n") && head.len() < LONGEST_HEAD {
        match stream.read(&mut buffer).await {
            Ok(0) | Err(_) => return,
            Ok(read) => head.extend_from_slice(&buffer[..read]),
        }
    }
    let head = String::from_utf8_lossy(&head);
    let mut lines = head.lines();
    let mut asked = lines.next().unwrap_or_default().split_whitespace();
    let (method, target) = (asked.next(), asked.next().unwrap_or_default());
    let range = lines.find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("range")
            .then(|| value.trim().to_string())
    });
    if let Some(token) = target.strip_prefix(WIDGET_PATH) {
        let page = desk.widgets.page(token).filter(|_| method == Some("GET"));
        let answer = match page {
            Some(page) => {
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\
                    Content-Length: {}\r\nContent-Security-Policy: {}\r\nPermissions-Policy: {}\r\n\
                    X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
                    X-DNS-Prefetch-Control: off\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                    page.html.len(),
                    page.policy,
                    page.permissions,
                );
                [head.into_bytes(), page.html.clone().into_bytes()].concat()
            }
            None => {
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
            }
        };
        let _ = stream.write_all(&answer).await;
        let _ = stream.shutdown().await;
        return;
    }
    let file = desk.played.file(target.trim_start_matches('/'));
    let piece = match (method, file) {
        (Some("GET"), Some((path, mime_type))) => tokio::task::spawn_blocking(move || {
            keep::piece_of(&path, range.as_deref()).map(|piece| (piece, mime_type))
        })
        .await
        .ok()
        .and_then(Result::ok),
        _ => None,
    };
    let answer = match piece {
        Some((piece, mime_type)) => {
            let mut head = format!(
                "HTTP/1.1 {} {}\r\nContent-Type: {mime_type}\r\nContent-Length: {}\r\n\
                Accept-Ranges: bytes\r\nCache-Control: no-store\r\nConnection: close\r\n",
                piece.status,
                if piece.status == 416 {
                    "Range Not Satisfiable"
                } else {
                    "OK"
                },
                piece.body.len(),
            );
            if let Some(range) = &piece.content_range {
                head.push_str(&format!("Content-Range: {range}\r\n"));
            }
            head.push_str("\r\n");
            [head.into_bytes(), piece.body].concat()
        }
        None => {
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
        }
    };
    let _ = stream.write_all(&answer).await;
    let _ = stream.shutdown().await;
}

/// Serves the core that `open` gives until the process ends.
pub async fn serve(
    port: u16,
    files: Option<PathBuf>,
    open: impl FnOnce(Arc<dyn CoreListener>) -> Result<Arc<OrtziCore>, String>,
) -> Result<(), String> {
    let io = |error: io::Error| error.to_string();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .await
        .map_err(io)?;
    let players = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .await
        .map_err(io)?;
    let hub = Arc::new(Hub::default());
    let core = open(hub.clone())?;
    let media_at = format!("http://{}", players.local_addr().map_err(io)?);
    let desk = Arc::new(Desk::new(files, media_at));
    let for_players = desk.clone();
    tokio::spawn(async move {
        while let Ok((stream, _)) = players.accept().await {
            tokio::spawn(media(stream, for_players.clone()));
        }
    });
    println!("listening on ws://{}", listener.local_addr().map_err(io)?);
    loop {
        let (stream, _) = listener.accept().await.map_err(io)?;
        tokio::spawn(client(stream, core.clone(), hub.clone(), desk.clone()));
    }
}
