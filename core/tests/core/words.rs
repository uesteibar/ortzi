//! His words as he typed them: a context reference reads as what it names, and nothing that the
//! gateway or a memory plugin adds to a message of his shows, in the transcript or on home.

use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use crate::support::transcript;
use serde_json::{Value, json};

/// What the gateway stored, and what he reads.
const REFERENCES: [(&str, &str); 13] = [
    (
        "added in @url:`https://example.org/a/b/1`",
        "added in https://example.org/a/b/1",
    ),
    (
        "Is @url:https://example.org/c. up?",
        "Is https://example.org/c. up?",
    ),
    (
        "Open @url:\"https://example.org/d e\" now",
        "Open https://example.org/d e now",
    ),
    (
        "Read @file:`src/deep/map.rs`:3-9 first",
        "Read map.rs:3-9 first",
    ),
    (
        "Read @file:src/notes.rs, then go.",
        "Read notes.rs, then go.",
    ),
    ("Look in @folder:\"/srv/my notes/\".", "Look in my notes/."),
    ("See @line:src/map.rs:12-14", "See map.rs:12-14"),
    // A picture of his shows as a file of the message, not in its words.
    ("This one\n\n@image:/srv/cache/shot.png", "This one"),
    ("Use @tool:web_search for it", "Use web_search for it"),
    ("As in @terminal:2 just now", "As in terminal 2 just now"),
    (
        "As in @session:atlas/abcdef0123456789 before",
        "As in session abcdef01… before",
    ),
    (
        "Check @diff, @staged and @git:3.",
        "Check @diff, @staged and @git:3.",
    ),
    ("Write to me@url:example.org", "Write to me@url:example.org"),
];

const LIST: &str = "[Your active task list was preserved across context compression]\n\
    - [ ] 1. Build (pending)\n[End of preserved task list]";

const MEMORY: &str = "<memory-context>\n[System note: The following is recalled memory context, \
    NOT new user input.]\n\nHe likes tea.\n</memory-context>";

fn added_blocks() -> Vec<(String, &'static str)> {
    let footers = "--- Context Warnings ---\n- too large\n\n--- Attached Context ---\n\n\
        📄 @file:a.rs\n```\nfn a() {}\n```";
    vec![
        (format!("Build it.\n\n{LIST}"), "Build it."),
        (format!("{LIST}\n\nAnd test it."), "And test it."),
        (format!("What is it?\n\n{MEMORY}"), "What is it?"),
        (
            format!("See @url:`https://example.org` now\n\n{footers}"),
            "See https://example.org now",
        ),
        (
            "A cat?\n\n[Image attached at: /srv/cache/cat.png]\n[screenshot]".to_string(),
            "A cat?",
        ),
    ]
}

/// The same as the gateway lists them: one line, cut at 80 characters.
const PREVIEWS: [(&str, &str); 11] = [
    (
        "[/plan — plan mode]  For this turn, you are in PLAN MODE — planning only.  - ...",
        "/plan",
    ),
    (
        "[/learn] The user wants you to learn a reusable skill from the request below...",
        "/learn",
    ),
    (
        "added in @url:`https://example.org/a/b/1`",
        "added in https://example.org/a/b/1",
    ),
    (
        "see @url:`https://example.org/a/very/long/addre...",
        "see https://example.org/a/very/long/addre...",
    ),
    (
        "Read @file:`src/deep/map.rs`:3-9 first",
        "Read map.rs:3-9 first",
    ),
    (
        "see @url:`https://example.org` --- Attached Context --- 📄 @url:https://exa...",
        "see https://example.org",
    ),
    (
        "see @url:https://example.org/e --- Attach...",
        "see https://example.org/e",
    ),
    (
        "Build it. [Your active task list was preserved across context compression] - [ ]...",
        "Build it.",
    ),
    (
        "Build it, and the rest of it too. [Your active task li...",
        "Build it, and the rest of it too.",
    ),
    (
        "What is it? <memory-context> [System note: The following is recalled memory co...",
        "What is it?",
    ),
    (
        "``` see @url:`https://example.org` ``` is how",
        "``` see @url:`https://example.org` ``` is how",
    ),
];

fn stored(gateway: &FakeGateway, rows: Vec<Value>) {
    let mut state = gateway.state.lock().unwrap();
    state.rows.insert(CHAT.to_string(), Value::Array(rows));
}

