//! What he has seen: the first reply that he has not seen is named when he opens a
//! conversation, by the gateway's read mark where a session has one.

use crate::support::Harness;
use crate::support::fake_gateway::{FakeGateway, READ_MARK};
use crate::support::scene::*;
use ortzi_core::ItemBody;
use serde_json::{Value, json};

/// A session in alpha's project.
const SESSION: &str = "atlas-1";

fn at(id: u32, role: &str, text: &str, seconds_before: f64) -> Value {
    json!({"row_id": id, "role": role, "text": text, "timestamp": THEN - seconds_before})
}

/// Three replies, at 200, 40 and 20 seconds before the session was last active.
fn talk() -> Value {
    json!([
        at(1, "user", "Go.", 210.0),
        at(2, "assistant", "Seen.", 200.0),
        at(3, "user", "More.", 50.0),
        at(4, "assistant", "First new.", 40.0),
        at(5, "user", "And?", 30.0),
        at(6, "assistant", "Second new.", 20.0),
    ])
}

/// The gateway with the talk in a session, and what it says of that session's read mark.
fn marked(id: &str, unread: bool, read_before: f64) -> FakeGateway {
    let mut state = state("slow");
    let session = state.sessions.iter_mut().find(|s| s["id"] == id);
    let session = session.expect("a session of the scene");
    session["last_active"] = THEN.into();
    session["unread"] = unread.into();
    session["last_read_at"] = (THEN - read_before).into();
    state.rows.insert(id.to_string(), talk());
    FakeGateway::start(state)
}

/// The text of the reply that the conversation names as the first new one.
fn first_new(harness: &Harness, id: &str) -> Option<String> {
    let conversation = harness.conversation(id);
    let first = conversation.first_new_item_id?;
    let item = conversation.items.into_iter().find(|i| i.id == first)?;
    match item.body {
        ItemBody::Reply { markdown, .. } => Some(markdown),
        _ => None,
    }
}

/// The mutations of the sidebar, as (session, unread).
fn written(gateway: &FakeGateway) -> (String, bool) {
    loop {
        let params = gateway.called("session.mutate");
        if params["operation"] == "sidebar" {
            let id = params["session_id"].as_str().unwrap().to_string();
            return (id, params["payload"]["unread"].as_bool().unwrap());
        }
    }
}

/// The scene's bots that have a chat: alpha and beta.
const BOT_CHATS: usize = 2;

/// The sessions whose read mark was asked for, one entry per ask.
fn asked(gateway: &FakeGateway) -> Vec<String> {
    let state = gateway.state.lock().unwrap();
    let ids = state.seen.iter().filter_map(|request| {
        let path = request.strip_prefix("get /api/sessions/")?;
        path.split('?').next()
    });
    ids.filter(|id| !id.contains('/'))
        .map(str::to_string)
        .collect()
}

/// How many times the roster was read.
fn readings(gateway: &FakeGateway) -> usize {
    let state = gateway.state.lock().unwrap();
    let lists = state.seen.iter();
    lists
        .filter(|r| r.starts_with("get /api/profiles/sessions"))
        .count()
}

/// Has the gateway say that something changed, and waits until the roster is read again.
fn read_again(gateway: &FakeGateway) {
    let before = readings(gateway);
    gateway.event(None, "sessions.changed", json!({}));
    wait_for("another roster reading", || readings(gateway) > before);
}

#[test]
fn a_bot_chat_s_read_mark_is_asked_again_only_for_a_new_message() {
    let gateway = marked(CHAT, true, 100.0);
    let harness = online(&gateway);
    wait_for("the unread mark", || harness.bot("alpha").chat.unread);
    wait_for("an ask for every bot chat", || {
        asked(&gateway).len() == BOT_CHATS
    });

    read_again(&gateway);
    read_again(&gateway);
    gateway.state.lock().unwrap().profiles[0]["canonical_session"]["last_active"] =
        (THEN + 60.0).into();
    read_again(&gateway);

    // The ask for the new message is the only one since the connect, so the two readings
    // before it, with nothing new, asked for none.
    wait_for("the ask for the new message", || {
        asked(&gateway).len() > BOT_CHATS
    });
    assert_eq!(asked(&gateway).len(), BOT_CHATS + 1);
    assert_eq!(asked(&gateway).last().map(String::as_str), Some(CHAT));
}

