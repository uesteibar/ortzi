//! Files that he attaches to a message.

use crate::support::fake_gateway::{
    FakeGateway, IMAGE_UPLOAD, NEW_SESSION, READ_DATA_URL, kept_picture,
};
use crate::support::scene::*;
use crate::support::{Harness, transcript};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ortzi_core::{Attachment, FileKind, FileRef, ItemBody, OrtziError, PlaceRef};
use serde_json::{Value, json};

/// A PNG as far as the core reads one: its signature and its size, 2 by 1.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x02\0\0\0\x01not really a picture";
const NOTES: &[u8] = b"One line of notes.\n";
const DOCUMENT_REF: &str = "@file:/cache/documents/notes.txt";

fn file(name: &str, mime: &str, content: &[u8]) -> Attachment {
    Attachment {
        name: name.into(),
        mime_type: mime.into(),
        data_base64: STANDARD.encode(content),
    }
}

fn picture() -> Attachment {
    file("shot.png", "image/png", PNG)
}

fn notes() -> Attachment {
    file("notes.txt", "text/plain", NOTES)
}

fn data_url(mime: &str, content: &[u8]) -> String {
    format!("data:{mime};base64,{}", STANDARD.encode(content))
}

/// The text and the files of each message of his, in order.
fn said(harness: &Harness, id: &str) -> Vec<(String, Vec<FileRef>)> {
    let items = harness.conversation(id).items.into_iter();
    items
        .filter_map(|item| match item.body {
            ItemBody::User { text, files, .. } => Some((text, files)),
            _ => None,
        })
        .collect()
}

fn names(files: &[FileRef]) -> Vec<&str> {
    files.iter().map(|file| file.name.as_str()).collect()
}

fn send(harness: &Harness, id: &str, text: &str, files: Vec<Attachment>) -> Result<(), OrtziError> {
    let core = &harness.core;
    core.send_with_files(id.into(), text.into(), None, files)
}

fn reason(result: Result<(), OrtziError>) -> String {
    match result {
        Err(OrtziError::Refused { reason }) => reason,
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_picture_and_a_document_reach_the_gateway_with_the_message() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, CHAT);

    send(&harness, CHAT, "Look at these.", vec![picture(), notes()]).unwrap();

    let uploaded = gateway.called(IMAGE_UPLOAD);
    assert_eq!(uploaded["profile"], "alpha");
    assert_eq!(uploaded["filename"], "shot.png");
    assert_eq!(uploaded["data_url"], data_url("image/png", PNG));
    let staged = gateway.called("file.attach");
    assert_eq!(staged["session_id"], CHAT);
    assert_eq!(staged["name"], "notes.txt");
    assert_eq!(staged["data_url"], data_url("text/plain", NOTES));
    let submitted = gateway.called("prompt.submit");
    assert_eq!(
        submitted["text"],
        format!("{DOCUMENT_REF}\n\nLook at these.")
    );
    assert_eq!(
        submitted["attachments"],
        json!([{"path": kept_picture("shot.png"), "mime": "image/png"}])
    );
    let (text, files) = said(&harness, CHAT).pop().unwrap();
    assert_eq!(text, "Look at these.");
    assert_eq!(names(&files), ["shot.png", "notes.txt"]);
    assert_eq!(files[0].kind, FileKind::Image);
    let image = files[0].image.as_ref().unwrap();
    assert_eq!((image.width, image.height), (2, 1));
    assert_eq!(
        harness.file_picture(&files[0]),
        Some(data_url("image/png", PNG))
    );
    assert_eq!(files[1].kind, FileKind::File);
    assert_eq!(files[1].size_bytes, Some(NOTES.len() as u64));
    assert_eq!(files[1].image, None);
}

#[test]
fn a_message_may_be_files_only() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, CHAT);

    send(&harness, CHAT, "", vec![picture()]).unwrap();

    let submitted = gateway.called("prompt.submit");
    assert_eq!(submitted["text"], "");
    assert_eq!(
        submitted["attachments"][0]["path"],
        kept_picture("shot.png")
    );
    let (text, files) = said(&harness, CHAT).pop().unwrap();
    assert_eq!((text.as_str(), names(&files)), ("", vec!["shot.png"]));
}

#[test]
fn a_new_session_takes_its_files_before_the_first_message() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = online(&gateway);
    let place = PlaceRef {
        bot_id: "alpha".into(),
        project_id: None,
    };

    let id = harness
        .core
        .create_session_with_files(place, String::new(), None, None, None, vec![notes()], None)
        .unwrap();

    assert_eq!(id, NEW_SESSION);
    assert_eq!(gateway.called("file.attach")["session_id"], NEW_SESSION);
    let submitted = gateway.called("prompt.submit");
    assert_eq!(submitted["session_id"], NEW_SESSION);
    assert_eq!(submitted["text"], DOCUMENT_REF);
    assert_eq!(names(&said(&harness, NEW_SESSION)[0].1), ["notes.txt"]);
}

