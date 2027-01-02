//! The first moments after a loss, and how the core comes back: what it says meanwhile, what a
//! wake does, and what becomes of the things that he does in between.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::thread::{self, sleep};
use std::time::Duration;

use crate::support::Harness;
use crate::support::fake_gateway::{FakeGateway, LISTING, NEW_SESSION, PASSWORD, State};
use crate::support::scene::*;
use ortzi_core::*;
use serde_json::{Value, json};

const SLOW: &str = "slow";
/// Longer than any test waits: what has it happens only when something else brings it about.
const NEVER: Duration = Duration::from_secs(600);
const SOON: Duration = Duration::from_millis(50);
/// A silence that a busy machine does not bring about by itself.
const QUIET: Duration = Duration::from_millis(400);
pub(crate) const UNREACHABLE: &str = "The gateway cannot be reached";
const LOST: &str = "Connection lost";

/// Nothing ends the gap but a connection.
const PATIENT: GatewayTiming = GatewayTiming { gap: NEVER, ..FAST };

/// The time of the system, and how long this machine slept.
#[derive(Default)]
struct Sleeper(AtomicI64);

impl Clock for Sleeper {
    fn now_ms(&self) -> i64 {
        SystemClock.now_ms() + self.0.load(Ordering::SeqCst)
    }
}

pub(crate) fn online_with(gateway: &FakeGateway, timing: GatewayTiming) -> Harness {
    let harness = connect_with(gateway, Arc::new(SystemClock), timing);
    harness.core.wait_online(PATIENCE).expect("online");
    harness
}

fn mid_turn_with(gateway: &FakeGateway, timing: GatewayTiming) -> Harness {
    let harness = online_with(gateway, timing);
    open(&harness, SLOW);
    run_a_turn(gateway, &harness, SLOW);
    harness
}

pub(crate) fn set(gateway: &FakeGateway, change: impl FnOnce(&mut State)) {
    change(&mut gateway.state.lock().unwrap());
}

pub(crate) fn get<T>(gateway: &FakeGateway, read: impl FnOnce(&State) -> T) -> T {
    read(&gateway.state.lock().unwrap())
}

pub(crate) fn is(harness: &Harness, state: ConnectionState) -> bool {
    harness.roster().connection.map(|c| c.state) == Some(state)
}

/// What the rosters said of the connection since it was first online, that included.
fn said(harness: &Harness) -> Vec<(ConnectionState, Option<String>)> {
    let all = harness.connections().into_iter();
    all.map(|c| (c.state, c.message))
        .skip_while(|(state, _)| *state != ConnectionState::Online)
        .collect()
}

fn came_back() -> Vec<(ConnectionState, Option<String>)> {
    vec![
        (ConnectionState::Online, None),
        (ConnectionState::Returning, None),
        (ConnectionState::Online, None),
    ]
}

fn wait_until_back(harness: &Harness) {
    wait_for("the loss and the return", || said(harness).len() >= 3);
}

/// The connection is lost and none can be made.
pub(crate) fn lose(gateway: &FakeGateway, harness: &Harness) {
    set(gateway, |state| state.down = true);
    gateway.drop_clients();
    wait_for("the loss", || !is(harness, ConnectionState::Online));
}

/// What he said that has arrived since the last look, in order.
pub(crate) fn sent(gateway: &FakeGateway) -> Vec<String> {
    let arrived = gateway.arrived().into_iter();
    let his = arrived.filter_map(|(method, params)| {
        let words = match method.as_str() {
            "prompt.submit" | "session.redirect" => &params["text"],
            "approval.respond" => &params["choice"],
            _ => return None,
        };
        Some(format!("{method}: {}", words.as_str().unwrap()))
    });
    his.collect()
}

/// The network passes nothing, and the open connection has met that.
fn go_silent(gateway: &FakeGateway) {
    set(gateway, |state| state.hole = true);
    wait_for("the hole", || get(gateway, |state| state.swallowed) > 0);
    set(gateway, |state| state.hole = false);
}

