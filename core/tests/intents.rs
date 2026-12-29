//! Each intent against a fake gateway that replays what both gateway versions sent.

mod support;

use serde_json::{Value, json};
use support::fake_gateway::FakeGateway;
use support::recording::Recording;
use support::scene::*;
use support::{Harness, transcript};

fn text<'a>(params: &'a Value, key: &str) -> &'a str {
    params[key].as_str().expect("a text")
}

fn emit(gateway: &FakeGateway, events: Vec<Value>) {
    for event in events {
        gateway.emit(&event);
    }
}

fn store(gateway: &FakeGateway, session: &str, rows: Value) {
    let mut state = gateway.state.lock().unwrap();
    state.rows.insert(session.to_string(), rows);
}

/// Sends the first recorded prompt and takes the id that the core gave it.
fn send_first(gateway: &FakeGateway, harness: &Harness, recording: &mut Recording) -> String {
    let recorded = recording.calls("prompt.submit")[0].clone();
    let asked = text(&recorded, "text").to_string();
    harness
        .core
        .send(recording.session.clone(), asked.clone())
        .unwrap();
    let sent = gateway.called("prompt.submit");
    recording.rename(
        text(&recorded, "submission_id"),
        text(&sent, "submission_id"),
    );
    asked
}

const STEER_REPLY: &str = "part1 part2 part3 part4 part5 part6 part7 part8 part9 part10 part11 part12 \
     part13 part14 part15 part16 part17 part18 part19 part20";

#[test]
fn a_steer_splits_the_reply_at_once_and_the_stored_rows_keep_the_split() {
    for version in VERSIONS {
        let mut recording = Recording::of(version, "c-steer");
        let session = recording.session.clone();
        let gateway = FakeGateway::start(state(&session));
        let harness = opened(&gateway, &session);
        let asked = send_first(&gateway, &harness, &mut recording);
        let user = format!("user: {asked}");
        let steer = text(recording.calls("session.steer")[0], "text").to_string();
        let steered = format!("steer: {steer}");

        // The gateway says what it had said when he steered: a tool is running.
        let at = recording.at("session.steer", 0);
        emit(&gateway, recording.events(0..at));
        wait_for("the tool", || {
            status(&harness, &session).as_deref() == Some("Running a command")
        });
        harness.core.send(session.clone(), steer.clone()).unwrap();

        let at_once = [user.as_str(), "reply: Running the tool first.", &steered];
        assert_eq!(transcript(&harness.conversation(&session)), at_once);
        let sent = gateway.called("session.steer");
        assert_eq!(sent["text"], steer.as_str(), "{version}");
        assert_eq!(sent["execution_generation"], 1, "{version}");

        // The reply goes on below the steer, and the status line stays at the tail.
        let complete = recording.event_at("message.complete", 0);
        emit(&gateway, recording.events(at..complete));
        let replying = format!("replying: {STEER_REPLY}");
        let during = [at_once[0], at_once[1], at_once[2], replying.as_str()];
        wait_for_lines(&harness, &session, &during);
        assert!(status(&harness, &session).is_some(), "{version}");
        let ids_during = ids(&harness, &session);

        store(&gateway, &session, recording.renamed(&recording.rows));
        emit(&gateway, recording.events(complete..recording.end()));
        let reply = format!("reply: {STEER_REPLY}");
        let after = [at_once[0], at_once[1], at_once[2], reply.as_str()];
        wait_for_lines(&harness, &session, &after);
        wait_for("the end", || status(&harness, &session).is_none());
        assert_eq!(ids(&harness, &session), ids_during, "{version}: no jumps");

        let fresh = opened(&gateway, &session);
        assert_eq!(
            transcript(&fresh.conversation(&session)),
            after,
            "{version}"
        );
    }
}

