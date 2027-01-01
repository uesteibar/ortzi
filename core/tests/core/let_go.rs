//! What the core lets go of: a conversation that is closed and has nothing of his under way.

use std::sync::Arc;
use std::thread::sleep;
use std::time::Duration;

use crate::support::Harness;
use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use ortzi_core::*;
use serde_json::{Value, json};

const ATLAS: &str = "atlas-1";

/// How long a closed conversation is kept in these tests.
const KEPT: Duration = Duration::from_millis(100);
/// Long after that, also on a slow machine: what is not let go by now is kept.
const LONG_AFTER: Duration = Duration::from_millis(1500);

const QUICK: GatewayTiming = GatewayTiming {
    let_go: KEPT,
    ..FAST
};

fn stored() -> Vec<Value> {
    vec![
        row(1, "user", "Index it."),
        row(2, "assistant", "Done."),
        row(3, "user", "And again."),
        row(4, "assistant", "Done again."),
    ]
}

const STORED: [&str; 4] = [
    "user: Index it.",
    "reply: Done.",
    "user: And again.",
    "reply: Done again.",
];

fn gateway() -> FakeGateway {
    let mut state = state("atlas-2");
    state.rows.insert(ATLAS.into(), json!(stored()));
    FakeGateway::start(state)
}

/// A core that lets go fast, with one conversation that was opened.
fn opened_atlas(gateway: &FakeGateway) -> Harness {
    let harness = connect_with(gateway, Arc::new(SystemClock), QUICK);
    harness.core.wait_online(PATIENCE).expect("online");
    open(&harness, ATLAS);
    wait_for_lines(&harness, ATLAS, &STORED);
    harness
}

fn close(harness: &Harness) {
    harness.core.close_conversation(ATLAS.into()).unwrap();
}

/// Reads the conversation until it has no rows. The read that finds that asks for them again.
fn wait_until_let_go(harness: &Harness) {
    wait_for("the rows to be let go", || {
        harness.conversation(ATLAS).items.is_empty()
    });
}

#[test]
fn the_rows_of_a_closed_conversation_are_let_go() {
    let gateway = gateway();
    let harness = opened_atlas(&gateway);

    close(&harness);
    sleep(LONG_AFTER);

    assert_eq!(harness.conversation(ATLAS).items, []);
}

#[test]
fn the_row_of_a_bot_says_what_it_said_after_its_chat_was_let_go() {
    let gateway = gateway();
    let harness = opened_atlas(&gateway);
    open(&harness, CHAT);
    // The listing knows an older line than the rows do.
    wait_for("the rows", || {
        harness.bot("alpha").chat.preview == "Hi, how can I help?"
    });

    harness.core.close_conversation(CHAT.into()).unwrap();
    sleep(LONG_AFTER);
    wait_for_listing(&gateway);

    assert_eq!(harness.bot("alpha").chat.preview, "Hi, how can I help?");
    assert_eq!(harness.conversation(CHAT).items, []);
}

#[test]
fn an_open_conversation_is_kept() {
    let gateway = gateway();
    let harness = opened_atlas(&gateway);

    sleep(LONG_AFTER);

    wait_for_lines(&harness, ATLAS, &STORED);
}

#[test]
fn a_conversation_with_a_turn_of_his_is_kept_until_the_turn_is_over() {
    let gateway = gateway();
    let harness = opened_atlas(&gateway);
    harness.core.send(ATLAS.into(), "Go.".into(), None).unwrap();
    gateway.called("prompt.submit");
    let say = |kind, payload| gateway.event(Some(ATLAS), kind, payload);
    say("message.start", json!({"turn_id": "t1"}));
    let delta = json!({"text": "First.", "turn_id": "t1", "segment": 0, "offset": 0});
    say("message.delta", delta);

    close(&harness);
    sleep(LONG_AFTER);
    let lines: Vec<&str> = STORED
        .into_iter()
        .chain(["user: Go.", "replying: First."])
        .collect();
    wait_for_lines(&harness, ATLAS, &lines);

    say(
        "message.complete",
        json!({"text": "First.", "turn_id": "t1", "status": "complete"}),
    );
    wait_until_let_go(&harness);
}

#[test]
fn a_conversation_that_was_let_go_opens_to_the_same_rows() {
    let gateway = gateway();
    let harness = opened_atlas(&gateway);
    let before = ids(&harness, ATLAS);

    close(&harness);
    wait_until_let_go(&harness);
    open(&harness, ATLAS);

    wait_for_lines(&harness, ATLAS, &STORED);
    assert_eq!(ids(&harness, ATLAS), before);
}

/// Another client runs a turn. A stock gateway goes on to send its events.
fn another_runs_a_turn(gateway: &FakeGateway) {
    let say = |kind, payload| gateway.event(Some(ATLAS), kind, payload);
    say("message.start", json!({"turn_id": "t9"}));
    say(
        "message.delta",
        json!({"text": "Theirs.", "turn_id": "t9", "segment": 0, "offset": 0}),
    );
    say(
        "message.complete",
        json!({"text": "Theirs.", "turn_id": "t9", "status": "complete"}),
    );
}

#[test]
fn the_events_of_a_conversation_that_was_let_go_bring_nothing_back() {
    let gateway = gateway();
    let harness = opened_atlas(&gateway);
    close(&harness);
    sleep(LONG_AFTER);

    another_runs_a_turn(&gateway);
    wait_for_listing(&gateway);

    assert_eq!(harness.conversation(ATLAS).items, []);
}

#[test]
fn a_read_that_is_answered_late_does_not_bring_the_rows_back() {
    const READ: &str = "session.transcript";
    let gateway = gateway();
    let harness = opened_atlas(&gateway);
    // Opening it again reads its end again, and the answer takes its time.
    gateway.arrived();
    gateway.state.lock().unwrap().holding = vec![READ.to_string()];
    open(&harness, ATLAS);
    wait_for("the read", || gateway.calls(READ) > 0);

    close(&harness);
    sleep(LONG_AFTER);
    gateway.release();
    wait_for_listing(&gateway);

    assert_eq!(harness.conversation(ATLAS).items, []);
}

#[test]
fn a_turn_that_ran_while_it_was_let_go_is_in_its_place() {
    let gateway = gateway();
    let harness = opened_atlas(&gateway);
    close(&harness);
    sleep(LONG_AFTER);

    another_runs_a_turn(&gateway);
    let mut rows = stored();
    rows.push(row(5, "user", "More."));
    rows.push(row(6, "assistant", "Theirs."));
    gateway
        .state
        .lock()
        .unwrap()
        .rows
        .insert(ATLAS.into(), json!(rows));
    open(&harness, ATLAS);

    let lines: Vec<&str> = STORED
        .into_iter()
        .chain(["user: More.", "reply: Theirs."])
        .collect();
    wait_for_lines(&harness, ATLAS, &lines);
}

#[test]
fn a_request_of_a_conversation_that_was_let_go_shows() {
    let gateway = gateway();
    let harness = opened_atlas(&gateway);
    close(&harness);
    sleep(LONG_AFTER);

    let asked = json!({"kind": "approval", "prompt_id": "p1", "command": "make"});
    gateway.prompt(ATLAS, asked);

    wait_for("the row that needs him", || {
        let needs = harness.roster().needs_you;
        needs.iter().any(|n| n.conversation_id == ATLAS)
    });
}
