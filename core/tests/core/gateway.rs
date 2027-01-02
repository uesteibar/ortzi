//! The gateway backend against a fake gateway, through the public handle. The turns are the
//! recorded ones of both gateway versions.

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::support::fake_gateway::{FakeGateway, State, TOKEN};
use crate::support::scene::{FAST, ran, wait_for, wait_for_listing};
use crate::support::{Harness, Recorder, transcript};
use ortzi_core::*;
use serde_json::{Value, json};

const VERSIONS: [&str; 2] = ["1.0.5", "1.1.2"];
const PATIENCE: Duration = Duration::from_secs(10);
const CHAT: &str = "chat-alpha";
/// 2026-12-28, in seconds, as the gateway gives times.
const THEN: f64 = 1_798_490_000.0;

fn profile(name: &str, chat: Option<&str>) -> Value {
    let canonical = chat.map(|id| json!({"id": id, "preview": "Hi.", "last_active": THEN}));
    json!({"name": name, "display_name": "", "canonical_session": canonical})
}

fn session(id: &str, profile: &str, title: &str, minutes: f64) -> Value {
    json!({
        "id": id, "profile": profile, "source": "local", "title": title, "preview": "Go.",
        "hidden": 0, "archived": false, "last_active": THEN - minutes * 60.0,
    })
}

fn project(id: &str, label: &str, sessions: &[&str]) -> Value {
    json!({
        "id": id, "label": label, "path": format!("/work/{label}"), "isNoProject": false,
        "sessionIds": sessions, "profile": "alpha",
    })
}

fn row(id: u32, role: &str, text: &str) -> Value {
    json!({"row_id": id, "role": role, "text": text, "timestamp": THEN - 10.0})
}

fn state(extra_session: &str) -> State {
    State {
        profiles: vec![
            profile("alpha", Some(CHAT)),
            profile("beta", Some("chat-beta")),
            profile("default", None),
        ],
        sessions: vec![
            session(extra_session, "alpha", "Slow talk", 1.0),
            session("atlas-1", "alpha", "Plan the atlas index", 2.0),
            session("atlas-2", "alpha", "Draw the atlas", 3.0),
            session("borealis-1", "alpha", "Northern lights", 4.0),
            session(CHAT, "alpha", "Bot Chat", 0.0),
            json!({"id": "cron-1", "profile": "alpha", "source": "cron", "title": "Nightly"}),
        ],
        projects: Some(vec![
            project("p-atlas", "Atlas", &["atlas-1", "atlas-2"]),
            project("p-borealis", "Borealis", &["borealis-1"]),
        ]),
        rows: [(
            CHAT.to_string(),
            json!([
                row(1, "user", "Hello."),
                row(2, "assistant", "Hi, how can I help?"),
            ]),
        )]
        .into(),
        ..State::default()
    }
}

fn connect(gateway: &FakeGateway) -> Harness {
    let recorder = Arc::new(Recorder::default());
    let core = OrtziCore::gateway_with_timing(
        recorder.clone(),
        Arc::new(SystemClock),
        gateway.url.clone(),
        TOKEN.to_string(),
        None,
        FAST,
    )
    .expect("a core");
    Harness {
        core,
        clock: Arc::new(ManualClock::new(0)),
        recorder,
    }
}

fn online(gateway: &FakeGateway) -> Harness {
    let harness = connect(gateway);
    harness.core.wait_online(PATIENCE).expect("online");
    harness
}

fn projects(bot: &BotRow) -> Vec<(String, Vec<String>)> {
    bot.projects
        .iter()
        .map(|p| {
            let titles = p.sessions.iter().map(|s| s.title.clone()).collect();
            (p.name.clone(), titles)
        })
        .collect()
}

#[test]
fn it_waits_for_a_gateway_that_is_starting_and_signs_in_with_the_token() {
    let gateway = FakeGateway::start(State {
        starting: 1,
        ..state("slow")
    });

    let harness = online(&gateway);

    // The listener can hear of a state a moment after the roster has it.
    wait_for("online is heard", || {
        harness.connections().last().map(|c| c.state) == Some(ConnectionState::Online)
    });
    let said: Vec<(ConnectionState, Option<String>)> = harness
        .connections()
        .into_iter()
        .map(|c| (c.state, c.message))
        .collect();
    assert_eq!(
        said,
        [
            (
                ConnectionState::Connecting,
                Some("The gateway is starting".to_string())
            ),
            (ConnectionState::Online, None),
        ]
    );
    let hello = gateway.called("client.hello");
    assert_eq!(hello["capabilities"]["server_requests"], true);
    assert_eq!(
        gateway.called("client.capabilities")["client"]["name"],
        "ortzi"
    );
    let seen = gateway.state.lock().unwrap().seen.clone();
    assert!(
        seen[0].ends_with(&format!("/api/ws?token={TOKEN}")),
        "{seen:?}"
    );
}

