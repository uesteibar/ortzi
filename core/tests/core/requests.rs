//! Every way in which the gateway asks him something, and the way that his answer goes back.

use std::collections::HashMap;

use ortzi_core::{
    ApprovalDecision, ConnectionField, ConnectionPhase, ConnectionState, Conversation, OrtziError,
    QuestionStep, Request, SecretKind,
};
use serde_json::{Value, json};

use crate::support::fake_gateway::{ANSWER, FakeGateway};
use crate::support::scene::*;
use crate::support::{Harness, transcript};

const SLOW: &str = "slow";
const ID: &str = "srq-0123456789ab";
/// What he types into a masked field. It is made up.
const VALUE: &str = " made-up value ";
const METHOD_NOT_FOUND: i64 = -32601;

fn request(harness: &Harness) -> Option<Request> {
    harness.conversation(SLOW).request
}

/// The card on screen, once there is one.
fn card(harness: &Harness) -> Request {
    wait_for("a card", || request(harness).is_some());
    request(harness).unwrap()
}

fn gone(harness: &Harness) {
    wait_for("no card", || request(harness).is_none());
}

fn last_line(harness: &Harness) -> String {
    transcript(&harness.conversation(SLOW)).pop().unwrap()
}

/// The kind of a card and all the words that it shows.
fn words(request: &Request) -> (&'static str, Vec<&str>) {
    match request {
        Request::Approval {
            title,
            command,
            reason,
            ..
        } => ("approval", vec![title, command, reason]),
        Request::Question { title, choices, .. } => {
            let choices = choices.iter().map(String::as_str);
            (
                "question",
                [title.as_str()].into_iter().chain(choices).collect(),
            )
        }
        Request::Secret {
            title,
            kind,
            detail,
            prompt,
            ..
        } => {
            let kind = match kind {
                SecretKind::Key => "key",
                SecretKind::Sudo => "sudo",
                SecretKind::Unlock => "unlock",
                SecretKind::Code => "code",
            };
            (kind, vec![title, detail, prompt])
        }
        Request::Login { title, site, .. } => ("login", vec![title, site]),
        Request::Connection {
            title,
            target,
            detail,
            ..
        } => ("connection", vec![title, target, detail]),
        Request::Unsupported { title, .. } => ("unsupported", vec![title]),
    }
}

/// A request of the gateway's own, and the card that it becomes.
fn requests() -> Vec<(&'static str, Value, &'static str, Vec<&'static str>)> {
    let question = json!([{"qid": "q0", "question": "Which one?", "choices": ["This", "That"]}]);
    vec![
        (
            "secret",
            json!({"env_var": "EXAMPLE_API_KEY", "prompt": "The key of the search service.",
                "metadata": {"skill_name": "search", "help": "Make one in its settings."}}),
            "key",
            vec![
                "Alpha needs an API key",
                "EXAMPLE_API_KEY",
                "The key of the search service.\nMake one in its settings.",
            ],
        ),
        (
            "sudo",
            json!({"command": "sudo systemctl restart example.service"}),
            "sudo",
            vec![
                "Alpha needs the sudo password",
                "sudo systemctl restart example.service",
                "",
            ],
        ),
        (
            "vault.unlock_prompt",
            json!({"backend": "example", "display_name": "Example Vault"}),
            "unlock",
            vec!["Unlock Example Vault", "", ""],
        ),
        (
            "vault.code",
            json!({"site": "example.com", "hint": "From your phone."}),
            "code",
            vec![
                "Alpha needs a one-time code",
                "example.com",
                "From your phone.",
            ],
        ),
        (
            "vault.save_login",
            json!({"origin": "https://example.com", "site": "example.com"}),
            "login",
            vec!["Alpha wants to save a login", "https://example.com"],
        ),
        (
            "clarify",
            json!({"questions": question}),
            "question",
            vec!["Which one?", "This", "That"],
        ),
        // A kind that this Ortzi does not know, and known ones without what they are about.
        (
            "example.new",
            json!({"anything": 1}),
            "unsupported",
            vec!["Alpha is waiting for you"],
        ),
        (
            "sudo",
            json!({"command": 7}),
            "unsupported",
            vec!["Alpha is waiting for you"],
        ),
        (
            "clarify",
            json!({"questions": []}),
            "unsupported",
            vec!["Alpha is waiting for you"],
        ),
    ]
}

#[test]
fn a_request_of_the_gateway_has_a_card_of_its_own_and_goes_when_it_is_withdrawn() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = mid_turn(&gateway, SLOW);
    for (number, (method, params, kind, shown)) in requests().into_iter().enumerate() {
        let id = format!("srq-{number:012}");
        gateway.ask(SLOW, &id, method, params);
        assert_eq!(words(&card(&harness)), (kind, shown.clone()), "{method}");
        wait_for("the row that needs him", || {
            harness
                .roster()
                .needs_you
                .iter()
                .any(|n| n.asked == shown[0])
        });
        gateway.withdraw(SLOW, &id, method);
        gone(&harness);
    }
    assert_eq!(gateway.calls(ANSWER), 0, "nobody answered");
}

#[test]
fn a_request_that_was_there_before_the_connection_has_the_same_card() {
    for (method, params, kind, shown) in requests() {
        let mut state = state(SLOW);
        state.open_requests = vec![json!({"id": ID, "method": method, "params": params})];
        state.wait(SLOW);
        let gateway = FakeGateway::start(state);
        let harness = online(&gateway);
        assert_eq!(words(&card(&harness)), (kind, shown), "{method}");
    }
}

