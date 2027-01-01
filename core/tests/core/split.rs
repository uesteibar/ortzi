//! A steer or the receipt of an answer splits a reply. What the bot said before stays above it,
//! also when only the stored rows hold it: the ring of the gateway had dropped the start of the
//! turn when the chat was opened. The frames have the shapes that a rig sends.

use ortzi_core::ApprovalDecision;

use crate::one_shot::{EPOCH, ID, complete, event, reconnect, save, say};
use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use crate::support::{Harness, transcript};
use serde_json::{Value, json};

/// The submission id of the message that started the turn, which another client sent.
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

fn lost() -> Value {
    json!({"events": [], "truncated": true, "snapshot_required": true})
}

/// The chat is opened while its turn runs, after the ring has dropped the start of the turn.
fn taken_up(gateway: &FakeGateway, saved: &[&str]) -> Harness {
    save(gateway, &json!(ASKED), saved);
    resumed(gateway)
}

/// The same, with the rows as they are.
fn taken_up_with(gateway: &FakeGateway, rows: &[Value]) -> Harness {
    store(gateway, rows);
    resumed(gateway)
}

fn resumed(gateway: &FakeGateway) -> Harness {
    {
        let mut state = gateway.state.lock().unwrap();
        let input = json!({"admission_id": "a1", "input_id": ASKED, "text": "Go.",
            "status": "started"});
        let resumed = json!({"session_id": ID, "running": true, "pending": [input],
            "replay_epoch": EPOCH});
        state.answers.insert("session.resume".into(), resumed);
        state.answers.insert("session.events.since".into(), lost());
    }
    let harness = opened(gateway, ID);
    gateway.state.lock().unwrap().answers.clear();
    harness
}

fn reads(harness: &Harness, lines: &[&str]) {
    wait_for_lines(harness, ID, lines);
}

fn steer(harness: &Harness, text: &str) {
    harness.core.send(ID.into(), text.into(), None).unwrap();
}

#[test]
fn what_was_said_before_it_was_taken_up_stays_above_his_steer() {
    let gateway = FakeGateway::start(state(ID));
    let harness = taken_up(&gateway, &["First.", "Second."]);
    say(&gateway, &[delta(2, 0, "Third.")]);
    let before = [
        "user: Go.",
        "reply: First.",
        "reply: Second.",
        "replying: Third.",
    ];
    reads(&harness, &before);
    let held = ids(&harness, ID);

    steer(&harness, "And this.");

    let split = [
        "user: Go.",
        "reply: First.",
        "reply: Second.",
        "reply: Third.",
        "steer: And this.",
    ];
    assert_eq!(transcript(&harness.conversation(ID)), split);
    assert_eq!(ids(&harness, ID)[..4], held[..]);

    // The turn goes on: the third message is saved, and the next one comes below the steer.
    say(&gateway, &[interim(2, "Third.")]);
    save(&gateway, &json!(ASKED), &["First.", "Second.", "Third."]);
    say(&gateway, &[tool(), delta(3, 0, "Fourth.")]);
    let mut after = split.to_vec();
    after.push("replying: Fourth.");
    reads(&harness, &after);
    assert_eq!(ids(&harness, ID)[..4], held[..]);
}

#[test]
fn what_was_said_before_it_was_taken_up_stays_above_the_receipt_of_an_answer() {
    let gateway = FakeGateway::start(state(ID));
    let harness = taken_up(&gateway, &["First.", "Second."]);
    let prompt = json!({"kind": "approval", "prompt_id": "p1", "command": "rm x"});
    gateway.event(Some(ID), "approval.request", prompt);
    wait_for("the request", || harness.conversation(ID).request.is_some());

    harness
        .core
        .answer_approval(ID.into(), "p1".into(), ApprovalDecision::AllowOnce)
        .unwrap();

    let lines = transcript(&harness.conversation(ID));
    assert_eq!(lines[..3], ["user: Go.", "reply: First.", "reply: Second."]);
    assert!(lines[3].starts_with("receipt: "), "{lines:?}");
    assert_eq!(lines.len(), 4, "{lines:?}");
}