#[test]
fn a_gateway_that_cannot_be_reached_shows_as_offline() {
    // Nothing listens on port 1.
    let recorder = Arc::new(Recorder::default());
    let url = "http://127.0.0.1:1".into();
    let core = OrtziCore::gateway(recorder, url, TOKEN.into(), None).unwrap();

    wait_for("offline", || {
        core.roster().connection.map(|c| c.state) == Some(ConnectionState::Offline)
    });

    assert_eq!(
        core.roster().connection.and_then(|c| c.message).as_deref(),
        Some("The gateway cannot be reached")
    );
}

#[test]
fn the_roster_has_the_bots_with_their_sessions_by_project() {
    let gateway = FakeGateway::start(state("slow"));

    let harness = online(&gateway);

    let roster = harness.roster();
    let names: Vec<&str> = roster.bots.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["Alpha", "Beta", "Hermes"]);
    let alpha = harness.bot("alpha");
    assert_eq!(alpha.chat.conversation_id, CHAT);
    assert_eq!(alpha.chat.preview, "Hi, how can I help?");
    assert!(!alpha.chat.unread, "at the start everything is read");
    assert_eq!(
        projects(&alpha),
        [
            ("Atlas", vec!["Plan the atlas index", "Draw the atlas"]),
            ("Borealis", vec!["Northern lights"]),
            ("No project", vec!["Slow talk"]),
        ]
        .map(|(name, titles)| (
            name.to_string(),
            titles.into_iter().map(str::to_string).collect()
        ))
    );
    assert_eq!(harness.bot("default").projects, []);
}

#[test]
fn an_empty_project_shows_under_its_bot_and_a_session_starts_in_it() {
    let mut state = state("slow");
    let tree = state.projects.as_mut().expect("a tree");
    // The gateway lists by latest activity, so a project without a session comes last.
    tree.push(project("p-empty", "Empty", &[]));
    let gateway = FakeGateway::start(state);

    let harness = online(&gateway);

    let names: Vec<String> = projects(&harness.bot("alpha"))
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names, ["Atlas", "Borealis", "Empty", "No project"]);
    assert_eq!(harness.bot("beta").projects, []);

    let place = PlaceRef {
        bot_id: "alpha".into(),
        project_id: Some("p-empty".into()),
    };
    harness
        .core
        .create_session(place, "Go.".into(), None, None, None)
        .unwrap();
    assert_eq!(gateway.called("session.create")["cwd"], "/work/Empty");
}

#[test]
fn the_pinned_bots_lead_and_the_others_follow_their_latest_activity() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = connect(&gateway);
    // The shell can give its list before the roster is there.
    harness
        .core
        .set_pinned_bots(vec!["default".into(), "nobody".into()])
        .unwrap();
    harness.core.wait_online(PATIENCE).expect("online");
    let order = |harness: &Harness| -> Vec<String> {
        harness.roster().bots.into_iter().map(|b| b.id).collect()
    };
    // Both bot chats are as new as each other: a session of alpha is newer than neither.
    assert_eq!(order(&harness), ["default", "alpha", "beta"]);

    gateway.state.lock().unwrap().profiles[1]["canonical_session"]["last_active"] =
        (THEN + 60.0).into();
    gateway.event(None, "sessions.changed", json!({}));
    wait_for("the newer bot first", || {
        order(&harness) == ["default", "beta", "alpha"]
    });

    let bots = harness.roster().bots;
    wait_for_listing(&gateway);
    assert_eq!(
        harness.roster().bots,
        bots,
        "nothing new: nothing moves or changes"
    );
}

#[test]
fn without_the_project_route_every_session_is_without_a_project() {
    let gateway = FakeGateway::start(State {
        projects: None,
        ..state("slow")
    });

    let harness = online(&gateway);

    let groups = projects(&harness.bot("alpha"));
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].0, "No project");
    assert_eq!(groups[0].1.len(), 4);
}