/// A session whose turn runs and has said one paragraph.
fn mid_turn(gateway: &FakeGateway, id: &str) -> Harness {
    let harness = opened(gateway, id);
    harness.core.send(id.into(), "Go.".into()).unwrap();
    gateway.called("prompt.submit");
    let say = |kind, payload| gateway.event(Some(id), kind, payload);
    say("message.start", json!({"turn_id": "t1"}));
    let delta = json!({"text": "First.", "turn_id": "t1", "segment": 0, "offset": 0});
    say("message.delta", delta);
    wait_for_lines(&harness, id, &["user: Go.", "replying: First."]);
    harness
}

#[test]
fn a_steer_with_no_tool_call_after_it_keeps_the_reply_above_it() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = mid_turn(&gateway, "slow");
    harness
        .core
        .send("slow".into(), "Also this.".into())
        .unwrap();

    // As the gateway does it: it ends the segment with no text, and answers in a new one.
    let say = |kind, payload| gateway.event(Some("slow"), kind, payload);
    let empty = json!({"text": "", "turn_id": "t1", "segment": 0});
    say("message.interim", empty);
    let delta = json!({"text": "Second.", "turn_id": "t1", "segment": 1, "offset": 0});
    say("message.delta", delta);

    let lines = [
        "user: Go.",
        "reply: First.",
        "steer: Also this.",
        "replying: Second.",
    ];
    wait_for_lines(&harness, "slow", &lines);
}

#[test]
fn a_steer_that_is_too_late_is_sent_as_a_message_of_its_own() {
    let mut state = state("slow");
    state
        .refusals
        .insert("session.steer".into(), "stale_generation".into());
    let gateway = FakeGateway::start(state);
    let harness = mid_turn(&gateway, "slow");

    harness
        .core
        .send("slow".into(), "Also this.".into())
        .unwrap();

    assert_eq!(gateway.called("prompt.submit")["text"], "Also this.");
    let lines = ["user: Go.", "replying: First.", "user: Also this."];
    wait_for_lines(&harness, "slow", &lines);
}

#[test]
fn a_steer_that_the_gateway_refuses_keeps_its_bubble_and_says_so() {
    let mut state = state("slow");
    state
        .refusals
        .insert("session.steer".into(), "nothing_to_steer".into());
    let gateway = FakeGateway::start(state);
    let harness = mid_turn(&gateway, "slow");

    harness
        .core
        .send("slow".into(), "Also this.".into())
        .unwrap();

    let lines = [
        "user: Go.",
        "reply: First.",
        "steer: Also this.",
        "receipt: Not sent",
    ];
    wait_for_lines(&harness, "slow", &lines);
}

#[test]
fn a_second_viewer_reads_one_reply_and_gets_the_split_when_the_turn_ends() {
    for version in VERSIONS {
        let recording = Recording::of(version, "c-steer");
        let session = recording.session.clone();
        let gateway = FakeGateway::start(state(&session));
        let viewer = opened(&gateway, &session);
        let asked = format!(
            "user: {}",
            text(recording.calls("prompt.submit")[0], "text")
        );
        let complete = recording.event_at("message.complete", 0);

        emit(&gateway, recording.events(0..complete));
        let replying = "replying: Running the tool first.";
        wait_for_lines(&viewer, &session, &[&asked, replying]);
        wait_for("the whole reply", || {
            let conversation = viewer.conversation(&session);
            let last = conversation.items.last().unwrap();
            matches!(&last.body, ortzi_core::ItemBody::Reply { markdown, .. } if markdown.ends_with("part20"))
        });
        assert_eq!(viewer.conversation(&session).items.len(), 2, "{version}");

        store(&gateway, &session, recording.rows.clone());
        emit(&gateway, recording.events(complete..recording.end()));
        let steer = format!(
            "steer: {}",
            text(recording.calls("session.steer")[0], "text")
        );
        let reply = format!("reply: {STEER_REPLY}");
        wait_for_lines(
            &viewer,
            &session,
            &[&asked, "reply: Running the tool first.", &steer, &reply],
        );
    }
}
