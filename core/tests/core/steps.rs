//! What a turn does, step by step: the status line while it runs, and the line that stays. The same
//! from the events as they come and from the history.

use std::time::Duration;

use serde_json::{Value, json};

use crate::support::fake_gateway::{FakeGateway, State};
use crate::support::scene::*;
use crate::support::{Harness, harness, transcript};
use ortzi_core::*;

const ID: &str = "slow";
const INPUT: &str = "input-1";

fn command(line: &str) -> Value {
    json!({ "command": line })
}

fn read(path: &str) -> Value {
    json!({ "path": path })
}

fn call(id: &str, tool: &str, args: &Value) -> Value {
    json!({"tool_id": id, "tool_call_id": id, "name": tool, "args": args})
}

fn say(gateway: &FakeGateway, kind: &str, payload: Value) {
    gateway.event(Some(ID), kind, payload);
}

fn starts(gateway: &FakeGateway, id: &str, tool: &str, args: &Value) {
    say(gateway, "tool.generating", json!({ "name": tool }));
    say(gateway, "tool.start", call(id, tool, args));
}

fn ended(id: &str, tool: &str, args: &Value, failed: bool) -> Value {
    let mut end = call(id, tool, args);
    end["is_error"] = json!(failed);
    end["duration_s"] = json!(2.5);
    end["result"] = json!("What it printed.");
    end
}

fn ends(gateway: &FakeGateway, id: &str, tool: &str, args: &Value) {
    say(gateway, "tool.complete", ended(id, tool, args, false));
}

/// A whole message of the bot.
fn says(gateway: &FakeGateway, segment: u32, text: &str) {
    let place = json!({"text": text, "turn_id": "t1", "segment": segment, "offset": 0});
    say(gateway, "message.delta", place.clone());
    say(gateway, "message.interim", place);
}

fn sent(gateway: &FakeGateway, harness: &Harness) -> Value {
    harness.core.send(ID.into(), "Go.".into(), None).unwrap();
    let submission = gateway.called("prompt.submit")["submission_id"].clone();
    say(gateway, "message.start", json!({"turn_id": "t1"}));
    submission
}

fn completes(gateway: &FakeGateway, submission: &Value, text: &str, last_row: u32) {
    let persisted = json!({"submission_id": submission, "final_assistant_row_id": last_row});
    let end = json!({"text": text, "turn_id": "t1", "persisted_turn": persisted, "usage": {}});
    say(gateway, "message.complete", end);
    let idle = json!({"running": false, "pending": []});
    say(gateway, "session.info", idle);
}

/// A row of his that starts a turn, so many seconds before the end of the story.
fn asks(id: u32, submission: &Value, ago: f64) -> Value {
    let mut asked = at(row(id, "user", "Go."), ago);
    asked["display_metadata"] =
        json!({"gateway_input_owner": "owner", "submission_id": submission});
    asked
}

fn at(mut row: Value, ago: f64) -> Value {
    row["timestamp"] = json!(THEN - ago);
    row
}

fn store(gateway: &FakeGateway, rows: &[Value]) {
    let mut state = gateway.state.lock().unwrap();
    state.rows.insert(ID.into(), json!(rows));
}

fn with_rows(rows: &[Value]) -> FakeGateway {
    let mut state = state(ID);
    state.rows.insert(ID.into(), json!(rows));
    FakeGateway::start(state)
}

/// So many commands, each a row of its own.
fn many(count: usize) -> Vec<Value> {
    let one = |number| {
        ran(
            &format!("call_{number}"),
            "terminal",
            &command(&format!("make {number}")),
        )
    };
    (0..count).map(one).collect()
}

/// The status line: what it says, whether that is a command, and what it says while it is open.
fn line(harness: &Harness) -> Option<(String, bool, String)> {
    let status = harness.conversation(ID).status;
    status.map(|s| (s.text, s.command, s.open_text))
}

fn shows(harness: &Harness, text: &str, command: bool, open_text: &str) {
    let wanted = Some((text.to_string(), command, open_text.to_string()));
    wait_for(&format!("the line {wanted:?}"), || line(harness) == wanted);
}

/// The steps of the running turn: what each says, and whether it is over.
fn doing(harness: &Harness) -> Vec<(String, bool)> {
    let steps = harness.conversation(ID).status.map(|s| s.steps);
    let steps = steps.unwrap_or_default().into_iter();
    steps
        .map(|step| (step.line, step.ended_ms.is_some()))
        .collect()
}