/// The bot asks a question, he picks a choice, the bot ends the turn with `last`, and the rows
/// take its place.
fn answers_and_the_turn_ends(
    gateway: &FakeGateway,
    harness: &Harness,
    last: (u32, &str),
    saved: &[&str],
) {
    let prompt = json!({"kind": "clarify", "prompt_id": "p1", "question": "Which one?",
        "choices": ["Alpha", "Beta"]});
    gateway.event(Some(ID), "clarify.request", prompt);
    wait_for("the question", || {
        harness.conversation(ID).request.is_some()
    });
    harness
        .core
        .answer_question(ID.into(), "p1".into(), "Alpha".into())
        .unwrap();
    gateway.called("clarify.respond");

    say(gateway, &[delta(last.0, 0, last.1)]);
    save(gateway, &json!(ASKED), saved);
    let final_row = 1 + u32::try_from(saved.len()).unwrap();
    complete(gateway, &json!(ASKED), last.1, final_row);
}

#[test]
fn the_receipt_stays_below_what_was_said_when_the_rows_take_a_turn_taken_up_midway() {
    let gateway = FakeGateway::start(state(ID));
    let harness = taken_up(&gateway, &["First.", "Second."]);

    let saved = ["First.", "Second.", "Third."];
    answers_and_the_turn_ends(&gateway, &harness, (3, "Third."), &saved);

    reads(
        &harness,
        &[
            "user: Go.",
            "reply: First.",
            "reply: Second.",
            "receipt: Answered: Alpha",
            "reply: Third.",
        ],
    );
}

/// The rows were read when the chat was opened: what streamed after that is saved too by the end.
#[test]
fn the_receipt_stays_below_what_streamed_after_the_rows_of_a_turn_taken_up_midway_were_read() {
    let gateway = FakeGateway::start(state(ID));
    let harness = taken_up(&gateway, &["First."]);
    let heard = [
        delta(2, 0, "Second."),
        interim(2, "Second."),
        tool(),
        delta(3, 0, "Third."),
        interim(3, "Third."),
    ];
    say(&gateway, &heard);
    reads(
        &harness,
        &[
            "user: Go.",
            "reply: First.",
            "reply: Second.",
            "reply: Third.",
        ],
    );

    let saved = ["First.", "Second.", "Third.", "Fourth."];
    answers_and_the_turn_ends(&gateway, &harness, (4, "Fourth."), &saved);

    reads(
        &harness,
        &[
            "user: Go.",
            "reply: First.",
            "reply: Second.",
            "reply: Third.",
            "receipt: Answered: Alpha",
            "reply: Fourth.",
        ],
    );
}

const CALL: &str = "c1";

fn delegation() -> Value {
    json!({"tasks": [{"goal": "Count the boats"}]})
}

/// The bot starts a subagent.
fn delegates(gateway: &FakeGateway) {
    let call = json!({"tool_id": CALL, "tool_call_id": CALL, "name": "delegate_task",
        "args": delegation()});
    gateway.event(Some(ID), "tool.start", call.clone());
    gateway.event(Some(ID), "tool.complete", call);
}

fn call_row() -> Value {
    json!({"role": "tool", "name": "delegate_task", "tool_call_id": CALL, "args": delegation()})
}

fn his_row(id: u32, submission: &Value) -> Value {
    let mut asked = row(id, "user", "Go.");
    asked["display_metadata"] = json!({"submission_id": submission});
    asked
}

fn store(gateway: &FakeGateway, rows: &[Value]) {
    let mut state = gateway.state.lock().unwrap();
    state.rows.insert(ID.into(), json!(rows));
}

/// He picks a choice of the question that the bot asks.
fn answers(gateway: &FakeGateway, harness: &Harness) {
    let prompt = json!({"kind": "clarify", "prompt_id": "p1", "question": "Which one?",
        "choices": ["Alpha", "Beta"]});
    gateway.event(Some(ID), "clarify.request", prompt);
    wait_for("the question", || {
        harness.conversation(ID).request.is_some()
    });
    harness
        .core
        .answer_question(ID.into(), "p1".into(), "Alpha".into())
        .unwrap();
    gateway.called("clarify.respond");
}

/// What stands where: a message by its first line, the receipt and a subagent line by their kind.
fn places(harness: &Harness) -> Vec<String> {
    let lines = transcript(&harness.conversation(ID)).into_iter();
    lines
        .filter(|line| !line.starts_with("worked: "))
        .map(|line| match line.split_once(": ") {
            Some((kind @ ("receipt" | "subagents"), _)) => kind.to_string(),
            _ => line.replace("replying: ", "reply: "),
        })
        .collect()
}

