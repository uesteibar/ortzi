//! The list of skills when he types "/": which rows, in what order, and what a message that
//! starts with one does while a turn runs.

use crate::support::Harness;
use crate::support::fake_gateway::{FakeGateway, State};
use crate::support::scene::*;
use ortzi_core::*;
use serde_json::{Value, json};

const CATALOG: &str = "commands.catalog";
const SUBMIT: &str = "prompt.submit";
const STEER: &str = "session.redirect";

/// A catalog of these skills `(name, what it does, times used, origin)` and two commands.
fn catalog(skills: &[(&str, &str, u32, &str)]) -> Value {
    let mut pairs = vec![
        json!(["/context", "Show what fills the context"]),
        json!(["/usage", "Show the usage"]),
    ];
    let mut named = serde_json::Map::new();
    for (name, about, usage, origin) in skills {
        pairs.push(json!([format!("/{name}"), about]));
        named.insert(
            format!("/{name}"),
            json!({"usage": usage, "origin": origin}),
        );
    }
    json!({
        "pairs": pairs,
        "skills": named,
        "canon": {"/context": "/context", "/ctx": "/context", "/usage": "/usage"},
        "commands": {"/context": {}, "/usage": {}},
    })
}

fn skills() -> Value {
    catalog(&[
        ("release-notes", "Write the notes of a release", 2, "local"),
        ("notes", "Keep a note", 5, "local"),
        ("annotate", "Mark up a picture", 9, "local"),
        ("weather", "Tell the weather, with notes", 1, "local"),
        ("atlas", "Draw a map", 0, "local"),
        ("spare", "Came with Hermes and was never used", 0, "bundled"),
        ("kept", "Came with Hermes and was used", 3, "bundled"),
    ])
}

fn with_catalog(catalog: Value) -> State {
    let mut state = state("slow");
    state.answers.insert(CATALOG.into(), catalog);
    state
}

fn asked(harness: &Harness, text: &str, conversation_id: &str) -> SlashList {
    harness
        .core
        .slash(text.into(), Some(conversation_id.into()), None)
}

/// The list once the catalog is here.
fn listed(harness: &Harness, text: &str, conversation_id: &str) -> SlashList {
    wait_for("the catalog", || {
        !asked(harness, text, conversation_id).loading
    });
    asked(harness, text, conversation_id)
}

fn names(list: &SlashList) -> Vec<&str> {
    list.rows.iter().map(|row| row.name.as_str()).collect()
}

fn marked(row: &SlashRow) -> &str {
    &row.name[row.from as usize..row.to as usize]
}

#[test]
fn a_slash_alone_lists_the_most_used_first_without_the_unused_that_came_with_hermes() {
    let harness = opened(&FakeGateway::start(with_catalog(skills())), CHAT);

    let list = listed(&harness, "/", CHAT);

    assert_eq!(
        names(&list),
        [
            "annotate",
            "notes",
            "kept",
            "release-notes",
            "weather",
            "atlas"
        ]
    );
    assert_eq!(list.rows[0].about, "Mark up a picture");
    assert!(list.rows.iter().all(|row| marked(row).is_empty()));
}

#[test]
fn skills_used_as_often_are_listed_by_name() {
    let same = catalog(&[("zulu", "Last", 1, "local"), ("alfa", "First", 1, "local")]);
    let harness = opened(&FakeGateway::start(with_catalog(same)), CHAT);

    assert_eq!(names(&listed(&harness, "/", CHAT)), ["alfa", "zulu"]);
}

#[test]
fn a_search_ranks_the_start_of_the_name_then_of_a_word_then_the_middle_then_the_description() {
    let harness = opened(&FakeGateway::start(with_catalog(skills())), CHAT);

    let list = listed(&harness, "/not", CHAT);

    // `annotate` is used the most, and matches only in the middle.
    assert_eq!(
        names(&list),
        ["notes", "release-notes", "annotate", "weather"]
    );
    let marks: Vec<&str> = list.rows.iter().map(marked).collect();
    assert_eq!(marks, ["not", "not", "not", ""]);
    assert_eq!(list.rows[1].from, 8);
}

#[test]
fn the_description_is_searched_from_three_letters_and_from_the_start_of_a_word() {
    let harness = opened(&FakeGateway::start(with_catalog(skills())), CHAT);

    assert_eq!(names(&listed(&harness, "/pic", CHAT)), ["annotate"]);
    assert_eq!(names(&listed(&harness, "/pi", CHAT)), Vec::<&str>::new());
    assert_eq!(names(&listed(&harness, "/ictu", CHAT)), Vec::<&str>::new());
}

#[test]
fn a_search_finds_the_unused_skill_that_came_with_hermes() {
    let harness = opened(&FakeGateway::start(with_catalog(skills())), CHAT);

    assert_eq!(names(&listed(&harness, "/SPA", CHAT)), ["spare"]);
}

#[test]
fn the_text_of_a_skill_is_one_line_without_the_sign_of_the_gateway() {
    let signed = catalog(&[
        ("bolt", "\u{26a1} Fast work\nand more words", 1, "local"),
        ("box", "\u{25a3} A box", 0, "local"),
    ]);
    let harness = opened(&FakeGateway::start(with_catalog(signed)), CHAT);

    let list = listed(&harness, "/", CHAT);

    let about: Vec<&str> = list.rows.iter().map(|row| row.about.as_str()).collect();
    assert_eq!(about, ["Fast work", "A box"]);
}