/// The lines that stay after a turn, each with the lines of its steps.
fn worked(harness: &Harness) -> Vec<(String, Vec<String>)> {
    let items = harness.conversation(ID).items.into_iter();
    let worked = items.filter_map(|item| match item.body {
        ItemBody::Worked { line, steps } => {
            Some((line, steps.into_iter().map(|step| step.line).collect()))
        }
        _ => None,
    });
    worked.collect()
}

/// The items, without what only a device that saw them happen can tell.
fn told(harness: &Harness) -> Vec<Item> {
    let mut items = harness.conversation(ID).items;
    for item in &mut items {
        item.time_ms = 0;
        if let ItemBody::Worked { steps, .. } = &mut item.body {
            for step in steps {
                assert!(step.ended_ms.is_some(), "{} is over", step.line);
                (step.started_ms, step.ended_ms, step.failed) = (None, None, false);
            }
        }
    }
    items
}

fn is_told_the_same_by_the_history(gateway: &FakeGateway, harness: &Harness) {
    let fresh = opened(gateway, ID);
    wait_for("the whole page", || {
        !harness.conversation(ID).items.is_empty()
    });
    assert_eq!(told(&fresh), told(harness));
}

#[test]
fn the_line_says_each_step_and_the_steps_stay_over_the_answer_as_the_history_tells_them() {
    let gateway = FakeGateway::start(state(ID));
    let harness = opened(&gateway, ID);
    let submission = sent(&gateway, &harness);
    let (status, test) = (
        command("git status"),
        command("cd board && cargo test\nmake"),
    );
    let (views, routes) = (read("docs/views.md"), read("src/routes.rs"));
    let query = json!({"pattern": "saved_view"});

    starts(&gateway, "c1", "terminal", &status);
    shows(&harness, "git status", true, "Running a command");
    ends(&gateway, "c1", "terminal", &status);
    wait_for("the end of it", || {
        doing(&harness) == [("git status".to_string(), true)]
    });
    // Between two steps nothing jumps.
    shows(&harness, "git status", true, "Working");
    starts(&gateway, "c2", "terminal", &test);
    shows(&harness, "cargo test", true, "Running a command");
    let failed = ended("c2", "terminal", &test, true);
    say(&gateway, "tool.complete", failed);
    let delta = json!({"text": "It fai", "turn_id": "t1", "segment": 0, "offset": 0});
    say(&gateway, "message.delta", delta);
    shows(&harness, "Writing the reply", false, "Writing the reply");
    says(&gateway, 0, "It fails.");

    // Three at once. The line is about one that still runs.
    starts(&gateway, "c3", "read_file", &views);
    starts(&gateway, "c4", "read_file", &routes);
    starts(&gateway, "c5", "search_files", &query);
    shows(
        &harness,
        "Reading views.md and 2 more",
        false,
        "3 steps at once",
    );
    ends(&gateway, "c3", "read_file", &views);
    shows(
        &harness,
        "Reading routes.rs and 1 more",
        false,
        "2 steps at once",
    );
    ends(&gateway, "c5", "search_files", &query);
    shows(&harness, "Reading routes.rs", false, "Reading a file");
    ends(&gateway, "c4", "read_file", &routes);
    shows(&harness, "Reading routes.rs", false, "Working");

    let rows = [
        asks(1, &submission, 138.0),
        at(ran("c1", "terminal", &status), 130.0),
        at(ran("c2", "terminal", &test), 120.0),
        at(row(2, "assistant", "It fails."), 110.0),
        at(ran("c3", "read_file", &views), 100.0),
        at(ran("c4", "read_file", &routes), 90.0),
        at(ran("c5", "search_files", &query), 80.0),
        at(row(3, "assistant", "Fixed."), 0.0),
    ];
    store(&gateway, &rows);
    completes(&gateway, &submission, "Fixed.", 3);

    let lines = [
        "user: Go.",
        "reply: It fails.",
        "worked: 5",
        "reply: Fixed.",
    ];
    wait_for_lines(&harness, ID, &lines);
    let steps = [
        "git status",
        "cargo test",
        "Read views.md",
        "Read routes.rs",
        "Searched for “saved_view”",
    ];
    let stays = [(
        "Worked for 2m 18s · 5 steps".to_string(),
        steps.map(str::to_string).to_vec(),
    )];
    assert_eq!(worked(&harness), stays);
    assert_eq!(harness.conversation(ID).status, None);
    is_told_the_same_by_the_history(&gateway, &harness);
    assert_eq!(harness.caught_up(ID), harness.conversation(ID));

    // What this device saw stays, and the history cannot tell it.
    let seen = |harness: &Harness| -> Vec<(Option<i64>, bool)> {
        let items = harness.conversation(ID).items;
        let steps = items.into_iter().find_map(|item| match item.body {
            ItemBody::Worked { steps, .. } => Some(steps),
            _ => None,
        });
        let steps = steps.expect("a line").into_iter();
        let took = |step: &Step| step.started_ms.map(|from| step.ended_ms.unwrap() - from);
        steps.map(|step| (took(&step), step.failed)).collect()
    };
    let live = [false, true, false, false, false].map(|failed| (Some(2_500), failed));
    assert_eq!(seen(&harness), live);
    assert_eq!(seen(&opened(&gateway, ID)), [(None, false); 5]);
}

