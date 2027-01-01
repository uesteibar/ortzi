//! A turn with more stored rows than one page: the newest page does not hold its message.
//! A page is the newest rows of the chat. The rows of tools have no id.

use ortzi_core::ApprovalDecision;
use serde_json::{Value, json};

use crate::one_shot::{EPOCH, ID, event, reconnect, say};
use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use crate::support::{Harness, transcript};

/// The tools between two messages of the turn. Two of these and the rest make three pages.
const BLOCK: u32 = 250;
const PROMPT: u32 = 10;
const FINAL: u32 = 900;

/// A message that started a turn, with what the gateway says of who sent it.
fn asked(id: u32, text: &str, submission: &str) -> Value {
    let mut row = row(id, "user", text);
    row["display_metadata"] = json!({"gateway_input_owner": "o", "submission_id": submission});
    row
}

fn tools(from: u32, count: u32) -> Vec<Value> {
    let call = |n: u32| ran(&format!("c{n}"), "terminal", &json!({"command": "ls"}));
    (from..from + count).map(call).collect()
}

fn earlier() -> Vec<Value> {
    vec![
        asked(1, "Earlier.", "s0"),
        row(2, "assistant", "Done earlier."),
    ]
}

/// The chat while the long turn runs.
fn running_rows(submission: &Value, block: u32) -> Vec<Value> {
    let mut rows = earlier();
    rows.push(asked(PROMPT, "Go.", submission.as_str().unwrap()));
    rows.push(row(11, "assistant", "Starting."));
    rows.extend(tools(0, block));
    rows.push(row(300, "assistant", "Halfway."));
    rows.extend(tools(block, block));
    rows.push(row(600, "assistant", "Nearly there."));
    rows.extend(tools(2 * block, 3));
    rows
}

/// The chat once it is over. A steer is stored before the last message.
fn ended_rows(submission: &Value, steers: &[&str]) -> Vec<Value> {
    let mut rows = running_rows(submission, BLOCK);
    for (id, text) in (800..).zip(steers) {
        let mut steer = row(id, "user", text);
        steer["display_kind"] = json!("steer");
        rows.push(steer);
    }
    rows.push(row(FINAL, "assistant", "All done."));
    rows
}

fn store(gateway: &FakeGateway, rows: Vec<Value>) {
    let mut state = gateway.state.lock().unwrap();
    state.rows.insert(ID.into(), json!(rows));
}

fn started(admission: &str) -> Value {
    let mut start = event("message.start", json!({"turn_id": "t1"}));
    start["admission_id"] = json!(admission);
    start
}

/// A message of the turn, whole: it streams, and it is complete.
fn message(segment: u32, text: &str) -> [Value; 2] {
    let delta = json!({"text": text, "turn_id": "t1", "segment": segment, "offset": 0});
    let interim = json!({"text": text, "turn_id": "t1", "segment": segment});
    [
        event("message.delta", delta),
        event("message.interim", interim),
    ]
}

fn streams(segment: u32, text: &str) -> Value {
    let delta = json!({"text": text, "turn_id": "t1", "segment": segment, "offset": 0});
    event("message.delta", delta)
}

fn tool() -> Value {
    event("tool.start", json!({"tool_id": "1", "name": "terminal"}))
}

fn command(call: &str) -> Value {
    let args = json!({"command": "ls"});
    let payload = json!({"tool_call_id": call, "name": "terminal", "args": args});
    event("tool.start", payload)
}

fn complete(gateway: &FakeGateway, submission: &Value, user_rows: &[u32]) {
    let persisted = json!({"submission_id": submission, "user_row_id": PROMPT,
        "user_row_ids": user_rows, "final_assistant_row_id": FINAL});
    let payload = json!({"text": "All done.", "turn_id": "t1", "persisted_turn": persisted});
    say(gateway, &[event("message.complete", payload)]);
}

fn reads(harness: &Harness, lines: &[&str]) {
    wait_for_lines(harness, ID, lines);
}

fn older(harness: &Harness) {
    harness.core.load_older(ID.into()).unwrap();
}

