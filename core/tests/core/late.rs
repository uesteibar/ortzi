//! An answer that was asked before something newer was heard does not undo it. Each test holds
//! one answer of the fake gateway back, says something newer, and then lets the old answer in.

use crate::support::Harness;
use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use ortzi_core::{Approval, PlaceRef};
use serde_json::{Value, json};

const SESSION: &str = "slow";
/// A title that only a listing asked after the change has.
const RENAMED: &str = "Renamed";

fn say(gateway: &FakeGateway, kind: &str, payload: Value) {
    gateway.event(Some(SESSION), kind, payload);
}

fn delta(gateway: &FakeGateway, offset: usize, text: &str) {
    let delta = json!({"text": text, "turn_id": "t1", "segment": 0, "offset": offset});
    say(gateway, "message.delta", delta);
}

/// What `session.resume` answers, as far as these tests care.
fn resumed(running: bool) -> Value {
    json!({
        "session_id": SESSION, "running": running, "pending": [],
        "info": {"model": "fake-model", "provider": "custom", "reasoning_effort": ""},
    })
}

/// Waits for an answer to be held back. The calls that follow are answered at once.
fn held(gateway: &FakeGateway, answers: usize) {
    wait_for("the answer held back", || {
        gateway.state.lock().unwrap().held.len() == answers
    });
    let mut state = gateway.state.lock().unwrap();
    state.holding.clear();
    state.answers.clear();
}

/// The next listing brings a new title: once it shows, the listing has been taken in.
fn rename(gateway: &FakeGateway) {
    gateway.state.lock().unwrap().sessions[0]["title"] = json!(RENAMED);
}

fn wait_for_the_listing(harness: &Harness) {
    wait_for("the listing", || {
        format!("{:?}", harness.roster()).contains(RENAMED)
    });
}

fn listed_as(gateway: &FakeGateway, status: &str) {
    let row = json!({"id": SESSION, "session_key": SESSION, "status": status});
    let mut state = gateway.state.lock().unwrap();
    state.active.insert("alpha".into(), vec![row]);
}

/// Waits until the models that the gateway offers can be picked from.
fn offered(harness: &Harness) {
    wait_for("the models", || {
        let list = harness.core.models(String::new(), None, None, false, None);
        !list.groups.is_empty()
    });
}

fn pick(harness: &Harness) {
    wait_for("the pick taken", || {
        let picked = harness
            .core
            .set_model(SESSION.into(), "custom/other-model".into());
        picked.is_ok()
    });
}

fn shown_model(harness: &Harness) -> String {
    harness.conversation(SESSION).composer.model_id
}

#[test]
fn an_answer_from_before_a_pick_does_not_undo_it() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = opened(&gateway, SESSION);
    offered(&harness);
    gateway
        .state
        .lock()
        .unwrap()
        .holding
        .push("session.resume".into());
    gateway.drop_clients();
    // The answer of the new connection, held: it names the model from before the pick.
    held(&gateway, 1);

    pick(&harness);
    gateway.called("session.mutate");
    gateway.called("session.resume");
    rename(&gateway);
    gateway.event(None, "sessions.changed", json!({}));
    wait_for_the_listing(&harness);
    assert_eq!(shown_model(&harness), "custom/other-model");
    gateway.calls("session.transcript");
    gateway.release();
    gateway.called("session.transcript");

    assert_eq!(shown_model(&harness), "custom/other-model");
}