#[test]
fn a_pinned_session_keeps_its_card_and_an_archived_one_can_answer_it_once_restored() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = mid_turn(&gateway, SLOW);
    let archived = |archived: bool| {
        let mut state = gateway.state.lock().unwrap();
        let session = state.sessions.iter_mut().find(|s| s["id"] == SLOW);
        session.expect("the session")["archived"] = archived.into();
    };
    gateway.ask(SLOW, ID, "secret", json!({"env_var": "EXAMPLE_API_KEY"}));
    let asked = card(&harness);
    let answer = || {
        let id = asked.id().to_string();
        harness.core.answer_secret(SLOW.into(), id, VALUE.into())
    };

    harness.core.set_session_pinned(SLOW.into(), true).unwrap();
    assert!(harness.conversation(SLOW).pin.pinned);
    assert_eq!(request(&harness).as_ref(), Some(&asked));

    // Another client archives it. Ortzi does not, while a session waits for him.
    archived(true);
    gateway.event(Some(SLOW), "session.info", json!({}));
    wait_for("the archive", || {
        harness.conversation(SLOW).archive.archived
    });
    assert_eq!(
        answer(),
        Err(OrtziError::Refused {
            reason: "Restore it first".into()
        })
    );
    assert_eq!(gateway.calls(ANSWER), 0);

    archived(false);
    harness.core.restore(SLOW.into()).unwrap();
    assert_eq!(request(&harness).as_ref(), Some(&asked));
    answer().unwrap();
    assert_eq!(gateway.called(ANSWER)["result"], json!({"value": VALUE}));
}

#[test]
fn a_fold_lasts_through_a_lost_connection() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = mid_turn(&gateway, SLOW);
    gateway.ask(SLOW, ID, "sudo", json!({"command": "sudo true"}));
    let id = card(&harness).id().to_string();
    harness.core.fold_request(SLOW.into(), id, true).unwrap();

    let state_is = |state| harness.connections().last().map(|c| c.state) == Some(state);
    gateway.state.lock().unwrap().down = true;
    gateway.drop_clients();
    wait_for("the loss", || state_is(ConnectionState::Offline));
    gateway.state.lock().unwrap().down = false;
    wait_for("the way back", || state_is(ConnectionState::Online));
    assert_eq!(card(&harness).title(), "Alpha needs the sudo password");
    assert!(harness.conversation(SLOW).request_folded);
}

/// A card for a wait that the gateway cannot name has the same id each time.
#[test]
fn a_card_that_comes_back_after_it_went_is_open() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = opened(&gateway, SLOW);
    let listed = || gateway.event(Some(SLOW), "session.info", json!({}));
    {
        let mut state = gateway.state.lock().unwrap();
        let why = "not now".to_string();
        state.refusals.insert("session.resume".into(), why);
        state.wait(SLOW);
    }
    listed();
    let first = card(&harness);
    let id = first.id().to_string();
    harness.core.fold_request(SLOW.into(), id, true).unwrap();

    gateway.state.lock().unwrap().active.clear();
    listed();
    gone(&harness);
    gateway.state.lock().unwrap().wait(SLOW);
    listed();

    assert_eq!(card(&harness).id(), first.id());
    assert!(!harness.conversation(SLOW).request_folded);
}

/// Everything that the shells and the log could see of the core.
/// What a real gateway asked, on each version that is recorded.
fn recorded(version: &str) -> Vec<Value> {
    let path = format!(
        "{}/../fixtures/{version}/k-requests.jsonl",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).expect("a recorded scenario");
    let frames = text.lines().map(|line| {
        let mut line: Value = serde_json::from_str(line).expect("a recorded line");
        (line["dir"] == "recv").then(|| line["frame"].take())
    });
    let asks = |frame: &Value| {
        let kind = frame["params"]["type"].as_str().unwrap_or_default();
        frame["method"].is_string() && (frame["id"].is_string() || kind.ends_with(".request"))
    };
    frames.flatten().filter(asks).collect()
}

#[test]
fn what_a_real_gateway_asked_has_its_card() {
    for version in ["1.0.5", "1.1.2"] {
        let gateway = FakeGateway::start(state(SLOW));
        let harness = mid_turn(&gateway, SLOW);
        let mut shown = Vec::new();
        for frame in recorded(version) {
            if let Some(id) = frame["id"].as_str() {
                let method = frame["method"].as_str().unwrap();
                gateway.ask(SLOW, id, method, frame["params"].clone());
                shown.push(card(&harness));
                gateway.withdraw(SLOW, id, method);
            } else {
                let prompt = frame["params"]["payload"].clone();
                let id = prompt["prompt_id"].as_str().unwrap().to_string();
                gateway.prompt(SLOW, prompt);
                shown.push(card(&harness));
                gateway.settle(SLOW, &id);
            }
            gone(&harness);
        }
        let shown: Vec<_> = shown.iter().map(|r| (words(r).0, r.title())).collect();
        assert_eq!(
            shown,
            [
                ("key", "Alpha needs an API key"),
                ("key", "Alpha needs an API key"),
                ("sudo", "Alpha needs the sudo password"),
                ("unlock", "Unlock Bitwarden"),
                ("login", "Alpha wants to save a login"),
                ("code", "Alpha needs a one-time code"),
                ("question", "First?"),
                ("question", "Which ones?"),
                ("approval", "Alpha wants to edit a file"),
            ],
            "{version}"
        );
    }
}

