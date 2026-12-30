//! A reply that means "nothing to say": the gateway's marker. It is no message of the bot, and
//! leaves one quiet line at its place. The gateway stores it as it is, and in a plain session
//! streams it too (Hermes 1.0.5 and 1.1.2).

use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use crate::support::{Harness, transcript};
use ortzi_core::*;
use serde_json::{Value, json};

const QUIET: &str = "receipt: Stayed silent";
const BEFORE: [&str; 2] = ["user: Hello.", "reply: Hi, how can I help?"];
/// A session in alpha's project.
const SESSION: &str = "atlas-1";

fn hello() -> Vec<Value> {
    vec![
        row(1, "user", "Hello."),
        row(2, "assistant", "Hi, how can I help?"),
    ]
}

fn stored(gateway: &FakeGateway, id: &str, rows: Vec<Value>) {
    let mut state = gateway.state.lock().unwrap();
    state.rows.insert(id.to_string(), Value::Array(rows));
}

/// The bot chat: the greeting, then one question for each of these replies.
fn chat_with(replies: &[&str]) -> Harness {
    let gateway = FakeGateway::start(state("slow"));
    let mut rows = hello();
    for (number, reply) in replies.iter().enumerate() {
        let asked = 3 + 2 * number as u32;
        rows.push(row(asked, "user", "Anything new?"));
        rows.push(row(asked + 1, "assistant", reply));
    }
    stored(&gateway, CHAT, rows);
    opened(&gateway, CHAT)
}

/// The full text of every reply.
fn replies(conversation: &Conversation) -> Vec<String> {
    let texts = conversation.items.iter().filter_map(|i| match &i.body {
        ItemBody::Reply { markdown, .. } => Some(markdown.clone()),
        _ => None,
    });
    texts.collect()
}

#[test]
fn a_reply_that_is_the_marker_leaves_one_quiet_line_and_no_preview() {
    let markers = [
        "[SILENT]",
        "  [silent] ",
        "[ SILENT ]",
        "`[SILENT]`",
        "\u{200b}[SILENT]",
        "SILENT",
        "NO_REPLY",
        "No reply.",
        "静默",
        "【沉默】",
        "[审核]",
        "[SILENT]\n\nNothing new today.",
        "I looked at the feeds.\n\n[SILENT]",
    ];
    let harness = chat_with(&markers);

    let mut expected: Vec<&str> = BEFORE.to_vec();
    for _ in markers {
        expected.extend(["user: Anything new?", QUIET]);
    }
    assert_eq!(transcript(&harness.conversation(CHAT)), expected);
    assert_eq!(harness.bot("alpha").chat.preview, "Anything new?");
}

#[test]
fn a_message_that_only_quotes_the_marker_shows_as_it_is() {
    let messages = [
        "Answer [SILENT] when there is nothing to say.",
        "[SILENT] is the word for that.",
        "Silent retry succeeded.",
        "No, nothing came.",
        "It stayed\nsilent all night, the fan.",
    ];
    let harness = chat_with(&messages);

    assert_eq!(replies(&harness.conversation(CHAT))[1..], messages);
}

/// A turn of the gateway's own that adds nothing stores the marker after the reply that stands.
#[test]
fn a_marker_row_after_a_reply_adds_nothing_to_it() {
    let gateway = FakeGateway::start(state("slow"));
    let mut rows = hello();
    rows.extend([
        row(3, "user", "Build it."),
        row(4, "assistant", "The build passed."),
        row(5, "assistant", "[SILENT]"),
    ]);
    stored(&gateway, CHAT, rows);

    let harness = opened(&gateway, CHAT);

    let conversation = harness.conversation(CHAT);
    assert_eq!(replies(&conversation)[1..], ["The build passed."]);
    assert_eq!(conversation.items.len(), 4);
}