/// This device sends the message, and hears the turn from its first word.
fn sent(gateway: &FakeGateway) -> (Harness, Value) {
    store(gateway, earlier());
    let harness = opened(gateway, ID);
    harness.core.send(ID.into(), "Go.".into(), None).unwrap();
    let submission = gateway.called("prompt.submit")["submission_id"].clone();
    say(gateway, &[started("a1")]);
    say(gateway, &message(0, "Starting."));
    let mut lines = ALL[..2].to_vec();
    lines.extend(["user: Go.", "reply: Starting."]);
    reads(&harness, &lines);
    (harness, submission)
}

/// The chat is opened while the turn runs: the ring has dropped its start.
fn taken_up(gateway: &FakeGateway) -> (Harness, Value) {
    let submission = json!("s1");
    {
        let mut state = gateway.state.lock().unwrap();
        let input = json!({"admission_id": "a1", "input_id": submission, "text": "Go.",
            "status": "started"});
        let resumed = json!({"session_id": ID, "running": true, "pending": [input],
            "replay_epoch": EPOCH});
        let lost = json!({"events": [], "truncated": true, "snapshot_required": true});
        state.answers.insert("session.resume".into(), resumed);
        state.answers.insert("session.events.since".into(), lost);
    }
    store(gateway, running_rows(&submission, BLOCK));
    let harness = opened(gateway, ID);
    gateway.state.lock().unwrap().answers.clear();
    (harness, submission)
}

/// The turn as it reads with every row of it.
const ALL: [&str; 6] = [
    "user: Earlier.",
    "reply: Done earlier.",
    "user: Go.",
    "reply: Starting.",
    "reply: Halfway.",
    "reply: Nearly there.",
];
/// The newest page of the chat once the turn is over.
const NEWEST: [&str; 3] = ["reply: Nearly there.", "worked: 198", "reply: All done."];

/// Scrolls to the top of an ended turn, which takes more than two pages. `after_one` is what the
/// "worked" line counts once one more page is here: every steer is one row less of tools.
fn scroll_to_the_top(harness: &Harness, steers: &[&str], after_one: u32) {
    let steers: Vec<String> = steers.iter().map(|s| format!("steer: {s}")).collect();
    let end = |worked: u32| {
        let mut lines: Vec<String> = steers.clone();
        lines.extend([format!("worked: {worked}"), "reply: All done.".into()]);
        lines
    };
    let shows = |head: &[&str], worked| {
        let mut lines: Vec<String> = head.iter().map(|l| l.to_string()).collect();
        lines.extend(end(worked));
        wait_for(&format!("{lines:?}"), || {
            transcript(&harness.conversation(ID)) == lines
        });
    };
    older(harness);
    shows(&["reply: Halfway.", "reply: Nearly there."], after_one);
    older(harness);
    shows(&ALL, 503);
    assert!(!harness.conversation(ID).has_older);
}

#[test]
fn a_turn_sent_from_here_reads_in_order_once_while_it_runs_and_after_it_ends() {
    let gateway = FakeGateway::start(state(ID));
    let (harness, submission) = sent(&gateway);
    say(&gateway, &[tool()]);
    say(&gateway, &message(1, "Halfway."));
    say(&gateway, &[tool(), streams(2, "Nearly there.")]);
    let running = [
        "user: Earlier.",
        "reply: Done earlier.",
        "user: Go.",
        "reply: Starting.",
        "reply: Halfway.",
        "replying: Nearly there.",
    ];
    reads(&harness, &running);

    store(&gateway, ended_rows(&submission, &[]));
    say(&gateway, &message(3, "All done."));
    complete(&gateway, &submission, &[PROMPT]);

    reads(&harness, &NEWEST);
    // What opens the chat now reads the same.
    reads(&opened(&gateway, ID), &NEWEST);
    scroll_to_the_top(&harness, &[], 397);
}

