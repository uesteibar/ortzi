//! A shell as a test has one: it starts `ortzi serve`, speaks the seam to it, and applies the
//! patches to its snapshots. It lives as long as its core, so it sees each moment of a turn.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use ortzi_core::{
    BotRow, ConnectionState, Conversation, FoundMessages, Item, ItemBody, Mark, PageKind, Push,
    Roster, Subagent,
};
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::time::{Instant, timeout_at};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

pub const PATIENCE: Duration = Duration::from_secs(90);
/// How often a wait looks again when nothing arrives.
const LOOK: Duration = Duration::from_millis(200);

pub struct Shell {
    server: Child,
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    roster: Option<Roster>,
    conversations: HashMap<String, Conversation>,
    /// Every text of the status line of a conversation, in order, without repeats.
    said: HashMap<String, Vec<String>>,
    /// The last answer to a search of the messages.
    pub found: Option<FoundMessages>,
    asked: u64,
    answers: HashMap<u64, Value>,
    /// Set by a test that works in bot chats, where product rule 1 does not hold the roster still.
    pub bot_chats_work: bool,
}

impl Shell {
    /// A core of its own on the gateway at `url`, once it has the roster.
    pub async fn start(url: &str, token: &str) -> Self {
        Self::start_with(url, token, &[]).await
    }

    /// The same, with more that is said to `ortzi serve`.
    pub async fn start_with(url: &str, token: &str, more: &[&str]) -> Self {
        let mut server = Command::new(env!("CARGO_BIN_EXE_ortzi"))
            .args(["--gateway", url, "serve", "--port", "0"])
            .args(more)
            .env("ORTZI_TOKEN", token)
            .stdout(Stdio::piped())
            .spawn()
            .expect("the CLI runs");
        let mut line = String::new();
        BufReader::new(server.stdout.take().expect("a pipe"))
            .read_line(&mut line)
            .expect("the address");
        let address = line.split_whitespace().last().expect("the address");
        let (socket, _) = connect_async(address).await.expect("the bridge answers");
        let mut shell = Self {
            server,
            socket,
            roster: None,
            conversations: HashMap::new(),
            said: HashMap::new(),
            found: None,
            asked: 0,
            answers: HashMap::new(),
            bot_chats_work: false,
        };
        shell
            .until("the roster", |s| s.state() == Some(ConnectionState::Online))
            .await;
        shell
    }

    pub fn state(&self) -> Option<ConnectionState> {
        let connection = self.roster.as_ref()?.connection.as_ref()?;
        Some(connection.state)
    }

    pub fn roster(&self) -> &Roster {
        self.roster.as_ref().expect("a roster")
    }

    pub fn bot(&self, id: &str) -> &BotRow {
        let found = self.roster().bots.iter().find(|b| b.id == id);
        found.unwrap_or_else(|| panic!("no bot {id}"))
    }

    pub fn conversation(&self, id: &str) -> &Conversation {
        let found = self.conversations.get(id);
        found.unwrap_or_else(|| panic!("no snapshot of {id}"))
    }

    /// The items of a conversation, one line each.
    pub fn lines(&self, id: &str) -> Vec<String> {
        self.conversations.get(id).map(lines).unwrap_or_default()
    }

    /// Takes one message of the bridge, if one comes before `deadline`.
    async fn step(&mut self, deadline: Instant) {
        let Ok(message) = timeout_at(deadline, self.socket.next()).await else {
            return;
        };
        let message = message.expect("open").expect("a message");
        let message: Value = serde_json::from_str(message.to_text().expect("text")).expect("JSON");
        if let Some(id) = message["id"].as_u64() {
            self.answers.insert(id, message);
            return;
        }
        match serde_json::from_value::<Push>(message).expect("a push") {
            Push::Roster(roster) => {
                // Product rule 1: nothing in this test works in a bot chat.
                for bot in roster.bots.iter().filter(|_| !self.bot_chats_work) {
                    assert_eq!(bot.chat.mark, Mark::None, "the bot chat of {}", bot.id);
                    assert!(!bot.chat.unread, "the bot chat of {}", bot.id);
                }
                self.roster = Some(roster);
            }
            Push::Conversation(snapshot) => {
                let id = snapshot.id.clone();
                self.conversations.insert(id.clone(), snapshot);
                self.hear(&id);
            }
            Push::Patch(patch) => {
                let conversation = self.conversations.get_mut(&patch.conversation_id);
                let conversation = conversation.expect("a snapshot comes first");
                assert!(conversation.apply(&patch), "a patch does not fit");
                self.hear(&patch.conversation_id);
            }
            Push::ModelPrefsChanged(_) => {}
            Push::MessagesFound(found) => self.found = Some(found),
            Push::Notice(_) => {}
        }
    }

    fn hear(&mut self, id: &str) {
        let Some(status) = &self.conversation(id).status else {
            return;
        };
        let text = status.text.clone();
        let said = self.said.entry(id.to_string()).or_default();
        if said.last() != Some(&text) {
            said.push(text);
        }
    }