/// The frames of a recorded scenario after its prompt, and the rows it read at the end.
fn recorded_turn(version: &str) -> (String, String, Vec<Value>, Value) {
    let path = format!(
        "{}/../fixtures/{version}/b-plain-turn.jsonl",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).unwrap();
    let mut lines = text
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap());
    let submit = lines
        .find(|l| l["frame"]["method"] == "prompt.submit")
        .unwrap();
    let params = &submit["frame"]["params"];
    let session = params["session_id"].as_str().unwrap().to_string();
    let submission = params["submission_id"].as_str().unwrap().to_string();
    let mut events = Vec::new();
    let mut rows = Value::Null;
    for line in lines {
        let frame = &line["frame"];
        if frame["method"] == "event" {
            events.push(frame.clone());
        } else if frame["result"]["rows"].is_array() {
            rows = frame["result"]["rows"].clone();
        }
    }
    (session, submission, events, rows)
}

fn with_submission(value: &Value, recorded: &str, sent: &str) -> Value {
    serde_json::from_str(&value.to_string().replace(recorded, sent)).unwrap()
}

#[test]
fn a_plain_turn_streams_into_one_reply_and_ends_as_the_store_has_it() {
    for version in VERSIONS {
        let (id, recorded, events, rows) = recorded_turn(version);
        let gateway = FakeGateway::start(state(&id));
        let harness = online(&gateway);
        harness.core.open_conversation(id.clone()).unwrap();
        harness.core.wait_loaded(&id, PATIENCE).unwrap();
        let chat_before = harness.bot("alpha").chat;

        let asked = "Say something slowly. [[stream 6 0.3]]";
        harness.core.send(id.clone(), asked.into(), None).unwrap();
        let sent = gateway.called("prompt.submit");
        assert_eq!(sent["profile"], "alpha");
        assert_eq!(sent["text"], asked);
        let submission = sent["submission_id"].as_str().unwrap().to_string();
        gateway
            .state
            .lock()
            .unwrap()
            .rows
            .insert(id.clone(), with_submission(&rows, &recorded, &submission));
        for event in &events {
            gateway.emit(&with_submission(event, &recorded, &submission));
        }
        // The state changes before the listener has heard the last of it: wait for both.
        wait_for("the end of the turn", || {
            let now = harness.conversation(&id);
            now.status.is_none() && harness.replay(&id).0 == now
        });

        // His bubble, named as come first, the status line, the reply that grows, the end.
        let mut seen = Vec::new();
        for patch in harness.patches(&id) {
            let what = match patch.change {
                Change::ItemAdded { item } => match item.body {
                    ItemBody::User { .. } => "his bubble".to_string(),
                    ItemBody::Reply { streaming, .. } => format!("reply, streaming {streaming}"),
                    ItemBody::Receipt { text } => text,
                    ItemBody::Failed { reason, .. } => reason,
                    ItemBody::Peer { from, .. } => format!("message from {from}"),
                    ItemBody::Ran { command, .. } => command,
                    ItemBody::Subagents { .. } => "subagents".to_string(),
                    ItemBody::Page { page } => page.label,
                    ItemBody::Worked { line, .. } => line,
                },
                Change::TextAppended { .. } => "more text".to_string(),
                Change::ItemReplaced { .. } => "reply settles".to_string(),
                Change::StatusChanged { status } => {
                    status.map_or("no status".to_string(), |s| s.text)
                }
                Change::StatusSaid { text, .. } => text,
                Change::CameChanged { .. } => "came".to_string(),
                Change::ComposerChanged { composer } => {
                    format!("turn running {}", composer.turn_running)
                }
                other => format!("{other:?}"),
            };
            if seen.last() != Some(&what) {
                seen.push(what);
            }
        }
        // Whether it can be archived and whether a turn runs change along with these.
        seen.retain(|what| !what.starts_with("turn running") && !what.starts_with("Archive"));
        assert_eq!(
            seen,
            [
                "came",
                "his bubble",
                "Starting",
                "Working",
                "reply, streaming true",
                "Writing the reply",
                "more text",
                // One update from the stored rows: the reply settles and the status line goes.
                "reply settles",
                "no status",
            ],
            "{version}"
        );

        let live = harness.conversation(&id);
        assert_eq!(
            transcript(&live),
            [
                format!("user: {asked}"),
                "reply: part1 part2 part3 part4 part5 part6".to_string()
            ]
        );
        assert_eq!(harness.caught_up(&id), live, "the patches add up");
        assert_eq!(harness.bot("alpha").chat, chat_before);

        // A core that reads it from the store has the same items, ids included.
        let fresh = online(&gateway);
        fresh.core.wait_loaded(&id, PATIENCE).unwrap();
        let ids = |c: &Conversation| -> Vec<(String, ItemBody)> {
            c.items
                .iter()
                .map(|i| (i.id.clone(), i.body.clone()))
                .collect()
        };
        assert_eq!(ids(&fresh.conversation(&id)), ids(&live));
    }
}