fn everything_said(harness: &Harness) -> String {
    let conversation = harness.conversation(SLOW);
    let patches = harness.patches(SLOW);
    format!("{conversation:?}{patches:?}{:?}", harness.roster())
}

#[test]
fn a_value_goes_into_the_answer_of_its_request_and_nowhere_else() {
    let cases = [
        (
            "secret",
            json!({"env_var": "EXAMPLE_API_KEY", "prompt": "A key."}),
            "Key sent",
        ),
        ("sudo", json!({"command": "sudo true"}), "Password sent"),
        (
            "vault.unlock_prompt",
            json!({"display_name": "Example Vault"}),
            "Password sent",
        ),
        ("vault.code", json!({}), "Code sent"),
    ];
    for (method, params, receipt) in cases {
        for skipped in [false, true] {
            let gateway = FakeGateway::start(state(SLOW));
            let harness = mid_turn(&gateway, SLOW);
            gateway.ask(SLOW, ID, method, params.clone());
            let id = card(&harness).id().to_string();
            let (sent, line) = if skipped {
                harness.core.skip_request(SLOW.into(), id).unwrap();
                ("", "receipt: Skipped".to_string())
            } else {
                let core = &harness.core;
                core.answer_secret(SLOW.into(), id, VALUE.into()).unwrap();
                (VALUE, format!("receipt: {receipt}"))
            };
            assert_eq!(request(&harness), None, "{method}");
            assert_eq!(last_line(&harness), line, "{method}");
            let answer = gateway.called(ANSWER);
            assert_eq!(answer["id"], ID, "{method}");
            assert_eq!(answer["result"], json!({"value": sent}), "{method}");
            assert!(
                !everything_said(&harness).contains(VALUE.trim()),
                "{method}"
            );
        }
    }
}

#[test]
fn a_login_goes_back_as_one_value() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = mid_turn(&gateway, SLOW);
    let ask = || {
        let params = json!({"origin": "https://example.com", "site": "example.com"});
        gateway.ask(SLOW, ID, "vault.save_login", params);
    };
    ask();
    let id = card(&harness).id().to_string();
    let login = |name: &str, password: &str| {
        harness
            .core
            .answer_login(SLOW.into(), id.clone(), name.into(), password.into())
    };
    for (name, password) in [(" ", VALUE), ("someone", "")] {
        assert!(login(name, password).is_err());
    }
    login("someone", VALUE).unwrap();
    assert_eq!(last_line(&harness), "receipt: Login sent");
    let answer = gateway.called(ANSWER);
    let value: Value = serde_json::from_str(answer["result"]["value"].as_str().unwrap()).unwrap();
    assert_eq!(value, json!({"identifier": "someone", "password": VALUE}));
    assert!(!everything_said(&harness).contains(VALUE.trim()));
}

#[test]
fn an_answer_of_the_wrong_kind_is_refused_and_the_card_stays() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = mid_turn(&gateway, SLOW);
    gateway.ask(SLOW, ID, "sudo", json!({"command": "sudo true"}));
    let id = card(&harness).id().to_string();
    let core = &harness.core;
    let refused = [
        core.answer_question(SLOW.into(), id.clone(), "yes".into()),
        core.answer_approval(SLOW.into(), id.clone(), ApprovalDecision::AllowOnce),
        core.answer_login(SLOW.into(), id.clone(), "someone".into(), VALUE.into()),
        core.answer_secret(SLOW.into(), id.clone(), String::new()),
    ];
    for result in refused {
        assert!(!format!("{:?}", result.unwrap_err()).contains(VALUE.trim()));
    }
    assert_eq!(card(&harness).id(), id);

    // What he writes in the composer is not a password: it waits for the turn to end.
    core.send(SLOW.into(), "Later.".into(), None).unwrap();
    assert_eq!(gateway.called("prompt.submit")["queued"], true);
    assert_eq!(card(&harness).id(), id);
    assert_eq!(gateway.calls(ANSWER), 0);
}

#[test]
fn a_value_that_the_gateway_did_not_take_brings_the_card_back() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = mid_turn(&gateway, SLOW);
    gateway.ask(SLOW, ID, "sudo", json!({"command": "sudo true"}));
    let id = card(&harness).id().to_string();
    gateway.state.lock().unwrap().down = true;
    gateway.drop_clients();
    wait_for("the loss", || {
        harness.connections().last().map(|c| c.state) != Some(ConnectionState::Online)
    });
    let sent = harness.core.answer_secret(SLOW.into(), id, VALUE.into());
    assert!(sent.is_ok() || matches!(sent, Err(OrtziError::Refused { .. })));
    wait_for("the end of the gap", || {
        harness.connections().last().map(|c| c.state) == Some(ConnectionState::Offline)
    });
    gateway.state.lock().unwrap().down = false;
    assert_eq!(card(&harness).title(), "Alpha needs the sudo password");
    assert!(!last_line(&harness).contains("sent"));
}

#[test]
fn a_request_for_another_kind_of_client_is_declined() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = mid_turn(&gateway, SLOW);
    let methods = [
        "tour",
        "theme.apply",
        "theme.pick",
        "preview.read",
        "preview.act",
        "terminal.read",
        "window.read",
        "device.authorize",
        "device.exec",
        "device.cancel",
        "device.release",
        "plugin.request",
        "setup_beat",
    ];
    for (number, method) in methods.into_iter().enumerate() {
        let id = format!("srq-{number:012}");
        // The gateway hands these out once: `session.resume` does not repeat them.
        gateway.emit(&json!({"jsonrpc": "2.0", "id": id, "method": method,
            "params": {"session_id": SLOW}}));
        let answer = gateway.called(ANSWER);
        assert_eq!(answer["id"], id.as_str(), "{method}");
        assert_eq!(answer["error"]["code"], METHOD_NOT_FOUND, "{method}");
        assert_eq!(request(&harness), None, "{method}");
    }
}

