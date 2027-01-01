//! A change of the roster names the bots that it is of. Only those are read, and the roster shows
//! what a reading of all of them would show.

use crate::support::Harness;
use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use ortzi_core::{GatewayTiming, Mark, SystemClock};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

/// No poll, so that every call is of what the test does.
const STILL: GatewayTiming = GatewayTiming {
    poll: Duration::from_secs(600),
    ..FAST
};

const ALL: &str = concat!(
    "/api/profiles/sessions?profile=all&limit=500&archived=include",
    "&sources=local,desktop,gui,tui,cli,acp&offset=0"
);

/// The page of the sessions of `bot` that begins at `offset`.
fn page(bot: &str, offset: usize) -> String {
    let listing = ALL.replace("profile=all", &format!("profile={bot}"));
    listing.replace("&offset=0", &format!("&offset={offset}"))
}

fn of(bot: &str) -> [String; 2] {
    [
        page(bot, 0),
        format!("/api/profiles/projects/tree?profile={bot}"),
    ]
}

fn whole() -> BTreeSet<String> {
    let trees = ["alpha", "beta", "default"].map(|bot| of(bot)[1].clone());
    trees.into_iter().chain([ALL.to_string()]).collect()
}

/// A gateway with a session of `beta` that is at work.
fn two_bots() -> FakeGateway {
    let mut state = state("slow");
    state
        .sessions
        .push(session("beta-1", "beta", "Tide table", 5.0));
    state.active.insert(
        "beta".into(),
        vec![json!({"id": "beta-1", "session_key": "beta-1", "status": "working"})],
    );
    FakeGateway::start(state)
}

fn settled(gateway: &FakeGateway, timing: GatewayTiming) -> Harness {
    let harness = connect_with(gateway, Arc::new(SystemClock), timing);
    harness.core.wait_online(PATIENCE).expect("online");
    wait_for("the beta session at work", || {
        mark(&harness, "beta", "beta-1") == Some(Mark::Working)
    });
    // The rows of the bot chats and their read marks follow the roster.
    std::thread::sleep(Duration::from_millis(150));
    gateway.arrived();
    gateway.state.lock().unwrap().seen.clear();
    harness
}

fn mark(harness: &Harness, bot: &str, id: &str) -> Option<Mark> {
    harness.session(bot, id).map(|row| row.mark)
}

fn title(harness: &Harness, bot: &str, id: &str) -> Option<String> {
    harness.session(bot, id).map(|row| row.title)
}

/// The REST calls of the roster that arrived since `settled`.
fn reads(gateway: &FakeGateway) -> BTreeSet<String> {
    let state = gateway.state.lock().unwrap();
    let paths = state.seen.iter().filter_map(|head| head.split(' ').nth(1));
    paths
        .filter(|path| path.starts_with("/api/profiles/"))
        .map(str::to_string)
        .collect()
}

fn change(gateway: &FakeGateway, payload: Value) {
    gateway.event(None, "sessions.changed", payload);
}

fn retitle(gateway: &FakeGateway, id: &str, title: &str) {
    let mut state = gateway.state.lock().unwrap();
    let mut sessions = state.sessions.iter_mut();
    sessions.find(|s| s["id"] == id).unwrap()["title"] = title.into();
}

#[test]
fn a_change_of_one_bot_reads_only_that_bot() {
    let gateway = two_bots();
    let harness = settled(&gateway, STILL);
    let beta = harness.bot("beta");

    retitle(&gateway, "atlas-1", "Atlas, second pass");
    retitle(&gateway, "beta-1", "Not named, not read");
    change(&gateway, json!({"profiles": ["alpha"]}));
    wait_for("the new title", || {
        title(&harness, "alpha", "atlas-1").as_deref() == Some("Atlas, second pass")
    });

    assert_eq!(reads(&gateway), of("alpha").into_iter().collect());
    let asked: BTreeSet<String> = gateway
        .arrived()
        .into_iter()
        .filter(|(method, _)| method == "session.active_list")
        .map(|(_, params)| params["profile"].as_str().unwrap_or_default().into())
        .collect();
    assert_eq!(asked, ["alpha".to_string()].into());
    // Of the other bot, nothing is lost: its rows and its marks stay.
    assert_eq!(harness.bot("beta"), beta);
}

