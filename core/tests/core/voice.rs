//! A voice note: the gateway transcribes it, and the words go as his message.

use crate::support::fake_gateway::{FakeGateway, NEW_SESSION, State, TRANSCRIBE};
use crate::support::scene::*;
use crate::support::{Harness, transcript};
use ortzi_core::{ItemBody, OrtziError, PlaceRef, VoiceNote};
use serde_json::json;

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

    assert_eq!(gateway.called("session.redirect")["text"], "Also this.");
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

/// A gateway whose transcriptions wait for `release`.
fn slow_to_transcribe(words: Option<&str>) -> FakeGateway {
    FakeGateway::start(State {
        transcript: words.map(Into::into),
        holding: vec![TRANSCRIBE.into()],
        ..state("slow")
    })
}

fn draft() -> PlaceRef {
    PlaceRef {
        bot_id: "alpha".into(),
        project_id: None,
    }
}

/// Long enough for a call that was started on another thread to take its place. A call that only
/// waits says nothing to the gateway that a test could wait for.
fn let_it_line_up() {
    std::thread::sleep(std::time::Duration::from_millis(300));
}

#[test]
fn what_he_sends_after_a_note_goes_after_it() {
    let gateway = slow_to_transcribe(Some(HEARD));
    let harness = opened(&gateway, CHAT);
    let core = &harness.core;

    std::thread::scope(|scope| {
        let first = scope.spawn(|| core.send(CHAT.into(), String::new(), note()));
        gateway.called(TRANSCRIBE);
        core.send(CHAT.into(), "Typed.".into(), None).unwrap();
        core.queue(CHAT.into(), "Later.".into()).unwrap();
        core.send("slow".into(), "Elsewhere.".into(), None).unwrap();
        // Another conversation does not wait.
        assert_eq!(gateway.called("prompt.submit")["text"], "Elsewhere.");
        // A second note that is transcribed before the first still goes after it.
        let mut state = gateway.state.lock().unwrap();
        state.holding.clear();
        state.transcript = Some("Second note.".into());
        drop(state);
        let second = scope.spawn(|| core.send(CHAT.into(), String::new(), note()));
        gateway.called(TRANSCRIBE);
        gateway.release();
        first.join().unwrap().unwrap();
        second.join().unwrap().unwrap();
    });

    assert_eq!(gateway.called("prompt.submit")["text"], HEARD);
    assert_eq!(gateway.called("session.redirect")["text"], "Typed.");
    let queued = gateway.called("prompt.submit");
    assert_eq!(queued["text"], "Later.");
    assert_eq!(queued["queued"], true);
    assert_eq!(gateway.called("session.redirect")["text"], "Second note.");
}

fn queued(harness: &Harness) -> Vec<(String, String)> {
    let messages = harness.conversation(CHAT).queue.messages.into_iter();
    messages.map(|m| (m.id, m.text)).collect()
}

#[test]
fn what_waits_behind_a_note_shows_at_once_and_the_note_comes_in_above_it() {
    let gateway = slow_to_transcribe(Some(HEARD));
    let harness = opened(&gateway, CHAT);
    let core = &harness.core;
    let before = harness.conversation(CHAT).items.len();

    let (typed, later) = std::thread::scope(|scope| {
        let note = scope.spawn(|| core.send(CHAT.into(), String::new(), note()));
        gateway.called(TRANSCRIBE);
        core.send(CHAT.into(), "Typed.".into(), None).unwrap();
        core.queue(CHAT.into(), "Later.".into()).unwrap();

        let waiting = harness.conversation(CHAT);
        assert_eq!(transcript(&waiting)[before..], ["user: Typed."]);
        let later = queued(&harness);
        assert_eq!(later.len(), 1);
        assert_eq!(later[0].1, "Later.");
        let replayed = harness.caught_up(CHAT);
        assert_eq!(replayed.items, waiting.items);
        assert_eq!(replayed.queue, waiting.queue);
        gateway.release();
        note.join().unwrap().unwrap();
        (waiting.items[before].id.clone(), later)
    });

    let after = harness.conversation(CHAT);
    assert_eq!(
        transcript(&after)[before..],
        [format!("user: {HEARD}"), "steer: Typed.".into()]
    );
    assert_eq!(after.items[before + 1].id, typed);
    assert_eq!(queued(&harness), later);
    let replayed = harness.caught_up(CHAT);
    assert_eq!(replayed.items, after.items);
    assert_eq!(replayed.queue, after.queue);
    assert_eq!(harness.snapshots(CHAT), 1);
}