#[test]
fn only_a_name_in_the_making_at_the_start_has_a_list() {
    let harness = opened(&FakeGateway::start(with_catalog(skills())), CHAT);
    listed(&harness, "/", CHAT);

    for text in [
        "",
        "notes",
        " /no",
        "see /notes",
        "/notes now",
        "/no\n",
        "/usr/bin",
        "//",
    ] {
        let list = asked(&harness, text, CHAT);
        assert!(list.rows.is_empty() && !list.loading, "{text:?}");
    }
}

#[test]
fn the_list_says_that_it_loads_and_the_catalog_is_read_once() {
    let mut state = with_catalog(skills());
    state.holding = vec![CATALOG.into()];
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, CHAT);

    let list = asked(&harness, "/", CHAT);
    assert!(list.loading && list.rows.is_empty());
    let params = gateway.called(CATALOG);
    assert_eq!(params["session_id"], CHAT);
    assert_eq!(params["profile"], "alpha");

    let rosters = harness.roster_pushes();
    asked(&harness, "/n", CHAT);
    gateway.release();
    // A roster tells the shell to ask again: the list comes with no further key.
    wait_for("a roster", || harness.roster_pushes() > rosters);
    listed(&harness, "/", CHAT);
    for text in ["/", "/n", "/no"] {
        assert!(!asked(&harness, text, CHAT).rows.is_empty());
    }
    assert_eq!(gateway.calls(CATALOG), 0);
}

#[test]
fn a_draft_asks_for_the_catalog_of_its_bot() {
    let gateway = FakeGateway::start(with_catalog(skills()));
    let harness = online(&gateway);
    let draft = || harness.core.slash("/".into(), None, Some("beta".into()));

    wait_for("the catalog", || !draft().loading);

    assert_eq!(draft().rows.len(), 6);
    let params = gateway.called(CATALOG);
    assert_eq!(params, json!({"profile": "beta"}));
}

#[test]
fn a_skill_added_while_connected_appears() {
    let gateway = FakeGateway::start(with_catalog(skills()));
    let harness = opened(&gateway, CHAT);
    listed(&harness, "/", CHAT);
    let now = catalog(&[("brand-new", "Just added", 0, "local")]);
    gateway
        .state
        .lock()
        .unwrap()
        .answers
        .insert(CATALOG.into(), now);

    gateway.event(None, "skills.changed", json!({}));

    wait_for("the new skill", || {
        names(&asked(&harness, "/", CHAT)) == ["brand-new"]
    });
}

#[test]
fn the_catalog_is_read_again_after_a_reconnect() {
    let gateway = FakeGateway::start(with_catalog(skills()));
    let harness = opened(&gateway, CHAT);
    listed(&harness, "/", CHAT);
    let now = catalog(&[("brand-new", "Just added", 0, "local")]);
    gateway
        .state
        .lock()
        .unwrap()
        .answers
        .insert(CATALOG.into(), now);

    gateway.drop_clients();

    wait_for("the new skill", || {
        names(&asked(&harness, "/", CHAT)) == ["brand-new"]
    });
}

#[test]
fn a_gateway_that_refuses_the_catalog_has_no_list_and_is_not_asked_at_each_key() {
    let mut state = with_catalog(skills());
    state
        .refusals
        .insert(CATALOG.into(), "unknown method".into());
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, CHAT);

    let list = listed(&harness, "/", CHAT);
    assert!(list.rows.is_empty() && !list.waits);
    gateway.called(CATALOG);
    for text in ["/n", "/no", "/not"] {
        asked(&harness, text, CHAT);
    }
    harness
        .core
        .send(CHAT.into(), "/notes x".into(), None)
        .unwrap();

    assert_eq!(gateway.called(SUBMIT)["text"], "/notes x");
    assert_eq!(gateway.calls(CATALOG), 0);
}

#[test]
fn during_a_turn_a_skill_or_a_command_waits_in_the_queue() {
    for text in ["/notes for today", "/Release-Notes", "/ctx\nmore", "/usage"] {
        let gateway = FakeGateway::start(with_catalog(skills()));
        let harness = mid_turn(&gateway, "slow");
        assert!(listed(&harness, text, "slow").waits, "{text:?}");

        harness.core.send("slow".into(), text.into(), None).unwrap();

        let submitted = gateway.called(SUBMIT);
        assert_eq!(submitted["queued"], true, "{text:?}");
        assert_eq!(submitted["text"], text);
        assert_eq!(gateway.calls(STEER), 0);
        assert_eq!(harness.conversation("slow").queue.messages.len(), 1);
    }
}

/// The composer asks with what is in the field; what it sends has no space around it.
#[test]
fn the_composer_hears_that_a_skill_waits_also_with_space_before_it() {
    let gateway = FakeGateway::start(with_catalog(skills()));
    let harness = mid_turn(&gateway, "slow");

    let list = listed(&harness, " \n/notes for today ", "slow");

    assert!(list.waits && list.rows.is_empty());
}

#[test]
fn during_a_turn_any_other_text_still_steers() {
    for text in [
        "/usr/bin is a folder",
        "/nope",
        "/notesy",
        "see /notes",
        "notes",
    ] {
        let gateway = FakeGateway::start(with_catalog(skills()));
        let harness = mid_turn(&gateway, "slow");
        assert!(!listed(&harness, text, "slow").waits, "{text:?}");

        harness.core.send("slow".into(), text.into(), None).unwrap();

        assert_eq!(gateway.called(STEER)["text"], text);
        assert!(harness.conversation("slow").queue.messages.is_empty());
    }
}
