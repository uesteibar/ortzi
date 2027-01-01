//! What the gateway backend says when it cannot connect, and what it does when the connection
//! drops and comes back.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::support::fake_gateway::{FakeGateway, State};
use crate::support::recording::Recording;
use crate::support::scene::*;
use crate::support::{Harness, Recorder, transcript};
use ortzi_core::*;
use serde_json::{Value, json};

/// How soon a refusal that waiting cannot change is said.
const AT_ONCE: Duration = Duration::from_secs(3);

fn refused(reason: &str) -> Result<(), OrtziError> {
    Err(OrtziError::Refused {
        reason: reason.to_string(),
    })
}

fn connecting(url: &str, token: &str) -> Arc<OrtziCore> {
    let recorder = Arc::new(Recorder::default());
    let clock = Arc::new(SystemClock);
    let (url, token) = (url.to_string(), token.to_string());
    OrtziCore::gateway_with_timing(recorder, clock, url, token, None, FAST).expect("a core")
}

/// One client for the REST calls: what it holds open outlives the socket that was lost.
#[test]
fn a_new_connection_reads_over_what_the_old_one_left_open() {
    let gateway = FakeGateway::start(State {
        keeps_alive: true,
        ..state("atlas-2")
    });
    let _harness = online(&gateway);
    wait_for_listing(&gateway);
    let state = || gateway.state.lock().unwrap();
    let last = state().dials;

    // Away for a moment, so that no call of the lost connection is still on its way.
    state().down = true;
    gateway.drop_clients();
    wait_for("a try to connect", || state().dials > last);
    std::thread::sleep(Duration::from_millis(100));
    let before = state().rest_over.len();
    state().down = false;
    wait_for("a REST call of the new connection", || {
        state().rest_over.len() > before
    });

    let over = state().rest_over[before];
    assert!(over <= last, "a connection of its own: {over} after {last}");
}

#[test]
fn a_wrong_token_is_said_at_once() {
    let gateway = FakeGateway::start(state("slow"));
    let core = connecting(&gateway.url, "not-the-token");
    let asked = Instant::now();

    let online = core.wait_online(PATIENCE);

    assert_eq!(online, refused("The gateway refused the token"));
    assert!(asked.elapsed() < AT_ONCE);
}

#[test]
fn an_address_that_the_gateway_does_not_accept_is_named_and_the_token_not_blamed() {
    let gateway = FakeGateway::start(crate::support::fake_gateway::State {
        refuses_host: true,
        ..state("slow")
    });
    let core = connecting(&gateway.url, crate::support::fake_gateway::TOKEN);

    let online = core.wait_online(PATIENCE);

    let reason = format!("The gateway does not accept the address {}", gateway.url);
    assert_eq!(online, refused(&reason));
}

fn offline(harness: &Harness) -> bool {
    harness.roster().connection.map(|c| c.state) == Some(ConnectionState::Offline)
}

fn is_online(harness: &Harness) -> bool {
    harness.roster().connection.map(|c| c.state) == Some(ConnectionState::Online)
}

/// Cuts the connection and keeps the gateway away.
fn cut(gateway: &FakeGateway, harness: &Harness) {
    gateway.state.lock().unwrap().down = true;
    gateway.drop_clients();
    wait_for("offline", || offline(harness));
}

fn come_back(gateway: &FakeGateway) {
    gateway.state.lock().unwrap().down = false;
}

fn answer(gateway: &FakeGateway, method: &str, result: Value) {
    let mut state = gateway.state.lock().unwrap();
    state.answers.insert(method.to_string(), result);
}

fn emit(gateway: &FakeGateway, events: &[Value]) {
    for event in events {
        gateway.emit(event);
    }
}

fn reply_of(harness: &Harness, id: &str) -> String {
    let items = harness.conversation(id).items;
    let replies = items.into_iter().filter_map(|item| match item.body {
        ItemBody::Reply { markdown, .. } => Some(markdown),
        _ => None,
    });
    replies.collect::<Vec<_>>().join("\n\n")
}

/// The words `part1` to `partN` of the recorded reply.
fn parts(last: u32) -> String {
    let words: Vec<String> = (1..=last).map(|n| format!("part{n}")).collect();
    words.join(" ")
}

/// The recorded turn of `j-reconnect`: what the first viewer heard until it left, and what the
/// gateway told the second one.
struct Reconnect {
    version: &'static str,
    session: String,
    gateway: FakeGateway,
    first: Recording,
    second: Recording,
}

