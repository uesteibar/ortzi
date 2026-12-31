//! Each message that a bot says in a turn is an item of its own with its own time, the same
//! while the turn runs as from the stored rows.

use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use crate::support::{Harness, transcript};
use ortzi_core::*;
use serde_json::{Value, json};
use std::thread::sleep;
use std::time::Duration;

const SESSION: &str = "atlas-1";
const QUIET: &str = "receipt: Stayed silent";

const PAUSE_MS: i64 = 20;

/// Lets the clock of the device, which dates what it hears, move on.
fn pause() {
    sleep(Duration::from_millis(PAUSE_MS.unsigned_abs()));
}

/// A row said this many seconds before `THEN`.
fn at(id: u32, role: &str, text: &str, seconds_before: f64) -> Value {
    json!({"row_id": id, "role": role, "text": text, "timestamp": THEN - seconds_before})
}

fn times(harness: &Harness, id: &str) -> Vec<i64> {
    let items = harness.conversation(id).items.into_iter();
    items.map(|i| i.time_ms).collect()
}

fn stored(rows: Value) -> Harness {
    let mut state = state("slow");
    state.rows.insert(SESSION.to_string(), rows);
    opened(&FakeGateway::start(state), SESSION)
}

/// A turn that was sent from here.
struct Turn {
    gateway: FakeGateway,
    harness: Harness,
    submission: Value,
}

impl Turn {
    fn started() -> Self {
        let gateway = FakeGateway::start(state("slow"));
        let harness = opened(&gateway, SESSION);
        harness
            .core
            .send(SESSION.into(), "Go.".into(), None)
            .unwrap();
        let submission = gateway.called("prompt.submit")["submission_id"].clone();
        gateway.event(Some(SESSION), "message.start", json!({"turn_id": "t1"}));
        Self {
            gateway,
            harness,
            submission,
        }
    }

    fn delta(&self, segment: u32, text: &str) {
        let payload = json!({"text": text, "turn_id": "t1", "segment": segment, "offset": 0});
        self.gateway.event(Some(SESSION), "message.delta", payload);
    }

    fn seal(&self, segment: u32, text: &str) {
        let payload = json!({"text": text, "turn_id": "t1", "segment": segment});
        self.gateway
            .event(Some(SESSION), "message.interim", payload);
    }

    fn reads(&self, lines: &[&str]) {
        wait_for_lines(&self.harness, SESSION, lines);
    }

    /// The gateway saves these rows after his, and ends the turn.
    fn ends(&self, said: Vec<Value>, final_text: &str) {
        let mut asked = at(1, "user", "Go.", 100.0);
        asked["display_metadata"] = json!({"submission_id": self.submission});
        let last = said.last().expect("a row")["row_id"].clone();
        let mut rows = vec![asked];
        rows.extend(said);
        let mut state = self.gateway.state.lock().unwrap();
        state.rows.insert(SESSION.to_string(), Value::Array(rows));
        drop(state);
        let persisted = json!({
            "submission_id": self.submission, "final_assistant_row_id": last,
        });
        let payload = json!({"text": final_text, "persisted_turn": persisted});
        self.gateway
            .event(Some(SESSION), "message.complete", payload);
        wait_for("the end", || status(&self.harness, SESSION).is_none());
    }
}

#[test]
fn each_message_of_a_reply_has_the_time_of_its_row() {
    let harness = stored(json!([
        at(1, "user", "Go.", 100.0),
        at(2, "assistant", "Checking.", 90.0),
        at(3, "tool", "{}", 50.0),
        at(4, "assistant", "Done.", 10.0),
    ]));

    assert_eq!(
        transcript(&harness.conversation(SESSION)),
        ["user: Go.", "reply: Checking.", "reply: Done."]
    );
    let ms = |seconds_before: f64| ((THEN - seconds_before) * 1000.0) as i64;
    assert_eq!(times(&harness, SESSION), [ms(100.0), ms(90.0), ms(10.0)]);
}

#[test]
fn the_items_of_a_live_turn_keep_their_ids_when_its_rows_replace_it() {
    let turn = Turn::started();
    turn.delta(0, "Checking.");
    turn.seal(0, "Checking.");
    turn.reads(&["user: Go.", "reply: Checking."]);
    pause();
    turn.delta(1, "\n\nStill on it.");
    turn.seal(1, "Still on it.");
    turn.reads(&["user: Go.", "reply: Checking.", "reply: Still on it."]);
    pause();
    turn.delta(2, "\n\nDone.");
    let lines = [
        "user: Go.",
        "reply: Checking.",
        "reply: Still on it.",
        "replying: Done.",
    ];
    turn.reads(&lines);
    let live = ids(&turn.harness, SESSION);
    let heard = times(&turn.harness, SESSION);

    turn.ends(
        vec![
            at(2, "assistant", "Checking.", 90.0),
            at(3, "assistant", "Still on it.", 60.0),
            at(4, "assistant", "Done.", 10.0),
        ],
        "Done.",
    );

    let apart = heard[1..].windows(2).all(|w| w[1] - w[0] >= PAUSE_MS);
    assert!(apart, "{heard:?}");
    let ended = [lines[0], lines[1], lines[2], "reply: Done."];
    wait_for_lines(&turn.harness, SESSION, &ended);
    assert_eq!(ids(&turn.harness, SESSION), live);
}

/// The gateway seals no segment with `display.interim_assistant_messages` off, or when it has
/// delivered the same text before.
#[test]
fn messages_that_came_as_one_segment_split_when_the_rows_arrive() {
    let turn = Turn::started();
    turn.delta(0, "Checking.\n\nDone.");
    turn.reads(&["user: Go.", "replying: Checking."]);
    let first = ids(&turn.harness, SESSION);

    turn.ends(
        vec![
            at(2, "assistant", "Checking.", 90.0),
            at(3, "assistant", "Done.", 10.0),
        ],
        "Done.",
    );

    turn.reads(&["user: Go.", "reply: Checking.", "reply: Done."]);
    assert_eq!(ids(&turn.harness, SESSION)[..2], first[..]);
}

