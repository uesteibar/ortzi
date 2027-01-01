//! The gateway lists its sessions one page at a time. Every one of a UI source is listed, however
//! many rows the gateway holds.

use crate::support::Harness;
use crate::support::fake_gateway::{FakeGateway, State};
use crate::support::scene::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const UI_SOURCES: [&str; 6] = ["local", "desktop", "gui", "tui", "cli", "acp"];

/// The sessions that `state` holds of `alpha` already, without its bot chat.
const HELD: [&str; 4] = ["slow", "atlas-1", "atlas-2", "borealis-1"];

/// The session `n` of `alpha`: a higher number has older news.
fn old(n: usize) -> Value {
    let mut session = session(&format!("s-{n}"), "alpha", "Old talk", 10.0 + n as f64);
    session["source"] = UI_SOURCES[n % UI_SOURCES.len()].into();
    session
}

/// A gateway with `count` sessions of `alpha` beside those of `state`.
fn with(count: usize) -> State {
    let mut state = state("slow");
    state.sessions.extend((0..count).map(old));
    state
}

fn ids(count: usize) -> BTreeSet<String> {
    let old = (0..count).map(|n| format!("s-{n}"));
    old.chain(HELD.map(str::to_string)).collect()
}

/// The sessions that the roster lists of `alpha`, each as often as it does.
fn listed(harness: &Harness) -> Vec<String> {
    let projects = harness.bot("alpha").projects.into_iter();
    let sessions = projects.flat_map(|p| p.sessions);
    sessions.map(|s| s.conversation_id).collect()
}

fn assert_listed(harness: &Harness, ids: &BTreeSet<String>) {
    let listed = listed(harness);
    let once: BTreeSet<String> = listed.iter().cloned().collect();
    let left_out: Vec<&String> = ids.difference(&once).collect();
    assert!(left_out.is_empty(), "left out: {left_out:?}");
    assert_eq!(once.len(), ids.len(), "more than there are");
    assert_eq!(listed.len(), once.len(), "one of them twice");
}

#[test]
fn every_session_of_a_ui_source_is_listed_however_many_rows_the_gateway_holds() {
    let mut state = with(1200);
    // Rows of no UI source, newer than most: they take no room from the others.
    for n in 0..700 {
        let source = if n % 2 == 0 { "cron" } else { "telegram" };
        state.sessions.push(json!({
            "id": format!("other-{n}"), "profile": "alpha", "source": source, "title": "Nightly",
            "last_active": THEN - 9.0 * 60.0,
        }));
    }
    // The oldest of all is pinned, so the gateway sends it with every page.
    let mut pinned = old(1200);
    pinned["pinned"] = true.into();
    state.sessions.push(pinned);
    let gateway = FakeGateway::start(state);
    let harness = online(&gateway);

    assert_listed(&harness, &ids(1201));
    let pinned = harness.roster().pinned.into_iter();
    let pinned: Vec<String> = pinned.map(|row| row.session.conversation_id).collect();
    assert_eq!(pinned, ["s-1200"]);
}

#[test]
fn a_session_with_news_between_two_pages_is_listed() {
    let mut state = with(600);
    let mut sessions = state.sessions.clone();
    let moved = sessions.iter_mut().find(|s| s["id"] == "s-550").unwrap();
    moved["last_active"] = THEN.into();
    // After the first page is read, it is at the front, where that page did not show it.
    state.becomes = Some((1, sessions));
    let gateway = FakeGateway::start(state);

    assert_listed(&online(&gateway), &ids(600));
}

#[test]
fn a_session_that_goes_between_two_pages_takes_no_other_with_it() {
    let mut state = with(1200);
    let went = |s: &Value| (0..10).any(|n| s["id"] == format!("s-{n}"));
    let stay = state.sessions.iter().filter(|s| !went(s)).cloned();
    // After the second page is read, all that follow move up by ten.
    state.becomes = Some((2, stay.collect()));
    let gateway = FakeGateway::start(state);
    let harness = online(&gateway);

    // Those that went were read before they did: the next change takes them off.
    assert_listed(&harness, &ids(1200));
}
