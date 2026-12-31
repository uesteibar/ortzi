//! The first roster of a start comes before the gateway has said what works and what the bot
//! chats say. The rest of the listing follows it.

use std::sync::Arc;
use std::time::Duration;

use crate::support::Harness;
use crate::support::fake_gateway::{FakeGateway, State};
use crate::support::scene::*;
use ortzi_core::*;
use serde_json::{Value, json};

/// The call that says what works, one per bot.
const STATUSES: &str = "session.active_list";
/// The call that reads the rows of a conversation.
const PAGES: &str = "session.transcript";
const ATTACH: &str = "session.resume";
const PROFILES: &str = "profiles.list";
/// The session that waits for him.
const ASKED: &str = "atlas-1";
/// What the chat of alpha says at the gateway's profile list, and in its rows.
const STORED: &str = "Hi.";
const LAST_ROW: &str = "Hi, how can I help?";
const BOTS: usize = 3;
const BOT_CHATS: usize = 2;

fn waits(state: &mut State, ids: &[&str]) {
    let rows: Vec<Value> = ids
        .iter()
        .map(|id| json!({"id": id, "session_key": id, "status": "waiting"}))
        .collect();
    state.active.insert("alpha".into(), rows);
    state.prompts = vec![json!({"kind": "clarify", "prompt_id": "q1", "question": "Which index?"})];
}

/// A gateway with a session that waits for him.
fn waiting() -> FakeGateway {
    let mut state = state("slow");
    waits(&mut state, &[ASKED]);
    FakeGateway::start(state)
}

fn hold(gateway: &FakeGateway, method: &str) {
    gateway.state.lock().unwrap().holding.push(method.into());
}

fn held(gateway: &FakeGateway, answers: usize) {
    wait_for("the answers held back", || {
        gateway.state.lock().unwrap().held.len() == answers
    });
}

fn needs_him(harness: &Harness) -> Vec<String> {
    let needs_you = harness.roster().needs_you.into_iter();
    needs_you.map(|row| row.conversation_id).collect()
}

fn preview(harness: &Harness, bot: &str) -> String {
    harness.bot(bot).chat.preview
}

/// Waits for what only the whole listing brings.
fn wait_for_the_rest(harness: &Harness) {
    wait_for("the request", || needs_him(harness) == [ASKED]);
    wait_for("the preview", || preview(harness, "alpha") == LAST_ROW);
}

fn bot_ids(roster: &Roster) -> Vec<String> {
    roster.bots.iter().map(|bot| bot.id.clone()).collect()
}

/// What he can change of a session: its title, its pin and whether it is archived.
fn sessions(harness: &Harness) -> Vec<(String, String, bool, bool)> {
    let projects = harness.bot("alpha").projects.into_iter();
    let mut rows: Vec<_> = projects
        .flat_map(|project| project.sessions)
        .map(|s| (s.conversation_id, s.title, s.pin.pinned, s.archive.archived))
        .collect();
    rows.sort();
    rows
}

fn is_online(harness: &Harness) -> bool {
    harness.roster().connection.map(|c| c.state) == Some(ConnectionState::Online)
}

/// A core that shows the first roster, whole or not.
fn shown(gateway: &FakeGateway) -> Harness {
    let harness = connect(gateway);
    wait_for("the first roster", || is_online(&harness));
    harness
}

#[test]
fn one_who_asks_once_waits_for_the_whole_roster() {
    let gateway = waiting();
    hold(&gateway, STATUSES);
    let harness = shown(&gateway);

    let early = harness.core.wait_online(Duration::from_millis(200));
    gateway.release();
    harness.core.wait_online(PATIENCE).expect("online");

    assert!(early.is_err(), "{early:?}");
    assert_eq!(needs_him(&harness), [ASKED]);
    assert_eq!(preview(&harness, "alpha"), LAST_ROW);
}

#[test]
fn the_roster_shows_while_the_gateway_says_what_works() {
    let gateway = waiting();
    hold(&gateway, STATUSES);

    let harness = shown(&gateway);

    let first = harness.roster();
    assert_eq!(bot_ids(&first), ["alpha", "beta", "default"]);
    let projects: Vec<String> = harness
        .bot("alpha")
        .projects
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert_eq!(projects[..2], ["Atlas".to_string(), "Borealis".to_string()]);
    assert_eq!(harness.session("alpha", ASKED).unwrap().mark, Mark::None);
    assert!(first.needs_you.is_empty());
    assert_eq!(preview(&harness, "alpha"), STORED);
    // He can open a chat and write.
    open(&harness, "atlas-2");
    harness
        .core
        .send("atlas-2".into(), "Go on.".into(), None)
        .unwrap();
    gateway.called("prompt.submit");

    gateway.release();

    wait_for_the_rest(&harness);
    assert_eq!(bot_ids(&harness.roster()), bot_ids(&first));
    assert!(!harness.bot("alpha").chat.unread);
}