#[test]
fn a_replayed_report_from_before_a_pick_does_not_undo_it() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = mid_turn(&gateway, SESSION);
    offered(&harness);
    {
        let mut state = gateway.state.lock().unwrap();
        state
            .answers
            .insert("session.resume".into(), resumed(false));
        let before = json!({"model": "fake-model", "provider": "custom"});
        let report = json!({"type": "session.info", "session_id": SESSION, "seq": 9,
            "payload": before});
        state
            .answers
            .insert("session.events.since".into(), json!({"events": [report]}));
        state.holding.push("session.events.since".into());
    }
    gateway.drop_clients();
    held(&gateway, 1);
    // Heard live while the session is taken up, and before the pick.
    say(
        &gateway,
        "session.info",
        json!({"model": "fake-model", "provider": "custom"}),
    );
    rename(&gateway);
    gateway.event(None, "sessions.changed", json!({}));
    wait_for_the_listing(&harness);

    pick(&harness);
    gateway.called("session.mutate");
    gateway.called("session.resume");
    // Queue behind `pick` in `in_order` and flush the engine loop so `Note::Changed` has run.
    harness.core.queue(SESSION.into(), "Hold.".into()).unwrap();
    gateway.called("prompt.submit");
    wait_for_listing(&gateway);
    // The turn had run when he picked, so the pick is sent again. Its answer is held, so that
    // what shows is what the replay leaves.
    gateway
        .state
        .lock()
        .unwrap()
        .holding
        .push("session.mutate".into());
    gateway.let_go(false);
    gateway.called("session.mutate");

    assert_eq!(shown_model(&harness), "custom/other-model");
}

/// Opens the session and holds back the answer of the resume that takes it up.
fn open_unanswered(gateway: &FakeGateway) -> Harness {
    let harness = online(gateway);
    {
        let mut state = gateway.state.lock().unwrap();
        state.holding.push("session.resume".into());
    }
    harness.core.open_conversation(SESSION.to_string()).unwrap();
    held(gateway, 1);
    gateway.called("session.resume");
    harness
}

/// The frames with which the gateway starts the turn of an input that was queued somewhere else:
/// the start of its message, then the report that names the input.
fn starting(turn: &str, input: &str, text: &str) -> [Value; 2] {
    let admission = format!("adm-{input}");
    let pending = json!([{"admission_id": admission, "input_id": input, "text": text,
        "status": "started", "steering": false}]);
    [
        json!({"type": "message.start", "session_id": SESSION, "admission_id": admission,
            "payload": {"turn_id": turn}}),
        json!({"type": "session.info", "session_id": SESSION,
            "payload": {"running": true, "pending": pending}}),
    ]
}

fn emit(gateway: &FakeGateway, event: &Value) {
    gateway.emit(&json!({"jsonrpc": "2.0", "method": "event", "params": event}));
}

/// A turn starts, and says its first word.
fn begin(gateway: &FakeGateway) {
    for event in starting("t1", "i1", "Go.") {
        emit(gateway, &event);
    }
    delta(gateway, 0, "First.");
}

/// The next turn of the session starts, and says its word.
fn begin_the_next(gateway: &FakeGateway) {
    for event in starting("t2", "i2", "Next.") {
        emit(gateway, &event);
    }
    let now = json!({"text": "Now.", "turn_id": "t2", "segment": 0, "offset": 0});
    say(gateway, "message.delta", now);
}

#[test]
fn what_is_said_before_the_answer_of_a_take_up_shows() {
    let gateway = FakeGateway::start(state(SESSION));
    gateway
        .state
        .lock()
        .unwrap()
        .answers
        .insert("session.resume".into(), resumed(false));
    let harness = open_unanswered(&gateway);

    begin(&gateway);
    gateway.release();

    wait_for_lines(&harness, SESSION, &["user: Go.", "replying: First."]);
    delta(&gateway, 6, " Second.");
    let lines = ["user: Go.", "replying: First. Second."];
    wait_for_lines(&harness, SESSION, &lines);
    assert!(status(&harness, SESSION).is_some());
}