    pub fn said(&self, id: &str) -> &[String] {
        self.said.get(id).map(Vec::as_slice).unwrap_or_default()
    }

    /// Takes what the bridge says for this long.
    pub async fn listen(&mut self, how_long: Duration) {
        let deadline = Instant::now() + how_long;
        while Instant::now() < deadline {
            self.step(deadline).await;
        }
    }

    /// Reads until `ready` says so.
    pub async fn until(&mut self, what: &str, ready: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        while !ready(self) {
            assert!(
                Instant::now() < deadline,
                "never {what}: {:#?}",
                self.conversations.values().collect::<Vec<_>>()
            );
            self.step(deadline.min(Instant::now() + LOOK)).await;
        }
    }

    /// One request of the seam and its answer: the result, or the error.
    pub async fn ask(&mut self, method: &str, params: Value) -> Result<Value, Value> {
        self.asked += 1;
        let id = self.asked;
        let request = json!({"id": id, "method": method, "params": params});
        let request = Message::text(request.to_string());
        self.socket.send(request).await.expect("sent");
        self.until(method, |s| s.answers.contains_key(&id)).await;
        let answer = self.answers.remove(&id).expect("just seen");
        match answer.get("error") {
            Some(error) => Err(error.clone()),
            None => Ok(answer["result"].clone()),
        }
    }

    /// An intent on a conversation that the core must take.
    pub async fn intent(&mut self, method: &str, id: &str, mut params: Value) -> Value {
        params["conversationId"] = json!(id);
        let answer = self.ask(method, params).await;
        answer.unwrap_or_else(|error| panic!("{method}: {error}"))
    }

    pub async fn open(&mut self, id: &str) {
        self.intent("openConversation", id, json!({})).await;
        self.until("a snapshot", |s| s.conversations.contains_key(id))
            .await;
    }

    /// A new session with its first message. The snapshot is there when this returns.
    pub async fn new_session(&mut self, place: &Value, text: &str) -> String {
        let answer = self
            .ask("createSession", json!({"place": place, "text": text}))
            .await;
        let id = answer.unwrap_or_else(|error| panic!("createSession: {error}"));
        let id = id.as_str().expect("an id").to_string();
        self.until("a snapshot", |s| s.conversations.contains_key(&id))
            .await;
        id
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

/// `user:`, `steer:`, `reply:`, `replying:` while it streams, and `receipt:`.
pub fn lines(conversation: &Conversation) -> Vec<String> {
    let line = |body: &ItemBody| match body {
        ItemBody::User { text, steer, .. } => {
            let who = if *steer { "steer" } else { "user" };
            format!("{who}: {text}")
        }
        ItemBody::Reply {
            markdown,
            streaming,
            ..
        } => {
            let verb = if *streaming { "replying" } else { "reply" };
            format!("{verb}: {}", markdown.trim())
        }
        ItemBody::Receipt { text } => format!("receipt: {text}"),
        ItemBody::Failed { reason, said, .. } => format!("failed: {reason}: {said}"),
        ItemBody::Peer { from, markdown, .. } => format!("peer {from}: {markdown}"),
        ItemBody::Ran { command, line, .. } => format!("ran {command}: {line}"),
        ItemBody::Subagents { subagents, .. } => {
            let one = |s: &Subagent| format!("{} {:?}", s.goal, s.state);
            let all: Vec<String> = subagents.iter().map(one).collect();
            format!("subagents: {}", all.join(", "))
        }
        ItemBody::Worked { steps, .. } => format!("worked: {}", steps.len()),
        ItemBody::Page { page } => format!("page {}: {}", page_kind(&page.kind), page.label),
    };
    conversation.items.iter().map(|i| line(&i.body)).collect()
}

fn page_kind(kind: &PageKind) -> &'static str {
    match kind {
        PageKind::Html { .. } => "html",
        PageKind::File { .. } => "file",
        PageKind::Web { .. } => "web",
        PageKind::Local { .. } => "local",
    }
}

/// The items as a history tells them: its rows do not say when a step began, nor that it failed.
pub fn as_history(conversation: &Conversation) -> Vec<Item> {
    let mut items = conversation.items.clone();
    for item in &mut items {
        if let ItemBody::Worked { steps, .. } = &mut item.body {
            for step in steps {
                (step.started_ms, step.ended_ms, step.failed) = (None, None, false);
            }
        }
    }
    items
}

/// The turn is told to its end: no status, no request, and nothing streams.
pub fn over(conversation: &Conversation) -> bool {
    conversation.status.is_none()
        && !conversation.composer.turn_running
        && conversation.request.is_none()
        && !matches!(
            conversation.items.last().map(|i| &i.body),
            None | Some(ItemBody::Reply {
                streaming: true,
                ..
            })
        )
}
