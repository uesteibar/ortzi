//! The live proof: the real CLI and dev bridge against a rig gateway. `just core-rig-test` runs
//! it, and stops the rig also when a step fails.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use ortzi_core::{
    BotRow, Change, Conversation, ItemBody, Mark, ProjectRow, Push, Roster, SessionRow,
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

const PATIENCE: Duration = Duration::from_secs(90);

struct Rig {
    url: String,
    token: String,
    home: PathBuf,
}

impl Rig {
    /// Starts the rig that `just core-rig-test` names. A second call would print the same one.
    fn up() -> Self {
        let name = std::env::var("ORTZI_RIG").expect("run this with: just core-rig-test");
        let gateway_ref = std::env::var("ORTZI_RIG_REF").unwrap_or_default();
        let output = Command::new("just")
            .args(["rig-up", &name, &gateway_ref])
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
            .stderr(Stdio::inherit())
            .output()
            .expect("just runs");
        assert!(output.status.success(), "rig-up failed");
        // The line holds the rig's token: it never goes into a message.
        let line = String::from_utf8_lossy(&output.stdout);
        let line = line.lines().last().expect("rig-up printed nothing");
        let rig: Value = serde_json::from_str(line).expect("rig-up printed no JSON");
        let field = |value: &Value| value.as_str().expect("a field of the rig").to_string();
        println!("rig {name}: Hermes {} at {}", rig["version"], rig["sha"]);
        Self {
            url: field(&rig["http_url"]),
            token: field(&rig["auth"]["token"]),
            home: PathBuf::from(field(&rig["home"])),
        }
    }

    fn ortzi(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ortzi"));
        command
            .args(["--gateway", &self.url])
            .args(args)
            .env("ORTZI_TOKEN", &self.token);
        command
    }

    fn read<T: DeserializeOwned>(mut command: Command) -> T {
        let output = command.output().expect("the CLI runs");
        assert!(
            output.status.success(),
            "the CLI failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).expect("JSON from the CLI")
    }

    fn roster(&self) -> Roster {
        Self::read(self.ortzi(&["roster", "--json"]))
    }

    fn conversation(&self, id: &str) -> Conversation {
        Self::read(self.ortzi(&["conversation", id, "--json"]))
    }

    fn send(&self, id: &str, text: &str) -> Turn {
        let mut child = self
            .ortzi(&["send", id, text])
            .stdout(Stdio::piped())
            .spawn()
            .expect("the CLI runs");
        let stdout = child.stdout.take().expect("a pipe");
        let (sender, lines) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let _ = sender.send(line);
            }
        });
        Turn {
            child,
            lines,
            state: None,
            statuses: Vec::new(),
            appended: 0,
        }
    }
}

/// A running `ortzi send`: its patches applied to its snapshot, as a shell would.
struct Turn {
    child: Child,
    lines: Receiver<String>,
    state: Option<Conversation>,
    /// Every text of the status line, in order, without repeats.
    statuses: Vec<String>,
    appended: usize,
}

impl Turn {
    /// Takes one line. False when the command has ended.
    fn step(&mut self) -> bool {
        let line = match self.lines.recv_timeout(PATIENCE) {
            Ok(line) => line,
            Err(mpsc::RecvTimeoutError::Disconnected) => return false,
            Err(mpsc::RecvTimeoutError::Timeout) => panic!("send printed nothing in time"),
        };
        match serde_json::from_str::<Push>(&line).expect("a push per line") {
            Push::Conversation(snapshot) => self.state = Some(snapshot),
            Push::Patch(patch) => {
                if matches!(patch.change, Change::TextAppended { .. }) {
                    self.appended += 1;
                }
                let state = self.state.as_mut().expect("a snapshot comes first");
                assert!(state.apply(&patch), "a patch is missing or does not fit");
            }
            Push::Roster(_) => panic!("send prints one conversation"),
        }
        if let Some(status) = self.state.as_ref().and_then(|s| s.status.as_ref())
            && self.statuses.last() != Some(&status.text)
        {
            println!("status: {}", status.text);
            self.statuses.push(status.text.clone());
        }
        true
    }

    fn until_status(&mut self, text: &str) {
        while !self.statuses.iter().any(|s| s == text) {
            assert!(self.step(), "the turn ended without the status {text:?}");
        }
    }

    /// The conversation when the turn has ended.
    fn end(mut self) -> (Conversation, Vec<String>, usize) {
        while self.step() {}
        assert!(self.child.wait().expect("the CLI ends").success());
        (
            self.state.take().expect("a conversation"),
            std::mem::take(&mut self.statuses),
            self.appended,
        )
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn bot<'a>(roster: &'a Roster, id: &str) -> &'a BotRow {
    let found = roster.bots.iter().find(|b| b.id == id);
    found.unwrap_or_else(|| panic!("no bot {id}"))
}

fn project<'a>(bot: &'a BotRow, name: &str) -> &'a ProjectRow {
    let found = bot.projects.iter().find(|p| p.name == name);
    found.unwrap_or_else(|| panic!("no project {name}"))
}

fn row<'a>(bot: &'a BotRow, id: &str) -> &'a SessionRow {
    let mut rows = bot.projects.iter().flat_map(|p| &p.sessions);
    rows.find(|s| s.conversation_id == id)
        .expect("the session is in the roster")
}

