//! What was said: the finder's group "In messages", the message that a result opens at, and the
//! find in a chat.

use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use crate::support::fake_gateway::{FakeGateway, SEARCH, State};
use crate::support::scene::*;
use crate::support::{Harness, harness, transcript};
use ortzi_core::*;
use serde_json::{Value, json};

/// A session that no listing reads.
const LONG: &str = "atlas-1";
const LONG_FIXTURE: &str = "s_long";

/// A row of the gateway's search.
fn hit(id: &str, role: &str, snippet: &str) -> Value {
    json!({"session_id": id, "lineage_root": id, "role": role, "snippet": snippet})
}

fn searching(said: &[(&str, Value)]) -> FakeGateway {
    let mut state = state("slow");
    state
        .sessions
        .push(session("tide", "beta", "Tide tables", 1.5));
    state.said = said
        .iter()
        .map(|(p, v)| (p.to_string(), v.clone()))
        .collect();
    FakeGateway::start(state)
}

/// "chat-id: You: before[match]after", for each row.
fn rows(found: &FoundMessages) -> Vec<String> {
    let row = |row: &FoundMessage| {
        let who = if row.his { "You: " } else { "" };
        let (id, before, hit) = (&row.conversation_id, &row.before, &row.hit);
        format!("{id}: {who}{before}[{hit}]{}", row.after)
    };
    found.rows.iter().map(row).collect()
}

/// The last answer to `query`, once nothing more comes for it.
fn all_said(harness: &Harness, query: &str) -> FoundMessages {
    let last = || harness.said().pop().filter(|f| f.query == query && f.done);
    wait_for("the end of the search", || last().is_some());
    last().unwrap()
}

fn search(harness: &Harness, query: &str) -> FoundMessages {
    harness.core.search_messages(query.to_string());
    all_said(harness, query)
}

#[test]
fn the_local_results_do_not_wait_for_the_messages() {
    let harness = harness();
    harness.core.search_messages("heron".into());
    assert!(!harness.said().pop().unwrap().done, "it has only begun");
    let core = &harness.core;
    let local = core.search_with_commands("heron".into(), Vec::new());
    assert_eq!(local.sessions, []);

    harness.advance(1_000);
    let found = harness.said().pop().unwrap();
    assert!(found.done);
    let shown: Vec<_> = found
        .rows
        .iter()
        .map(|r| (r.title.as_str(), r.reason.as_deref()))
        .collect();
    // The latest active first, and an archived one says that it is.
    assert_eq!(
        shown,
        [
            ("MER-90 · Push notifications", Some("Archived")),
            ("Home server migration log", None),
        ]
    );
    assert!(found.rows[0].time_ms > found.rows[1].time_ms);
}

#[test]
fn a_chat_of_the_local_results_is_not_repeated() {
    let harness = harness();
    // "Backup schedule" is a title, and the home server's log says it.
    let local = harness
        .core
        .search_with_commands("backup".into(), Vec::new());
    let local: Vec<String> = local
        .sessions
        .into_iter()
        .map(|s| s.conversation_id)
        .collect();
    harness.core.search_messages("backup".into());
    harness.advance(1_000);

    let found = harness.said().pop().unwrap();
    let said: Vec<String> = found.rows.into_iter().map(|r| r.conversation_id).collect();
    assert!(said.contains(&LONG_FIXTURE.to_string()), "{said:?}");
    assert!(
        said.iter().all(|id| !local.contains(id)),
        "{said:?} and {local:?}"
    );
}

#[test]
fn every_bot_is_asked_once_for_what_he_typed_last() {
    let gateway = searching(&[]);
    let harness = online(&gateway);
    for typed in ["h", "he", "her", "hero", "heron"] {
        harness.core.search_messages(typed.into());
    }
    all_said(&harness, "heron");

    let asked = gateway
        .arrived()
        .into_iter()
        .filter(|(name, _)| name == SEARCH);
    let mut asked: Vec<(String, String)> = asked
        .map(|(_, p)| {
            (
                p["q"].as_str().unwrap().into(),
                p["profile"].as_str().unwrap().into(),
            )
        })
        .collect();
    // On a machine that is busy, the pause can pass between two letters.
    asked.retain(|(query, _)| query == "heron");
    asked.sort();
    let of = |bot: &str| ("heron".to_string(), bot.to_string());
    assert_eq!(asked, [of("alpha"), of("beta"), of("default")]);
}

