//! While the chat compresses, the line says so. The frames have the shapes that a rig sends.

use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use crate::support::{Harness, transcript};
use ortzi_core::*;
use serde_json::{Value, json};

const SUBMIT: &str = "prompt.submit";
const START: &str = "message.start";
const DELTA: &str = "message.delta";
const COMPLETE: &str = "message.complete";
const STATUS: &str = "status.update";
const SAYS: &str = "Compressing the chat";
const ANSWER: &str = "🗜️ Compressed: 128 → 22 messages\nApprox request size: ~11 → ~7 tokens";
const LINE: &str = "ran /compress: 🗜\u{fe0f} Compressed: 128 → 22 messages";
const BEFORE: [&str; 2] = ["user: Hello.", "reply: Hi, how can I help?"];

fn lines(after: &[&'static str]) -> Vec<&'static str> {
    [&BEFORE[..], after].concat()
}

fn send(gateway: &FakeGateway, harness: &Harness, text: &str) -> String {
    harness.core.send(CHAT.into(), text.into(), None).unwrap();
    let sent = gateway.called(SUBMIT);
    let id = sent["submission_id"].as_str().unwrap().to_string();
    gateway.event(Some(CHAT), START, json!({"turn_id": "t1"}));
    id
}

fn tells(gateway: &FakeGateway, kind: &str) {
    let payload = json!({"kind": kind, "text": "Said by the gateway."});
    gateway.event(Some(CHAT), STATUS, payload);
}

fn waits_for_status(harness: &Harness, text: &str) {
    wait_for(text, || status(harness, CHAT).as_deref() == Some(text));
}

fn waits_for_the_end(harness: &Harness) {
    wait_for("the end", || status(harness, CHAT).is_none());
}

/// How the gateway ends a command: with no usage and no saved turn.
fn answers(gateway: &FakeGateway) {
    let payload = json!({"text": ANSWER, "status": "complete"});
    gateway.event(Some(CHAT), COMPLETE, payload);
}

fn ends(gateway: &FakeGateway, text: &str) {
    let payload = json!({"text": text, "status": "complete", "usage": {}});
    gateway.event(Some(CHAT), COMPLETE, payload);
}

#[test]
fn the_line_says_that_the_chat_compresses_until_the_compaction_ends() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, CHAT);
    send(&gateway, &harness, "Go.");
    waits_for_status(&harness, "Working");

    tells(&gateway, "compacting");
    waits_for_status(&harness, SAYS);
    let line = harness.conversation(CHAT).status.unwrap();
    assert_eq!(line.open_text, SAYS);
    assert!(!line.command);

    // Nothing else that the turn does ends the words: the repeat, a warning, a step, text.
    tells(&gateway, "compacting");
    tells(&gateway, "warn");
    let step =
        json!({"tool_id": "1", "tool_call_id": "1", "name": "terminal", "args": {"command": "ls"}});
    gateway.event(Some(CHAT), "tool.start", step);
    let delta = json!({"text": "Done.", "turn_id": "t1", "segment": 0, "offset": 0});
    gateway.event(Some(CHAT), DELTA, delta);
    wait_for_lines(&harness, CHAT, &lines(&["user: Go.", "replying: Done."]));
    let line = harness.conversation(CHAT).status.unwrap();
    assert_eq!((line.text.as_str(), line.open_text.as_str()), (SAYS, SAYS));
    assert_eq!(line.steps.len(), 1);

    // Then it says what runs, here the step.
    tells(&gateway, "compacted");
    wait_for("what runs", || {
        status(&harness, CHAT).is_some_and(|text| text != SAYS)
    });
    // One pair can follow another at once.
    tells(&gateway, "compacting");
    waits_for_status(&harness, SAYS);
    tells(&gateway, "compacted");
    wait_for("what runs", || {
        status(&harness, CHAT).is_some_and(|text| text != SAYS)
    });
    // Nothing of it stays in the chat.
    let read = transcript(&harness.conversation(CHAT));
    assert_eq!(read, lines(&["user: Go.", "replying: Done."]));
}

