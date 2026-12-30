//! Pinned sessions, and archived ones that are opened and restored.

use std::thread;

use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use crate::support::{Harness, harness};
use ortzi_core::*;
use serde_json::{Value, json};

/// Of the fixture: two pinned sessions of different bots, one to pin, and one that is archived
/// and was pinned before.
const SHAPING: &str = "s_ortzi_shape";
const TRIP: &str = "s_trip";
const GIFT: &str = "s_gift";
const PUSH: &str = "s_mer90";

const FREE: Pin = Pin {
    pinned: false,
    allowed: true,
};
const PINNED: Pin = Pin {
    pinned: true,
    allowed: true,
};

fn pinned(harness: &Harness) -> Vec<String> {
    let rows = harness.roster().pinned.into_iter();
    rows.map(|row| row.session.conversation_id).collect()
}

fn refusal(harness: &Harness, id: &str, pin: bool) -> String {
    match harness.core.set_session_pinned(id.into(), pin) {
        Err(OrtziError::Refused { reason }) => reason,
        other => panic!("not refused: {other:?}"),
    }
}

fn set_pinned(harness: &Harness, id: &str, pin: bool) {
    harness.core.set_session_pinned(id.into(), pin).unwrap();
}

#[test]
fn the_pinned_sessions_of_all_bots_are_one_list_with_the_latest_first() {
    let harness = harness();

    let roster = harness.roster();

    assert_eq!(pinned(&harness), [SHAPING, TRIP]);
    let first = &roster.pinned[0];
    assert_eq!(first.bot_id, "orbit");
    assert_eq!(first.face, harness.bot("orbit").face);
    assert_eq!(first.session.title, "Shaping");
    // It stays in its project too.
    let listed = harness.session("orbit", SHAPING).expect("in its project");
    assert_eq!(listed, first.session);
    assert_eq!(listed.pin, PINNED);
}

#[test]
fn a_session_is_pinned_and_unpinned_at_once() {
    let harness = harness();
    assert_eq!(harness.open(GIFT).pin, FREE);

    set_pinned(&harness, GIFT, true);

    assert_eq!(pinned(&harness), [GIFT, SHAPING, TRIP]);
    assert_eq!(
        harness.session("juno", GIFT).expect("the session").pin,
        PINNED
    );
    assert_eq!(harness.conversation(GIFT).pin, PINNED);
    let patches = harness.patches(GIFT);
    let told = patches.last().map(|patch| &patch.change);
    assert_eq!(told, Some(&Change::PinChanged { pin: PINNED }));

    for id in [GIFT, SHAPING, TRIP] {
        set_pinned(&harness, id, false);
    }

    assert_eq!(pinned(&harness), Vec::<String>::new());
    assert_eq!(harness.conversation(GIFT).pin, FREE);
}

#[test]
fn a_bot_chat_and_an_archived_session_cannot_be_pinned_or_unpinned() {
    let harness = harness();

    assert_eq!(
        refusal(&harness, "c_orbit", true),
        "A bot chat cannot be pinned"
    );
    let chat = harness.open("c_orbit").pin;
    assert!(!chat.pinned && !chat.allowed);

    assert_eq!(refusal(&harness, PUSH, false), "Restore it first");
    let archived = harness.open(PUSH).pin;
    assert!(archived.pinned && !archived.allowed);
}

#[test]
fn an_archived_session_opens_and_is_whole_again_once_restored() {
    let harness = harness();

    let found = harness.core.search("push notifications".into());
    let row = found.more.iter().find(|row| row.conversation_id.is_some());
    assert_eq!(
        row.expect("an archived row").conversation_id.as_deref(),
        Some(PUSH)
    );
    let open = harness.open(PUSH);
    assert!(open.archive.archived);
    assert!(!open.items.is_empty(), "it has its transcript");
    assert_eq!(harness.session("orbit", PUSH), None);
    assert!(!pinned(&harness).contains(&PUSH.to_string()));
    assert_eq!(
        harness.core.send(PUSH.into(), "Go on.".into(), None),
        Err(OrtziError::Refused {
            reason: "Restore it first".into()
        })
    );

    harness.core.restore(PUSH.into()).unwrap();

    assert!(!harness.conversation(PUSH).archive.archived);
    assert!(harness.session("orbit", PUSH).is_some(), "in its project");
    assert!(pinned(&harness).contains(&PUSH.to_string()), "pinned again");
    harness
        .core
        .send(PUSH.into(), "Go on.".into(), None)
        .unwrap();
}

#[test]
fn archiving_takes_a_session_out_of_the_pinned_list() {
    let harness = harness();

    harness.core.archive(TRIP.into()).unwrap();
    assert_eq!(pinned(&harness), [SHAPING]);

    harness.core.restore(TRIP.into()).unwrap();
    assert_eq!(pinned(&harness), [SHAPING, TRIP]);
}

// ---- against a gateway

/// The scene, with one session that is pinned already.
fn with_pin(id: &str) -> crate::support::fake_gateway::State {
    let mut state = state("slow");
    mark(&mut state.sessions, id, "pinned", json!(true));
    state
}

fn mark(sessions: &mut [Value], id: &str, key: &str, value: Value) {
    let session = sessions.iter_mut().find(|s| s["id"] == id);
    session.expect("a session")[key] = value;
}

