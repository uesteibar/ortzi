//! What the core takes up on a new connection.

use std::thread;
use std::time::Duration;

use crate::support::Harness;
use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use ortzi_core::Mark;
use serde_json::json;

/// Long enough for a call that is on its way to arrive.
const QUIET: Duration = Duration::from_millis(300);

/// The sessions that connections after the one numbered `last` resumed.
fn resumed_since(gateway: &FakeGateway, last: u32) -> Vec<String> {
    let state = gateway.state.lock().unwrap();
    let resumed = state.resumed.iter().filter(|(number, _)| *number > last);
    resumed.map(|(_, session)| session.clone()).collect()
}

/// Cuts the connection, and returns the sessions that the new one resumes, sorted, when at
/// least `expected` are in and no more come.
fn resumed_after_a_drop(gateway: &FakeGateway, expected: usize) -> Vec<String> {
    let last = gateway.state.lock().unwrap().dials;
    gateway.drop_clients();
    wait_for("the sessions to be resumed", || {
        resumed_since(gateway, last).len() >= expected
    });
    thread::sleep(QUIET);
    let mut resumed = resumed_since(gateway, last);
    resumed.sort();
    resumed
}

fn close(harness: &Harness, id: &str) {
    harness.core.close_conversation(id.to_string()).unwrap();
}

/// A turn of another client starts in a session, as the gateway tells of it.
fn another_starts(gateway: &FakeGateway, harness: &Harness, id: &str) {
    gateway.emit(&json!({"jsonrpc": "2.0", "method": "event", "params": {
        "type": "message.start", "session_id": id, "admission_id": "adm-other",
        "payload": {"turn_id": "t9"},
    }}));
    let pending = json!([{"admission_id": "adm-other", "input_id": "other", "text": "Theirs.",
        "status": "started", "steering": false}]);
    gateway.event(
        Some(id),
        "session.info",
        json!({"running": true, "pending": pending}),
    );
    wait_for_lines(harness, id, &["user: Theirs."]);
}

#[test]
fn a_turn_that_ended_while_its_conversation_was_left_aside_shows_no_more() {
    let gateway = FakeGateway::start(state("atlas-2"));
    let harness = opened(&gateway, "atlas-1");
    another_starts(&gateway, &harness, "atlas-1");
    open(&harness, CHAT);
    close(&harness, "atlas-1");
    let mark = || harness.session("alpha", "atlas-1").expect("its row").mark;
    assert_eq!(mark(), Mark::Working);

    // The gateway says that nothing runs there.
    resumed_after_a_drop(&gateway, 1);
    wait_for_listing(&gateway);

    assert_eq!(mark(), Mark::None);
}

#[test]
fn a_new_connection_takes_up_only_what_is_open() {
    let gateway = FakeGateway::start(state("atlas-2"));
    let harness = opened(&gateway, CHAT);
    open(&harness, "atlas-1");
    open(&harness, "atlas-2");
    close(&harness, "atlas-1");
    close(&harness, "atlas-2");

    assert_eq!(resumed_after_a_drop(&gateway, 1), [CHAT]);
}

#[test]
fn a_turn_that_he_started_is_taken_up_when_its_conversation_is_closed() {
    let gateway = FakeGateway::start(state("atlas-2"));
    let harness = mid_turn(&gateway, "atlas-1");
    open(&harness, CHAT);
    close(&harness, "atlas-1");

    assert_eq!(resumed_after_a_drop(&gateway, 2), ["atlas-1", CHAT]);
}

#[test]
fn a_turn_of_another_client_is_not_his() {
    let gateway = FakeGateway::start(state("atlas-2"));
    let harness = opened(&gateway, "atlas-1");
    another_starts(&gateway, &harness, "atlas-1");
    open(&harness, CHAT);
    close(&harness, "atlas-1");

    assert_eq!(resumed_after_a_drop(&gateway, 1), [CHAT]);
}

#[test]
fn a_turn_that_he_steered_is_taken_up() {
    let gateway = FakeGateway::start(state("atlas-2"));
    let harness = opened(&gateway, "atlas-1");
    another_starts(&gateway, &harness, "atlas-1");
    harness
        .core
        .send("atlas-1".into(), "Shorter.".into(), None)
        .unwrap();
    gateway.called("session.redirect");
    open(&harness, CHAT);
    close(&harness, "atlas-1");

    assert_eq!(resumed_after_a_drop(&gateway, 2), ["atlas-1", CHAT]);
}

#[test]
fn a_message_of_his_that_waits_in_the_queue_is_taken_up() {
    let gateway = FakeGateway::start(state("atlas-2"));
    let harness = opened(&gateway, "atlas-1");
    another_starts(&gateway, &harness, "atlas-1");
    harness
        .core
        .queue("atlas-1".into(), "Then this.".into())
        .unwrap();
    gateway.called("prompt.submit");
    open(&harness, CHAT);
    close(&harness, "atlas-1");

    assert_eq!(resumed_after_a_drop(&gateway, 2), ["atlas-1", CHAT]);
}