#[test]
fn each_text_around_a_tool_is_a_message_and_the_status_line_names_the_tool() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = online(&gateway);
    harness.core.open_conversation("slow".into()).unwrap();
    harness.core.wait_loaded("slow", PATIENCE).unwrap();
    harness
        .core
        .send("slow".into(), "Go.".into(), None)
        .unwrap();
    let sent = gateway.called("prompt.submit");
    let status = || harness.conversation("slow").status.map(|s| s.text);
    let say = |kind: &str, payload: Value| gateway.event(Some("slow"), kind, payload);
    let text = |text: &str, segment: u32, offset: u32| json!({"text": text, "turn_id": "t1", "segment": segment, "offset": offset});

    say("message.start", json!({"turn_id": "t1"}));
    say("message.delta", text("Check", 0, 0));
    say("tool.generating", json!({"name": "terminal"}));
    say("message.interim", text("Checking.", 0, 0));
    let mut call = json!({
        "name": "terminal", "tool_call_id": "call_1",
        "args": {"command": "cd notes && ls -la"},
    });
    say("tool.start", call.clone());
    wait_for("the tool in the status line", || {
        status().as_deref() == Some("ls -la")
    });
    call["is_error"] = json!(false);
    say("tool.complete", call);
    say("message.delta", text("\n\nDone.", 1, 0));
    wait_for("the second text", || {
        transcript_of(&harness, "slow") == ["user: Go.", "reply: Checking.", "replying: Done."]
    });
    // What the gateway saved by now.
    let submission = sent["submission_id"].clone();
    let mut asked = row(1, "user", "Go.");
    asked["display_metadata"] = json!({"submission_id": submission});
    gateway.state.lock().unwrap().rows.insert(
        "slow".into(),
        json!([
            asked,
            row(2, "assistant", "Checking."),
            ran(
                "call_1",
                "terminal",
                &json!({"command": "cd notes && ls -la"})
            ),
            row(3, "assistant", "Done.")
        ]),
    );
    say(
        "message.complete",
        json!({"text": "Done.", "persisted_turn": {
            "submission_id": submission, "final_assistant_row_id": 3,
        }}),
    );

    let stored = ["user: Go.", "reply: Checking.", "worked: 1", "reply: Done."];
    wait_for("the end", || transcript_of(&harness, "slow") == stored);
}

/// The gateway's last words about a turn can arrive before its rows do.
#[test]
fn the_status_line_stays_until_the_stored_turn_is_there() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = online(&gateway);
    harness.core.open_conversation("slow".into()).unwrap();
    harness.core.wait_loaded("slow", PATIENCE).unwrap();
    let held = "session.transcript".to_string();
    gateway.state.lock().unwrap().holding.push(held);
    harness
        .core
        .send("slow".into(), "Go.".into(), None)
        .unwrap();
    let submission = gateway.called("prompt.submit")["submission_id"].clone();
    let mut asked = row(1, "user", "Go.");
    asked["display_metadata"] = json!({"submission_id": submission});
    let rows = json!([asked, row(2, "assistant", "Done.")]);
    gateway
        .state
        .lock()
        .unwrap()
        .rows
        .insert("slow".into(), rows);
    let say = |kind: &str, payload: Value| gateway.event(Some("slow"), kind, payload);

    say("message.start", json!({"turn_id": "t1"}));
    say(
        "message.complete",
        json!({"text": "Done.", "persisted_turn": {
            "submission_id": submission, "final_assistant_row_id": 2,
        }}),
    );
    say("session.info", json!({"running": false}));
    // Events are handled in order: once this one is answered, the two above are done.
    gateway.event(None, "sessions.changed", json!({}));
    gateway.called("profiles.list");

    let waiting = harness.conversation("slow");
    assert!(waiting.status.is_some() && waiting.composer.turn_running);

    gateway.release();
    wait_for("the end", || harness.conversation("slow").status.is_none());
    let done = harness.conversation("slow");
    assert_eq!(transcript(&done), ["user: Go.", "reply: Done."]);
}

