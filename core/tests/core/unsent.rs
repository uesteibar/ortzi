//! A message of his that did not go: it says why, and he sends it again, throws it away or takes
//! it back into the composer.

use crate::support::fake_gateway::{FakeGateway, IMAGE_UPLOAD};
use crate::support::scene::*;
use crate::support::{Harness, transcript};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ortzi_core::{Attachment, ItemBody, OrtziError};
use serde_json::json;

const CHAT_ID: &str = "slow";

fn refuse(gateway: &FakeGateway, method: &str, reason: &str) {
    let mut state = gateway.state.lock().unwrap();
    state
        .refusals
        .insert(method.to_string(), reason.to_string());
}

fn accept(gateway: &FakeGateway, method: &str) {
    gateway.state.lock().unwrap().refusals.remove(method);
}

fn send(harness: &Harness, text: &str) {
    harness
        .core
        .send(CHAT_ID.into(), text.into(), None)
        .unwrap();
}

fn lines(harness: &Harness, expected: &[&str]) {
    wait_for_lines(harness, CHAT_ID, expected);
}

/// The id of the first of his messages that did not go.
fn unsent(harness: &Harness) -> String {
    let items = harness.conversation(CHAT_ID).items;
    let unsent = items.into_iter().find(|item| {
        matches!(
            item.body,
            ItemBody::User {
                not_sent: Some(_),
                ..
            }
        )
    });
    unsent.expect("a message that did not go").id
}

fn retry(harness: &Harness, item_id: &str) {
    let core = &harness.core;
    core.retry(CHAT_ID.into(), item_id.into()).unwrap();
}

fn not_sent(text: &str, why: &str) -> String {
    format!("user: {text} [not sent: {why}]")
}

/// A chat with one message that the gateway refused, and takes the next time.
fn refused(text: &str, reason: &str) -> (FakeGateway, Harness, serde_json::Value) {
    let gateway = FakeGateway::start(state(CHAT_ID));
    let harness = opened(&gateway, CHAT_ID);
    refuse(&gateway, "prompt.submit", reason);
    send(&harness, text);
    let first = gateway.called("prompt.submit");
    let why = format!("Hermes refused it ({reason})");
    lines(&harness, &[&not_sent(text, &why)]);
    accept(&gateway, "prompt.submit");
    (gateway, harness, first)
}

#[test]
fn a_refusal_is_said_under_the_bubble_in_words() {
    for (code, words) in [
        ("runtime_draining", "Hermes is restarting"),
        ("queue_full", "Too many messages are waiting"),
        (
            "storage_unavailable",
            "Hermes refused it (storage_unavailable)",
        ),
    ] {
        let gateway = FakeGateway::start(state(CHAT_ID));
        let harness = opened(&gateway, CHAT_ID);
        refuse(&gateway, "prompt.submit", code);

        send(&harness, "Go.");

        lines(&harness, &[&not_sent("Go.", words)]);
        assert_eq!(status(&harness, CHAT_ID), None);
    }
}

#[test]
fn a_message_sent_again_keeps_its_bubble_and_the_id_the_gateway_knows_it_by() {
    let (gateway, harness, first) = refused("Go.", "storage_unavailable");
    let item_id = unsent(&harness);

    retry(&harness, &item_id);

    let again = gateway.called("prompt.submit");
    assert_eq!(again["submission_id"], first["submission_id"]);
    assert_eq!(again["text"], "Go.");
    lines(&harness, &["user: Go."]);
    assert_eq!(harness.conversation(CHAT_ID).items[0].id, item_id);
    assert!(status(&harness, CHAT_ID).is_some());
}

#[test]
fn a_message_sent_again_goes_to_the_end() {
    let gateway = FakeGateway::start(state(CHAT_ID));
    let harness = opened(&gateway, CHAT_ID);
    refuse(&gateway, "prompt.submit", "queue_full");
    let full = "Too many messages are waiting";
    send(&harness, "One.");
    lines(&harness, &[&not_sent("One.", full)]);
    let first = unsent(&harness);
    send(&harness, "Two.");
    lines(
        &harness,
        &[&not_sent("One.", full), &not_sent("Two.", full)],
    );
    accept(&gateway, "prompt.submit");

    retry(&harness, &first);

    lines(&harness, &[&not_sent("Two.", full), "user: One."]);
}

