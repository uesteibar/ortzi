//! Each intent against a fake gateway that replays what both gateway versions sent.

use crate::support::fake_gateway::{FakeGateway, NEW_SESSION};
use crate::support::recording::Recording;
use crate::support::scene::*;
use crate::support::{Harness, transcript};
use ortzi_core::{
    ApprovalDecision, Composer, Effort, ItemBody, ModelPrefs, OrtziError, PlaceRef, Request,
};
use serde_json::{Value, json};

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

/// Sends the first recorded prompt and takes the id that the core gave it. Returns what was sent.
fn send_first(gateway: &FakeGateway, harness: &Harness, recording: &mut Recording) -> Value {
    let recorded = recording.calls("prompt.submit")[0].clone();
    harness
        .core
        .send(
            recording.session.clone(),
            text(&recorded, "text").into(),
            None,
        )
        .unwrap();
    let sent = gateway.called("prompt.submit");
    recording.rename(
        text(&recorded, "submission_id"),
        text(&sent, "submission_id"),
    );
    sent
}

/// The connection comes back and the whole transcript is read again, with one more message in it.
/// What the core showed before must still be there, under the same ids.
fn read_again(gateway: &FakeGateway, harness: &Harness, session: &str) {
    let before = harness.conversation(session).items;
    {
        let mut state = gateway.state.lock().unwrap();
        let rows = state.rows.get_mut(session).and_then(Value::as_array_mut);
        rows.expect("stored rows")
            .push(row(9999, "user", "Elsewhere."));
    }
    gateway.drop_clients();
    wait_for("the second read", || {
        harness.conversation(session).items.len() > before.len()
    });
    assert_eq!(harness.conversation(session).items[..before.len()], before);
}

/// The ids of the rows that the recorded end of a turn names, at these places among them.
fn stored_rows<const N: usize>(recording: &Recording, complete: usize, at: [usize; N]) -> [u32; N] {
    let event = recording.events(complete..complete + 1).remove(0);
    let ids = &event["params"]["payload"]["persisted_turn"]["row_ids"];
    at.map(|i| ids[i].as_u64().expect("a row id") as u32)
}

fn needs(harness: &Harness) -> Vec<String> {
    let needs = harness.roster().needs_you;
    needs.into_iter().map(|n| n.conversation_id).collect()
}

fn set_waiting(gateway: &FakeGateway, session: &str, waiting: bool) {
    let mut state = gateway.state.lock().unwrap();
    if waiting {
        let row = json!({"id": session, "session_key": session, "status": "waiting"});
        state.active.insert("alpha".into(), vec![row]);
    } else {
        state.active.remove("alpha");
    }
}

#[test]
fn an_approval_is_answered_and_its_receipt_stays_where_he_gave_it() {
    let answers = [
        (ApprovalDecision::AllowOnce, "once", "Allowed once"),
        (
            ApprovalDecision::AllowSession,
            "session",
            "Allowed in this session",
        ),
        (ApprovalDecision::Deny, "deny", "Denied"),
    ];
    for version in VERSIONS {
        for (decision, choice, receipt) in answers {
            let mut recording = Recording::of(version, "f-approval");
            let session = recording.session.clone();
            let gateway = FakeGateway::start(state(&session));
            let harness = opened(&gateway, &session);
            let sent = send_first(&gateway, &harness, &mut recording);
            let user = format!("user: {}", text(&sent, "text"));

            let answer_at = recording.at("approval.respond", 0);
            set_waiting(&gateway, &session, true);
            emit(&gateway, recording.events(0..answer_at));
            wait_for("the request", || {
                harness.conversation(&session).request.is_some()
            });
            let Some(Request::Approval {
                id,
                title,
                command,
                reason,
                ..
            }) = harness.conversation(&session).request
            else {
                panic!("an approval");
            };
            assert!(title.ends_with("wants to run a command"), "{title}");
            assert_eq!(command, "rm -rf ./ortzi-rig-scratch-once", "{version}");
            assert_eq!(reason, "recursive delete", "{version}");
            assert_eq!(needs(&harness), [session.as_str()], "{version}");

            // What he writes now waits for the turn to end.
            harness
                .core
                .send(session.clone(), "Later.".into(), None)
                .unwrap();
            assert_eq!(queued(&harness, &session), ["Later."], "{version}");
            assert_eq!(gateway.called("prompt.submit")["queued"], true);
            // The recorded turn has no queued message after it, so clear it before finishing.
            let queued_id = harness.conversation(&session).queue.messages[0].id.clone();
            harness
                .core
                .remove_queued(session.clone(), queued_id)
                .unwrap();

            set_waiting(&gateway, &session, false);
            harness
                .core
                .answer_approval(session.clone(), id.clone(), decision)
                .unwrap();
            let receipt = format!("receipt: {receipt}");
            let answered = [user.as_str(), "reply: About to clean.", &receipt];
            assert_eq!(transcript(&harness.conversation(&session)), answered);
            assert!(harness.conversation(&session).request.is_none());
            assert!(needs(&harness).is_empty(), "{version}");
            let call = gateway.called("approval.respond");
            assert_eq!(call["choice"], choice, "{version}");
            assert_eq!(call["prompt_id"], id.as_str(), "{version}");
            assert_eq!(call["execution_generation"], 1, "{version}");

            let complete = recording.event_at("message.complete", 0);
            let [own, about, last] = stored_rows(&recording, complete, [0, 1, 3]);
            // The tool row has no id in a transcript, as the gateway gives it.
            let ran = json!({"role": "tool", "name": "terminal", "tool_call_id": "call-rm",
                "timestamp": THEN - 10.0, "args": {"command": command}});
            let rows = json!([
                his_row(own, &sent),
                row(about, "assistant", "About to clean."),
                ran,
                row(last, "assistant", "Finished."),
            ]);
            store(&gateway, &session, rows);
            emit(&gateway, recording.events(answer_at..complete));
            wait_for("the reply", || {
                transcript(&harness.conversation(&session)).len() == 4
            });
            let ids_during = ids(&harness, &session);
            emit(&gateway, recording.events(complete..recording.end()));
            let after = [
                answered[0],
                answered[1],
                answered[2],
                "worked: 1",
                "reply: Finished.",
            ];
            wait_for_lines(&harness, &session, &after);
            let mut ids_after = ids(&harness, &session);
            ids_after.retain(|id| !id.starts_with("w:"));
            assert_eq!(ids_after, ids_during, "{version}: no jumps");
            wait_for("the end", || status(&harness, &session).is_none());
            read_again(&gateway, &harness, &session);
        }
    }
}