/// The items after his last message.
fn answer(conversation: &Conversation) -> (&str, Vec<&str>) {
    let start = conversation
        .items
        .iter()
        .rposition(|i| matches!(i.body, ItemBody::User { .. }))
        .expect("his message");
    let ItemBody::User { text, .. } = &conversation.items[start].body else {
        unreachable!()
    };
    let replies = conversation.items[start + 1..]
        .iter()
        .map(|item| match &item.body {
            ItemBody::Reply {
                markdown,
                streaming: false,
            } => markdown.as_str(),
            other => panic!("not a settled reply: {other:?}"),
        })
        .collect();
    (text, replies)
}

/// Sends one request to a `serve` of its own and returns the response.
async fn request(rig: &Rig, method: &str, params: Value) -> Value {
    let mut server = rig
        .ortzi(&["serve", "--port", "0"])
        .stdout(Stdio::piped())
        .spawn()
        .expect("the CLI runs");
    let mut line = String::new();
    BufReader::new(server.stdout.take().expect("a pipe"))
        .read_line(&mut line)
        .expect("the address");
    let url = line.split_whitespace().last().expect("the address");
    let (mut socket, _) = connect_async(url).await.expect("the bridge answers");
    let response = tokio::time::timeout(PATIENCE, async {
        loop {
            let message = socket.next().await.expect("open").expect("a message");
            let message: Value = serde_json::from_str(message.to_text().expect("text")).unwrap();
            // The first roster after the gateway answered: now the request has something to hit.
            if message["event"] == "roster" && message["payload"]["connection"]["state"] == "online"
            {
                let request = json!({"id": 1, "method": method, "params": params});
                let request = Message::text(request.to_string());
                socket.send(request).await.expect("sent");
            }
            if message["id"] == 1 {
                return message;
            }
        }
    })
    .await;
    let _ = server.kill();
    let _ = server.wait();
    response.expect("a response in time")
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn the_cli_reads_and_talks_to_a_rig_gateway() {
    let rig = Rig::up();

    let roster = rig.roster();
    let ids: Vec<&str> = roster.bots.iter().map(|b| b.id.as_str()).collect();
    println!("bots: {ids:?}");
    let alpha = bot(&roster, "alpha");
    bot(&roster, "beta");
    bot(&roster, "default");
    for p in &alpha.projects {
        println!("alpha project: {} ({})", p.name, p.count);
    }
    assert_eq!(project(alpha, "Atlas").count, 2);
    assert_eq!(project(alpha, "Borealis").count, 1);

    // The token may also come from a file.
    let token_file = rig.home.join("session-token");
    std::fs::write(&token_file, &rig.token).expect("a token file");
    let mut from_file = Command::new(env!("CARGO_BIN_EXE_ortzi"));
    from_file
        .args(["--gateway", &rig.url, "--token-file"])
        .arg(&token_file)
        .args(["roster", "--json"])
        .env_remove("ORTZI_TOKEN");
    let same: Roster = Rig::read(from_file);
    std::fs::remove_file(&token_file).expect("the token file goes");
    assert_eq!(same.bots.len(), roster.bots.len());

    // A streamed reply.
    let chat = &alpha.chat.conversation_id;
    let (live, statuses, appended) = rig.send(chat, "[[stream 12 0.2]]").end();
    let (asked, replies) = answer(&live);
    println!("stream: {} text patches, {} reply", appended, replies.len());
    assert_eq!(asked, "[[stream 12 0.2]]");
    assert!(
        statuses.iter().any(|s| s == "Writing the reply"),
        "{statuses:?}"
    );
    assert!(appended >= 3, "the reply did not stream: {appended}");
    assert_eq!(replies.len(), 1);
    assert!(live.status.is_none() && !live.composer.turn_running);
    assert_eq!(live.items, rig.conversation(chat).items);

    // A turn with a tool, in a session. The roster is read while the tool runs.
    let before = rig.roster();
    // Unread is held in memory: a run that has just started has read everything.
    assert!(before.bots.iter().all(|b| !b.chat.unread));
    let session = project(bot(&before, "alpha"), "Atlas").sessions[0]
        .conversation_id
        .clone();
    let mut turn = rig.send(&session, "[[tool 4 | Checking.]] [[say Done.]]");
    turn.until_status("Running a command");
    let during = rig.roster();
    let (live, _, _) = turn.end();
    let (alpha_before, alpha_during) = (bot(&before, "alpha"), bot(&during, "alpha"));
    println!(
        "during the tool: session {:?}, {} working, bot chat {:?}",
        row(alpha_during, &session).mark,
        alpha_during.sessions.working,
        alpha_during.chat.mark,
    );
    assert_eq!(row(alpha_during, &session).mark, Mark::Working);
    assert_eq!(alpha_during.sessions.working, 1);
    assert_eq!(alpha_during.chat, alpha_before.chat);

    let (_, replies) = answer(&live);
    println!("tool turn: replies {replies:?}");
    assert_eq!(replies, ["Checking.\n\nDone."]);
    assert_eq!(live.items, rig.conversation(&session).items);

    // An intent of a later brief.
    let response = request(&rig, "stop", json!({"conversationId": session})).await;
    println!("stop: {response}");
    assert_eq!(response["error"]["type"], "refused");
    assert_eq!(response["error"]["reason"], "Not built yet");
}