/// The question on the card, its place among several, and its id.
fn asked(harness: &Harness) -> (String, Option<QuestionStep>, String) {
    match card(harness) {
        Request::Question {
            id, title, step, ..
        } => (title, step, id),
        other => panic!("not a question: {other:?}"),
    }
}

fn three_questions() -> Value {
    json!({"questions": [
        {"qid": "q0", "question": "First?", "choices": ["a", "b"], "multi_select": false},
        {"qid": "q1", "question": "Second?", "multi_select": false},
        {"qid": "q2", "question": "Third?", "choices": ["x", "y", "z"], "multi_select": true},
    ]})
}

#[test]
fn several_questions_are_asked_one_at_a_time() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = mid_turn(&gateway, SLOW);
    gateway.ask(SLOW, ID, "clarify", three_questions());
    let step = |number| Some(QuestionStep { number, count: 3 });
    let core = &harness.core;

    let (title, place, id) = asked(&harness);
    assert_eq!((title.as_str(), place), ("First?", step(1)));
    core.answer_question(SLOW.into(), id, "b".into()).unwrap();
    let (title, place, _) = asked(&harness);
    assert_eq!((title.as_str(), place), ("Second?", step(2)));
    // What he types in the composer answers the question on the card.
    core.send(SLOW.into(), "Something else".into(), None)
        .unwrap();
    let (title, place, id) = asked(&harness);
    assert_eq!((title.as_str(), place), ("Third?", step(3)));
    core.answer_choices(SLOW.into(), id, vec!["x".into(), "z".into()])
        .unwrap();
    assert_eq!(request(&harness), None);

    let lines = transcript(&harness.conversation(SLOW));
    let receipts = ["Answered: b", "Answered: Something else", "Answered: x, z"];
    assert_eq!(
        lines[lines.len() - 3..],
        receipts.map(|r| format!("receipt: {r}"))
    );
    let mut locked: Vec<(String, String)> = (0..3)
        .map(|_| {
            let call = gateway.called("clarify.lock");
            assert_eq!(call["request_id"], ID);
            // The gateway refuses the call when it names more than these.
            let named: Vec<&String> = call.as_object().unwrap().keys().collect();
            assert_eq!(named, ["answer", "profile", "question_id", "request_id"]);
            let field = |key: &str| call[key].as_str().unwrap().to_string();
            (field("question_id"), field("answer"))
        })
        .collect();
    locked.sort();
    let wanted = [
        ("q0", "b"),
        ("q1", "Something else"),
        ("q2", r#"["x","z"]"#),
    ];
    assert_eq!(locked, wanted.map(|(q, a)| (q.to_string(), a.to_string())));
}

#[test]
fn a_question_that_another_client_answered_is_passed_over() {
    let mut state = state(SLOW);
    let mut params = three_questions();
    params["answers"] = json!({"q0": "a", "q1": null});
    state.open_requests = vec![json!({"id": ID, "method": "clarify", "params": params})];
    state.wait(SLOW);
    let gateway = FakeGateway::start(state);
    let harness = online(&gateway);
    let (title, place, _) = asked(&harness);
    let last = QuestionStep {
        number: 3,
        count: 3,
    };
    assert_eq!((title.as_str(), place), ("Third?", Some(last)));
}

#[test]
fn a_question_with_more_than_one_answer_takes_several_choices_or_his_words() {
    for typed in [false, true] {
        let gateway = FakeGateway::start(state(SLOW));
        let harness = mid_turn(&gateway, SLOW);
        let prompt = json!({"kind": "clarify", "prompt_id": "p1", "question": "Which ones?",
            "choices": ["Android", "macOS", "Linux"], "multi_select": true});
        gateway.prompt(SLOW, prompt);
        let Request::Question {
            id, multi_select, ..
        } = card(&harness)
        else {
            panic!("a question");
        };
        assert!(multi_select);
        let core = &harness.core;
        assert!(
            core.answer_choices(SLOW.into(), id.clone(), vec![])
                .is_err()
        );
        let (answer, line) = if typed {
            core.send(SLOW.into(), "None of them".into(), None).unwrap();
            ("None of them", "receipt: Answered: None of them")
        } else {
            let picked = vec!["Android".to_string(), "macOS".to_string()];
            core.answer_choices(SLOW.into(), id, picked).unwrap();
            (
                r#"["Android","macOS"]"#,
                "receipt: Answered: Android, macOS",
            )
        };
        assert_eq!(last_line(&harness), line);
        assert_eq!(gateway.called("clarify.respond")["answer"], answer);
    }
}

/// The title of an approval, its text and what he can choose.
fn approval(conversation: Conversation) -> (String, String, Vec<ApprovalDecision>) {
    match conversation.request {
        Some(Request::Approval {
            title,
            command,
            choices,
            ..
        }) => (title, command, choices),
        other => panic!("not an approval: {other:?}"),
    }
}

