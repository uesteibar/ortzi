//! Every request that a rig gateway can be made to put to him, answered through the seam. The rig has
//! a stand-in for `sudo` and for the password manager. What arrived there is checked by its presence:
//! no value is ever printed.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use ortzi_core::{ApprovalDecision, Request, SecretKind};
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::time::{Instant, timeout};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use super::intents::{a_session, asked, ends, request, request_goes, send};
use super::shell::Shell;
use crate::Rig;

/// Made up. It stands for a key, a password and a code.
const VALUE: &str = "made-up-7f3a";
/// The variable that names the browser of a rig, for the requests that need a page.
const BROWSER: &str = "ORTZI_RIG_BROWSER";
/// Far below the two minutes that the gateway waits for an answer that never comes.
const AT_ONCE: Duration = Duration::from_secs(30);

/// Sends `prompt`, answers what the bot asks, and returns the receipt and the last reply.
async fn answered(
    shell: &mut Shell,
    id: &str,
    prompt: &str,
    call: &str,
    mut params: Value,
) -> (Request, Vec<String>) {
    let request = asked(shell, id, prompt).await;
    println!("{prompt} -> {request:?}");
    params["requestId"] = json!(request.id());
    shell.intent(call, id, params).await;
    request_goes(shell, id).await;
    ends(shell, id, "reply: rig: done.").await;
    let said = format!("{:?}{:?}", shell.conversation(id), shell.roster());
    assert!(!said.contains(VALUE), "a value is on show");
    let mut lines = shell.lines(id);
    lines.retain(|line| !line.starts_with("worked: "));
    let receipt_and_reply = lines[lines.len() - 2..].to_vec();
    println!("  {receipt_and_reply:?}");
    (request, receipt_and_reply)
}

async fn a_key(shell: &mut Shell, rig: &Rig, place: &Value) {
    let stored = |number: u32| {
        let file = rig.home.join("profiles/alpha/.env");
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let name = format!("RIG_EXAMPLE_API_KEY_{number}=");
        text.lines()
            .any(|line| line.starts_with(&name) && line.len() > name.len())
    };
    let id = a_session(shell, place).await;
    let value = json!({"value": VALUE});
    let (request, said) = answered(shell, &id, "[[key 1]]", "answerSecret", value).await;
    let Request::Secret { kind, detail, .. } = request else {
        panic!("not a key");
    };
    assert_eq!(
        (kind, detail.as_str()),
        (SecretKind::Key, "RIG_EXAMPLE_API_KEY_1")
    );
    assert_eq!(said[0], "receipt: Key sent");
    assert!(stored(1), "the gateway has the key");

    let (_, said) = answered(shell, &id, "[[key 2]]", "skipRequest", json!({})).await;
    assert_eq!(said[0], "receipt: Skipped");
    assert!(!stored(2), "the gateway has no key that he skipped");
}

async fn a_sudo_password(shell: &mut Shell, place: &Value) {
    let id = a_session(shell, place).await;
    // Which `sudo` the shell of the bot finds, before the first command with it.
    send(shell, &id, "[[sudo]]").await;
    ends(shell, &id, "reply: rig: done.").await;
    let found = shell.lines(&id).pop().expect("a reply");
    assert!(
        found.contains("tools/rig/bin/sudo"),
        "the stand-in: {found}"
    );
    assert!(
        found.contains(r"NoNewPrivs:\t1"),
        "the real one cannot work: {found}"
    );

    let value = json!({"value": VALUE});
    let (request, said) = answered(shell, &id, "[[sudo example]]", "answerSecret", value).await;
    let Request::Secret { kind, detail, .. } = request else {
        panic!("not a password");
    };
    assert_eq!(
        (kind, detail.as_str()),
        (SecretKind::Sudo, "sudo cat /etc/rig-example.conf")
    );
    assert_eq!(said[0], "receipt: Password sent");
    assert!(said[1].contains("rig-sudo: a password came"), "{said:?}");
}

async fn a_vault(shell: &mut Shell, rig: &Rig, place: &Value) {
    let id = a_session(shell, place).await;
    let value = json!({"value": VALUE});
    let (request, said) = answered(shell, &id, "[[vault unlock]]", "answerSecret", value).await;
    assert_eq!(request.title(), "Unlock Bitwarden");
    assert_eq!(said[0], "receipt: Password sent");
    let unlocked = rig.home.join("os/home/rig-vault-unlocked");
    assert!(unlocked.exists(), "the stand-in had a master password");
}