fn stands(harness: &Harness, expected: &[&str]) {
    wait_for(&format!("{expected:?}"), || places(harness) == expected);
}

/// The last row reads unlike what streamed, which shows that the rows have taken the turn.
const STORED: &str = "Third, as stored.";

/// Watched from its first word. The rows of the turn are held when the question is answered, as
/// they are on a real gateway; here a lost connection has them read.
#[test]
fn a_subagent_started_after_the_answer_stays_below_the_receipt_when_the_turn_ends() {
    let gateway = FakeGateway::start(state(ID));
    let harness = opened(&gateway, ID);
    harness.core.send(ID.into(), "Go.".into(), None).unwrap();
    let submission = gateway.called("prompt.submit")["submission_id"].clone();
    gateway.event(Some(ID), "message.start", json!({"turn_id": "t1"}));
    say(&gateway, &[delta(0, 0, "First."), interim(0, "First.")]);
    stands(&harness, &["user: Go.", "reply: First."]);
    // The earlier row shows that the rows were read.
    let mut rows = vec![
        row(1, "assistant", "Before."),
        his_row(2, &submission),
        row(3, "assistant", "First."),
    ];
    store(&gateway, &rows);
    reconnect(&gateway, lost());
    stands(&harness, &["reply: Before.", "user: Go.", "reply: First."]);
    answers(&gateway, &harness);

    delegates(&gateway);
    say(&gateway, &[delta(1, 0, "Third.")]);
    let mut expected = [
        "reply: Before.",
        "user: Go.",
        "reply: First.",
        "receipt",
        "subagents",
        "reply: Third.",
    ];
    stands(&harness, &expected);

    rows.extend([call_row(), row(4, "assistant", STORED)]);
    store(&gateway, &rows);
    complete(&gateway, &submission, "Third.", 4);
    expected[5] = "reply: Third, as stored.";
    stands(&harness, &expected);
}

#[test]
fn a_subagent_started_after_the_answer_stays_below_the_receipt_of_a_turn_taken_up_midway() {
    let gateway = FakeGateway::start(state(ID));
    let harness = taken_up(&gateway, &["First."]);
    answers(&gateway, &harness);

    delegates(&gateway);
    say(&gateway, &[delta(2, 0, "Third.")]);
    let mut expected = [
        "user: Go.",
        "reply: First.",
        "receipt",
        "subagents",
        "reply: Third.",
    ];
    stands(&harness, &expected);

    let rows = [
        his_row(1, &json!(ASKED)),
        row(2, "assistant", "First."),
        call_row(),
        row(3, "assistant", STORED),
    ];
    store(&gateway, &rows);
    complete(&gateway, &json!(ASKED), "Third.", 3);
    expected[4] = "reply: Third, as stored.";
    stands(&harness, &expected);
}

#[test]
fn a_subagent_line_stays_below_the_receipt_when_the_rows_are_read_again() {
    let gateway = FakeGateway::start(state(ID));
    let harness = taken_up(&gateway, &["First."]);
    answers(&gateway, &harness);
    delegates(&gateway);
    stands(
        &harness,
        &["user: Go.", "reply: First.", "receipt", "subagents"],
    );

    // Only the rows have the next message, which shows that they were read.
    let rows = [
        his_row(1, &json!(ASKED)),
        row(2, "assistant", "First."),
        call_row(),
        row(3, "assistant", "Third."),
    ];
    store(&gateway, &rows);
    reconnect(&gateway, lost());

    let expected = [
        "user: Go.",
        "reply: First.",
        "receipt",
        "subagents",
        "reply: Third.",
    ];
    stands(&harness, &expected);
}