#[test]
fn a_queued_message_that_did_not_go_is_queued_again() {
    let gateway = FakeGateway::start(state(CHAT_ID));
    let harness = mid_turn(&gateway, CHAT_ID);
    refuse(&gateway, "prompt.submit", "queue_full");
    harness.core.queue(CHAT_ID.into(), "Later.".into()).unwrap();
    let first = gateway.called("prompt.submit");
    let failed = not_sent("Later.", "Too many messages are waiting");
    lines(&harness, &["user: Go.", "replying: First.", &failed]);
    accept(&gateway, "prompt.submit");

    retry(&harness, &unsent(&harness));

    let again = gateway.called("prompt.submit");
    assert_eq!(again["queued"], true);
    assert_eq!(again["submission_id"], first["submission_id"]);
    lines(&harness, &["user: Go.", "replying: First."]);
    let queue = harness.conversation(CHAT_ID).queue.messages;
    let waiting: Vec<String> = queue.into_iter().map(|m| m.text).collect();
    assert_eq!(waiting, ["Later."]);
}

fn refused_steer() -> (FakeGateway, Harness) {
    let gateway = FakeGateway::start(state(CHAT_ID));
    let harness = mid_turn(&gateway, CHAT_ID);
    refuse(&gateway, "session.redirect", "nothing_to_steer");
    send(&harness, "Also this.");
    lines(
        &harness,
        &[
            "user: Go.",
            "reply: First.",
            "steer: Also this. [not sent: Hermes refused it (nothing_to_steer)]",
        ],
    );
    gateway.called("session.redirect");
    accept(&gateway, "session.redirect");
    (gateway, harness)
}

#[test]
fn a_steer_that_did_not_go_steers_the_turn_that_still_runs() {
    let (gateway, harness) = refused_steer();

    retry(&harness, &unsent(&harness));

    assert_eq!(gateway.called("session.redirect")["text"], "Also this.");
    lines(
        &harness,
        &["user: Go.", "reply: First.", "steer: Also this."],
    );
}

#[test]
fn a_steer_that_did_not_go_is_a_message_of_its_own_once_the_turn_is_over() {
    let (gateway, harness) = refused_steer();
    gateway.event(
        Some(CHAT_ID),
        "message.complete",
        json!({"turn_id": "t1", "text": "First.", "status": "complete"}),
    );
    wait_for("the end", || status(&harness, CHAT_ID).is_none());

    retry(&harness, &unsent(&harness));

    assert_eq!(gateway.called("prompt.submit")["text"], "Also this.");
    lines(
        &harness,
        &["user: Go.", "reply: First.", "user: Also this."],
    );
}

#[test]
fn a_message_that_did_not_go_can_be_thrown_away() {
    let (_gateway, harness, _) = refused("Go.", "storage_unavailable");

    harness
        .core
        .discard(CHAT_ID.into(), unsent(&harness))
        .unwrap();

    lines(&harness, &[]);
}

fn file(name: &str, mime: &str, content: &[u8]) -> Attachment {
    Attachment {
        name: name.into(),
        mime_type: mime.into(),
        data_base64: STANDARD.encode(content),
    }
}

fn files() -> Vec<Attachment> {
    let picture = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x02\0\0\0\x01not really a picture";
    vec![
        file("shot.png", "image/png", picture),
        file("notes.txt", "text/plain", b"One line of notes.\n"),
    ]
}

/// A chat with one message with two files that the gateway refused.
fn refused_files() -> (FakeGateway, Harness, serde_json::Value) {
    let gateway = FakeGateway::start(state(CHAT_ID));
    let harness = opened(&gateway, CHAT_ID);
    refuse(&gateway, "prompt.submit", "storage_unavailable");
    let core = &harness.core;
    core.send_with_files(CHAT_ID.into(), "Look.".into(), None, files())
        .unwrap();
    let first = gateway.called("prompt.submit");
    let why = "Hermes refused it (storage_unavailable)";
    lines(&harness, &[&not_sent("Look.", why)]);
    accept(&gateway, "prompt.submit");
    (gateway, harness, first)
}

#[test]
fn a_message_with_files_goes_again_as_it_was_and_uploads_nothing_anew() {
    let (gateway, harness, first) = refused_files();

    retry(&harness, &unsent(&harness));

    let (before, again) = gateway.calls_to("prompt.submit");
    let uploads = |name: &String| name == IMAGE_UPLOAD || name == "file.attach";
    assert!(!before.iter().any(uploads), "{before:?}");
    for key in ["submission_id", "text", "attachments"] {
        assert_eq!(again[key], first[key], "{key}");
    }
    lines(&harness, &["user: Look."]);
}