#[test]
fn steers_of_a_long_turn_show_once_after_it_ends() {
    let gateway = FakeGateway::start(state(ID));
    let (harness, submission) = sent(&gateway);
    harness.core.send(ID.into(), "Early.".into(), None).unwrap();
    say(&gateway, &[tool()]);
    say(&gateway, &message(1, "Nearly there."));
    let early = [
        "user: Earlier.",
        "reply: Done earlier.",
        "user: Go.",
        "reply: Starting.",
        "steer: Early.",
        "reply: Nearly there.",
    ];
    reads(&harness, &early);
    harness.core.send(ID.into(), "Late.".into(), None).unwrap();
    let running = [
        "user: Earlier.",
        "reply: Done earlier.",
        "user: Go.",
        "reply: Starting.",
        "steer: Early.",
        "reply: Nearly there.",
        "steer: Late.",
    ];
    reads(&harness, &running);

    store(&gateway, ended_rows(&submission, &["Early.", "Late."]));
    say(&gateway, &message(2, "All done."));
    complete(&gateway, &submission, &[PROMPT, 800, 801]);

    let newest = [
        "reply: Nearly there.",
        "steer: Early.",
        "steer: Late.",
        "worked: 196",
        "reply: All done.",
    ];
    reads(&harness, &newest);
    scroll_to_the_top(&harness, &["Early.", "Late."], 395);
}

/// A redirect that ends a reply is stored where it was sent, as any other message.
#[test]
fn an_early_steer_that_is_stored_before_the_held_rows_is_not_called_unsent() {
    let gateway = FakeGateway::start(state(ID));
    let (harness, submission) = sent(&gateway);
    harness.core.send(ID.into(), "Early.".into(), None).unwrap();
    say(&gateway, &message(1, "All done."));

    let mut rows = ended_rows(&submission, &[]);
    rows.insert(4, row(12, "user", "Early."));
    store(&gateway, rows);
    complete(&gateway, &submission, &[PROMPT, 12]);

    reads(&harness, &NEWEST);
}

#[test]
fn the_receipt_of_an_answer_stays_in_its_place_after_a_long_turn_ends() {
    let gateway = FakeGateway::start(state(ID));
    let (harness, submission) = sent(&gateway);
    say(&gateway, &message(1, "Halfway."));
    say(&gateway, &message(2, "Nearly there."));
    let prompt = json!({"kind": "approval", "prompt_id": "p1", "command": "rm x"});
    gateway.event(Some(ID), "approval.request", prompt);
    wait_for("the request", || harness.conversation(ID).request.is_some());
    harness
        .core
        .answer_approval(ID.into(), "p1".into(), ApprovalDecision::AllowOnce)
        .unwrap();

    store(&gateway, ended_rows(&submission, &[]));
    say(&gateway, &message(3, "All done."));
    complete(&gateway, &submission, &[PROMPT]);

    wait_for("the receipt after the last message before it", || {
        let lines = transcript(&harness.conversation(ID));
        lines.len() == 4
            && lines[0] == "reply: Nearly there."
            && lines[1].starts_with("receipt: ")
            && lines[3] == "reply: All done."
    });
}

#[test]
fn a_chat_opened_while_a_long_turn_runs_shows_its_message_above_what_it_said() {
    let gateway = FakeGateway::start(state(ID));
    let (harness, submission) = taken_up(&gateway);
    reads(&harness, &["user: Go.", "reply: Nearly there."]);

    // One scroll up reads on to the message of the turn: until then nothing stands above it.
    older(&harness);
    reads(&harness, &ALL);
    assert!(!harness.conversation(ID).has_older);

    store(&gateway, ended_rows(&submission, &[]));
    complete(&gateway, &submission, &[PROMPT]);
    let mut over = ALL.to_vec();
    over.extend(["worked: 503", "reply: All done."]);
    reads(&harness, &over);
}

