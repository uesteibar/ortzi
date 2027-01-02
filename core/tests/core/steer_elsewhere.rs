//! A steer of another device. The gateway stores it while the turn runs, and no event names it:
//! the rows show it. The rows and the frames have the shapes that a rig sends.

use crate::one_shot::{EPOCH, ID, complete, event, reconnect, say};
use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use crate::support::{Harness, transcript};
use serde_json::{Value, json};
use std::thread::sleep;
use std::time::Duration;

/// The submission id of the message that started the turn, which the other device sent.
const ASKED: &str = "s1";

fn delta(segment: u32, offset: usize, text: &str) -> Value {
    let payload = json!({"text": text, "turn_id": "t1", "segment": segment, "offset": offset});
    event("message.delta", payload)
}

/// The full text of a segment. It ends the segment.
fn interim(segment: u32, text: &str) -> Value {
    let payload = json!({"text": text, "turn_id": "t1", "segment": segment});
    event("message.interim", payload)
}

fn tool() -> Value {
    event("tool.start", json!({"tool_id": "1", "name": "terminal"}))
}

/// The gateway asks the model again, which it does after it has stored a steer.
fn next_step() -> Value {
    event("agent.step", json!({"iteration": 2}))
}

/// The message of the other device that started the turn.
fn asked(submission: &Value) -> Value {
    let mut asked = row(1, "user", "Go.");
    asked["display_metadata"] =
        json!({"submission_id": submission, "gateway_input_owner": "owner"});
    asked
}

/// A steer that ended a reply: a message like any other, but that it has no owner.
fn redirect(id: u32, text: &str) -> Value {
    let mut steer = row(id, "user", text);
    steer["display_metadata"] = json!({"submission_id": format!("steer-{id}")});
    steer
}

/// A steer that arrived while a command ran.
fn during_a_command(id: u32, text: &str) -> Value {
    let mut steer = redirect(id, text);
    steer["display_kind"] = json!("steer");
    steer
}

fn said(id: u32, text: &str) -> Value {
    row(id, "assistant", text)
}

fn store(gateway: &FakeGateway, rows: &[Value]) {
    let mut state = gateway.state.lock().unwrap();
    state.rows.insert(ID.into(), json!(rows));
}

/// The chat is opened while its turn runs. `replay`: what the gateway still has of its events.
fn opened_mid_turn(gateway: &FakeGateway, replay: Value) -> Harness {
    {
        let mut state = gateway.state.lock().unwrap();
        let input = json!({"admission_id": "a1", "input_id": ASKED, "text": "Go.",
            "status": "started"});
        let resumed = json!({"session_id": ID, "running": true, "pending": [input],
            "replay_epoch": EPOCH});
        state.answers.insert("session.resume".into(), resumed);
        state.answers.insert("session.events.since".into(), replay);
    }
    let harness = opened(gateway, ID);
    // Seen, so that a wait for a later replay does not take this one for it.
    gateway.called("session.events.since");
    gateway.state.lock().unwrap().answers.clear();
    harness
}

fn lost() -> Value {
    json!({"events": [], "truncated": true, "snapshot_required": true})
}

fn reads(harness: &Harness, lines: &[&str]) {
    wait_for_lines(harness, ID, lines);
}

/// The chat is open while the turn of the other device runs, and has heard its first words.
fn watching(gateway: &FakeGateway) -> Harness {
    store(gateway, &[asked(&json!(ASKED))]);
    let harness = opened_mid_turn(gateway, json!({"events": []}));
    say(
        gateway,
        &[delta(0, 0, "First."), interim(0, "First."), tool()],
    );
    say(gateway, &[delta(1, 0, "Second,")]);
    reads(
        &harness,
        &["user: Go.", "reply: First.", "replying: Second,"],
    );
    harness
}

/// What is said and stored after the steer stands below it, once.
const ALL: [&str; 6] = [
    "user: Go.",
    "reply: First.",
    "reply: Second,",
    "steer: And this.",
    "reply: Third.",
    "reply: Fourth.",
];

/// The same while the last message streams.
fn streaming_all() -> [&'static str; 6] {
    let mut lines = ALL;
    lines[5] = "replying: Fourth.";
    lines
}