#[test]
fn an_approval_says_what_it_is_for_and_offers_what_the_gateway_offers() {
    use ApprovalDecision::*;
    let edit = json!({"tool_name": "patch", "path": "notes.md",
        "old_text": "one\ntwo\nthree\n", "new_text": "one\n2\nthree\n"});
    let cases = [
        (
            json!({"command": "rm x", "choices": ["once", "deny", "session", "always"]}),
            "Alpha wants to run a command",
            "rm x",
            vec![Deny, AllowSession, AllowOnce],
        ),
        (
            json!({"command": "rm x", "choices": ["once", "deny"]}),
            "Alpha wants to run a command",
            "rm x",
            vec![Deny, AllowOnce],
        ),
        (
            json!({"command": "Edit notes.md", "choices": ["once", "deny"], "edit": edit}),
            "Alpha wants to edit a file",
            "notes.md\n  one\n- two\n+ 2\n  three",
            vec![Deny, AllowOnce],
        ),
        (
            json!({"command": "<write to AGENTS.md>", "choices": ["once", "deny"]}),
            "Alpha wants to edit a file",
            "AGENTS.md",
            vec![Deny, AllowOnce],
        ),
        (
            json!({"command": "Send a message", "choices": ["once", "deny"], "approval_kind": "example"}),
            "Alpha asks for your approval",
            "Send a message",
            vec![Deny, AllowOnce],
        ),
    ];
    let gateway = FakeGateway::start(state(SLOW));
    let harness = mid_turn(&gateway, SLOW);
    for (number, (mut prompt, title, command, choices)) in cases.into_iter().enumerate() {
        let id = format!("p{number}");
        prompt["kind"] = json!("approval");
        prompt["prompt_id"] = json!(id);
        gateway.prompt(SLOW, prompt);
        card(&harness);
        let shown = approval(harness.conversation(SLOW));
        assert_eq!(
            shown,
            (title.to_string(), command.to_string(), choices.clone())
        );
        if !choices.contains(&AllowSession) {
            let refused = harness
                .core
                .answer_approval(SLOW.into(), id.clone(), AllowSession);
            assert!(refused.is_err());
        }
        gateway.settle(SLOW, &id);
        gone(&harness);
    }
}

#[test]
fn an_approval_of_jobs_shows_them_all_and_allows_them_all() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = mid_turn(&gateway, SLOW);
    let prompt = json!({"kind": "approval", "prompt_id": "p1", "approval_kind": "schedule",
        "command": "<cronjob_manage>", "description": "Two jobs.", "choices": ["once", "deny"],
        "jobs": [{"index": 1, "name": "Morning notes", "summary": "every day at 8:00"},
            {"index": 2, "name": "Backup", "summary": "every Sunday"}]});
    gateway.prompt(SLOW, prompt);
    let id = card(&harness).id().to_string();
    let (title, command, _) = approval(harness.conversation(SLOW));
    assert_eq!(title, "Alpha wants to schedule a job");
    assert_eq!(
        command,
        "Morning notes\nevery day at 8:00\n\nBackup\nevery Sunday"
    );
    let once = ApprovalDecision::AllowOnce;
    harness.core.answer_approval(SLOW.into(), id, once).unwrap();
    let call = gateway.called("approval.respond");
    assert_eq!(
        (&call["choice"], &call["include"]),
        (&json!("once"), &json!([1, 2]))
    );
}

#[test]
fn an_approval_that_does_not_say_what_it_is_for_is_not_put_to_him_as_one() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = mid_turn(&gateway, SLOW);
    let prompt = json!({"kind": "approval", "prompt_id": "p1", "choices": ["once", "deny"]});
    gateway.prompt(SLOW, prompt);
    let shown = card(&harness);
    assert_eq!(
        words(&shown),
        ("unsupported", vec!["Alpha is waiting for you"])
    );
    let refused = harness.core.skip_request(SLOW.into(), shown.id().into());
    assert!(refused.is_err(), "another client answers it");
}

fn mcp_target(name: &str, action: &str, state: &str, extra: Value) -> Value {
    let mut obj = json!({
        "name": name,
        "kind": "mcp",
        "action": action,
        "state": state,
        "resolved": matches!(state, "connected" | "skipped"),
        "launch": {"kind": "stdio", "target": format!("npx -y @example/{name}-mcp")},
    });
    if let (Some(dst), Some(src)) = (obj.as_object_mut(), extra.as_object()) {
        for (k, v) in src {
            dst.insert(k.clone(), v.clone());
        }
    }
    obj
}

fn emit_conn_request(gateway: &FakeGateway, op_id: &str, seq: u64, targets: Vec<Value>) {
    gateway.event(
        Some(SLOW),
        "connection.request",
        json!({
            "op_id": op_id,
            "seq": seq,
            "deadline_at": 9999999999.0,
            "timeout_seconds": 600.0,
            "targets": targets,
        }),
    );
}

fn emit_conn_update(
    gateway: &FakeGateway,
    op_id: &str,
    seq: u64,
    targets: Vec<Value>,
    settled: bool,
    settled_by: Option<&str>,
) {
    gateway.event(
        Some(SLOW),
        "connection.update",
        json!({
            "owner": {"type": "session", "session_id": SLOW},
            "op_id": op_id,
            "seq": seq,
            "deadline_at": 9999999999.0,
            "settled": settled,
            "settled_by": settled_by,
            "targets": targets,
        }),
    );
}