impl Reconnect {
    /// The core sends the recorded prompt and hears the first five words.
    fn started(version: &'static str) -> (Self, Harness, String) {
        let mut first = Recording::of(version, "j-reconnect");
        let second = Recording::seen_by(version, "j-reconnect", "b");
        let session = first.session.clone();
        let gateway = FakeGateway::start(state(&session));
        let harness = opened(&gateway, &session);
        let asked = first.calls("prompt.submit")[0].clone();
        let text = asked["text"].as_str().unwrap().to_string();
        harness
            .core
            .send(session.clone(), text.clone(), None)
            .unwrap();
        let sent = gateway.called("prompt.submit");
        first.rename(
            asked["submission_id"].as_str().unwrap(),
            sent["submission_id"].as_str().unwrap(),
        );
        emit(&gateway, &first.events(0..first.end()));
        wait_for("five words", || reply_of(&harness, &session) == parts(5));
        let this = Self {
            version,
            session,
            gateway,
            first,
            second,
        };
        (this, harness, format!("user: {text}"))
    }

    /// What the gateway answered the second viewer, as it names the core's own message.
    fn recorded(&self, method: &str, nth: usize) -> Value {
        self.first.renamed(self.second.answers(method)[nth])
    }

    /// The rows of the finished turn.
    fn store(&self) {
        let events = self.second.events(0..self.second.end());
        let complete = events
            .iter()
            .find(|e| e["params"]["type"] == "message.complete")
            .expect("the end of the turn");
        let turn = &complete["params"]["payload"]["persisted_turn"];
        let asked = self.first.calls("prompt.submit")[0];
        let reply = turn["final_assistant_row_id"].as_u64().unwrap() as u32;
        let mut bubble = row(reply - 1, "user", asked["text"].as_str().unwrap());
        let sent = self.first.renamed(&asked["submission_id"]);
        bubble["display_metadata"] = json!({"submission_id": sent});
        let rows = json!([bubble, row(reply, "assistant", &parts(30))]);
        let mut state = self.gateway.state.lock().unwrap();
        state.rows.insert(self.session.clone(), rows);
    }

    /// The conversation reads the same to a core that starts now.
    fn check_against_a_fresh_read(&self, harness: &Harness) {
        self.gateway.state.lock().unwrap().answers.clear();
        let fresh = opened(&self.gateway, &self.session);
        assert_eq!(
            transcript(&harness.conversation(&self.session)),
            transcript(&fresh.conversation(&self.session)),
            "{}",
            self.version
        );
        assert_eq!(reply_of(harness, &self.session), parts(30));
    }
}

#[test]
fn a_connection_that_drops_mid_turn_comes_back_without_a_wrong_transcript() {
    for version in VERSIONS {
        let (run, harness, asked) = Reconnect::started(version);
        let session = run.session.as_str();
        let before = harness.conversation(session).items;

        cut(&run.gateway, &harness);
        assert_eq!(harness.conversation(session).items, before, "{version}");
        assert_eq!(status(&harness, session), None, "{version}");

        // The turn has gone on: the gateway replays what was missed.
        let missed = run.recorded("session.events.since", 0);
        answer(
            &run.gateway,
            "session.resume",
            run.recorded("session.resume", 0),
        );
        answer(&run.gateway, "session.events.since", missed);
        come_back(&run.gateway);
        wait_for("the replay", || reply_of(&harness, session) == parts(15));
        assert!(status(&harness, session).is_some(), "{version}");
        let replay = run.gateway.called("session.events.since");
        let recorded = run.second.calls("session.events.since")[0];
        assert_eq!(replay["last_seen"], recorded["last_seen"], "{version}");
        assert_eq!(
            replay["replay_epoch"], recorded["replay_epoch"],
            "{version}"
        );

        // The reconnect replay is over; later `session.resume` calls (such as `mark_read`) must
        // not keep seeing the canned mid-turn `running: true` answer.
        run.gateway.state.lock().unwrap().answers.clear();
        run.store();
        let live = run.second.events(0..run.second.end());
        emit(
            &run.gateway,
            &run.first.renamed(&json!(live)).as_array().unwrap().clone(),
        );
        let reply = format!("reply: {}", parts(30));
        wait_for_lines(&harness, session, &[&asked, &reply]);
        wait_for("the end", || status(&harness, session).is_none());
        run.check_against_a_fresh_read(&harness);
    }
}