fn rows_after_the_steer(steer: Value) -> Vec<Value> {
    vec![
        asked(&json!(ASKED)),
        said(2, "First."),
        said(3, "Second,"),
        steer,
        said(5, "Third."),
    ]
}

/// The turn ends, its rows are read, and nothing moves.
fn ends_with_nothing_moved(gateway: &FakeGateway, harness: &Harness, mut rows: Vec<Value>) {
    let live = said_ids(harness, ID);
    rows.push(said(6, "Fourth."));
    store(gateway, &rows);
    complete(gateway, &json!(ASKED), "Fourth.", 6);
    wait_for("the end", || harness.conversation(ID).status.is_none());
    reads(harness, &ALL);
    assert_eq!(said_ids(harness, ID), live);
}

#[test]
fn a_chat_opened_mid_turn_shows_the_steer_and_what_follows_it_when_the_start_is_gone() {
    for steer in [redirect, during_a_command] {
        let gateway = FakeGateway::start(state(ID));
        let rows = rows_after_the_steer(steer(4, "And this."));
        store(&gateway, &rows);

        let harness = opened_mid_turn(&gateway, lost());

        reads(&harness, &ALL[..5]);
        say(&gateway, &[delta(3, 0, "Fourth.")]);
        reads(&harness, &streaming_all());
        ends_with_nothing_moved(&gateway, &harness, rows);
    }
}

#[test]
fn a_chat_opened_mid_turn_splits_the_reply_that_the_ring_still_holds() {
    // A steer that ends a reply: what follows goes on in the same segment. One that arrives
    // while a command runs: it goes on in the next one.
    let ended = vec![
        delta(1, 0, "Second,"),
        delta(1, 7, "\n\nThird."),
        interim(1, "Third."),
    ];
    let waited = vec![
        delta(1, 0, "Second,"),
        interim(1, "Second,"),
        tool(),
        delta(2, 0, "Third."),
        interim(2, "Third."),
    ];
    let steers = [
        (redirect(4, "And this."), ended, 3),
        (during_a_command(4, "And this."), waited, 3),
    ];
    for (steer, since, last) in steers {
        let gateway = FakeGateway::start(state(ID));
        let rows = rows_after_the_steer(steer);
        store(&gateway, &rows);
        let mut events = vec![delta(0, 0, "First."), interim(0, "First."), tool()];
        events.extend(since);

        let harness = opened_mid_turn(&gateway, json!({"events": events}));

        reads(&harness, &ALL[..5]);
        say(&gateway, &[tool(), delta(last, 0, "Fourth.")]);
        reads(&harness, &streaming_all());
        ends_with_nothing_moved(&gateway, &harness, rows);
    }
}

#[test]
fn an_open_chat_shows_a_steer_of_another_device_when_the_bot_goes_on() {
    let ended = [delta(1, 7, "\n\nThird."), interim(1, "Third.")];
    let waited = [
        interim(1, "Second,"),
        delta(2, 0, "Third."),
        interim(2, "Third."),
    ];
    let steers = [
        (redirect(4, "And this."), &ended[..], 3),
        (during_a_command(4, "And this."), &waited[..], 3),
    ];
    for (steer, since, last) in steers {
        let gateway = FakeGateway::start(state(ID));
        let harness = watching(&gateway);

        let rows = rows_after_the_steer(steer);
        store(&gateway, &rows[..4]);
        say(&gateway, &[next_step()]);

        reads(
            &harness,
            &[
                "user: Go.",
                "reply: First.",
                "reply: Second,",
                "steer: And this.",
            ],
        );
        say(&gateway, since);
        reads(&harness, &ALL[..5]);
        store(&gateway, &rows);
        say(&gateway, &[tool(), next_step(), delta(last, 0, "Fourth.")]);
        reads(&harness, &streaming_all());
        ends_with_nothing_moved(&gateway, &harness, rows);
    }
}

#[test]
fn a_chat_that_lost_the_connection_shows_the_steer_and_what_follows_it() {
    let gateway = FakeGateway::start(state(ID));
    let harness = watching(&gateway);
    let rows = rows_after_the_steer(redirect(4, "And this."));
    store(&gateway, &rows);

    reconnect(&gateway, lost());

    reads(&harness, &ALL[..5]);
    say(&gateway, &[delta(3, 0, "Fourth.")]);
    reads(&harness, &streaming_all());
    ends_with_nothing_moved(&gateway, &harness, rows);
}

