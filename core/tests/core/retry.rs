//! "Retry" where the connection says offline: what a press does, and when there is none to make.

use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::returning::{UNREACHABLE, get, is, lose, online_with, sent, set};
use crate::support::fake_gateway::{FakeGateway, PASSWORD, State, USERNAME};
use crate::support::scene::*;
use crate::support::{Harness, Recorder};
use ortzi_core::*;

const SLOW: &str = "slow";
/// Long enough to press, send and look while it is on.
const GAP: Duration = Duration::from_millis(600);
const TIMED: GatewayTiming = GatewayTiming { gap: GAP, ..FAST };
/// Longer than any test waits.
const NEVER: Duration = Duration::from_secs(600);

type Strip = (ConnectionState, Option<String>, Option<Retry>);

fn strip(connection: Connection) -> Strip {
    (connection.state, connection.message, connection.retry)
}

fn says(harness: &Harness) -> Strip {
    strip(harness.roster().connection.expect("a connection"))
}

fn offline(reason: &str) -> Strip {
    let reason = Some(reason.to_string());
    (ConnectionState::Offline, reason, Some(Retry::Offered))
}

fn trying() -> Strip {
    (ConnectionState::Returning, None, Some(Retry::Trying))
}

/// What the rosters said of the connection after the first `before` of them.
fn since(harness: &Harness, before: usize) -> Vec<Strip> {
    let all = harness.connections().into_iter();
    all.skip(before).map(strip).collect()
}

/// A press, and how many things had been said of the connection before it.
fn press(harness: &Harness) -> usize {
    let before = harness.connections().len();
    harness.core.retry_connection();
    before
}

/// A loss that has run out: offline, with the gateway down.
fn offline_with(gateway: &FakeGateway, timing: GatewayTiming) -> Harness {
    let harness = online_with(gateway, timing);
    open(&harness, SLOW);
    lose(gateway, &harness);
    wait_for("offline", || is(&harness, ConnectionState::Offline));
    harness
}

/// A start without a kept roster, against a gateway that is down.
fn started_down(gateway: &FakeGateway, timing: GatewayTiming) -> Harness {
    set(gateway, |state| state.down = true);
    let harness = connect_with(gateway, Arc::new(SystemClock), timing);
    wait_for("offline", || is(&harness, ConnectionState::Offline));
    harness
}

#[test]
fn a_press_says_connecting_for_a_gap_and_then_offline_with_the_reason() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = offline_with(&gateway, TIMED);
    assert_eq!(says(&harness), offline(UNREACHABLE));

    let pressed = Instant::now();
    let before = press(&harness);
    wait_for("offline again", || since(&harness, before).len() >= 2);

    // The tries fail at once, and that ends it no sooner.
    assert!(pressed.elapsed() >= GAP);
    assert_eq!(since(&harness, before), [trying(), offline(UNREACHABLE)]);
}

#[test]
fn a_press_tries_the_gateway_at_once() {
    let gateway = FakeGateway::start(state(SLOW));
    let timing = GatewayTiming {
        first_retry: NEVER,
        longest_retry: NEVER,
        ..TIMED
    };
    let harness = offline_with(&gateway, timing);
    set(&gateway, |state| state.down = false);

    let before = press(&harness);

    wait_for("online", || is(&harness, ConnectionState::Online));
    let online = (ConnectionState::Online, None, None);
    assert_eq!(since(&harness, before), [trying(), online]);
}

#[test]
fn a_try_that_hangs_ends_offline_when_the_gap_is_over() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = offline_with(&gateway, TIMED);
    set(&gateway, |state| {
        state.hole = true;
        state.down = false;
    });

    let before = press(&harness);

    wait_for("offline again", || since(&harness, before).len() >= 2);
    assert_eq!(since(&harness, before), [trying(), offline(UNREACHABLE)]);
}

#[test]
fn what_he_sends_after_a_press_waits_and_goes_out_in_order() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = offline_with(&gateway, TIMED);
    gateway.calls("");

    press(&harness);
    wait_for("the press", || says(&harness) == trying());
    let core = &harness.core;
    core.send(CHAT.into(), "First.".into(), None).expect("one");
    core.send(CHAT.into(), "Second.".into(), None).expect("two");
    set(&gateway, |state| state.down = false);

    let mut arrived = Vec::new();
    wait_for("both", || {
        arrived.extend(sent(&gateway));
        arrived.len() >= 2
    });
    // The first starts a turn, which the second one steers.
    assert_eq!(
        arrived,
        ["prompt.submit: First.", "session.redirect: Second."]
    );
}