#[test]
fn a_file_that_the_gateway_does_not_take_sends_nothing() {
    for (method, attachment) in [(IMAGE_UPLOAD, picture()), ("file.attach", notes())] {
        let mut state = state("slow");
        state
            .refusals
            .insert(method.into(), "invalid_params".into());
        let gateway = FakeGateway::start(state);
        let harness = opened(&gateway, CHAT);
        let name = attachment.name.clone();

        let refused = reason(send(&harness, CHAT, "Look.", vec![attachment]));

        assert!(refused.contains(&name), "{refused}");
        assert_eq!(gateway.calls("prompt.submit"), 0);
        assert_eq!(transcript(&harness.conversation(CHAT)).len(), 2);
    }
}

#[test]
fn files_over_the_limits_of_the_gateway_are_refused_before_anything_goes_up() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, CHAT);
    let megabytes = |count: usize| vec![b'a'; count * 1024 * 1024];
    let large = |start: &[u8], count| {
        let mut content = megabytes(count);
        content[..start.len()].copy_from_slice(start);
        content
    };
    let many = vec![notes(); 11];
    let one = vec![file("wide.png", "image/png", &large(PNG, 26))];
    let document = file("log.txt", "text/plain", &megabytes(65));
    let together = vec![document.clone(), document];

    for (files, said) in [(many, "10 files"), (one, "wide.png"), (together, "128 MB")] {
        let refused = reason(send(&harness, CHAT, "Look.", files));
        assert!(refused.contains(said), "{refused}");
    }

    gateway.called("session.resume");
    assert_eq!(gateway.calls(IMAGE_UPLOAD), 0);
    assert_eq!(transcript(&harness.conversation(CHAT)).len(), 2);
}

#[test]
fn files_cannot_steer_a_turn_so_they_are_queued() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = mid_turn(&gateway, "slow");

    send(&harness, "slow", "", vec![notes()]).unwrap();

    let submitted = gateway.called("prompt.submit");
    assert_eq!(submitted["queued"], true);
    assert_eq!(submitted["text"], DOCUMENT_REF);
    assert_eq!(gateway.calls("session.redirect"), 0);
    let waiting = harness.conversation("slow").queue.messages;
    assert_eq!(waiting[0].text, "notes.txt");
}

#[test]
fn an_edit_of_a_queued_message_keeps_its_files() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = mid_turn(&gateway, "slow");
    send(&harness, "slow", "One.", vec![picture(), notes()]).unwrap();
    gateway.called("prompt.submit");
    let waiting = harness.conversation("slow").queue.messages;
    assert_eq!(waiting[0].text, "One.");

    harness
        .core
        .edit_queued("slow".into(), waiting[0].id.clone(), "Two.".into())
        .unwrap();

    let replaced = gateway.called("prompt.replace_queued");
    assert_eq!(replaced["text"], format!("{DOCUMENT_REF}\n\nTwo."));
    assert_eq!(replaced["attachments"][0]["path"], kept_picture("shot.png"));
}

/// The rows of a gateway for messages with files: a picture that the model was given, one that was
/// only named to it, and a document.
fn stored() -> FakeGateway {
    let mut state = state("slow");
    let native = "/cache/documents/native-inputs/0f9e/dashboard_20261230_120000_0a1b2c3d_shot.png";
    let named = "/cache/images/dashboard_20261230_120100_4d5e6f70_wide_map.png";
    state.rows.insert(
        CHAT.to_string(),
        json!([
            row(
                1,
                "user",
                &format!("What do you see in this image?\n\n[Image attached at: {native}]")
            ),
            row(2, "assistant", "A shot."),
            row(3, "user", &format!("And this.\n@image:{named}")),
            row(4, "assistant", "A map."),
            row(
                5,
                "user",
                "@file:`/cache/documents/the notes.md`\n\nRead this."
            ),
            row(6, "assistant", "Read."),
        ]),
    );
    state
        .files
        .insert(native.into(), data_url("image/png", PNG));
    FakeGateway::start(state)
}

#[test]
fn his_files_show_again_when_the_conversation_is_opened() {
    let gateway = stored();
    let harness = opened(&gateway, CHAT);

    let messages = said(&harness, CHAT);
    let shown: Vec<_> = messages
        .iter()
        .map(|(text, files)| (text.as_str(), names(files)))
        .collect();
    assert_eq!(
        shown,
        [
            ("", vec!["shot.png"]),
            ("And this.", vec!["wide_map.png"]),
            ("Read this.", vec!["the notes.md"]),
        ]
    );
    let document = &messages[2].1[0];
    assert_eq!(document.kind, FileKind::File);
    assert_eq!(document.mime_type, "text/markdown");
    assert_eq!(document.size_bytes, None);
}