/// The network passes nothing until the link is given up and the first try to come back hangs.
fn lose_in_a_hole(gateway: &FakeGateway, harness: &Harness) {
    set(gateway, |state| state.hole = true);
    wait_for("the loss", || is(harness, ConnectionState::Returning));
    sleep(SOON * 2);
    set(gateway, |state| state.hole = false);
}

#[test]
fn a_loss_that_heals_in_the_gap_is_never_called_offline() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = online_with(&gateway, PATIENT);

    gateway.drop_clients();

    wait_until_back(&harness);
    assert_eq!(said(&harness), came_back());
}

#[test]
fn a_loss_that_does_not_heal_ends_offline_with_its_reason() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = online(&gateway);

    lose(&gateway, &harness);

    wait_for("offline", || said(&harness).len() >= 3);
    let offline = (ConnectionState::Offline, Some(UNREACHABLE.to_string()));
    assert_eq!(said(&harness).last(), Some(&offline));
    assert_eq!(said(&harness)[..2], came_back()[..2]);
    assert_eq!(said(&harness).len(), 3);
}

#[test]
fn a_loss_with_a_try_that_hangs_ends_offline_with_retry() {
    let gateway = FakeGateway::start(state(SLOW));
    let timing = GatewayTiming {
        silence: QUIET,
        ..FAST
    };
    let harness = online_with(&gateway, timing);

    // From here on every connection hangs: the open one, and each try to come back.
    set(&gateway, |state| state.hole = true);

    wait_for("offline", || is(&harness, ConnectionState::Offline));
    let offline = (ConnectionState::Offline, Some(LOST.to_string()));
    let came = came_back()[..2].to_vec();
    assert_eq!(
        said(&harness),
        [came.clone(), vec![offline.clone()]].concat()
    );
    let retry = || harness.roster().connection.expect("a connection").retry;
    assert_eq!(retry(), Some(Retry::Offered));

    // He comes back to it: the same again, after the time of the sign.
    harness.core.wake();

    wait_for("offline again", || said(&harness).len() >= 5);
    let back = vec![came[1].clone(), offline];
    assert_eq!(said(&harness)[3..], back);
    assert_eq!(retry(), Some(Retry::Offered));
}

#[test]
fn with_a_roster_there_online_is_said_before_the_next_listing() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = online_with(&gateway, PATIENT);

    set(&gateway, |state| state.holding.push(LISTING.to_string()));
    gateway.drop_clients();

    wait_until_back(&harness);
    assert_eq!(said(&harness), came_back());
}

#[test]
fn a_try_that_hangs_does_not_hold_up_the_next() {
    let gateway = FakeGateway::start(state(SLOW));
    let timing = GatewayTiming {
        silence: QUIET,
        beside: SOON,
        ..PATIENT
    };
    let harness = online_with(&gateway, timing);

    lose_in_a_hole(&gateway, &harness);

    wait_until_back(&harness);
    assert_eq!(said(&harness), came_back());
}

#[test]
fn a_slow_line_gets_in_with_one_connection() {
    let gateway = FakeGateway::start(State {
        slow: Duration::from_millis(400),
        ..state(SLOW)
    });
    let timing = GatewayTiming {
        beside: SOON,
        ..PATIENT
    };

    let harness = online_with(&gateway, timing);
    // Long enough for the tries beside it to be greeted too, if they went on.
    sleep(Duration::from_millis(600));

    assert_eq!(get(&gateway, |state| state.open), 1);
    assert_eq!(said(&harness).len(), 1);
}

#[test]
fn a_wake_cuts_the_wait_for_the_next_try() {
    let gateway = FakeGateway::start(state(SLOW));
    let timing = GatewayTiming {
        first_retry: NEVER,
        longest_retry: NEVER,
        ..FAST
    };
    let harness = online_with(&gateway, timing);
    lose(&gateway, &harness);
    wait_for("offline", || is(&harness, ConnectionState::Offline));
    set(&gateway, |state| state.down = false);

    harness.core.wake();

    wait_for("online", || is(&harness, ConnectionState::Online));
}