#[test]
fn a_question_is_answered_by_a_choice_or_by_what_he_types() {
    for version in VERSIONS {
        for typed in [false, true] {
            let mut recording = Recording::of(version, "g-question");
            let session = recording.session.clone();
            let gateway = FakeGateway::start(state(&session));
            let harness = opened(&gateway, &session);
            let sent = send_first(&gateway, &harness, &mut recording);
            let user = format!("user: {}", text(&sent, "text"));

            let answer_at = recording.at("clarify.respond", 0);
            set_waiting(&gateway, &session, true);
            emit(&gateway, recording.events(0..answer_at));
            wait_for("the question", || {
                harness.conversation(&session).request.is_some()
            });
            let Some(Request::Question {
                id, title, choices, ..
            }) = harness.conversation(&session).request
            else {
                panic!("a question");
            };
            assert_eq!(title, "Which colour?", "{version}");
            assert_eq!(choices, ["red (Recommended)", "blue"], "{version}");
            assert_eq!(needs(&harness), [session.as_str()], "{version}");

            set_waiting(&gateway, &session, false);
            if typed {
                harness
                    .core
                    .send(session.clone(), "blue".into(), None)
                    .unwrap();
            } else {
                harness
                    .core
                    .answer_question(session.clone(), id.clone(), "blue".into())
                    .unwrap();
            }
            let answered = [user.as_str(), "receipt: Answered: blue"];
            assert_eq!(transcript(&harness.conversation(&session)), answered);
            assert!(harness.conversation(&session).request.is_none());
            let call = gateway.called("clarify.respond");
            assert_eq!(call["answer"], "blue", "{version}");
            assert_eq!(call["prompt_id"], id.as_str(), "{version}");
            assert_eq!(call["execution_generation"], 1, "{version}");

            let complete = recording.event_at("message.complete", 0);
            let [own, last] = stored_rows(&recording, complete, [0, 3]);
            let rows = json!([
                his_row(own, &sent),
                row(last, "assistant", "Thanks. Stored."),
            ]);
            store(&gateway, &session, rows);
            emit(&gateway, recording.events(answer_at..recording.end()));
            let after = [answered[0], answered[1], "reply: Thanks. Stored."];
            wait_for_lines(&harness, &session, &after);
            wait_for("the end", || status(&harness, &session).is_none());
        }
    }
}

#[test]
fn a_request_that_is_settled_goes_and_does_not_come_back() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = mid_turn(&gateway, "slow");
    let prompt = json!({"kind": "approval", "prompt_id": "p1", "command": "rm x"});
    let ask = || gateway.event(Some("slow"), "approval.request", prompt.clone());
    let waiting = || harness.conversation("slow").request.is_some();

    // Another client answers it: no receipt here.
    ask();
    wait_for("the request", waiting);
    gateway.event(Some("slow"), "approval.settled", json!({"prompt_id": "p1"}));
    wait_for("no request", || !waiting());
    let before = ["user: Go.", "replying: First."];
    assert_eq!(transcript(&harness.conversation("slow")), before);

    // A listing that is older than his answer still has it.
    let prompt = json!({"kind": "approval", "prompt_id": "p2", "command": "rm y"});
    set_waiting(&gateway, "slow", true);
    gateway.event(Some("slow"), "approval.request", prompt.clone());
    wait_for("the request", waiting);
    harness
        .core
        .answer_approval("slow".into(), "p2".into(), ApprovalDecision::AllowOnce)
        .unwrap();
    {
        let mut state = gateway.state.lock().unwrap();
        let waits = json!({"id": "slow", "status": "waiting"});
        state.active.insert("alpha".into(), vec![waits]);
        state.prompts = vec![prompt];
        state.sessions[1]["title"] = json!("Renamed");
    }
    gateway.event(None, "sessions.changed", json!({}));
    wait_for("the new listing", || {
        format!("{:?}", harness.roster()).contains("Renamed")
    });
    assert!(!waiting());
}

#[test]
fn a_request_asked_while_a_listing_is_read_is_not_taken_away_by_it() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = mid_turn(&gateway, "slow");
    let waiting = || harness.conversation("slow").request.is_some();
    let statuses = || "session.active_list".to_string();

    // A listing and a poll ask for the statuses while the turn still works.
    {
        let mut state = gateway.state.lock().unwrap();
        state.sessions[1]["title"] = json!("Renamed");
        state.holding.push(statuses());
    }
    gateway.event(None, "sessions.changed", json!({}));
    // The listing asks each of the three bots at once, and the poll its first one.
    wait_for("both answers held", || {
        gateway.state.lock().unwrap().held.len() == 4
    });
    let prompt = json!({"kind": "approval", "prompt_id": "p1", "command": "rm x"});
    gateway.event(Some("slow"), "approval.request", prompt);
    wait_for("the request", waiting);

    // The old listing arrives. The next one, which the request asks for, waits at its start.
    gateway.release();
    let next = "profiles.list".to_string();
    gateway.state.lock().unwrap().holding.push(next);
    wait_for("the old listing", || {
        format!("{:?}", harness.roster()).contains("Renamed")
    });
    assert!(waiting());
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
        let sent = send_first(&gateway, &harness, &mut recording);
        let user = format!("user: {}", text(&sent, "text"));
        let steer = text(recording.calls("session.steer")[0], "text").to_string();
        let steered = format!("steer: {steer}");

        // The gateway says what it had said when he steered: a tool is running.
        let at = recording.at("session.steer", 0);
        emit(&gateway, recording.events(0..at));
        wait_for("the tool", || {
            status(&harness, &session).as_deref() == Some("sleep 4 && echo rig-tool-finished")
        });
        harness
            .core
            .send(session.clone(), steer.clone(), None)
            .unwrap();

        let at_once = [user.as_str(), "reply: Running the tool first.", &steered];
        assert_eq!(transcript(&harness.conversation(&session)), at_once);
        let sent = gateway.called("session.redirect");
        assert_eq!(sent["text"], steer.as_str(), "{version}");
        assert_eq!(sent["execution_generation"], 1, "{version}");

        // The reply goes on below the steer, and the status line stays at the tail.
        let complete = recording.event_at("message.complete", 0);
        emit(&gateway, recording.events(at..complete));
        let replying = format!("replying: {STEER_REPLY}");
        let during = [at_once[0], at_once[1], at_once[2], replying.as_str()];
        wait_for_lines(&harness, &session, &during);
        assert!(status(&harness, &session).is_some(), "{version}");
        let ids_during = said_ids(&harness, &session);

        store(&gateway, &session, recording.renamed(&recording.rows));
        emit(&gateway, recording.events(complete..recording.end()));
        let reply = format!("reply: {STEER_REPLY}");
        let after = [
            at_once[0],
            at_once[1],
            at_once[2],
            "worked: 1",
            reply.as_str(),
        ];
        wait_for_lines(&harness, &session, &after);
        wait_for("the end", || status(&harness, &session).is_none());
        let ids_after = said_ids(&harness, &session);
        assert_eq!(ids_after, ids_during, "{version}: no jumps");

        let fresh = opened(&gateway, &session);
        assert_eq!(
            transcript(&fresh.conversation(&session)),
            after,
            "{version}"
        );
        read_again(&gateway, &harness, &session);
    }
}

