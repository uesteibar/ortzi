//! A call in two parts: the core takes it at once, in the order of the calls, and what can wait
//! for the gateway is left for a thread that may wait.

use std::thread;

use crate::support::fake_gateway::{FakeGateway, NEW_SESSION, State, TRANSCRIBE};
use crate::support::scene::*;
use crate::support::{Harness, transcript};
use ortzi_core::bridge::{Begun, Call};
use serde_json::{Value, json};

const SESSION: &str = "atlas-1";
const HEARD: &str = "Water the plants.";

fn begin(harness: &Harness, method: &str, params: Value) -> Begun {
    let call = Call::parse(&json!({"method": method, "params": params})).unwrap();
    call.begin(&harness.core)
}

#[test]
fn a_note_that_was_begun_stays_before_what_is_typed_after_it() {
    let gateway = FakeGateway::start(State {
        transcript: Some(HEARD.into()),
        holding: vec![TRANSCRIBE.into()],
        ..state("slow")
    });
    let harness = opened(&gateway, CHAT);
    let before = harness.conversation(CHAT).items.len();
    let voice = json!({"audioBase64": "c291bmQ=", "mimeType": "audio/mp4", "seconds": 7});

    let params = json!({"conversationId": CHAT, "text": "", "voice": voice});
    let note = begin(&harness, "send", params);
    harness
        .core
        .send(CHAT.into(), "Typed.".into(), None)
        .unwrap();

    assert!(matches!(note, Begun::Waits(_)));
    let note = thread::spawn(move || note.finish());
    gateway.called(TRANSCRIBE);
    gateway.release();
    assert_eq!(note.join().unwrap(), Ok(Value::Null));
    assert_eq!(
        transcript(&harness.conversation(CHAT))[before..],
        [format!("user: {HEARD}"), "steer: Typed.".into()]
    );
}

#[test]
fn renames_reach_the_gateway_in_the_order_in_which_they_were_begun() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, SESSION);
    let rename = |title: &str| {
        let params = json!({"conversationId": SESSION, "title": title});
        begin(&harness, "renameSession", params)
    };

    let first = rename("One");
    let second = rename("Two");

    // Both are on their way before either is waited for.
    for title in ["One", "Two"] {
        let asked = loop {
            let params = gateway.called("session.mutate");
            if params["operation"] == "rename" {
                break params;
            }
        };
        assert_eq!(asked["payload"]["title"], title);
    }
    assert_eq!(first.finish(), Ok(Value::Null));
    assert_eq!(second.finish(), Ok(Value::Null));
    assert_eq!(harness.conversation(SESSION).title, "Two");
}

#[test]
fn a_new_session_is_begun_without_waiting_for_the_gateway() {
    let gateway = FakeGateway::start(State {
        holding: vec!["session.create".into()],
        ..state("slow")
    });
    let harness = online(&gateway);
    let place = json!({"botId": "alpha", "projectId": null});

    let params = json!({"place": place, "text": "Start."});
    let made = begin(&harness, "createSession", params);

    assert!(matches!(made, Begun::Waits(_)));
    let made = thread::spawn(move || made.finish());
    gateway.called("session.create");
    gateway.release();
    assert_eq!(made.join().unwrap(), Ok(json!(NEW_SESSION)));
}