#[test]
fn a_turn_whose_rows_never_come_keeps_what_it_showed() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = online(&gateway);
    harness.core.open_conversation("slow".into()).unwrap();
    harness.core.wait_loaded("slow", PATIENCE).unwrap();
    harness
        .core
        .send("slow".into(), "Go.".into(), None)
        .unwrap();
    gateway.called("prompt.submit");
    let say = |kind: &str, payload: Value| gateway.event(Some("slow"), kind, payload);

    say("message.start", json!({"turn_id": "t1"}));
    say("message.complete", json!({"text": "Done."}));

    wait_for("the end", || harness.conversation("slow").status.is_none());
    let done = harness.conversation("slow");
    assert_eq!(transcript(&done), ["user: Go.", "reply: Done."]);
}

fn transcript_of(harness: &Harness, id: &str) -> Vec<String> {
    transcript(&harness.conversation(id))
}

#[test]
fn a_working_session_shows_at_the_session_and_leaves_the_bot_chat_alone() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = online(&gateway);
    let chat_before = harness.bot("alpha").chat;

    gateway.state.lock().unwrap().active.insert(
        "alpha".into(),
        vec![json!({"id": "atlas-1", "session_key": "atlas-1", "status": "working"})],
    );
    gateway.event(None, "sessions.changed", json!({}));

    wait_for("the working mark", || {
        harness.session("alpha", "atlas-1").map(|s| s.mark) == Some(Mark::Working)
    });
    let alpha = harness.bot("alpha");
    assert_eq!(alpha.sessions.working, 1);
    assert_eq!(alpha.chat, chat_before);
}

/// The gateway lists a session with a queued message and no turn as "starting", for as long as
/// the queue is held.
#[test]
fn a_session_with_a_held_queue_is_not_working() {
    let mut state = state("slow");
    state.active.insert(
        "alpha".into(),
        vec![json!({"id": "atlas-1", "session_key": "atlas-1", "status": "starting"})],
    );
    let waits = json!({
        "admission_id": "a1", "input_id": "i1", "text": "Later.",
        "status": "queued", "steering": false,
    });
    state.answers.insert(
        "session.resume".into(),
        json!({
            "session_id": "atlas-1", "running": false,
            "queue_held": true, "pending": [waits],
        }),
    );
    let gateway = FakeGateway::start(state);
    let harness = online(&gateway);

    let session = harness.session("alpha", "atlas-1").expect("listed");
    assert_eq!(session.mark, Mark::None);
    wait_for("the held queue", || {
        harness.conversation("atlas-1").queue.held
    });
    assert_eq!(harness.conversation("atlas-1").status, None);
}

#[test]
fn a_waiting_session_needs_him_and_says_what_it_asks() {
    let mut state = state("slow");
    state.active.insert(
        "alpha".into(),
        vec![json!({"id": "atlas-1", "session_key": "atlas-1", "status": "waiting"})],
    );
    state.prompts = vec![json!({
        "kind": "clarify", "prompt_id": "q1", "question": "Which index?",
        "choices": ["By name", "By place"],
    })];
    let gateway = FakeGateway::start(state);

    let harness = online(&gateway);

    let asked: Vec<(String, String, String)> = harness
        .roster()
        .needs_you
        .into_iter()
        .map(|r| (r.conversation_id, r.asked, r.place))
        .collect();
    assert_eq!(
        asked,
        [(
            "atlas-1".to_string(),
            "Which index?".to_string(),
            "Alpha › Atlas".to_string()
        )]
    );
}

/// The gateway saves a reply a moment after the activity time it lists for the session.
#[test]
fn what_is_there_at_start_is_read() {
    let mut state = state("slow");
    let mut said = row(3, "assistant", "The report is ready.");
    said["timestamp"] = json!(THEN + 0.7);
    state
        .rows
        .get_mut(CHAT)
        .unwrap()
        .as_array_mut()
        .unwrap()
        .push(said);
    let gateway = FakeGateway::start(state);
    let harness = online(&gateway);

    harness.core.wait_loaded(CHAT, PATIENCE).unwrap();

    assert!(!harness.bot("alpha").chat.unread);
}

#[test]
fn a_bot_with_no_chat_yet_takes_no_message() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = online(&gateway);

    let sent = harness
        .core
        .send("chat:default".into(), "Hello.".into(), None);

    let not_built = OrtziError::Refused {
        reason: "Not built yet".into(),
    };
    assert_eq!(sent, Err(not_built));
}

#[test]
fn a_lost_connection_shows_and_takes_no_message() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = online(&gateway);
    harness.core.open_conversation("slow".into()).unwrap();
    harness.core.wait_loaded("slow", PATIENCE).unwrap();
    harness
        .core
        .send("slow".into(), "Go.".into(), None)
        .unwrap();
    gateway.called("prompt.submit");

    gateway.state.lock().unwrap().down = true;
    gateway.drop_clients();

    wait_for("offline", || {
        harness.roster().connection.map(|c| c.state) == Some(ConnectionState::Offline)
    });
    assert_eq!(harness.conversation("slow").status, None);
    assert_eq!(
        harness.core.send("slow".into(), "Again.".into(), None),
        Err(OrtziError::Refused {
            reason: "Not connected".into()
        })
    );
}