#[test]
fn a_wake_cuts_a_try_that_hangs() {
    let gateway = FakeGateway::start(state(SLOW));
    let timing = GatewayTiming {
        silence: QUIET,
        beside: NEVER,
        ..PATIENT
    };
    let harness = online_with(&gateway, timing);
    lose_in_a_hole(&gateway, &harness);

    harness.core.wake();

    wait_until_back(&harness);
    assert_eq!(said(&harness), came_back());
}

#[test]
fn a_wake_while_offline_tries_before_it_says_so_again() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = online(&gateway);
    lose(&gateway, &harness);
    wait_for("offline", || is(&harness, ConnectionState::Offline));

    harness.core.wake();

    let offline = (ConnectionState::Offline, Some(UNREACHABLE.to_string()));
    wait_for("offline again", || said(&harness).len() == 5);
    let again = [(ConnectionState::Returning, None), offline.clone()];
    assert_eq!(said(&harness)[2..], [vec![offline], again.into()].concat());
}

#[test]
fn wakes_that_keep_coming_do_not_put_off_the_word_offline() {
    let gateway = FakeGateway::start(state(SLOW));
    let timing = GatewayTiming {
        gap: Duration::from_millis(300),
        ..FAST
    };
    let harness = online_with(&gateway, timing);
    lose(&gateway, &harness);

    wait_for("offline", || {
        harness.core.wake();
        is(&harness, ConnectionState::Offline)
    });
}

#[test]
fn a_link_that_falls_silent_is_found_without_a_wake() {
    let gateway = FakeGateway::start(state(SLOW));
    let timing = GatewayTiming {
        silence: QUIET,
        ..PATIENT
    };
    let harness = online_with(&gateway, timing);

    go_silent(&gateway);

    wait_until_back(&harness);
    assert_eq!(said(&harness), came_back());
}

#[test]
fn a_wake_finds_a_silent_link_soon() {
    let gateway = FakeGateway::start(state(SLOW));
    let timing = GatewayTiming {
        silence: NEVER,
        check: QUIET,
        ..PATIENT
    };
    let harness = online_with(&gateway, timing);
    go_silent(&gateway);

    harness.core.wake();

    wait_until_back(&harness);
    assert_eq!(said(&harness), came_back());
}

#[test]
fn a_sleep_is_noticed_without_a_wake() {
    let gateway = FakeGateway::start(state(SLOW));
    let timing = GatewayTiming {
        silence: NEVER,
        check: QUIET,
        ..PATIENT
    };
    let clock = Arc::new(Sleeper::default());
    let harness = connect_with(&gateway, clock.clone(), timing);
    harness.core.wait_online(PATIENCE).expect("online");
    go_silent(&gateway);

    clock.0.store(3_600_000, Ordering::SeqCst);

    wait_until_back(&harness);
    assert_eq!(said(&harness), came_back());
}

#[test]
fn a_slow_call_on_a_link_that_talks_is_not_cut() {
    let gateway = FakeGateway::start(state(SLOW));
    let timing = GatewayTiming {
        silence: QUIET,
        check: QUIET,
        ..FAST
    };
    let harness = online_with(&gateway, timing);
    open(&harness, SLOW);
    set(&gateway, |state| {
        state.unanswered = vec!["prompt.submit".into()];
    });

    harness.core.send(SLOW.into(), "Go.".into(), None).unwrap();
    gateway.called("prompt.submit");
    harness.core.wake();
    sleep(QUIET * 3);

    assert_eq!(said(&harness), came_back()[..1]);
}