#[test]
fn a_draft_made_before_the_models_are_listed_can_be_sent() {
    let mut state = state("slow");
    state.holding.push("model.options".into());
    let gateway = FakeGateway::start(state);
    let harness = online(&gateway);
    let place = PlaceRef {
        bot_id: "alpha".into(),
        project_id: None,
    };
    let model_id = harness.core.draft(place.clone()).unwrap().composer.model_id;

    let id = harness
        .core
        .create_session(place, "Go.".into(), Some(model_id), None, None);

    id.expect("the model of its own draft is not refused");
    // No model is named, so the bot takes its own.
    assert_eq!(gateway.called("session.create").get("model"), None);
}

#[test]
fn a_draft_and_an_open_conversation_learn_the_models_that_are_listed_later() {
    let mut state = state("slow");
    state.holding.push("model.options".into());
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, "slow");
    wait_for("the models asked for", || {
        !gateway.state.lock().unwrap().held.is_empty()
    });
    let place = PlaceRef {
        bot_id: "alpha".into(),
        project_id: None,
    };
    let draft = || harness.core.draft(place.clone()).unwrap().composer;
    assert_eq!(draft().model_id, "");
    let pushed = harness.roster_pushes();

    gateway.release();

    // A draft is not pushed: the shell asks for it again when a roster arrives.
    wait_for("a roster", || harness.roster_pushes() > pushed);
    assert_eq!(draft().model_id, "custom/fake-model");
    assert_eq!(draft().model_name, "fake-model");
    let open = harness.caught_up("slow").composer;
    assert_eq!(open.model_id, "custom/fake-model");
    assert_eq!(open.model_name, "fake-model");
}

#[test]
fn a_turn_that_waits_for_him_shows_no_status_line() {
    let approval = json!({"kind": "approval", "prompt_id": "p1", "command": "rm x"});
    let question = json!({"kind": "clarify", "prompt_id": "p2", "question": "Which one?"});
    for (kind, prompt) in [("approval", approval), ("clarify", question)] {
        let gateway = FakeGateway::start(state("slow"));
        let harness = mid_turn(&gateway, "slow");
        let prompt_id = prompt["prompt_id"].clone();

        gateway.event(Some("slow"), &format!("{kind}.request"), prompt);
        wait_for("the request", || {
            harness.conversation("slow").request.is_some()
        });

        let waiting = harness.conversation("slow");
        assert_eq!(waiting.status, None, "{kind}");
        assert!(waiting.composer.turn_running, "the turn still runs: {kind}");
        assert_eq!(harness.caught_up("slow"), waiting, "{kind}");

        let settled = json!({"prompt_id": prompt_id});
        gateway.event(Some("slow"), &format!("{kind}.settled"), settled);
        wait_for("the status line again", || {
            status(&harness, "slow").is_some()
        });
        harness.caught_up("slow");
    }
}

#[test]
fn a_steer_with_no_tool_call_after_it_keeps_the_reply_above_it() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = mid_turn(&gateway, "slow");
    harness
        .core
        .send("slow".into(), "Also this.".into(), None)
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
    let ids_during = ids(&harness, "slow");

    // Without a tool call before it, the gateway stores it as a message like any other. This
    // device knows that it was a steer, and his bubble stays as it was.
    let mut rows = json!([
        row(1, "user", "Go."),
        row(2, "assistant", "First."),
        row(3, "user", "Also this."),
        row(4, "assistant", "Second."),
    ]);
    let sent = ids_during[0].trim_start_matches("u:");
    rows[0]["display_metadata"] = json!({"submission_id": sent});
    store(&gateway, "slow", rows);
    say(
        "message.complete",
        json!({"text": "Second.", "status": "complete",
            "persisted_turn": {"final_assistant_row_id": 4}}),
    );

    let after = [lines[0], lines[1], lines[2], "reply: Second."];
    wait_for_lines(&harness, "slow", &after);
    assert_eq!(ids(&harness, "slow"), ids_during);
}

#[test]
fn a_steer_that_the_gateway_names_is_known_in_its_row_by_that_name() {
    let mut state = state("slow");
    state.answers.insert(
        "session.redirect".into(),
        json!({"status": "redirected", "submission_id": "named-by-the-gateway"}),
    );
    let gateway = FakeGateway::start(state);
    let harness = mid_turn(&gateway, "slow");
    harness
        .core
        .send("slow".into(), "Also this.".into(), None)
        .unwrap();
    let say = |kind, payload| gateway.event(Some("slow"), kind, payload);
    say(
        "message.interim",
        json!({"text": "", "turn_id": "t1", "segment": 0}),
    );
    let delta = json!({"text": "Second.", "turn_id": "t1", "segment": 1, "offset": 0});
    say("message.delta", delta);
    let lines = [
        "user: Go.",
        "reply: First.",
        "steer: Also this.",
        "replying: Second.",
    ];
    wait_for_lines(&harness, "slow", &lines);
    let ids_during = ids(&harness, "slow");

    // The row has a submission id and nothing that says it was a steer.
    let mut rows = json!([
        row(1, "user", "Go."),
        row(2, "assistant", "First."),
        row(3, "user", "Also this."),
        row(4, "assistant", "Second."),
    ]);
    let sent = ids_during[0].trim_start_matches("u:");
    rows[0]["display_metadata"] = json!({"submission_id": sent});
    rows[2]["display_metadata"] = json!({"submission_id": "named-by-the-gateway"});
    store(&gateway, "slow", rows);
    say(
        "message.complete",
        json!({"text": "Second.", "status": "complete",
            "persisted_turn": {"final_assistant_row_id": 4}}),
    );

    let after = [lines[0], lines[1], lines[2], "reply: Second."];
    wait_for_lines(&harness, "slow", &after);
    assert_eq!(ids(&harness, "slow"), ids_during);
}

/// A gateway that has nothing to redirect at the moment keeps the text for the next step.
#[test]
fn a_steer_between_two_steps_of_the_turn_waits_for_the_next_one() {
    let mut state = state("slow");
    let refused = json!({"status": "rejected"});
    state.answers.insert("session.redirect".into(), refused);
    let gateway = FakeGateway::start(state);
    let harness = mid_turn(&gateway, "slow");

    harness
        .core
        .send("slow".into(), "Also this.".into(), None)
        .unwrap();

    let sent = gateway.called("session.steer");
    assert_eq!(sent["text"], "Also this.");
    assert_eq!(sent["execution_generation"], 1);
    assert_eq!(gateway.calls("prompt.submit"), 0);
    let lines = ["user: Go.", "reply: First.", "steer: Also this."];
    wait_for_lines(&harness, "slow", &lines);
}