#[test]
fn a_picture_that_the_gateway_still_serves_is_fetched_again() {
    let gateway = stored();
    let harness = opened(&gateway, CHAT);

    wait_for("the picture", || {
        said(&harness, CHAT)[0].1[0].image.is_some()
    });
    assert_eq!(
        harness.file_picture(&said(&harness, CHAT)[0].1[0]),
        Some(data_url("image/png", PNG))
    );

    // Both pictures are asked about once; the one that is gone keeps its name, and says so.
    wait_for("the one that is gone", || {
        said(&harness, CHAT)[1].1[0].gone.is_some()
    });
    assert_eq!(said(&harness, CHAT)[1].1[0].image, None);
    assert_eq!(gateway.calls(READ_DATA_URL), 1);
    assert_eq!(gateway.calls(READ_DATA_URL), 0);
    harness.core.open_conversation(CHAT.to_string()).unwrap();
    gateway.called("session.transcript");
    wait_for_listing(&gateway);
    // Skipped picture fetches emit no signal; waiting past the listing plus a brief gap covers
    // any spawned HTTP fetch.
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(gateway.calls(READ_DATA_URL), 0);
}

#[test]
fn a_picture_that_he_just_sent_is_not_fetched_back() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, CHAT);
    send(&harness, CHAT, "Look.", vec![picture()]).unwrap();
    let submission = gateway.called("prompt.submit")["submission_id"].clone();

    // The stored words differ a little, so that it shows when the rows are what is shown.
    let path = kept_picture("shot.png");
    let stored = format!("Look, as stored.\n\n[Image attached at: {path}]");
    let mut asked = row(3, "user", &stored);
    asked["display_metadata"] = json!({"submission_id": submission});
    gateway.state.lock().unwrap().rows.insert(
        CHAT.to_string(),
        json!([asked, row(4, "assistant", "A dot.")]),
    );
    let say = |kind: &str, payload: Value| gateway.event(Some(CHAT), kind, payload);
    say("message.start", json!({"turn_id": "t1"}));
    say(
        "message.complete",
        json!({"text": "A dot.", "persisted_turn": {
            "submission_id": submission, "final_assistant_row_id": 4,
        }}),
    );
    say("session.info", json!({"running": false}));

    wait_for("the rows", || {
        let said = said(&harness, CHAT);
        said.iter().any(|(text, _)| text == "Look, as stored.")
    });
    wait_for_listing(&gateway);
    // Skipped picture fetches emit no signal; waiting past the listing plus a brief gap covers
    // any spawned HTTP fetch.
    std::thread::sleep(std::time::Duration::from_millis(50));
    let (_, files) = said(&harness, CHAT).pop().unwrap();
    assert_eq!(names(&files), ["shot.png"]);
    assert_eq!(
        harness.file_picture(&files[0]),
        Some(data_url("image/png", PNG))
    );
    assert_eq!(gateway.calls(READ_DATA_URL), 0);
}

const MB: u64 = 1024 * 1024;

fn sized(name: &str, mime_type: &str, size_bytes: u64) -> ortzi_core::FileSize {
    ortzi_core::FileSize {
        name: name.to_string(),
        mime_type: mime_type.to_string(),
        size_bytes,
    }
}

/// What the composer takes of `added` to `held`, and what it says of the rest.
fn fits(
    held: &[ortzi_core::FileSize],
    added: &[ortzi_core::FileSize],
) -> (Vec<bool>, Option<String>) {
    let fitting = ortzi_core::fit_files(held.to_vec(), added.to_vec());
    (fitting.taken, fitting.refusal)
}

#[test]
fn the_composer_takes_files_up_to_ten_and_says_why_it_takes_no_more() {
    let held = vec![sized("a.txt", "text/plain", 1); 9];
    let added = [
        sized("b.txt", "text/plain", 1),
        sized("c.txt", "text/plain", 1),
    ];
    let words = Some("A message takes at most 10 files".to_string());
    assert_eq!(fits(&held, &added), (vec![true, false], words));
    assert_eq!(fits(&held, &added[..1]), (vec![true], None));
}

#[test]
fn the_composer_takes_no_picture_over_the_limit_of_a_picture() {
    let added = [
        sized("fotos/big.png", "image/png", 25 * MB + 1),
        sized("big.bin", "application/octet-stream", 25 * MB + 1),
        sized("fits.jpg", "image/jpeg", 25 * MB),
    ];
    let words = Some("big.png is larger than 25 MB".to_string());
    assert_eq!(fits(&[], &added), (vec![false, true, true], words));
}

#[test]
fn the_composer_takes_no_file_that_would_pass_the_limit_of_a_message() {
    let held = [sized("a.bin", "application/octet-stream", 64 * MB)];
    let added = [
        sized("b.bin", "application/octet-stream", 64 * MB),
        sized("c.bin", "application/octet-stream", 1),
    ];
    let words = Some("A message takes at most 128 MB".to_string());
    assert_eq!(fits(&held, &added), (vec![true, false], words));
}
