//! A turn that failed: one line where its reply would be says why, live and from the history.

use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use crate::support::{Harness, NOW, transcript};
use ortzi_core::{ItemBody, ManualClock};
use serde_json::{Value, json};
use std::sync::Arc;

const CHAT_ID: &str = "slow";
/// What a provider says when it has no money left.
const BROKE: &str = "HTTP 402: Your credit balance is too low.";

fn surface(code: &str) -> Value {
    json!({"layer": "provider", "code": code, "retryable": false, "provider_label": "Anthropic"})
}

fn lines(harness: &Harness, expected: &[&str]) {
    wait_for_lines(harness, CHAT_ID, expected);
}

/// The line of the failure: when the limit resets, and what the provider said.
fn failure(harness: &Harness) -> (Option<i64>, String) {
    let items = harness.conversation(CHAT_ID).items;
    let failure = items.into_iter().find_map(|item| match item.body {
        ItemBody::Failed {
            resets_ms, said, ..
        } => Some((resets_ms, said)),
        _ => None,
    });
    failure.expect("a turn that failed")
}

fn id_of_the_failure(harness: &Harness) -> String {
    let items = harness.conversation(CHAT_ID).items;
    let mut items = items.into_iter();
    let failure = items.find(|item| matches!(item.body, ItemBody::Failed { .. }));
    failure.expect("a turn that failed").id
}

/// The row that the gateway keeps of a turn that failed. Without an error it is one that he
/// stopped while Hermes was trying again.
fn noted(id: u32, error: Option<&str>, surface: Value) -> Value {
    let mut note = row(id, "assistant", "Your request was not processed.");
    note["display_kind"] = json!("failed_turn");
    if let Some(error) = error {
        note["display_metadata"] = json!({"error": error, "error_surface": surface});
    }
    note
}

fn asked(id: u32, submission: &Value) -> Value {
    let mut asked = row(id, "user", "Go.");
    asked["display_metadata"] =
        json!({"gateway_input_owner": "owner", "submission_id": submission});
    asked
}

/// A message of another turn, sent from elsewhere.
fn sent_later(id: u32, text: &str) -> Value {
    let mut sent = asked(id, &json!(format!("other-{id}")));
    sent["text"] = json!(text);
    sent
}

fn store(gateway: &FakeGateway, rows: &[Value]) {
    let mut state = gateway.state.lock().unwrap();
    state.rows.insert(CHAT_ID.into(), json!(rows));
}

/// A chat whose history is these rows.
fn read(rows: &[Value]) -> (FakeGateway, Harness) {
    let mut state = state(CHAT_ID);
    state.rows.insert(CHAT_ID.into(), json!(rows));
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, CHAT_ID);
    (gateway, harness)
}

/// A chat with a turn that runs: its gateway, and the submission id of the message.
fn running() -> (FakeGateway, Harness, Value) {
    let gateway = FakeGateway::start(state(CHAT_ID));
    let harness = opened(&gateway, CHAT_ID);
    harness
        .core
        .send(CHAT_ID.into(), "Go.".into(), None)
        .unwrap();
    let submission = gateway.called("prompt.submit")["submission_id"].clone();
    gateway.event(Some(CHAT_ID), "message.start", json!({"turn_id": "t1"}));
    (gateway, harness, submission)
}

/// The end of a turn that failed, as the gateway says it.
fn fails(gateway: &FakeGateway, submission: &Value, surface: Value, rows: Option<u32>) {
    completes_with_error(gateway, submission, surface, rows);
    let idle = json!({"running": false, "pending": []});
    gateway.event(Some(CHAT_ID), "session.info", idle);
}

/// Only the reply's end: the gateway says after it that the session is idle.
fn completes_with_error(
    gateway: &FakeGateway,
    submission: &Value,
    surface: Value,
    rows: Option<u32>,
) {
    let text = format!(
        "Anthropic has no quota left.\n\nProvider said: {BROKE}\n\nYour request was not processed."
    );
    let persisted = json!({"submission_id": submission, "user_row_id": rows});
    let end = json!({"text": text, "status": "error", "usage": {},
        "failure_reason": surface["code"], "error_surface": surface,
        "persisted_turn": persisted});
    gateway.event(Some(CHAT_ID), "message.complete", end);
}

fn runs_a_command(gateway: &FakeGateway) {
    let call = json!({"name": "terminal", "tool_call_id": "c1", "args": {"command": "make"}});
    gateway.event(Some(CHAT_ID), "tool.start", call.clone());
    gateway.event(Some(CHAT_ID), "tool.complete", call);
}