#[test]
fn a_message_with_files_goes_back_into_the_composer_whole() {
    let (_gateway, harness, _) = refused_files();

    let back = harness
        .core
        .take_back(CHAT_ID.into(), unsent(&harness), 8)
        .unwrap();

    assert_eq!(back.text, "Look.");
    let content = |files: &[Attachment]| -> Vec<(String, String)> {
        let one = |f: &Attachment| (f.name.clone(), f.data_base64.clone());
        files.iter().map(one).collect()
    };
    assert_eq!(content(&back.files), content(&files()));
    lines(&harness, &[]);
}

#[test]
fn the_composer_takes_no_message_back_that_would_pass_ten_files() {
    let (_gateway, harness, _) = refused_files();

    let over = harness.core.take_back(CHAT_ID.into(), unsent(&harness), 9);

    match over {
        Err(OrtziError::Refused { reason }) => {
            assert_eq!(reason, "A message takes at most 10 files");
        }
        _ => panic!("not refused"),
    }
    assert_eq!(transcript(&harness.conversation(CHAT_ID)).len(), 1);
}

/// The gateway has another message under this id: sending under it again could only fail.
#[test]
fn a_message_that_the_gateway_knows_as_another_goes_again_under_a_new_id() {
    let (gateway, harness, first) = refused("Go.", "admission_conflict");

    retry(&harness, &unsent(&harness));

    let again = gateway.called("prompt.submit");
    assert_ne!(again["submission_id"], first["submission_id"]);
    lines(&harness, &["user: Go."]);
}

#[test]
fn a_message_whose_admission_was_rejected_goes_again_under_a_new_id() {
    let gateway = FakeGateway::start(state(CHAT_ID));
    let harness = opened(&gateway, CHAT_ID);
    let rejected = json!({"status": "terminal", "outcome": "rejected", "admission_id": "a1"});
    gateway
        .state
        .lock()
        .unwrap()
        .answers
        .insert("prompt.submit".into(), rejected);
    send(&harness, "Go.");
    let first = gateway.called("prompt.submit");
    lines(
        &harness,
        &[&not_sent("Go.", "Hermes refused it (rejected)")],
    );
    gateway.state.lock().unwrap().answers.clear();

    retry(&harness, &unsent(&harness));

    let again = gateway.called("prompt.submit");
    assert_ne!(again["submission_id"], first["submission_id"]);
    lines(&harness, &["user: Go."]);
}

/// The gateway took the message and ran it: only its answer was lost. Sending it again runs
/// nothing, and what is stored takes the place of the bubble.
#[test]
fn a_message_that_the_gateway_has_run_already_shows_what_is_stored() {
    let (gateway, harness, first) = refused("Go.", "storage_unavailable");
    {
        let mut state = gateway.state.lock().unwrap();
        let mut his = row(1, "user", "Go.");
        his["display_metadata"] = json!({"submission_id": first["submission_id"]});
        state
            .rows
            .insert(CHAT_ID.into(), json!([his, row(2, "assistant", "Done.")]));
        let ran = json!({"status": "terminal", "outcome": "completed", "admission_id": "a1"});
        state.answers.insert("prompt.submit".into(), ran);
    }

    retry(&harness, &unsent(&harness));

    lines(&harness, &["user: Go.", "reply: Done."]);
    assert_eq!(status(&harness, CHAT_ID), None);
}

/// The fixture backend, which the screens of both apps are built against, has such a message.
#[test]
fn the_fixture_does_not_take_a_message_that_begins_with_unsent_the_first_time() {
    let harness = crate::support::harness();
    let last = || {
        let conversation = harness.conversation("s_long");
        let last = conversation.items.last().expect("an item").clone();
        (last.id, last.body, conversation.status.is_some())
    };
    let core = &harness.core;

    core.send("s_long".into(), "unsent, try me".into(), None)
        .expect("a message");

    let (id, body, works) = last();
    let reason = match body {
        ortzi_core::ItemBody::User { not_sent, .. } => not_sent.and_then(|n| n.reason),
        other => panic!("not his message: {other:?}"),
    };
    assert_eq!(reason.as_deref(), Some("Hermes is restarting"));
    assert!(!works);

    core.retry("s_long".into(), id.clone()).expect("again");

    let (again, body, works) = last();
    assert_eq!(again, id);
    assert!(matches!(
        body,
        ortzi_core::ItemBody::User { not_sent: None, .. }
    ));
    assert!(works);
}