#[test]
fn a_step_that_is_over_stays_in_the_line_for_a_moment_only() {
    let gateway = FakeGateway::start(state(ID));
    let timing = GatewayTiming {
        step_stays: Duration::from_millis(30),
        ..FAST
    };
    let harness = connect_with(&gateway, std::sync::Arc::new(SystemClock), timing);
    harness.core.wait_online(PATIENCE).expect("online");
    open(&harness, ID);
    sent(&gateway, &harness);
    let args = command("git status");

    starts(&gateway, "c1", "terminal", &args);
    shows(&harness, "git status", true, "Running a command");
    ends(&gateway, "c1", "terminal", &args);

    shows(&harness, "Working", false, "Working");
    // The end of the one before it is no reason to leave one that runs.
    starts(&gateway, "c2", "terminal", &args);
    ends(&gateway, "c2", "terminal", &args);
    starts(&gateway, "c3", "terminal", &command("make"));
    std::thread::sleep(Duration::from_millis(90));
    shows(&harness, "make", true, "Running a command");
}

#[test]
fn a_step_that_ends_while_he_is_away_leaves_the_line_at_once() {
    let gateway = FakeGateway::start(state(ID));
    let harness = opened(&gateway, ID);
    sent(&gateway, &harness);
    let args = command("git status");
    starts(&gateway, "c1", "terminal", &args);
    shows(&harness, "git status", true, "Running a command");

    harness.core.pause();
    std::thread::sleep(Duration::from_millis(100));
    ends(&gateway, "c1", "terminal", &args);

    // FAST keeps a step that is over for ten minutes: no timer of that runs in a pause.
    shows(&harness, "Working", false, "Working");
}

#[test]
fn a_chat_that_was_let_go_while_it_works_says_no_step_that_it_saw_run() {
    let mut state = state(ID);
    state
        .rows
        .insert(ID.into(), json!([asks(5, &json!(INPUT), 60.0)]));
    let runs = call("c9", "terminal", &command("sleep 60"));
    runs_already(&mut state, &[("tool.start", runs)], false);
    let listed = json!({"id": ID, "session_key": ID, "status": "working"});
    state.active.insert("alpha".into(), vec![listed]);
    let gateway = FakeGateway::start(state);
    let timing = GatewayTiming {
        let_go: Duration::from_millis(100),
        ..FAST
    };
    let harness = connect_with(&gateway, std::sync::Arc::new(SystemClock), timing);
    harness.core.wait_online(PATIENCE).expect("online");
    open(&harness, ID);
    shows(&harness, "sleep 60", true, "Running a command");

    harness.core.close_conversation(ID.into()).unwrap();
    // The first read without rows is what he sees when he opens it again.
    let mut first = None;
    wait_for("the rows to be let go", || {
        let now = harness.conversation(ID);
        let gone = now.items.is_empty();
        first = gone.then_some(now);
        gone
    });

    let status = first.and_then(|first| first.status).expect("it works");
    assert_eq!((status.text.as_str(), status.steps), ("Working", vec![]));
}

