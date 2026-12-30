//! The finder's rule of matching, through `search`. The cases are data, so that a port of the
//! rule can use the same list.

mod support;

use ortzi_core::*;
use serde_json::Value;
use support::{Harness, harness};

fn cases(kind: &str) -> Vec<Value> {
    let all: Value = serde_json::from_str(include_str!("finder_cases.json")).unwrap();
    all[kind].as_array().unwrap().clone()
}

/// The ids of the commands that match, the best first. A command's id is its label here.
fn ranked(harness: &Harness, query: &str, labels: &[&str]) -> Vec<String> {
    let commands = labels.iter().map(|label| SearchCommand {
        id: label.to_string(),
        label: label.to_string(),
        words: None,
    });
    let found = harness
        .core
        .search_with_commands(query.into(), commands.collect());
    found.commands
}

#[test]
fn a_text_matches_or_not_as_the_cases_say() {
    let harness = harness();
    let wrong: Vec<String> = cases("matches")
        .iter()
        .filter(|case| {
            let (query, text) = (
                case["query"].as_str().unwrap(),
                case["text"].as_str().unwrap(),
            );
            ranked(&harness, query, &[text]).is_empty() == case["matches"].as_bool().unwrap()
        })
        .map(|case| format!("{case}"))
        .collect();
    assert_eq!(wrong, Vec::<String>::new());
}

#[test]
fn the_better_match_comes_first_as_the_cases_say() {
    let harness = harness();
    let wrong: Vec<String> = cases("order")
        .iter()
        .filter(|case| {
            let text = |key: &str| case[key].as_str().unwrap().to_string();
            let (better, worse) = (text("better"), text("worse"));
            // Offered the wrong way round, so that the order comes from the ranking.
            ranked(&harness, &text("query"), &[&worse, &better]) != [better.clone(), worse]
        })
        .map(|case| format!("{case}"))
        .collect();
    assert_eq!(wrong, Vec::<String>::new());
}

#[test]
fn a_command_also_matches_its_extra_words() {
    let harness = harness();
    let command = SearchCommand {
        id: "shortcuts".into(),
        label: "Keyboard shortcuts".into(),
        words: Some("help keys".into()),
    };

    let found = harness
        .core
        .search_with_commands("help".into(), vec![command.clone()]);
    assert_eq!(found.commands, ["shortcuts"]);

    let found = harness.core.search_with_commands("".into(), vec![command]);
    assert_eq!(found.commands, Vec::<String>::new());
}

#[test]
fn equal_matches_show_the_newer_first() {
    let harness = harness();
    let titles = |query: &str| -> Vec<String> {
        let sessions = harness.core.search(query.into()).sessions;
        sessions.into_iter().map(|s| s.title).collect()
    };
    // Each has the two words at the same places of its title.
    assert_eq!(
        titles("saved views"),
        [
            "MER-378 · Saved views: server",
            "MER-366 · Saved views: contract"
        ]
    );
}
