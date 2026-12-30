//! Renaming a session: the gateway's own call, what a refusal says, and a name given elsewhere.

use crate::support::Harness;
use crate::support::fake_gateway::{FakeGateway, LISTING};
use crate::support::scene::*;
use ortzi_core::*;
use serde_json::{Value, json};

const SESSION: &str = "atlas-1";
const NAMED: &str = "Plan the atlas index";

fn title(harness: &Harness, id: &str) -> String {
    harness.conversation(id).title
}

/// The rename that the gateway was asked for.
fn asked(gateway: &FakeGateway) -> Value {
    loop {
        let params = gateway.called("session.mutate");
        if params["operation"] == "rename" {
            return params;
        }
    }
}

fn refusal(harness: &Harness, id: &str, title: &str) -> String {
    match harness.core.rename_session(id.into(), title.into()) {
        Err(OrtziError::Refused { reason }) => reason,
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_renamed_session_has_the_new_name_here_and_on_home() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, SESSION);

    harness
        .core
        .rename_session(SESSION.into(), "  Index plan  ".into())
        .unwrap();

    let params = asked(&gateway);
    assert_eq!(params["session_id"], SESSION);
    assert_eq!(params["payload"], json!({"title": "Index plan"}));
    assert_eq!(title(&harness, SESSION), "Index plan");
    let listed = harness.session("alpha", SESSION).expect("the session");
    assert_eq!(listed.title, "Index plan");
}

#[test]
fn a_refused_rename_says_why_and_keeps_the_name() {
    let mut state = state("slow");
    // What both gateway versions say of a taken name is no more than this.
    state
        .refusals
        .insert("session.mutate".into(), "internal error".into());
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, SESSION);
    harness.core.open_conversation(CHAT.into()).unwrap();

    assert_eq!(
        refusal(&harness, SESSION, "Draw the atlas"),
        "The gateway did not take that name. Another session may have it"
    );
    assert_eq!(
        refusal(&harness, SESSION, &"x".repeat(101)),
        "A name has 100 characters at most"
    );
    assert_eq!(refusal(&harness, SESSION, "  "), "A session needs a name");
    assert_eq!(
        refusal(&harness, CHAT, "Another"),
        "A bot chat has no name of its own"
    );
    assert_eq!(title(&harness, SESSION), NAMED);
}

#[test]
fn a_name_given_elsewhere_reaches_the_open_conversation() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, SESSION);
    gateway.called("session.resume");
    gateway.called("session.transcript");

    let renamed = json!({"operation": "rename", "title": "From the phone"});
    gateway.event(Some(SESSION), "session.updated", renamed);
    wait_for("the name of the event", || {
        title(&harness, SESSION) == "From the phone"
    });

    gateway.state.lock().unwrap().sessions[1]["title"] = json!("From the desk");
    gateway.event(None, "sessions.changed", json!({}));
    wait_for("the name of the listing", || {
        title(&harness, SESSION) == "From the desk"
    });
}

/// How many times the listing was asked for.
fn readings(gateway: &FakeGateway) -> usize {
    let state = gateway.state.lock().unwrap();
    let asked = state.seen.iter();
    asked
        .filter(|r| r.starts_with("get /api/profiles/sessions"))
        .count()
}

#[test]
fn a_listing_read_before_the_rename_does_not_bring_the_old_name_back() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, SESSION);
    let before = readings(&gateway);
    {
        let mut state = gateway.state.lock().unwrap();
        state.holding = vec![LISTING.to_string()];
        // Shows when that listing has been applied.
        state.sessions[2]["title"] = json!("Read late");
    }
    gateway.event(None, "sessions.changed", json!({}));
    wait_for("the listing to be asked for", || {
        readings(&gateway) > before
    });

    harness
        .core
        .rename_session(SESSION.into(), "Index plan".into())
        .unwrap();
    gateway.release();

    wait_for("the late listing", || {
        harness
            .session("alpha", "atlas-2")
            .is_some_and(|s| s.title == "Read late")
    });
    assert_eq!(title(&harness, SESSION), "Index plan");
}
