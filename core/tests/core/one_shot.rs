//! A one-shot turn (`finite` on `prompt.submit`) sends no `message.interim`. Its segment stays 0,
//! the offset runs on over the whole turn, and a delta with no text says where a message ends.
//! The frames have the shapes that a rig sends.

use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use crate::support::{Harness, transcript};
use serde_json::{Value, json};

pub(crate) const ID: &str = "slow";
pub(crate) const EPOCH: &str = "epoch-1";

/// The messages of the turn, as they stream. Each after the first starts with a blank line.
const FIRST: &str = "First.";
const SECOND: &str = "\n\nSecond.";
const THIRD: &str = "\n\nThird.";

pub(crate) fn event(kind: &str, payload: Value) -> Value {
    json!({"type": kind, "session_id": ID, "payload": payload})
}

pub(crate) fn started() -> Value {
    let mut start = event("message.start", json!({"turn_id": "t1"}));
    start["admission_id"] = json!("a1");
    start
}

fn delta(offset: usize, text: &str) -> Value {
    let payload = json!({"text": text, "turn_id": "t1", "segment": 0, "offset": offset});
    event("message.delta", payload)
}

/// The message that streams is complete.
fn ends() -> Value {
    event("message.delta", json!({"text": null}))
}

fn tool() -> Value {
    event("tool.start", json!({"tool_id": "1", "name": "terminal"}))
}

pub(crate) fn say(gateway: &FakeGateway, events: &[Value]) {
    for event in events {
        gateway.emit(&json!({"jsonrpc": "2.0", "method": "event", "params": event}));
    }
}

fn reads(harness: &Harness, lines: &[&str]) {
    wait_for_lines(harness, ID, lines);
}

/// The stored rows of the turn: his message, and the messages that are saved by now.
pub(crate) fn save(gateway: &FakeGateway, submission: &Value, messages: &[&str]) {
    let mut asked = row(1, "user", "Go.");
    asked["display_metadata"] = json!({"submission_id": submission});
    let said = (2..)
        .zip(messages)
        .map(|(id, text)| row(id, "assistant", text));
    let rows: Vec<Value> = [asked].into_iter().chain(said).collect();
    let mut state = gateway.state.lock().unwrap();
    state.rows.insert(ID.into(), json!(rows));
}

/// He sends a message, and the gateway runs it as a one-shot.
fn sent(gateway: &FakeGateway) -> (Harness, Value) {
    let harness = opened(gateway, ID);
    harness.core.send(ID.into(), "Go.".into(), None).unwrap();
    let submission = gateway.called("prompt.submit")["submission_id"].clone();
    (harness, submission)
}

/// The connection is lost and made again. The turn still runs, and this is what the gateway has
/// to say about what was missed.
pub(crate) fn reconnect(gateway: &FakeGateway, replay: Value) {
    {
        let mut state = gateway.state.lock().unwrap();
        let resumed = json!({"session_id": ID, "running": true, "replay_epoch": EPOCH});
        state.answers.insert("session.resume".into(), resumed);
        state.answers.insert("session.events.since".into(), replay);
    }
    gateway.drop_clients();
    gateway.called("session.events.since");
    // The answers were for this once: the turn does not run for ever.
    gateway.state.lock().unwrap().answers.clear();
}

pub(crate) fn complete(gateway: &FakeGateway, submission: &Value, text: &str, final_row: u32) {
    let persisted = json!({"submission_id": submission, "final_assistant_row_id": final_row});
    let payload = json!({"text": text, "turn_id": "t1", "persisted_turn": persisted});
    say(gateway, &[event("message.complete", payload)]);
}