#[test]
fn the_roster_does_not_wait_for_the_read_marks() {
    let gateway = marked(CHAT, true, 100.0);
    gateway.state.lock().unwrap().holding = vec![READ_MARK.to_string()];

    let harness = online(&gateway);

    // All are asked while none is answered.
    wait_for("an ask for every bot chat", || {
        asked(&gateway).len() == BOT_CHATS
    });
    assert!(!harness.bot("alpha").chat.unread);
    gateway.release();
    wait_for("the unread mark", || harness.bot("alpha").chat.unread);
}

#[test]
fn opening_names_the_first_reply_after_the_gateway_s_mark() {
    let gateway = marked(SESSION, true, 100.0);
    let harness = opened(&gateway, SESSION);

    wait_for("the first new reply", || {
        first_new(&harness, SESSION).as_deref() == Some("First new.")
    });
}

#[test]
fn a_session_that_the_gateway_calls_read_names_none() {
    let gateway = marked(SESSION, false, 0.0);
    let harness = opened(&gateway, SESSION);

    assert_eq!(harness.conversation(SESSION).items.len(), 6);
    assert_eq!(first_new(&harness, SESSION), None);
}

#[test]
fn a_bot_chat_that_was_not_read_is_unread_after_a_start() {
    let gateway = marked(CHAT, true, 100.0);
    let harness = online(&gateway);

    wait_for("the unread mark", || harness.bot("alpha").chat.unread);
    harness.core.open_conversation(CHAT.into()).unwrap();
    harness.core.wait_loaded(CHAT, PATIENCE).unwrap();
    wait_for("the first new reply", || {
        first_new(&harness, CHAT).as_deref() == Some("First new.")
    });
}

/// The mark of a bot chat is asked for on its own, so its answer, the time before he read, can
/// come after the rows.
#[test]
fn a_chat_that_he_leaves_before_it_is_read_again_stays_read() {
    let gateway = marked(CHAT, true, 100.0);
    gateway.state.lock().unwrap().holding = vec![READ_MARK.to_string()];
    let harness = online(&gateway);
    wait_for("the rows of the chat", || {
        harness.bot("alpha").chat.preview == "Second new."
    });
    gateway.release();
    wait_for("the unread mark", || harness.bot("alpha").chat.unread);
    {
        let mut state = gateway.state.lock().unwrap();
        // The mark that is asked again after he left waits too: the page alone must not turn it.
        state.holding = vec!["session.transcript".to_string(), READ_MARK.to_string()];
        // Not a reply, to show when the page that is held has arrived.
        let rows = state.rows.get_mut(CHAT).unwrap().as_array_mut().unwrap();
        rows.push(at(7, "user", "Thanks.", 10.0));
    }

    harness.core.open_conversation(CHAT.into()).unwrap();
    wait_for("the read of the chat", || {
        !gateway.state.lock().unwrap().held.is_empty()
    });
    harness.core.close_conversation(CHAT.into()).unwrap();
    gateway.let_go(false);

    wait_for("the page that was held", || {
        harness.conversation(CHAT).items.len() == 7
    });
    assert!(!harness.bot("alpha").chat.unread);
}

/// The row of the session in the roster.
fn listed(harness: &Harness) -> ortzi_core::SessionRow {
    harness.session("alpha", SESSION).expect("the session")
}

#[test]
fn a_chat_that_he_leaves_before_its_first_rows_stays_read() {
    let gateway = marked(SESSION, true, 100.0);
    gateway.state.lock().unwrap().holding = vec!["session.transcript".to_string()];
    let harness = connect(&gateway);
    wait_for("the bot", || !harness.roster().bots.is_empty());
    wait_for("the unread mark", || {
        let row = harness.session("alpha", SESSION);
        row.is_some_and(|row| row.unread)
    });

    harness.core.open_conversation(SESSION.into()).unwrap();
    wait_for("the read of the chat", || {
        !gateway.state.lock().unwrap().held.is_empty()
    });
    harness.core.close_conversation(SESSION.into()).unwrap();
    assert_eq!(written(&gateway), (SESSION.to_string(), false));
    gateway.release();

    wait_for("the page that was held", || {
        !harness.conversation(SESSION).items.is_empty()
    });
    assert!(!listed(&harness).unread);
}