#[test]
fn what_he_does_in_the_gap_goes_out_once_and_in_his_order() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = mid_turn_with(&gateway, PATIENT);
    let asked = json!({"kind": "approval", "prompt_id": "p1", "command": "make"});
    gateway.prompt(SLOW, asked);
    wait_for("the card", || harness.conversation(SLOW).request.is_some());
    lose(&gateway, &harness);
    let core = &harness.core;
    gateway.calls("");

    let card = harness.conversation(SLOW).request.unwrap();
    let allow = ApprovalDecision::AllowOnce;
    core.answer_approval(SLOW.into(), card.id().into(), allow)
        .expect("the answer");
    core.send(SLOW.into(), "Steer.".into(), None)
        .expect("the steer");
    core.queue(SLOW.into(), "Then.".into()).expect("the queued");
    core.send(CHAT.into(), "Hello again.".into(), None)
        .expect("the message");
    set(&gateway, |state| state.down = false);

    let mut arrived = Vec::new();
    wait_for("all of it", || {
        arrived.extend(sent(&gateway));
        arrived.len() >= 4
    });
    wait_for_listing(&gateway);
    arrived.extend(sent(&gateway));
    let his = [
        "approval.respond: once",
        "session.redirect: Steer.",
        "prompt.submit: Then.",
        "prompt.submit: Hello again.",
    ];
    assert_eq!(arrived, his);
    assert_eq!(said(&harness), came_back());
}

#[test]
fn what_he_does_in_the_gap_fails_once_when_the_gap_ends() {
    let gateway = FakeGateway::start(state(SLOW));
    let timing = GatewayTiming {
        gap: Duration::from_millis(800),
        ..FAST
    };
    let harness = mid_turn_with(&gateway, timing);
    lose(&gateway, &harness);
    gateway.calls("");

    let core = &harness.core;
    core.send(SLOW.into(), "Steer.".into(), None)
        .expect("the steer");
    core.queue(SLOW.into(), "Then.".into()).expect("the queued");
    core.send(CHAT.into(), "Hello again.".into(), None)
        .expect("the message");
    wait_for("offline", || is(&harness, ConnectionState::Offline));

    let unsent = |id: &str| {
        let lines = crate::support::transcript(&harness.conversation(id));
        lines.iter().filter(|l| l.contains("[not sent")).count()
    };
    wait_for("each told", || unsent(SLOW) == 2 && unsent(CHAT) == 1);
    set(&gateway, |state| state.down = false);
    wait_for("online", || is(&harness, ConnectionState::Online));
    wait_for_listing(&gateway);
    assert_eq!(sent(&gateway), Vec::<String>::new());
}

#[test]
fn a_session_that_he_starts_in_the_gap_is_made_when_the_gateway_is_back() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = online_with(&gateway, PATIENT);
    lose(&gateway, &harness);
    let place = PlaceRef {
        bot_id: "alpha".into(),
        project_id: None,
    };

    let core = harness.core.clone();
    let making = thread::spawn(move || core.create_session(place, "Go.".into(), None, None, None));
    sleep(SOON);
    set(&gateway, |state| state.down = false);

    assert_eq!(making.join().unwrap(), Ok(NEW_SESSION.to_string()));
    assert_eq!(gateway.called("prompt.submit")["text"], "Go.");
}

#[test]
fn a_conversation_that_he_opens_in_the_gap_loads_when_the_gateway_is_back() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = online_with(&gateway, PATIENT);
    lose(&gateway, &harness);

    harness.core.open_conversation("atlas-1".into()).unwrap();
    let rows = json!([row(1, "user", "Which index?")]);
    set(&gateway, |state| {
        state.rows.insert("atlas-1".into(), rows);
        state.down = false;
    });

    wait_for_lines(&harness, "atlas-1", &["user: Which index?"]);
}

#[test]
fn a_mark_waits_for_the_gateway_unless_it_would_cover_what_a_turn_says_next() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = mid_turn_with(&gateway, PATIENT);
    lose(&gateway, &harness);
    gateway.arrived();

    harness.core.mark_unread("atlas-1".into()).unwrap();
    harness.core.close_conversation(SLOW.into()).unwrap();
    set(&gateway, |state| state.down = false);
    wait_until_back(&harness);
    wait_for_listing(&gateway);

    let marks: Vec<(Value, Value)> = gateway
        .arrived()
        .into_iter()
        .filter(|(method, _)| method == "session.mutate")
        .map(|(_, params)| (params["session_id"].clone(), params["payload"].clone()))
        .collect();
    assert_eq!(marks, [(json!("atlas-1"), json!({"unread": true}))]);
}