#[test]
fn two_letters_ask_nothing_and_find_nothing() {
    let gateway = searching(&[("alpha", json!([hit("slow", "user", "an >>>ox<<<")]))]);
    let harness = online(&gateway);
    assert_eq!(search(&harness, "ox").rows, []);
    assert_eq!(gateway.calls(SEARCH), 0);
}

#[test]
fn an_answer_to_an_older_query_is_dropped() {
    let gateway = searching(&[("alpha", json!([hit("slow", "user", "a >>>heron<<<")]))]);
    let harness = online(&gateway);
    gateway.state.lock().unwrap().holding = vec![SEARCH.to_string()];
    harness.core.search_messages("heron".into());
    gateway.called(SEARCH);

    {
        let mut state = gateway.state.lock().unwrap();
        state.holding.clear();
        let row = hit("borealis-1", "assistant", "the >>>tide<<<");
        state.said.insert("alpha".into(), json!([row]));
    }
    let found = search(&harness, "tide");
    assert_eq!(rows(&found), ["borealis-1: the [tide]"]);
    let told = harness.said().len();
    gateway.release();
    thread::sleep(Duration::from_millis(100));
    let late = harness.said().split_off(told);
    assert!(late.iter().all(|f| f == &found), "{late:?}");
}

#[test]
fn the_rows_say_where_who_and_the_words() {
    let chat = json!({"session_id": "chat-beta-2", "lineage_root": "elsewhere",
                      "role": "assistant", "snippet": "At noon the >>>heron<<< is back."});
    let gateway = searching(&[
        (
            "alpha",
            json!([
                hit("borealis-1", "user", "Did the\n>>>Heron<<< `land`?"),
                hit(
                    "atlas-2",
                    "assistant",
                    "...a list:\n\n- the **grey >>>heron<<<** and [more](https://example.org)..."
                ),
            ]),
        ),
        (
            "beta",
            json!([hit("tide", "user", "Count each >>>heron<<<"), chat]),
        ),
    ]);
    // After a compression the chat goes on in another session, which is what the search names.
    gateway.state.lock().unwrap().profiles[1]["canonical_session"]["resolved_id"] =
        json!("chat-beta-2");
    let harness = online(&gateway);

    let found = search(&harness, "heron");
    assert_eq!(
        rows(&found),
        [
            "chat-beta: At noon the [heron] is back.",
            "tide: You: Count each [heron]",
            "atlas-2: …a list: the grey [heron] and more...",
            "borealis-1: You: Did the [Heron] land?",
        ]
    );
    let places: Vec<_> = found
        .rows
        .iter()
        .map(|r| (r.title.as_str(), r.path.as_str()))
        .collect();
    assert_eq!(places[0], ("Beta", "Bot chat"));
    assert_eq!(places[2], ("Draw the atlas", "Alpha › Atlas"));
    assert!(found.rows.iter().all(|row| row.words == "heron"));
}

#[test]
fn the_match_is_near_the_start_of_its_line() {
    let long = "one two three four five six seven eight nine ten >>>heron<<< after";
    let gateway = searching(&[("alpha", json!([hit("slow", "assistant", long)]))]);
    let harness = online(&gateway);
    let found = search(&harness, "heron");
    assert_eq!(rows(&found), ["slow: …seven eight nine ten [heron] after"]);
}

#[test]
fn a_chat_that_holds_only_some_of_the_words_opens_with_those() {
    let gateway = searching(&[("alpha", json!([hit("slow", "user", "a >>>heron<<< here")]))]);
    let harness = online(&gateway);
    let found = search(&harness, "heron pelican");
    assert_eq!(rows(&found), ["slow: You: a [heron] here"]);
    assert_eq!(found.rows[0].words, "heron");
}

