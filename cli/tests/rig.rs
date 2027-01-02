//! The live proof: the real CLI and dev bridge against a rig gateway. `just core-rig-test` runs
//! it, and stops the rig also when a step fails.

mod support;

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use ortzi_core::{
    BotRow, Change, Conversation, FileRef, Item, ItemBody, Mark, ModelList, PageKind, Part,
    ProjectRow, Push, Roster, SessionRow, TaskKind,
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use support::relay::Relay;
use support::shell::{PATIENCE, Shell, as_history, over};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{WebSocketStream, connect_async};

pub struct Rig {
    url: String,
    /// Empty on a rig that takes a password.
    token: String,
    /// The username and the password of a rig that takes them.
    user: Option<(String, String)>,
    home: PathBuf,
}

/// How `just rig-up` is told to start a gateway that asks for a username and a password, and what
/// is added to the name of that rig.
const PASSWORD: &str = "password";

impl Rig {
    /// Starts the rig that `just core-rig-test` names. A second call would print the same one.
    fn up() -> Self {
        Self::start("", "")
    }

    /// `sign_in` is empty for the session token.
    fn start(suffix: &str, sign_in: &str) -> Self {
        let name = std::env::var("ORTZI_RIG").expect("run this with: just core-rig-test");
        let name = format!("{name}{suffix}");
        let gateway_ref = std::env::var("ORTZI_RIG_REF").unwrap_or_default();
        let output = Command::new("just")
            .args(["rig-up", &name, &gateway_ref, sign_in])
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
            .stderr(Stdio::inherit())
            .output()
            .expect("just runs");
        assert!(output.status.success(), "rig-up failed");
        // The line holds what signs in to the rig: it never goes into a message.
        let line = String::from_utf8_lossy(&output.stdout);
        let line = line.lines().last().expect("rig-up printed nothing");
        let rig: Value = serde_json::from_str(line).expect("rig-up printed no JSON");
        let field = |value: &Value| value.as_str().expect("a field of the rig").to_string();
        println!("rig {name}: Hermes {} at {}", rig["version"], rig["sha"]);
        let auth = &rig["auth"];
        let by_password = auth["type"] == PASSWORD;
        assert_eq!(by_password, sign_in == PASSWORD);
        Self {
            url: field(&rig["http_url"]),
            token: auth["token"].as_str().unwrap_or_default().to_string(),
            user: by_password.then(|| (field(&auth["username"]), field(&auth["password"]))),
            home: PathBuf::from(field(&rig["home"])),
        }
    }

    fn ortzi(&self, args: &[&str]) -> Command {
        self.ortzi_at(&self.url, args)
    }

    /// The CLI against another address than the rig's, such as a relay to it.
    fn ortzi_at(&self, url: &str, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ortzi"));
        command.args(["--gateway", url]);
        match &self.user {
            Some((user, password)) => command
                .args(["--user", user])
                .env("ORTZI_PASSWORD", password)
                .env_remove("ORTZI_TOKEN"),
            None => command.env("ORTZI_TOKEN", &self.token),
        };
        command.args(args);
        command
    }

    fn read<T: DeserializeOwned>(mut command: Command) -> T {
        // The relays of a test run on the same runtime.
        let output = tokio::task::block_in_place(|| command.output()).expect("the CLI runs");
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
            Push::Roster(_)
            | Push::ModelPrefsChanged(_)
            | Push::MessagesFound(_)
            | Push::Notice(_) => {
                panic!("send prints one conversation")
            }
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
        .filter(|item| !matches!(item.body, ItemBody::Worked { .. }))
        .map(|item| match &item.body {
            ItemBody::Reply {
                markdown,
                streaming: false,
                ..
            } => markdown.as_str(),
            other => panic!("not a settled reply: {other:?}"),
        })
        .collect();
    (text, replies)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn the_cli_signs_in_to_a_rig_with_a_username_and_a_password() {
    let rig = Rig::start("-password", PASSWORD);
    let (user, password) = rig.user.clone().expect("a rig with a password");

    let roster = rig.roster();
    let ids: Vec<&str> = roster.bots.iter().map(|b| b.id.as_str()).collect();
    println!("bots: {ids:?}");
    let chat = &bot(&roster, "alpha").chat.conversation_id;

    let (live, _, _) = rig.send(chat, "[[say Signed in.]]").end();
    let (_, replies) = answer(&live);
    println!("replies: {replies:?}");
    assert_eq!(replies, ["Signed in."]);

    // The password may also come from a file.
    let password_file = rig.home.join("sign-in-password");
    std::fs::write(&password_file, &password).expect("a password file");
    let mut from_file = Command::new(env!("CARGO_BIN_EXE_ortzi"));
    from_file
        .args(["--gateway", &rig.url, "--user", &user, "--password-file"])
        .arg(&password_file)
        .args(["roster", "--json"])
        .env_remove("ORTZI_PASSWORD");
    let same: Roster = Rig::read(from_file);
    std::fs::remove_file(&password_file).expect("the password file goes");
    assert_eq!(same.bots.len(), roster.bots.len());

    let mut wrong = rig.ortzi(&["roster", "--json"]);
    wrong.env("ORTZI_PASSWORD", "not-the-password");
    let output = tokio::task::block_in_place(|| wrong.output()).expect("the CLI runs");
    let said = String::from_utf8_lossy(&output.stderr);
    println!("wrong password: {}", said.trim());
    assert!(!output.status.success());
    assert!(said.contains("The gateway refused the username or the password"));
}

/// The rig's `alpha` hears a note as the bytes of its audio. These are `[[say Heard.]]` and
/// `[[say Again.]]` in base64: markers of the fake model.
const HEARD: &str = "W1tzYXkgSGVhcmQuXV0=";
const AGAIN: &str = "W1tzYXkgQWdhaW4uXV0=";

fn note(audio: &str) -> Value {
    json!({"audioBase64": audio, "mimeType": "audio/mp4", "seconds": 3})
}

/// The seconds of each message of his.
fn voices(conversation: &Conversation) -> Vec<Option<u32>> {
    let seconds = |body: &ItemBody| match body {
        ItemBody::User { voice_seconds, .. } => Some(*voice_seconds),
        _ => None,
    };
    let items = conversation.items.iter();
    items.filter_map(|i| seconds(&i.body)).collect()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn the_voice_note_of_a_shell_is_heard_and_sent_by_a_rig_gateway() {
    let rig = Rig::up();
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let draft = |bot: &str| {
        let place = json!({"botId": bot, "projectId": null});
        json!({"place": place, "text": "", "voice": note(HEARD)})
    };

    // `beta` has no speech-to-text.
    let refused = shell.ask("createSession", draft("beta")).await;
    let refused = refused.expect_err("a refusal").to_string();
    println!("beta: {refused}");
    assert!(refused.contains("The gateway could not transcribe the note"));

    let made = shell.ask("createSession", draft("alpha")).await;
    let id = made
        .expect("a session")
        .as_str()
        .expect("an id")
        .to_string();
    let mut lines = vec!["user: [[say Heard.]]", "reply: Heard."];
    shell
        .until("the answer to the first note", |s| {
            s.lines(&id) == lines && over(s.conversation(&id))
        })
        .await;

    let params = json!({"text": "", "voice": note(AGAIN)});
    shell.intent("send", &id, params).await;
    lines.extend(["user: [[say Again.]]", "reply: Again."]);
    shell
        .until("the answer to the second note", |s| {
            s.lines(&id) == lines && over(s.conversation(&id))
        })
        .await;
    println!("live: {:?}", shell.lines(&id));
    assert_eq!(voices(shell.conversation(&id)), [Some(3), Some(3)]);

    // The gateway stores the words only: to another core they are normal messages.
    let elsewhere = rig.conversation(&id);
    assert_eq!(voices(&elsewhere), [None, None]);
    assert_eq!(support::shell::lines(&elsewhere), lines);
}

/// A grey square of 8 pixels, and a note that says what a model can only know from the file.
const SQUARE: &str = "iVBORw0KGgoAAAANSUhEUgAAAAgAAAAICAIAAABLbSncAAAAD0lEQVR42mNowAEYhpYEAILzYAEllbNjAAAAAElFTkSuQmCC";
const NOTE_WORDS: &str = "The plan has three steps.";
const NOTE: &str = "VGhlIHBsYW4gaGFzIHRocmVlIHN0ZXBzLg==";

/// The files of his first message.
fn files(conversation: &Conversation) -> Vec<FileRef> {
    let of = |body: &ItemBody| match body {
        ItemBody::User { files, .. } => Some(files.clone()),
        _ => None,
    };
    conversation
        .items
        .iter()
        .find_map(|i| of(&i.body))
        .unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn the_files_of_a_message_reach_the_model_of_a_rig_gateway() {
    let rig = Rig::up();
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let file = |name: &str, mime: &str, data: &str| json!({"name": name, "mimeType": mime, "dataBase64": data});
    let params = json!({
        "place": {"botId": "alpha", "projectId": null},
        "text": "[[echo]]",
        "attachments": [
            file("square.png", "image/png", SQUARE),
            file("notes.txt", "text/plain", NOTE),
        ],
    });
    let made = shell.ask("createSession", params).await;
    let id = made.expect("a session");
    let id = id.as_str().expect("an id").to_string();
    shell
        .until("the answer to the files", |s| {
            s.lines(&id).len() > 1 && over(s.conversation(&id))
        })
        .await;
    let live = shell.lines(&id);
    println!("live: {live:?}");
    assert!(live[1].contains(NOTE_WORDS), "{}", live[1]);
    let uploaded = files(shell.conversation(&id));
    println!("files, live: {:?}", brief(&uploaded));
    let image = uploaded[0].image.clone().expect("the picture that he sent");
    assert_eq!((image.width, image.height), (8, 8));
    let square = format!("data:image/png;base64,{SQUARE}");
    let content = shell.ask("picture", json!({"id": image.id})).await;
    assert_eq!(content.expect("the uploaded picture"), json!(square));

    // Opened again by a core that did not send them.
    let mut later = Shell::start(&rig.url, &rig.token).await;
    later.open(&id).await;
    later
        .until("the picture", |s| {
            let files = files(s.conversation(&id));
            files.first().is_some_and(|f| f.image.is_some())
        })
        .await;
    let stored = files(later.conversation(&id));
    println!("files, opened again: {:?}", brief(&stored));
    println!("lines, opened again: {:?}", later.lines(&id));
    let names: Vec<&str> = stored.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["square.png", "notes.txt"]);
    // The stored picture is the one that he sent, by its id and by its content.
    assert_eq!(stored[0].image.as_ref(), Some(&image));
    let content = later.ask("picture", json!({"id": image.id})).await;
    assert_eq!(content.expect("the stored picture"), json!(square));
    assert_eq!(later.lines(&id)[0], "user: [[echo]]");
}

/// Each file without the bytes of its picture.
fn brief(files: &[FileRef]) -> Vec<(&str, Option<u64>, bool)> {
    let parts = files.iter();
    parts
        .map(|f| (f.name.as_str(), f.size_bytes, f.image.is_some()))
        .collect()
}

/// A made-up picture of 600 by 1200.
const PHONE: &[u8] = include_bytes!("../../core/src/fixture/board/phone.png");

/// The reply that names files, once the gateway has said what each of them is.
fn with_files(conversation: &Conversation) -> Option<(&str, &[Part])> {
    let named = |part: &Part| !matches!(part, Part::Markdown { .. });
    let known = |part: &Part| match part {
        Part::File { file } => file.size_bytes.is_some() || file.gone.is_some(),
        Part::Pictures { pictures } => pictures.iter().all(|f| f.image.is_some()),
        Part::Unloaded { .. } => false,
        Part::Widget { file, .. } => file.size_bytes.is_some(),
        Part::Markdown { .. } => true,
    };
    conversation.items.iter().find_map(|item| match &item.body {
        ItemBody::Reply { parts, .. } if parts.iter().any(named) && parts.iter().all(known) => {
            Some((item.id.as_str(), &parts[..]))
        }
        _ => None,
    })
}

/// One line for each part, without an id.
fn told(parts: &[Part]) -> Vec<String> {
    let file = |f: &FileRef| {
        let size = f.image.as_ref().map(|i| (i.width, i.height));
        format!("{} {:?} {size:?} {:?}", f.name, f.size_bytes, f.gone)
    };
    let line = |part: &Part| match part {
        Part::Markdown { text } => text.clone(),
        Part::Pictures { pictures } => {
            format!(
                "pictures: {:?}",
                pictures.iter().map(file).collect::<Vec<_>>()
            )
        }
        Part::File { file: f } => format!("file: {}", file(f)),
        Part::Unloaded { label, .. } => format!("not there: {label}"),
        Part::Widget { file: f, .. } => format!("widget: {}", file(f)),
    };
    parts.iter().map(line).collect()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn the_files_of_a_bot_show_alike_to_everyone_and_are_got_from_a_rig_gateway() {
    let rig = Rig::up();
    let made = rig.home.join("made");
    let saved = rig.home.join("saved");
    std::fs::create_dir_all(&made).unwrap();
    let plan: Vec<u8> = (0..300_000).map(|n| (n % 251) as u8).collect();
    std::fs::write(made.join("the phone.png"), PHONE).unwrap();
    std::fs::write(made.join("the plan.csv"), &plan).unwrap();
    std::fs::write(made.join(".env"), "MADE=up").unwrap();
    let at = made.to_str().unwrap();
    // The tool keeps the turn open: another client comes in the middle.
    let text = format!(
        "[[tool 6|Here it is:\n\nMEDIA:{at}/the phone.png\n\nThe plan is \
         MEDIA:{at}/the plan.csv and ready.\n\nMEDIA:{at}/gone.pdf\nMEDIA:{at}/.env]] [[say Good.]]"
    );
    let save = ["--files", saved.to_str().unwrap()];
    let mut live = Shell::start_with(&rig.url, &rig.token, &save).await;
    let place = json!({"botId": "alpha", "projectId": null});
    let id = live.new_session(&place, &text).await;
    let shows = |s: &Shell| with_files(s.conversation(&id)).is_some();
    live.until("the files, live", shows).await;
    let mut middle = Shell::start(&rig.url, &rig.token).await;
    middle.open(&id).await;
    middle
        .until("the files, in the middle", |s| {
            shows(s) && turn_ran(s.conversation(&id))
        })
        .await;
    live.until("the end", |s| over(s.conversation(&id))).await;
    let mut later = Shell::start(&rig.url, &rig.token).await;
    later.open(&id).await;
    later.until("the files, from history", shows).await;

    let (item, parts) = with_files(live.conversation(&id)).unwrap();
    println!("parts: {:#?}", told(parts));
    assert_eq!(
        told(parts),
        [
            "Here it is:",
            "pictures: [\"the phone.png Some(9241) Some((600, 1200)) None\"]",
            "The plan is the plan.csv and ready.",
            "file: the plan.csv Some(300000) None None",
            "file: gone.pdf None None Some(\"No longer on the gateway\")",
            "file: .env None None Some(\"The gateway does not give it out\")",
        ]
    );
    assert_eq!(with_files(middle.conversation(&id)).unwrap().1, parts);
    assert_eq!(with_files(later.conversation(&id)).unwrap().1, parts);

    let files: Vec<FileRef> = parts
        .iter()
        .flat_map(|part| match part {
            Part::Pictures { pictures } => pictures.clone(),
            Part::File { file } => vec![file.clone()],
            _ => Vec::new(),
        })
        .collect();
    let of = |file: &FileRef| json!({"conversationId": id, "itemId": item, "fileId": file.id});
    let wanted: Vec<Value> = files.iter().map(of).collect();
    for file in &wanted[..2] {
        live.ask("saveFile", file.clone()).await.expect("the file");
    }
    assert!(std::fs::read(saved.join("the plan.csv")).unwrap() == plan);
    assert!(std::fs::read(saved.join("the phone.png")).unwrap() == PHONE);
    for file in &wanted[2..] {
        live.ask("saveFile", file.clone()).await.unwrap_err();
    }
    assert_eq!(std::fs::read_dir(&saved).unwrap().count(), 2);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn the_note_of_a_background_process_is_no_message_of_his_on_a_rig_gateway() {
    let rig = Rig::up();
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let place = json!({"botId": "alpha", "projectId": null});
    let text = "[[later 8]] [[say Started.]]";
    let id = shell.new_session(&place, text).await;
    shell
        .until("the process as a task", |s| {
            !s.conversation(&id).tasks.is_empty()
        })
        .await;
    let tasks = shell.conversation(&id).tasks.clone();
    println!("tasks: {tasks:?}");
    assert_eq!(tasks.len(), 1, "{tasks:?}");
    assert_eq!(tasks[0].kind, TaskKind::Process);
    assert_eq!(tasks[0].title, "sleep 8 && echo rig-process-finished");
    shell
        .until("the end of the task", |s| {
            s.conversation(&id).tasks.is_empty()
        })
        .await;
    shell
        .until("the answer to the note", |s| {
            s.lines(&id).len() > 4 && over(s.conversation(&id))
        })
        .await;
    let live = shell.lines(&id);
    println!("live: {live:?}");

    // The second reply is the answer to the note: he sent nothing that would start a turn. Where
    // the note was, one line says how the process ended.
    assert_eq!(live.len(), 5, "{live:?}");
    assert_eq!(
        live[..4],
        [
            format!("user: {text}"),
            "worked: 1".into(),
            "reply: Started.".into(),
            "receipt: Background process finished".into()
        ]
    );
    assert!(live[4].starts_with("reply: rig: done."), "{}", live[4]);
    assert_eq!(support::shell::lines(&rig.conversation(&id)), live);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn a_background_process_of_a_rig_gateway_is_stopped_from_the_chat() {
    let rig = Rig::up();
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let place = json!({"botId": "alpha", "projectId": null});
    // It runs for longer than the shell waits for anything.
    let id = shell
        .new_session(&place, "[[later 60]] [[say Started.]]")
        .await;
    shell
        .until("the process as a task", |s| {
            !s.conversation(&id).tasks.is_empty() && over(s.conversation(&id))
        })
        .await;
    let task = shell.conversation(&id).tasks[0].clone();
    println!("task: {task:?}");
    assert!(task.can_stop);

    let asked = Instant::now();
    shell
        .intent("stopTask", &id, json!({"taskId": task.id}))
        .await;
    shell
        .until("the task leaves", |s| s.conversation(&id).tasks.is_empty())
        .await;
    println!("stopped and gone after {} ms", asked.elapsed().as_millis());
    assert!(asked.elapsed() < Duration::from_secs(30));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn each_subagent_of_a_rig_gateway_shows_in_the_chat_until_its_end() {
    support::subagents::each_shows_its_end(&Rig::up()).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn a_subagent_of_a_rig_gateway_is_stopped_from_the_chat() {
    support::subagents::he_stops_one(&Rig::up()).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn a_stopped_subagent_of_a_rig_gateway_keeps_what_it_said() {
    support::subagents::a_stopped_one_keeps_what_it_said(&Rig::up()).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn a_subagent_of_a_rig_gateway_is_over_after_a_restart() {
    let name = std::env::var("ORTZI_RIG").expect("run this with: just core-rig-test");
    support::subagents::none_runs_after_a_restart(&Rig::up(), &name).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn the_steps_of_a_turn_of_a_rig_gateway_show_as_they_run_and_stay() {
    support::steps::each_shows_and_stays(&Rig::up()).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn a_silent_reply_of_a_rig_gateway_leaves_a_quiet_line_and_no_unread_mark() {
    let rig = Rig::up();
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let place = json!({"botId": "alpha", "projectId": null});
    // The tool gives him the time to leave the conversation before the answer.
    let text = "[[tool 5]] [[say NO_REPLY]]";
    let id = shell.new_session(&place, text).await;
    shell.intent("closeConversation", &id, json!({})).await;
    let listed = |s: &Shell| {
        let projects = &s.bot("alpha").projects;
        let mut rows = projects.iter().flat_map(|p| &p.sessions);
        rows.find(|row| row.conversation_id == id).cloned()
    };
    shell
        .until("the turn that runs", |s| {
            listed(s).is_some_and(|row| row.mark == Mark::Working)
        })
        .await;
    shell
        .until("the end of the turn", |s| {
            listed(s).is_some_and(|row| row.mark != Mark::Working)
        })
        .await;
    // What the gateway still has to say about it.
    shell.listen(Duration::from_secs(8)).await;
    let row = listed(&shell).expect("the session");
    println!("row: {row:?}");
    assert!(!row.unread);

    shell.open(&id).await;
    shell
        .until("the quiet line", |s| {
            s.lines(&id).iter().any(|l| l.starts_with("receipt"))
        })
        .await;
    let lines = shell.lines(&id);
    println!("lines: {lines:?}");
    assert_eq!(
        lines,
        [
            format!("user: {text}"),
            "receipt: Stayed silent".into(),
            "worked: 1".into()
        ]
    );
    assert_eq!(support::shell::lines(&rig.conversation(&id)), lines);
}

/// The names of the rows that the core answers for `text`, once it has the catalog.
async fn slash_names(shell: &mut Shell, text: &str, whose: &Value) -> Vec<String> {
    let mut params = whose.clone();
    params["text"] = json!(text);
    let deadline = Instant::now() + PATIENCE;
    loop {
        let list = shell.ask("slash", params.clone()).await.expect("slash");
        if list["loading"] == false {
            let rows = list["rows"].as_array().expect("rows");
            let name = |row: &Value| row["name"].as_str().expect("a name").to_string();
            return rows.iter().map(name).collect();
        }
        assert!(Instant::now() < deadline, "the catalog never came");
        shell.listen(Duration::from_millis(200)).await;
    }
}

/// A skill of the rig's `alpha` whose whole text makes the model say that it read it.
fn add_skill(rig: &Rig, name: &str) {
    let folder = rig.home.join("profiles/alpha/skills").join(name);
    std::fs::create_dir_all(&folder).expect("a folder of the skill");
    let text = format!(
        "---\nname: {name}\ndescription: A skill of the rig that takes notes.\n---\n\
         [[say rig: loaded the {name} skill]]\n"
    );
    std::fs::write(folder.join("SKILL.md"), text).expect("the skill is written");
}

fn turn_ran(conversation: &Conversation) -> bool {
    conversation.composer.turn_running || conversation.status.is_some()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn the_skills_and_a_command_of_a_rig_gateway() {
    let rig = Rig::up();
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let place = json!({"botId": "alpha", "projectId": null});
    let id = shell.new_session(&place, "[[say hi]]").await;
    shell
        .until("the first answer", |s| {
            over(s.conversation(&id)) && s.lines(&id).contains(&"reply: hi".into())
        })
        .await;

    // The skills of the bot, for its chat and for a draft of it.
    let here = json!({"conversationId": id});
    let names = slash_names(&mut shell, "/rig", &here).await;
    println!("skills of the session: {names:?}");
    assert!(names.contains(&"rig-key-1".to_string()));
    let drafted = slash_names(&mut shell, "/rig", &json!({"botId": "alpha"})).await;
    assert_eq!(drafted, names);

    // A skill that is added while connected appears, after the gateway says that skills changed.
    let skill = "rig-notes";
    assert!(!names.contains(&skill.to_string()));
    add_skill(&rig, skill);
    let added = Instant::now();
    while !slash_names(&mut shell, "/rig", &here)
        .await
        .contains(&skill.to_string())
    {
        assert!(added.elapsed() < PATIENCE, "the new skill never appeared");
        shell.listen(Duration::from_secs(1)).await;
    }
    println!("{skill} appeared after {:?}", added.elapsed());

    // During a turn the same intent that steers other text queues a skill, which then loads.
    shell
        .intent("send", &id, json!({"text": "[[tool 8]] [[say waited]]"}))
        .await;
    shell
        .until("the turn that runs", |s| turn_ran(s.conversation(&id)))
        .await;
    let words = format!("/{skill} take these");
    let list = shell
        .ask("slash", json!({"text": words, "conversationId": id}))
        .await
        .expect("slash");
    assert_eq!(list["waits"], true);
    shell.intent("send", &id, json!({"text": words})).await;
    shell
        .until("the skill in the queue", |s| {
            let queued = &s.conversation(&id).queue.messages;
            queued.iter().any(|m| m.text == words)
        })
        .await;
    let loaded = format!("reply: rig: loaded the {skill} skill");
    shell
        .until("the answer of the skill", |s| {
            over(s.conversation(&id)) && s.lines(&id).contains(&loaded)
        })
        .await;
    let lines = shell.lines(&id);
    println!("lines: {lines:#?}");
    assert!(lines.contains(&format!("user: {words}")));
    assert!(!lines.contains(&format!("steer: {words}")));

    // A command that the gateway answers by itself is one quiet line, and no bubble of his.
    shell.intent("send", &id, json!({"text": "/context"})).await;
    shell
        .until("the quiet line", |s| {
            let last = s.lines(&id).pop().unwrap_or_default();
            last.starts_with("ran /context: ")
        })
        .await;
    let lines = shell.lines(&id);
    println!("the line: {:?}", lines.last());
    assert!(!lines.contains(&"user: /context".into()));

    // What the gateway turns into a long prompt of its own reads as he typed it, also from rows.
    let typed = [
        "/plan [[say planned]] a trip",
        "/learn [[say learnt]] the steps",
    ];
    for (text, reply) in typed.iter().zip(["reply: planned", "reply: learnt"]) {
        shell.intent("send", &id, json!({"text": text})).await;
        shell
            .until("the answer to the command", |s| {
                over(s.conversation(&id)) && s.lines(&id).contains(&reply.into())
            })
            .await;
    }
    let again = support::shell::lines(&rig.conversation(&id));
    println!("after a restart: {again:#?}");
    for text in typed {
        assert!(again.contains(&format!("user: {text}")));
    }
}

/// The bubbles of a chat: what was said, without the lines about steps.
fn bubbles(shell: &Shell, id: &str) -> Vec<String> {
    let mut lines = shell.lines(id);
    lines.retain(|line| !line.starts_with("worked: "));
    lines
}

/// Opens a session that another device has just made, once it is listed here.
async fn open_listed(shell: &mut Shell, id: &str) {
    let made = Instant::now();
    let params = json!({"conversationId": id});
    while shell.ask("openConversation", params.clone()).await.is_err() {
        assert!(made.elapsed() < PATIENCE, "{id} was never listed");
        shell.listen(Duration::from_millis(500)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn a_steer_of_one_device_shows_on_the_others_of_a_rig_gateway() {
    let rig = Rig::up();
    let mut steers = Shell::start(&rig.url, &rig.token).await;
    let mut watches = Shell::start(&rig.url, &rig.token).await;
    let place = json!({"botId": "alpha", "projectId": null});
    let id = steers.new_session(&place, "[[stream 200 0.2]]").await;
    let streams = |s: &Shell| {
        let lines = bubbles(s, &id);
        lines.last().is_some_and(|l| l.starts_with("replying: "))
    };
    steers.until("the reply streams", streams).await;
    open_listed(&mut watches, &id).await;
    watches.until("the reply streams", streams).await;

    // A steer that ends the reply: the gateway stores it as a message like any other.
    let steer = "[[tool 12 | Handing over.]] [[say Done.]]";
    steers.intent("send", &id, json!({"text": steer})).await;
    let split = [format!("steer: {steer}"), "reply: Handing over.".into()];
    let shows_split = |s: &Shell| bubbles(s, &id).windows(2).any(|two| two == split);
    steers.until("the steer", shows_split).await;

    // Opened while the turn runs, and open all along.
    let mut opens = Shell::start(&rig.url, &rig.token).await;
    open_listed(&mut opens, &id).await;
    opens.until("the steer", shows_split).await;
    watches.until("the steer", shows_split).await;
    assert!(opens.conversation(&id).composer.turn_running);
    let during = bubbles(&steers, &id);
    println!("while the turn runs: {during:#?}");
    assert_eq!(bubbles(&opens, &id), during);
    assert_eq!(bubbles(&watches, &id), during);

    for shell in [&mut steers, &mut watches, &mut opens] {
        shell
            .until("the end", |s| {
                over(s.conversation(&id)) && bubbles(s, &id).contains(&"reply: Done.".into())
            })
            .await;
    }
    let after = bubbles(&steers, &id);
    println!("after the turn: {after:#?}");
    assert_eq!(after[..during.len()], during);
    assert_eq!(bubbles(&opens, &id), after);
    assert_eq!(bubbles(&watches, &id), after);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn a_bot_of_a_rig_gateway_messages_another_one() {
    let rig = Rig::up();
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    shell.bot_chats_work = true;
    let chat = |s: &Shell, bot: &str| s.bot(bot).chat.conversation_id.clone();
    let (alpha, beta) = (chat(&shell, "alpha"), chat(&shell, "beta"));
    shell.open(&beta).await;
    shell.open(&alpha).await;

    let text = "[[dm beta|Can you check the plan?]] [[say I asked beta.]]";
    shell.intent("send", &alpha, json!({"text": text})).await;
    let message = "peer Alpha: Can you check the plan?";
    shell
        .until("the message and its answer", |s| {
            let lines = s.lines(&beta);
            let asked = lines.iter().position(|line| line == message);
            asked.is_some_and(|at| lines.len() > at + 1) && over(s.conversation(&beta))
        })
        .await;
    let live = shell.lines(&beta);
    println!("live: {live:?}");

    let answered = |conversation: &Conversation| {
        let last = conversation.items.last().map(|i| i.body.clone());
        matches!(last, Some(ItemBody::Reply { to: Some(to), .. }) if to == "Alpha")
    };
    assert!(answered(shell.conversation(&beta)));
    let stored = rig.conversation(&beta);
    assert!(answered(&stored));
    assert_eq!(support::shell::lines(&stored), live);

    // The other tests read these chats: the sender hears of the delivery later, and both are
    // left read.
    let answer = "peer Beta: rig: done.";
    shell
        .until("the answer in the chat of the sender", |s| {
            let lines = s.lines(&alpha);
            let came = lines.iter().position(|line| line.starts_with(answer));
            came.is_some_and(|at| lines.len() > at + 1) && over(s.conversation(&alpha))
        })
        .await;
    let sender = shell.lines(&alpha);
    println!("sender: {sender:?}");
    assert!(
        !sender
            .iter()
            .any(|line| line.contains("Background process")),
        "{sender:?}"
    );
    assert_eq!(support::shell::lines(&rig.conversation(&alpha)), sender);
    for chat in [&alpha, &beta] {
        shell.intent("closeConversation", chat, json!({})).await;
    }
    shell.listen(Duration::from_secs(3)).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn a_session_of_a_rig_gateway_is_renamed() {
    let rig = Rig::up();
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let place = json!({"botId": "alpha", "projectId": null});
    let first = shell.new_session(&place, "[[say One.]]").await;
    let second = shell.new_session(&place, "[[say Two.]]").await;
    shell
        .until("both turns to end", |s| {
            over(s.conversation(&first)) && over(s.conversation(&second))
        })
        .await;

    let name = json!({"title": "Named on a rig"});
    shell.intent("renameSession", &first, name.clone()).await;
    shell
        .until("the new name", |s| {
            s.conversation(&first).title == "Named on a rig"
        })
        .await;
    assert_eq!(rig.conversation(&first).title, "Named on a rig");

    // Another session has the name now.
    let taken = json!({"conversationId": second, "title": "Named on a rig"});
    let refused = shell.ask("renameSession", taken).await;
    let refused = refused.expect_err("a refusal").to_string();
    println!("taken: {refused}");
    assert!(refused.contains("The gateway did not take that name"));
    assert_ne!(rig.conversation(&second).title, "Named on a rig");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn the_picture_of_a_bot_on_a_rig_gateway_is_its_face() {
    let rig = Rig::up();
    // The file that the gateway itself writes when a picture is set: a PNG of one pixel, as far
    // as its signature and its size.
    let assets = rig.home.join("profiles/beta/assets");
    let file = assets.join("avatar.png");
    std::fs::create_dir_all(&assets).expect("the rig's assets");
    std::fs::write(&file, b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01").expect("a picture");
    let mut shell = Shell::start(&rig.url, &rig.token).await;

    shell
        .until("the picture of beta", |s| {
            s.bot("beta").face.image.is_some()
        })
        .await;
    let id = shell.bot("beta").face.image.clone().expect("a picture");
    let picture = shell.ask("picture", json!({"id": id})).await;
    let picture = picture.expect("the content of the picture");
    println!("beta: {picture}");
    let picture = picture.as_str().expect("a data URL");
    assert!(picture.starts_with("data:image/png;base64,iVBORw0KGgo"));
    assert_eq!(shell.bot("alpha").face.image, None);
    std::fs::remove_file(&file).expect("the picture goes");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn the_cli_reads_and_talks_to_a_rig_gateway() {
    let rig = Rig::up();
    support::intents::offer_a_second_model(&rig);

    let roster = rig.roster();
    let ids: Vec<&str> = roster.bots.iter().map(|b| b.id.as_str()).collect();
    println!("bots: {ids:?}");
    let alpha = bot(&roster, "alpha");
    assert_eq!(alpha.name, "Alpha");
    bot(&roster, "beta");
    // The name that the rig gave its default profile.
    assert_eq!(bot(&roster, "default").name, "Harbor");
    for p in &alpha.projects {
        println!("alpha project: {} ({})", p.name, p.count);
    }
    assert_eq!(project(alpha, "Atlas").count, 2);
    assert_eq!(project(alpha, "Borealis").count, 1);
    // Nobody worked in it yet, and he can start there.
    assert_eq!(project(alpha, "Cassini").count, 0);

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
    turn.until_status("sleep 4 && echo rig-tool-finished");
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
    assert_eq!(replies, ["Checking.", "Done."]);
    assert_eq!(as_history(&live), as_history(&rig.conversation(&session)));

    support::intents::every_intent(&rig).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn every_request_of_a_rig_gateway_is_shown_and_answered() {
    let rig = Rig::up();
    support::requests::every_request(&rig).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test v1.1.3"]
async fn a_connection_card_of_a_rig_gateway_connects_retries_and_settles() {
    let rig = Rig::up();
    support::requests::connection_card(&rig).await;
}

/// What the two tests of a model add to a profile's config stays in a rig of its own.
const MODELS_RIG: &str = "-models";
/// A gateway guards this name: it says that what is sent may train a model.
const GUARDED_MODEL: &str = "fake-model-contributor";
const DEAD_MODEL: &str = "fake-model-dead";
/// Nothing listens here.
const DEAD_ADDRESS: &str = "http://127.0.0.1:1/v1";

/// What `just core-rig-test` adds to its rig's name for the rig whose bot modes change and whose
/// gateway is restarted.
const APPROVALS_RIG: &str = "-approvals";

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn the_approval_selector_of_a_rig_gateway_holds_also_after_its_restart() {
    let rig = Rig::start(APPROVALS_RIG, "");
    let name = std::env::var("ORTZI_RIG").expect("run this with: just core-rig-test");
    support::approvals::the_selector(&rig, &format!("{name}{APPROVALS_RIG}")).await;
}

/// The rig with the made-up AI providers.
const PLANS_RIG: &str = "-plans";

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn the_quota_of_made_up_providers_on_a_rig_gateway_is_told() {
    let rig = Rig::start(PLANS_RIG, "");
    let name = std::env::var("ORTZI_RIG").expect("run this with: just core-rig-test");
    let added = Command::new("just")
        .args(["rig-plans", &format!("{name}{PLANS_RIG}")])
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
        .stdout(Stdio::null())
        .status();
    assert!(added.expect("just runs").success(), "rig-plans failed");
    support::quota::the_tally(&rig).await;
}

/// A rig whose bot `alpha` also offers a guarded model and one that does not answer, with the
/// fake model to fall back on.
fn models_rig() -> Rig {
    let rig = Rig::start(MODELS_RIG, "");
    support::intents::add_to_alpha(&rig, |base| {
        // Spelt another way, or Hermes would take the default model for one of these providers'.
        let apart = base.replace("127.0.0.1", "localhost");
        format!(
            "custom_providers:\n  - name: guarded\n    base_url: {apart}\n    api_key: fake\n    \
             discover_models: false\n    models: [{GUARDED_MODEL}]\n  - name: dead\n    \
             base_url: {DEAD_ADDRESS}\n    api_key: fake\n    discover_models: false\n    \
             models: [{DEAD_MODEL}]\nfallback_providers:\n  - provider: custom\n    \
             model: fake-model\n    base_url: {base}\n    api_key: fake\n"
        )
    });
    rig
}

/// A new session of `alpha` with one finished turn, and the id of the offered model `name`.
async fn session_and_model(shell: &mut Shell, name: &str) -> (String, String) {
    let place = json!({"botId": "alpha", "projectId": null});
    let id = shell.new_session(&place, "[[say Hi.]]").await;
    shell
        .until("the first turn", |s| over(s.conversation(&id)))
        .await;
    // The gateway's list of models is read after the connection.
    for _ in 0..40 {
        let listed = shell
            .ask(
                "models",
                json!({"query": "", "botId": "alpha", "all": true}),
            )
            .await
            .expect("models");
        let listed: ModelList = serde_json::from_value(listed).expect("a model list");
        let mut offered = listed.groups.iter().flat_map(|g| &g.models);
        if let Some(model) = offered.find(|m| m.name == name) {
            return (id, model.id.clone());
        }
        shell.listen(Duration::from_millis(500)).await;
    }
    panic!("{name} is not offered");
}

/// The name in a model's id. A client that just started may not have the provider yet.
fn model_name(model_id: &str) -> &str {
    model_id.rsplit('/').next().unwrap_or(model_id)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn a_guarded_model_of_a_rig_gateway_is_taken_only_with_his_yes() {
    let rig = models_rig();
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let (id, guarded) = session_and_model(&mut shell, GUARDED_MODEL).await;
    let before = shell.conversation(&id).composer.model_id.clone();

    shell
        .intent("setModel", &id, json!({"modelId": guarded}))
        .await;
    shell
        .until("the question", |s| {
            s.conversation(&id).composer.confirm.is_some()
        })
        .await;
    let composer = &shell.conversation(&id).composer;
    let asked = composer.confirm.clone().expect("a question");
    println!("asked: {}", asked.text);
    assert_eq!(composer.model_id, before);
    assert_eq!(asked.model_id, guarded);
    assert!(
        asked.text.to_lowercase().contains("train"),
        "{}",
        asked.text
    );
    let fresh = rig.conversation(&id).composer.model_id;
    assert_eq!(model_name(&fresh), model_name(&before));

    shell.intent("confirmModel", &id, json!({})).await;
    // Long enough for the answer, and for another question if the yes did not count.
    shell.listen(Duration::from_secs(5)).await;
    let composer = &shell.conversation(&id).composer;
    println!("after the yes: {}", composer.model_id);
    assert_eq!(composer.model_id, guarded);
    assert_eq!(composer.confirm, None);
    assert_eq!(composer.refused, None);
    // A client that was not there says the same.
    let fresh = rig.conversation(&id).composer.model_id;
    assert_eq!(model_name(&fresh), GUARDED_MODEL);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn a_guarded_pick_during_a_turn_of_a_rig_gateway_is_asked_too() {
    let rig = models_rig();
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let (id, guarded) = session_and_model(&mut shell, GUARDED_MODEL).await;
    let before = shell.conversation(&id).composer.model_id.clone();
    // The tool keeps the turn running while he picks.
    shell
        .intent("send", &id, json!({"text": "[[tool 5]] [[say Done.]]"}))
        .await;
    shell
        .until("the turn", |s| s.conversation(&id).composer.turn_running)
        .await;

    shell
        .intent("setModel", &id, json!({"modelId": guarded}))
        .await;
    // The question comes when the turn is over, and the selector goes back to what runs.
    shell
        .until("the question", |s| {
            let conversation = s.conversation(&id);
            let composer = &conversation.composer;
            over(conversation) && composer.confirm.is_some() && composer.model_id == before
        })
        .await;

    // A yes that the gateway finds stale (the session moved under it) is asked again in the same
    // words: he says it again.
    for _ in 0..3 {
        shell.intent("confirmModel", &id, json!({})).await;
        shell.listen(Duration::from_secs(5)).await;
        let composer = &shell.conversation(&id).composer;
        if composer.confirm.is_none() {
            break;
        }
        assert_eq!(composer.model_id, before);
    }
    let composer = &shell.conversation(&id).composer;
    assert_eq!(composer.model_id, guarded);
    assert_eq!(composer.confirm, None);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn a_turn_that_fell_back_on_a_rig_gateway_says_so_also_later() {
    let rig = models_rig();
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let (id, dead) = session_and_model(&mut shell, DEAD_MODEL).await;
    let ran = shell.conversation(&id).composer.model_id.clone();
    assert_eq!(shell.conversation(&id).composer.fallback, None);

    shell
        .intent("setModel", &id, json!({"modelId": dead}))
        .await;
    shell
        .until("the pick", |s| {
            s.conversation(&id).composer.model_id == dead
        })
        .await;
    shell
        .intent("send", &id, json!({"text": "[[say Still here.]]"}))
        .await;
    shell
        .until("the line with the reason", |s| {
            let line = s.conversation(&id).composer.fallback.as_deref();
            over(s.conversation(&id)) && line.is_some_and(|l| l.ends_with("fake-model answered."))
        })
        .await;
    // Past a listing: the line stays, and the selector shows what ran.
    shell.listen(Duration::from_secs(5)).await;
    let composer = &shell.conversation(&id).composer;
    let line = composer.fallback.clone().expect("the line");
    println!("live: {line}");
    assert!(line.starts_with("fake-model-dead could not respond ("));
    assert_eq!(composer.model_id, ran);

    let later = rig.conversation(&id).composer;
    println!("later: {:?}", later.fallback);
    assert_eq!(
        later.fallback.as_deref(),
        Some("fake-model answered in place of fake-model-dead.")
    );
    assert_eq!(model_name(&later.model_id), model_name(&ran));
}

fn pinned_ids(roster: &Roster) -> Vec<&str> {
    let ids = roster.pinned.iter();
    ids.map(|row| row.session.conversation_id.as_str())
        .collect()
}

/// Waits until a second client, which starts from nothing each time, sees it. A change shows
/// where it was asked before the gateway has it.
async fn stored(shell: &mut Shell, what: &str, seen: impl Fn() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !seen() {
        assert!(
            Instant::now() < deadline,
            "a second client never saw {what}"
        );
        shell.listen(Duration::from_millis(500)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn a_session_of_a_rig_gateway_is_pinned_archived_opened_and_restored() {
    let rig = Rig::up();
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let place = json!({"botId": "alpha", "projectId": null});
    let id = shell.new_session(&place, "[[say Kept.]]").await;
    let id = id.as_str();
    shell
        .until("the turn to end", |s| over(s.conversation(id)))
        .await;
    let pinned_here = |s: &Shell| pinned_ids(s.roster()).contains(&id);

    // Every read by `rig` is a second client, which starts from nothing.
    let pin = json!({"pinned": true});
    shell.intent("setSessionPinned", id, pin.clone()).await;
    shell.until("the pin", pinned_here).await;
    let pinned_there = || pinned_ids(&rig.roster()).contains(&id);
    stored(&mut shell, "the pin", pinned_there).await;
    println!("pinned, and a second client says so");

    let unpin = json!({"pinned": false});
    shell.intent("setSessionPinned", id, unpin).await;
    shell.until("no pin", |s| !pinned_here(s)).await;
    stored(&mut shell, "the unpin", || !pinned_there()).await;
    println!("unpinned, and a second client says so");

    // A pin of another device, while this one is up.
    let mut other = Shell::start(&rig.url, &rig.token).await;
    other.intent("setSessionPinned", id, pin).await;
    shell
        .until("the pin of the other device", pinned_here)
        .await;
    drop(other);

    shell.intent("archive", id, json!({})).await;
    shell
        .until("out of Pinned", |s| {
            !pinned_here(s) && s.conversation(id).archive.archived
        })
        .await;
    // The first client goes only once the gateway has it.
    let archived_there = || rig.conversation(id).archive.archived;
    stored(&mut shell, "the archive", archived_there).await;
    drop(shell);

    // A client that starts while it is archived reads it, and that restores nothing.
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    shell.open(id).await;
    shell
        .until("the transcript", |s| {
            s.lines(id).iter().any(|line| line == "reply: Kept.")
        })
        .await;
    shell.listen(Duration::from_secs(3)).await;
    let open = shell.conversation(id);
    assert!(open.archive.archived);
    assert!(open.pin.pinned && !open.pin.allowed);
    let text = json!({"conversationId": id, "text": "[[say No.]]"});
    let refused = shell.ask("send", text).await.expect_err("a refusal");
    println!("send to the archived session: {refused}");
    assert!(refused.to_string().contains("Restore it first"));
    let seen = rig.conversation(id);
    assert!(seen.archive.archived, "opening restored it");
    println!("opened, and still archived for a second client");

    shell.intent("restore", id, json!({})).await;
    shell
        .until("back in Pinned", |s| {
            // Its own pin: the gateway outlives a run, so the pin of another one can be there.
            !s.conversation(id).archive.archived && pinned_here(s)
        })
        .await;
    let text = json!({"text": "[[say Back.]]"});
    shell.intent("send", id, text).await;
    shell
        .until("a turn again", |s| {
            over(s.conversation(id)) && s.lines(id).iter().any(|line| line == "reply: Back.")
        })
        .await;
    stored(&mut shell, "the restore", || !archived_there()).await;
    assert!(pinned_there());
    println!("restored: it takes input, and a second client has it in Pinned");

    // A pin while a turn runs.
    let slow = json!({"text": "[[tool 8 | Working.]] [[say Done.]]"});
    shell.intent("send", id, slow).await;
    shell
        .until("a running turn", |s| {
            s.conversation(id).composer.turn_running
        })
        .await;
    let unpin = json!({"pinned": false});
    shell.intent("setSessionPinned", id, unpin).await;
    stored(&mut shell, "the unpin", || !pinned_there()).await;
    assert!(shell.conversation(id).composer.turn_running);
    println!("unpinned while a turn ran, and a second client says so");
    shell
        .until("the slow turn to end", |s| over(s.conversation(id)))
        .await;
}

/// Something follows his message. The message alone can show before the status of its turn does,
/// and what is sent then steers that turn.
fn answered(shell: &Shell, id: &str, text: &str) -> bool {
    let (lines, his) = (shell.lines(id), format!("user: {text}"));
    let at = lines.iter().rposition(|line| *line == his);
    at.is_some_and(|at| lines.len() > at + 1)
}

/// The conversations in which the gateway finds the words, each with whose the message is and the
/// line that shows, once it has answered.
async fn said(shell: &mut Shell, query: &str) -> Vec<(String, bool, String)> {
    let answer = shell.ask("searchMessages", json!({"query": query})).await;
    answer.expect("searchMessages");
    let all = |s: &Shell| s.found.as_ref().is_some_and(|f| f.query == query && f.done);
    shell.until("the answer to a search", all).await;
    let found = shell.found.clone().expect("just seen");
    let rows = found.rows.into_iter().map(|row| {
        let line = format!("{}[{}]{}", row.before, row.hit, row.after);
        (row.conversation_id, row.his, line)
    });
    let rows: Vec<_> = rows.collect();
    println!("{query}: {rows:#?}");
    rows
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn what_was_said_is_found_on_a_rig_gateway_and_opens_at_its_message() {
    let rig = Rig::up();
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    shell.bot_chats_work = true;
    let chat = |s: &Shell, bot: &str| s.bot(bot).chat.conversation_id.clone();
    let (alpha, beta) = (chat(&shell, "alpha"), chat(&shell, "beta"));
    let mut ids = Vec::new();
    for bot in ["beta", "alpha", "alpha", "alpha"] {
        let place = json!({"botId": bot, "projectId": null});
        ids.push(shell.new_session(&place, "Count the birds.").await);
    }
    let [written, streamed, printed, asked] = &ids[..] else {
        unreachable!()
    };
    shell.open(&alpha).await;
    shell.open(&beta).await;
    let many = "Go on with the count at the pond, and write each one down. ".repeat(40);
    let many = format!("{many}Is 000009 in it? [[print 1 | Looking.]] [[say Good.]]");
    let told = [
        (&alpha, "Did the cormorant land?"),
        (&beta, "[[stream 3 0.05]]"),
        (written, "Write **down**: `cormorant`, 12."),
        (streamed, "[[stream 3 0.05]]"),
        (printed, "[[print 1 | Looking.]] [[say Good.]]"),
        (asked, many.as_str()),
    ];
    for (id, text) in told {
        // What the list shows of a chat, its title and its newest message, has none of the words:
        // it would be a result of that list.
        for text in [text, "[[say So be it.]]"] {
            shell
                .until("the turn before", |s| over(s.conversation(id)))
                .await;
            shell.intent("send", id, json!({"text": text})).await;
            shell
                .until("the turn", |s| {
                    answered(s, id, text) && over(s.conversation(id))
                })
                .await;
        }
    }

    let mut his = said(&mut shell, "cormorant").await;
    his.sort_by_key(|(id, ..)| *id != alpha);
    let line = "Did the [cormorant] land?".to_string();
    assert_eq!(his[0], (alpha.clone(), true, line));
    let line = "Write **down**: [cormorant], 12.".to_string();
    assert_eq!(his[1..], [(written.clone(), true, line)]);

    // Only the bots say this word.
    let theirs = said(&mut shell, "part2").await;
    let line = "part1 [part2] part3";
    for id in [&beta, streamed] {
        let found = theirs.iter().find(|(of, ..)| of == id);
        assert_eq!(found, Some(&(id.clone(), false, line.to_string())));
    }

    // A tool printed it in both, and he said it in one: there too, the row of the gateway is of
    // what the tool printed.
    let mixed = said(&mut shell, "000009").await;
    let found = mixed.iter().find(|(id, ..)| id == asked);
    let (_, his, line) = found.expect("the chat in which he said it");
    assert!(*his && line.ends_with("Is [000009] in it? [[print 1 | Looking.]] [[say Good.]]"));
    assert!(mixed.iter().all(|(id, ..)| id != printed), "{mixed:?}");

    // One above the first page.
    let name = std::env::var("ORTZI_RIG").expect("the name of the rig");
    let long = Command::new("just")
        .args(["rig-long", &name, "120", "Export check"])
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
        .stderr(Stdio::inherit())
        .output()
        .expect("just runs");
    assert!(long.status.success(), "rig-long failed");
    let long: Value = serde_json::from_slice(&long.stdout).expect("rig-long printed no JSON");
    let long = long["id"].as_str().expect("an id");
    let words = "step-2.md";
    for id in [&alpha, &beta] {
        shell.intent("closeConversation", id, json!({})).await;
    }
    drop(shell);
    // This one heard nothing of the turns: it has what it reads.
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    shell.bot_chats_work = true;
    let far = said(&mut shell, words).await;
    let (_, his, line) = far.iter().find(|(id, ..)| id == long).expect("its row");
    assert!(!his && line.contains("[step-2.md]"), "{line}");

    shell.open(long).await;
    shell
        .until("its newest messages", |s| {
            s.lines(long)
                .iter()
                .any(|line| line.contains("step-120.md"))
        })
        .await;
    let holds = |line: &String| line.starts_with("reply:") && line.contains(words);
    let page = shell.lines(long);
    println!("opened with {} items, from {:?}", page.len(), page[0]);
    assert!(!page.iter().any(holds), "it is on the first page");
    let find = json!({"conversationId": long, "text": words});
    let id = shell.ask("findOlder", find).await.expect("findOlder");
    // The answer can come before the rows do.
    let place = |s: &Shell| {
        let mut items = s.conversation(long).items.iter();
        items.position(|item| Some(item.id.as_str()) == id.as_str())
    };
    shell
        .until("the message", |s| id.is_string() && place(s).is_some())
        .await;
    let at = place(&shell).expect("just seen");
    let lines = shell.lines(long);
    println!("found at {at} of {} items", lines.len());
    assert!(holds(&lines[at]));
}

/// Each message of his with this text: why it did not go, and how many files it holds.
fn of_his<'a>(
    conversation: &'a Conversation,
    text: &str,
) -> Vec<(Option<&'a str>, usize, &'a str)> {
    let one = |item: &'a Item| match &item.body {
        ItemBody::User {
            text: said,
            files,
            not_sent,
            ..
        } if said == text => {
            let reason = not_sent.as_ref().and_then(|n| n.reason.as_deref());
            Some((reason, files.len(), item.id.as_str()))
        }
        _ => None,
    };
    conversation.items.iter().filter_map(one).collect()
}

fn replies(conversation: &Conversation, text: &str) -> usize {
    let is_it = |item: &&Item| matches!(&item.body, ItemBody::Reply { markdown, .. } if markdown.trim() == text);
    conversation.items.iter().filter(is_it).count()
}

/// Waits until the one message with this text reads as not sent, and says its id.
async fn not_sent(shell: &mut Shell, id: &str, text: &str, why: &str) -> String {
    shell
        .until("the reason", |s| {
            let said = of_his(s.conversation(id), text);
            matches!(said[..], [(Some(reason), _, _)] if reason == why)
        })
        .await;
    of_his(shell.conversation(id), text)[0].2.to_string()
}

/// A session whose first turn is over.
async fn ready_session(shell: &mut Shell) -> String {
    let params = json!({"place": {"botId": "alpha", "projectId": null}, "text": "[[say Ready.]]", "attachments": []});
    let id = shell.ask("createSession", params).await.expect("a session");
    let id = id.as_str().expect("an id").to_string();
    shell
        .until("ready", |s| {
            s.lines(&id).len() > 1 && over(s.conversation(&id))
        })
        .await;
    id
}

/// The message with this text and its files are there once, as one that went, with one reply,
/// now and for a core that reads the session anew.
async fn ran_once(rig: &Rig, shell: &mut Shell, id: &str, text: &str, files: usize, reply: &str) {
    let once = |s: &Shell| {
        let conversation = s.conversation(id);
        let said = of_his(conversation, text);
        matches!(said[..], [(None, held, _)] if held == files)
            && replies(conversation, reply) == 1
            && over(conversation)
    };
    shell.until("the message once", once).await;
    let mut later = Shell::start(&rig.url, &rig.token).await;
    later.open(id).await;
    later.until("the stored message once", once).await;
}

fn note_files(with: bool) -> Value {
    let file = json!({"name": "sent-again.txt", "mimeType": "text/plain", "dataBase64": NOTE});
    if with { json!([file]) } else { json!([]) }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn a_message_sent_again_after_its_answer_was_lost_runs_once_on_a_rig_gateway() {
    let rig = Rig::up();
    let relay = Relay::start(&rig.url, None).await;
    let mut shell = Shell::start(&relay.url(), &rig.token).await;
    let id = ready_session(&mut shell).await;

    // Nothing that the gateway says arrives after it took the message: once it is heard again,
    // the stored rows say that it has it.
    let text = "[[say Heard later.]]";
    relay.go_deaf_at_the_next_answer();
    let params = json!({"text": text, "attachments": note_files(true)});
    shell.intent("send", &id, params).await;
    not_sent(&mut shell, &id, text, "The gateway cannot be reached").await;
    assert!(!relay.still_to_lose());
    relay.hear();
    ran_once(&rig, &mut shell, &id, text, 1, "Heard later.").await;

    // Only the answer is lost, and its turn runs on longer than the core waits for it.
    let text = "[[tool 35 | Long.]]";
    relay.lose_the_next_answer();
    let params = json!({"text": text, "attachments": note_files(true)});
    shell.intent("send", &id, params).await;
    let sent = Instant::now();
    shell
        .until("the wait over", |_| {
            sent.elapsed() > Duration::from_secs(32)
        })
        .await;
    assert!(!relay.still_to_lose());
    let conversation = shell.conversation(&id);
    assert!(matches!(of_his(conversation, text)[..], [(None, 1, _)]));
    assert!(conversation.composer.turn_running);
    shell
        .until("the long turn over", |s| over(s.conversation(&id)))
        .await;

    // The gateway takes it into its queue, and only the answer is lost.
    for (with, reply) in [(false, "Queued alone."), (true, "Queued with a file.")] {
        let busy = format!("[[tool 40 | Busy before {reply}]]");
        let params = json!({"text": busy, "attachments": []});
        shell.intent("send", &id, params).await;
        let begun = format!("reply: Busy before {reply}");
        shell
            .until("the long step", |s| s.lines(&id).contains(&begun))
            .await;
        let text = format!("[[say {reply}]]");
        relay.lose_the_next_answer();
        // A message with files is queued by `send`, as the shells do during a turn.
        let (intent, params) = match with {
            false => ("queue", json!({"text": text})),
            true => (
                "send",
                json!({"text": text, "attachments": note_files(with)}),
            ),
        };
        shell.intent(intent, &id, params).await;
        let item = not_sent(&mut shell, &id, &text, "Hermes did not answer").await;
        assert!(!relay.still_to_lose());
        shell.intent("retry", &id, json!({"itemId": item})).await;
        ran_once(&rig, &mut shell, &id, &text, usize::from(with), reply).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn a_message_that_a_rig_gateway_refuses_says_why_and_can_be_sent_again() {
    // As many as Hermes holds for one session (`ADMISSION_QUEUE_MAX`).
    const HELD: usize = 32;
    let rig = Rig::up();
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let id = ready_session(&mut shell).await;
    let params = json!({"text": "[[tool 15 | Busy.]]", "attachments": []});
    shell.intent("send", &id, params).await;
    shell
        .until("the long step", |s| {
            s.lines(&id).iter().any(|l| l == "reply: Busy.")
        })
        .await;

    // Another client fills the queue of the session: Ortzi holds what he queues as one message.
    fill_queue(&rig, &id, HELD).await;
    let text = "[[say One too many.]]";
    let params = json!({"text": text, "attachments": note_files(true)});
    shell.intent("send", &id, params).await;
    let item = not_sent(&mut shell, &id, text, "Too many messages are waiting").await;

    // Hermes gives what it holds to one turn, which the made-up model answers by its first line.
    shell
        .until("the queue run", |s| {
            replies(s.conversation(&id), "Held 0.") == 1 && over(s.conversation(&id))
        })
        .await;
    shell.intent("retry", &id, json!({"itemId": item})).await;
    ran_once(&rig, &mut shell, &id, text, 1, "One too many.").await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn a_turn_that_fails_on_a_rig_gateway_leaves_one_line_that_says_why() {
    const LIMIT: &str = "HTTP 429: Your usage limit has been reached.";
    const GONE: &str = "HTTP 404: The model does not exist.";
    let rig = Rig::up();
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let id = ready_session(&mut shell).await;
    let text = "[[fail 429 | Your usage limit has been reached. | 7200]]";
    let before_ms = now_ms();
    let params = json!({"text": text, "attachments": []});
    shell.intent("send", &id, params).await;
    let limited = format!("failed: custom is rate limiting: {LIMIT}");
    shell
        .until("the line of the limit", |s| {
            s.lines(&id).last() == Some(&limited) && over(s.conversation(&id))
        })
        .await;
    let resets = resets_ms(shell.conversation(&id)).expect("when it resets");
    let wait = (resets - before_ms) / 1000;
    assert!((7_000..=7_500).contains(&wait), "resets in {wait} s");

    // A part of a reply and a step, then the model is gone.
    let text = "Go. [[tool 1 | Reading first.]] [[fail 404 | The model does not exist.]]";
    let params = json!({"text": text, "attachments": []});
    shell.intent("send", &id, params).await;
    let gone = format!("failed: custom does not have this model: {GONE}");
    let told = |s: &Shell| {
        let lines = s.lines(&id);
        let mut last = lines.iter().rev();
        // No sentence of the error is a reply, now or from the history.
        lines
            .iter()
            .all(|l| !l.starts_with("reply: ") || !l.contains("HTTP "))
            && last.next() == Some(&gone)
            && lines.contains(&"reply: Reading first.".to_string())
            && lines.contains(&limited)
            && over(s.conversation(&id))
    };
    shell.until("the line after the reply", told).await;
    let mut later = Shell::start(&rig.url, &rig.token).await;
    later.open(&id).await;
    later.until("the stored lines", told).await;
    assert_eq!(later.lines(&id), shell.lines(&id));
}

/// When the limit of the first failure of a conversation resets.
fn resets_ms(conversation: &Conversation) -> Option<i64> {
    conversation.items.iter().find_map(|item| match item.body {
        ItemBody::Failed { resets_ms, .. } => resets_ms,
        _ => None,
    })
}

fn now_ms() -> i64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    i64::try_from(now.expect("after 1970").as_millis()).expect("a time")
}

/// Puts `held` messages into the queue of a session of Alpha, as another client would.
async fn fill_queue(rig: &Rig, id: &str, held: usize) {
    let address = format!(
        "{}/api/ws?token={}",
        rig.url.trim_end_matches('/'),
        rig.token
    );
    let address = address.replacen("http://", "ws://", 1);
    let (mut socket, _) = connect_async(address).await.expect("the gateway");
    let attach = json!({"profile": "alpha", "session_id": id});
    let resumed = gateway_call(&mut socket, 1, "session.resume", attach).await;
    for n in 0..held {
        let params = json!({
            "profile": "alpha",
            "session_id": resumed["session_id"],
            "submission_id": format!("held-{n}"),
            "text": format!("[[say Held {n}.]]"),
            "queued": true,
        });
        gateway_call(&mut socket, n + 2, "prompt.submit", params).await;
    }
}

/// One request of the gateway's own protocol, and its result.
async fn gateway_call<S>(
    socket: &mut WebSocketStream<S>,
    id: usize,
    method: &str,
    params: Value,
) -> Value
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
    let request = Message::text(request.to_string());
    socket.send(request).await.expect("sent");
    loop {
        let said = socket.next().await.expect("open").expect("a message");
        let Ok(said) = said.to_text().map(serde_json::from_str::<Value>) else {
            continue;
        };
        let said = said.expect("JSON");
        if said["id"] == id {
            assert!(said["error"].is_null(), "{method}: {}", said["error"]);
            return said["result"].clone();
        }
    }
}

/// The widget of a reply, as the chat names it.
fn widget_of(conversation: &Conversation) -> Option<(String, String)> {
    conversation.items.iter().find_map(|item| match &item.body {
        ItemBody::Reply { parts, .. } => parts.iter().find_map(|part| match part {
            Part::Widget { file, .. } => Some((item.id.clone(), file.id.clone())),
            _ => None,
        }),
        _ => None,
    })
}

/// What `just core-rig-test` stops: a rig whose `alpha` compacts once a prompt is `[[big]]`.
const COMPACTION_RIG: &str = "-compaction";
const COMPRESSING: &str = "Compressing the chat";

fn compaction_rig() -> Rig {
    let rig = Rig::start(COMPACTION_RIG, "");
    support::intents::add_to_alpha(&rig, |_| {
        // Else a summary that is made ahead takes the place of the compaction that is told of.
        "compression: {threshold_tokens: 70000, protect_last_n: 2, prepare_ahead: false}\n".into()
    });
    let name = std::env::var("ORTZI_RIG").expect("run this with: just core-rig-test");
    support::approvals::restart(&format!("{name}{COMPACTION_RIG}"));
    rig
}

fn replied(shell: &Shell, id: &str, reply: &str) -> bool {
    let line = format!("reply: {reply}");
    over(shell.conversation(id)) && shell.lines(id).contains(&line)
}

/// A new session of `alpha` with as many turns as prompts, each with a long output.
async fn long_session(shell: &mut Shell, prompts: &[&str]) -> String {
    let place = json!({"botId": "alpha", "projectId": null});
    let mut id = String::new();
    for (turn, prompt) in prompts.iter().enumerate() {
        let text = format!("{prompt}[[print 12]] [[say turn {turn}.]]");
        match turn {
            0 => id = shell.new_session(&place, &text).await,
            _ => drop(shell.intent("send", &id, json!({"text": text})).await),
        }
        let reply = format!("turn {turn}.");
        shell.until(&reply, |s| replied(s, &id, &reply)).await;
    }
    id
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn a_page_and_a_widget_of_a_rig_gateway_show_alike_live_and_from_history() {
    let rig = Rig::up();
    let made = rig.home.join("made");
    std::fs::create_dir_all(&made).unwrap();
    let button = "<button data-hermes-send=\"Why?\">Why?</button>";
    std::fs::write(made.join("board.html"), format!("<p>Runs: 12</p>{button}")).unwrap();
    std::fs::write(made.join("mock.html"), "<h1>Mockup</h1>").unwrap();
    let at = made.to_str().unwrap();
    // Opened twice in one turn, it is one card; a web address is a card too; the step stays.
    let text = format!(
        "[[preview {at}/mock.html | Dashboard mockup]] [[preview {at}/mock.html | Dashboard mockup]] \
         [[preview https://example.com/docs]] \
         [[say The numbers:\n\n::preview{{file=\"{at}/board.html\"}}\n\nDone.]]"
    );
    let mut live = Shell::start(&rig.url, &rig.token).await;
    let place = json!({"botId": "alpha", "projectId": null});
    let id = live.new_session(&place, &text).await;
    live.until("the turn, live", |s| {
        over(s.conversation(&id)) && widget_of(s.conversation(&id)).is_some()
    })
    .await;

    // His press in the widget asks in a turn with no bubble of his.
    let (item, _) = widget_of(live.conversation(&id)).unwrap();
    let asked =
        json!({"conversationId": id, "itemId": item, "text": "[[say Because of the retries.]]"});
    live.ask("widgetSend", asked.clone()).await.expect("sent");
    live.until("the hidden turn", |s| {
        over(s.conversation(&id))
            && s.lines(&id)
                .iter()
                .any(|l| l.contains("Because of the retries"))
    })
    .await;
    let lines = live.lines(&id);
    println!("live: {lines:#?}");
    assert_eq!(
        lines,
        [
            format!("user: {text}"),
            "page html: Dashboard mockup".to_string(),
            "page web: example.com".to_string(),
            "worked: 3".to_string(),
            "reply: The numbers:\n\nboard.html\n\nDone.".to_string(),
            "reply: Because of the retries.".to_string(),
        ]
    );

    let mut later = Shell::start(&rig.url, &rig.token).await;
    later.open(&id).await;
    later
        .until("the same, from history", |s| {
            s.lines(&id).len() == lines.len()
        })
        .await;
    assert_eq!(later.lines(&id), lines);
    // What each client asked the gateway, and when, is its own; and only the client that sent
    // the hidden ask knows it by its submission, another one by its row.
    let alike = |conversation: &Conversation| {
        let mut items = as_history(conversation);
        for item in &mut items {
            if item.id.starts_with("a:h:") {
                item.id = "a:h:".into();
            }
            match &mut item.body {
                ItemBody::Page { page } => {
                    if let PageKind::Html { file } = &mut page.kind {
                        file.size_bytes = None;
                    }
                }
                ItemBody::Reply { parts, .. } => {
                    for part in parts {
                        if let Part::Widget { file, reads } = part {
                            (file.size_bytes, *reads) = (None, 0);
                        }
                    }
                }
                _ => {}
            }
        }
        items
    };
    assert_eq!(
        alike(later.conversation(&id)),
        alike(live.conversation(&id))
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just core-rig-test"]
async fn the_line_of_a_rig_gateway_says_that_the_chat_compresses() {
    let rig = compaction_rig();
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let mut watches = Shell::start(&rig.url, &rig.token).await;

    // The gateway compacts by itself, between the two calls of the model of one turn.
    let id = long_session(&mut shell, &[""; 8]).await;
    open_listed(&mut watches, &id).await;
    watches.open(&id).await;
    let text = "[[summary 5]] [[big]] [[tool 1]] [[say compacted.]]";
    shell.intent("send", &id, json!({"text": text})).await;
    for one in [&mut shell, &mut watches] {
        one.until("the turn", |s| replied(s, &id, "compacted."))
            .await;
        let said = one.said(&id);
        println!("the line said: {said:?}");
        let at = said.iter().rposition(|text| text == COMPRESSING);
        assert!(at.is_some_and(|at| at + 1 < said.len()));
    }

    // A typed /compress, of which no status tells. The other device has the chat open.
    let prompts = ["", "[[summary 8]] ", "", "", "", ""];
    let id = long_session(&mut shell, &prompts).await;
    open_listed(&mut watches, &id).await;
    watches.open(&id).await;
    shell
        .intent("send", &id, json!({"text": "/compress"}))
        .await;
    for one in [&mut shell, &mut watches] {
        one.until("the quiet line and the words", |s| {
            let said = s.conversation(&id).status.as_ref();
            said.is_some_and(|line| line.text == COMPRESSING)
                && s.lines(&id).last().is_some_and(|l| l == "ran /compress: ")
        })
        .await;
    }
    // A message sent meanwhile waits for the end, and then runs.
    let after = "[[say after.]]";
    shell.intent("send", &id, json!({"text": after})).await;
    shell
        .until("the message in the queue", |s| {
            let queued = &s.conversation(&id).queue.messages;
            queued.iter().any(|message| message.text == after)
        })
        .await;
    for one in [&mut shell, &mut watches] {
        one.until("the message after it", |s| replied(s, &id, "after."))
            .await;
        let lines = one.lines(&id);
        println!("lines: {lines:#?}");
        let ran = |l: &String| l.starts_with("ran /compress: ") && l.contains("Compressed");
        assert!(lines.iter().any(ran));
        assert!(lines.contains(&format!("user: {after}")));
        assert!(!lines.contains(&"user: /compress".into()));
    }
}
