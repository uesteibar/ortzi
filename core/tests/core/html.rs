//! A bot's HTML in the chat: the pages that it opens are cards where it opened them, and a widget
//! can ask it something in a turn that shows no bubble. Both read the same live and from the
//! history. The frames and the rows have the shapes that a rig sends.

use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use crate::support::{Harness, transcript};
use ortzi_core::*;
use serde_json::{Value, json};

const ID: &str = "slow";
const PREVIEW: &str = "desktop_preview";
const MOCK: &str = "/w/mock.html";

fn say(gateway: &FakeGateway, kind: &str, payload: Value) {
    gateway.event(Some(ID), kind, payload);
}

fn store(gateway: &FakeGateway, rows: &[Value]) {
    gateway
        .state
        .lock()
        .unwrap()
        .rows
        .insert(ID.into(), json!(rows));
}

fn opening(url: &str, label: &str) -> Value {
    json!({"action": "open", "url": url, "label": label})
}

/// The bot opens a page: live the tool has its own name.
fn opens(gateway: &FakeGateway, call: &str, args: &Value) {
    let start = json!({"tool_id": call, "name": PREVIEW, "tool_call_id": call, "args": args});
    say(gateway, "tool.start", start);
    let end = json!({
        "tool_id": call, "name": PREVIEW, "tool_call_id": call, "args": args,
        "is_error": false, "result": json!({"success": true}).to_string(),
    });
    say(gateway, "tool.complete", end);
}

/// The row of that call: the history has it through the tool that calls deferred ones.
fn opened_row(call: &str, args: &Value) -> Value {
    json!({"role": "tool", "name": "tool_call", "tool_call_id": call, "timestamp": THEN - 10.0,
        "args": {"calls": [{"name": PREVIEW, "arguments": args}]}})
}

fn sent(gateway: &FakeGateway, harness: &Harness) -> Value {
    harness.core.send(ID.into(), "Go.".into(), None).unwrap();
    let submission = gateway.called("prompt.submit")["submission_id"].clone();
    say(gateway, "message.start", json!({"turn_id": "t1"}));
    submission
}

fn says(gateway: &FakeGateway, turn: &str, segment: u32, text: &str) {
    let interim = json!({"text": text, "turn_id": turn, "segment": segment});
    say(gateway, "message.interim", interim);
}

fn completes(gateway: &FakeGateway, turn: &str, persisted: Value, text: &str) {
    let end = json!({"text": text, "turn_id": turn, "persisted_turn": persisted});
    say(gateway, "message.complete", end);
    say(
        gateway,
        "session.info",
        json!({"running": false, "pending": []}),
    );
}

/// The items without their clocks: a live one has the time of this device.
fn items(harness: &Harness) -> Vec<Item> {
    let mut items = harness.conversation(ID).items;
    for item in &mut items {
        item.time_ms = 0;
        if let ItemBody::Worked { steps, .. } = &mut item.body {
            for step in steps {
                (step.started_ms, step.ended_ms) = (None, None);
            }
        }
    }
    items
}

/// The gateway's machine has the file.
fn has(gateway: &FakeGateway, path: &str, html: &str) {
    use base64::Engine as _;
    let data = base64::engine::general_purpose::STANDARD.encode(html);
    let url = format!("data:text/html;base64,{data}");
    gateway.state.lock().unwrap().files.insert(path.into(), url);
}

fn attached(gateway: &FakeGateway) -> Harness {
    let harness = opened(gateway, ID);
    gateway.called("subagent.list");
    harness
}