#[test]
fn what_he_sends_after_a_press_fails_when_no_gateway_came() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = offline_with(&gateway, TIMED);

    press(&harness);
    wait_for("the press", || says(&harness) == trying());
    harness
        .core
        .send(SLOW.into(), "Go.".into(), None)
        .expect("it waits");

    wait_for("told", || {
        let lines = crate::support::transcript(&harness.conversation(SLOW));
        lines.iter().any(|line| line.contains("[not sent"))
    });
    assert_eq!(says(&harness), offline(UNREACHABLE));
}

#[test]
fn a_second_press_does_not_start_the_wait_again() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = offline_with(&gateway, TIMED);

    let before = press(&harness);
    wait_for("the press", || since(&harness, before).len() == 1);
    let pressed = Instant::now();
    while says(&harness) == trying() && pressed.elapsed() < GAP * 4 {
        harness.core.retry_connection();
        sleep(Duration::from_millis(20));
    }

    assert_eq!(says(&harness), offline(UNREACHABLE));
}

#[test]
fn a_wake_after_a_press_does_not_take_the_strip_away() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = offline_with(&gateway, TIMED);

    let before = press(&harness);
    harness.core.wake();

    wait_for("offline again", || since(&harness, before).len() >= 2);
    assert_eq!(since(&harness, before), [trying(), offline(UNREACHABLE)]);
}

#[test]
fn a_pause_after_a_press_does_not_leave_it_connecting() {
    let gateway = FakeGateway::start(state(SLOW));
    let timing = GatewayTiming { gap: NEVER, ..FAST };
    let harness = started_down(&gateway, timing);

    let before = press(&harness);
    harness.core.pause();

    wait_for("offline again", || since(&harness, before).len() >= 2);
    assert_eq!(since(&harness, before), [trying(), offline(UNREACHABLE)]);
}

#[test]
fn a_start_without_a_list_shows_the_press_too() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = started_down(&gateway, TIMED);
    assert_eq!(says(&harness), offline(UNREACHABLE));

    let before = press(&harness);
    wait_for("offline again", || since(&harness, before).len() >= 2);
    assert_eq!(since(&harness, before), [trying(), offline(UNREACHABLE)]);

    set(&gateway, |state| state.down = false);
    press(&harness);
    wait_for("online", || is(&harness, ConnectionState::Online));
    assert!(harness.session("alpha", "atlas-1").is_some());
}

#[test]
fn a_refused_token_ends_a_press_at_once_and_offers_no_other() {
    let gateway = FakeGateway::start(state(SLOW));
    // Nothing but the refusal ends this gap.
    let timing = GatewayTiming { gap: NEVER, ..FAST };
    let harness = started_down(&gateway, timing);
    set(&gateway, |state| {
        // It now takes a password, and no token.
        state.password = Some(PASSWORD.into());
        state.down = false;
    });

    press(&harness);

    let reason = Some("The gateway refused the token".to_string());
    let refused = (ConnectionState::Offline, reason, None);
    wait_for("the refusal", || says(&harness) == refused);
    let dials = get(&gateway, |state| state.dials);
    let before = press(&harness);
    sleep(Duration::from_millis(200));
    assert_eq!(get(&gateway, |state| state.dials), dials);
    assert_eq!(since(&harness, before), []);
}

#[test]
fn a_gateway_that_asks_to_wait_offers_no_press() {
    let gateway = FakeGateway::start(State {
        password: Some(PASSWORD.into()),
        busy: true,
        ..state(SLOW)
    });
    let recorder = Arc::new(Recorder::default());
    let core = OrtziCore::gateway_with_password_and_timing(
        recorder.clone(),
        gateway.url.clone(),
        USERNAME.to_string(),
        PASSWORD.to_string(),
        None,
        FAST,
    )
    .expect("a core");
    let harness = Harness {
        core,
        clock: Arc::new(ManualClock::new(0)),
        recorder,
    };

    wait_for("offline", || is(&harness, ConnectionState::Offline));

    let reason = Some("The gateway asks to wait before another sign-in".to_string());
    assert_eq!(says(&harness), (ConnectionState::Offline, reason, None));
}