#[test]
fn a_change_that_names_no_bot_reads_all_of_them() {
    for payload in [
        json!({}),
        json!({"profiles": []}),
        json!({"profiles": ["alpha"], "full_refresh": true}),
    ] {
        let gateway = two_bots();
        let harness = settled(&gateway, STILL);

        retitle(&gateway, "beta-1", "Tides");
        change(&gateway, payload.clone());
        wait_for("the new title", || {
            title(&harness, "beta", "beta-1").as_deref() == Some("Tides")
        });

        assert_eq!(reads(&gateway), whole(), "after {payload}");
    }
}

#[test]
fn a_status_that_changes_reads_only_its_bot() {
    let gateway = two_bots();
    let harness = settled(&gateway, FAST);

    gateway.state.lock().unwrap().active.remove("beta");
    wait_for("the work over", || {
        mark(&harness, "beta", "beta-1") == Some(Mark::None)
    });

    assert_eq!(reads(&gateway), of("beta").into_iter().collect());
}

#[test]
fn a_bot_that_is_new_is_read_with_the_one_that_is_named() {
    let gateway = two_bots();
    let harness = settled(&gateway, STILL);

    {
        let mut state = gateway.state.lock().unwrap();
        state.profiles.push(profile("gamma", None));
        state
            .sessions
            .push(session("gamma-1", "gamma", "First words", 1.0));
    }
    change(&gateway, json!({"profiles": ["alpha"]}));
    wait_for("the new bot's session", || {
        harness.roster().bots.iter().any(|bot| bot.id == "gamma")
            && harness.session("gamma", "gamma-1").is_some()
    });

    let named = of("alpha").into_iter().chain(of("gamma"));
    assert_eq!(reads(&gateway), named.collect());
}

#[test]
fn a_change_of_one_bot_reads_only_that_bot_also_past_one_page() {
    let gateway = two_bots();
    fill(&gateway, 600);
    let harness = settled(&gateway, STILL);

    retitle(&gateway, "beta-1", "Tides");
    change(&gateway, json!({"profiles": ["beta"]}));
    wait_for("the new title", || {
        title(&harness, "beta", "beta-1").as_deref() == Some("Tides")
    });
    assert_eq!(reads(&gateway), of("beta").into_iter().collect());

    // Of the bot that has more than one page, each page is read.
    gateway.state.lock().unwrap().seen.clear();
    retitle(&gateway, "more-599", "The oldest of them");
    change(&gateway, json!({"profiles": ["alpha"]}));
    wait_for("the title past the first page", || {
        title(&harness, "alpha", "more-599").as_deref() == Some("The oldest of them")
    });
    let pages = of("alpha").into_iter().chain([page("alpha", 450)]);
    assert_eq!(reads(&gateway), pages.collect());
}

fn fill(gateway: &FakeGateway, rows: usize) {
    let mut state = gateway.state.lock().unwrap();
    let more = (0..rows).map(|n| session(&format!("more-{n}"), "alpha", "More", 10.0));
    state.sessions.extend(more);
}

#[test]
fn a_listing_that_has_not_changed_is_not_sent_again() {
    let gateway = two_bots();
    let harness = settled(&gateway, STILL);

    change(&gateway, json!({}));
    wait_for("a reading", || !reads(&gateway).is_empty());
    std::thread::sleep(Duration::from_millis(100));

    // Taken out of the lock: a failure with it held would take the gateway's thread with it.
    let (listing, unchanged) = {
        let state = gateway.state.lock().unwrap();
        let listing = state.seen.iter().find(|head| head.contains(ALL)).cloned();
        (listing.unwrap(), state.unchanged)
    };
    assert!(listing.contains("if-none-match:"), "{listing}");
    assert_eq!(unchanged, 1);
    // The rows of the reading before stand.
    assert_eq!(
        title(&harness, "alpha", "atlas-1").as_deref(),
        Some("Plan the atlas index")
    );
    assert_eq!(mark(&harness, "beta", "beta-1"), Some(Mark::Working));
}

#[test]
fn a_new_connection_reads_all_bots() {
    let gateway = two_bots();
    let harness = settled(&gateway, STILL);

    retitle(&gateway, "beta-1", "Tides");
    gateway.drop_clients();
    wait_for("the new title", || {
        title(&harness, "beta", "beta-1").as_deref() == Some("Tides")
    });

    assert_eq!(reads(&gateway), whole());
}
