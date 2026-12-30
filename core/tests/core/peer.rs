//! What another bot sent to this one: one quiet item with its sender, and the answer to it says
//! who it replies to. The gateway writes such a message in the user's place (Hermes 1.0.5 and
//! 1.1.2): stored with the display kind of an internal notification, live as an input of its own.
//! What a bot answered to a message of this one comes as the end of a background process.

use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use crate::support::{Harness, transcript};
use ortzi_core::*;
use serde_json::{Value, json};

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

/// The gateway signs for a bot with no name of its own with its handle only.
#[test]
fn a_bot_that_signs_with_its_handle_shows_under_the_name_it_has_here() {
    let gateway = FakeGateway::start(state("slow"));
    gateway.state.lock().unwrap().profiles[2]["display_name"] = json!("Harbor");
    let mut rows = hello();
    rows.extend([
        delivered(3, "Message from 🤖 hermes (@hermes): Done."),
        row(4, "assistant", "Good."),
    ]);
    stored(&gateway, rows);

    let harness = attached(&gateway);
    let stored = ["peer Harbor: Done.", "reply to Harbor: Good."];
    wait_for_lines(&harness, CHAT, &[&BEFORE[..], &stored[..]].concat());

    let input = json!({
        "admission_id": "a1", "input_id": "bot:d1", "status": "started", "steering": false,
        "automation": true, "display_kind": null,
        "text": "Message from 🤖 beta (@beta): And now?",
    });
    gateway.event(
        Some(CHAT),
        "session.info",
        json!({"running": true, "pending": [input]}),
    );
    gateway.emit(&json!({
        "jsonrpc": "2.0", "method": "event",
        "params": {
            "type": "message.start", "session_id": CHAT, "admission_id": "a1",
            "payload": {"turn_id": "t1"},
        },
    }));
    let delta = json!({"text": "Yes.", "turn_id": "t1", "segment": 0, "offset": 0});
    gateway.event(Some(CHAT), "message.delta", delta);

    let live = ["peer Beta: And now?", "replying to Beta: Yes."];
    wait_for_lines(
        &harness,
        CHAT,
        &[&BEFORE[..], &stored[..], &live[..]].concat(),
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

/// The row of a call of `message_agent`, as the gateway lists it: no row id and no result.
fn messaged(target: &str) -> Value {
    let args = json!({"target": target, "message": "Can you look?"});
    json!({"role": "tool", "name": "message_agent", "args": args, "timestamp": THEN - 10.0})
}

const RUNNER: &str = "/opt/hermes/bin/python /opt/hermes/bots/dm_delivery.py";
const AUTHOR: &str = r#"--author '{"id":"bot:alpha","name":"alpha","is_bot":true}'"#;

/// The command of the process that delivers to a bot of the same gateway.
fn local(target: &str) -> String {
    format!(
        "{RUNNER} --run-delivery {AUTHOR} query-file /tmp/dm-1.txt \
         --profile-home /opt/profiles/{target} /opt/hermes/bin/hermes -p {target}"
    )
}

/// One end of a process, as the gateway writes it.
fn end(command: &str, code: i32, output: &str) -> String {
    let how = if code == 0 {
        "completed normally"
    } else {
        "exited"
    };
    format!(
        "[IMPORTANT: Background process proc_1 {how} (exit code {code}).\n\
         Command: {command}\nOutput:\n{output}\n]"
    )
}

/// The row of a note of the gateway about a background process.
fn completion(id: u32, text: &str) -> Value {
    let mut note = row(id, "user", text);
    note["display_kind"] = json!("process_complete");
    note
}

fn answered(to: &str, reply: &str) -> String {
    let outcome = format!("@{to} answered.");
    json!({"outcome": outcome, "reply": reply, "status": "settled", "delivery_id": "d1"})
        .to_string()
}

/// The fake gateway with the bot `beta` shown as `Juno`.
fn named() -> FakeGateway {
    let mut state = state("slow");
    state.profiles[1]["display_name"] = json!("Juno");
    FakeGateway::start(state)
}

#[test]
fn what_another_bot_answered_is_its_message_and_no_background_process() {
    let gateway = named();
    let fan_out = json!({
        "outcome": "@juno answered. @vega never answered: it is away.",
        "replies": [
            {"to": "@beta", "status": "settled", "reply": "Two is right."},
            {"to": "@vega", "status": "cancelled"},
        ],
    });
    let waiter = format!("{RUNNER} --wait-reply /tmp/reply.json '@lyra on laptop' 600");
    let peer = format!(
        "{RUNNER} --run-delivery {AUTHOR} stdin /tmp/dm-2.txt \
         /opt/hermes/bin/hermes -p alpha peer dm studio/nova"
    );
    let older = local("beta").replace("dm_delivery.py", "bot_mode_dm.py");
    let batch = format!(
        "[IMPORTANT: 2 background processes completed. Treat these results as one batch.]\n\n\
         {}\n\n{}",
        end("make build", 0, "built"),
        end(&local("beta"), 0, &answered("beta", "Batched.")),
    );
    let mut rows = hello();
    rows.extend([
        row(3, "user", "Ask them."),
        messaged("beta"),
        row(4, "assistant", "I asked."),
        completion(
            5,
            &end(&local("beta"), 0, &answered("beta", "The plan is fine.")),
        ),
        row(6, "assistant", "Juno says it is fine."),
        completion(
            7,
            &end(&waiter, 0, "Reply from @lyra on laptop:\nAll green."),
        ),
        completion(
            8,
            &end(
                &format!("{RUNNER} --fan-out /tmp/spec.json"),
                0,
                &fan_out.to_string(),
            ),
        ),
        completion(9, &end(&peer, 0, "The disk is fine.")),
        completion(10, &end(&older, 0, &answered("beta", "Older."))),
        completion(11, &batch),
        // Nothing came back.
        completion(
            12,
            &end(&waiter, 1, "No reply from @lyra on laptop within 600s."),
        ),
        completion(
            13,
            &end(
                &local("beta"),
                1,
                r#"{"error": "refused", "reason": "busy"}"#,
            ),
        ),
        completion(14, &end(&peer, 0, "(no reply)")),
        // A command of his that only names the runner is a process as any other.
        completion(15, &end("grep -n x bots/dm_delivery.py", 0, "1:x")),
    ]);
    stored(&gateway, rows);

    let harness = opened(&gateway, CHAT);

    let lines = [
        "user: Ask them.",
        "reply: I asked.",
        "peer Juno: The plan is fine.",
        "reply: Juno says it is fine.",
        "peer lyra: All green.",
        "peer Juno: Two is right.",
        "receipt: No reply from vega",
        "peer nova: The disk is fine.",
        "peer Juno: Older.",
        "peer Juno: Batched.",
        "receipt: Background process finished",
        "receipt: No reply from lyra",
        "receipt: No reply from Juno",
        "receipt: No reply from nova",
        "receipt: Background process finished",
    ];
    assert_eq!(
        transcript(&harness.conversation(CHAT)),
        [&BEFORE[..], &lines[..]].concat()
    );
    let mut distinct = ids(&harness, CHAT);
    let all = distinct.len();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), all);
}