fn now_ms() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    i64::try_from(since.as_millis()).unwrap()
}

fn process(id: &str, command: &str, status: &str, uptime: u32) -> Value {
    json!({"session_id": id, "command": command, "status": status, "uptime_seconds": uptime})
}

fn subagent(id: &str, goal: &str, started_at_ms: i64) -> Value {
    let started_at = started_at_ms as f64 / 1000.0;
    json!({"subagent_id": id, "goal": goal, "status": "running", "started_at": started_at})
}

/// What the gateway lists as running in every session from now on.
fn runs(gateway: &FakeGateway, processes: Vec<Value>, subagents: Vec<Value>) {
    let mut state = gateway.state.lock().unwrap();
    let processes = json!({"processes": processes});
    state.answers.insert("process.list".into(), processes);
    let subagents = json!({"subagents": subagents, "delegations": []});
    state.answers.insert("subagent.list".into(), subagents);
}

fn tasks(harness: &Harness) -> Vec<(TaskKind, String, String)> {
    let tasks = harness.conversation(CHAT).tasks.into_iter();
    tasks.map(|t| (t.kind, t.id, t.title)).collect()
}

fn opened(gateway: &FakeGateway) -> Harness {
    let harness = online(gateway);
    harness.core.open_conversation(CHAT.into()).unwrap();
    harness.core.wait_loaded(CHAT, PATIENCE).unwrap();
    harness
}

#[test]
fn a_chat_shows_what_runs_for_it_when_it_opens() {
    let gateway = FakeGateway::start(state("slow"));
    let long = format!("cargo test {}\nsecond line", "x".repeat(100));
    let delegated = now_ms() - 30_000;
    runs(
        &gateway,
        vec![
            process("proc-done", "true", "exited", 5),
            process("proc-1", &long, "running", 120),
        ],
        vec![subagent(
            "sub-1",
            "Check the index\nThen report.",
            delegated,
        )],
    );
    let before = now_ms();

    let harness = opened(&gateway);
    wait_for("the tasks", || tasks(&harness).len() == 2);

    let cut = format!("cargo test {}…", "x".repeat(68));
    assert_eq!(
        tasks(&harness),
        [
            (TaskKind::Process, "proc-1".into(), cut),
            (TaskKind::Subagent, "sub-1".into(), "Check the index".into()),
        ]
    );
    let started: Vec<i64> = harness
        .conversation(CHAT)
        .tasks
        .iter()
        .map(|t| t.started_ms)
        .collect();
    assert!((before - 120_000..=now_ms() - 120_000).contains(&started[0]));
    assert_eq!(started[1], delegated);
}

/// An open chat for which `proc-1` and `sub-1` run.
fn running_both(gateway: &FakeGateway) -> Harness {
    runs(
        gateway,
        vec![process("proc-1", "sleep 60", "running", 1)],
        vec![subagent("sub-1", "Check the index", now_ms())],
    );
    let harness = opened(gateway);
    wait_for("the tasks", || tasks(&harness).len() == 2);
    harness
}

fn will_answer(gateway: &FakeGateway, method: &str, answer: Value) {
    let mut state = gateway.state.lock().unwrap();
    state.answers.insert(method.into(), answer);
}

fn stop(harness: &Harness, task_id: &str) -> Result<(), OrtziError> {
    harness.core.stop_task(CHAT.into(), task_id.into())
}

#[test]
fn he_stops_a_process_and_it_leaves_the_tasks() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = running_both(&gateway);
    assert!(harness.conversation(CHAT).tasks.iter().all(|t| t.can_stop));
    will_answer(&gateway, "process.kill", json!({"status": "killed"}));

    assert_eq!(stop(&harness, "proc-1"), Ok(()));

    let asked = gateway.called("process.kill");
    assert_eq!(asked["session_id"], CHAT);
    assert_eq!(asked["process_id"], "proc-1");
    runs(&gateway, Vec::new(), Vec::new());
    wait_for("nothing runs", || tasks(&harness).is_empty());
}

#[test]
fn he_stops_a_sub_agent() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = running_both(&gateway);
    will_answer(&gateway, "subagent.interrupt", json!({"found": true}));

    assert_eq!(stop(&harness, "sub-1"), Ok(()));

    let asked = gateway.called("subagent.interrupt");
    assert_eq!(asked["session_id"], CHAT);
    assert_eq!(asked["subagent_id"], "sub-1");
}

