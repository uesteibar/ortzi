//! A change of model that the gateway guards: he is asked in its words, and nothing is changed
//! until he says so.

use crate::support::Harness;
use crate::support::fake_gateway::{FakeGateway, Guard};
use crate::support::scene::*;
use ortzi_core::{Confirm, Effort};
use serde_json::{Value, json};

const SESSION: &str = "slow";
const DEAR: &str = "custom/other-model";
const SAID: &str = "!!! EXPENSIVE MODEL WARNING !!!\n\nother-model is dear.\nConfirm only if you \
                    intend to use it.";
const SHOWN: &str =
    "EXPENSIVE MODEL WARNING\nother-model is dear.\nConfirm only if you intend to use it.";

fn guard(gateway: &FakeGateway, token: &str) {
    let guard = Guard {
        token: token.into(),
        message: SAID.into(),
    };
    let mut state = gateway.state.lock().unwrap();
    state.guards.insert("other-model".into(), guard);
}

fn guarded() -> (FakeGateway, Harness) {
    let gateway = FakeGateway::start(state(SESSION));
    guard(&gateway, "yes-1");
    let harness = opened(&gateway, SESSION);
    wait_for("the models", || {
        let list = harness.core.models(String::new(), None, None, false, None);
        !list.groups.is_empty()
    });
    (gateway, harness)
}

fn question(harness: &Harness) -> Option<Confirm> {
    harness.conversation(SESSION).composer.confirm
}

fn model(harness: &Harness) -> String {
    harness.conversation(SESSION).composer.model_id
}

fn pick(harness: &Harness, model_id: &str) {
    harness
        .core
        .set_model(SESSION.into(), model_id.into())
        .unwrap();
}

fn wait_for_question(harness: &Harness) -> Confirm {
    wait_for("the question", || question(harness).is_some());
    question(harness).unwrap()
}

/// Waits for all earlier `in_order` changes on `SESSION` to finish their `Note::Changed` by
/// queueing an effort change behind them and waiting for its preference push.
fn wait_for_change_applied(harness: &Harness) {
    harness
        .core
        .set_effort(SESSION.into(), Effort::Low)
        .unwrap();
    wait_for("the change applied", || harness.stored_prefs().is_some());
}

/// Sends a marker event on the same socket and waits for it to be applied, proving earlier
/// events on `SESSION` have been processed.
fn wait_for_events(gateway: &FakeGateway, harness: &Harness) {
    gateway.event(Some(SESSION), "tool.start", json!({"name": "terminal"}));
    wait_for("the event mark", || status(harness, SESSION).is_some());
}

/// The gateway's own question about a pick that waited for a turn to end.
fn ask_later(gateway: &FakeGateway, token: &str) {
    let payload = json!({
        "status": "confirmation_required", "operation": "model", "confirm_required": true,
        "confirm": token, "target_model": "other-model", "target_provider": "custom",
        "confirm_message": SAID, "payload": {"model": "other-model", "provider": "custom"},
        "committed_model": "fake-model",
    });
    gateway.event(Some(SESSION), "session.updated", payload);
}

#[test]
fn a_guarded_pick_is_not_taken_and_asks_in_the_gateways_words() {
    let (_gateway, harness) = guarded();

    pick(&harness, DEAR);

    // `composer.confirm` is set inside `Note::Changed`, after both `session.mutate` and its
    // read-back `session.resume` have finished.
    let asked = wait_for_question(&harness);
    assert_eq!(asked.text, SHOWN);
    assert_eq!(asked.model_id, DEAR);
    assert_eq!(model(&harness), "custom/fake-model");
    assert_eq!(harness.conversation(SESSION).composer.refused, None);
}

#[test]
fn to_confirm_sends_the_change_again_with_the_token() {
    let (gateway, harness) = guarded();
    pick(&harness, DEAR);
    wait_for_question(&harness);
    gateway.calls("session.mutate");

    harness.core.confirm_model(SESSION.into()).unwrap();

    let sent = gateway.called("session.mutate");
    assert_eq!(sent["payload"]["confirm"], "yes-1");
    assert_eq!(sent["payload"]["model"], "other-model");
    wait_for_change_applied(&harness);
    assert_eq!(model(&harness), DEAR);
    assert_eq!(question(&harness), None);
}

#[test]
fn an_old_token_asks_again_and_is_never_confirmed_for_him() {
    let (gateway, harness) = guarded();
    pick(&harness, DEAR);
    wait_for_question(&harness);
    guard(&gateway, "yes-2");
    gateway.calls("session.mutate");

    harness.core.confirm_model(SESSION.into()).unwrap();

    let first = gateway.called("session.mutate");
    assert_eq!(first["payload"]["confirm"], "yes-1");
    wait_for_question(&harness);
    wait_for_listing(&gateway);
    assert_eq!(gateway.calls("session.mutate"), 0);
    assert_eq!(model(&harness), "custom/fake-model");
    harness.core.confirm_model(SESSION.into()).unwrap();
    wait_for("the model", || model(&harness) == DEAR);
}