#[test]
fn a_running_turn_and_its_tasks_stay_over_the_gap() {
    let gateway = FakeGateway::start(state(SLOW));
    let process = json!({"session_id": "proc-1", "command": "sleep 60", "status": "running",
        "uptime_seconds": 1});
    set(&gateway, |state| {
        let processes = json!({"processes": [process]});
        state.answers.insert("process.list".into(), processes);
    });
    let harness = mid_turn_with(&gateway, PATIENT);
    wait_for("the task", || harness.conversation(SLOW).tasks.len() == 1);
    let shows = |c: Conversation| (c.status.map(|s| s.text), c.items, c.tasks);
    let before = shows(harness.conversation(SLOW));
    assert!(before.0.is_some());

    lose(&gateway, &harness);
    assert_eq!(shows(harness.conversation(SLOW)), before);
    set(&gateway, |state| state.down = false);
    wait_until_back(&harness);
    wait_for_listing(&gateway);

    assert_eq!(shows(harness.conversation(SLOW)), before);
    // Nor did it go away for a moment.
    let gone = harness.patches(SLOW).into_iter().filter(|patch| {
        let no_tasks = Change::TasksChanged { tasks: Vec::new() };
        patch.change == Change::StatusChanged { status: None } || patch.change == no_tasks
    });
    assert_eq!(gone.count(), 0);
}

#[test]
fn he_stops_a_task_in_the_gap() {
    let gateway = FakeGateway::start(state(SLOW));
    let process = json!({"session_id": "proc-1", "command": "sleep 60", "status": "running",
        "uptime_seconds": 1});
    set(&gateway, |state| {
        let processes = json!({"processes": [process]});
        state.answers.insert("process.list".into(), processes);
        let killed = json!({"status": "killed"});
        state.answers.insert("process.kill".into(), killed);
    });
    let harness = online_with(&gateway, PATIENT);
    open(&harness, SLOW);
    wait_for("the task", || harness.conversation(SLOW).tasks.len() == 1);
    lose(&gateway, &harness);

    let core = harness.core.clone();
    let stopping = thread::spawn(move || core.stop_task(SLOW.into(), "proc-1".into()));
    sleep(SOON);
    set(&gateway, |state| state.down = false);

    assert_eq!(stopping.join().unwrap(), Ok(()));
    assert_eq!(gateway.called("process.kill")["process_id"], "proc-1");
}

#[test]
fn a_refused_credential_is_said_in_the_gap_and_a_wake_does_not_try_it_again() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = online_with(&gateway, PATIENT);

    // It now takes a password, and no token.
    set(&gateway, |state| state.password = Some(PASSWORD.into()));
    gateway.drop_clients();

    wait_for("the refusal", || said(&harness).len() >= 3);
    let refused = Some("The gateway refused the token".to_string());
    assert_eq!(
        said(&harness).last(),
        Some(&(ConnectionState::Offline, refused))
    );
    let dials = get(&gateway, |state| state.dials);
    harness.core.wake();
    sleep(SOON * 4);
    assert_eq!(get(&gateway, |state| state.dials), dials);
    assert!(is(&harness, ConnectionState::Offline));
}

/// Quits on a thread of its own, and says when that is done.
fn quit(harness: &Harness) -> std::sync::mpsc::Receiver<()> {
    let core = harness.core.clone();
    let (done, quit) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        core.finish();
        let _ = done.send(());
    });
    quit
}

#[test]
fn a_quit_in_a_gap_waits_only_for_what_he_wrote_in_it() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = online_with(&gateway, PATIENT);
    lose(&gateway, &harness);
    // Nothing of his is on its way: it ends well before a quit gives up waiting.
    let nothing_held = quit(&harness).recv_timeout(Duration::from_secs(3));
    nothing_held.expect("it ends at once");

    harness.core.mark_unread(SLOW.into()).unwrap();
    let quit = quit(&harness);
    assert!(quit.recv_timeout(SOON).is_err(), "it did not wait");
    set(&gateway, |state| state.down = false);
    quit.recv_timeout(PATIENCE).expect("it ends at the answer");
    assert_eq!(gateway.called("session.mutate")["session_id"], SLOW);
}
