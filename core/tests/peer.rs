//! What another bot sent to this one: one quiet item with its sender, and the answer to it says
//! who it replies to. The gateway writes such a message in the user's place (Hermes 1.0.5 and
//! 1.1.2): stored with the display kind of an internal notification, live as an input of its own.

mod support;

use ortzi_core::*;
use serde_json::{Value, json};
use support::fake_gateway::FakeGateway;
use support::scene::*;
use support::{Harness, transcript};

const SENT: &str = "Message from 🤖 Juno (@beta): Can the review move?";
const SHOWN: &str = "peer Juno: Can the review move?";

fn stored(gateway: &FakeGateway, rows: Vec<Value>) {
    let mut state = gateway.state.lock().unwrap();
    state.rows.insert(CHAT.to_string(), Value::Array(rows));
}

fn hello() -> Vec<Value> {
    vec![
        row(1, "user", "Hello."),
        row(2, "assistant", "Hi, how can I help?"),
    ]
}

const BEFORE: [&str; 2] = ["user: Hello.", "reply: Hi, how can I help?"];

/// The row of a delivered message, as the gateway stores it.
fn delivered(id: u32, text: &str) -> Value {
    let mut delivered = row(id, "user", text);
    delivered["display_kind"] = json!("internal_notification");
    delivered
}

#[test]
fn a_message_of_another_bot_is_a_quiet_item_and_the_answer_names_it() {
    let gateway = FakeGateway::start(state("slow"));
    let mut rows = hello();
    rows.extend([
        delivered(3, SENT),
        row(4, "assistant", "Yes. I moved it."),
        // What a sender appends when it wants no answer, and a sender on another machine.
        delivered(
            5,
            "Message from 🤖 Vega (@vega@laptop): [no reply needed] Done here.",
        ),
        row(6, "assistant", "Good."),
        row(7, "user", "Thanks."),
        row(8, "assistant", "Gladly."),
        // Delivered through the command line, where nothing marks the row.
        row(9, "user", SENT),
        row(10, "assistant", "Again?"),
        // His own words, though they begin alike.
        row(11, "user", "Message from the bank: pay by Friday."),
        row(12, "assistant", "I will."),
        // The older form, which histories still hold.
        row(
            13,
            "user",
            "[Message from agent 'Lyra'] The build is green.",
        ),
        row(14, "assistant", "Thanks, Lyra."),
    ]);
    stored(&gateway, rows);

    let harness = opened(&gateway, CHAT);

    let lines = [
        SHOWN,
        "reply to Juno: Yes. I moved it.",
        "peer Vega: Done here.",
        "reply to Vega: Good.",
        "user: Thanks.",
        "reply: Gladly.",
        SHOWN,
        "reply to Juno: Again?",
        "user: Message from the bank: pay by Friday.",
        "reply: I will.",
        "peer Lyra: The build is green.",
        "reply to Lyra: Thanks, Lyra.",
    ];
    assert_eq!(
        transcript(&harness.conversation(CHAT)),
        [&BEFORE[..], &lines[..]].concat()
    );
}

/// Opens the bot chat and waits until its events are heard.
fn attached(gateway: &FakeGateway) -> Harness {
    let harness = opened(gateway, CHAT);
    gateway.called("session.resume");
    gateway.called("session.transcript");
    harness
}

#[test]
fn a_message_that_arrives_live_shows_at_once_and_keeps_its_id_when_stored() {
    for version in VERSIONS {
        let gateway = FakeGateway::start(state("slow"));
        let harness = attached(&gateway);
        let say = |kind, payload| gateway.event(Some(CHAT), kind, payload);
        let input = json!({
            "admission_id": "a1", "input_id": "bot:d1", "text": SENT, "status": "started",
            "steering": false, "automation": true, "display_kind": null,
        });
        say("session.info", json!({"running": true, "pending": [input]}));
        gateway.emit(&json!({
            "jsonrpc": "2.0", "method": "event",
            "params": {
                "type": "message.start", "session_id": CHAT, "admission_id": "a1",
                "payload": {"turn_id": "t1"},
            },
        }));
        let delta = json!({"text": "Yes.", "turn_id": "t1", "segment": 0, "offset": 0});
        say("message.delta", delta);

        let live = [BEFORE[0], BEFORE[1], SHOWN, "replying to Juno: Yes."];
        wait_for_lines(&harness, CHAT, &live);
        let ids_live = ids(&harness, CHAT);
        assert!(harness.conversation(CHAT).queue.messages.is_empty());

        let mut rows = hello();
        let mut message = delivered(3, SENT);
        // Only the newer gateway says which input a row came from.
        if version == "1.1.2" {
            message["display_metadata"] = json!({"submission_id": "bot:d1"});
        }
        rows.extend([message, row(4, "assistant", "Yes.")]);
        stored(&gateway, rows);
        let persisted = json!({"submission_id": "bot:d1", "final_assistant_row_id": 4});
        say(
            "message.complete",
            json!({"text": "Yes.", "turn_id": "t1", "persisted_turn": persisted}),
        );
        say("session.info", json!({"running": false, "pending": []}));

        let after = [BEFORE[0], BEFORE[1], SHOWN, "reply to Juno: Yes."];
        wait_for_lines(&harness, CHAT, &after);
        assert_eq!(ids(&harness, CHAT), ids_live, "{version}");
    }
}

/// The chat changed: the listing gives it this preview and this time.
fn listed(gateway: &FakeGateway, preview: &str, at: f64) {
    let chat = json!({"id": CHAT, "preview": preview, "last_active": at});
    gateway.state.lock().unwrap().profiles[0]["canonical_session"] = chat;
    gateway.event(None, "sessions.changed", json!({}));
}

#[test]
fn home_shows_the_answer_and_the_answer_is_what_is_new_not_the_message() {
    let gateway = FakeGateway::start(state("slow"));
    let mut rows = hello();
    stored(&gateway, rows.clone());
    let harness = online(&gateway);
    assert_eq!(harness.bot("alpha").chat.preview, "Hi, how can I help?");

    let later = THEN + 60.0;
    let mut message = delivered(3, SENT);
    message["timestamp"] = json!(later);
    rows.push(message);
    stored(&gateway, rows.clone());
    // The gateway cuts its preview from the newest message.
    listed(&gateway, "Message from 🤖 Juno (@beta): Can the...", later);
    wait_for("the message to be listed", || {
        harness.bot("alpha").chat.time_ms == (later * 1000.0) as i64
    });
    assert_eq!(harness.bot("alpha").chat.preview, "Hi, how can I help?");

    let mut answer = row(4, "assistant", "Yes. I moved it.");
    answer["timestamp"] = json!(later + 1.0);
    rows.push(answer);
    stored(&gateway, rows);
    listed(&gateway, "Yes. I moved it.", later + 1.0);
    wait_for("the answer on home", || {
        let chat = harness.bot("alpha").chat;
        chat.preview == "Yes. I moved it." && chat.unread
    });

    harness.core.open_conversation(CHAT.into()).unwrap();
    harness.core.wait_loaded(CHAT, PATIENCE).unwrap();
    wait_for("the first new item", || {
        let conversation = harness.conversation(CHAT);
        let first = conversation.first_new_item_id.clone();
        let item = conversation
            .items
            .into_iter()
            .find(|i| Some(&i.id) == first.as_ref());
        matches!(item.map(|i| i.body), Some(ItemBody::Reply { to: Some(to), .. }) if to == "Juno")
    });
}