#[test]
fn a_page_is_a_card_where_the_bot_opened_it_once_a_turn_live_and_from_the_history() {
    let gateway = FakeGateway::start(state(ID));
    has(&gateway, MOCK, "<h1>Runs</h1>");
    let harness = attached(&gateway);
    let submission = sent(&gateway, &harness);
    let mock = opening(MOCK, "Dashboard mockup");
    let web = opening("https://example.com/status", "");
    says(&gateway, "t1", 0, "I made a page:");
    opens(&gateway, "call_1", &mock);
    opens(&gateway, "call_2", &mock);
    opens(&gateway, "call_3", &web);
    opens(&gateway, "call_4", &json!({"action": "close"}));
    let live = [
        "user: Go.",
        "reply: I made a page:",
        "page html: Dashboard mockup",
        "page web: example.com",
    ];
    wait_for_lines(&harness, ID, &live);

    let mut his = row(1, "user", "Go.");
    his["display_metadata"] = json!({"submission_id": submission});
    let rows = vec![
        his,
        row(2, "assistant", "I made a page:"),
        opened_row("call_1", &mock),
        opened_row("call_2", &mock),
        opened_row("call_3", &web),
        opened_row("call_4", &json!({"action": "close"})),
        row(7, "assistant", "Done."),
    ];
    store(&gateway, &rows);
    let persisted = json!({"submission_id": submission, "final_assistant_row_id": 7});
    completes(&gateway, "t1", persisted, "Done.");
    let over = [
        "user: Go.",
        "reply: I made a page:",
        "page html: Dashboard mockup",
        "page web: example.com",
        "worked: 4",
        "reply: Done.",
    ];
    wait_for_lines(&harness, ID, &over);
    let fresh = attached(&gateway);
    wait_for_lines(&fresh, ID, &over);
    // Each asks the gateway the size of the file in its own time.
    wait_for("the same items", || items(&harness) == items(&fresh));
    let page = items(&fresh).into_iter().find_map(|item| match item.body {
        ItemBody::Page { page } => Some((item.id, page)),
        _ => None,
    });
    let (item_id, page) = page.expect("a page");
    let PageKind::Html { file } = page.kind else {
        panic!("an HTML page");
    };
    assert_eq!(file.name, "mock.html");
    // Its file is got as any file of an item.
    let path = std::env::temp_dir().join(format!("ortzi-page-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let got = fresh
        .core
        .get_file(ID.into(), item_id, file.id, path.display().to_string());
    let read = std::fs::read_to_string(&path);
    let _ = std::fs::remove_file(&path);
    got.unwrap();
    assert_eq!(read.unwrap(), "<h1>Runs</h1>");
}

const RUNS: &str = "/w/runs.html";

/// A turn that is over, whose reply has a widget.
fn with_a_widget() -> (FakeGateway, Vec<Value>) {
    let gateway = FakeGateway::start(state(ID));
    has(
        &gateway,
        RUNS,
        "<button data-hermes-send=\"Why?\">Why?</button>",
    );
    let mut his = row(1, "user", "How did the runs go?");
    his["display_metadata"] = json!({"submission_id": "s-1"});
    let read = json!({"path": "runs.log"});
    let rows = vec![
        his,
        row(2, "assistant", "Counting."),
        json!({"role": "tool", "name": "read_file", "tool_call_id": "c0",
            "timestamp": THEN - 10.0, "args": read}),
        row(4, "assistant", "Here:\n\n::preview{file=\"/w/runs.html\"}"),
    ];
    store(&gateway, &rows);
    (gateway, rows)
}

fn widget_item(harness: &Harness) -> (String, Part) {
    let items = harness.conversation(ID).items;
    let found = items.into_iter().find_map(|item| match item.body {
        ItemBody::Reply { parts, .. } => {
            let widget = parts
                .into_iter()
                .find(|p| matches!(p, Part::Widget { .. }))?;
            Some((item.id, widget))
        }
        _ => None,
    });
    found.expect("a widget")
}

fn refusal(result: Result<(), OrtziError>) -> String {
    match result {
        Err(OrtziError::Refused { reason }) => reason,
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_widget_asks_in_a_turn_with_no_bubble_only_when_the_chat_is_idle_and_reads_the_same_again() {
    let (gateway, mut rows) = with_a_widget();
    let harness = attached(&gateway);
    let before = [
        "user: How did the runs go?",
        "reply: Counting.",
        "worked: 1",
        "reply: Here:",
    ];
    wait_for_lines(&harness, ID, &before);
    let (item_id, widget) = widget_item(&harness);
    let Part::Widget { reads, .. } = widget else {
        unreachable!()
    };
    let ask = |text: &str| {
        harness
            .core
            .widget_send(ID.into(), item_id.clone(), text.into())
    };

    let long = "a".repeat(501);
    assert_eq!(refusal(ask(&long)), "It is longer than 500 characters");
    assert!(matches!(
        harness
            .core
            .widget_send(ID.into(), "nothing".into(), "Why?".into()),
        Err(OrtziError::NotFound { .. })
    ));
    ask("  Why was Thursday high?  ").unwrap();
    let submitted = gateway.called("prompt.submit");
    assert_eq!(submitted["display_kind"], "hidden");
    assert_eq!(submitted["text"], "Why was Thursday high?");
    let submission = submitted["submission_id"].clone();
    // No bubble, and nothing else goes while the turn runs.
    assert_eq!(transcript(&harness.conversation(ID)), before);
    assert_eq!(
        refusal(ask("Again?")),
        "The bot is busy. Ask again when it is done"
    );

    say(&gateway, "message.start", json!({"turn_id": "t2"}));
    says(&gateway, "t2", 0, "Looking.");
    let args = json!({"command": "grep retry runs.log"});
    let start = json!({"tool_id": "c1", "name": "terminal", "tool_call_id": "c1", "args": args});
    say(&gateway, "tool.start", start);
    let end = json!({"tool_id": "c1", "name": "terminal", "tool_call_id": "c1", "args": args,
        "is_error": false, "result": "{}"});
    say(&gateway, "tool.complete", end);
    says(&gateway, "t2", 1, "Thursday had 24 retries.");
    rows.push(row(6, "assistant", "Looking."));
    rows.push(
        json!({"role": "tool", "name": "terminal", "tool_call_id": "c1",
        "timestamp": THEN - 10.0, "args": args}),
    );
    rows.push(row(8, "assistant", "Thursday had 24 retries."));
    store(&gateway, &rows);
    let persisted = json!({"submission_id": submission, "user_row_id": 5,
        "final_assistant_row_id": 8});
    completes(&gateway, "t2", persisted, "Thursday had 24 retries.");
    let over = [
        "user: How did the runs go?",
        "reply: Counting.",
        "worked: 1",
        "reply: Here:",
        "reply: Looking.",
        "worked: 1",
        "reply: Thursday had 24 retries.",
    ];
    wait_for_lines(&harness, ID, &over);
    // The widget is read again: the bot may have written it anew.
    let (_, widget) = widget_item(&harness);
    assert!(matches!(widget, Part::Widget { reads: now, .. } if now != reads));

    let fresh = attached(&gateway);
    wait_for_lines(&fresh, ID, &over);
    let same = |harness: &Harness| {
        let mut items = items(harness);
        for item in &mut items {
            if let ItemBody::Reply { parts, .. } = &mut item.body {
                parts.iter_mut().for_each(|part| {
                    if let Part::Widget { reads, .. } = part {
                        *reads = 0;
                    }
                });
            }
        }
        items
    };
    wait_for("the same items", || same(&harness) == same(&fresh));

    // A second one within the second is refused; after it, it goes.
    let asked_at = harness
        .core
        .widget_send(ID.into(), item_id.clone(), "More?".into());
    assert_eq!(refusal(asked_at), "One message a second");
}