#[test]
fn a_chat_opened_while_a_long_turn_runs_reads_the_same_once_it_ends() {
    let gateway = FakeGateway::start(state(ID));
    let (harness, submission) = taken_up(&gateway);
    reads(&harness, &["user: Go.", "reply: Nearly there."]);

    store(&gateway, ended_rows(&submission, &[]));
    complete(&gateway, &submission, &[PROMPT]);

    // One step more than the newest page: the page moved on by one row, and that step is held.
    reads(
        &harness,
        &["reply: Nearly there.", "worked: 199", "reply: All done."],
    );
    scroll_to_the_top(&harness, &[], 398);
}

#[test]
fn a_steer_of_a_turn_taken_up_stays_where_it_was_sent_while_older_rows_load() {
    let gateway = FakeGateway::start(state(ID));
    let (harness, _) = taken_up(&gateway);
    reads(&harness, &["user: Go.", "reply: Nearly there."]);
    harness
        .core
        .send(ID.into(), "And this.".into(), None)
        .unwrap();
    reads(
        &harness,
        &["user: Go.", "reply: Nearly there.", "steer: And this."],
    );

    older(&harness);

    let mut lines = ALL.to_vec();
    lines.push("steer: And this.");
    reads(&harness, &lines);
}

/// Another client sends it, to a chat that is already here.
#[test]
fn a_long_turn_of_another_client_reads_in_order_also_when_its_rows_are_read() {
    let gateway = FakeGateway::start(state(ID));
    store(&gateway, earlier());
    let harness = opened(&gateway, ID);
    let input = json!({"admission_id": "a2", "input_id": "s1", "text": "Go.", "status": "queued"});
    gateway.event(Some(ID), "session.info", json!({"pending": [input]}));
    say(&gateway, &[started("a2")]);
    say(&gateway, &message(0, "Starting."));
    say(&gateway, &message(1, "Halfway."));
    say(&gateway, &[tool(), streams(2, "Nearly there.")]);
    let running = [
        "user: Earlier.",
        "reply: Done earlier.",
        "user: Go.",
        "reply: Starting.",
        "reply: Halfway.",
        "replying: Nearly there.",
    ];
    reads(&harness, &running);

    let submission = json!("s1");
    store(&gateway, ended_rows(&submission, &[]));
    complete(&gateway, &submission, &[PROMPT]);

    reads(&harness, &NEWEST);
    scroll_to_the_top(&harness, &[], 397);
}

#[test]
fn a_reconnect_in_the_middle_of_a_long_turn_keeps_it_in_order() {
    let gateway = FakeGateway::start(state(ID));
    let (harness, submission) = sent(&gateway);
    say(&gateway, &message(1, "Halfway."));
    say(&gateway, &[tool(), streams(2, "Nearly there.")]);
    let running = [
        "user: Earlier.",
        "reply: Done earlier.",
        "user: Go.",
        "reply: Starting.",
        "reply: Halfway.",
        "replying: Nearly there.",
    ];
    reads(&harness, &running);
    // The rows of the turn are read again, without its message.
    store(&gateway, running_rows(&submission, BLOCK));
    reconnect(&gateway, json!({"events": []}));

    wait_for("the newest rows", || harness.conversation(ID).has_older);
    assert_eq!(
        transcript(&harness.conversation(ID)),
        [
            "user: Go.",
            "reply: Starting.",
            "reply: Halfway.",
            "replying: Nearly there.",
        ]
    );
}

/// The first steps are older than the held rows, and only this device has them.
#[test]
fn the_steps_of_a_long_turn_heard_from_here_stay_in_the_order_they_ran() {
    let gateway = FakeGateway::start(state(ID));
    let (harness, submission) = sent(&gateway);
    say(&gateway, &[command("c0"), command("c1")]);
    let ran = || {
        let status = harness.conversation(ID).status;
        let steps = status.map_or_else(Vec::new, |status| status.steps);
        steps.into_iter().map(|step| step.id).collect::<Vec<_>>()
    };
    // Heard before the connection drops: what the core still holds then is not applied.
    wait_for("the steps that are heard", || ran() == ["c0", "c1"]);
    store(&gateway, running_rows(&submission, BLOCK));

    reconnect(
        &gateway,
        json!({"events": [], "truncated": true, "snapshot_required": true}),
    );

    wait_for("the steps of the rows", || ran().len() > 2);
    assert_eq!(ran()[..2], ["c0", "c1"]);
}