#[test]
fn a_marker_among_the_messages_adds_no_item_live_or_stored() {
    let turn = Turn::started();
    turn.delta(0, "[SILENT]");
    turn.seal(0, "[SILENT]");
    turn.delta(1, "\n\nFound it.");
    turn.seal(1, "Found it.");
    turn.delta(2, "\n\n[SIL");
    turn.reads(&["user: Go.", "reply: Found it."]);
    let live = ids(&turn.harness, SESSION);

    turn.ends(
        vec![
            at(2, "assistant", "[SILENT]", 90.0),
            at(3, "assistant", "Found it.", 60.0),
            at(4, "assistant", "[SILENT]", 10.0),
        ],
        "[SILENT]",
    );

    turn.reads(&["user: Go.", "reply: Found it."]);
    assert_eq!(ids(&turn.harness, SESSION), live);
}

#[test]
fn a_turn_of_markers_only_leaves_one_quiet_line() {
    let harness = stored(json!([
        at(1, "user", "Go.", 100.0),
        at(2, "assistant", "[SILENT]", 90.0),
        at(3, "assistant", "NO_REPLY", 10.0),
    ]));

    assert_eq!(
        transcript(&harness.conversation(SESSION)),
        ["user: Go.", QUIET]
    );
}

/// The first new one of a session with this read mark, or none that the gateway knows.
fn first_new(rows: Value, read_before: Option<f64>) -> Option<String> {
    let mut state = state("slow");
    let session = state.sessions.iter_mut().find(|s| s["id"] == SESSION);
    let session = session.expect("a session of the scene");
    session["last_active"] = THEN.into();
    if let Some(read_before) = read_before {
        session["unread"] = true.into();
        session["last_read_at"] = (THEN - read_before).into();
    }
    state.rows.insert(SESSION.to_string(), rows);
    let gateway = FakeGateway::start(state);
    let harness = online(&gateway);
    if read_before.is_none() {
        harness.core.mark_unread(SESSION.into()).unwrap();
    }
    harness.core.open_conversation(SESSION.into()).unwrap();
    harness.core.wait_loaded(SESSION, PATIENCE).unwrap();
    let conversation = harness.conversation(SESSION);
    let first = conversation.first_new_item_id?;
    let item = conversation.items.into_iter().find(|i| i.id == first)?;
    match item.body {
        ItemBody::Reply { markdown, .. } => Some(markdown),
        _ => None,
    }
}

fn two_replies() -> Value {
    json!([
        at(1, "user", "Go.", 100.0),
        at(2, "assistant", "Before.", 90.0),
        at(3, "user", "More.", 80.0),
        at(4, "assistant", "Checking.", 70.0),
        at(5, "assistant", "Halfway.", 40.0),
        at(6, "assistant", "Done.", 10.0),
    ])
}

#[test]
fn what_is_new_starts_at_the_first_message_after_what_he_has_seen() {
    assert_eq!(
        first_new(two_replies(), Some(50.0)).as_deref(),
        Some("Halfway.")
    );
}

#[test]
fn what_is_new_starts_above_the_last_reply_when_what_he_has_seen_is_not_known() {
    assert_eq!(first_new(two_replies(), None).as_deref(), Some("Checking."));
}

#[test]
fn the_preview_of_a_bot_is_the_last_message_of_its_reply() {
    let mut state = state("slow");
    state.rows.insert(
        CHAT.to_string(),
        json!([
            at(1, "user", "Go.", 100.0),
            at(2, "assistant", "Checking.", 90.0),
            at(3, "assistant", "Done.", 10.0),
        ]),
    );
    let harness = online(&FakeGateway::start(state));
    harness.core.open_conversation(CHAT.into()).unwrap();
    harness.core.wait_loaded(CHAT, PATIENCE).unwrap();

    assert_eq!(harness.bot("alpha").chat.preview, "Done.");
}

#[test]
fn a_steer_that_cuts_a_segment_dates_the_part_below_by_its_own_first_text() {
    let turn = Turn::started();
    turn.delta(0, "One.");
    turn.reads(&["user: Go.", "replying: One."]);
    pause();
    turn.harness
        .core
        .send(SESSION.into(), "Also two.".into(), None)
        .unwrap();
    turn.gateway.called("session.redirect");
    pause();
    let more = json!({"text": " Two.", "turn_id": "t1", "segment": 0, "offset": 4});
    turn.gateway.event(Some(SESSION), "message.delta", more);
    turn.reads(&[
        "user: Go.",
        "reply: One.",
        "steer: Also two.",
        "replying: Two.",
    ]);

    let times = times(&turn.harness, SESSION);
    assert!(times[3] - times[1] >= 2 * PAUSE_MS, "{times:?}");
}

/// The row of a message that another bot delivered.
fn delivered(id: u32, text: &str) -> Value {
    let mut row = at(id, "user", text, 100.0);
    row["display_kind"] = json!("internal_notification");
    row
}

#[test]
fn only_the_first_message_of_a_reply_says_whom_it_replies_to() {
    let harness = stored(json!([
        delivered(1, "Message from 🤖 beta (@beta): Can you look?"),
        at(2, "assistant", "Looking.", 90.0),
        at(3, "assistant", "Found it.", 10.0),
    ]));

    assert_eq!(
        transcript(&harness.conversation(SESSION))[1..],
        ["reply to Beta: Looking.", "reply: Found it."]
    );
}