async fn a_page(shell: &mut Shell, place: &Value) {
    if std::env::var_os(BROWSER).is_none() {
        println!("not proven here: a login and a code need {BROWSER}");
        return;
    }
    let id = a_session(shell, place).await;
    let login = json!({"identifier": "someone@example.com", "password": VALUE});
    let prompt = "[[page login]] [[vault save_login]]";
    let (request, said) = answered(shell, &id, prompt, "answerLogin", login).await;
    assert!(matches!(request, Request::Login { .. }));
    assert_eq!(said[0], "receipt: Login sent");
    assert!(said[1].contains(r#""success": true"#), "{said:?}");

    let id = a_session(shell, place).await;
    let code = json!({"value": VALUE});
    let prompt = "[[page code]] [[vault enter_code]]";
    let (request, said) = answered(shell, &id, prompt, "answerSecret", code).await;
    assert!(matches!(
        request,
        Request::Secret {
            kind: SecretKind::Code,
            ..
        }
    ));
    assert_eq!(said[0], "receipt: Code sent");
    assert!(said[1].contains(r#""success": true"#), "{said:?}");
}

/// The gateway asks the desktop app for its window. Ortzi says at once that it has none.
async fn a_window(shell: &mut Shell, place: &Value) {
    let id = a_session(shell, place).await;
    let start = Instant::now();
    send(shell, &id, "[[vault preview]]").await;
    ends(shell, &id, "reply: rig: done.").await;
    assert!(start.elapsed() < AT_ONCE, "the gateway did not wait");
    assert!(request(shell, &id).is_none());
    println!("declined: {:?}", shell.lines(&id).last());
}

async fn several_choices(shell: &mut Shell, place: &Value) {
    let id = a_session(shell, place).await;
    let prompt = "[[pick Which ones? | Android | macOS | Linux]]";
    let choices = json!({"choices": ["macOS", "Linux"]});
    let (request, said) = answered(shell, &id, prompt, "answerChoices", choices).await;
    assert!(matches!(
        request,
        Request::Question {
            multi_select: true,
            ..
        }
    ));
    assert_eq!(said[0], "receipt: Answered: macOS, Linux");
    let (one, other) = (said[1].contains("macOS"), said[1].contains("Linux"));
    assert!(one && other, "the bot has both: {said:?}");
}

async fn a_guarded_file(shell: &mut Shell, place: &Value) {
    let id = a_session(shell, place).await;
    let deny = json!({"decision": "deny"});
    let prompt = "[[write AGENTS.md | A rule.]]";
    let (request, said) = answered(shell, &id, prompt, "answerApproval", deny).await;
    let Request::Approval { title, choices, .. } = request else {
        panic!("not an approval");
    };
    assert!(title.ends_with("wants to edit a file"), "{title}");
    assert_eq!(
        choices,
        [ApprovalDecision::Deny, ApprovalDecision::AllowOnce]
    );
    assert_eq!(said[0], "receipt: Denied");
}

/// Another client of the gateway, as its terminal app is one: it takes a whole set of questions.
struct Other {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    asked: u64,
}

impl Other {
    async fn connect(rig: &Rig) -> Self {
        let url = rig.url.replacen("http", "ws", 1);
        let (socket, _) = connect_async(format!("{url}/api/ws?token={}", rig.token))
            .await
            .expect("the gateway answers");
        let mut other = Self { socket, asked: 0 };
        let able = json!({"server_requests": true});
        other
            .call("client.hello", json!({"capabilities": able}))
            .await;
        other
    }

    async fn call(&mut self, method: &str, params: Value) -> Value {
        self.asked += 1;
        let frame = json!({"jsonrpc": "2.0", "id": self.asked, "method": method, "params": params});
        self.socket
            .send(Message::text(frame.to_string()))
            .await
            .expect("sent");
        loop {
            let next = timeout(AT_ONCE, self.socket.next()).await;
            let frame = next.expect("in time").expect("open").expect("a frame");
            let Ok(frame) = serde_json::from_str::<Value>(frame.to_text().unwrap_or_default())
            else {
                continue;
            };
            if frame["id"] == self.asked {
                assert!(frame["error"].is_null(), "{method}: {}", frame["error"]);
                return frame["result"].clone();
            }
        }
    }
}

async fn questions_of_another_client(shell: &mut Shell, rig: &Rig, place: &Value) {
    let id = a_session(shell, place).await;
    let mut other = Other::connect(rig).await;
    let session = json!({"profile": "alpha", "session_id": id, "omit_messages": true});
    let live = other.call("session.resume", session).await;
    let prompt = "[[ask First? | a | b || Second? || Third? | x | y]]";
    let now = std::time::UNIX_EPOCH.elapsed().expect("a clock");
    let turn = json!({"profile": "alpha", "session_id": live["session_id"], "text": prompt,
        "submission_id": format!("{:032x}", now.as_nanos()), "clarify_batch": true});
    other.call("prompt.submit", turn).await;

    for (number, title, answer) in [
        (1, "First?", "b"),
        (2, "Second?", "Words"),
        (3, "Third?", "y"),
    ] {
        let shows = |s: &Shell| request(s, &id).is_some_and(|r| r.title() == title);
        shell.until("the next question", shows).await;
        let Some(Request::Question { id: one, step, .. }) = request(shell, &id) else {
            panic!("not a question");
        };
        let step = step.expect("a place among the three");
        assert_eq!((step.number, step.count), (number, 3));
        println!("{number} of {}: {title}", step.count);
        let params = json!({"requestId": one, "answer": answer});
        shell.intent("answerQuestion", &id, params).await;
    }
    request_goes(shell, &id).await;
    ends(shell, &id, "reply: rig: done.").await;
    let last = shell.lines(&id).pop().expect("a reply");
    assert!(last.contains("Words"), "the bot has the answers: {last}");
    println!("answered: {last}");
}

pub async fn every_request(rig: &Rig) {
    let shell = &mut Shell::start(&rig.url, &rig.token).await;
    let place = &json!({"botId": "alpha", "projectId": null});
    a_sudo_password(shell, place).await;
    a_key(shell, rig, place).await;
    a_vault(shell, rig, place).await;
    a_page(shell, place).await;
    a_window(shell, place).await;
    several_choices(shell, place).await;
    a_guarded_file(shell, place).await;
    questions_of_another_client(shell, rig, place).await;
    assert!(shell.roster().needs_you.is_empty(), "nothing still waits");
}
