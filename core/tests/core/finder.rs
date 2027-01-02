//! The finder's rule of matching, through `search`. The cases are data, so that a port of the
//! rule can use the same list.

use crate::support::fake_gateway::{FakeGateway, State};
use crate::support::scene::{PATIENCE, THEN, online, profile, row, session};
use crate::support::{Harness, harness};
use ortzi_core::*;
use serde_json::{Value, json};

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

/// A gateway with one bot whose sessions are the two of a case.
fn with_rows(case: &Value, archived: bool) -> Harness {
    // The one that has to stand below is listed first: the order of the list must not decide.
    let rows = ["second", "first"].map(|name| {
        let row = &case[name];
        let minutes = row["minutes"].as_f64().unwrap();
        let mut listed = session(name, "alpha", row["title"].as_str().unwrap(), minutes);
        listed["preview"] = json!(row["preview"].as_str().unwrap_or("Go."));
        listed["archived"] = json!(archived);
        listed
    });
    let gateway = FakeGateway::start(State {
        profiles: vec![profile("alpha", None)],
        sessions: rows.into(),
        ..State::default()
    });
    online(&gateway)
}

#[test]
fn the_latest_active_comes_first_among_matches_of_a_kind() {
    for case in cases("recency") {
        let query = case["query"].as_str().unwrap();
        for archived in [false, true] {
            let results = with_rows(&case, archived).core.search(query.into());
            let titles: Vec<String> = if archived {
                results.more.into_iter().map(|r| r.title).collect()
            } else {
                results.sessions.into_iter().map(|r| r.title).collect()
            };
            let expected = ["first", "second"].map(|name| case[name]["title"].as_str().unwrap());
            assert_eq!(titles, expected, "{} (archived: {archived})", case["why"]);
        }
    }
}

#[test]
fn bot_chats_follow_the_same_rule() {
    // Alpha says the word first, the better match; beta was active later.
    let chats = [
        ("alpha", "Atlas is drawn.", 500.0),
        ("beta", "I drew the atlas.", 1.0),
    ];
    let at = |minutes: f64| THEN - minutes * 60.0;
    let profiles = chats.map(|(name, _, minutes)| {
        let mut bot = profile(name, None);
        bot["canonical_session"] =
            json!({"id": format!("chat-{name}"), "last_active": at(minutes)});
        bot
    });
    // A loaded chat takes its time from its newest message.
    let rows = chats.map(|(name, said, minutes)| {
        let mut said = row(1, "assistant", said);
        said["timestamp"] = json!(at(minutes));
        (format!("chat-{name}"), json!([said]))
    });
    let gateway = FakeGateway::start(State {
        profiles: profiles.into(),
        rows: rows.into(),
        ..State::default()
    });
    let harness = online(&gateway);
    for (name, _, _) in chats {
        let id = format!("chat-{name}");
        harness.core.wait_loaded(&id, PATIENCE).unwrap();
    }

    let found = harness.core.search("atlas".into()).bot_chats;

    let ids: Vec<&str> = found.iter().map(|r| r.bot_id.as_str()).collect();
    assert_eq!(ids, ["beta", "alpha"]);
}

fn ids(rows: &[FoundConversation]) -> Vec<String> {
    rows.iter().map(|r| r.conversation_id.clone()).collect()
}

#[test]
fn without_a_query_what_waits_for_him_stands_apart() {
    let results = harness().core.search(String::new());

    // First what needs him, the longest waiting first: `s_mer377` was active later than
    // `c_juno`. Then what is unread, the latest active first.
    assert_eq!(
        ids(&results.waiting),
        ["c_juno", "s_mer377", "c_orbit", "s_ortzi_stack"]
    );
    assert_eq!(
        ids(&results.recent),
        [
            "s_mer378",
            "s_ortzi_audit",
            "c_sentinel",
            "s_gift",
            "s_backup"
        ]
    );
    assert_eq!(
        ids(&results.bot_chats),
        ["c_civic", "c_ledger", "c_mirren", "c_vesta", "c_tinker"]
    );
    assert!(results.sessions.is_empty());
}

