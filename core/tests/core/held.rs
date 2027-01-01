//! A picture reaches a shell once: what is pushed names it, by an id that says its content, and
//! the shell asks for it. It is held while a bot or a conversation shows it.

use std::sync::Arc;
use std::time::Duration;

use crate::support::fake_gateway::{FakeGateway, READ_DATA_URL, State};
use crate::support::scene::*;
use crate::support::{Harness, harness};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ortzi_core::{Attachment, Change, FileRef, GatewayTiming, ItemBody, OrtziError, SystemClock};
use serde_json::json;

const PHOTO_PATH: &str = "/cache/images/dashboard_20261230_120000_0a1b2c3d_photo.png";
const PHOTO_BYTES: usize = 300 * 1024;
/// More than any push of these scenes needs, and far less than a picture.
const MOST_PUSH: usize = 16 * 1024;

/// A PNG of `edge` pixels, as far as the core reads one, filled so that its bytes show.
fn png(edge: u32, bytes: usize) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend(edge.to_be_bytes());
    png.extend(edge.to_be_bytes());
    let head = png.len();
    png.extend((head..bytes).map(|n| (n % 251) as u8));
    png
}

fn url(content: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(content))
}

fn photo() -> Vec<u8> {
    png(3000, PHOTO_BYTES)
}

/// The rows of a chat with one message that has the photo.
fn with_photo(state: &mut State, chat: &str) {
    let words = format!("Look.\n\n[Image attached at: {PHOTO_PATH}]");
    let rows = json!([row(1, "user", &words), row(2, "assistant", "Seen.")]);
    state.rows.insert(chat.to_string(), rows);
    state.files.insert(PHOTO_PATH.into(), url(&photo()));
}

/// These bots of the gateway have this picture.
fn pictured(state: &mut State, names: &[&str], content: &[u8]) {
    for bot in &mut state.profiles {
        if names.iter().any(|name| bot["name"] == *name) {
            bot["has_avatar"] = json!(true);
            state
                .pictures
                .insert(bot["name"].as_str().unwrap().into(), url(content));
        }
    }
}

/// The picture of the first file that he sent in a conversation.
fn sent(harness: &Harness, id: &str) -> Option<FileRef> {
    let items = harness.conversation(id).items.into_iter();
    items
        .filter_map(|item| match item.body {
            ItemBody::User { files, .. } => files.into_iter().find(|file| file.image.is_some()),
            _ => None,
        })
        .next()
}

fn sent_id(harness: &Harness, id: &str) -> Option<String> {
    Some(sent(harness, id)?.image?.id)
}

fn gone(harness: &Harness, id: &str) -> bool {
    matches!(
        harness.core.picture(id.into()),
        Err(OrtziError::NotFound { .. })
    )
}

#[test]
fn no_push_carries_the_content_of_a_picture() {
    let (avatar, photo) = (png(256, 200 * 1024), photo());
    let mut state = state("slow");
    pictured(&mut state, &["alpha", "beta"], &avatar);
    with_photo(&mut state, CHAT);
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, CHAT);

    wait_for("the pictures", || {
        harness.bot("beta").face.image.is_some() && sent(&harness, CHAT).is_some()
    });
    let sent_live = Attachment {
        name: "shot.png".into(),
        mime_type: "image/png".into(),
        data_base64: STANDARD.encode(png(640, 400 * 1024)),
    };
    harness
        .core
        .send_with_files(CHAT.into(), "And this.".into(), None, vec![sent_live])
        .unwrap();
    gateway.called("prompt.submit");
    wait_for("the message is pushed", || {
        let patches = harness.patches(CHAT).into_iter();
        let mut pushed = patches.map(|patch| serde_json::to_string(&patch).unwrap());
        pushed.any(|patch| patch.contains("And this."))
    });
    wait_for_listing(&gateway);

    let pushes = harness.pushes();
    assert!(!pushes.is_empty());
    for push in pushes {
        let pushed = serde_json::to_string(&push).unwrap();
        assert!(pushed.len() < MOST_PUSH, "{} bytes", pushed.len());
        assert!(!pushed.contains("base64"));
        for content in [&avatar, &photo] {
            assert!(!pushed.contains(&STANDARD.encode(&content[64..96])[..32]));
        }
    }
    // The item that gains its picture is replaced, and that is a few hundred bytes.
    let patches = harness.patches(CHAT);
    let gained = patches.iter().find(|patch| {
        let Change::ItemReplaced { item } = &patch.change else {
            return false;
        };
        matches!(&item.body, ItemBody::User { files, .. } if files.iter().any(|f| f.image.is_some()))
    });
    let gained = serde_json::to_string(gained.expect("the item with its picture")).unwrap();
    assert!(gained.len() < 600, "{gained}");
}