#[test]
fn what_is_said_before_the_answer_and_replayed_shows_once() {
    let gateway = FakeGateway::start(state(SESSION));
    let text = json!({"text": "First.", "turn_id": "t1", "segment": 0, "offset": 0});
    let delta_of = json!({"type": "message.delta", "session_id": SESSION, "payload": text});
    let [start, info] = starting("t1", "i1", "Go.");
    let mut events = [start, info, delta_of];
    for (seq, event) in events.iter_mut().enumerate() {
        event["seq"] = json!(seq + 1);
        event["replay_epoch"] = json!("e1");
    }
    {
        let mut answer = resumed(true);
        answer["replay_epoch"] = json!("e1");
        let mut state = gateway.state.lock().unwrap();
        state.answers.insert("session.resume".into(), answer);
        let replay = json!({"events": events});
        state.answers.insert("session.events.since".into(), replay);
        state.holding.push("session.events.since".into());
    }
    let harness = online(&gateway);
    gateway
        .state
        .lock()
        .unwrap()
        .holding
        .push("session.resume".into());
    harness.core.open_conversation(SESSION.to_string()).unwrap();
    wait_for("the resume held back", || {
        gateway.state.lock().unwrap().held.len() == 1
    });
    for event in &events {
        emit(&gateway, event);
    }
    // The replay is asked for once the resume is answered, and is held in its turn.
    gateway.state.lock().unwrap().holding.remove(1);
    gateway.let_go(false);
    wait_for("the replay held back", || {
        gateway.state.lock().unwrap().held.len() == 1
    });
    gateway.release();

    wait_for_lines(&harness, SESSION, &["user: Go.", "replying: First."]);
    delta(&gateway, 6, " Second.");
    let lines = ["user: Go.", "replying: First. Second."];
    wait_for_lines(&harness, SESSION, &lines);
}

#[test]
fn what_was_kept_stays_ahead_when_another_call_names_the_session_first() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = open_unanswered(&gateway);
    begin(&gateway);

    // A listing attaches to the session, and its answer overtakes that of the take-up.
    rename(&gateway);
    listed_as(&gateway, "starting");
    gateway.event(None, "sessions.changed", json!({}));
    wait_for_the_listing(&harness);
    gateway.called("session.resume");
    delta(&gateway, 6, " Second.");
    gateway.release();

    let lines = ["user: Go.", "replying: First. Second."];
    wait_for_lines(&harness, SESSION, &lines);
}

#[test]
fn what_was_kept_is_dropped_with_the_connection() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = open_unanswered(&gateway);
    begin(&gateway);

    // The answer never arrives: the next connection takes the session up again.
    gateway.state.lock().unwrap().held.clear();
    gateway.drop_clients();
    gateway.called("session.resume");
    begin_the_next(&gateway);

    wait_for_lines(&harness, SESSION, &["user: Next.", "replying: Now."]);
}

#[test]
fn what_is_said_while_nothing_is_taken_up_is_not_kept() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = online(&gateway);
    begin(&gateway);
    // Once this shows, what was said before it has been taken in.
    rename(&gateway);
    gateway.event(None, "sessions.changed", json!({}));
    wait_for_the_listing(&harness);

    open(&harness, SESSION);
    gateway.called("session.resume");
    begin_the_next(&gateway);

    wait_for_lines(&harness, SESSION, &["user: Next.", "replying: Now."]);
}

#[test]
fn a_mode_that_was_said_before_the_answer_of_a_take_up_shows() {
    let gateway = FakeGateway::start(state(SESSION));
    // The mode is not read: only what the gateway says of it can show.
    gateway.state.lock().unwrap().holding = vec!["config.get".into()];
    let harness = online(&gateway);
    gateway
        .state
        .lock()
        .unwrap()
        .holding
        .push("session.resume".into());
    harness.core.open_conversation(SESSION.to_string()).unwrap();
    // Not `called`: the fake records a call before it holds the answer, and there would be
    // nothing to let go yet.
    wait_for("the answer held back", || {
        gateway.state.lock().unwrap().held.len() == 1
    });

    say(&gateway, "session.info", json!({"approval_mode": "off"}));
    gateway.let_go(false);

    // The chat's own switch is held back with the mode: a draft of the bot shows its mode alone.
    wait_for("the mode", || {
        let place = PlaceRef {
            bot_id: "alpha".into(),
            project_id: None,
        };
        let draft = harness.core.draft(place).unwrap();
        let approvals = draft.composer.approvals;
        approvals.is_some_and(|approvals| approvals.current == Approval::Off)
    });
}

/// Has a listing attach to the session, and holds the answer of that attach back.
fn attach_late(gateway: &FakeGateway, answer: Value) {
    rename(gateway);
    {
        let mut state = gateway.state.lock().unwrap();
        state.answers.insert("session.resume".into(), answer);
        state.holding.push("session.resume".into());
    }
    // The gateway lists it so while a message waits to run, and a listing attaches to it.
    listed_as(gateway, "starting");
    gateway.event(None, "sessions.changed", json!({}));
    held(gateway, 1);
    listed_as(gateway, "working");
}