#[test]
fn the_words_do_not_outlive_the_turn() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, CHAT);
    send(&gateway, &harness, "Go.");
    harness
        .core
        .queue(CHAT.into(), "Then this.".into())
        .unwrap();
    let id = gateway.called(SUBMIT)["submission_id"].clone();
    let admission = format!("adm-{}", id.as_str().unwrap());
    let waits = json!({"input_id": id, "admission_id": admission, "text": "Then this.",
        "status": "queued"});
    let said = json!({"running": true, "queue_held": false, "pending": [waits]});
    gateway.event(Some(CHAT), "session.info", said);
    tells(&gateway, "compacting");
    waits_for_status(&harness, SAYS);

    // The end of the compaction is never heard.
    ends(&gateway, "Done.");
    gateway.emit(&json!({"method": "event", "params": {
        "type": START, "session_id": CHAT, "admission_id": admission,
        "payload": {"turn_id": "t2"},
    }}));
    waits_for_status(&harness, "Working");

    tells(&gateway, "compacting");
    waits_for_status(&harness, SAYS);
    ends(&gateway, "Done too.");
    waits_for_the_end(&harness);
}

/// The quiet line of the command that has no answer yet.
fn unanswered(harness: &Harness) -> (String, String) {
    let shown = harness.conversation(CHAT);
    let item = shown.items.last().expect("an item");
    let ItemBody::Ran {
        command,
        line,
        markdown,
        ..
    } = &item.body
    else {
        panic!("no quiet line, but {:?}", item.body);
    };
    assert_eq!((line.as_str(), markdown.as_str()), ("", ""));
    (item.id.clone(), command.clone())
}

#[test]
fn a_typed_compress_is_a_quiet_line_from_the_start() {
    for typed in ["/compress", "/compact the plan"] {
        let gateway = FakeGateway::start(state("slow"));
        let harness = opened(&gateway, CHAT);

        send(&gateway, &harness, typed);
        waits_for_status(&harness, SAYS);
        let (id, command) = unanswered(&harness);
        assert_eq!(command, typed);
        // No view that a shell got drew it as a bubble of his, not even for one frame.
        let shown = format!("{:?}", harness.patches(CHAT));
        assert!(!shown.contains(&format!("text: \"{typed}\"")), "{shown}");

        answers(&gateway);
        waits_for_the_end(&harness);
        let shown = harness.conversation(CHAT);
        let item = shown.items.last().unwrap();
        assert_eq!(item.id, id);
        assert!(matches!(&item.body, ItemBody::Ran { markdown, .. } if markdown == ANSWER));
        assert_eq!(shown.items.len(), 3);
    }
}

#[test]
fn a_compress_that_only_previews_stays_like_another_command() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, CHAT);

    send(&gateway, &harness, "/compress --preview");
    waits_for_status(&harness, "Working");

    wait_for_lines(&harness, CHAT, &lines(&["user: /compress --preview"]));
}

/// The chat is opened while the `/compress` of another device runs.
#[test]
fn a_compress_of_another_device_is_the_same() {
    let gateway = FakeGateway::start(state("slow"));
    let input = json!({"admission_id": "a1", "input_id": "s1", "text": "/compress",
        "status": "started"});
    let resumed = json!({"session_id": CHAT, "running": true, "pending": [input]});
    gateway
        .state
        .lock()
        .unwrap()
        .answers
        .insert("session.resume".into(), resumed);
    let harness = opened(&gateway, CHAT);

    waits_for_status(&harness, SAYS);
    assert_eq!(unanswered(&harness).1, "/compress");

    answers(&gateway);
    waits_for_the_end(&harness);
    wait_for_lines(&harness, CHAT, &lines(&[LINE]));
}

/// The gateway takes a steer during a `/compress` and drops it.
#[test]
fn a_message_sent_while_the_chat_compresses_waits_for_its_end() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, CHAT);
    send(&gateway, &harness, "/compress");
    waits_for_status(&harness, SAYS);
    // The composer says so before he sends it.
    assert!(harness.conversation(CHAT).composer.waits);

    harness
        .core
        .send(CHAT.into(), "And then?".into(), None)
        .unwrap();

    let sent: Value = gateway.called(SUBMIT);
    assert_eq!(
        (&sent["text"], &sent["queued"]),
        (&json!("And then?"), &json!(true))
    );
    let queued = harness.conversation(CHAT).queue.messages;
    assert_eq!(queued.len(), 1);
}