/// The connection was down when the bot made the call, so only the rows tell of it.
#[test]
fn a_subagent_that_was_not_heard_of_stays_below_the_receipt_when_the_turn_ends() {
    let gateway = FakeGateway::start(state(ID));
    let harness = opened(&gateway, ID);
    harness.core.send(ID.into(), "Go.".into(), None).unwrap();
    let submission = gateway.called("prompt.submit")["submission_id"].clone();
    gateway.event(Some(ID), "message.start", json!({"turn_id": "t1"}));
    say(&gateway, &[delta(0, 0, "First."), interim(0, "First.")]);
    stands(&harness, &["user: Go.", "reply: First."]);
    let mut rows = vec![
        row(1, "assistant", "Before."),
        his_row(2, &submission),
        row(3, "assistant", "First."),
    ];
    store(&gateway, &rows);
    reconnect(&gateway, lost());
    stands(&harness, &["reply: Before.", "user: Go.", "reply: First."]);
    answers(&gateway, &harness);

    rows.push(call_row());
    store(&gateway, &rows);
    reconnect(&gateway, lost());
    let mut expected = vec![
        "reply: Before.",
        "user: Go.",
        "reply: First.",
        "receipt",
        "subagents",
    ];
    stands(&harness, &expected);

    rows.push(row(4, "assistant", STORED));
    store(&gateway, &rows);
    complete(&gateway, &submission, "Third.", 4);
    expected.push("reply: Third, as stored.");
    stands(&harness, &expected);
}

/// Only the rows tell of the call here: it was made before the chat was opened.
#[test]
fn a_subagent_started_before_a_turn_was_taken_up_stays_above_the_receipt() {
    let gateway = FakeGateway::start(state(ID));
    let mut rows = vec![
        his_row(1, &json!(ASKED)),
        row(2, "assistant", "First."),
        call_row(),
    ];
    let harness = taken_up_with(&gateway, &rows);
    stands(&harness, &["user: Go.", "reply: First.", "subagents"]);
    answers(&gateway, &harness);

    say(&gateway, &[delta(2, 0, "Third.")]);
    let mut expected = [
        "user: Go.",
        "reply: First.",
        "subagents",
        "receipt",
        "reply: Third.",
    ];
    stands(&harness, &expected);

    rows.push(row(3, "assistant", STORED));
    store(&gateway, &rows);
    complete(&gateway, &json!(ASKED), "Third.", 3);
    expected[4] = "reply: Third, as stored.";
    stands(&harness, &expected);
}

/// The connection is lost again after the steer, and the ring has moved on once more.
#[test]
fn what_is_saved_after_a_steer_goes_below_it_and_nothing_shows_twice() {
    let gateway = FakeGateway::start(state(ID));
    let harness = taken_up(&gateway, &["First."]);
    // Heard here, and not saved yet when he steers.
    say(&gateway, &[delta(1, 0, "Second.")]);
    reads(
        &harness,
        &["user: Go.", "reply: First.", "replying: Second."],
    );
    steer(&harness, "And this.");
    gateway.called("session.redirect");

    save(&gateway, &json!(ASKED), &["First.", "Second.", "Third."]);
    reconnect(&gateway, lost());
    say(&gateway, &[tool(), delta(3, 0, "Fourth.")]);

    reads(
        &harness,
        &[
            "user: Go.",
            "reply: First.",
            "reply: Second.",
            "steer: And this.",
            "reply: Third.",
            "replying: Fourth.",
        ],
    );
}

/// He steers while the bot writes a message whose start this device missed, so none of it shows.
#[test]
fn a_message_that_was_being_written_when_he_steered_goes_above_the_steer() {
    let gateway = FakeGateway::start(state(ID));
    let harness = taken_up(&gateway, &["First."]);
    say(&gateway, &[delta(1, 4, "nd.")]);
    // Nothing of it shows. The tool that is named after it says that the delta was read.
    let args = json!({"command": "ls"});
    let call = json!({"tool_id": "0", "tool_call_id": "0", "name": "terminal", "args": args});
    gateway.event(Some(ID), "tool.start", call);
    wait_for("the delta", || {
        let status = harness.conversation(ID).status;
        status.is_some_and(|status| !status.steps.is_empty())
    });
    steer(&harness, "And this.");

    save(&gateway, &json!(ASKED), &["First.", "Second."]);
    say(
        &gateway,
        &[interim(1, "Second."), tool(), delta(2, 0, "Third.")],
    );

    reads(
        &harness,
        &[
            "user: Go.",
            "reply: First.",
            "reply: Second.",
            "steer: And this.",
            "replying: Third.",
        ],
    );
    // The end of the turn takes nothing away.
    gateway
        .state
        .lock()
        .unwrap()
        .holding
        .push("session.transcript".into());
    complete(&gateway, &json!(ASKED), "Third.", 4);
    gateway.called("session.transcript");
    assert_eq!(transcript(&harness.conversation(ID)).len(), 5);
}
