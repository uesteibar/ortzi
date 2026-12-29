//! Each intent against a fake gateway that replays what both gateway versions sent.

mod support;

use ortzi_core::ItemBody;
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

/// The whole text of the last reply. A transcript line has its first line only.
fn reply_of(harness: &Harness, id: &str) -> String {
    let items = harness.conversation(id).items;
    let replies = items.into_iter().rev().find_map(|item| match item.body {
        ItemBody::Reply { markdown, .. } => Some(markdown),
        _ => None,
    });
    replies.unwrap_or_default()
}

fn queued(harness: &Harness, id: &str) -> Vec<String> {
    let queue = harness.conversation(id).queue;
    queue.messages.into_iter().map(|m| m.text).collect()
}

#[test]
fn a_queued_message_waits_out_of_the_transcript_and_then_gets_a_turn_of_its_own() {
    for version in VERSIONS {
        let mut recording = Recording::of(version, "d-queue");
        let session = recording.session.clone();
        let gateway = FakeGateway::start(state(&session));
        let harness = opened(&gateway, &session);
        let asked = send_first(&gateway, &harness, &mut recording);
        let recorded = recording.calls("prompt.submit")[1].clone();
        let next = text(&recorded, "text").to_string();
        let user = format!("user: {asked}");

        let at = recording.at("prompt.submit", 1);
        emit(&gateway, recording.events(0..at));
        wait_for("the turn", || {
            status(&harness, &session).as_deref() == Some("Working")
        });
        harness.core.queue(session.clone(), next.clone()).unwrap();
        let sent = gateway.called("prompt.submit");
        assert_eq!(sent["queued"], true, "{version}");
        recording.rename(
            text(&recorded, "submission_id"),
            text(&sent, "submission_id"),
        );
        assert_eq!(queued(&harness, &session), [next.as_str()], "{version}");

        // Until the first turn is over, it is in the queue and nowhere else.
        let complete = recording.event_at("message.complete", 0);
        emit(&gateway, recording.events(at..complete));
        wait_for("the whole reply", || {
            reply_of(&harness, &session).ends_with("First done.")
        });
        wait_for_lines(&harness, &session, &[&user, "replying: Working."]);
        assert_eq!(queued(&harness, &session), [next.as_str()], "{version}");

        // The gateway takes it: it is his bubble, and its turn runs.
        let started = recording.event_at("message.start", 1) + 1;
        emit(&gateway, recording.events(complete..started));
        let first = "reply: Working.";
        let bubble = format!("user: {next}");
        wait_for_lines(&harness, &session, &[&user, first, &bubble]);
        assert_eq!(queued(&harness, &session), [""; 0], "{version}");
        assert!(status(&harness, &session).is_some(), "{version}");

        store(&gateway, &session, recording.renamed(&recording.rows));
        emit(&gateway, recording.events(started..recording.end()));
        let after = [&user, first, &bubble, "reply: Second done."];
        wait_for_lines(&harness, &session, &after);
        wait_for("the end", || status(&harness, &session).is_none());

        let fresh = opened(&gateway, &session);
        assert_eq!(
            transcript(&fresh.conversation(&session)),
            after,
            "{version}"
        );
    }
}

#[test]
fn an_edit_and_a_removal_keep_the_queue_in_his_order() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = mid_turn(&gateway, "slow");
    let core = &harness.core;
    let sent: Vec<Value> = ["One.", "Two.", "Three."]
        .iter()
        .map(|text| {
            core.queue("slow".into(), (*text).into()).unwrap();
            gateway.called("prompt.submit")
        })
        .collect();
    let messages = harness.conversation("slow").queue.messages;
    let ids: Vec<String> = messages.iter().map(|m| m.id.clone()).collect();

    core.edit_queued("slow".into(), ids[1].clone(), "Two, better.".into())
        .unwrap();
    // The gateway puts an edited message at the end: the ones after it follow.
    for (old, now) in [(&sent[1], "Two, better."), (&sent[2], "Three.")] {
        let call = gateway.called("prompt.replace_queued");
        let admission = format!("adm-{}", text(old, "submission_id"));
        assert_eq!(call["admission_id"], admission.as_str());
        assert_eq!(call["text"], now);
        assert_ne!(call["submission_id"], old["submission_id"]);
    }
    assert_eq!(queued(&harness, "slow"), ["One.", "Two, better.", "Three."]);
    let messages = harness.conversation("slow").queue.messages;
    assert!(messages.iter().map(|m| &m.id).eq(&ids), "the ids stay");

    core.remove_queued("slow".into(), ids[0].clone()).unwrap();
    let cancelled = gateway.called("prompt.cancel");
    let admission = format!("adm-{}", text(&sent[0], "submission_id"));
    assert_eq!(cancelled["admission_id"], admission.as_str());
    assert_eq!(queued(&harness, "slow"), ["Two, better.", "Three."]);
    let lines = ["user: Go.", "replying: First."];
    assert_eq!(transcript(&harness.conversation("slow")), lines);
}

#[test]
fn an_edit_that_the_gateway_refuses_leaves_the_message_as_it_was() {
    let mut state = state("slow");
    state
        .refusals
        .insert("prompt.replace_queued".into(), "admission_conflict".into());
    let gateway = FakeGateway::start(state);
    let harness = mid_turn(&gateway, "slow");
    harness.core.queue("slow".into(), "One.".into()).unwrap();
    let id = harness.conversation("slow").queue.messages[0].id.clone();

    harness
        .core
        .edit_queued("slow".into(), id, "One, better.".into())
        .unwrap();

    wait_for("the old text", || queued(&harness, "slow") == ["One."]);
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
            reply_of(&viewer, &session).ends_with("part20")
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