#[test]
fn a_connection_card_flows_through_connecting_failed_retry_and_receipt() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = mid_turn(&gateway, SLOW);
    let env_field =
        json!([{"name": "LINEAR_API_KEY", "required": true, "secret": true, "default": ""}]);
    emit_conn_request(
        &gateway,
        "op1",
        0,
        vec![mcp_target(
            "linear",
            "install",
            "pending",
            json!({"required_env": env_field}),
        )],
    );

    let shown = card(&harness);
    let Request::Connection {
        id,
        title,
        target,
        detail,
        fields,
        action,
        phase,
        attempt,
        step,
        ..
    } = shown
    else {
        panic!("expected connection card, got {shown:?}");
    };
    assert_eq!(id, "op1/linear");
    assert_eq!(title, "Alpha wants to add linear");
    assert_eq!(target, "npx -y @example/linear-mcp");
    assert_eq!(detail, "A tool server on the gateway. It gets this key.");
    assert_eq!(action, "Add");
    assert_eq!(phase, ConnectionPhase::Pending);
    assert_eq!(attempt, 0);
    assert_eq!(step, None);
    assert_eq!(
        fields,
        vec![ConnectionField {
            name: "LINEAR_API_KEY".into(),
            required: true,
            secret: true,
            default: String::new(),
        }]
    );

    // Counts in "Needs you".
    assert!(
        harness
            .core
            .roster()
            .needs_you
            .iter()
            .any(|row| row.conversation_id == SLOW && row.asked == "Alpha wants to add linear")
    );

    // Empty required value is refused, and composer text is queued rather than answering the card.
    assert!(
        harness
            .core
            .answer_connection(SLOW.into(), id.clone(), HashMap::new())
            .is_err()
    );
    harness
        .core
        .send(SLOW.into(), "Later.".into(), None)
        .unwrap();
    assert_eq!(gateway.called("prompt.submit")["queued"], true);
    assert_eq!(gateway.calls("connection.respond"), 0);

    // First answer with a wrong key -> Connecting, sends owner.session_id (no top-level session_id).
    let wrong = "made-up-wrong-key";
    harness
        .core
        .answer_connection(
            SLOW.into(),
            id.clone(),
            HashMap::from([("LINEAR_API_KEY".into(), wrong.into())]),
        )
        .unwrap();
    let call = gateway.called("connection.respond");
    assert_eq!(
        call.get("session_id"),
        None,
        "top-level session_id must be omitted"
    );
    assert_eq!(
        call["owner"],
        json!({"type": "session", "session_id": SLOW})
    );
    assert_eq!(call["op_id"], "op1");
    assert_eq!(
        call["result"]["targets"],
        json!([{"name": "linear", "status": "approved", "env": {"LINEAR_API_KEY": wrong}}])
    );

    // Optimistic Connecting state: no fields, "Connecting…", no secret leaked.
    let connecting = card(&harness);
    assert!(matches!(
        connecting,
        Request::Connection {
            phase: ConnectionPhase::Connecting,
            ref detail,
            ref fields,
            ..
        } if detail == "Connecting…" && fields.is_empty()
    ));
    assert!(
        !format!(
            "{:?}{:?}",
            harness.conversation(SLOW),
            harness.core.roster()
        )
        .contains(wrong)
    );

    // Gateway sends initiated (seq 1), then failed (seq 2).
    emit_conn_update(
        &gateway,
        "op1",
        1,
        vec![mcp_target(
            "linear",
            "install",
            "initiated",
            json!({"required_env": env_field}),
        )],
        false,
        None,
    );
    emit_conn_update(
        &gateway,
        "op1",
        2,
        vec![mcp_target(
            "linear",
            "install",
            "failed",
            json!({"required_env": env_field, "detail": "401 Unauthorized"}),
        )],
        false,
        None,
    );
    wait_for("failed phase", || {
        matches!(
            request(&harness),
            Some(Request::Connection {
                phase: ConnectionPhase::Failed,
                ..
            })
        )
    });
    let failed = card(&harness);
    let Request::Connection {
        detail,
        fields,
        action,
        attempt,
        ..
    } = failed
    else {
        panic!("expected failed card");
    };
    assert_eq!(detail, "It did not connect: 401 Unauthorized.");
    assert_eq!(action, "Try again");
    assert_eq!(attempt, 1);
    assert_eq!(fields.len(), 1);

    // Stale seq 1 after seq 2 must be ignored.
    emit_conn_update(
        &gateway,
        "op1",
        1,
        vec![mcp_target(
            "linear",
            "install",
            "initiated",
            json!({"required_env": env_field}),
        )],
        false,
        None,
    );
    assert!(matches!(
        card(&harness),
        Request::Connection {
            phase: ConnectionPhase::Failed,
            ..
        }
    ));

    // Retry with the good key -> connected -> receipt without secret!
    let good = "made-up-good-key-99";
    harness
        .core
        .answer_connection(
            SLOW.into(),
            id,
            HashMap::from([("LINEAR_API_KEY".into(), good.into())]),
        )
        .unwrap();
    emit_conn_update(
        &gateway,
        "op1",
        3,
        vec![mcp_target(
            "linear",
            "install",
            "connected",
            json!({"required_env": env_field, "tools": ["list_issues", "get_issue"]}),
        )],
        true,
        Some("all_resolved"),
    );
    gone(&harness);
    assert_eq!(
        last_line(&harness),
        "receipt: Key sent · linear added, 2 tools"
    );
    let dumped = format!(
        "{:?}{:?}",
        harness.conversation(SLOW),
        harness.core.roster()
    );
    assert!(!dumped.contains(wrong) && !dumped.contains(good));
}