#[test]
fn a_sub_agent_that_the_gateway_will_not_stop_says_so_from_then_on() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = running_both(&gateway);
    will_answer(&gateway, "subagent.interrupt", json!({"found": false}));

    let refused = stop(&harness, "sub-1");

    assert!(
        matches!(refused, Err(OrtziError::Refused { .. })),
        "{refused:?}"
    );
    let can_stop = || -> Vec<bool> {
        let tasks = harness.conversation(CHAT).tasks;
        tasks.iter().map(|t| t.can_stop).collect()
    };
    assert_eq!(can_stop(), [true, false]);
    // And after the next reading (proven by the changed process title reaching the chat).
    runs(
        &gateway,
        vec![process("proc-1", "sleep 90", "running", 1)],
        vec![subagent("sub-1", "Check the index", now_ms())],
    );
    gateway.event(Some(CHAT), "tool.complete", json!({"name": "terminal"}));
    wait_for("the next reading", || {
        tasks(&harness)
            .first()
            .is_some_and(|(_, _, title)| title == "sleep 90")
    });
    assert_eq!(can_stop(), [true, false]);
}

#[test]
fn a_process_that_still_runs_after_a_failed_kill_is_refused() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = running_both(&gateway);
    will_answer(&gateway, "process.kill", json!({"status": "error"}));

    let refused = stop(&harness, "proc-1");

    assert!(
        matches!(refused, Err(OrtziError::Refused { .. })),
        "{refused:?}"
    );
}

#[test]
fn a_task_that_ended_meanwhile_is_stopped_already() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = running_both(&gateway);
    // The process is gone before the order arrives.
    gateway
        .state
        .lock()
        .unwrap()
        .refusals
        .insert("process.kill".into(), "no such process".into());
    runs(&gateway, Vec::new(), Vec::new());

    assert_eq!(stop(&harness, "proc-1"), Ok(()));
    wait_for("nothing runs", || tasks(&harness).is_empty());
}

#[test]
fn a_task_shows_when_a_tool_ends_and_leaves_when_the_gateway_drops_it() {
    let gateway = FakeGateway::start(state("slow"));
    runs(&gateway, Vec::new(), Vec::new());
    let harness = opened(&gateway);
    gateway.called("subagent.list");
    assert_eq!(tasks(&harness), []);

    runs(
        &gateway,
        vec![process("proc-1", "sleep 60", "running", 1)],
        Vec::new(),
    );
    gateway.event(Some(CHAT), "tool.complete", json!({"name": "terminal"}));
    wait_for("the process", || tasks(&harness).len() == 1);
    let started = harness.conversation(CHAT).tasks[0].started_ms;

    // The same process, read again: it did not start anew.
    runs(
        &gateway,
        vec![process("proc-1", "sleep 60", "running", 1)],
        vec![subagent("sub-1", "Check the index", now_ms())],
    );
    gateway.event(
        Some(CHAT),
        "subagent.start",
        json!({"subagent_id": "sub-1"}),
    );
    wait_for("the sub-agent", || tasks(&harness).len() == 2);
    assert_eq!(harness.conversation(CHAT).tasks[0].started_ms, started);

    // A process can end without a word from the gateway.
    runs(&gateway, Vec::new(), Vec::new());
    wait_for("nothing runs", || tasks(&harness).is_empty());
}

/// A command longer than the gateway lists, with line breaks. `tail` tells two of them apart
/// after the part that the gateway sends.
fn long_command(tail: &str) -> String {
    format!(
        "for part in one two three; do\n  printf '%s\\n' \"$part {}\"\ndone\n{tail}",
        "x".repeat(200)
    )
}

/// As `process.list` sends it.
fn listed(command: &str) -> String {
    command.chars().take(200).collect()
}

/// A tool row of `session.transcript`: no row id, and the arguments uncut.
fn terminal_row(command: &str) -> Value {
    json!({"role": "tool", "name": "terminal", "args": {"command": command, "background": true}})
}

fn with_rows(rows: Vec<Value>) -> FakeGateway {
    let mut state = state("slow");
    state.rows.insert(CHAT.into(), Value::Array(rows));
    FakeGateway::start(state)
}

fn details(harness: &Harness) -> Vec<(String, bool)> {
    let tasks = harness.conversation(CHAT).tasks.into_iter();
    tasks.map(|t| (t.detail, t.detail_cut)).collect()
}