/// He steers a reply that is being written, and then the command that the bot runs for it.
#[test]
fn a_steer_is_read_at_once_and_the_order_is_that_of_the_stored_rows() {
    for version in VERSIONS {
        let mut recording = Recording::of(version, "l-redirect");
        let session = recording.session.clone();
        let mut state = state(&session);
        let answer = recording.answers("session.redirect")[0].clone();
        state.answers.insert("session.redirect".into(), answer);
        let gateway = FakeGateway::start(state);
        let harness = opened(&gateway, &session);
        let sent = send_first(&gateway, &harness, &mut recording);
        let user = format!("user: {}", text(&sent, "text"));
        let said = |nth: usize| text(recording.calls("session.redirect")[nth], "text").to_string();
        let steers = [said(0), said(1)];
        let send = |words: &String| {
            let sent = harness.core.send(session.clone(), words.clone(), None);
            sent.unwrap();
        };

        let first = recording.at("session.redirect", 0);
        emit(&gateway, recording.events(0..first));
        wait_for("the reply", || {
            reply_of(&harness, &session).ends_with("part4")
        });
        send(&steers[0]);
        gateway.called("session.redirect");
        // The bot runs a command for it.
        let second = recording.at("session.redirect", 1);
        emit(&gateway, recording.events(first..second));
        let above = format!("steer: {}", steers[0]);
        let mut lines = vec![user, "reply: part1 part2 part3 part4".into(), above];
        lines.push("reply: Now a tool.".into());
        let shown = |lines: &[String]| {
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            wait_for_lines(&harness, &session, &lines);
        };
        shown(&lines);
        let answer = recording.answers("session.redirect")[1].clone();
        let mut now = gateway.state.lock().unwrap();
        now.answers.insert("session.redirect".into(), answer);
        drop(now);
        send(&steers[1]);

        let complete = recording.event_at("message.complete", 0);
        emit(&gateway, recording.events(second..complete));
        lines.push(format!("steer: {}", steers[1]));
        lines.push("replying: The end.".into());
        shown(&lines);
        let ids_during = said_ids(&harness, &session);

        store(&gateway, &session, recording.renamed(&recording.rows));
        emit(&gateway, recording.events(complete..recording.end()));
        // One line for the turn, whatever he said in it.
        lines[5] = "worked: 1".into();
        lines.push("reply: The end.".into());
        shown(&lines);
        let ids_after = said_ids(&harness, &session);
        assert_eq!(ids_after, ids_during, "{version}: no jumps");
        read_again(&gateway, &harness, &session);
    }
}

/// The gateway stores what the bot read together as one message.
#[test]
fn two_steers_that_the_bot_read_together_are_not_called_unsent() {
    // What the gateway puts between them: after a command, and after a reply that they ended.
    for between in ["\n", "\n\n[Additional user correction]\n"] {
        let gateway = FakeGateway::start(state("slow"));
        let harness = mid_turn(&gateway, "slow");
        for words in ["Also this.", "And that."] {
            let sent = harness.core.send("slow".into(), words.into(), None);
            sent.unwrap();
        }
        let say = |kind, payload| gateway.event(Some("slow"), kind, payload);
        let delta = json!({"text": "Second.", "turn_id": "t1", "segment": 1, "offset": 0});
        say("message.delta", delta);
        let mut lines = vec![
            "user: Go.",
            "reply: First.",
            "steer: Also this.",
            "steer: And that.",
            "replying: Second.",
        ];
        wait_for_lines(&harness, "slow", &lines);
        let ids_during = ids(&harness, "slow");

        let mut rows = json!([
            row(1, "user", "Go."),
            row(2, "assistant", "First."),
            row(3, "user", &format!("Also this.{between}And that.")),
            row(4, "assistant", "Second."),
        ]);
        let sent = ids_during[0].trim_start_matches("u:");
        rows[0]["display_metadata"] = json!({"submission_id": sent});
        store(&gateway, "slow", rows);
        say(
            "message.complete",
            json!({"text": "Second.", "status": "complete",
                "persisted_turn": {"final_assistant_row_id": 4}}),
        );

        lines.splice(2.., ["steer: Also this.\nAnd that.", "reply: Second."]);
        wait_for_lines(&harness, "slow", &lines);
        // The reply below them stays the same item.
        assert_eq!(ids(&harness, "slow").last(), ids_during.last());
    }
}

#[test]
fn a_steer_that_the_gateway_hands_back_is_sent_as_a_message_of_its_own() {
    let mut state = state("slow");
    let refused = json!({"status": "rejected", "delivered": false});
    for method in ["session.redirect", "session.steer"] {
        state.answers.insert(method.into(), refused.clone());
    }
    let gateway = FakeGateway::start(state);
    let harness = mid_turn(&gateway, "slow");

    harness
        .core
        .send("slow".into(), "Also this.".into(), None)
        .unwrap();

    assert_eq!(gateway.called("prompt.submit")["text"], "Also this.");
    let lines = ["user: Go.", "replying: First.", "user: Also this."];
    wait_for_lines(&harness, "slow", &lines);
}