#[test]
fn what_he_queued_behind_a_note_can_still_be_changed_or_dropped() {
    let gateway = slow_to_transcribe(Some(HEARD));
    let harness = opened(&gateway, CHAT);
    let core = &harness.core;

    std::thread::scope(|scope| {
        let note = scope.spawn(|| core.send(CHAT.into(), String::new(), note()));
        gateway.called(TRANSCRIBE);
        core.queue(CHAT.into(), "One.".into()).unwrap();
        core.queue(CHAT.into(), "Two.".into()).unwrap();
        let ids: Vec<String> = queued(&harness).into_iter().map(|m| m.0).collect();
        core.edit_queued(CHAT.into(), ids[0].clone(), "One, better.".into())
            .unwrap();
        core.remove_queued(CHAT.into(), ids[1].clone()).unwrap();
        gateway.release();
        note.join().unwrap().unwrap();
    });

    assert_eq!(gateway.called("prompt.submit")["text"], HEARD);
    assert_eq!(gateway.called("prompt.submit")["text"], "One, better.");
    assert_eq!(gateway.calls("prompt.submit"), 0);
}

#[test]
fn a_note_that_is_refused_lets_what_came_after_it_go() {
    let gateway = slow_to_transcribe(None);
    let harness = opened(&gateway, CHAT);
    let core = &harness.core;

    std::thread::scope(|scope| {
        let refused = scope.spawn(|| core.send(CHAT.into(), String::new(), note()));
        gateway.called(TRANSCRIBE);
        core.send(CHAT.into(), "Typed.".into(), None).unwrap();
        gateway.release();
        assert!(refused.join().unwrap().is_err());
    });

    assert_eq!(gateway.called("prompt.submit")["text"], "Typed.");
}

#[test]
fn what_he_sends_into_a_draft_after_its_note_goes_into_that_session() {
    let gateway = slow_to_transcribe(Some(HEARD));
    let harness = online(&gateway);
    let core = &harness.core;
    let make = |text: &str, voice| core.create_session(draft(), text.into(), None, None, voice);

    std::thread::scope(|scope| {
        let first = scope.spawn(|| make("", note()));
        gateway.called(TRANSCRIBE);
        let typed = scope.spawn(|| make("Typed.", None));
        let_it_line_up();
        gateway.release();
        assert_eq!(first.join().unwrap().unwrap(), NEW_SESSION);
        assert_eq!(typed.join().unwrap().unwrap(), NEW_SESSION);
    });

    gateway.called("session.create");
    assert_eq!(gateway.called("prompt.submit")["text"], HEARD);
    assert_eq!(gateway.called("session.redirect")["text"], "Typed.");
    assert_eq!(gateway.calls("session.create"), 0);
}

#[test]
fn a_draft_whose_note_is_refused_is_made_by_what_came_after_it() {
    let gateway = slow_to_transcribe(None);
    let harness = online(&gateway);
    let core = &harness.core;
    let make = |text: &str, voice| core.create_session(draft(), text.into(), None, None, voice);

    std::thread::scope(|scope| {
        let refused = scope.spawn(|| make("", note()));
        gateway.called(TRANSCRIBE);
        let typed = scope.spawn(|| make("Typed.", None));
        let_it_line_up();
        gateway.release();
        assert!(refused.join().unwrap().is_err());
        assert_eq!(typed.join().unwrap().unwrap(), NEW_SESSION);
    });

    assert_eq!(gateway.called("prompt.submit")["text"], "Typed.");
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
    let waits = json!({"id": "slow", "session_key": "slow", "status": "waiting"});
    gateway
        .state
        .lock()
        .unwrap()
        .active
        .insert("alpha".into(), vec![waits]);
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
