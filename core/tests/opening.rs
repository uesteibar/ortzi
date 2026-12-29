//! Opening a long conversation: its newest messages first, older ones when they are asked for,
//! and only what is new when it is opened again.

mod support;

use serde_json::Value;
use support::fake_gateway::FakeGateway;
use support::scene::*;
use support::{Harness, transcript};

/// A session that no listing reads.
const LONG: &str = "atlas-1";

fn rows(numbers: std::ops::RangeInclusive<u32>) -> Vec<Value> {
    numbers
        .map(|number| row(number, "user", &format!("m{number}")))
        .collect()
}

fn lines(numbers: std::ops::RangeInclusive<u32>) -> Vec<String> {
    numbers.map(|number| format!("user: m{number}")).collect()
}

fn holding_rows(count: u32) -> FakeGateway {
    let mut state = state("slow");
    state
        .rows
        .insert(LONG.to_string(), Value::Array(rows(1..=count)));
    FakeGateway::start(state)
}

fn now_holds(gateway: &FakeGateway, count: u32) {
    let mut state = gateway.state.lock().unwrap();
    state
        .rows
        .insert(LONG.to_string(), Value::Array(rows(1..=count)));
}

fn shown(harness: &Harness) -> Vec<String> {
    transcript(&harness.conversation(LONG))
}

fn wait_for_newest(harness: &Harness, number: u32) {
    let newest = format!("user: m{number}");
    wait_for(&newest, || shown(harness).last() == Some(&newest));
}

/// Opens the long session again after it was closed, and gives the size of the page that was
/// asked for when the session was taken up.
fn reopened(gateway: &FakeGateway, harness: &Harness) -> u64 {
    harness.core.close_conversation(LONG.to_string()).unwrap();
    gateway.calls("session.transcript");
    harness.core.open_conversation(LONG.to_string()).unwrap();
    gateway.called("session.resume");
    gateway.called("session.transcript")["limit"]
        .as_u64()
        .unwrap()
}

#[test]
fn the_newest_messages_show_before_the_session_is_taken_up() {
    let gateway = holding_rows(100);
    gateway.state.lock().unwrap().holding = vec!["session.resume".to_string()];
    let harness = online(&gateway);

    harness.core.open_conversation(LONG.to_string()).unwrap();
    wait_for_newest(&harness, 100);
    assert!(shown(&harness).len() < 100, "only the newest page");

    gateway.release();
    wait_for("all of it", || shown(&harness) == lines(1..=100));
    let (replayed, _) = harness.replay(LONG);
    assert_eq!(transcript(&replayed), lines(1..=100));
}

#[test]
fn a_second_open_shows_at_once_and_reads_only_the_newest_page() {
    let gateway = holding_rows(250);
    let harness = opened(&gateway, LONG);
    assert_eq!(shown(&harness), lines(51..=250));

    now_holds(&gateway, 251);
    let asked = reopened(&gateway, &harness);
    assert!(shown(&harness).len() >= 200, "what was held shows");
    assert!(asked < 200, "asked for {asked} rows");
    wait_for_newest(&harness, 251);
    assert_eq!(shown(&harness), lines(51..=251));
    assert_eq!(gateway.calls("session.transcript"), 0, "no full read");
}

#[test]
fn more_new_messages_than_the_newest_page_holds_are_read_in_full() {
    let gateway = holding_rows(250);
    let harness = opened(&gateway, LONG);

    now_holds(&gateway, 350);
    reopened(&gateway, &harness);
    wait_for_newest(&harness, 350);
    // With no gap, whatever the newest page left out, and what was held stays.
    assert_eq!(shown(&harness), lines(51..=350));

    // A whole page that does not reach what is held takes its place: no hole shows.
    now_holds(&gateway, 700);
    reopened(&gateway, &harness);
    wait_for_newest(&harness, 700);
    assert_eq!(shown(&harness), lines(501..=700));
}

#[test]
fn older_messages_come_when_they_are_asked_for_and_stay() {
    let gateway = holding_rows(450);
    let harness = opened(&gateway, LONG);
    let held = ids(&harness, LONG);

    harness.core.load_older(LONG.to_string()).unwrap();
    wait_for("the page before", || shown(&harness) == lines(51..=450));
    assert_eq!(ids(&harness, LONG)[200..], held[..], "ids are kept");
    harness.core.load_older(LONG.to_string()).unwrap();
    wait_for("the first message", || shown(&harness) == lines(1..=450));
    let (replayed, _) = harness.replay(LONG);
    assert_eq!(transcript(&replayed), lines(1..=450));

    // With nothing before the first message, asking again asks the gateway nothing.
    gateway.calls("session.transcript");
    harness.core.load_older(LONG.to_string()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(gateway.calls("session.transcript"), 0);
    now_holds(&gateway, 451);
    reopened(&gateway, &harness);
    wait_for_newest(&harness, 451);
    assert_eq!(shown(&harness), lines(1..=451));
    assert_eq!(gateway.calls("session.transcript"), 0);
}

#[test]
fn a_history_that_was_cut_back_is_shown_as_it_is_now() {
    let gateway = holding_rows(250);
    let harness = opened(&gateway, LONG);

    now_holds(&gateway, 240);
    reopened(&gateway, &harness);
    wait_for("the newest rows gone", || {
        shown(&harness) == lines(51..=240)
    });
}