#[test]
fn a_steer_that_is_too_late_is_sent_as_a_message_of_its_own() {
    let mut state = state("slow");
    state
        .refusals
        .insert("session.redirect".into(), "stale_generation".into());
    let gateway = FakeGateway::start(state);
    let harness = mid_turn(&gateway, "slow");

    harness
        .core
        .send("slow".into(), "Also this.".into(), None)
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
        .insert("session.redirect".into(), "nothing_to_steer".into());
    let gateway = FakeGateway::start(state);
    let harness = mid_turn(&gateway, "slow");

    harness
        .core
        .send("slow".into(), "Also this.".into(), None)
        .unwrap();

    let lines = [
        "user: Go.",
        "reply: First.",
        "steer: Also this. [not sent: Hermes refused it (nothing_to_steer)]",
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
        let sent = send_first(&gateway, &harness, &mut recording);
        let recorded = recording.calls("prompt.submit")[1].clone();
        let next = text(&recorded, "text").to_string();
        let user = format!("user: {}", text(&sent, "text"));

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
        let said = ["reply: Working.", "replying: First done."];
        wait_for_lines(&harness, &session, &[&user, said[0], said[1]]);
        assert_eq!(queued(&harness, &session), [next.as_str()], "{version}");

        // The gateway takes it: it is his bubble, and its turn runs.
        let started = recording.event_at("message.start", 1) + 1;
        emit(&gateway, recording.events(complete..started));
        let bubble = format!("user: {next}");
        let first = [
            user.as_str(),
            "reply: Working.",
            "worked: 1",
            "reply: First done.",
        ];
        wait_for_lines(&harness, &session, &[&first[..], &[&bubble]].concat());
        assert_eq!(queued(&harness, &session), [""; 0], "{version}");
        assert!(status(&harness, &session).is_some(), "{version}");

        store(&gateway, &session, recording.renamed(&recording.rows));
        emit(&gateway, recording.events(started..recording.end()));
        let after = [&first[..], &[&bubble, "reply: Second done."]].concat();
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

/// The user row of a message that the core sent.
fn his_row(id: u32, sent: &Value) -> Value {
    let mut his = row(id, "user", text(sent, "text"));
    his["display_metadata"] = json!({"submission_id": sent["submission_id"]});
    his
}

#[test]
fn a_stop_keeps_what_was_said_and_holds_the_queue_until_he_resumes_it() {
    for version in VERSIONS {
        let mut recording = Recording::of(version, "e-held-queue");
        let session = recording.session.clone();
        let gateway = FakeGateway::start(state(&session));
        let harness = opened(&gateway, &session);
        let first = recording.calls("prompt.submit")[0].clone();
        harness
            .core
            .send(session.clone(), text(&first, "text").into(), None)
            .unwrap();
        let first_sent = gateway.called("prompt.submit");
        recording.rename(
            text(&first, "submission_id"),
            text(&first_sent, "submission_id"),
        );
        let user = format!("user: {}", text(&first, "text"));

        let second = recording.calls("prompt.submit")[1].clone();
        let next = text(&second, "text").to_string();
        let queue_at = recording.at("prompt.submit", 1);
        emit(&gateway, recording.events(0..queue_at));
        let command = "sleep 30 && echo rig-tool-finished";
        wait_for("the tool", || {
            status(&harness, &session).as_deref() == Some(command)
        });
        harness.core.queue(session.clone(), next.clone()).unwrap();
        let second_sent = gateway.called("prompt.submit");
        recording.rename(
            text(&second, "submission_id"),
            text(&second_sent, "submission_id"),
        );
        let stop_at = recording.at("session.interrupt", 0);

        harness.core.stop(session.clone()).unwrap();

        let said = "reply: Working for a long time.";
        let stopped = [user.as_str(), said, "worked: 1"];
        assert_eq!(transcript(&harness.conversation(&session)), stopped);
        assert_eq!(status(&harness, &session), None, "{version}");
        assert!(harness.conversation(&session).queue.held, "{version}");
        // What the gateway said before it had the stop arrives only now, and some more text.
        let mut late = recording
            .events(0..queue_at)
            .into_iter()
            .rfind(|e| e["params"]["type"] == "message.delta")
            .unwrap();
        late["params"]["payload"]["text"] = json!(" More.");
        late["params"]["payload"]["offset"] = json!("Working for a long time.".len());
        emit(&gateway, recording.events(queue_at..stop_at));
        gateway.emit(&late);
        wait_for_lines(
            &harness,
            &session,
            &[
                user.as_str(),
                "reply: Working for a long time. More.",
                "worked: 1",
            ],
        );
        assert_eq!(status(&harness, &session), None, "{version}");
        assert!(harness.conversation(&session).queue.held, "{version}");
        let call = gateway.called("session.interrupt");
        assert_eq!(call["hold_queue"], true, "{version}");
        assert_eq!(call["execution_generation"], 1, "{version}");
        let ids_stopped = ids(&harness, &session);

        let started = recording.events(0..queue_at).into_iter();
        let mut started = started.filter(|e| e["params"]["type"] == "tool.start");
        let call = started.next().expect("the command");
        let call_id = text(&call["params"]["payload"], "tool_call_id").to_string();
        // The gateway ends the turn. It notes in a row of its own that the turn did not end well.
        let mut note = row(3, "assistant", "This turn did not complete.");
        note["display_kind"] = json!("failed_turn");
        let mut rows = vec![
            his_row(1, &first_sent),
            // Not quite what streamed, so that the test sees that the rows are in.
            row(2, "assistant", "Working for a long time. Stored."),
            ran(&call_id, "terminal", &json!({ "command": command })),
            note,
        ];
        store(&gateway, &session, json!(rows));
        let resume_at = recording.at("prompt.resume_queue", 0);
        emit(&gateway, recording.events(stop_at..resume_at));
        let said = "reply: Working for a long time. Stored.";
        let stopped = [user.as_str(), said, "worked: 1"];
        wait_for_lines(&harness, &session, &stopped);
        assert_eq!(status(&harness, &session), None, "{version}");
        assert_eq!(queued(&harness, &session), [next.as_str()], "{version}");
        assert!(harness.conversation(&session).queue.held, "{version}");
        assert_eq!(ids(&harness, &session), ids_stopped, "{version}: no jumps");
        // A mark after the last word of the gateway about the stop, to know that all is read.
        gateway.event(Some(&session), "tool.start", json!({ "name": "terminal" }));
        wait_for("the mark", || status(&harness, &session).is_some());

        harness.core.resume_queue(session.clone()).unwrap();
        gateway.called("prompt.resume_queue");
        assert!(!harness.conversation(&session).queue.held, "{version}");

        rows.push(his_row(4, &second_sent));
        rows.push(row(5, "assistant", "Second done."));
        store(&gateway, &session, json!(rows));
        emit(&gateway, recording.events(resume_at..recording.end()));
        let bubble = format!("user: {next}");
        let after = [
            user.as_str(),
            said,
            "worked: 1",
            &bubble,
            "reply: Second done.",
        ];
        wait_for_lines(&harness, &session, &after);
        wait_for("the end", || status(&harness, &session).is_none());
        assert_eq!(queued(&harness, &session), [""; 0], "{version}");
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
    // A call that names no profile goes to the default one, which has no such message.
    assert_eq!(cancelled["profile"], sent[0]["profile"]);
    assert!(cancelled["profile"].is_string());
    assert_eq!(queued(&harness, "slow"), ["Two, better.", "Three."]);
    let lines = ["user: Go.", "replying: First."];
    assert_eq!(transcript(&harness.conversation("slow")), lines);
}

/// The gateway ends each message that leaves the queue unrun with a completion of its own: how
/// it went, and no status.
#[test]
fn a_removed_message_does_not_end_the_turn_that_runs() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = mid_turn(&gateway, "slow");
    let core = &harness.core;
    let runs = |call: &str, command: &str| {
        let args = json!({"command": command});
        let tool = json!({"name": "terminal", "tool_call_id": call, "args": args});
        gateway.event(Some("slow"), "tool.start", tool.clone());
        gateway.event(Some("slow"), "tool.complete", tool);
    };
    runs("c1", "make");
    core.queue("slow".into(), "Never.".into()).unwrap();
    let sent = gateway.called("prompt.submit");
    let id = harness.conversation("slow").queue.messages[0].id.clone();

    core.remove_queued("slow".into(), id).unwrap();
    gateway.called("prompt.cancel");
    let admission = format!("adm-{}", text(&sent, "submission_id"));
    let end = json!({"text": "", "content": "", "admission_id": admission,
        "outcome": "cancelled"});
    gateway.event(Some("slow"), "message.complete", end);
    runs("c2", "make test");

    wait_for("the next step", || {
        let line = harness.conversation("slow").status;
        line.is_some_and(|line| line.steps.len() == 2)
    });
    let lines = ["user: Go.", "replying: First."];
    assert_eq!(transcript(&harness.conversation("slow")), lines);
}

/// What the gateway says of a session where nothing runs, with the messages that wait.
fn idle(gateway: &FakeGateway, waiting: &[(&str, &str)]) {
    let pending: Vec<Value> = waiting
        .iter()
        .map(|(admission, input)| {
            json!({"admission_id": admission, "input_id": input, "text": "Go.",
                "status": "queued"})
        })
        .collect();
    let info = json!({"running": false, "queue_held": false, "pending": pending});
    gateway.event(Some("slow"), "session.info", info);
}

/// A message leaves the queue unrun: refused by the gateway, or removed by another device.
fn cancelled(gateway: &FakeGateway, admission: &str) {
    let end = json!({"text": "", "content": "", "admission_id": admission,
        "outcome": "cancelled"});
    gateway.event(Some("slow"), "message.complete", end);
}

/// The same frames as when another device removes his message while it waits.
#[test]
fn a_message_that_the_gateway_refuses_before_its_turn_leaves_no_status_line() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, "slow");
    harness
        .core
        .send("slow".into(), "Go.".into(), None)
        .unwrap();
    let sent = gateway.called("prompt.submit");
    let input = text(&sent, "submission_id");
    let admission = format!("adm-{input}");
    idle(&gateway, &[(&admission, input)]);
    assert!(status(&harness, "slow").is_some());

    idle(&gateway, &[]);
    cancelled(&gateway, &admission);

    wait_for("no status line", || status(&harness, "slow").is_none());
    assert_eq!(transcript(&harness.conversation("slow")), ["user: Go."]);
}