/// The reads of the history get no answer from here on.
fn hold_the_history(gateway: &FakeGateway) {
    let held = "session.transcript".to_string();
    gateway.state.lock().unwrap().holding.push(held);
}

/// A device that opens the chat now shows what this one shows.
fn is_told_the_same_by_the_history(gateway: &FakeGateway, harness: &Harness) {
    let fresh = opened(gateway, CHAT_ID);
    let shown = transcript(&harness.conversation(CHAT_ID));
    wait_for_lines(
        &fresh,
        CHAT_ID,
        &shown.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    assert_eq!(id_of_the_failure(&fresh), id_of_the_failure(harness));
    assert_eq!(failure(&fresh), failure(harness));
}

#[test]
fn a_stored_failure_is_one_line_with_what_the_provider_said() {
    let (_gateway, harness) = read(&[
        asked(1, &json!("one")),
        noted(2, Some(BROKE), surface("billing")),
    ]);

    lines(
        &harness,
        &["user: Go.", "failed: Anthropic has no quota left"],
    );
    assert_eq!(failure(&harness), (None, BROKE.to_string()));
}

#[test]
fn the_line_says_why_by_the_code_of_the_error() {
    let cases = [
        ("rate_limit", "Anthropic is rate limiting"),
        ("upstream_rate_limit", "Anthropic is rate limiting"),
        ("billing", "Anthropic has no quota left"),
        ("usage_window", "Anthropic has no quota left"),
        ("auth", "Anthropic refused the sign-in"),
        ("auth_permanent", "Anthropic refused the sign-in"),
        ("overloaded", "Anthropic is overloaded"),
        ("server_error", "Anthropic had a server error"),
        ("timeout", "Anthropic did not answer in time"),
        ("model_not_found", "Anthropic does not have this model"),
        ("format_error", "Anthropic refused the request"),
        ("content_policy_blocked", "Anthropic refused the request"),
        ("context_overflow", "The chat is too long for the model"),
        ("payload_too_large", "The chat is too long for the model"),
        ("unknown", "The model call failed"),
        ("a_code_of_a_later_hermes", "The model call failed"),
    ];
    for (code, why) in cases {
        let (_gateway, harness) = read(&[
            asked(1, &json!("one")),
            noted(2, Some(BROKE), surface(code)),
        ]);

        lines(&harness, &["user: Go.", &format!("failed: {why}")]);
    }
}

#[test]
fn a_failure_of_a_provider_with_no_name_says_only_that_the_call_failed() {
    let (_gateway, harness) = read(&[
        asked(1, &json!("one")),
        noted(2, Some(BROKE), json!({"code": "billing"})),
    ]);

    lines(&harness, &["user: Go.", "failed: The model call failed"]);
}

#[test]
fn a_turn_that_he_stopped_has_no_line() {
    let (_gateway, harness) = read(&[
        asked(1, &json!("one")),
        noted(2, None, Value::Null),
        row(3, "assistant", "Later."),
    ]);

    lines(&harness, &["user: Go.", "reply: Later."]);
}

#[test]
fn a_live_failure_is_the_line_and_never_a_reply() {
    let (gateway, harness, submission) = running();
    let mut limited = surface("rate_limit");
    limited["resets_at"] = json!(1_798_841_966.5);

    fails(&gateway, &submission, limited.clone(), None);

    lines(
        &harness,
        &["user: Go.", "failed: Anthropic is rate limiting"],
    );
    assert_eq!(
        failure(&harness),
        (Some(1_798_841_966_500), BROKE.to_string())
    );
    assert_eq!(status(&harness, CHAT_ID), None);
    // Nothing of the error was ever shown as a reply of the bot.
    let replied = harness
        .patches(CHAT_ID)
        .iter()
        .any(|patch| format!("{patch:?}").contains("Reply {"));
    assert!(!replied);
}

/// The gateway says more after the end of the reply, and the history is read: neither is waited for.
#[test]
fn the_status_line_goes_and_its_steps_stand_over_the_line_of_the_failure_at_once() {
    let (gateway, harness, submission) = running();
    hold_the_history(&gateway);
    runs_a_command(&gateway);

    completes_with_error(&gateway, &submission, surface("billing"), None);

    let why = "failed: Anthropic has no quota left";
    lines(&harness, &["user: Go.", "worked: 1", why]);
    assert_eq!(status(&harness, CHAT_ID), None);
}

#[test]
fn the_status_line_stays_over_a_failed_turn_for_the_queued_message_that_runs_next() {
    let (gateway, harness, submission) = running();
    harness.core.queue(CHAT_ID.into(), "Then.".into()).unwrap();
    assert_eq!(gateway.called("prompt.submit")["queued"], true);
    hold_the_history(&gateway);
    runs_a_command(&gateway);

    completes_with_error(&gateway, &submission, surface("billing"), None);

    let why = "failed: Anthropic has no quota left";
    lines(&harness, &["user: Go.", "worked: 1", why]);
    let line = harness.conversation(CHAT_ID).status.expect("a status line");
    // It is the line of what comes: the steps of the turn that failed are not on it.
    assert_eq!((line.text.as_str(), line.steps.len()), ("Working", 0));
}

#[test]
fn the_line_stays_where_it_was_when_the_rows_take_the_place_of_the_live_turn() {
    let (gateway, harness, submission) = running();
    fails(&gateway, &submission, surface("billing"), None);
    let why = "failed: Anthropic has no quota left";
    lines(&harness, &["user: Go.", why]);
    let live = id_of_the_failure(&harness);

    store(
        &gateway,
        &[
            asked(1, &submission),
            noted(2, Some(BROKE), surface("billing")),
        ],
    );
    // What starts the core's next read of the rows.
    fails(&gateway, &submission, surface("billing"), Some(1));

    wait_for("the rows", || {
        !harness.conversation(CHAT_ID).items.is_empty()
    });
    lines(&harness, &["user: Go.", why]);
    assert_eq!(id_of_the_failure(&harness), live);
    is_told_the_same_by_the_history(&gateway, &harness);
}

#[test]
fn after_a_part_of_a_reply_the_line_follows_that_text() {
    let (gateway, harness, submission) = running();
    let delta = json!({"text": "Reading first.", "turn_id": "t1", "segment": 0, "offset": 0});
    gateway.event(Some(CHAT_ID), "message.delta", delta);
    store(
        &gateway,
        &[
            asked(1, &submission),
            row(2, "assistant", "Reading first."),
            noted(3, Some(BROKE), surface("billing")),
        ],
    );

    fails(&gateway, &submission, surface("billing"), Some(1));

    let expected = [
        "user: Go.",
        "reply: Reading first.",
        "failed: Anthropic has no quota left",
    ];
    lines(&harness, &expected);
    is_told_the_same_by_the_history(&gateway, &harness);
}

#[test]
fn a_live_turn_that_he_stopped_has_no_line() {
    let (gateway, harness, submission) = running();
    let delta = json!({"text": "Reading.", "turn_id": "t1", "segment": 0, "offset": 0});
    gateway.event(Some(CHAT_ID), "message.delta", delta);
    lines(&harness, &["user: Go.", "replying: Reading."]);
    harness.core.stop(CHAT_ID.into()).unwrap();
    gateway.called("session.interrupt");

    fails(&gateway, &submission, surface("billing"), None);

    wait_for("the end", || status(&harness, CHAT_ID).is_none());
    lines(&harness, &["user: Go.", "reply: Reading."]);
}

#[test]
fn a_turn_that_failed_after_a_step_says_what_it_did_over_the_line() {
    let call = json!({"role": "tool", "name": "terminal", "tool_call_id": "c1",
        "args": {"command": "make"}});
    let (_gateway, harness) = read(&[
        asked(1, &json!("one")),
        call,
        noted(2, Some(BROKE), surface("billing")),
    ]);

    let expected = [
        "user: Go.",
        "worked: 1",
        "failed: Anthropic has no quota left",
    ];
    lines(&harness, &expected);
}

#[test]
fn the_line_comes_live_on_the_device_that_has_the_chat_open() {
    let (gateway, harness, submission) = running();

    fails(&gateway, &submission, surface("billing"), None);

    lines(
        &harness,
        &["user: Go.", "failed: Anthropic has no quota left"],
    );
    let came = harness.conversation(CHAT_ID).came;
    assert!(came.contains(&id_of_the_failure(&harness)), "{came:?}");
}

#[test]
fn the_status_line_of_the_queued_message_counts_from_the_failure_not_from_the_failed_turn() {
    let gateway = FakeGateway::start(state(CHAT_ID));
    let clock = Arc::new(ManualClock::new(NOW));
    let harness = connect_with(&gateway, clock.clone(), FAST);
    harness.core.wait_online(PATIENCE).expect("online");
    open(&harness, CHAT_ID);
    harness
        .core
        .send(CHAT_ID.into(), "Go.".into(), None)
        .unwrap();
    let submission = gateway.called("prompt.submit")["submission_id"].clone();
    gateway.event(Some(CHAT_ID), "message.start", json!({"turn_id": "t1"}));
    runs_a_command(&gateway);
    let counts_from = || {
        let status = harness.conversation(CHAT_ID).status;
        status.map(|status| status.started_at_ms)
    };
    wait_for("the turn", || counts_from() == Some(NOW));
    harness.core.queue(CHAT_ID.into(), "Then.".into()).unwrap();
    assert_eq!(gateway.called("prompt.submit")["queued"], true);
    hold_the_history(&gateway);
    clock.advance(40_000);

    completes_with_error(&gateway, &submission, surface("billing"), None);

    let why = "failed: Anthropic has no quota left";
    lines(&harness, &["user: Go.", "worked: 1", why]);
    assert_eq!(counts_from(), Some(NOW + 40_000));
    // What happens in the chat meanwhile does not move it.
    clock.advance(5_000);
    harness.core.queue(CHAT_ID.into(), "Later.".into()).unwrap();
    wait_for("both queued", || {
        harness.conversation(CHAT_ID).queue.messages.len() == 2
    });
    assert_eq!(counts_from(), Some(NOW + 40_000));
}

/// Hermes writes no row for a turn that the chat was too long for: only the device that saw it
/// knows why there is no reply.
#[test]
fn the_line_stays_when_the_gateway_keeps_no_row_of_the_failure() {
    let (gateway, harness, submission) = running();
    let later = [
        asked(1, &submission),
        sent_later(2, "Elsewhere."),
        row(3, "assistant", "Sure."),
    ];
    store(&gateway, &later);

    fails(&gateway, &submission, surface("context_overflow"), Some(1));

    let why = "failed: The chat is too long for the model";
    let shown = ["user: Go.", why, "user: Elsewhere.", "reply: Sure."];
    lines(&harness, &shown);
    let live = id_of_the_failure(&harness);
    harness.core.close_conversation(CHAT_ID.into()).unwrap();
    open(&harness, CHAT_ID);
    lines(&harness, &shown);
    assert_eq!(id_of_the_failure(&harness), live);
}

#[test]
fn a_line_with_no_row_of_its_own_follows_the_part_of_a_reply_that_was_stored() {
    let (gateway, harness, submission) = running();
    let stored = [
        asked(1, &submission),
        row(2, "assistant", "Looking."),
        sent_later(3, "Elsewhere."),
    ];
    store(&gateway, &stored);

    fails(&gateway, &submission, surface("context_overflow"), Some(1));

    let why = "failed: The chat is too long for the model";
    lines(
        &harness,
        &["user: Go.", "reply: Looking.", why, "user: Elsewhere."],
    );
}

/// `/new` and `/reset`, from any device, leave a history without the turn: its line goes with it.
#[test]
fn the_line_goes_with_a_chat_that_is_started_anew() {
    let (gateway, harness, submission) = running();
    store(&gateway, &[asked(1, &submission), sent_later(2, "More.")]);
    fails(&gateway, &submission, surface("context_overflow"), Some(1));
    let why = "failed: The chat is too long for the model";
    lines(&harness, &["user: Go.", why, "user: More."]);

    store(&gateway, &[]);
    harness.core.close_conversation(CHAT_ID.into()).unwrap();
    open(&harness, CHAT_ID);

    lines(&harness, &[]);
}

#[test]
fn the_line_with_no_row_stands_above_a_command_that_he_sent_after_it() {
    let (gateway, harness, submission) = running();
    store(&gateway, &[asked(1, &submission)]);
    fails(&gateway, &submission, surface("context_overflow"), Some(1));
    let why = "failed: The chat is too long for the model";
    lines(&harness, &["user: Go.", why]);
    // The rows are read, and take the place of the turn.
    harness.core.close_conversation(CHAT_ID.into()).unwrap();
    open(&harness, CHAT_ID);

    harness
        .core
        .send(CHAT_ID.into(), "/context".into(), None)
        .unwrap();
    gateway.event(Some(CHAT_ID), "message.start", json!({"turn_id": "t2"}));
    let answer = json!({"text": "12 of 200 thousand tokens.", "status": "complete"});
    gateway.event(Some(CHAT_ID), "message.complete", answer);

    wait_for("the command below the line", || {
        let read = transcript(&harness.conversation(CHAT_ID));
        matches!(&read[..], [go, line, ran] if go == "user: Go."
            && line == why && ran.starts_with("ran /context: "))
    });
}