#[test]
fn while_a_request_waits_there_is_no_line_and_it_comes_back_with_its_steps() {
    let gateway = FakeGateway::start(state(ID));
    let harness = opened(&gateway, ID);
    sent(&gateway, &harness);
    let push = command("git push");
    starts(&gateway, "c1", "terminal", &push);
    shows(&harness, "git push", true, "Running a command");

    let prompt = json!({"kind": "approval", "prompt_id": "p1", "command": "git push",
        "description": "It reaches the remote.", "choices": ["once", "deny"]});
    gateway.prompt(ID, prompt);
    wait_for("the card", || harness.conversation(ID).request.is_some());
    assert_eq!(line(&harness), None);
    let request = harness.conversation(ID).request.expect("the card");
    harness
        .core
        .answer_approval(ID.into(), request.id().into(), ApprovalDecision::AllowOnce)
        .unwrap();

    shows(&harness, "git push", true, "Running a command");
    assert_eq!(doing(&harness), [("git push".to_string(), false)]);
}

#[test]
fn a_turn_that_he_stops_has_its_line_at_once_at_its_end() {
    let gateway = FakeGateway::start(state(ID));
    let harness = opened(&gateway, ID);
    let submission = sent(&gateway, &harness);
    let args = command("sleep 60");
    says(&gateway, 0, "It takes a minute.");
    starts(&gateway, "c1", "terminal", &args);
    shows(&harness, "sleep 60", true, "Running a command");

    harness.core.stop(ID.into()).unwrap();

    let lines = ["user: Go.", "reply: It takes a minute.", "worked: 1"];
    assert_eq!(transcript(&harness.conversation(ID)), lines);
    let id = ids(&harness, ID)[2].clone();
    let rows = [
        asks(1, &submission, 20.0),
        at(row(2, "assistant", "It takes a minute."), 19.0),
        at(ran("c1", "terminal", &args), 8.0),
    ];
    store(&gateway, &rows);
    say(
        &gateway,
        "tool.complete",
        ended("c1", "terminal", &args, true),
    );
    let end = json!({"status": "interrupted", "text": "", "usage": {},
        "persisted_turn": {"submission_id": submission}});
    say(&gateway, "message.complete", end);
    wait_for("the stored turn", || {
        worked(&harness)[0].0 == "Worked for 12s · 1 step"
    });
    assert_eq!(ids(&harness, ID)[2], id);
    is_told_the_same_by_the_history(&gateway, &harness);
}

#[test]
fn every_turn_of_a_history_has_one_line_with_all_that_it_did() {
    let make = |id: &str| ran(id, "terminal", &command("make"));
    let mut steer = row(4, "user", "Faster.");
    steer["display_kind"] = json!("steer");
    let cases: [(&str, Vec<Value>, &[&str]); 7] = [
        (
            "a steer is of the turn",
            vec![
                asks(1, &json!("a"), 9.0),
                make("c1"),
                row(3, "assistant", "One."),
                steer,
                make("c2"),
                row(5, "assistant", "Two."),
            ],
            &[
                "user: Go.",
                "reply: One.",
                "steer: Faster.",
                "worked: 2",
                "reply: Two.",
            ],
        ),
        (
            "so is a correction that ended a reply, which no kind marks",
            vec![
                asks(1, &json!("a"), 9.0),
                make("c1"),
                row(3, "assistant", "One."),
                row(4, "user", "Not that."),
                make("c2"),
                row(5, "assistant", "Two."),
                asks(6, &json!("b"), 5.0),
                make("c3"),
                row(7, "assistant", "Three."),
            ],
            &[
                "user: Go.",
                "reply: One.",
                "user: Not that.",
                "worked: 2",
                "reply: Two.",
                "user: Go.",
                "worked: 1",
                "reply: Three.",
            ],
        ),
        (
            "where the gateway names nobody each message of his starts a turn",
            vec![
                row(1, "user", "Go."),
                make("c1"),
                row(3, "assistant", "One."),
                row(4, "user", "More."),
                make("c2"),
                row(5, "assistant", "Two."),
            ],
            &[
                "user: Go.",
                "worked: 1",
                "reply: One.",
                "user: More.",
                "worked: 1",
                "reply: Two.",
            ],
        ),
        (
            "the line is at the end when nothing was said after the last step",
            vec![
                row(1, "user", "Go."),
                row(2, "assistant", "One."),
                make("c1"),
                row(4, "user", "More."),
                row(5, "assistant", "Two."),
            ],
            &[
                "user: Go.",
                "reply: One.",
                "worked: 1",
                "user: More.",
                "reply: Two.",
            ],
        ),
        (
            "a bot that stays silent worked all the same",
            vec![
                row(1, "user", "Go."),
                make("c1"),
                row(3, "assistant", "[SILENT]"),
            ],
            &["user: Go.", "receipt: Stayed silent", "worked: 1"],
        ),
        (
            "a message of another bot starts a turn",
            vec![
                row(1, "user", "Message from 🤖 Beta (@beta): How is it?"),
                make("c1"),
                row(3, "assistant", "Good."),
            ],
            &["peer Beta: How is it?", "worked: 1", "reply to Beta: Good."],
        ),
        (
            "what the chat shows in a way of its own is no step",
            vec![
                row(1, "user", "Go."),
                ran("c1", "clarify", &json!({"question": "Which?"})),
                ran("c2", "message_agent", &json!({"target": "beta"})),
                row(3, "assistant", "Done."),
            ],
            &["user: Go.", "reply: Done."],
        ),
    ];
    for (what, rows, lines) in cases {
        let harness = opened(&with_rows(&rows), ID);
        assert_eq!(transcript(&harness.conversation(ID)), lines, "{what}");
    }
}

