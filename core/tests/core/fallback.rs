//! A turn that ran on another model than the one the session holds: the selector shows what ran,
//! and one line says so.

use crate::support::Harness;
use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use ortzi_core::Effort;
use serde_json::{Value, json};

const SESSION: &str = "slow";
const HELD: &str = "custom/other-model";
const RAN: &str = "custom/fake-model";
const BY_THE_ROW: &str = "fake-model answered in place of other-model.";

/// The session holds `other-model`, as a resume says, and its row names the model of its last turn.
fn fallen_back() -> (FakeGateway, Harness) {
    let gateway = FakeGateway::start(state(SESSION));
    {
        let mut state = gateway.state.lock().unwrap();
        let held = json!({"model": "other-model", "provider": "custom", "reasoning_effort": ""});
        state.picked.insert(SESSION.into(), held);
    }
    row_names(&gateway, "fake-model");
    let harness = opened(&gateway, SESSION);
    wait_for("the models", || {
        let list = harness.core.models(String::new(), None, None, false, None);
        !list.groups.is_empty()
    });
    (gateway, harness)
}

fn row_names(gateway: &FakeGateway, model: &str) {
    let mut state = gateway.state.lock().unwrap();
    let row = state.sessions.iter_mut().find(|s| s["id"] == SESSION);
    row.unwrap()["model"] = json!(model);
}