#[test]
fn a_message_of_another_device_removed_before_its_turn_does_not_end_the_wait_for_his() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, "slow");
    harness
        .core
        .send("slow".into(), "Go.".into(), None)
        .unwrap();
    let sent = gateway.called("prompt.submit");
    let input = text(&sent, "submission_id");
    let admission = format!("adm-{input}");
    idle(&gateway, &[(&admission, input), ("a2", "other")]);

    idle(&gateway, &[(&admission, input)]);
    cancelled(&gateway, "a2");
    gateway.event(Some("slow"), "message.start", json!({"turn_id": "t1"}));
    let delta = json!({"text": "First.", "turn_id": "t1", "segment": 0, "offset": 0});
    gateway.event(Some("slow"), "message.delta", delta);

    wait_for_lines(&harness, "slow", &["user: Go.", "replying: First."]);
    assert!(status(&harness, "slow").is_some());
}

#[test]
fn another_devices_message_removed_while_nothing_runs_leaves_no_status_line() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, "slow");
    harness
        .core
        .send("slow".into(), "Go.".into(), None)
        .unwrap();
    let sent = gateway.called("prompt.submit");
    gateway.event(Some("slow"), "message.start", json!({"turn_id": "t1"}));
    let waiting = json!({"admission_id": "a2", "input_id": "other", "text": "Also this.",
        "status": "queued"});
    let info = json!({"running": true, "queue_held": false, "pending": [waiting]});
    gateway.event(Some("slow"), "session.info", info);
    // The turn ends with its rows, so that the line that stays is about what waits.
    let rows = json!([his_row(1, &sent), row(2, "assistant", "First.")]);
    gateway
        .state
        .lock()
        .unwrap()
        .rows
        .insert("slow".into(), rows);
    let persisted = json!({"user_row_id": 1, "final_assistant_row_id": 2,
        "submission_id": sent["submission_id"]});
    let end = json!({"text": "First.", "status": "complete", "usage": {"total": 1},
        "persisted_turn": persisted});
    gateway.event(Some("slow"), "message.complete", end);
    idle(&gateway, &[("a2", "other")]);
    wait_for_lines(&harness, "slow", &["user: Go.", "reply: First."]);
    assert!(status(&harness, "slow").is_some());

    idle(&gateway, &[]);
    cancelled(&gateway, "a2");

    wait_for("no message and no status line", || {
        let conversation = harness.conversation("slow");
        conversation.queue.messages.is_empty() && conversation.status.is_none()
    });
}

#[test]
fn a_message_removed_while_its_edit_is_refused_is_still_taken_out_of_the_gateway() {
    let mut state = state("slow");
    let edit = "prompt.replace_queued";
    state
        .refusals
        .insert(edit.into(), "admission_conflict".into());
    state.holding.push(edit.into());
    let gateway = FakeGateway::start(state);
    let harness = mid_turn(&gateway, "slow");
    let core = &harness.core;
    core.queue("slow".into(), "One.".into()).unwrap();
    let sent = gateway.called("prompt.submit");
    let id = harness.conversation("slow").queue.messages[0].id.clone();

    core.edit_queued("slow".into(), id.clone(), "One, better.".into())
        .unwrap();
    gateway.called(edit);
    core.remove_queued("slow".into(), id).unwrap();
    gateway.release();

    // The gateway still holds the message as it was: that one must not run.
    let cancelled = gateway.called("prompt.cancel");
    let admission = format!("adm-{}", text(&sent, "submission_id"));
    assert_eq!(cancelled["admission_id"], admission.as_str());
    assert!(queued(&harness, "slow").is_empty());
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
        wait_for("the whole reply", || {
            reply_of(&viewer, &session).ends_with("part20")
        });
        let live = format!("replying: {STEER_REPLY}");
        wait_for_lines(
            &viewer,
            &session,
            &[&asked, "reply: Running the tool first.", &live],
        );
        assert_eq!(viewer.conversation(&session).items.len(), 3, "{version}");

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
            &[
                &asked,
                "reply: Running the tool first.",
                &steer,
                "worked: 1",
                &reply,
            ],
        );
    }
}

const OTHER: &str = "custom/other-model";

fn composer(harness: &Harness, id: &str) -> Composer {
    harness.conversation(id).composer
}

