//! Signing in to a gateway with a username and a password.

use std::sync::Arc;
use std::thread::sleep;
use std::time::Duration;

use crate::support::fake_gateway::{FakeGateway, PASSWORD, State, USERNAME};
use crate::support::scene::*;
use crate::support::{Harness, Recorder};
use ortzi_core::*;
use serde_json::json;

const REFUSED: &str = "The gateway refused the username or the password";
/// Several `FAST` retry intervals: no signal arrives when the dialer stops retrying on refusal.
const RETRIES: Duration = Duration::from_millis(150);

fn gated(extra_session: &str) -> FakeGateway {
    FakeGateway::start(State {
        password: Some(PASSWORD.to_string()),
        ..state(extra_session)
    })
}

fn connecting(gateway: &FakeGateway, password: &str) -> Harness {
    let recorder = Arc::new(Recorder::default());
    let core = OrtziCore::gateway_with_password_and_timing(
        recorder.clone(),
        gateway.url.clone(),
        USERNAME.to_string(),
        password.to_string(),
        None,
        FAST,
    )
    .expect("a core");
    Harness {
        core,
        clock: Arc::new(ManualClock::new(0)),
        recorder,
    }
}

fn sign_ins(gateway: &FakeGateway) -> u32 {
    gateway.state.lock().unwrap().sign_ins
}

/// Ends the bearer and has the core ask for the roster.
fn end_the_bearer(gateway: &FakeGateway) {
    gateway.state.lock().unwrap().bearer = None;
    gateway.event(None, "sessions.changed", json!({}));
}

#[test]
fn a_username_and_a_password_sign_in() {
    let gateway = gated("slow");
    let harness = connecting(&gateway, PASSWORD);

    harness.core.wait_online(PATIENCE).expect("online");

    assert!(harness.session("alpha", "atlas-1").is_some());
    assert_eq!(sign_ins(&gateway), 1);
}

#[test]
fn a_wrong_password_is_said_and_not_tried_again() {
    let gateway = gated("slow");
    let harness = connecting(&gateway, "not-the-password");

    let online = harness.core.wait_online(PATIENCE);
    sleep(RETRIES);

    let reason = REFUSED.to_string();
    assert_eq!(online, Err(OrtziError::Refused { reason }));
    assert_eq!(sign_ins(&gateway), 1);
}

#[test]
fn an_ended_bearer_signs_in_again_and_the_conversation_goes_on() {
    let gateway = gated("slow");
    let harness = connecting(&gateway, PASSWORD);
    harness.core.wait_online(PATIENCE).expect("online");
    harness.core.open_conversation(CHAT.into()).unwrap();
    harness.core.wait_loaded(CHAT, PATIENCE).unwrap();

    let added = session("atlas-4", "alpha", "A later talk", 0.5);
    gateway.state.lock().unwrap().sessions.push(added);
    end_the_bearer(&gateway);
    wait_for("the new session", || {
        harness.session("alpha", "atlas-4").is_some()
    });
    harness
        .core
        .send(CHAT.into(), "Still there?".into(), None)
        .unwrap();

    assert_eq!(gateway.called("prompt.submit")["text"], "Still there?");
    assert_eq!(sign_ins(&gateway), 2);
}

#[test]
fn a_password_that_stopped_working_is_said_and_not_tried_again() {
    let gateway = gated("slow");
    let harness = connecting(&gateway, PASSWORD);
    harness.core.wait_online(PATIENCE).expect("online");

    gateway.state.lock().unwrap().password = Some("another".to_string());
    end_the_bearer(&gateway);
    wait_for("the refusal", || {
        let connection = harness.roster().connection.unwrap();
        connection.state == ConnectionState::Offline
            && connection.message.as_deref() == Some(REFUSED)
    });
    sleep(RETRIES);

    assert_eq!(sign_ins(&gateway), 2);
}