#[test]
fn another_bot_s_silent_message_leaves_no_line_of_its_own() {
    let gateway = FakeGateway::start(state("slow"));
    let mut rows = hello();
    let mut delivered = row(3, "user", "Message from 🤖 Juno (@beta): [SILENT]");
    delivered["display_kind"] = json!("internal_notification");
    rows.extend([delivered, row(4, "assistant", "[SILENT]")]);
    stored(&gateway, CHAT, rows);

    let harness = opened(&gateway, CHAT);

    assert_eq!(
        transcript(&harness.conversation(CHAT)),
        [BEFORE[0], BEFORE[1], QUIET]
    );
}

/// The reply texts that a shell was told to draw at any moment of a conversation.
fn drawn(harness: &Harness, id: &str) -> Vec<String> {
    let mut texts = Vec::new();
    for patch in harness.patches(id) {
        match patch.change {
            Change::ItemAdded { item } | Change::ItemReplaced { item, .. } => {
                if let ItemBody::Reply { markdown, .. } = item.body {
                    texts.push(markdown);
                }
            }
            Change::TextAppended { text, .. } => texts.push(text),
            _ => {}
        }
    }
    texts
}

/// Runs a turn in a session: the reply streams in these pieces, and the gateway stores it whole.
/// Returns the core once the turn ends, before the rows are read unless `rows_come`.
fn streamed(pieces: &[&str], rows_come: bool) -> Harness {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, SESSION);
    harness
        .core
        .send(SESSION.into(), "Go.".into(), None)
        .unwrap();
    let submission = gateway.called("prompt.submit")["submission_id"].clone();
    let say = |kind, payload| gateway.event(Some(SESSION), kind, payload);
    say("message.start", json!({"turn_id": "t1"}));
    let mut offset = 0;
    for piece in pieces {
        let delta = json!({"text": piece, "turn_id": "t1", "segment": 0, "offset": offset});
        say("message.delta", delta);
        offset += piece.encode_utf16().count();
    }
    let text = pieces.concat();
    if rows_come {
        let mut asked = row(1, "user", "Go.");
        asked["display_metadata"] = json!({"submission_id": submission});
        stored(&gateway, SESSION, vec![asked, row(2, "assistant", &text)]);
    }
    let persisted = json!({"submission_id": submission, "final_assistant_row_id": 2});
    let complete = json!({"text": text, "turn_id": "t1", "persisted_turn": persisted});
    say("message.complete", complete);
    say("session.info", json!({"running": false, "pending": []}));
    wait_for("the end of the turn", || {
        let lines = transcript(&harness.conversation(SESSION));
        harness.conversation(SESSION).status.is_none()
            && lines.len() == 2
            && !lines[1].starts_with("replying")
    });
    harness
}

#[test]
fn a_streaming_marker_never_shows() {
    for rows_come in [true, false] {
        let harness = streamed(&["[", "SI", "LENT", "]"], rows_come);

        assert_eq!(
            transcript(&harness.conversation(SESSION)),
            ["user: Go.", QUIET],
            "rows come: {rows_come}"
        );
        assert_eq!(drawn(&harness, SESSION), Vec::<String>::new());
    }
}

#[test]
fn a_closing_marker_does_not_show_while_it_streams() {
    let harness = streamed(&["All good.\n", "[SIL", "ENT]"], true);

    assert_eq!(
        transcript(&harness.conversation(SESSION)),
        ["user: Go.", QUIET]
    );
    assert_eq!(drawn(&harness, SESSION), ["All good."]);
}

/// The first word is held back while it could still be the marker.
#[test]
fn a_reply_that_begins_like_the_marker_shows_once_it_is_clear() {
    let harness = streamed(&["No", " problem."], true);

    assert_eq!(
        transcript(&harness.conversation(SESSION)),
        ["user: Go.", "reply: No problem."]
    );
    assert!(!drawn(&harness, SESSION).contains(&"No".to_string()));
}