#[test]
fn a_turn_that_ends_while_the_connection_is_gone_is_whole_after_it() {
    for version in VERSIONS {
        let (run, harness, asked) = Reconnect::started(version);
        let session = run.session.as_str();
        cut(&run.gateway, &harness);

        run.store();
        let mut idle = run.recorded("session.resume", 0);
        idle["running"] = json!(false);
        idle["pending"] = json!([]);
        answer(&run.gateway, "session.resume", idle);
        let missed = run.recorded("session.events.since", 1);
        answer(&run.gateway, "session.events.since", missed);
        come_back(&run.gateway);

        let reply = format!("reply: {}", parts(30));
        wait_for_lines(&harness, session, &[&asked, &reply]);
        assert_eq!(status(&harness, session), None, "{version}");
        run.check_against_a_fresh_read(&harness);
    }
}

#[test]
fn a_conversation_that_is_opened_mid_turn_reads_the_reply_from_its_start() {
    for version in VERSIONS {
        let first = Recording::of(version, "j-reconnect");
        let second = Recording::seen_by(version, "j-reconnect", "b");
        let session = first.session.clone();
        let gateway = FakeGateway::start(state(&session));
        // All that was said until the second viewer had joined.
        let mut events: Vec<Value> = first
            .events(0..first.end())
            .into_iter()
            .map(|frame| frame["params"].clone())
            .collect();
        let missed = second.answers("session.events.since")[0]["events"].clone();
        events.extend(missed.as_array().unwrap().clone());
        let mut replay = second.answers("session.events.since")[0].clone();
        replay["events"] = json!(events);
        let resumed = second.answers("session.resume")[0].clone();
        answer(&gateway, "session.resume", resumed);
        answer(&gateway, "session.events.since", replay);

        let harness = opened(&gateway, &session);

        wait_for("the reply so far", || {
            reply_of(&harness, &session) == parts(15)
        });
        assert_eq!(harness.conversation(&session).items.len(), 2, "{version}");
        assert_eq!(gateway.called("session.events.since")["last_seen"], 0);
    }
}

#[test]
fn a_turn_whose_start_was_not_heard_is_replayed_from_its_start() {
    let first = Recording::of("1.0.5", "j-reconnect");
    let second = Recording::seen_by("1.0.5", "j-reconnect", "b");
    let session = first.session.clone();
    let gateway = FakeGateway::start(state(&session));
    let resumed = second.answers("session.resume")[0].clone();
    answer(&gateway, "session.resume", resumed);
    answer(&gateway, "session.events.since", json!({"events": []}));
    let harness = opened(&gateway, &session);
    gateway.called("session.events.since");
    // Words from the middle of the reply: without the ones before them they have no place.
    let live = second.events(0..second.end());
    let delta = live
        .iter()
        .find(|e| e["params"]["type"] == "message.delta")
        .expect("a delta");
    gateway.emit(delta);
    wait_for("the delta", || {
        status(&harness, &session).as_deref() == Some("Writing the reply")
    });

    let mut events: Vec<Value> = first
        .events(0..first.end())
        .into_iter()
        .map(|frame| frame["params"].clone())
        .collect();
    let missed = second.answers("session.events.since")[0]["events"].clone();
    events.extend(missed.as_array().unwrap().clone());
    let mut replay = second.answers("session.events.since")[0].clone();
    replay["events"] = json!(events);
    answer(&gateway, "session.events.since", replay);
    harness.core.open_conversation(session.clone()).unwrap();

    assert_eq!(gateway.called("session.events.since")["last_seen"], 0);
    wait_for("the reply so far", || {
        reply_of(&harness, &session) == parts(15)
    });
}

#[test]
fn a_turn_that_ended_unheard_does_not_stay_open_beside_the_next() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, "slow");
    harness
        .core
        .send("slow".into(), "Go.".into(), None)
        .unwrap();
    let sent = gateway.called("prompt.submit");
    gateway.event(Some("slow"), "message.start", json!({}));
    gateway.event(Some("slow"), "message.delta", json!({"text": "Do"}));
    wait_for_lines(&harness, "slow", &["user: Go.", "replying: Do"]);
    cut(&gateway, &harness);

    // Meanwhile it ended and the next message runs. The replay no longer reaches back.
    let named = |id: u32, text: &str, by: &Value| {
        let mut row = row(id, "user", text);
        row["display_metadata"] = json!({"submission_id": by});
        row
    };
    let rows = json!([
        named(1, "Go.", &sent["submission_id"]),
        row(2, "assistant", "Done."),
        named(3, "Next.", &json!("next")),
    ]);
    let pending = json!([{"admission_id": "adm-next", "input_id": "next", "text": "Next.",
        "status": "started"}]);
    let resumed = json!({"session_id": "slow", "running": true, "pending": pending,
        "execution_generation": 2});
    gateway
        .state
        .lock()
        .unwrap()
        .rows
        .insert("slow".into(), rows);
    answer(&gateway, "session.resume", resumed);
    answer(&gateway, "session.events.since", json!({"events": []}));
    come_back(&gateway);

    wait_for_lines(
        &harness,
        "slow",
        &["user: Go.", "reply: Done.", "user: Next."],
    );
}