/// An open conversation on a gateway whose models are known.
fn choosing(gateway: &FakeGateway) -> Harness {
    let harness = opened(gateway, "slow");
    wait_for("the models", || {
        !harness
            .core
            .models(String::new(), None, None, false, None)
            .groups
            .is_empty()
    });
    harness
}

#[test]
fn the_model_and_the_effort_of_a_conversation_change_on_the_gateway() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = choosing(&gateway);
    let draft = harness.core.draft(atlas()).unwrap().composer;
    assert_eq!(draft.model_id, "custom/fake-model");
    let info = |payload| gateway.event(Some("slow"), "session.info", payload);
    let hold = "session.mutate".to_string();
    gateway.state.lock().unwrap().holding.push(hold);

    harness.core.set_model("slow".into(), OTHER.into()).unwrap();

    let chosen = composer(&harness, "slow");
    assert_eq!(
        (chosen.model_id.as_str(), chosen.model_name.as_str()),
        (OTHER, "other-model")
    );
    let sent = gateway.called("session.mutate");
    assert_eq!(sent["operation"], "model");
    assert_eq!(
        sent["payload"],
        json!({"model": "other-model", "provider": "custom", "reasoning": "high"})
    );
    assert_eq!(sent["expected_revision"], 1);

    harness.core.set_effort("slow".into(), Effort::Low).unwrap();
    // What the gateway says before it has answered does not undo his choice.
    info(json!({"model": "fake-model", "provider": "custom"}));
    gateway.release();
    let sent = gateway.called("session.mutate");
    assert_eq!(sent["operation"], "reasoning");
    assert_eq!(sent["payload"], json!({"effort": "low"}));

    // What is new after that shows.
    gateway.called("session.resume");
    info(json!({"reasoning_effort": "medium"}));
    wait_for("the new effort", || {
        composer(&harness, "slow").effort == Effort::Medium
    });
    assert_eq!(composer(&harness, "slow").model_id, OTHER);
}

#[test]
fn a_choice_made_during_a_turn_goes_again_when_the_turn_ends() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = choosing(&gateway);
    let info = |payload| gateway.event(Some("slow"), "session.info", payload);
    info(json!({"running": true, "reasoning_effort": "medium"}));
    wait_for("the turn", || {
        composer(&harness, "slow").effort == Effort::Medium
    });

    harness.core.set_effort("slow".into(), Effort::Low).unwrap();
    gateway.called("session.mutate");
    info(json!({"running": false}));

    assert_eq!(
        gateway.called("session.mutate")["payload"],
        json!({"effort": "low"})
    );
}

#[test]
fn a_change_at_a_passed_revision_is_sent_at_the_present_one() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = choosing(&gateway);
    gateway.state.lock().unwrap().revision = Some(7);

    harness.core.set_effort("slow".into(), Effort::Low).unwrap();

    assert_eq!(gateway.called("session.mutate")["expected_revision"], 1);
    let again = gateway.called("session.mutate");
    assert_eq!(again["expected_revision"], 7);
    assert_eq!(again["expected_generation"], 9);
}

#[test]
fn a_change_that_the_gateway_refuses_is_taken_back() {
    let mut held = state("slow");
    let info = json!({"model": "fake-model", "provider": "custom", "reasoning_effort": "medium"});
    let resumed = json!({"session_id": "slow", "revision": 1, "execution_generation": 1,
                         "info": info});
    held.answers.insert("session.resume".into(), resumed);
    let gateway = FakeGateway::start(held);
    let harness = choosing(&gateway);
    gateway
        .state
        .lock()
        .unwrap()
        .refusals
        .insert("session.mutate".into(), "not_allowed".into());
    wait_for("the effort of the session", || {
        composer(&harness, "slow").effort == Effort::Medium
    });
    let prefs = ModelPrefs {
        kept: None,
        efforts: [(OTHER.to_string(), Effort::Low)].into(),
    };
    harness.core.set_model_prefs(prefs).unwrap();

    harness.core.set_model("slow".into(), OTHER.into()).unwrap();

    // Neither the model nor the effort that it would have brought.
    wait_for("the model and the effort that it has", || {
        let now = composer(&harness, "slow");
        now.model_id == "custom/fake-model" && now.effort == Effort::Medium
    });
}

fn atlas() -> PlaceRef {
    PlaceRef {
        bot_id: "alpha".into(),
        project_id: Some("p-atlas".into()),
    }
}

/// Two routes with one name, and a model for each thing that the gateway says about its levels.
fn levels_state() -> crate::support::fake_gateway::State {
    let mut state = state("slow");
    let options = json!({
        "providers": [
            {"slug": "custom", "name": "Custom",
             "models": ["fake-model", "declared", "plain", "keeps-going", "unsaid"],
             "capabilities": {
                 "fake-model": {"reasoning": true, "can_disable_reasoning": true},
                 "declared": {"reasoning": true, "reasoning_efforts": ["high", "low"],
                              "can_disable_reasoning": false},
                 "plain": {"reasoning": false},
                 "keeps-going": {"reasoning": true, "persistent_reasoning": true},
             }},
            {"slug": "custom:second", "name": "Custom", "models": ["far-model"]},
        ],
        "model": "fake-model",
        "provider": "custom",
    });
    state.answers.insert("model.options".into(), options);
    state
}

#[test]
fn each_model_offers_the_levels_that_the_gateway_says() {
    use Effort::*;
    let gateway = FakeGateway::start(levels_state());
    let harness = choosing(&gateway);

    // `None` is a level here.
    let list = harness.core.models(
        String::new(),
        Option::None,
        Option::None,
        true,
        Option::None,
    );

    let groups: Vec<_> = list.groups.iter().map(|g| g.id.as_str()).collect();
    assert_eq!(groups, ["custom", "custom:second"]);
    let offered = |name: &str| {
        let models = list.groups.iter().flat_map(|g| &g.models);
        let model = models.into_iter().find(|m| m.name == name).unwrap();
        model.efforts.clone()
    };
    let without_persistent = [None, Minimal, Low, Medium, High, Xhigh, Max, Ultra];
    assert_eq!(offered("fake-model"), without_persistent);
    // What it declares, from least to most. It cannot turn thinking off.
    assert_eq!(offered("declared"), [Low, High]);
    assert_eq!(offered("plain"), []);
    assert_eq!(offered("keeps-going"), Effort::ALL);
    // Nothing is said about these.
    assert_eq!(offered("unsaid"), Effort::ALL);
    assert_eq!(offered("far-model"), Effort::ALL);
}