/// How many answers the gateway holds back.
fn held_answers(gateway: &FakeGateway) -> usize {
    gateway.state.lock().unwrap().held.len()
}

/// So many commands that the oldest page has none of the newest, and one between has only them.
#[test]
fn a_turn_that_a_page_cuts_says_no_number_until_its_start_is_there() {
    let mut rows = vec![at(row(1, "user", "Go."), 138.0)];
    rows.extend(many(500));
    rows.push(at(row(900, "assistant", "Done."), 0.0));
    let gateway = with_rows(&rows);
    let harness = opened(&gateway, ID);
    let counted = |count: usize| {
        let worked = worked(&harness);
        let first = worked.first().map(|(line, steps)| (&**line, steps.len()));
        first == Some(("Worked", count))
    };
    wait_for("the newest page", || counted(199));
    let id = ids(&harness, ID)[0].clone();

    // One ask reads both pages: the second is held, so that the state between them stays.
    gateway.state.lock().unwrap().holding = vec!["session.transcript".into()];
    harness.core.load_older(ID.into()).unwrap();
    wait_for("the page of steps asked for", || {
        held_answers(&gateway) == 1
    });
    gateway.let_go(false);
    wait_for("a page of steps alone", || counted(399));
    assert_eq!(transcript(&harness.conversation(ID)).len(), 2);
    gateway.release();

    let lines = ["user: Go.", "worked: 500", "reply: Done."];
    wait_for_lines(&harness, ID, &lines);
    let (line, steps) = worked(&harness).remove(0);
    assert_eq!(line, "Worked for 2m 18s · 500 steps");
    let all: Vec<String> = (0..500).map(|number| format!("make {number}")).collect();
    assert_eq!(steps, all);
    assert_eq!(ids(&harness, ID)[1], id);
    harness.caught_up(ID);
}

/// A chat shows with the rows of a short read, and he scrolls up before the whole newest page is
/// there. That page goes further back, so the older rows of the short one no longer fit it.
#[test]
fn older_steps_that_the_newest_page_overtakes_are_read_again() {
    let mut rows = vec![row(1, "user", "Go.")];
    rows.extend(many(500));
    rows.push(row(900, "assistant", "Done."));
    let gateway = with_rows(&rows);
    let harness = online(&gateway);
    gateway.state.lock().unwrap().holding =
        vec!["session.resume".into(), "session.transcript".into()];
    harness.core.open_conversation(ID.into()).unwrap();
    wait_for("the short read and the attach", || {
        held_answers(&gateway) == 2
    });
    gateway.let_go(false);
    wait_for("the whole page asked for", || held_answers(&gateway) == 1);
    wait_for("the short page", || !worked(&harness).is_empty());

    harness.core.load_older(ID.into()).unwrap();
    wait_for("the older rows asked for", || held_answers(&gateway) == 2);
    // The whole page comes first, as it was asked for first.
    gateway.release();

    wait_for_lines(&harness, ID, &["user: Go.", "worked: 500", "reply: Done."]);
    harness.caught_up(ID);
}

