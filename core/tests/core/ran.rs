//! What the gateway answers by itself, with no turn of the bot: one quiet line in its place.

use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use crate::support::{Harness, transcript};
use ortzi_core::*;
use serde_json::{Value, json};

const SUBMIT: &str = "prompt.submit";
const START: &str = "message.start";
const DELTA: &str = "message.delta";
const COMPLETE: &str = "message.complete";
const ANSWER: &str = "\n## **Context** window\n\n12 of 200 thousand tokens.";
const BEFORE: [&str; 2] = ["user: Hello.", "reply: Hi, how can I help?"];
const LINE: &str = "ran /context: Context window";

/// Sends a message and starts the turn that the gateway makes for it. Returns its submission id.
fn send(gateway: &FakeGateway, harness: &Harness, text: &str) -> String {
    harness.core.send(CHAT.into(), text.into(), None).unwrap();
    let sent = gateway.called(SUBMIT);
    let id = sent["submission_id"].as_str().unwrap().to_string();
    gateway.event(Some(CHAT), START, json!({"turn_id": "t1"}));
    id
}

/// How the gateway ends what it answered itself: with no usage and no saved turn.
fn answer(gateway: &FakeGateway, text: &str) {
    let payload = json!({"text": text, "status": "complete"});
    gateway.event(Some(CHAT), COMPLETE, payload);
}

fn lines(after: &[&'static str]) -> Vec<&'static str> {
    [&BEFORE[..], after].concat()
}

/// Saves these rows after the ones of the start.
fn store(gateway: &FakeGateway, more: &[Value]) {
    let mut rows = vec![
        row(1, "user", "Hello."),
        row(2, "assistant", "Hi, how can I help?"),
    ];
    rows.extend_from_slice(more);
    let mut state = gateway.state.lock().unwrap();
    state.rows.insert(CHAT.to_string(), Value::Array(rows));
}

/// The bot's turn for the message with this id ends, with its two rows saved.
fn reply(gateway: &FakeGateway, id: &str, first_row: u32, asked: &str, said: &str) {
    let mut his = row(first_row, "user", asked);
    his["display_metadata"] = json!({"submission_id": id});
    store(gateway, &[his, row(first_row + 1, "assistant", said)]);
    let persisted = json!({"submission_id": id, "final_assistant_row_id": first_row + 1});
    let payload =
        json!({"text": said, "status": "complete", "usage": {}, "persisted_turn": persisted});
    gateway.event(Some(CHAT), COMPLETE, payload);
}

/// What the demo and the tests of the shells show.
#[test]
fn the_fixture_answers_one_command_by_itself() {
    let h = crate::support::harness();
    let before = h.open("c_civic").items.len();

    h.core
        .send("c_civic".into(), "/context".into(), None)
        .unwrap();
    h.settle();

    let after = h.conversation("c_civic");
    assert_eq!(after.items.len(), before + 1);
    assert_eq!(after.status, None);
    let line = transcript(&after).pop().unwrap();
    assert!(line.starts_with("ran /context: "), "{line}");
}

#[test]
fn a_command_that_the_gateway_answers_alone_is_one_quiet_line() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, CHAT);

    send(&gateway, &harness, "/context");
    answer(&gateway, ANSWER);

    wait_for_lines(&harness, CHAT, &lines(&[LINE]));
    let shown = harness.conversation(CHAT);
    let Some(ItemBody::Ran { markdown, .. }) = shown.items.last().map(|item| &item.body) else {
        panic!("no quiet line");
    };
    assert_eq!(markdown, ANSWER);
    assert_eq!(shown.status, None);
    assert!(shown.queue.messages.is_empty());
}

#[test]
fn a_command_that_runs_the_bot_stays_his_message_and_a_reply() {
    let cases = [
        // It streams and ends with what the turn used.
        (
            "/plan a trip",
            true,
            json!({"text": "Day one.", "status": "complete", "usage": {}}),
        ),
        // A turn that says its text only at the end still says what it used.
        (
            "/learn this",
            false,
            json!({"text": "Day one.", "status": "complete", "usage": {}}),
        ),
        // One that failed is not an answer.
        (
            "/context",
            false,
            json!({"text": "Day one.", "status": "error"}),
        ),
        // Nothing else than a "/" is a command.
        (
            "Context?",
            false,
            json!({"text": "Day one.", "status": "complete"}),
        ),
    ];
    for (text, streams, end) in cases {
        let gateway = FakeGateway::start(state("slow"));
        let harness = opened(&gateway, CHAT);
        send(&gateway, &harness, text);
        if streams {
            let delta = json!({"text": "Day one.", "turn_id": "t1", "segment": 0, "offset": 0});
            gateway.event(Some(CHAT), DELTA, delta);
        }

        gateway.event(Some(CHAT), COMPLETE, end);

        wait_for("the end", || {
            status(&harness, CHAT).is_none() || {
                let shown = harness.conversation(CHAT);
                transcript(&shown).len() == 4
            }
        });
        let asked = format!("user: {text}");
        let said = [BEFORE[0], BEFORE[1], &asked, "reply: Day one."];
        wait_for_lines(&harness, CHAT, &said);
    }
}