#[test]
fn what_the_transcript_does_not_show_gives_no_row() {
    let hidden = [
        (
            "what a tool printed",
            hit("slow", "tool", "the >>>heron<<<"),
        ),
        (
            "a match on the title",
            json!({"session_id": "slow", "role": null, "snippet": "heron"}),
        ),
        (
            "a reply that says nothing",
            hit("slow", "assistant", "NO_REPLY\n>>>heron<<<"),
        ),
        (
            "a note of the gateway",
            hit(
                "slow",
                "user",
                "[IMPORTANT: Background process p1 finished (exit code 0)\n>>>heron<<<...",
            ),
        ),
        (
            "the arguments of a tool",
            hit(
                "slow",
                "assistant",
                r#"...{"name": "terminal", "arguments": "{\"command\": \"echo >>>heron<<<\"}..."#,
            ),
        ),
        (
            "the address of a link",
            hit(
                "slow",
                "assistant",
                "[here](https://example.org/>>>heron<<<)",
            ),
        ),
        (
            "a chat that is not listed",
            hit("cron-1", "user", "the >>>heron<<<"),
        ),
    ];
    for (what, hit) in hidden {
        let gateway = searching(&[("alpha", json!([hit]))]);
        let harness = online(&gateway);
        assert_eq!(search(&harness, "heron").rows, [], "{what}");
    }
}

#[test]
fn the_words_of_another_bot_are_not_his() {
    let peer = "Message from 🤖 beta (@beta): the >>>heron<<< is back";
    let gateway = searching(&[("alpha", json!([hit("slow", "user", peer)]))]);
    let harness = online(&gateway);
    assert_eq!(
        rows(&search(&harness, "heron")),
        ["slow: the [heron] is back"]
    );
}

#[test]
fn a_chat_whose_best_hit_is_tool_output_keeps_what_was_said_in_it() {
    let gateway = searching(&[
        (
            "alpha",
            json!([
                hit(LONG, "tool", ">>>heron<<< heron"),
                hit("slow", "user", "a >>>heron<<<")
            ]),
        ),
        ("beta", json!([hit("tide", "assistant", "the >>>heron<<<")])),
    ]);
    gateway.state.lock().unwrap().rows.insert(
        LONG.into(),
        json!([
            row(1, "user", "Is the heron there?"),
            row(2, "assistant", "The **heron** left."),
            row(3, "user", "Good."),
        ]),
    );
    let harness = online(&gateway);
    gateway.state.lock().unwrap().holding = vec!["session.transcript".to_string()];
    harness.core.search_messages("heron".into());

    // The other rows do not wait for the read.
    let first = ["slow: You: a [heron]", "tide: the [heron]"];
    let now = || harness.said().pop().unwrap();
    wait_for("the other rows", || rows(&now()) == first);
    assert!(!now().done);

    gateway.release();
    let found = all_said(&harness, "heron");
    assert_eq!(
        rows(&found),
        [first[0], first[1], "atlas-1: The [heron] left."]
    );
}

#[test]
fn a_bot_is_read_five_chats_at_most_for_one_search() {
    let mut state = state("slow");
    let ids: Vec<String> = (1..=7).map(|n| format!("tool-{n}")).collect();
    let more = ids.iter().map(|id| session(id, "alpha", "Tool talk", 9.0));
    state.sessions.extend(more);
    for id in &ids {
        state
            .rows
            .insert(id.clone(), json!([row(1, "user", "a heron")]));
    }
    let hits: Vec<Value> = ids
        .iter()
        .map(|id| hit(id, "tool", ">>>heron<<<"))
        .collect();
    state.said.insert("alpha".into(), json!(hits));
    let gateway = FakeGateway::start(state);
    let harness = online(&gateway);
    assert_eq!(search(&harness, "heron").rows.len(), 5);
}

#[test]
fn a_message_that_the_gateway_cut_is_his_only_when_it_is_known_to_be() {
    let cut = "...and then the >>>heron<<< came";
    let gateway = searching(&[(
        "alpha",
        json!([
            hit("atlas-1", "user", cut),
            hit("atlas-2", "user", cut),
            hit("slow", "user", cut)
        ]),
    )]);
    {
        let mut state = gateway.state.lock().unwrap();
        let note =
            "[IMPORTANT: Background process p1 finished (exit code 0)\nand then the heron came]";
        state.rows.insert(
            "atlas-1".into(),
            json!([row(1, "user", "We sat, and then the heron came")]),
        );
        state.rows.insert(
            "atlas-2".into(),
            json!([row(1, "user", note), row(2, "assistant", "No heron.")]),
        );
        state
            .rows
            .insert("slow".into(), json!([row(1, "user", "Newer.")]));
    }
    let harness = online(&gateway);
    assert_eq!(
        rows(&search(&harness, "heron")),
        [
            // Too old to be read: it can be a note, or of another bot.
            "slow: …and then the [heron] came",
            "atlas-1: You: We sat, and then the [heron] came",
            "atlas-2: No [heron].",
        ]
    );
}