/// The next pin that the gateway was asked for.
fn asked(gateway: &FakeGateway) -> Value {
    loop {
        let params = gateway.called("session.mutate");
        if params["operation"] == "sidebar" && params["payload"].get("pinned").is_some() {
            return params;
        }
    }
}

#[test]
fn a_pin_goes_to_the_gateway_and_its_pins_show() {
    let gateway = FakeGateway::start(with_pin("atlas-2"));
    let harness = online(&gateway);
    assert_eq!(pinned(&harness), ["atlas-2"]);

    set_pinned(&harness, "atlas-1", true);

    let params = asked(&gateway);
    assert_eq!(params["session_id"], "atlas-1");
    assert_eq!(params["profile"], "alpha");
    assert_eq!(params["payload"], json!({"pinned": true}));
    // The list of the gateway says the same.
    wait_for_listing(&gateway);
    assert_eq!(pinned(&harness), ["atlas-1", "atlas-2"]);

    set_pinned(&harness, "atlas-2", false);

    assert_eq!(asked(&gateway)["payload"], json!({"pinned": false}));
    wait_for_listing(&gateway);
    assert_eq!(pinned(&harness), ["atlas-1"]);
}

#[test]
fn a_refused_pin_is_taken_back_with_the_reason() {
    let mut state = state("slow");
    state
        .refusals
        .insert("session.mutate/sidebar".into(), "no room".into());
    state.holding.push("session.mutate".into());
    let gateway = FakeGateway::start(state);
    let harness = online(&gateway);
    let core = harness.core.clone();

    let call = thread::spawn(move || core.set_session_pinned("atlas-1".into(), true));
    asked(&gateway);
    // It shows before the gateway has answered.
    wait_for("the pin", || pinned(&harness) == ["atlas-1"]);
    gateway.release();

    assert_eq!(
        call.join().unwrap(),
        Err(OrtziError::Refused {
            reason: "The gateway did not pin it: no room".into()
        })
    );
    assert_eq!(pinned(&harness), Vec::<String>::new());
    assert_eq!(
        harness
            .session("alpha", "atlas-1")
            .expect("the session")
            .pin,
        FREE
    );
}

#[test]
fn a_listing_from_before_the_answer_does_not_undo_a_pin() {
    let mut state = state("slow");
    state.holding.push("session.mutate".into());
    let gateway = FakeGateway::start(state);
    let harness = online(&gateway);
    let core = harness.core.clone();
    let call = thread::spawn(move || core.set_session_pinned("atlas-1".into(), true));
    asked(&gateway);
    // The gateway has not stored it yet.
    let stored = |pin: bool| {
        let sessions = &mut gateway.state.lock().unwrap().sessions;
        mark(sessions, "atlas-1", "pinned", json!(pin));
    };
    stored(false);

    wait_for_listing(&gateway);
    assert_eq!(pinned(&harness), ["atlas-1"]);

    stored(true);
    gateway.release();
    call.join().unwrap().unwrap();
    wait_for_listing(&gateway);
    assert_eq!(pinned(&harness), ["atlas-1"]);
}

#[test]
fn a_pin_made_on_another_device_shows_after_a_refresh() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, "atlas-1");

    mark(
        &mut gateway.state.lock().unwrap().sessions,
        "atlas-1",
        "pinned",
        json!(true),
    );
    wait_for_listing(&gateway);

    assert_eq!(pinned(&harness), ["atlas-1"]);
    assert_eq!(harness.conversation("atlas-1").pin, PINNED);
}

#[test]
fn a_gateway_that_names_no_pins_offers_none() {
    let mut state = state("slow");
    for session in &mut state.sessions {
        session.as_object_mut().unwrap().remove("pinned");
    }
    let gateway = FakeGateway::start(state);
    let harness = online(&gateway);

    let pin = harness
        .session("alpha", "atlas-1")
        .expect("the session")
        .pin;

    assert!(!pin.pinned && !pin.allowed);
    assert_eq!(
        refusal(&harness, "atlas-1", true),
        "This gateway cannot pin a session"
    );
}

#[test]
fn an_archived_session_is_read_and_stays_archived_until_restored() {
    let mut state = with_pin("atlas-1");
    mark(&mut state.sessions, "atlas-1", "archived", json!(true));
    let rows = json!([row(1, "user", "Index it."), row(2, "assistant", "Indexed.")]);
    state.rows.insert("atlas-1".into(), rows);
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, "atlas-1");

    wait_for_lines(&harness, "atlas-1", &["user: Index it.", "reply: Indexed."]);
    harness.core.close_conversation("atlas-1".into()).unwrap();
    harness.core.open_conversation("atlas-1".into()).unwrap();
    wait_for_listing(&gateway);
    assert!(harness.conversation("atlas-1").archive.archived);
    assert_eq!(pinned(&harness), Vec::<String>::new());

    harness.core.restore("atlas-1".into()).unwrap();

    // The only change of the archive that was ever asked for.
    let params = loop {
        let params = gateway.called("session.mutate");
        if params["operation"] == "archive" {
            break params;
        }
    };
    assert_eq!(params["payload"], json!({"archived": false}));
    assert_eq!(pinned(&harness), ["atlas-1"]);
    let projects = harness.bot("alpha").projects;
    let atlas = projects.iter().find(|p| p.name == "Atlas").expect("Atlas");
    assert!(
        atlas
            .sessions
            .iter()
            .any(|s| s.conversation_id == "atlas-1")
    );
}
