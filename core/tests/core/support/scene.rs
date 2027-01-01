//! A fake gateway with the three bots of the tests, and a core that is signed in to it.

#![allow(dead_code)]

use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use ortzi_core::*;
use serde_json::{Value, json};

use super::fake_gateway::{FakeGateway, State, TOKEN};
use super::{Harness, Recorder, transcript};

pub const VERSIONS: [&str; 2] = ["1.0.5", "1.1.2"];
pub const PATIENCE: Duration = Duration::from_secs(10);
pub const CHAT: &str = "chat-alpha";
/// 2026-12-28, in seconds, as the gateway gives times.
pub const THEN: f64 = 1_798_490_000.0;

/// Fast gateway loop intervals for tests; product defaults stay untouched.
pub const FAST: GatewayTiming = GatewayTiming {
    tick: Duration::from_millis(10),
    refresh_gap: Duration::from_millis(20),
    poll: Duration::from_millis(60),
    first_retry: Duration::from_millis(10),
    longest_retry: Duration::from_millis(40),
    beside: Duration::from_millis(500),
    gap: Duration::from_millis(100),
    // Long: a busy machine can keep the fake gateway from answering. A test of these has its own.
    silence: Duration::from_secs(10),
    check: Duration::from_secs(10),
    sleep: Duration::from_secs(10),
    task_poll: Duration::from_millis(80),
    task_gap: Duration::from_millis(30),
    // Long: the tests of the quota have their own.
    quota_again: Duration::from_secs(600),
    quota_last: Duration::from_secs(600),
    quota_gap: Duration::from_secs(600),
    // Long: the tests of what is let go have their own.
    let_go: Duration::from_secs(600),
    // Long: a busy machine can hold the next event back. The test of it has its own.
    step_stays: Duration::from_secs(600),
    typed: Duration::from_millis(50),
    keep_gap: Duration::from_millis(20),
    // Long: the tests of it have their own.
    notice_window: Duration::from_secs(600),
};

pub fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !done() {
        assert!(Instant::now() < deadline, "never happened: {what}");
        sleep(Duration::from_millis(5));
    }
}

/// Waits until the conversation reads as these lines.
pub fn wait_for_lines(harness: &Harness, id: &str, lines: &[&str]) {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let now = transcript(&harness.conversation(id));
        if now == lines {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "the conversation never read {lines:#?}, it reads {now:#?}"
        );
        sleep(Duration::from_millis(5));
    }
}

/// How many times the roster was listed.
pub fn listings(gateway: &FakeGateway) -> usize {
    let state = gateway.state.lock().unwrap();
    state
        .seen
        .iter()
        .filter(|r| r.starts_with("get /api/profiles/sessions"))
        .count()
}

/// Triggers a listing and waits until a follow-up listing starts, proving the first listing was
/// fetched and applied by the engine.
pub fn wait_for_listing(gateway: &FakeGateway) {
    let before = listings(gateway);
    gateway.event(None, "sessions.changed", json!({}));
    wait_for("a listing", || listings(gateway) > before);
    let after_first = listings(gateway);
    gateway.event(None, "sessions.changed", json!({}));
    wait_for("the listing applied", || listings(gateway) > after_first);
}

pub fn ids(harness: &Harness, id: &str) -> Vec<String> {
    let conversation = harness.conversation(id);
    conversation.items.into_iter().map(|i| i.id).collect()
}

/// The same without the line of what a turn did, which comes when the turn is over.
pub fn said_ids(harness: &Harness, id: &str) -> Vec<String> {
    let mut items = harness.conversation(id).items;
    items.retain(|item| !matches!(item.body, ItemBody::Worked { .. }));
    items.into_iter().map(|i| i.id).collect()
}

/// A row of a tool that ran.
pub fn ran(call: &str, tool: &str, args: &Value) -> Value {
    json!({
        "role": "tool", "name": tool, "tool_call_id": call, "args": args,
        "timestamp": THEN - 10.0,
    })
}

pub fn status(harness: &Harness, id: &str) -> Option<String> {
    harness.conversation(id).status.map(|s| s.text)
}

pub fn profile(name: &str, chat: Option<&str>) -> Value {
    let canonical = chat.map(|id| json!({"id": id, "preview": "Hi.", "last_active": THEN}));
    json!({"name": name, "display_name": "", "canonical_session": canonical})
}

pub fn session(id: &str, profile: &str, title: &str, minutes: f64) -> Value {
    json!({
        "id": id, "profile": profile, "source": "local", "title": title, "preview": "Go.",
        "hidden": 0, "archived": false, "pinned": false,
        "last_active": THEN - minutes * 60.0,
    })
}

pub fn project(id: &str, label: &str, sessions: &[&str]) -> Value {
    json!({
        "id": id, "label": label, "path": format!("/work/{label}"), "isNoProject": false,
        "sessionIds": sessions, "profile": "alpha",
    })
}

pub fn row(id: u32, role: &str, text: &str) -> Value {
    json!({"row_id": id, "role": role, "text": text, "timestamp": THEN - 10.0})
}

pub fn state(extra_session: &str) -> State {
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

pub fn connect(gateway: &FakeGateway) -> Harness {
    connect_with(gateway, Arc::new(SystemClock), FAST)
}

pub fn connect_with(
    gateway: &FakeGateway,
    clock: Arc<dyn Clock>,
    timing: GatewayTiming,
) -> Harness {
    let recorder = Arc::new(Recorder::default());
    let core = OrtziCore::gateway_with_timing(
        recorder.clone(),
        clock,
        gateway.url.clone(),
        TOKEN.to_string(),
        None,
        timing,
    )
    .expect("a core");
    Harness {
        core,
        clock: Arc::new(ManualClock::new(0)),
        recorder,
    }
}

pub fn online(gateway: &FakeGateway) -> Harness {
    let harness = connect(gateway);
    harness.core.wait_online(PATIENCE).expect("online");
    harness
}

/// Opens a session and waits for its rows.
pub fn opened(gateway: &FakeGateway, id: &str) -> Harness {
    let harness = online(gateway);
    open(&harness, id);
    harness
}

pub fn open(harness: &Harness, id: &str) {
    harness.core.open_conversation(id.to_string()).unwrap();
    harness.core.wait_loaded(id, PATIENCE).unwrap();
}

/// Opens a session and lets a turn run in it, which has said one word.
pub fn mid_turn(gateway: &FakeGateway, id: &str) -> Harness {
    let harness = opened(gateway, id);
    run_a_turn(gateway, &harness, id);
    harness
}

pub fn run_a_turn(gateway: &FakeGateway, harness: &Harness, id: &str) {
    harness.core.send(id.into(), "Go.".into(), None).unwrap();
    gateway.called("prompt.submit");
    let say = |kind, payload| gateway.event(Some(id), kind, payload);
    say("message.start", json!({"turn_id": "t1"}));
    let delta = json!({"text": "First.", "turn_id": "t1", "segment": 0, "offset": 0});
    say("message.delta", delta);
    wait_for_lines(harness, id, &["user: Go.", "replying: First."]);
}