#[test]
fn connection_card_covers_all_mcp_actions_scope_and_deadline() {
    let gateway = FakeGateway::start(state(SLOW));
    let harness = mid_turn(&gateway, SLOW);

    // 1. Update with previous_target and two fields (one optional with default).
    let two_env = json!([
        {"name": "WEATHER_API_KEY", "required": true, "secret": true, "default": ""},
        {"name": "WEATHER_UNITS", "required": false, "secret": false, "default": "metric"},
    ]);
    emit_conn_request(
        &gateway,
        "op-upd",
        0,
        vec![mcp_target(
            "weather",
            "install",
            "pending",
            json!({
                "update": true,
                "required_env": two_env,
                "launch": {
                    "kind": "stdio",
                    "target": "uvx example-weather-mcp@2",
                    "previous_target": "uvx example-weather-mcp@1",
                }
            }),
        )],
    );
    let Request::Connection {
        id,
        title,
        target,
        detail,
        fields,
        action,
        ..
    } = card(&harness)
    else {
        panic!("expected update card");
    };
    assert_eq!(title, "Alpha wants to update weather");
    assert_eq!(
        target,
        "uvx example-weather-mcp@1\n→ uvx example-weather-mcp@2"
    );
    assert_eq!(
        detail,
        "A tool server on the gateway. It gets these values."
    );
    assert_eq!(action, "Update");
    assert_eq!(fields[1].default, "metric");
    assert!(!fields[1].required && !fields[1].secret);
    // Optional field omitted is allowed!
    harness
        .core
        .answer_connection(
            SLOW.into(),
            id,
            HashMap::from([("WEATHER_API_KEY".into(), "made-up-w".into())]),
        )
        .unwrap();
    emit_conn_update(
        &gateway,
        "op-upd",
        1,
        vec![mcp_target(
            "weather",
            "install",
            "connected",
            json!({"update": true, "required_env": two_env}),
        )],
        true,
        Some("all_resolved"),
    );
    gone(&harness);
    assert_eq!(last_line(&harness), "receipt: Key sent · weather updated");

    // 2. Replace key (authorize with required_env).
    let rot_env =
        json!([{"name": "LINEAR_API_KEY", "required": true, "secret": true, "default": ""}]);
    emit_conn_request(
        &gateway,
        "op-rot",
        0,
        vec![mcp_target(
            "linear",
            "authorize",
            "pending",
            json!({"required_env": rot_env}),
        )],
    );
    let Request::Connection {
        id,
        title,
        detail,
        action,
        ..
    } = card(&harness)
    else {
        panic!("expected rotate card");
    };
    assert_eq!(title, "Alpha wants to replace the key of linear");
    assert_eq!(detail, "Its settings stay. The old key goes.");
    assert_eq!(action, "Replace");
    harness
        .core
        .answer_connection(
            SLOW.into(),
            id,
            HashMap::from([("LINEAR_API_KEY".into(), "made-up-new".into())]),
        )
        .unwrap();
    emit_conn_update(
        &gateway,
        "op-rot",
        1,
        vec![mcp_target(
            "linear",
            "authorize",
            "connected",
            json!({"required_env": rot_env, "tool_count": 1}),
        )],
        true,
        Some("all_resolved"),
    );
    gone(&harness);
    assert_eq!(
        last_line(&harness),
        "receipt: Key replaced · linear, 1 tool"
    );

    // 3. No-field steps: remove, disable, enable.
    for (op, act, want_title, want_receipt) in [
        (
            "op-rm",
            "remove",
            "Alpha wants to remove linear",
            "receipt: Removed linear",
        ),
        (
            "op-off",
            "disable",
            "Alpha wants to turn off linear",
            "receipt: Turned off linear",
        ),
        (
            "op-on",
            "enable",
            "Alpha wants to turn on linear",
            "receipt: Turned on linear, 3 tools",
        ),
    ] {
        emit_conn_request(
            &gateway,
            op,
            0,
            vec![mcp_target("linear", act, "pending", json!({}))],
        );
        let Request::Connection {
            id,
            title,
            detail,
            fields,
            action,
            ..
        } = card(&harness)
        else {
            panic!("expected {act} card");
        };
        assert_eq!(title, want_title);
        assert_eq!(detail, "");
        assert!(fields.is_empty());
        assert_eq!(action, "Allow");
        harness
            .core
            .answer_connection(SLOW.into(), id, HashMap::new())
            .unwrap();
        let extra = if act == "enable" {
            json!({"tool_count": 3})
        } else {
            json!({})
        };
        emit_conn_update(
            &gateway,
            op,
            1,
            vec![mcp_target("linear", act, "connected", extra)],
            true,
            Some("all_resolved"),
        );
        gone(&harness);
        assert_eq!(last_line(&harness), want_receipt);
    }

    // 4. Out-of-scope operations stay Unsupported (connector, plugin, skill, OAuth, display, mixed).
    for (op, payload) in [
        (
            "op-conn",
            json!({"op_id": "op-conn", "seq": 0, "targets": [{"name": "gmail", "kind": "connector", "action": "connect", "state": "pending"}]}),
        ),
        (
            "op-plug",
            json!({"op_id": "op-plug", "seq": 0, "targets": [{"name": "p1", "kind": "plugin", "action": "install", "state": "pending"}]}),
        ),
        (
            "op-oauth",
            json!({"op_id": "op-oauth", "seq": 0, "targets": [mcp_target("notion", "authorize", "initiated", json!({"connect_url": "https://example.com/auth"}))]}),
        ),
        (
            "op-disp",
            json!({"op_id": "op-disp", "seq": 0, "targets": [], "display": {"suggested": ["linear"]}}),
        ),
        (
            "op-mix",
            json!({"op_id": "op-mix", "seq": 0, "targets": [
                mcp_target("linear", "remove", "pending", json!({})),
                {"name": "gmail", "kind": "connector", "action": "connect", "state": "pending"},
            ]}),
        ),
    ] {
        gateway.event(Some(SLOW), "connection.request", payload);
        let shown = card(&harness);
        assert_eq!(
            words(&shown),
            ("unsupported", vec!["Alpha is waiting for you"]),
            "{op}"
        );
        emit_conn_update(&gateway, op, 1, vec![], true, Some("continue"));
        gone(&harness);
    }

    // 5. Deadline timeout emits "Timed out".
    emit_conn_request(
        &gateway,
        "op-dead",
        0,
        vec![mcp_target("linear", "remove", "pending", json!({}))],
    );
    card(&harness);
    emit_conn_update(
        &gateway,
        "op-dead",
        1,
        vec![mcp_target("linear", "remove", "not_connected", json!({}))],
        true,
        Some("deadline"),
    );
    gone(&harness);
    assert_eq!(last_line(&harness), "receipt: Timed out");
}