/// The held rows begin after the first messages of the turn.
#[test]
fn subagents_started_while_this_device_was_away_stand_where_the_bot_started_them() {
    let gateway = FakeGateway::start(state(ID));
    let (harness, submission) = sent(&gateway);
    say(&gateway, &message(1, "Halfway."));
    say(&gateway, &[tool(), streams(2, "Nearly there.")]);
    wait_for("what is said", || {
        let lines = transcript(&harness.conversation(ID));
        lines
            .last()
            .is_some_and(|line| line == "replying: Nearly there.")
    });
    let mut rows = running_rows(&submission, BLOCK);
    let args = json!({"tasks": [{"goal": "Count the boats"}]});
    let after = rows.iter().position(|row| row["row_id"] == 600).unwrap() + 1;
    rows.insert(after, ran("d1", "delegate_task", &args));
    store(&gateway, rows);

    reconnect(
        &gateway,
        json!({"events": [], "truncated": true, "snapshot_required": true}),
    );

    wait_for("the subagents below the message that started them", || {
        let lines = transcript(&harness.conversation(ID));
        let at = lines
            .iter()
            .position(|line| line.starts_with("subagents: "));
        at.is_some_and(|at| lines[at - 1].ends_with("Nearly there."))
    });
}

/// The newest page of a chat whose last turn was long holds no message of it. What comes next
/// must not take that turn away.
#[test]
fn the_next_message_after_a_long_turn_leaves_it_on_the_screen() {
    let gateway = FakeGateway::start(state(ID));
    store(&gateway, ended_rows(&json!("s1"), &[]));
    let harness = opened(&gateway, ID);
    reads(&harness, &NEWEST);

    harness.core.send(ID.into(), "Next.".into(), None).unwrap();
    gateway.called("prompt.submit");
    say(&gateway, &[started("a2"), streams(0, "Sure.")]);

    let mut lines = NEWEST.to_vec();
    lines.extend(["user: Next.", "replying: Sure."]);
    reads(&harness, &lines);
}

/// A page can hold nothing but tool calls, and neither app asks again when a page shows nothing.
#[test]
fn one_scroll_up_reads_on_past_a_page_that_shows_nothing() {
    let gateway = FakeGateway::start(state(ID));
    let mut rows = earlier();
    rows.push(asked(PROMPT, "Go.", "s1"));
    rows.extend(tools(0, 450));
    rows.push(row(FINAL, "assistant", "All done."));
    store(&gateway, rows);
    let harness = opened(&gateway, ID);
    reads(&harness, &["worked: 199", "reply: All done."]);

    older(&harness);

    reads(
        &harness,
        &[
            "user: Earlier.",
            "reply: Done earlier.",
            "user: Go.",
            "worked: 450",
            "reply: All done.",
        ],
    );
}

/// A chat that is already here is asked only for its newest rows when the gateway is back, and
/// they can begin at the same message as the held ones.
#[test]
fn a_shorter_read_of_a_long_turn_keeps_the_steps_and_the_place_that_are_held() {
    let gateway = FakeGateway::start(state(ID));
    let mut rows = ended_rows(&json!("s1"), &[]);
    store(&gateway, rows.clone());
    let harness = opened(&gateway, ID);
    reads(&harness, &NEWEST);

    rows.push(asked(901, "Next.", "s2"));
    rows.push(row(902, "assistant", "Sure."));
    store(&gateway, rows);
    reconnect(&gateway, json!({"events": []}));

    let mut lines = NEWEST.to_vec();
    lines.extend(["user: Next.", "reply: Sure."]);
    reads(&harness, &lines);
    // The way up goes on from where it was.
    older(&harness);
    let mut up = vec![
        "reply: Halfway.",
        "reply: Nearly there.",
        "worked: 397",
        "reply: All done.",
    ];
    up.extend(["user: Next.", "reply: Sure."]);
    reads(&harness, &up);
}
