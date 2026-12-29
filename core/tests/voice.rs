//! A voice note: the gateway transcribes it, and the words go as his message.

mod support;

use ortzi_core::{ItemBody, OrtziError, PlaceRef, VoiceNote};
use serde_json::json;
use support::fake_gateway::{FakeGateway, NEW_SESSION, State, TRANSCRIBE};
use support::scene::*;
use support::{Harness, transcript};

const HEARD: &str = "Water the plants.";
const NOT_TRANSCRIBED: &str = "The gateway could not transcribe the note";
const NO_WORDS: &str = "The note has no words";

fn note() -> Option<VoiceNote> {
    Some(VoiceNote {
        audio_base64: "c291bmQ=".into(),
        mime_type: "audio/mp4".into(),
        seconds: 7,
    })
}

fn gateway_that_hears(words: &str) -> FakeGateway {
    FakeGateway::start(State {
        transcript: Some(words.into()),
        ..state("slow")
    })
}

/// The seconds of each message of his, in order.
fn voices(harness: &Harness, id: &str) -> Vec<Option<u32>> {
    let items = harness.conversation(id).items.into_iter();
    items
        .filter_map(|item| match item.body {
            ItemBody::User { voice_seconds, .. } => Some(voice_seconds),
            _ => None,
        })
        .collect()
}

#[test]
fn a_note_is_transcribed_by_its_bot_and_sent_as_his_message() {
    let gateway = gateway_that_hears(HEARD);
    let harness = opened(&gateway, CHAT);

    harness
        .core
        .send(CHAT.into(), "ignored".into(), note())
        .unwrap();

    let asked = gateway.called(TRANSCRIBE);
    assert_eq!(asked["profile"], "alpha");
    assert_eq!(asked["data_url"], "data:audio/mp4;base64,c291bmQ=");
    assert_eq!(asked["mime_type"], "audio/mp4");
    assert_eq!(gateway.called("prompt.submit")["text"], HEARD);
    assert_eq!(
        transcript(&harness.conversation(CHAT))[2..],
        [format!("user: {HEARD}")]
    );
    assert_eq!(voices(&harness, CHAT), [None, Some(7)]);
}

#[test]
fn a_new_session_starts_with_the_words_of_a_note() {
    let gateway = gateway_that_hears(HEARD);
    let harness = online(&gateway);
    let place = PlaceRef {
        bot_id: "alpha".into(),
        project_id: None,
    };

    let id = harness
        .core
        .create_session(place, String::new(), None, None, note())
        .unwrap();

    assert_eq!(id, NEW_SESSION);
    assert_eq!(gateway.called(TRANSCRIBE)["profile"], "alpha");
    assert_eq!(gateway.called("prompt.submit")["text"], HEARD);
    assert_eq!(voices(&harness, &id), [Some(7)]);
}

#[test]
fn a_note_during_a_running_turn_is_a_steer_and_stays_a_note_when_the_rows_come() {
    let gateway = gateway_that_hears("Also this.");
    let harness = mid_turn(&gateway, "slow");

    harness
        .core
        .send("slow".into(), String::new(), note())
        .unwrap();

    assert_eq!(gateway.called("session.steer")["text"], "Also this.");
    let lines = ["user: Go.", "reply: First.", "steer: Also this."];
    wait_for_lines(&harness, "slow", &lines);
    assert_eq!(voices(&harness, "slow"), [None, Some(7)]);

    let mut rows = json!([
        row(1, "user", "Go."),
        row(2, "assistant", "First."),
        row(3, "user", "Also this."),
        row(4, "assistant", "Second."),
    ]);
    let sent = ids(&harness, "slow")[0]
        .trim_start_matches("u:")
        .to_string();
    rows[0]["display_metadata"] = json!({"submission_id": sent});
    gateway
        .state
        .lock()
        .unwrap()
        .rows
        .insert("slow".into(), rows);
    gateway.event(
        Some("slow"),
        "message.complete",
        json!({"text": "Second.", "status": "complete",
            "persisted_turn": {"final_assistant_row_id": 4}}),
    );

    let after = [lines[0], lines[1], lines[2], "reply: Second."];
    wait_for_lines(&harness, "slow", &after);
    assert_eq!(voices(&harness, "slow"), [None, Some(7)]);
}