fn cut(command: &str) -> (String, bool) {
    (format!("{}…", listed(command)), true)
}

fn whole(command: &str) -> (String, bool) {
    (command.to_string(), false)
}

/// A process and a tool event, then the reading that the event brings.
fn told(gateway: &FakeGateway, kind: &str, payload: Value) {
    gateway.event(Some(CHAT), kind, payload);
}

fn lists(gateway: &FakeGateway, processes: &[(&str, &str)]) {
    let listed = processes
        .iter()
        .map(|(id, command)| process(id, &listed(command), "running", 1));
    runs(gateway, listed.collect(), Vec::new());
}

#[test]
fn a_task_holds_the_whole_goal_and_the_whole_short_command() {
    let gateway = FakeGateway::start(state("slow"));
    let goal = format!("Check the index {}\nThen report.", "y".repeat(100));
    runs(
        &gateway,
        vec![process("proc-1", "sleep 60\necho done", "running", 9)],
        vec![subagent("sub-1", &goal, now_ms())],
    );

    let harness = opened(&gateway);
    wait_for("the tasks", || tasks(&harness).len() == 2);

    assert_eq!(
        details(&harness),
        [whole("sleep 60\necho done"), whole(&goal)]
    );
}

#[test]
fn a_cut_command_is_recovered_from_the_history() {
    let command = long_command("sleep 60");
    let gateway = with_rows(vec![
        row(1, "user", "Run it."),
        row(2, "assistant", "Running."),
        terminal_row(&command),
    ]);
    lists(&gateway, &[("proc-1", &command)]);

    let harness = opened(&gateway);

    wait_for("the whole command", || {
        details(&harness) == [whole(&command)]
    });
}

#[test]
fn a_cut_command_that_nothing_knows_says_that_it_is_cut() {
    let command = long_command("sleep 60");
    let gateway = with_rows(vec![
        row(1, "assistant", "Running."),
        terminal_row(&long_command("").replace("for part", "for other")),
    ]);
    lists(&gateway, &[("proc-1", &command)]);

    let harness = opened(&gateway);
    wait_for("the task", || tasks(&harness).len() == 1);

    assert_eq!(details(&harness), [cut(&command)]);
}

#[test]
fn two_known_commands_with_that_start_are_not_guessed_between() {
    let command = long_command("sleep 60");
    let gateway = with_rows(vec![
        row(1, "assistant", "Running."),
        terminal_row(&command),
        terminal_row(&long_command("sleep 90")),
    ]);
    lists(&gateway, &[("proc-1", &command)]);

    let harness = opened(&gateway);
    wait_for("the task", || tasks(&harness).len() == 1);

    assert_eq!(details(&harness), [cut(&command)]);
}

#[test]
fn a_tool_that_starts_gives_the_command_and_one_that_ends_names_the_process() {
    let gateway = FakeGateway::start(state("slow"));
    runs(&gateway, Vec::new(), Vec::new());
    let harness = opened(&gateway);
    gateway.called("subagent.list");
    let (first, second) = (long_command("sleep 60"), long_command("sleep 90"));

    let call =
        |command: &str| json!({"name": "terminal", "args": {"command": command}, "result": null});
    lists(&gateway, &[("proc-1", &first)]);
    told(&gateway, "tool.start", call(&first));
    told(
        &gateway,
        "status.update",
        json!({"kind": "process", "text": ""}),
    );
    wait_for("the first command", || details(&harness) == [whole(&first)]);

    lists(&gateway, &[("proc-1", &first), ("proc-2", &second)]);
    told(
        &gateway,
        "tool.complete",
        json!({"name": "terminal", "args": {"command": second}, "result": {"session_id": "proc-2"}}),
    );
    // The first keeps what it had, though the start now fits two commands.
    wait_for("both commands", || {
        details(&harness) == [whole(&first), whole(&second)]
    });
}

#[test]
fn the_history_that_arrives_later_completes_a_task() {
    let command = long_command("sleep 60");
    let mut rows = vec![row(1, "assistant", "Running."), terminal_row(&command)];
    rows.extend((2..=300).map(|id| row(id, "assistant", "More.")));
    let gateway = with_rows(rows);
    lists(&gateway, &[("proc-1", &command)]);
    let harness = opened(&gateway);
    wait_for("the task", || tasks(&harness).len() == 1);
    assert_eq!(details(&harness), [cut(&command)]);

    harness.core.load_older(CHAT.into()).unwrap();

    wait_for("the whole command", || {
        details(&harness) == [whole(&command)]
    });
}