#[test]
fn the_unread_chat_on_screen_does_not_wait_unless_he_asked_for_it() {
    let harness = harness();
    harness.core.mark_unread("s_mer378".into()).unwrap();
    // `c_juno` needs him. The other two are unread and are read when he leaves them.
    for id in ["c_juno", "c_orbit", "s_mer378"] {
        harness.open(id);
    }

    let results = harness.core.search(String::new());

    assert_eq!(
        ids(&results.waiting),
        ["c_juno", "s_mer377", "s_ortzi_stack"]
    );
    // They stand as any other chat does.
    assert_eq!(
        ids(&results.recent),
        [
            "s_mer378",
            "s_ortzi_audit",
            "c_sentinel",
            "s_gift",
            "c_orbit"
        ]
    );

    // Marked unread by him while it is open: it stays unread when he leaves it, so it waits.
    harness.core.mark_unread("c_orbit".into()).unwrap();

    let results = harness.core.search(String::new());
    assert_eq!(
        ids(&results.waiting),
        ["c_juno", "s_mer377", "c_orbit", "s_ortzi_stack"]
    );
}

#[test]
fn every_unread_chat_waits_also_one_that_works() {
    let harness = harness();
    for id in ["s_mer378", "s_forms", "s_gift", "c_vesta", "s_parking"] {
        harness.core.mark_unread(id.into()).unwrap();
    }

    let results = harness.core.search(String::new());

    // No limit, and the latest active first.
    assert_eq!(
        ids(&results.waiting),
        [
            "c_juno",
            "s_mer377",
            "s_mer378",
            "s_gift",
            "c_orbit",
            "s_ortzi_stack",
            "s_parking",
            "c_vesta",
            "s_forms"
        ]
    );
    let working = &results.waiting[2];
    assert_eq!(working.conversation_id, "s_mer378");
    assert_eq!(working.mark, Mark::Working);
    assert_eq!(results.recent.len(), 5);
}

#[test]
fn an_archived_chat_does_not_wait() {
    let harness = harness();
    harness.core.mark_unread("s_forms".into()).unwrap();
    harness.core.archive("s_forms".into()).unwrap();

    let results = harness.core.search(String::new());

    assert!(!ids(&results.waiting).contains(&"s_forms".to_string()));
}

#[test]
fn a_bot_chat_without_activity_is_not_recent() {
    let gateway = FakeGateway::start(State {
        profiles: vec![profile("alpha", None), profile("beta", Some("chat-beta"))],
        sessions: vec![session("kept", "alpha", "Kept", 60.0)],
        ..State::default()
    });

    let results = online(&gateway).core.search(String::new());

    let recent: Vec<&str> = results.recent.iter().map(|r| r.bot_id.as_str()).collect();
    assert_eq!(recent, ["beta", "alpha"]);
    // Nothing waits: there is no group.
    assert!(results.waiting.is_empty());
    assert_eq!(results.recent[1].conversation_id, "kept");
    let chats: Vec<&str> = results
        .bot_chats
        .iter()
        .map(|r| r.bot_id.as_str())
        .collect();
    assert_eq!(chats, ["alpha"]);
}

#[test]
fn with_a_query_there_is_no_recent_or_waiting_group() {
    let results = harness().core.search("orbit".into());
    assert!(results.recent.is_empty());
    assert!(results.waiting.is_empty());
}

#[test]
fn an_archived_session_is_not_recent() {
    let gateway = FakeGateway::start(State {
        profiles: vec![profile("alpha", None)],
        sessions: vec![
            json!({
                "id": "gone", "profile": "alpha", "source": "local", "title": "Gone",
                "archived": true, "last_active": THEN,
            }),
            session("kept", "alpha", "Kept", 60.0),
        ],
        ..State::default()
    });

    let recent = online(&gateway).core.search(String::new()).recent;

    let ids: Vec<&str> = recent.iter().map(|r| r.conversation_id.as_str()).collect();
    assert_eq!(ids, ["kept"]);
}