#[test]
fn an_answer_that_arrives_live_shows_as_the_message_of_that_bot() {
    let gateway = named();
    let harness = attached(&gateway);
    let say = |kind, payload| gateway.event(Some(CHAT), kind, payload);
    let text = end(&local("beta"), 0, &answered("beta", "The plan is fine."));
    let input = json!({
        "admission_id": "a1", "input_id": "note:1", "text": text, "status": "started",
        "steering": false, "automation": true, "display_kind": "process_complete",
    });
    say("session.info", json!({"running": true, "pending": [input]}));
    gateway.emit(&json!({
        "jsonrpc": "2.0", "method": "event",
        "params": {
            "type": "message.start", "session_id": CHAT, "admission_id": "a1",
            "payload": {"turn_id": "t1"},
        },
    }));
    let delta = json!({"text": "Good.", "turn_id": "t1", "segment": 0, "offset": 0});
    say("message.delta", delta);

    let live = [
        BEFORE[0],
        BEFORE[1],
        "peer Juno: The plan is fine.",
        "replying: Good.",
    ];
    wait_for_lines(&harness, CHAT, &live);
}

#[test]
fn the_answer_does_not_say_who_it_replies_to_when_this_bot_had_asked_that_one() {
    let gateway = named();
    let juno = "Message from 🤖 Juno (@beta): Done.";
    let vega = "Message from 🤖 Vega (@vega@laptop): Hi.";
    let mut rows = hello();
    rows.extend([
        row(3, "user", "Ask them."),
        messaged("@Beta@laptop"),
        row(4, "assistant", "I asked."),
        // Asked: no line.
        delivered(5, juno),
        row(6, "assistant", "Noted."),
        // Not asked.
        delivered(7, vega),
        row(8, "assistant", "Hello, Vega."),
        // It spoke since it was asked.
        delivered(9, juno),
        row(10, "assistant", "Again?"),
        // A list of targets, and what a process brought back in between.
        completion(11, &end("make build", 0, "built")),
        messaged("team/vega, juno"),
        row(12, "assistant", "Asked both."),
        delivered(13, juno),
        row(14, "assistant", "Thanks."),
        // His own message stands between the question and this one.
        row(15, "user", "Ask again."),
        messaged("beta"),
        row(16, "assistant", "Asked."),
        row(17, "user", "Wait."),
        row(18, "assistant", "Waiting."),
        delivered(19, juno),
        row(20, "assistant", "It is here."),
        // Only the first answer to a message names its sender, and a note before it does not
        // take the name away.
        delivered(21, vega),
        completion(22, &end("make build", 0, "built")),
        row(23, "assistant", "Both seen."),
        completion(24, &end("make build", 0, "built")),
        row(25, "assistant", "And again."),
    ]);
    stored(&gateway, rows);

    let harness = opened(&gateway, CHAT);

    let replies: Vec<String> = transcript(&harness.conversation(CHAT))
        .into_iter()
        .filter(|line| line.starts_with("reply"))
        .collect();
    assert_eq!(
        replies,
        [
            "reply: Hi, how can I help?",
            "reply: I asked.",
            "reply: Noted.",
            "reply to Vega: Hello, Vega.",
            "reply to Juno: Again?",
            "reply: Asked both.",
            "reply: Thanks.",
            "reply: Asked.",
            "reply: Waiting.",
            "reply to Juno: It is here.",
            "reply to Vega: Both seen.",
            "reply: And again.",
        ]
    );
}

#[test]
fn a_live_answer_to_a_bot_that_was_asked_does_not_name_it() {
    let gateway = named();
    let mut rows = hello();
    rows.extend([
        row(3, "user", "Ask Juno."),
        messaged("beta"),
        row(4, "assistant", "I asked."),
    ]);
    stored(&gateway, rows);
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

    wait_for("the live answer", || {
        transcript(&harness.conversation(CHAT)).ends_with(&[SHOWN.into(), "replying: Yes.".into()])
    });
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