#[test]
fn each_message_of_a_one_shot_turn_is_its_own_bubble() {
    let gateway = FakeGateway::start(state(ID));
    let (harness, submission) = sent(&gateway);

    say(&gateway, &[started(), delta(0, "Fir"), delta(3, "st.")]);
    reads(&harness, &["user: Go.", "replying: First."]);
    say(&gateway, &[ends()]);
    reads(&harness, &["user: Go.", "reply: First."]);
    say(&gateway, &[tool(), delta(6, SECOND)]);
    reads(
        &harness,
        &["user: Go.", "reply: First.", "replying: Second."],
    );
    say(&gateway, &[ends(), tool(), delta(15, THIRD)]);
    let three = [
        "user: Go.",
        "reply: First.",
        "reply: Second.",
        "replying: Third.",
    ];
    reads(&harness, &three);
    let live = ids(&harness, ID);

    // The end, before its rows are there: nothing is written over.
    gateway
        .state
        .lock()
        .unwrap()
        .holding
        .push("session.transcript".into());
    save(&gateway, &submission, &["First.", "Second.", "Third."]);
    complete(&gateway, &submission, "Third.", 4);
    gateway.called("session.transcript");
    assert_eq!(transcript(&harness.conversation(ID)), three);
    assert_eq!(ids(&harness, ID), live);

    gateway.state.lock().unwrap().holding.clear();
    gateway.release();
    reads(
        &harness,
        &[
            "user: Go.",
            "reply: First.",
            "reply: Second.",
            "reply: Third.",
        ],
    );
    assert_eq!(ids(&harness, ID), live);
}

#[test]
fn a_replay_does_not_add_or_move_the_end_of_a_message() {
    let gateway = FakeGateway::start(state(ID));
    let (harness, _) = sent(&gateway);
    let mut told = vec![
        started(),
        delta(0, FIRST),
        ends(),
        tool(),
        delta(6, "\n\nSec"),
    ];
    say(&gateway, &told);
    reads(&harness, &["user: Go.", "reply: First.", "replying: Sec"]);
    let before = ids(&harness, ID);

    // All of it again, and what came while the connection was lost.
    told.extend([delta(11, "ond."), ends(), tool(), delta(15, THIRD)]);
    reconnect(&gateway, json!({"events": told}));

    reads(
        &harness,
        &[
            "user: Go.",
            "reply: First.",
            "reply: Second.",
            "replying: Third.",
        ],
    );
    assert_eq!(ids(&harness, ID)[..3], before[..]);
}

/// The ring of the gateway holds so many events. After more than that it replays nothing.
#[test]
fn after_a_missed_piece_the_finished_messages_come_from_the_rows() {
    let gateway = FakeGateway::start(state(ID));
    let (harness, submission) = sent(&gateway);
    say(&gateway, &[started(), delta(0, "Fir")]);
    reads(&harness, &["user: Go.", "replying: Fir"]);

    save(&gateway, &submission, &["First.", "Second."]);
    let lost = json!({"events": [], "truncated": true, "snapshot_required": true});
    reconnect(&gateway, lost);
    // Somewhere in the third message: its start was missed.
    save(&gateway, &submission, &["First.", "Second.", "Third."]);
    say(&gateway, &[delta(19, "ird."), ends(), tool()]);
    reads(
        &harness,
        &[
            "user: Go.",
            "reply: First.",
            "reply: Second.",
            "reply: Third.",
        ],
    );
    let held = ids(&harness, ID);

    say(&gateway, &[delta(23, "\n\nFourth.")]);
    let four = [
        "user: Go.",
        "reply: First.",
        "reply: Second.",
        "reply: Third.",
        "replying: Fourth.",
    ];
    reads(&harness, &four);
    let live = ids(&harness, ID);
    assert_eq!(live[..4], held[..]);

    save(
        &gateway,
        &submission,
        &["First.", "Second.", "Third.", "Fourth."],
    );
    complete(&gateway, &submission, "Fourth.", 5);
    wait_for("the end", || harness.conversation(ID).status.is_none());
    assert_eq!(ids(&harness, ID), live);
}