/// The gateway runs a turn that this client did not start.
fn runs_already(state: &mut State, events: &[(&str, Value)], truncated: bool) {
    let pending = json!([{
        "admission_id": "adm-1", "input_id": INPUT, "text": "Go.", "status": "started",
        "steering": false,
    }]);
    let resumed = json!({"session_id": ID, "running": true, "replay_epoch": "e1",
        "pending": pending, "execution_generation": 1});
    state.answers.insert("session.resume".into(), resumed);
    let start = ("message.start", json!({"turn_id": "t1"}));
    let events = std::iter::once(&start).filter(|_| !truncated).chain(events);
    let events = events.enumerate().map(|(seq, (kind, payload))| {
        json!({"type": kind, "session_id": ID, "seq": seq + 1, "replay_epoch": "e1",
            "admission_id": "adm-1", "payload": payload})
    });
    let events: Vec<Value> = events.collect();
    let replay = json!({"events": events, "truncated": truncated});
    state.answers.insert("session.events.since".into(), replay);
}

#[test]
fn a_client_that_comes_in_the_middle_sees_the_steps_so_far_and_what_runs_now() {
    let (done, runs) = (command("make 0"), command("sleep 60"));
    let heard = [
        ("tool.start", call("call_0", "terminal", &done)),
        ("tool.complete", ended("call_0", "terminal", &done, false)),
        ("tool.start", call("c9", "terminal", &runs)),
    ];
    // How many of its events the gateway still has, how many steps are stored, and how many of
    // them the newest page has.
    for (events, stored, over) in [(3, 1, 1), (1, 30, 30), (1, 250, 200)] {
        let mut state = state(ID);
        let mut rows = vec![asks(5, &json!(INPUT), 60.0)];
        rows.extend(many(stored));
        state.rows.insert(ID.into(), json!(rows));
        runs_already(&mut state, &heard[3 - events..], events < heard.len());
        let gateway = FakeGateway::start(state);

        let harness = opened(&gateway, ID);

        shows(&harness, "sleep 60", true, "Running a command");
        wait_for("the steps so far", || doing(&harness).len() == over + 1);
        let steps = doing(&harness);
        assert!(steps[..over].iter().all(|(_, over)| *over));
        assert_eq!(steps[over], ("sleep 60".to_string(), false));
        assert_eq!(worked(&harness), [], "it is not over");

        if over < stored {
            harness.core.load_older(ID.into()).unwrap();
            wait_for("the first steps", || doing(&harness).len() == stored + 1);
        }
        assert_eq!(doing(&harness)[0], ("make 0".to_string(), true));
        let status = harness.conversation(ID).status.expect("it runs");
        let running = status.steps.last().expect("a step");
        assert_eq!(running.started_ms, None, "nothing says since when");
        // The turn is as old as his message, not as this client.
        assert_eq!(status.started_at_ms, ((THEN - 60.0) * 1000.0) as i64);
        harness.caught_up(ID);
    }
}

#[test]
fn what_a_client_missed_joins_what_it_saw() {
    let gateway = FakeGateway::start(state(ID));
    let harness = opened(&gateway, ID);
    let submission = sent(&gateway, &harness);
    let (first, second) = (command("make"), command("make test"));
    says(&gateway, 0, "I build it.");
    starts(&gateway, "c1", "terminal", &first);
    shows(&harness, "make", true, "Running a command");

    // It ends, and the next one begins, while nobody hears it.
    {
        let mut state = gateway.state.lock().unwrap();
        state.down = true;
        let events = [
            ("tool.complete", ended("c1", "terminal", &first, true)),
            ("tool.start", call("c2", "terminal", &second)),
        ];
        runs_already(&mut state, &events, false);
        let pending = json!([{"admission_id": "adm-1", "input_id": submission, "text": "Go.",
            "status": "started", "steering": false}]);
        let resumed = state.answers.get_mut("session.resume").unwrap();
        resumed["pending"] = pending;
    }
    gateway.drop_clients();
    wait_for("the loss", || {
        line(&harness).is_none() || gateway.state.lock().unwrap().dials > 1
    });
    gateway.state.lock().unwrap().down = false;

    shows(&harness, "make test", true, "Running a command");
    let steps = [("make".to_string(), true), ("make test".to_string(), false)];
    assert_eq!(doing(&harness), steps);

    gateway.state.lock().unwrap().answers.clear();
    ends(&gateway, "c2", "terminal", &second);
    let rows = [
        asks(1, &submission, 9.0),
        row(2, "assistant", "I build it."),
        ran("c1", "terminal", &first),
        ran("c2", "terminal", &second),
        row(3, "assistant", "Done."),
    ];
    store(&gateway, &rows);
    completes(&gateway, &submission, "Done.", 3);
    let lines = [
        "user: Go.",
        "reply: I build it.",
        "worked: 2",
        "reply: Done.",
    ];
    wait_for_lines(&harness, ID, &lines);
    is_told_the_same_by_the_history(&gateway, &harness);
}

