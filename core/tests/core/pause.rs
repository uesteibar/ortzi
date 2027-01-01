//! A pause: the app is not in front of him.

use std::thread::sleep;
use std::time::Duration;

use ortzi_core::*;
use serde_json::json;

use crate::support::Harness;
use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;

const ATLAS: &str = "atlas-1";
/// Long enough for what is under way to finish, and for many ticks and polls after it.
const QUIET: Duration = Duration::from_millis(300);
const NOTHING: [&str; 0] = [];

/// The calls of both kinds that arrived since the last look.
fn calls(gateway: &FakeGateway) -> Vec<String> {
    let arrived = gateway.arrived().into_iter();
    let mut calls: Vec<String> = arrived.map(|(method, _)| method).collect();
    calls.append(&mut gateway.state.lock().unwrap().seen);
    calls
}

fn dials(gateway: &FakeGateway) -> u32 {
    gateway.state.lock().unwrap().dials
}

fn down(gateway: &FakeGateway, down: bool) {
    gateway.state.lock().unwrap().down = down;
}

fn connection(harness: &Harness) -> Option<ConnectionState> {
    harness.roster().connection.map(|c| c.state)
}

/// Pauses, and waits until what was under way has finished.
fn pause(gateway: &FakeGateway, harness: &Harness) {
    harness.core.pause();
    sleep(QUIET);
    calls(gateway);
}

/// A conversation is open, all that follows from that is done, and the core is paused.
fn paused(gateway: &FakeGateway) -> Harness {
    let harness = opened(gateway, ATLAS);
    wait_for_listing(gateway);
    pause(gateway, &harness);
    harness
}

/// His turn is under way, and the core is paused.
fn paused_mid_turn(gateway: &FakeGateway) -> Harness {
    let harness = mid_turn(gateway, ATLAS);
    wait_for_listing(gateway);
    pause(gateway, &harness);
    harness
}

/// The turn goes on to its end, and leaves a sub-agent at work.
fn the_turn_ends(gateway: &FakeGateway) {
    let say = |kind, payload| gateway.event(Some(ATLAS), kind, payload);
    let delta = json!({"text": " Last.", "turn_id": "t1", "segment": 0, "offset": 6});
    say("message.delta", delta);
    say("subagent.start", json!({"subagent_id": "sub-1"}));
    let end = json!({"text": "First. Last.", "turn_id": "t1", "status": "complete"});
    say("message.complete", end);
}

/// Waits until the reply reads as it ended.
fn wait_for_the_end(harness: &Harness) {
    wait_for("the end of the reply", || {
        let lines = crate::support::transcript(&harness.conversation(ATLAS));
        lines.iter().any(|line| line.ends_with("First. Last."))
    });
}

#[test]
fn a_paused_core_makes_no_call_and_its_events_still_apply() {
    let gateway = FakeGateway::start(state("atlas-2"));
    let harness = paused_mid_turn(&gateway);

    gateway.event(None, "sessions.changed", json!({}));
    gateway.event(None, "projects.changed", json!({}));
    the_turn_ends(&gateway);
    wait_for_the_end(&harness);
    harness.core.wake();
    sleep(QUIET);

    assert_eq!(calls(&gateway), NOTHING);
}

#[test]
fn resume_lists_the_roster_once_and_reads_what_was_left() {
    let gateway = FakeGateway::start(state("atlas-2"));
    let harness = paused_mid_turn(&gateway);
    gateway.event(None, "sessions.changed", json!({}));
    the_turn_ends(&gateway);
    wait_for_the_end(&harness);
    sleep(QUIET);
    calls(&gateway);

    harness.core.resume();

    let mut since = Vec::new();
    wait_for("the listing, the read and the mark", || {
        since.extend(calls(&gateway));
        listings_in(&since) > 0
            && since.iter().any(|call| call == "session.transcript")
            && since.iter().any(|call| call == "session.mutate")
    });
    sleep(QUIET);
    since.extend(calls(&gateway));
    assert_eq!(listings_in(&since), 1, "{since:#?}");
}

fn listings_in(calls: &[String]) -> usize {
    let listing = |call: &&String| call.starts_with("get /api/profiles/sessions");
    calls.iter().filter(listing).count()
}

#[test]
fn a_loss_while_paused_dials_only_on_resume() {
    let gateway = FakeGateway::start(state("atlas-2"));
    let harness = paused(&gateway);
    let before = dials(&gateway);

    gateway.drop_clients();
    wait_for("the loss", || {
        connection(&harness) == Some(ConnectionState::Returning)
    });
    harness.core.wake();
    sleep(QUIET);
    assert_eq!(dials(&gateway), before);
    // No timer runs: it is not called offline while nobody looks.
    assert_eq!(connection(&harness), Some(ConnectionState::Returning));

    harness.core.resume();
    harness.core.wait_online(PATIENCE).expect("online again");
}

#[test]
fn a_pause_ends_the_tries_to_connect() {
    let gateway = FakeGateway::start(state("atlas-2"));
    let harness = online(&gateway);
    down(&gateway, true);
    gateway.drop_clients();
    let lost = dials(&gateway);
    wait_for("a try", || dials(&gateway) > lost);

    pause(&gateway, &harness);
    let before = dials(&gateway);
    sleep(QUIET);
    assert_eq!(dials(&gateway), before);

    down(&gateway, false);
    harness.core.resume();
    harness.core.wait_online(PATIENCE).expect("online again");
}

#[test]
fn what_he_sends_while_paused_goes_out() {
    let gateway = FakeGateway::start(state("atlas-2"));
    let harness = paused(&gateway);

    harness.core.send(ATLAS.into(), "Go.".into(), None).unwrap();

    assert_eq!(gateway.called("prompt.submit")["text"], "Go.");
}

#[test]
fn what_he_sends_while_paused_and_cut_off_connects_and_goes_out() {
    let gateway = FakeGateway::start(state("atlas-2"));
    let harness = paused(&gateway);
    gateway.drop_clients();
    wait_for("the loss", || {
        connection(&harness) == Some(ConnectionState::Returning)
    });

    harness.core.send(ATLAS.into(), "Go.".into(), None).unwrap();

    assert_eq!(gateway.called("prompt.submit")["text"], "Go.");
    // The connection that it made brings no poll and no listing with it.
    sleep(QUIET);
    calls(&gateway);
    sleep(QUIET);
    assert_eq!(calls(&gateway), NOTHING);
}