#[test]
fn an_answer_from_before_a_turn_does_not_end_it() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = opened(&gateway, SESSION);
    harness
        .core
        .send(SESSION.into(), "Go.".into(), None)
        .unwrap();
    gateway.called("prompt.submit");

    attach_late(&gateway, resumed(false));
    say(&gateway, "message.start", json!({"turn_id": "t1"}));
    delta(&gateway, 0, "First.");
    wait_for_lines(&harness, SESSION, &["user: Go.", "replying: First."]);
    gateway.release();
    wait_for_the_listing(&harness);

    delta(&gateway, 6, " Second.");
    let lines = ["user: Go.", "replying: First. Second."];
    wait_for_lines(&harness, SESSION, &lines);
    assert!(status(&harness, SESSION).is_some());
    harness
        .core
        .send(SESSION.into(), "Also.".into(), None)
        .unwrap();
    let lines = ["user: Go.", "reply: First. Second.", "steer: Also."];
    wait_for_lines(&harness, SESSION, &lines);
}

#[test]
fn an_answer_from_before_a_turn_does_not_end_it_when_the_session_is_taken_up_again() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = opened(&gateway, SESSION);
    {
        let mut state = gateway.state.lock().unwrap();
        state
            .answers
            .insert("session.resume".into(), resumed(false));
        state.holding.push("session.resume".into());
    }
    gateway.drop_clients();
    held(&gateway, 1);
    wait_for("a message taken", || {
        harness
            .core
            .send(SESSION.into(), "Go.".into(), None)
            .is_ok()
    });
    gateway.called("prompt.submit");

    say(&gateway, "message.start", json!({"turn_id": "t1"}));
    delta(&gateway, 0, "First.");
    gateway.release();
    wait_for_lines(&harness, SESSION, &["user: Go.", "replying: First."]);

    delta(&gateway, 6, " Second.");
    let lines = ["user: Go.", "replying: First. Second."];
    wait_for_lines(&harness, SESSION, &lines);
    assert!(status(&harness, SESSION).is_some());
}

#[test]
fn a_turn_that_ended_unheard_is_ended_by_the_answer_that_is_asked_after_it() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = mid_turn(&gateway, SESSION);
    let answer = resumed(false);
    gateway
        .state
        .lock()
        .unwrap()
        .answers
        .insert("session.resume".into(), answer);

    gateway.drop_clients();

    wait_for_lines(&harness, SESSION, &["user: Go.", "reply: First."]);
    assert_eq!(status(&harness, SESSION), None);
}

#[test]
fn an_answer_from_before_the_end_of_a_turn_does_not_bring_it_back() {
    let gateway = FakeGateway::start(state(SESSION));
    listed_as(&gateway, "working");
    let harness = opened(&gateway, SESSION);
    wait_for("the status line", || status(&harness, SESSION).is_some());

    attach_late(&gateway, resumed(true));
    say(&gateway, "message.complete", json!({}));
    wait_for("the end", || status(&harness, SESSION).is_none());
    listed_as(&gateway, "idle");
    gateway
        .state
        .lock()
        .unwrap()
        .holding
        .push("profiles.list".into());
    let held_back = gateway.state.lock().unwrap().held.clone();
    assert_eq!(held_back.len(), 1);
    gateway.release();
    wait_for_the_listing(&harness);

    assert_eq!(status(&harness, SESSION), None);
}

#[test]
fn an_answer_does_not_undo_what_the_gateway_said_while_it_was_on_the_way() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = opened(&gateway, SESSION);
    wait_for("the models", || {
        !harness
            .core
            .models(String::new(), None, None, false, None)
            .groups
            .is_empty()
    });
    attach_late(&gateway, resumed(true));

    let waits = json!({
        "admission_id": "a1", "input_id": "i1", "text": "Later.",
        "status": "queued", "steering": false,
    });
    let info = json!({
        "running": true, "queue_held": false, "pending": [waits],
        "model": "other-model", "provider": "custom",
    });
    say(&gateway, "session.info", info);
    let queued = || harness.conversation(SESSION).queue.messages.len();
    wait_for("the queued message", || queued() == 1);
    gateway.release();
    wait_for_the_listing(&harness);

    assert_eq!(queued(), 1);
    let composer = harness.conversation(SESSION).composer;
    assert_eq!(composer.model_id, "custom/other-model");
}