#[test]
fn a_picture_has_one_id_from_history_after_a_reconnect_and_from_another_core() {
    let mut state = state("slow");
    pictured(&mut state, &["alpha"], &png(256, 2000));
    with_photo(&mut state, CHAT);
    let gateway = FakeGateway::start(state);
    let first = opened(&gateway, CHAT);
    wait_for("the pictures", || {
        first.bot("alpha").face.image.is_some() && sent(&first, CHAT).is_some()
    });
    let (face, file) = (first.bot("alpha").face.image, sent(&first, CHAT).unwrap());
    let image = file.image.clone().unwrap();
    assert_eq!((image.width, image.height), (3000, 3000));
    assert_eq!(file.size_bytes, Some(PHOTO_BYTES as u64));
    assert_eq!(first.core.picture(image.id.clone()).unwrap().bytes, photo());

    gateway.arrived();
    gateway.drop_clients();
    gateway.called("session.transcript");
    wait_for_listing(&gateway);
    assert_eq!(first.bot("alpha").face.image, face);
    assert_eq!(sent_id(&first, CHAT), Some(image.id.clone()));
    assert_eq!(first.core.picture(image.id.clone()).unwrap().bytes, photo());

    let second = opened(&gateway, CHAT);
    wait_for("the pictures", || {
        second.bot("alpha").face.image.is_some() && sent(&second, CHAT).is_some()
    });
    assert_eq!(second.bot("alpha").face.image, face);
    assert_eq!(sent_id(&second, CHAT), Some(image.id));
}

#[test]
fn a_picture_that_two_bots_have_stays_until_neither_has_it() {
    let (shared, other) = (png(256, 2000), png(128, 2000));
    let mut state = state("slow");
    pictured(&mut state, &["alpha", "beta"], &shared);
    let gateway = FakeGateway::start(state);
    let harness = online(&gateway);
    wait_for("the faces", || {
        harness.bot("alpha").face.image.is_some() && harness.bot("beta").face.image.is_some()
    });
    let id = harness.bot("alpha").face.image.unwrap();
    assert_eq!(harness.bot("beta").face.image.as_ref(), Some(&id));

    gateway
        .state
        .lock()
        .unwrap()
        .profiles
        .retain(|bot| bot["name"] != "beta");
    gateway.event(None, "sessions.changed", json!({}));
    wait_for("the bot is gone", || harness.roster().bots.len() == 2);
    assert_eq!(harness.core.picture(id.clone()).unwrap().bytes, shared);

    // Another picture takes its place: the look has one of its own now.
    gateway.state.lock().unwrap().profiles[0]["ui_meta"] =
        json!({"hermes-bots": {"image": url(&other)}});
    gateway.event(None, "sessions.changed", json!({}));
    wait_for("the new face", || {
        harness.bot("alpha").face.image.as_ref() != Some(&id)
    });
    assert_eq!(harness.face_picture("alpha"), Some(url(&other)));
    assert!(gone(&harness, &id));
}

#[test]
fn a_picture_that_two_chats_show_stays_until_both_are_gone() {
    let mut state = state("slow");
    with_photo(&mut state, "atlas-1");
    with_photo(&mut state, "atlas-2");
    let gateway = FakeGateway::start(state);
    let harness = online(&gateway);
    for chat in ["atlas-1", "atlas-2"] {
        open(&harness, chat);
        wait_for("the photo", || sent(&harness, chat).is_some());
    }
    let id = sent_id(&harness, "atlas-1").unwrap();
    assert_eq!(sent_id(&harness, "atlas-2").as_ref(), Some(&id));

    let unlist = |chat: &str| {
        harness.core.close_conversation(chat.into()).unwrap();
        let mut state = gateway.state.lock().unwrap();
        state.sessions.retain(|session| session["id"] != chat);
        let projects = state.projects.as_mut().unwrap();
        for project in projects {
            let sessions = project["sessionIds"].as_array_mut().unwrap();
            sessions.retain(|session| session != chat);
        }
    };
    unlist("atlas-1");
    wait_for_listing(&gateway);
    assert!(harness.core.conversation("atlas-1".into()).is_err());
    assert_eq!(harness.core.picture(id.clone()).unwrap().bytes, photo());

    unlist("atlas-2");
    wait_for_listing(&gateway);
    assert!(gone(&harness, &id));
}

#[test]
fn a_chat_that_was_let_go_drops_its_pictures_and_reads_them_again_when_it_is_opened() {
    let mut state = state("slow");
    with_photo(&mut state, CHAT);
    let gateway = FakeGateway::start(state);
    let soon = GatewayTiming {
        let_go: Duration::from_millis(100),
        ..FAST
    };
    let harness = connect_with(&gateway, Arc::new(SystemClock), soon);
    harness.core.wait_online(PATIENCE).expect("online");
    open(&harness, CHAT);
    wait_for("the photo", || sent(&harness, CHAT).is_some());
    let id = sent_id(&harness, CHAT).unwrap();
    gateway.arrived();

    harness.core.close_conversation(CHAT.into()).unwrap();
    wait_for("the photo to go with the rows", || gone(&harness, &id));
    open(&harness, CHAT);

    wait_for("the photo again", || {
        sent_id(&harness, CHAT).as_deref() == Some(&id) && !gone(&harness, &id)
    });
    assert_eq!(harness.core.picture(id).unwrap().bytes, photo());
    assert_eq!(gateway.calls(READ_DATA_URL), 1);
}

#[test]
fn an_id_that_the_core_does_not_hold_is_not_found() {
    let harness = harness();

    assert!(gone(&harness, &"0".repeat(64)));
    assert!(gone(&harness, ""));
}