#[test]
fn a_reply_that_he_watched_end_is_not_unread_when_its_rows_arrive() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = mid_turn(&gateway, SESSION);
    {
        // Both after the time that the session was last active when it was listed.
        let mut rows = [
            at(1, "user", "Go.", -20.0),
            at(2, "assistant", "First.", -30.0),
        ];
        let bubble = harness.conversation(SESSION).items[0].id.clone();
        let submission = bubble.strip_prefix("u:").expect("his message");
        rows[0]["display_metadata"] = json!({"submission_id": submission});
        let mut state = gateway.state.lock().unwrap();
        state.holding = vec!["session.transcript".to_string()];
        state.rows.insert(SESSION.to_string(), json!(rows));
    }
    let ended = json!({"turn_id": "t1", "persisted_turn": {"final_assistant_row_id": 2}});
    gateway.event(Some(SESSION), "message.complete", ended);
    wait_for("the read of the session", || {
        !gateway.state.lock().unwrap().held.is_empty()
    });

    harness.core.close_conversation(SESSION.into()).unwrap();
    gateway.release();

    wait_for_lines(&harness, SESSION, &["user: Go.", "reply: First."]);
    assert!(!harness.session("alpha", SESSION).unwrap().unread);
}

#[test]
fn closing_a_conversation_tells_the_gateway_that_he_read_it() {
    let gateway = marked(SESSION, false, 0.0);
    let harness = opened(&gateway, SESSION);

    harness.core.close_conversation(SESSION.into()).unwrap();

    assert_eq!(written(&gateway), (SESSION.to_string(), false));
}

#[test]
fn marking_it_unread_is_told_to_the_gateway_and_closing_keeps_it() {
    let gateway = marked(SESSION, false, 0.0);
    let harness = opened(&gateway, SESSION);

    harness.core.mark_unread(SESSION.into()).unwrap();
    assert_eq!(written(&gateway), (SESSION.to_string(), true));
    harness.core.close_conversation(SESSION.into()).unwrap();
    harness.core.mark_read(SESSION.into()).unwrap();

    // The next thing that is written is his own word, so closing wrote nothing.
    assert_eq!(written(&gateway), (SESSION.to_string(), false));
}

#[test]
fn a_turn_that_ends_while_he_looks_is_told_as_read() {
    let gateway = FakeGateway::start(state("slow"));
    let _harness = mid_turn(&gateway, SESSION);

    gateway.event(Some(SESSION), "message.complete", json!({"turn_id": "t1"}));

    assert_eq!(written(&gateway), (SESSION.to_string(), false));
}

/// The gateway keeps no mark of a session that nobody marked: the core remembers.
#[test]
fn without_a_mark_the_first_of_the_replies_that_came_while_closed_is_named() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = online(&gateway);
    {
        let mut state = gateway.state.lock().unwrap();
        state.rows.insert(
            CHAT.to_string(),
            json!([
                row(1, "user", "Hello."),
                row(2, "assistant", "Hi, how can I help?"),
                at(3, "user", "More.", -20.0),
                at(4, "assistant", "First new.", -30.0),
                at(5, "user", "And?", -40.0),
                at(6, "assistant", "Second new.", -50.0),
            ]),
        );
        state.profiles[0]["canonical_session"]["last_active"] = (THEN + 60.0).into();
    }
    gateway.event(None, "sessions.changed", json!({}));
    wait_for("the unread mark", || harness.bot("alpha").chat.unread);

    harness.core.open_conversation(CHAT.into()).unwrap();

    wait_for("the first new reply", || {
        first_new(&harness, CHAT).as_deref() == Some("First new.")
    });
}