#[test]
fn a_reply_that_is_one_of_the_first_letters_shows_when_it_is_whole() {
    for rows_come in [true, false] {
        let harness = streamed(&["No"], rows_come);

        assert_eq!(
            transcript(&harness.conversation(SESSION)),
            ["user: Go.", "reply: No"],
            "rows come: {rows_come}"
        );
    }
}

#[test]
fn a_silent_reply_while_the_conversation_is_closed_marks_nothing_unread() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = online(&gateway);
    harness.core.wait_loaded(CHAT, PATIENCE).unwrap();

    {
        let mut state = gateway.state.lock().unwrap();
        state.profiles[0]["canonical_session"]["last_active"] = json!(THEN + 60.0);
        state.profiles[0]["canonical_session"]["preview"] = json!("[SILENT]");
        let mut said = row(4, "assistant", "[SILENT]");
        said["timestamp"] = json!(THEN + 60.0);
        let rows = state.rows.get_mut(CHAT).unwrap().as_array_mut().unwrap();
        rows.extend([row(3, "user", "Anything new?"), said]);
    }
    gateway.event(None, "sessions.changed", json!({}));

    let asked = "user: Anything new?";
    wait_for_lines(&harness, CHAT, &[BEFORE[0], BEFORE[1], asked, QUIET]);
    assert!(!harness.bot("alpha").chat.unread);
    assert_eq!(harness.bot("alpha").chat.preview, "Anything new?");
}

/// The gateway counts every stored row as activity, so its read mark says unread.
#[test]
fn the_gateway_s_unread_mark_for_a_silent_reply_only_is_not_shown() {
    for id in [CHAT, SESSION] {
        for (before, unread) in [("Seen.", false), ("News.", true)] {
            let mut state = state("slow");
            let session = state.sessions.iter_mut().find(|s| s["id"] == id).unwrap();
            session["last_active"] = THEN.into();
            session["unread"] = true.into();
            session["last_read_at"] = (THEN - 100.0).into();
            let at = |id: u32, role: &str, text: &str, seconds_before: f64| {
                json!({"row_id": id, "role": role, "text": text,
                    "timestamp": THEN - seconds_before})
            };
            // "Seen." is older than the mark, "News." is newer.
            let said = if unread { 50.0 } else { 200.0 };
            state.rows.insert(
                id.to_string(),
                json!([
                    at(1, "user", "Go.", 210.0),
                    at(2, "assistant", before, said),
                    at(3, "user", "Again.", 40.0),
                    at(4, "assistant", "[SILENT]", 30.0),
                ]),
            );
            let gateway = FakeGateway::start(state);
            let harness = online(&gateway);
            let mark = |harness: &Harness| {
                if id == CHAT {
                    harness.bot("alpha").chat.unread
                } else {
                    harness.session("alpha", id).unwrap().unread
                }
            };

            harness.core.wait_loaded(id, PATIENCE).unwrap();
            // The mark of a bot chat is asked on its own: a later listing comes after it.
            if id == CHAT {
                let seen = |prefix: &str| {
                    let state = gateway.state.lock().unwrap();
                    state.seen.iter().filter(|r| r.starts_with(prefix)).count()
                };
                wait_for("the ask for the mark", || {
                    seen("get /api/sessions/chat-alpha") > 0
                });
                let listed = seen("get /api/profiles/sessions");
                gateway.event(None, "sessions.changed", json!({}));
                wait_for("another listing", || {
                    seen("get /api/profiles/sessions") > listed
                });
            }
            wait_for(&format!("the mark of {id} after {before}"), || {
                mark(&harness) == unread
            });
        }
    }
}

/// What the gateway lists as the preview of a bot chat is its newest message, marker included.
#[test]
fn a_listed_marker_is_no_preview() {
    let mut state = state("slow");
    state.profiles[0]["canonical_session"]["preview"] = json!("[SILENT]");
    state
        .refusals
        .insert("session.transcript".to_string(), "Not now".to_string());
    let gateway = FakeGateway::start(state);

    let harness = online(&gateway);

    assert_eq!(harness.bot("alpha").chat.preview, "");
}