#[test]
fn a_turn_that_fails_or_ends_while_nobody_hears_it_has_its_line_too() {
    for unheard in [false, true] {
        let gateway = FakeGateway::start(state(ID));
        let harness = opened(&gateway, ID);
        let submission = sent(&gateway, &harness);
        let args = command("make");
        starts(&gateway, "c1", "terminal", &args);
        shows(&harness, "make", true, "Running a command");
        let mut note = row(3, "assistant", "This turn did not complete.");
        note["display_kind"] = json!("failed_turn");
        let rows = [
            asks(1, &submission, 60.0),
            at(ran("c1", "terminal", &args), 0.0),
            at(note, 0.0),
        ];
        store(&gateway, &rows);

        if unheard {
            let idle = json!({"session_id": ID, "running": false, "pending": [],
                "execution_generation": 1});
            {
                let mut state = gateway.state.lock().unwrap();
                state.answers.insert("session.resume".into(), idle);
                state.down = true;
            }
            gateway.drop_clients();
            wait_for("a try", || gateway.state.lock().unwrap().dials > 1);
            gateway.state.lock().unwrap().down = false;
        } else {
            let end = json!({"status": "error", "text": "", "usage": {},
                "persisted_turn": {"submission_id": submission}});
            say(&gateway, "message.complete", end);
            let idle = json!({"running": false, "pending": []});
            say(&gateway, "session.info", idle);
        }

        wait_for_lines(&harness, ID, &["user: Go.", "worked: 1"]);
        wait_for("the stored turn", || {
            worked(&harness)[0].0 == "Worked for 1m 00s · 1 step"
        });
        assert_eq!(line(&harness), None);
        is_told_the_same_by_the_history(&gateway, &harness);
    }
}

#[test]
fn a_call_that_was_never_heard_is_among_the_steps_once_its_row_is_there() {
    let gateway = FakeGateway::start(state(ID));
    let harness = opened(&gateway, ID);
    let submission = sent(&gateway, &harness);
    let args = command("make");
    starts(&gateway, "c1", "terminal", &args);
    ends(&gateway, "c1", "terminal", &args);
    let rows = [
        asks(1, &submission, 9.0),
        ran("c1", "terminal", &args),
        // The gateway refused it before it ran, and said so to the bot alone.
        ran("c2", "terminal", &command("rm -r build")),
        row(3, "assistant", "Done."),
    ];
    store(&gateway, &rows);

    completes(&gateway, &submission, "Done.", 3);

    wait_for_lines(&harness, ID, &["user: Go.", "worked: 2", "reply: Done."]);
    is_told_the_same_by_the_history(&gateway, &harness);
}

#[test]
fn an_event_of_a_long_turn_sends_only_what_it_changes() {
    let gateway = FakeGateway::start(state(ID));
    let harness = opened(&gateway, ID);
    sent(&gateway, &harness);
    wait_for("the turn", || line(&harness).is_some());
    let before = harness.patches(ID).len();
    // In two parts: the fake gateway lets go of a client that is 256 events behind.
    for part in [0..50, 50..100] {
        let all = part.end;
        for number in part {
            let (id, args) = (format!("call_{number}"), command(&format!("make {number}")));
            starts(&gateway, &id, "terminal", &args);
            ends(&gateway, &id, "terminal", &args);
        }
        wait_for("all of them", || {
            let steps = doing(&harness);
            steps.len() == all && steps.iter().all(|(_, over)| *over)
        });
    }
    let now = harness.caught_up(ID);
    assert_eq!(now.status.expect("it runs").steps.len(), 100);

    for patch in &harness.patches(ID)[before..] {
        match &patch.change {
            Change::StepsChanged { steps } => assert_eq!(steps.len(), 1),
            Change::StatusChanged { .. } => panic!("all of the steps were sent again"),
            _ => {}
        }
    }
}