#[test]
fn the_first_listing_starts_with_the_connection() {
    let gateway = waiting();
    // No tick comes after the one at the start, which is before the connection.
    let timing = GatewayTiming {
        tick: Duration::from_secs(600),
        ..FAST
    };

    let harness = connect_with(&gateway, Arc::new(SystemClock), timing);

    harness.core.wait_online(PATIENCE).expect("online");
}

#[test]
fn the_profiles_and_the_sessions_are_asked_at_once() {
    let gateway = waiting();
    hold(&gateway, PROFILES);

    let _harness = connect(&gateway);

    wait_for("the sessions asked", || listings(&gateway) > 0);
}

#[test]
fn every_bot_is_asked_what_works_at_once() {
    let gateway = waiting();
    hold(&gateway, STATUSES);

    let _harness = connect(&gateway);

    held(&gateway, BOTS);
}

#[test]
fn the_waiting_sessions_are_attached_at_once() {
    let mut state = state("slow");
    waits(&mut state, &[ASKED, "atlas-2"]);
    let gateway = FakeGateway::start(state);
    hold(&gateway, ATTACH);

    let _harness = connect(&gateway);

    held(&gateway, 2);
}

#[test]
fn the_bot_chats_are_read_at_once() {
    let gateway = waiting();
    hold(&gateway, PAGES);

    let _harness = connect(&gateway);

    held(&gateway, BOT_CHATS);
}

#[test]
fn what_a_failed_listing_owes_comes_with_the_next_one() {
    let mut state = state("slow");
    waits(&mut state, &[ASKED]);
    // The gateway saves a reply a moment after the activity time that it lists.
    let mut said = row(3, "assistant", "The report is ready.");
    said["timestamp"] = json!(THEN + 0.7);
    state
        .rows
        .get_mut(CHAT)
        .unwrap()
        .as_array_mut()
        .unwrap()
        .push(said);
    // A chat with no activity time is owed its rows too.
    let chat = &mut state.profiles[1]["canonical_session"];
    chat.as_object_mut().unwrap().remove("last_active");
    let beta = json!([row(4, "user", "Ping."), row(5, "assistant", "Pong.")]);
    state.rows.insert("chat-beta".into(), beta);
    state.refusals.insert(STATUSES.into(), "not now".into());
    let gateway = FakeGateway::start(state);

    let harness = shown(&gateway);
    wait_for("another listing", || listings(&gateway) > 1);
    assert_eq!(preview(&harness, "alpha"), STORED);
    assert!(!harness.bot("alpha").chat.unread);
    gateway.state.lock().unwrap().refusals.clear();

    wait_for("the request", || needs_him(&harness) == [ASKED]);
    wait_for("the rows", || {
        preview(&harness, "alpha") == "The report is ready." && preview(&harness, "beta") == "Pong."
    });
    assert!(!harness.bot("alpha").chat.unread);
    assert!(!harness.bot("beta").chat.unread);
}

#[test]
fn a_turn_that_begins_between_the_parts_keeps_its_status_line() {
    let gateway = waiting();
    hold(&gateway, STATUSES);
    let harness = shown(&gateway);
    open(&harness, "atlas-2");
    // The gateway has answered that nothing works, and the answer is on its way.
    held(&gateway, BOTS);
    run_a_turn(&gateway, &harness, "atlas-2");

    gateway.release();

    wait_for_the_rest(&harness);
    assert!(status(&harness, "atlas-2").is_some());
    let lines = ["user: Go.", "replying: First."];
    wait_for_lines(&harness, "atlas-2", &lines);
}

#[test]
fn a_request_that_comes_between_the_parts_stays() {
    let gateway = FakeGateway::start(state("slow"));
    hold(&gateway, STATUSES);
    let harness = shown(&gateway);
    open(&harness, "atlas-2");
    held(&gateway, BOTS);
    let prompt = json!({"kind": "approval", "prompt_id": "p1", "command": "rm x"});
    gateway.event(Some("atlas-2"), "approval.request", prompt);
    wait_for("the request", || needs_him(&harness) == ["atlas-2"]);

    // The old answers, which know of no request.
    gateway.let_go(false);

    wait_for("the preview", || preview(&harness, "alpha") == LAST_ROW);
    assert_eq!(needs_him(&harness), ["atlas-2"]);
}

#[test]
fn what_he_changes_between_the_parts_stays() {
    let gateway = waiting();
    hold(&gateway, STATUSES);
    let harness = shown(&gateway);
    held(&gateway, BOTS);
    harness
        .core
        .rename_session(ASKED.into(), "Mine".into())
        .unwrap();
    harness
        .core
        .set_session_pinned("borealis-1".into(), true)
        .unwrap();
    harness.core.archive("atlas-2".into()).unwrap();
    let changed = sessions(&harness);

    gateway.release();

    wait_for_the_rest(&harness);
    assert_eq!(sessions(&harness), changed);
}