/// The first roster of a start shows before the gateway has said what works.
#[test]
fn every_bot_is_asked_as_soon_as_it_shows() {
    let gateway = searching(&[("beta", json!([hit("tide", "user", "a >>>heron<<<")]))]);
    let statuses = "session.active_list";
    gateway.state.lock().unwrap().holding.push(statuses.into());
    let harness = connect(&gateway);
    wait_for("the first roster", || !harness.roster().bots.is_empty());

    let found = search(&harness, "heron");
    gateway.release();
    assert_eq!(rows(&found), ["tide: You: a [heron]"]);
}

#[test]
fn a_bot_that_fails_leaves_the_others() {
    let gateway = searching(&[
        ("alpha", Value::Null),
        ("beta", json!([hit("tide", "user", "a >>>heron<<<")])),
    ]);
    let harness = online(&gateway);
    assert_eq!(rows(&search(&harness, "heron")), ["tide: You: a [heron]"]);
}

#[test]
fn a_gateway_that_refuses_or_is_away_finds_nothing_and_says_so() {
    let gateway = searching(&[
        ("alpha", Value::Null),
        ("beta", Value::Null),
        ("default", Value::Null),
    ]);
    let harness = online(&gateway);
    assert_eq!(search(&harness, "heron").rows, []);

    gateway.state.lock().unwrap().down = true;
    gateway.drop_clients();
    let away = || {
        harness
            .roster()
            .connection
            .is_some_and(|c| c.state == ConnectionState::Offline)
    };
    wait_for("offline", away);
    assert_eq!(search(&harness, "pelican").rows, []);
}

fn long_talk(count: u32, said: &[(u32, &str)]) -> FakeGateway {
    let text = |n: u32| {
        let said = said.iter().find(|(at, _)| *at == n);
        said.map_or_else(|| format!("m{n}"), |(_, text)| text.to_string())
    };
    let rows: Vec<Value> = (1..=count).map(|n| row(n, "user", &text(n))).collect();
    let mut state: State = state("slow");
    state.rows.insert(LONG.into(), Value::Array(rows));
    FakeGateway::start(state)
}

/// `find_older` on a thread of its own, as a shell calls it.
fn seeking(harness: &Harness, text: &str, beyond: Option<String>) -> Receiver<Option<String>> {
    let (core, text) = (harness.core.clone(), text.to_string());
    let (sender, found) = channel();
    thread::spawn(move || sender.send(core.find_older(LONG.into(), text, beyond).unwrap()));
    found
}

fn said_in(harness: &Harness, id: &str) -> String {
    let items = harness.conversation(LONG).items;
    let at = items.iter().position(|item| item.id == id).unwrap();
    transcript(&harness.conversation(LONG))[at].clone()
}

#[test]
fn a_message_far_above_is_found_page_after_page() {
    let gateway = long_talk(
        900,
        &[(40, "A heron."), (450, "The héron!"), (890, "a her on")],
    );
    let harness = online(&gateway);
    // As a result of the finder: opened, and at once asked for its message.
    harness.core.open_conversation(LONG.into()).unwrap();
    let found = seeking(&harness, "heron", None)
        .recv_timeout(PATIENCE)
        .unwrap()
        .unwrap();
    assert_eq!(said_in(&harness, &found), "user: The héron!");
    assert_eq!(
        harness.conversation(LONG).items.len(),
        600,
        "no more pages than it takes"
    );

    let next = seeking(&harness, "heron", Some(found))
        .recv_timeout(PATIENCE)
        .unwrap()
        .unwrap();
    assert_eq!(said_in(&harness, &next), "user: A heron.");
    let none = seeking(&harness, "heron", Some(next))
        .recv_timeout(PATIENCE)
        .unwrap();
    assert_eq!(none, None);
}