/// Holds the listing back at the statuses, and with it a poll.
fn list_late(gateway: &FakeGateway) {
    rename(gateway);
    let statuses = "session.active_list".into();
    gateway.state.lock().unwrap().holding.push(statuses);
    gateway.event(None, "sessions.changed", json!({}));
    // The listing asks each of the three bots at once, and the poll its first one.
    held(gateway, 4);
}

#[test]
fn a_listing_from_before_a_turn_does_not_take_its_status_line() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = opened(&gateway, SESSION);

    // Another client starts the turn.
    list_late(&gateway);
    say(&gateway, "message.start", json!({"turn_id": "t1"}));
    wait_for("the status line", || status(&harness, SESSION).is_some());
    listed_as(&gateway, "working");
    gateway.release();
    wait_for_the_listing(&harness);

    assert!(status(&harness, SESSION).is_some());
}

#[test]
fn a_listing_from_before_the_end_of_a_turn_does_not_bring_it_back() {
    let gateway = FakeGateway::start(state(SESSION));
    listed_as(&gateway, "working");
    let harness = opened(&gateway, SESSION);
    wait_for("the status line", || status(&harness, SESSION).is_some());

    list_late(&gateway);
    say(&gateway, "message.complete", json!({}));
    wait_for("the end", || status(&harness, SESSION).is_none());
    listed_as(&gateway, "idle");
    gateway.release();
    wait_for_the_listing(&harness);

    assert_eq!(status(&harness, SESSION), None);
}

#[test]
fn a_listing_does_not_bring_back_a_request_that_was_settled_while_it_was_read() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = opened(&gateway, SESSION);
    let waiting = || harness.conversation(SESSION).request.is_some();
    rename(&gateway);
    gateway
        .state
        .lock()
        .unwrap()
        .holding
        .push("session.resume".into());
    listed_as(&gateway, "waiting");

    // The request asks for a listing, which attaches to the session to read what it asks.
    let prompt = json!({"kind": "approval", "prompt_id": "p1", "command": "rm x"});
    say(&gateway, "approval.request", prompt);
    wait_for("the request", waiting);
    held(&gateway, 1);
    say(&gateway, "approval.settled", json!({"prompt_id": "p1"}));
    wait_for("the request gone", || !waiting());
    listed_as(&gateway, "working");

    // The old listing arrives. The next one, which the settling asks for, waits at its start.
    gateway.release();
    let next = "profiles.list".into();
    gateway.state.lock().unwrap().holding.push(next);
    wait_for_the_listing(&harness);
    assert!(!waiting());
}

#[test]
fn an_older_page_does_not_take_away_the_rows_of_a_newer_one() {
    let mut state = state(SESSION);
    state.rows.insert(
        SESSION.into(),
        json!([row(1, "user", "Hello."), row(2, "assistant", "Hi.")]),
    );
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, SESSION);
    let transcript = "session.transcript".into();
    gateway.state.lock().unwrap().holding.push(transcript);

    // A turn of another client ends: the rows are read, and the answer is late.
    say(&gateway, "message.complete", json!({}));
    held(&gateway, 1);
    gateway.state.lock().unwrap().rows.insert(
        SESSION.into(),
        json!([
            row(1, "user", "Hello."),
            row(2, "assistant", "Hi."),
            row(3, "user", "Elsewhere."),
        ]),
    );
    say(&gateway, "message.complete", json!({}));
    let lines = ["user: Hello.", "reply: Hi.", "user: Elsewhere."];
    wait_for_lines(&harness, SESSION, &lines);
    rename(&gateway);
    gateway.release();
    gateway.event(None, "sessions.changed", json!({}));
    wait_for_the_listing(&harness);

    wait_for_lines(&harness, SESSION, &lines);
}