#[test]
fn what_a_turn_did_is_no_news_and_no_preview() {
    let rows = [
        row(1, "user", "Hello."),
        row(2, "assistant", "I build it."),
        at(ran("c1", "terminal", &command("make")), 0.0),
    ];
    let gateway = FakeGateway::start(state(ID));
    let hold = |rows: &[Value]| {
        let mut state = gateway.state.lock().unwrap();
        state.rows.insert(CHAT.into(), json!(rows));
    };
    hold(&rows[..2]);
    let harness = opened(&gateway, CHAT);
    harness.core.close_conversation(CHAT.into()).unwrap();

    hold(&rows);
    wait_for_listing(&gateway);

    let chat = harness.bot("alpha").chat;
    assert_eq!(chat.preview, "I build it.");
    assert!(!chat.unread);
    let lines = ["user: Hello.", "reply: I build it.", "worked: 1"];
    open(&harness, CHAT);
    wait_for_lines(&harness, CHAT, &lines);
    assert_eq!(harness.conversation(CHAT).first_new_item_id, None);
}

const TINKER: &str = "c_tinker";

/// Everything that the line says, in its order, while time goes by.
fn plays(harness: &Harness, ms: i64) -> Vec<String> {
    let mut said: Vec<String> = Vec::new();
    for _ in 0..ms / 100 {
        harness.advance(100);
        let status = harness.conversation(TINKER).status;
        let text = status.map_or_else(|| "(none)".to_string(), |status| status.text);
        if said.last() != Some(&text) {
            said.push(text);
        }
    }
    said
}

#[test]
fn the_fixture_plays_a_turn_with_every_kind_of_step() {
    let harness = harness();
    let before = harness.open(TINKER).items.len();
    harness
        .core
        .send(TINKER.into(), "work".into(), None)
        .unwrap();

    assert_eq!(
        plays(&harness, 60_000),
        [
            "Starting",
            "git status --short",
            "cargo test views::order",
            "Writing the reply",
            "Editing order.rs",
            "Reading views.md and 2 more",
            "Reading routes.rs and 1 more",
            "Searching for “saved_view”",
            "cargo test --workspace --locked --no-fail-fast -- views:: --test-threads 4 2>&1 | \
             tee ../../target/views.log",
            "Reading example.com",
            "Writing the reply",
            "(none)",
        ]
    );
    let after = harness.conversation(TINKER);
    let lines = transcript(&after)[before..].to_vec();
    assert_eq!(lines[0], "user: work");
    assert!(lines[1].starts_with("reply: The test fails"));
    assert_eq!(lines[2], "worked: 8");
    assert!(lines[3].starts_with("reply: **Fixed.**"));
    let ItemBody::Worked { line, steps } = &after.items[before + 2].body else {
        panic!("a line");
    };
    assert_eq!(line, "Worked for 12s · 8 steps");
    let failed = steps.iter().filter(|step| step.failed).count();
    assert_eq!(failed, 1);
    harness.caught_up(TINKER);
}

#[test]
fn the_fixture_has_a_past_turn_and_running_ones_with_steps() {
    let harness = harness();
    let past = harness.open("s_harbor_bug");
    let lines = past.items.iter().filter_map(|item| match &item.body {
        ItemBody::Worked { line, steps } => Some((
            line.as_str(),
            steps.iter().filter(|step| step.failed).count(),
        )),
        _ => None,
    });
    let lines: Vec<_> = lines.collect();
    assert_eq!(lines, [("Worked for 2m 18s · 9 steps", 1)]);

    let line = |id: &str| {
        let status = harness.open(id).status.expect("it runs");
        (status.text, status.command, status.steps.len())
    };
    let test = "cargo test --workspace --locked".to_string();
    assert_eq!(line("s_mer378"), (test, true, 7));
    let three = "Reading latest.json and 2 more".to_string();
    assert_eq!(line("c_sentinel"), (three, false, 4));
    let audit = harness.open("s_ortzi_audit").status.expect("it runs");
    let script = audit.steps.last().and_then(|step| step.text.as_deref());
    assert!(script.is_some_and(|text| text.lines().count() > 10));
}