fn line(harness: &Harness) -> Option<String> {
    harness.conversation(SESSION).composer.fallback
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

fn wait_for_line(harness: &Harness, wanted: &str) {
    wait_for(wanted, || line(harness).as_deref() == Some(wanted));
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

/// A turn that says why it fell back, as the gateway words it.
fn fall_back_live(gateway: &FakeGateway, reason: &str) {
    let text = format!(
        "⚠️ Model fallback: other-model via custom could not respond ({reason}); using fake-model \
         via custom. Primary retry eligible in ~55 s; recovery is not guaranteed."
    );
    let say = |kind, payload: Value| gateway.event(Some(SESSION), kind, payload);
    say("message.start", json!({"turn_id": "t1"}));
    say("status.update", json!({"kind": "fallback", "text": text}));
}

#[test]
fn a_session_whose_last_turn_ran_on_another_model_says_so_when_it_is_opened() {
    let (_gateway, harness) = fallen_back();

    wait_for_line(&harness, BY_THE_ROW);

    assert_eq!(model(&harness), RAN);
}

#[test]
fn the_line_gives_the_reason_that_the_gateway_gave() {
    let gateway = FakeGateway::start(state(SESSION));
    gateway.state.lock().unwrap().picked.insert(
        SESSION.into(),
        json!({"model": "other-model", "provider": "custom"}),
    );
    row_names(&gateway, "other-model");
    let harness = opened(&gateway, SESSION);

    fall_back_live(
        &gateway,
        "authentication failed: the key (old) is not valid",
    );

    wait_for_line(
        &harness,
        "other-model could not respond (authentication failed). fake-model is answering.",
    );
    assert_eq!(model(&harness), RAN);
    let done = json!({"turn_id": "t1", "text": "Done.", "status": "complete"});
    row_names(&gateway, "fake-model");
    gateway.event(Some(SESSION), "message.complete", done);
    gateway.event(None, "sessions.changed", json!({}));
    wait_for_line(
        &harness,
        "other-model could not respond (authentication failed). fake-model answered.",
    );
    assert_eq!(model(&harness), RAN);
}

#[test]
fn the_line_goes_when_a_turn_runs_on_the_model_that_is_held_again() {
    let (gateway, harness) = fallen_back();
    wait_for_line(&harness, BY_THE_ROW);

    row_names(&gateway, "other-model");
    gateway.event(None, "sessions.changed", json!({}));

    wait_for("no line", || line(&harness).is_none());
    assert_eq!(model(&harness), HELD);
}

#[test]
fn a_pick_of_the_model_that_is_held_changes_nothing_and_the_line_stays() {
    let (gateway, harness) = fallen_back();
    wait_for_line(&harness, BY_THE_ROW);
    gateway.calls("session.mutate");

    pick(&harness, HELD);

    // A later `in_order` call reaches the gateway after any `session.mutate` that `pick` queued.
    harness
        .core
        .send(SESSION.into(), "Go.".into(), None)
        .unwrap();
    let before = gateway.called_until("prompt.submit");
    assert!(!before.iter().any(|(method, _)| method == "session.mutate"));
    assert_eq!(line(&harness).as_deref(), Some(BY_THE_ROW));
    assert_eq!(model(&harness), RAN);
}

#[test]
fn a_pick_of_the_held_model_after_models_arrive_late_changes_nothing() {
    let gateway = FakeGateway::start(state(SESSION));
    {
        let mut state = gateway.state.lock().unwrap();
        let held = json!({"model": "other-model", "provider": "custom", "reasoning_effort": ""});
        state.picked.insert(SESSION.into(), held);
        state.holding.push("model.options".into());
    }
    row_names(&gateway, "fake-model");
    let harness = opened(&gateway, SESSION);
    // Fallback is recorded while `world.models` is still empty.
    wait_for_line(&harness, BY_THE_ROW);

    gateway.release();
    wait_for("the models", || {
        let list = harness.core.models(String::new(), None, None, false, None);
        !list.groups.is_empty()
    });
    gateway.calls("session.mutate");

    pick(&harness, HELD);

    harness
        .core
        .send(SESSION.into(), "Go.".into(), None)
        .unwrap();
    let before = gateway.called_until("prompt.submit");
    assert!(!before.iter().any(|(method, _)| method == "session.mutate"));
    assert_eq!(line(&harness).as_deref(), Some(BY_THE_ROW));
    assert_eq!(model(&harness), RAN);
}

#[test]
fn a_pick_of_the_model_that_ran_is_sent_and_the_line_goes() {
    let (gateway, harness) = fallen_back();
    wait_for_line(&harness, BY_THE_ROW);

    pick(&harness, RAN);

    let sent = gateway.called("session.mutate");
    assert_eq!(sent["payload"]["model"], "fake-model");
    wait_for_change_applied(&harness);
    assert_eq!(line(&harness), None);
    assert_eq!(model(&harness), RAN);
}

#[test]
fn a_session_info_that_names_the_model_that_ran_does_not_make_it_the_held_one() {
    let (gateway, harness) = fallen_back();
    wait_for_line(&harness, BY_THE_ROW);

    // Hermes 1.0.5 names the model of the last turn here, 1.1.2 the held one.
    let info = json!({"model": "fake-model", "provider": "custom"});
    gateway.event(Some(SESSION), "session.info", info);
    // A later event on the same socket proves `session.info` was already applied.
    gateway.event(Some(SESSION), "tool.start", json!({"name": "terminal"}));
    wait_for("the mark", || status(&harness, SESSION).is_some());

    assert_eq!(line(&harness).as_deref(), Some(BY_THE_ROW));
    pick(&harness, RAN);
    gateway.called("session.mutate");
}

#[test]
fn a_reason_heard_before_a_lost_connection_does_not_outlast_the_turns_missed() {
    let (gateway, harness) = fallen_back();
    wait_for_line(&harness, BY_THE_ROW);
    fall_back_live(&gateway, "authentication failed");
    wait_for("the reason", || {
        line(&harness).is_some_and(|line| line.contains("could not respond"))
    });

    // While he is away a later turn runs on the held model.
    row_names(&gateway, "other-model");
    gateway.drop_clients();

    wait_for("no line", || line(&harness).is_none());
    assert_eq!(model(&harness), HELD);
}

#[test]
fn a_change_from_another_device_is_not_a_fallback() {
    let (gateway, harness) = fallen_back();
    wait_for_line(&harness, BY_THE_ROW);

    let changed = json!({"operation": "model", "model": "fake-model", "provider": "custom"});
    gateway.event(Some(SESSION), "session.updated", changed);
    gateway.event(None, "sessions.changed", json!({}));

    wait_for("no line", || line(&harness).is_none());
    wait_for_listing(&gateway);
    assert_eq!(line(&harness), None);
    assert_eq!(model(&harness), RAN);
}