#[test]
fn a_catch_up_before_a_message_has_started_does_not_give_it_an_earlier_reply() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, "slow");
    harness
        .core
        .send("slow".into(), "Go.".into(), None)
        .unwrap();
    let sent = gateway.called("prompt.submit");
    let input = sent["submission_id"].as_str().unwrap();
    let pending = json!([{"admission_id": format!("adm-{input}"), "input_id": input,
        "text": "Go.", "status": "queued"}]);
    cut(&gateway, &harness);

    // It waits for its start: all that the replay holds is of the turn before it.
    let resumed = json!({"session_id": "slow", "running": false, "pending": pending,
        "execution_generation": 2});
    let earlier = |kind: &str, payload: Value| {
        json!({"type": kind, "session_id": "slow", "admission_id": "adm-earlier",
            "payload": payload})
    };
    let replay = json!({"events": [
        earlier("message.start", json!({})),
        earlier("message.delta", json!({"text": "Earlier."})),
        earlier("message.complete", json!({"text": "Earlier.", "status": "complete"})),
    ]});
    answer(&gateway, "session.resume", resumed);
    answer(&gateway, "session.events.since", replay);
    come_back(&gateway);
    gateway.called("session.events.since");

    gateway.event(Some("slow"), "message.start", json!({}));
    gateway.event(Some("slow"), "message.delta", json!({"text": "Done."}));

    wait_for_lines(&harness, "slow", &["user: Go.", "replying: Done."]);
}

#[test]
fn a_message_whose_answer_was_lost_is_not_called_unsent_when_the_store_has_it() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, "slow");
    gateway.state.lock().unwrap().unanswered = vec!["prompt.submit".to_string()];
    harness
        .core
        .send("slow".into(), "Go.".into(), None)
        .unwrap();
    let sent = gateway.called("prompt.submit");

    cut(&gateway, &harness);
    let unsent = "user: Go. [not sent: The gateway cannot be reached]";
    wait_for_lines(&harness, "slow", &[unsent]);

    let mut stored = row(1, "user", "Go.");
    stored["display_metadata"] = json!({"submission_id": sent["submission_id"]});
    gateway
        .state
        .lock()
        .unwrap()
        .rows
        .insert("slow".into(), json!([stored]));
    come_back(&gateway);

    wait_for_lines(&harness, "slow", &["user: Go."]);
}

#[test]
fn a_message_that_the_gateway_runs_is_not_called_unsent_when_its_answer_is_lost() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, "slow");
    gateway.state.lock().unwrap().unanswered = vec!["prompt.submit".to_string()];
    harness
        .core
        .send("slow".into(), "Go.".into(), None)
        .unwrap();
    gateway.called("prompt.submit");
    gateway.event(Some("slow"), "message.start", json!({}));
    gateway.event(Some("slow"), "message.delta", json!({"text": "Done"}));
    wait_for_lines(&harness, "slow", &["user: Go.", "replying: Done"]);

    cut(&gateway, &harness);
    come_back(&gateway);
    // Only a turn that still runs is taken up again.
    gateway.called("session.events.since");
    gateway.event(Some("slow"), "message.start", json!({}));
    gateway.event(Some("slow"), "message.delta", json!({"text": "Done."}));

    wait_for_lines(&harness, "slow", &["user: Go.", "replying: Done."]);
    assert!(harness.conversation("slow").composer.turn_running);
}

#[test]
fn a_conversation_opened_while_offline_loads_when_the_gateway_is_back() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = online(&gateway);
    cut(&gateway, &harness);

    harness.core.open_conversation(CHAT.into()).unwrap();
    come_back(&gateway);

    wait_for("online", || is_online(&harness));
    wait_for_lines(
        &harness,
        CHAT,
        &["user: Hello.", "reply: Hi, how can I help?"],
    );
}
