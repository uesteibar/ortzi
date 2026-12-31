//! The approval selector on a rig: what a bot's mode and a chat's own switch do to real turns. A
//! rig's bots start on manual approvals.

use std::process::{Command, Stdio};
use std::time::Duration;

use ortzi_core::{Approval, ConnectionState, Request};
use serde_json::{Value, json};

use super::shell::{Shell, lines, over};
use crate::Rig;

/// Time for a shell to hear that its gateway went away and to find it again.
const PAST_A_RECONNECT: Duration = Duration::from_secs(10);
/// The start of the fake model's reply when its script has run out.
const DONE: &str = "reply: rig: done.";

/// The row in use and the rows that cannot be picked. `None` while the gateway was not asked.
fn selector(shell: &Shell, id: &str) -> Option<(Approval, Vec<Approval>)> {
    let approvals = shell.conversation(id).composer.approvals.as_ref()?;
    let disabled = approvals.rows.iter().filter(|row| row.disabled);
    Some((approvals.current, disabled.map(|row| row.choice).collect()))
}

async fn shows(shell: &mut Shell, id: &str, current: Approval, disabled: &[Approval]) {
    let wanted = Some((current, disabled.to_vec()));
    let what = format!("{current:?} with {disabled:?} disabled in {id}");
    shell.until(&what, |s| selector(s, id) == wanted).await;
}

async fn pick(shell: &mut Shell, id: &str, approval: &str) {
    shell
        .intent("setApproval", id, json!({"approval": approval}))
        .await;
}

/// A prompt whose turn runs a command that the gateway asks about.
fn command(tag: &str) -> String {
    format!("[[run {tag} | About to clean.]]")
}

fn ended(shell: &Shell, id: &str, prompt: &str) -> bool {
    let lines = lines(shell.conversation(id));
    let sent = lines
        .iter()
        .rposition(|line| *line == format!("user: {prompt}"));
    let after = sent.map(|at| &lines[at..]).unwrap_or_default();
    over(shell.conversation(id)) && after.iter().any(|line| line.contains(&DONE[7..]))
}

/// Waits for the turn of `prompt` to ask or to end. An approval that it asks for is denied. True
/// when it asked.
async fn asked(shell: &mut Shell, id: &str, prompt: &str) -> bool {
    shell
        .until("a request or the end of the turn", |s| {
            s.conversation(id).request.is_some() || ended(s, id, prompt)
        })
        .await;
    let Some(request) = shell.conversation(id).request.clone() else {
        return false;
    };
    assert!(matches!(request, Request::Approval { .. }), "{request:?}");
    let answer = json!({"requestId": request.id(), "decision": "deny"});
    shell.intent("answerApproval", id, answer).await;
    shell
        .until("the end of the turn", |s| ended(s, id, prompt))
        .await;
    true
}

async fn asks(shell: &mut Shell, id: &str, tag: &str) -> bool {
    let prompt = command(tag);
    shell.intent("send", id, json!({"text": prompt})).await;
    let asked = asked(shell, id, &prompt).await;
    println!(
        "{tag}: {}",
        if asked { "asks" } else { "runs without asking" }
    );
    asked
}

fn place(bot: &str) -> Value {
    json!({"botId": bot, "projectId": null})
}

/// A session with one finished turn that needed no approval.
async fn a_session(shell: &mut Shell, bot: &str) -> String {
    let prompt = "[[say Hi.]] [[say rig: done.]]";
    let id = shell.new_session(&place(bot), prompt).await;
    shell
        .until("the first turn", |s| over(s.conversation(&id)))
        .await;
    id
}

/// Stops the rig's gateway and starts it again on the same home.
pub fn restart(rig_name: &str) {
    let status = Command::new("just")
        .args(["rig-restart", rig_name])
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
        // The line it prints holds what signs in to the rig.
        .stdout(Stdio::null())
        .status()
        .expect("just runs");
    assert!(status.success(), "rig-restart failed");
}

pub async fn the_selector(rig: &Rig, rig_name: &str) {
    use Approval::{Ask, Manual, Off};
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    shell.bot_chats_work = true;

    // A session on Ask asks. On Off it does not, and another session of the bot still asks.
    let first = a_session(&mut shell, "alpha").await;
    let second = a_session(&mut shell, "alpha").await;
    shows(&mut shell, &first, Ask, &[]).await;
    assert!(asks(&mut shell, &first, "on-ask").await);
    pick(&mut shell, &first, "off").await;
    shows(&mut shell, &first, Off, &[]).await;
    assert!(!asks(&mut shell, &first, "on-off").await);
    assert!(asks(&mut shell, &second, "other-session").await);

    // A draft set to Off never asks, not even in its first turn.
    let prompt = command("first-turn");
    let params = json!({"place": place("alpha"), "text": prompt, "approval": "off"});
    let created = shell.ask("createSession", params).await;
    let drafted = created
        .expect("createSession")
        .as_str()
        .expect("an id")
        .to_string();
    shell.open(&drafted).await;
    assert!(!asked(&mut shell, &drafted, &prompt).await);
    shows(&mut shell, &drafted, Off, &[]).await;
    println!("draft on Off: no request in its first turn");

    // A mode picked in the bot chat reaches a session that is open. The other bot keeps its own.
    let chat = shell.bot("alpha").chat.conversation_id.clone();
    let other = a_session(&mut shell, "beta").await;
    shell.open(&chat).await;
    shows(&mut shell, &chat, Manual, &[]).await;
    pick(&mut shell, &chat, "off").await;
    shows(&mut shell, &chat, Off, &[]).await;
    shows(&mut shell, &second, Off, &[Ask]).await;
    assert!(!asks(&mut shell, &second, "bot-off").await);
    shows(&mut shell, &other, Ask, &[]).await;
    assert!(asks(&mut shell, &other, "other-bot").await);
    pick(&mut shell, &chat, "manual").await;
    shows(&mut shell, &second, Ask, &[]).await;
    assert!(asks(&mut shell, &second, "bot-manual").await);
    shows(&mut shell, &first, Off, &[]).await;

    // After a restart the gateway's session.info says the switch is off while it is on. The app
    // still shows Off: the shell that was connected, and one that starts afterwards.
    restart(rig_name);
    shell.listen(PAST_A_RECONNECT).await;
    shell
        .until("the gateway again", |s| {
            s.state() == Some(ConnectionState::Online)
        })
        .await;
    shell.open(&first).await;
    shows(&mut shell, &first, Off, &[]).await;
    assert!(!asks(&mut shell, &first, "after-restart").await);
    drop(shell);

    let mut shell = Shell::start(&rig.url, &rig.token).await;
    shell.open(&first).await;
    shows(&mut shell, &first, Off, &[]).await;
    shell.open(&second).await;
    shows(&mut shell, &second, Ask, &[]).await;
    assert!(asks(&mut shell, &second, "after-restart-on-ask").await);
}