/// Sends a note that is refused, then a message, and says why the note was. That the message is
/// the first one that the gateway gets shows that the note sent nothing.
fn refusal(gateway: &FakeGateway) -> String {
    let harness = opened(gateway, CHAT);
    let before = transcript(&harness.conversation(CHAT));

    let refused = harness.core.send(CHAT.into(), "ignored".into(), note());

    assert_eq!(transcript(&harness.conversation(CHAT)), before);
    harness
        .core
        .send(CHAT.into(), "Typed.".into(), None)
        .unwrap();
    assert_eq!(gateway.called("prompt.submit")["text"], "Typed.");
    match refused {
        Err(OrtziError::Refused { reason }) => reason,
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_note_that_the_gateway_cannot_transcribe_sends_nothing() {
    let gateway = FakeGateway::start(state("slow"));

    assert_eq!(refusal(&gateway), NOT_TRANSCRIBED);
}

#[test]
fn a_note_without_words_sends_nothing() {
    let gateway = gateway_that_hears("  ");

    assert_eq!(refusal(&gateway), NO_WORDS);
}

#[test]
fn a_draft_whose_note_is_not_transcribed_makes_no_session() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = online(&gateway);
    let place = PlaceRef {
        bot_id: "alpha".into(),
        project_id: None,
    };

    let refused = harness
        .core
        .create_session(place.clone(), String::new(), None, None, note());

    assert!(refused.is_err());
    harness
        .core
        .create_session(place, "Typed.".into(), None, None, None)
        .unwrap();
    // The first session that the gateway is asked for is the typed one.
    gateway.called("session.create");
    assert_eq!(gateway.called("prompt.submit")["text"], "Typed.");
}

/// Lets a turn wait for him, so that what he sends next waits in the queue.
fn ask_for_approval(gateway: &FakeGateway, harness: &Harness) {
    let prompt = json!({"kind": "approval", "prompt_id": "p1", "command": "rm notes"});
    gateway.event(Some("slow"), "approval.request", prompt);
    wait_for("the request", || {
        harness.conversation("slow").request.is_some()
    });
}

/// The gateway starts the queued message that it holds under this submission id.
fn start_queued(gateway: &FakeGateway, input_id: &serde_json::Value) {
    let input = json!({
        "input_id": input_id, "admission_id": "adm-9", "status": "started", "text": HEARD,
    });
    let info = json!({"running": true, "pending": [input]});
    gateway.event(Some("slow"), "session.info", info);
}

#[test]
fn a_queued_note_stays_a_note_when_the_message_before_it_is_edited() {
    let gateway = gateway_that_hears(HEARD);
    let harness = mid_turn(&gateway, "slow");
    ask_for_approval(&gateway, &harness);
    harness
        .core
        .send("slow".into(), "First.".into(), None)
        .unwrap();
    gateway.called("prompt.submit");
    harness
        .core
        .send("slow".into(), String::new(), note())
        .unwrap();
    gateway.called("prompt.submit");

    let first = harness.conversation("slow").queue.messages[0].id.clone();
    harness
        .core
        .edit_queued("slow".into(), first, "First, edited.".into())
        .unwrap();
    gateway.called("prompt.replace_queued");
    let moved = gateway.called("prompt.replace_queued")["submission_id"].clone();
    start_queued(&gateway, &moved);

    wait_for("the queued note to start", || {
        voices(&harness, "slow") == [None, Some(7)]
    });
}

#[test]
fn a_queued_note_is_still_a_note_when_it_gets_its_turn() {
    let gateway = gateway_that_hears(HEARD);
    let harness = mid_turn(&gateway, "slow");
    ask_for_approval(&gateway, &harness);

    harness
        .core
        .send("slow".into(), String::new(), note())
        .unwrap();

    let queued = gateway.called("prompt.submit");
    assert_eq!(queued["queued"], true);
    assert_eq!(queued["text"], HEARD);
    start_queued(&gateway, &queued["submission_id"]);

    wait_for("the queued note to start", || {
        voices(&harness, "slow") == [None, Some(7)]
    });
}