#[test]
fn a_level_that_the_model_does_not_offer_is_refused_before_the_gateway() {
    let gateway = FakeGateway::start(levels_state());
    let harness = choosing(&gateway);
    harness
        .core
        .set_model("slow".into(), "custom/declared".into())
        .unwrap();
    gateway.called("session.mutate");

    let refused = harness.core.set_effort("slow".into(), Effort::Max);
    let made = harness.core.create_session(
        atlas(),
        "Go.".into(),
        Some("custom/declared".into()),
        Some(Effort::Max),
        Option::None,
    );

    let reason = "declared does not offer max effort".to_string();
    assert_eq!(
        refused,
        Err(OrtziError::Refused {
            reason: reason.clone()
        })
    );
    assert_eq!(made, Err(OrtziError::Refused { reason }));
    assert_eq!(gateway.calls("session.create"), 0);
    harness.core.set_effort("slow".into(), Effort::Low).unwrap();
    let sent = gateway.called("session.mutate");
    assert_eq!(sent["payload"], json!({"effort": "low"}));
}

#[test]
fn a_level_beyond_high_is_set_and_shown() {
    let gateway = FakeGateway::start(levels_state());
    let harness = choosing(&gateway);

    harness
        .core
        .set_effort("slow".into(), Effort::Xhigh)
        .unwrap();

    assert_eq!(
        gateway.called("session.mutate")["payload"],
        json!({"effort": "xhigh"})
    );
    let info = json!({"reasoning_effort": "max"});
    gateway.event(Some("slow"), "session.info", info);
    wait_for("the effort that the session has", || {
        composer(&harness, "slow").effort == Effort::Max
    });
}

/// The sessions of a project, in the order of the roster.
fn in_atlas(harness: &Harness) -> Vec<String> {
    let bots = harness.roster().bots;
    let alpha = bots.into_iter().find(|b| b.id == "alpha").expect("alpha");
    let atlas = alpha
        .projects
        .into_iter()
        .find(|p| p.id.as_deref() == Some("p-atlas"))
        .expect("the project");
    atlas
        .sessions
        .into_iter()
        .map(|s| s.conversation_id)
        .collect()
}

#[test]
fn a_new_session_starts_in_its_folder_with_his_first_message_and_shows_first() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = online(&gateway);

    let id = harness
        .core
        .create_session(atlas(), "Start it.".into(), None, None, None)
        .unwrap();

    assert_eq!(id, NEW_SESSION);
    let created = gateway.called("session.create");
    assert_eq!(created["profile"], "alpha");
    assert_eq!(created["cwd"], "/work/Atlas");
    assert_eq!(created["cwd_explicit"], true);
    let sent = gateway.called("prompt.submit");
    assert_eq!(sent["session_id"], NEW_SESSION);
    assert_eq!(sent["text"], "Start it.");
    assert_eq!(transcript(&harness.conversation(&id)), ["user: Start it."]);
    assert!(status(&harness, &id).is_some(), "it works");
    assert_eq!(in_atlas(&harness)[0], id);

    let say = |kind, payload| gateway.event(Some(NEW_SESSION), kind, payload);
    say("message.start", json!({"turn_id": "t1"}));
    let delta = json!({"text": "Started.", "turn_id": "t1", "segment": 0, "offset": 0});
    say("message.delta", delta);
    wait_for_lines(&harness, &id, &["user: Start it.", "replying: Started."]);
}

#[test]
fn a_session_that_the_gateway_does_not_make_is_refused_and_leaves_nothing() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = online(&gateway);
    let before = in_atlas(&harness);
    gateway
        .state
        .lock()
        .unwrap()
        .refusals
        .insert("session.create".into(), "no_room".into());

    let made = harness
        .core
        .create_session(atlas(), "Start it.".into(), None, None, None);

    assert!(made.is_err());
    assert_eq!(in_atlas(&harness), before);
}

#[test]
fn a_session_that_the_gateway_is_slow_to_make_still_gets_his_first_message() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = online(&gateway);
    gateway.state.lock().unwrap().holding = vec!["session.create".into()];
    let core = &harness.core;

    let id = std::thread::scope(|scope| {
        let made =
            scope.spawn(move || core.create_session(atlas(), "Start it.".into(), None, None, None));
        gateway.called("session.create");
        // Other gateway work completes while `session.create` is still in flight.
        wait_for_listing(&gateway);
        gateway.release();
        made.join().unwrap()
    })
    .expect("the session");

    assert_eq!(id, NEW_SESSION);
    let sent = gateway.called("prompt.submit");
    assert_eq!(sent["session_id"], NEW_SESSION);
    assert_eq!(sent["text"], "Start it.");
    assert_eq!(transcript(&harness.conversation(&id)), ["user: Start it."]);
}

fn set_archived(gateway: &FakeGateway, id: &str, archived: bool) {
    let mut state = gateway.state.lock().unwrap();
    let session = state.sessions.iter_mut().find(|s| s["id"] == id);
    session.expect("a session")["archived"] = archived.into();
}

#[test]
fn a_session_is_archived_on_the_gateway_and_restore_puts_it_back() {
    let gateway = FakeGateway::start(state("slow"));
    set_archived(&gateway, "atlas-2", true);
    let harness = online(&gateway);
    assert!(harness.session("alpha", "atlas-2").is_none());
    let more = harness.core.search("Draw the atlas".into()).more;
    assert_eq!(more[0].reason, "Archived");

    harness.core.restore("atlas-2".into()).unwrap();
    let restore = gateway.called("session.mutate");
    assert_eq!(restore["session_id"], "atlas-2");
    assert_eq!(restore["operation"], "archive");
    assert_eq!(restore["payload"], json!({"archived": false}));
    set_archived(&gateway, "atlas-2", false);
    wait_for("its project", || {
        harness.session("alpha", "atlas-2").is_some()
    });

    harness.core.archive("atlas-1".into()).unwrap();
    let archive = gateway.called("session.mutate");
    assert_eq!(archive["session_id"], "atlas-1");
    assert_eq!(archive["payload"], json!({"archived": true}));
    assert!(harness.session("alpha", "atlas-1").is_none());
    set_archived(&gateway, "atlas-1", true);
    gateway.event(Some("slow"), "session.info", json!({"running": false}));
    wait_for_listing(&gateway);
    assert!(harness.session("alpha", "atlas-1").is_none());
}

#[test]
fn an_archive_that_the_gateway_refuses_is_taken_back() {
    let gateway = FakeGateway::start(state("slow"));
    gateway
        .state
        .lock()
        .unwrap()
        .refusals
        .insert("session.mutate".into(), "not_allowed".into());
    let harness = online(&gateway);

    harness.core.archive("atlas-1".into()).unwrap();

    gateway.called("session.mutate");
    wait_for("the session again", || {
        harness.session("alpha", "atlas-1").is_some()
    });
}