#[test]
fn a_one_shot_turn_of_another_client_that_is_opened_mid_way_shows_each_message() {
    // With the whole turn still in the ring, and with its start gone from it.
    let held = vec![started(), delta(0, FIRST), ends(), tool(), delta(6, SECOND)];
    let replays = [
        json!({"events": held}),
        json!({"events": [], "truncated": true, "snapshot_required": true}),
    ];
    for replay in replays {
        let whole = replay["truncated"] != true;
        let gateway = FakeGateway::start(state(ID));
        {
            let mut state = gateway.state.lock().unwrap();
            let input = json!({"admission_id": "a1", "input_id": "s1", "text": "Go.",
                "status": "started"});
            let resumed = json!({"session_id": ID, "running": true, "pending": [input],
                "replay_epoch": EPOCH});
            state.answers.insert("session.resume".into(), resumed);
            state.answers.insert("session.events.since".into(), replay);
        }
        let submission = json!("s1");
        save(&gateway, &submission, &["First."]);
        let harness = opened(&gateway, ID);
        if !whole {
            // Nothing was heard of it: what is saved shows at once.
            reads(&harness, &["user: Go.", "reply: First."]);
            // The rest of the second message, its end, and its row.
            save(&gateway, &submission, &["First.", "Second."]);
            say(&gateway, &[delta(11, "ond."), ends(), tool()]);
            reads(&harness, &["user: Go.", "reply: First.", "reply: Second."]);
            say(&gateway, &[delta(15, THIRD)]);
        } else {
            reads(
                &harness,
                &["user: Go.", "reply: First.", "replying: Second."],
            );
            say(&gateway, &[ends(), tool(), delta(15, THIRD)]);
        }
        reads(
            &harness,
            &[
                "user: Go.",
                "reply: First.",
                "reply: Second.",
                "replying: Third.",
            ],
        );
        assert_eq!(
            ids(&harness, ID),
            ["u:s1", "a:u:s1", "a:u:s1#1", "a:u:s1#2"]
        );
    }
}

/// Two messages of a turn may read the same. The second is not the first one over again.
#[test]
fn a_message_that_reads_as_a_saved_one_keeps_its_own_bubble() {
    let gateway = FakeGateway::start(state(ID));
    let (harness, submission) = sent(&gateway);
    say(&gateway, &[started(), delta(0, "Done."), ends()]);
    reads(&harness, &["user: Go.", "reply: Done."]);

    save(&gateway, &submission, &["Done."]);
    let lost = json!({"events": [], "truncated": true, "snapshot_required": true});
    reconnect(&gateway, lost);
    // The second one, complete and not saved yet.
    say(&gateway, &[delta(5, "\n\nDone."), ends()]);

    reads(&harness, &["user: Go.", "reply: Done.", "reply: Done."]);
}

/// The last message is saved a moment before the gateway says that the turn ended.
#[test]
fn a_message_that_is_saved_while_it_still_streams_is_not_shown_twice() {
    let gateway = FakeGateway::start(state(ID));
    let (harness, submission) = sent(&gateway);
    say(&gateway, &[started(), delta(0, FIRST), ends()]);
    // Heard before the connection goes: a close can take what is still on the way with it.
    reads(&harness, &["user: Go.", "reply: First."]);
    save(&gateway, &submission, &["First."]);
    reconnect(
        &gateway,
        json!({"events": [], "truncated": true, "snapshot_required": true}),
    );
    say(&gateway, &[delta(6, SECOND)]);
    reads(
        &harness,
        &["user: Go.", "reply: First.", "replying: Second."],
    );
    let live = ids(&harness, ID);

    // The rows are read once more, and they hold all of it.
    save(&gateway, &submission, &["First.", "Second."]);
    say(&gateway, &[tool()]);

    reads(&harness, &["user: Go.", "reply: First.", "reply: Second."]);
    assert_eq!(ids(&harness, ID), live);
}