#[test]
fn a_chat_that_he_reads_between_the_parts_stays_read_with_its_rows() {
    let mut state = state("slow");
    waits(&mut state, &[ASKED]);
    let session = &mut state.sessions[2];
    session["unread"] = true.into();
    session["last_read_at"] = (THEN - 1000.0).into();
    let talk = json!([row(1, "user", "Go."), row(2, "assistant", "Done.")]);
    state.rows.insert("atlas-2".into(), talk);
    let gateway = FakeGateway::start(state);
    hold(&gateway, STATUSES);
    let harness = shown(&gateway);
    // The gateway's mark is there with the first roster.
    assert!(harness.session("alpha", "atlas-2").unwrap().unread);
    open(&harness, "atlas-2");
    open(&harness, CHAT);
    harness.core.close_conversation("atlas-2".into()).unwrap();
    harness.core.close_conversation(CHAT.into()).unwrap();
    let rows = ids(&harness, CHAT);

    gateway.release();

    wait_for("the request", || needs_him(&harness) == [ASKED]);
    assert!(!harness.session("alpha", "atlas-2").unwrap().unread);
    assert!(!harness.bot("alpha").chat.unread);
    assert_eq!(ids(&harness, CHAT), rows);
}

#[test]
fn what_he_read_between_the_parts_is_not_unread_later() {
    let mut state = state("slow");
    waits(&mut state, &[ASKED]);
    // The gateway saves a reply a moment after the activity time that it lists.
    let talk = json!([row(1, "user", "Go."), row(2, "assistant", "Done.")]);
    state.rows.insert("atlas-2".into(), talk);
    let gateway = FakeGateway::start(state);
    hold(&gateway, STATUSES);
    let harness = shown(&gateway);
    open(&harness, "atlas-2");
    harness.core.close_conversation("atlas-2".into()).unwrap();
    gateway.release();
    wait_for("the request", || needs_him(&harness) == [ASKED]);

    // The activity time catches up with the reply that he read.
    let retitle = |title: &str| {
        let mut state = gateway.state.lock().unwrap();
        state.sessions[2]["last_active"] = json!(THEN - 10.0);
        state.sessions[2]["title"] = json!(title);
        drop(state);
        gateway.event(None, "sessions.changed", json!({}));
        wait_for("the title", || {
            harness.session("alpha", "atlas-2").unwrap().title == title
        });
    };
    gateway.calls(PAGES);
    retitle("Caught up");
    gateway.called(PAGES);
    // The listing after that one is in only once those rows are.
    retitle("Again");

    assert!(!harness.session("alpha", "atlas-2").unwrap().unread);
}

#[test]
fn a_reconnect_brings_the_listing_in_one_piece() {
    let gateway = waiting();
    // No poll, which asks what works too.
    let timing = GatewayTiming {
        poll: Duration::from_secs(600),
        ..FAST
    };
    let harness = connect_with(&gateway, Arc::new(SystemClock), timing);
    harness.core.wait_online(PATIENCE).expect("online");
    wait_for_the_rest(&harness);
    gateway
        .state
        .lock()
        .unwrap()
        .sessions
        .push(session("fresh", "alpha", "New here", 0.5));
    hold(&gateway, STATUSES);

    gateway.drop_clients();

    held(&gateway, BOTS);
    wait_for("online", || is_online(&harness));
    assert_eq!(needs_him(&harness), [ASKED]);
    assert!(harness.session("alpha", "fresh").is_none());
    gateway.release();
    wait_for("the new session", || {
        harness.session("alpha", "fresh").is_some()
    });
    assert_eq!(needs_him(&harness), [ASKED]);
}

#[test]
fn a_link_lost_between_the_parts_keeps_the_roster_and_brings_the_rest() {
    let gateway = waiting();
    hold(&gateway, STATUSES);
    let harness = shown(&gateway);
    held(&gateway, BOTS);
    gateway.state.lock().unwrap().held.clear();

    gateway.drop_clients();

    held(&gateway, BOTS);
    assert_eq!(bot_ids(&harness.roster()), ["alpha", "beta", "default"]);
    gateway.release();
    wait_for_the_rest(&harness);
    assert!(!harness.bot("alpha").chat.unread);
}

#[test]
fn the_first_roster_of_a_lost_link_is_not_taken() {
    let gateway = waiting();
    hold(&gateway, crate::support::fake_gateway::LISTING);
    let harness = connect(&gateway);
    wait_for("the first listing of the sessions", || {
        listings(&gateway) == 1
    });
    {
        let mut state = gateway.state.lock().unwrap();
        // The next connection has a new title and is not answered about its bots yet.
        state.holding = vec![PROFILES.into()];
        state.sessions[0]["title"] = json!("Renamed");
    }
    gateway.drop_clients();
    held(&gateway, 1);

    // The sessions of the old connection, as they were before, arrive now.
    gateway.state.lock().unwrap().releases += 1;
    std::thread::sleep(Duration::from_millis(300));
    gateway.release();

    wait_for("online", || is_online(&harness));
    wait_for_the_rest(&harness);
    for roster in harness.rosters() {
        assert!(
            !format!("{roster:?}").contains("Slow talk"),
            "an old title showed"
        );
    }
}