#[test]
fn connection_card_multi_row_steps_and_skip_and_resume() {
    let mut initial = state(SLOW);
    let env_field =
        json!([{"name": "LINEAR_API_KEY", "required": true, "secret": true, "default": ""}]);
    initial.pending_connection = Some(json!({
        "op_id": "op-pair",
        "seq": 0,
        "deadline_at": 9999999999.0,
        "timeout_seconds": 600.0,
        "targets": [
            mcp_target("linear", "install", "pending", json!({"required_env": env_field})),
            mcp_target("weather", "remove", "pending", json!({})),
        ],
    }));
    // Gateway reports status == "working" (not "waiting") for an open connection operation.
    initial.active.insert(
        "alpha".into(),
        vec![json!({"id": SLOW, "session_key": SLOW, "status": "working"})],
    );
    let gateway = FakeGateway::start(initial);
    let harness = connect(&gateway);
    wait_for("listed", || harness.core.conversation(SLOW.into()).is_ok());
    harness.core.open_conversation(SLOW.into()).unwrap();

    // Restored from `session.resume.pending_connection` as 1 of 2!
    let Request::Connection { id, step, .. } = card(&harness) else {
        panic!("expected restored connection card");
    };
    assert_eq!(id, "op-pair/linear");
    assert_eq!(
        step,
        Some(QuestionStep {
            number: 1,
            count: 2
        })
    );

    // Skipping row 1 advances immediately to row 2 (2 of 2).
    harness.core.skip_request(SLOW.into(), id).unwrap();
    let call = gateway.called("connection.respond");
    assert_eq!(
        call["result"]["targets"],
        json!([{"name": "linear", "status": "skipped"}])
    );
    let Request::Connection {
        id: id2,
        step: step2,
        title: title2,
        ..
    } = card(&harness)
    else {
        panic!("expected second row");
    };
    assert_eq!(id2, "op-pair/weather");
    assert_eq!(title2, "Alpha wants to remove weather");
    assert_eq!(
        step2,
        Some(QuestionStep {
            number: 2,
            count: 2
        })
    );
    assert_eq!(last_line(&harness), "receipt: Skipped linear");

    // Allow row 2 and settle.
    harness
        .core
        .answer_connection(SLOW.into(), id2, HashMap::new())
        .unwrap();
    emit_conn_update(
        &gateway,
        "op-pair",
        1,
        vec![
            mcp_target(
                "linear",
                "install",
                "skipped",
                json!({"required_env": env_field}),
            ),
            mcp_target("weather", "remove", "connected", json!({})),
        ],
        true,
        Some("all_resolved"),
    );
    gone(&harness);
    assert_eq!(last_line(&harness), "receipt: Removed weather");
}

#[test]
fn fixture_connection_cards_cover_key_two_fail_swap_and_remove() {
    let harness = crate::support::harness();
    let id = harness
        .roster()
        .bots
        .into_iter()
        .find(|b| b.id == "civic")
        .unwrap()
        .chat
        .conversation_id;
    harness.core.open_conversation(id.clone()).unwrap();

    // `ask connect fail`: fails on first submit, connects on retry.
    harness
        .core
        .send(id.clone(), "ask connect fail".into(), None)
        .unwrap();
    let Request::Connection {
        id: req_id, phase, ..
    } = harness.conversation(&id).request.unwrap()
    else {
        panic!("expected connection card");
    };
    assert_eq!(phase, ConnectionPhase::Pending);
    harness
        .core
        .answer_connection(
            id.clone(),
            req_id.clone(),
            HashMap::from([("LINEAR_API_KEY".into(), "made-up-1".into())]),
        )
        .unwrap();
    assert!(matches!(
        harness.conversation(&id).request,
        Some(Request::Connection {
            phase: ConnectionPhase::Connecting,
            ..
        })
    ));
    harness.clock.advance(500);
    harness.core.tick();
    assert!(matches!(
        harness.conversation(&id).request,
        Some(Request::Connection {
            phase: ConnectionPhase::Failed,
            attempt: 1,
            ..
        })
    ));
    harness
        .core
        .answer_connection(
            id.clone(),
            req_id,
            HashMap::from([("LINEAR_API_KEY".into(), "made-up-2".into())]),
        )
        .unwrap();
    harness.clock.advance(500);
    harness.core.tick();
    assert!(harness.conversation(&id).request.is_none());
    let lines = transcript(&harness.conversation(&id));
    assert!(
        lines
            .iter()
            .any(|l| l == "receipt: Key sent · linear added, 12 tools")
    );
}