fn shows(sent: &[(&str, &str)]) {
    let gateway = FakeGateway::start(state("slow"));
    let rows = sent.iter().zip(1..);
    stored(
        &gateway,
        rows.map(|((text, _), id)| row(id, "user", text)).collect(),
    );

    let harness = opened(&gateway, CHAT);

    let expected: Vec<String> = sent
        .iter()
        .map(|(_, read)| format!("user: {read}"))
        .collect();
    assert_eq!(transcript(&harness.conversation(CHAT)), expected);
}

#[test]
fn a_reference_in_a_message_of_his_reads_as_what_it_names() {
    shows(&REFERENCES);
}

#[test]
fn nothing_that_was_added_to_a_message_of_his_shows() {
    let blocks = added_blocks();
    let sent: Vec<(&str, &str)> = blocks.iter().map(|(a, b)| (a.as_str(), *b)).collect();
    shows(&sent);
}

#[test]
fn what_only_looks_like_a_reference_or_a_block_in_code_stays() {
    let typed = "How do I write it?\n```\nsee @url:`https://example.org`\n\n--- Attached Context \
        ---\n```\nOr `@file:a/b.txt` here. Real: @url:https://example.org/x";
    let read = "How do I write it?\n```\nsee @url:`https://example.org`\n\n--- Attached Context \
        ---\n```\nOr `@file:a/b.txt` here. Real: https://example.org/x";
    let footer = "I saw this:\n\n--- Attached Context ---\n\nWhat is it?";

    shows(&[(typed, read), (footer, footer)]);
}

#[test]
fn home_shows_the_same_words_also_of_a_cut_preview() {
    // Home shows what the gateway lists for as long as the rows of the chat are not read.
    let mut unread = state("slow");
    let refusal = ("session.transcript".to_string(), "not now".to_string());
    unread.refusals.extend([refusal]);
    let gateway = FakeGateway::start(unread);
    let harness = online(&gateway);

    for ((listed, read), minute) in PREVIEWS.iter().zip(1u32..) {
        let at = THEN + 60.0 * f64::from(minute);
        let chat = json!({"id": CHAT, "preview": listed, "last_active": at});
        gateway.state.lock().unwrap().profiles[0]["canonical_session"] = chat;
        gateway.event(None, "sessions.changed", json!({}));

        wait_for("the chat to be listed", || {
            harness.bot("alpha").chat.time_ms == (at * 1000.0) as i64
        });
        assert_eq!(harness.bot("alpha").chat.preview, *read, "{listed}");
    }
}

/// A `/plan` as the gateway stores it: a prompt of its own around what he typed.
fn planned(task: &str) -> String {
    format!(
        "[/plan — plan mode]\n\nFor this turn, you only plan.\n\n{task}\n\
         Write the plan for an implementer with zero context.\n\n- Goal"
    )
}

/// A `/learn` as the gateway stores it.
fn learned(request: &str) -> String {
    format!(
        "[/learn] The user wants you to learn a reusable skill from the request below, and save \
         it.\n\nTHE REQUEST:\n{request}\n\nThe request is open-ended and may mix two kinds.\n\n\
         Do this:"
    )
}

#[test]
fn a_command_that_the_gateway_turns_into_a_prompt_reads_as_he_typed_it() {
    let unsaid = "No explicit task was given with /plan — infer it.\n";
    let workflow = "the workflow we just went through in this conversation — review the steps";
    // A shape that the core does not know is left as it is.
    let unknown = "[/plan — plan mode]\n\nSomething else.";
    let sent = [
        (
            planned("Task to plan:\nA trip @url:https://example.org/t\nin May\n"),
            "/plan A trip https://example.org/t\nin May",
        ),
        (planned(unsaid), "/plan"),
        (learned("How we ship"), "/learn How we ship"),
        (learned(workflow), "/learn"),
        (unknown.to_string(), unknown),
    ];
    let sent: Vec<(&str, &str)> = sent.iter().map(|(a, b)| (a.as_str(), *b)).collect();

    shows(&sent);
}

#[test]
fn a_message_of_his_that_waits_reads_the_same() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = opened(&gateway, CHAT);
    gateway.called("session.resume");
    // The core reads the rows once it has the answer: from then on it hears the events.
    gateway.called("session.transcript");
    let waits = json!({
        "admission_id": "a1", "input_id": "i1", "status": "queued", "steering": false,
        "text": "Then @url:`https://example.org/q`",
    });
    let info = json!({"running": true, "queue_held": false, "pending": [waits]});

    gateway.event(Some(CHAT), "session.info", info);

    wait_for("his message to wait", || {
        !harness.conversation(CHAT).queue.messages.is_empty()
    });
    let queued = &harness.conversation(CHAT).queue.messages[0];
    assert_eq!(queued.text, "Then https://example.org/q");
}