#[test]
fn a_chat_that_was_paused_shows_the_steer_when_it_is_back() {
    let gateway = FakeGateway::start(state(ID));
    let harness = watching(&gateway);
    harness.core.pause();
    let rows = rows_after_the_steer(redirect(4, "And this."));
    store(&gateway, &rows);
    let events = [next_step(), delta(1, 7, "\n\nThird."), interim(1, "Third.")];
    say(&gateway, &events);
    // Heard, and not read.
    reads(&harness, &["user: Go.", "reply: First.", "reply: Second,"]);
    gateway.arrived();
    sleep(Duration::from_millis(300));
    assert_eq!(gateway.calls("session.transcript"), 0);

    harness.core.resume();

    reads(&harness, &ALL[..5]);
}

#[test]
fn the_device_that_steered_shows_its_steer_once_when_it_reads_the_rows() {
    let gateway = FakeGateway::start(state(ID));
    let harness = opened(&gateway, ID);
    harness.core.send(ID.into(), "Go.".into(), None).unwrap();
    let submission = gateway.called("prompt.submit")["submission_id"].clone();
    say(&gateway, &[delta(0, 0, "First.")]);
    reads(&harness, &["user: Go.", "replying: First."]);
    harness
        .core
        .send(ID.into(), "And this.".into(), None)
        .unwrap();
    let steer = gateway.called("session.redirect")["text"].clone();
    assert_eq!(steer, "And this.");
    let split = ["user: Go.", "reply: First.", "steer: And this."];
    reads(&harness, &split);

    let mut row_of_steer = redirect(3, "And this.");
    row_of_steer["display_metadata"]["submission_id"] = json!("as the gateway names it");
    store(
        &gateway,
        &[asked(&submission), said(2, "First."), row_of_steer],
    );
    say(&gateway, &[next_step()]);
    gateway.called("session.transcript");
    say(&gateway, &[delta(0, 6, "\n\nThird.")]);

    let mut after = split.to_vec();
    after.push("replying: Third.");
    reads(&harness, &after);
    assert_eq!(transcript(&harness.conversation(ID)), after);
}

#[test]
fn a_subagent_that_started_after_the_steer_stands_below_it() {
    let gateway = FakeGateway::start(state(ID));
    let call = json!({"role": "tool", "name": "delegate_task", "tool_call_id": "c1",
        "args": {"tasks": [{"goal": "Count the boats"}]}});
    let mut rows = rows_after_the_steer(redirect(4, "And this."));
    // The bot said nothing before the call.
    rows[4] = said(5, "");
    rows.push(call);
    store(&gateway, &rows);

    let harness = opened_mid_turn(&gateway, lost());

    let mut expected = ALL[..4].to_vec();
    expected.push("subagents: Count the boats Ended");
    reads(&harness, &expected);
}

/// Another device queued a message and removed it again, which the gateway ends with a
/// completion of its own. The turn that this device opened the chat in runs on.
#[test]
fn a_message_that_another_device_removed_does_not_end_the_turn_opened_while_it_runs() {
    let gateway = FakeGateway::start(state(ID));
    let mut calling = said(2, "First.");
    calling["tool_calls"] = json!([{"id": "c1",
        "function": {"name": "terminal", "arguments": "{\"command\": \"make\"}"}}]);
    let mut result = row(3, "tool", "done");
    result["tool_call_id"] = json!("c1");
    store(&gateway, &[asked(&json!(ASKED)), calling, result]);
    let harness = opened_mid_turn(&gateway, lost());
    let before = ["user: Go.", "reply: First."];
    reads(&harness, &before);

    let removed = json!({"text": "", "content": "", "admission_id": "a2",
        "outcome": "cancelled"});
    say(&gateway, &[event("message.complete", removed)]);
    say(&gateway, &[delta(1, 0, "Second,")]);

    reads(
        &harness,
        &["user: Go.", "reply: First.", "replying: Second,"],
    );
    assert_eq!(status(&harness, ID).as_deref(), Some("Writing the reply"));
}