#[test]
fn leaving_the_chat_or_looking_for_other_words_ends_the_search() {
    type End = fn(&OrtziCore);
    let ends: [End; 2] = [
        |core| core.close_conversation(LONG.into()).unwrap(),
        |core| drop(core.find_in_chat(LONG.into(), "tide".into()).unwrap()),
    ];
    for end in ends {
        let gateway = long_talk(900, &[(40, "A heron.")]);
        let harness = opened(&gateway, LONG);
        gateway.calls("session.transcript");
        gateway.state.lock().unwrap().holding = vec!["session.transcript".to_string()];
        let found = seeking(&harness, "heron", None);
        // A page of the search has a cursor. A late read of the newest rows has none.
        let older = |call: &Value| call["cursor"].is_string();
        while !older(&gateway.called("session.transcript")) {}
        end(&harness.core);
        assert_eq!(found.recv_timeout(PATIENCE), Ok(None));

        // The page that was on its way comes, and no other is asked for.
        gateway.release();
        wait_for("the page", || harness.conversation(LONG).items.len() == 400);
        let mut asked = gateway.arrived().into_iter();
        assert!(!asked.any(|(method, call)| method == "session.transcript" && older(&call)));
    }
}

#[test]
fn a_page_that_does_not_come_ends_the_search() {
    let gateway = long_talk(900, &[(40, "A heron.")]);
    let harness = opened(&gateway, LONG);
    let refusal = ("session.transcript".to_string(), "busy".to_string());
    gateway.state.lock().unwrap().refusals.extend([refusal]);
    let found = seeking(&harness, "heron", None).recv_timeout(PATIENCE);
    assert_eq!(found, Ok(None));
    assert!(
        harness.conversation(LONG).has_older,
        "it can be tried again"
    );
}

#[test]
fn a_find_counts_the_messages_by_what_they_show() {
    let texts = [
        "The heron is back.",
        "HERON plan",
        "un h\u{e9}ron, a plan",
        "`heron --plan`",
        "```sh\nheron\n```\nThe pla\u{301}n",
        "nothing",
    ];
    let mut talk: Vec<Value> = (1..).zip(texts).map(|(n, t)| row(n, "user", t)).collect();
    talk.push(row(
        7,
        "assistant",
        "A **he**ron, see [this](https://example.org/plan).",
    ));
    talk.push(row(
        8,
        "user",
        "Message from 🤖 beta (@beta): plan the heron",
    ));
    let mut state = state("slow");
    state.rows.insert(LONG.into(), json!(talk));
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, LONG);
    let found = |text: &str| -> Vec<String> {
        let found = harness.core.find_in_chat(LONG.into(), text.into()).unwrap();
        found.iter().map(|id| said_in(&harness, id)).collect()
    };

    assert_eq!(found("heron").len(), 7);
    assert_eq!(
        found("HERON")[0],
        "peer Beta: plan the heron",
        "the newest first"
    );
    // Every word, in any order, and not the address of a link.
    assert_eq!(found("plan heron").len(), 5);
    assert_eq!(found("  "), Vec::<String>::new());
    assert_eq!(
        found("sh"),
        Vec::<String>::new(),
        "the language of a code block does not show"
    );
}

#[test]
fn the_fixture_has_a_result_far_above_in_the_long_chat() {
    let harness = harness();
    harness.core.search_messages("heron".into());
    harness.advance(1_000);
    let found = rows(&harness.said().pop().unwrap());
    let far = "s_long: You: Keep the [heron] camera on the old disk until spring.";
    assert!(found.iter().any(|row| row == far), "{found:?}");

    harness.open(LONG_FIXTURE);
    let core = &harness.core;
    let mine = core
        .find_older(LONG_FIXTURE.into(), "heron".into(), None)
        .unwrap();
    let list = core
        .find_older(LONG_FIXTURE.into(), "heron".into(), mine.clone())
        .unwrap();
    let all = core
        .find_in_chat(LONG_FIXTURE.into(), "heron".into())
        .unwrap();
    assert_eq!(all, [mine.unwrap(), list.unwrap()]);
}