#[test]
fn what_he_sends_after_a_command_stands_below_its_line() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, CHAT);
    send(&gateway, &harness, "/context");
    answer(&gateway, ANSWER);
    wait_for_lines(&harness, CHAT, &lines(&[LINE]));

    let id = send(&gateway, &harness, "Go.");
    reply(&gateway, &id, 3, "Go.", "Done.");

    let after = lines(&[LINE, "user: Go.", "reply: Done."]);
    wait_for_lines(&harness, CHAT, &after);
    wait_for("the end", || status(&harness, CHAT).is_none());
    // A later read of the rows does not move it.
    harness.core.close_conversation(CHAT.into()).unwrap();
    open(&harness, CHAT);
    assert_eq!(transcript(&harness.conversation(CHAT)), after);
}

/// `/compress` writes the rows anew under new ids, and its own line has nothing left to follow.
#[test]
fn the_line_at_the_end_stays_there_when_the_rows_are_written_anew() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, CHAT);
    send(&gateway, &harness, "/context");
    answer(&gateway, ANSWER);
    wait_for_lines(&harness, CHAT, &lines(&[LINE]));
    wait_for("the end", || status(&harness, CHAT).is_none());

    let anew = vec![row(1, "user", "Hello."), row(8, "assistant", "Said anew.")];
    let mut state = gateway.state.lock().unwrap();
    state.rows.insert(CHAT.to_string(), Value::Array(anew));
    drop(state);
    harness.core.close_conversation(CHAT.into()).unwrap();
    open(&harness, CHAT);

    wait_for_lines(&harness, CHAT, &["user: Hello.", "reply: Said anew.", LINE]);
}

/// The group of the subagents hangs from the row of a call, which can be the last one.
#[test]
fn a_command_after_subagents_that_were_started_stands_below_them() {
    let gateway = FakeGateway::start(state("slow"));
    let call = json!({"role": "tool", "name": "delegate_task", "tool_call_id": "c1",
        "timestamp": 1.0, "args": {"tasks": [{"goal": "Count the boats"}]}});
    store(&gateway, &[row(3, "user", "Go."), call]);
    let harness = opened(&gateway, CHAT);

    send(&gateway, &harness, "/context");
    answer(&gateway, ANSWER);
    wait_for("the line", || {
        transcript(&harness.conversation(CHAT)).contains(&LINE.to_string())
    });
    harness.core.close_conversation(CHAT.into()).unwrap();
    open(&harness, CHAT);

    wait_for("the line below the subagents", || {
        let read = transcript(&harness.conversation(CHAT));
        matches!(&read[..], [.., group, line] if group.starts_with("subagents: ") && line == LINE)
    });
}

#[test]
fn a_command_that_waited_in_the_queue_stands_below_the_turn_before_it() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, CHAT);
    let first = send(&gateway, &harness, "Go.");
    let delta = json!({"text": "Done.", "turn_id": "t1", "segment": 0, "offset": 0});
    gateway.event(Some(CHAT), DELTA, delta);
    wait_for_lines(&harness, CHAT, &lines(&["user: Go.", "replying: Done."]));
    harness.core.queue(CHAT.into(), "/context".into()).unwrap();
    let id = gateway.called(SUBMIT)["submission_id"].clone();
    let admission = format!("adm-{}", id.as_str().unwrap());
    let waits = json!({"input_id": id, "admission_id": admission, "text": "/context",
        "status": "queued"});
    let said = json!({"running": true, "queue_held": false, "pending": [waits]});
    gateway.event(Some(CHAT), "session.info", said);
    wait_for("the queue", || {
        harness.conversation(CHAT).queue.messages.len() == 1
    });

    // The first turn ends before its rows can be read, and the command is answered at once.
    let persisted = json!({"submission_id": first, "final_assistant_row_id": 4});
    let end =
        json!({"text": "Done.", "status": "complete", "usage": {}, "persisted_turn": persisted});
    gateway.event(Some(CHAT), COMPLETE, end.clone());
    gateway.emit(&json!({"method": "event", "params": {
        "type": START, "session_id": CHAT, "admission_id": admission,
        "payload": {"turn_id": "t2"},
    }}));
    answer(&gateway, ANSWER);

    let after = lines(&["user: Go.", "reply: Done.", LINE]);
    wait_for_lines(&harness, CHAT, &after);

    let mut his = row(3, "user", "Go.");
    his["display_metadata"] = json!({"submission_id": first});
    store(&gateway, &[his, row(4, "assistant", "Done.")]);
    harness.core.close_conversation(CHAT.into()).unwrap();
    open(&harness, CHAT);
    wait_for_lines(&harness, CHAT, &after);
    wait_for("the end", || status(&harness, CHAT).is_none());
}