#[test]
fn a_message_drops_the_question_and_a_later_asking_does_not_bring_it_back() {
    let (gateway, harness) = guarded();
    pick(&harness, DEAR);
    wait_for_question(&harness);

    harness
        .core
        .send(SESSION.into(), "Go.".into(), None)
        .unwrap();

    assert_eq!(question(&harness), None);
    gateway.called("prompt.submit");
    ask_later(&gateway, "yes-2");
    wait_for_events(&gateway, &harness);
    assert_eq!(question(&harness), None);
    assert_eq!(model(&harness), "custom/fake-model");
    // His next pick of it asks anew.
    pick(&harness, DEAR);
    wait_for_question(&harness);
}

#[test]
fn a_choice_of_his_drops_the_question() {
    let (gateway, harness) = guarded();
    pick(&harness, DEAR);
    wait_for_question(&harness);
    harness
        .core
        .set_effort(SESSION.into(), Effort::Low)
        .unwrap();
    assert_eq!(question(&harness), None);

    pick(&harness, DEAR);
    wait_for_question(&harness);
    pick(&harness, "custom/fake-model");

    assert_eq!(question(&harness), None);
    ask_later(&gateway, "yes-2");
    wait_for_events(&gateway, &harness);
    assert_eq!(question(&harness), None);
    harness.core.confirm_model(SESSION.into()).unwrap();
    assert_eq!(model(&harness), "custom/fake-model");
}

#[test]
fn an_answer_about_a_pick_that_he_has_replaced_asks_nothing() {
    let (gateway, harness) = guarded();
    gateway.state.lock().unwrap().holding = vec!["session.mutate".into()];
    pick(&harness, DEAR);
    gateway.called("session.mutate");
    pick(&harness, "custom/fake-model");

    gateway.release();

    gateway.called("session.mutate");
    wait_for_change_applied(&harness);
    assert_eq!(question(&harness), None);
    assert_eq!(model(&harness), "custom/fake-model");
}

/// The gateway asks each viewer that joins, and reading what runs joins one again.
#[test]
fn an_ask_that_was_on_its_way_when_he_said_yes_does_not_come_back() {
    let (gateway, harness) = guarded();
    ask_later(&gateway, "yes-1");
    wait_for_question(&harness);
    gateway.state.lock().unwrap().holding = vec!["session.mutate".into()];
    harness.core.confirm_model(SESSION.into()).unwrap();
    gateway.called("session.mutate");

    ask_later(&gateway, "yes-1");
    wait_for_events(&gateway, &harness);
    assert_eq!(question(&harness), None);
    gateway.release();

    wait_for_change_applied(&harness);
    assert_eq!(question(&harness), None);
    assert_eq!(model(&harness), DEAR);
}

#[test]
fn the_asking_about_a_pick_of_a_turn_takes_it_back_and_is_not_sent_again() {
    let (gateway, harness) = guarded();
    let info = |payload| gateway.event(Some(SESSION), "session.info", payload);
    info(json!({"running": true}));
    wait_for("the turn", || {
        harness.conversation(SESSION).composer.turn_running
    });
    gateway.state.lock().unwrap().deferring = true;
    pick(&harness, DEAR);
    gateway.called("session.mutate");
    // Queue behind `pick` in `in_order` and flush the engine loop so `Note::Changed` has run.
    harness.core.queue(SESSION.into(), "Hold.".into()).unwrap();
    gateway.called("prompt.submit");
    wait_for_listing(&gateway);

    ask_later(&gateway, "yes-1");

    wait_for_question(&harness);
    assert_eq!(model(&harness), "custom/fake-model");
    gateway.state.lock().unwrap().deferring = false;
    gateway.calls("session.mutate");
    info(json!({"running": false}));
    wait_for("the turn ended", || {
        !harness.conversation(SESSION).composer.turn_running
    });
    assert!(question(&harness).is_some());
    harness
        .core
        .send(SESSION.into(), "Go.".into(), None)
        .unwrap();
    let before = gateway.called_until("prompt.submit");
    assert!(!before.iter().any(|(method, _)| method == "session.mutate"));
}

#[test]
fn the_guard_that_comes_after_a_turn_asks_too() {
    let (gateway, harness) = guarded();

    // No answer of a change carries it: the pick waited for the turn to end.
    ask_later(&gateway, "yes-1");

    assert_eq!(wait_for_question(&harness).text, SHOWN);
    harness.core.confirm_model(SESSION.into()).unwrap();
    let sent: Value = gateway.called("session.mutate");
    assert_eq!(sent["payload"]["confirm"], "yes-1");
    wait_for("the model", || model(&harness) == DEAR);
}

#[test]
fn a_guard_heard_before_the_models_are_listed_resolves_its_model_id() {
    let gateway = FakeGateway::start(state(SESSION));
    guard(&gateway, "yes-1");
    gateway
        .state
        .lock()
        .unwrap()
        .holding
        .push("model.options".into());
    let harness = opened(&gateway, SESSION);

    ask_later(&gateway, "yes-1");
    wait_for_question(&harness);

    gateway.release();
    wait_for("the models", || {
        let list = harness.core.models(String::new(), None, None, false, None);
        !list.groups.is_empty()
    });

    assert_eq!(wait_for_question(&harness).model_id, DEAR);
}
