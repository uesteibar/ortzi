//! The subagents of a bot on a rig gateway: the row of each in the chat, from its start to its
//! end, the same in a process that reads them from the history, and the sign of the chat in a
//! client that did not open it.

use std::time::Duration;

use ortzi_core::{ConnectionState, Conversation, ItemBody, Mark, Subagent, SubagentState};
use serde_json::json;

use super::approvals::restart;
use super::shell::{Shell, as_history, over};
use crate::Rig;

const TIDES: &str = "Look at the tides";
const BOATS: &str = "Count the boats";
const LOG: &str = "Read the harbour log";
/// How long the client that only watches is read between two looks at the chat.
const GLANCE: Duration = Duration::from_millis(100);

/// The items of the turn that starts them: his message, a reply, the subagents, the line of the
/// command that ran before them, and the last reply.
const FIRST_TURN: usize = 5;

/// The one item with subagents, and what stands over them.
fn group(conversation: &Conversation) -> Option<(Option<String>, Option<i64>, Vec<Subagent>)> {
    let bodies = conversation.items.iter().map(|item| item.body.clone());
    let mut groups = bodies.filter_map(|body| match body {
        ItemBody::Subagents {
            line,
            took_ms,
            subagents,
        } => Some((line, took_ms, subagents)),
        _ => None,
    });
    let group = groups.next();
    assert!(groups.next().is_none(), "one place");
    group
}

fn states(conversation: &Conversation) -> Vec<SubagentState> {
    let group = group(conversation).map(|(_, _, subagents)| subagents);
    group.iter().flatten().map(|one| one.state).collect()
}

/// The items with no clock in them: a live one has the time of this device, a stored one that of
/// the gateway. The answer to a note has an id of its own in a history.
fn told(conversation: &Conversation) -> Vec<(Option<String>, ItemBody)> {
    let items = as_history(conversation).into_iter();
    items
        .enumerate()
        .map(|(place, mut item)| {
            if let ItemBody::Subagents { subagents, .. } = &mut item.body {
                for one in subagents {
                    one.ended_ms = one.ended_ms.map(|end| end - one.started_ms);
                    one.started_ms = 0;
                }
            }
            ((place < FIRST_TURN).then_some(item.id), item.body)
        })
        .collect()
}

fn sign(shell: &Shell, id: &str) -> Option<Mark> {
    let projects = shell.bot("alpha").projects.iter();
    let mut sessions = projects.flat_map(|project| &project.sessions);
    let session = sessions.find(|session| session.conversation_id == id);
    session.map(|session| session.mark)
}

async fn starts(shell: &mut Shell, text: &str) -> String {
    let place = json!({"botId": "alpha", "projectId": null});
    let id = shell.new_session(&place, text).await;
    shell
        .until("the end of the turn, with subagents that run", |s| {
            let conversation = s.conversation(&id);
            states(conversation).contains(&SubagentState::Running)
                && conversation.items.len() >= FIRST_TURN
                && over(conversation)
        })
        .await;
    id
}

/// One ends early and well, one fails, and one ends last.
pub async fn each_shows_its_end(rig: &Rig) {
    use SubagentState::{Failed, Finished, Running};
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let mut watcher = Shell::start(&rig.url, &rig.token).await;
    let text = format!(
        "[[tool 0.1 | I ask three.]] [[delegate {TIDES} | 5 || {BOATS} | fail || {LOG} | 12]] \
         [[say They are off.]]"
    );
    let id = starts(&mut shell, &text).await;
    watcher
        .until("the sign of a chat that is not open", |s| {
            sign(s, &id) == Some(Mark::Working)
        })
        .await;

    // Each change of the group, until all of it is over.
    let mut seen: Vec<(Option<String>, Option<i64>, Vec<Subagent>)> = Vec::new();
    loop {
        let now = group(shell.conversation(&id)).expect("the group");
        if seen.last() != Some(&now) {
            println!("group: {now:?}");
            println!("lines: {:?}", shell.lines(&id));
            seen.push(now);
        }
        if !states(shell.conversation(&id)).contains(&Running) {
            break;
        }
        // The sign is there for as long as one runs.
        assert_eq!(sign(&watcher, &id), Some(Mark::Working));
        assert_eq!(sign(&shell, &id), Some(Mark::Working));
        shell.listen(GLANCE).await;
        watcher.listen(GLANCE).await;
    }
    let steps: Vec<Vec<SubagentState>> = seen
        .iter()
        .map(|(_, _, subagents)| subagents.iter().map(|one| one.state).collect())
        .collect();
    for step in [[Running, Failed, Running], [Finished, Failed, Running]] {
        assert!(steps.contains(&step.to_vec()), "{steps:?}");
    }
    assert_eq!(steps.last(), Some(&vec![Finished, Failed, Finished]));

    // The notes come after that, and are answered.
    shell
        .until("the answer to the last note", |s| {
            let conversation = s.conversation(&id);
            let (_, _, subagents) = group(conversation).expect("the group");
            let why = subagents[1].found.as_deref().unwrap_or_default();
            // The reason, which only a note says, and the answers to the two notes.
            why.starts_with("HTTP 400")
                && conversation.items.len() == FIRST_TURN + 2
                && over(conversation)
        })
        .await;
    let live = shell.conversation(&id).clone();
    let (line, took, subagents) = group(&live).expect("the group");
    println!("over: {line:?} after {took:?} ms");
    assert_eq!(line.as_deref(), Some("2 of 3 subagents finished, 1 failed"));
    assert_eq!(
        subagents[0].found.as_deref(),
        Some("Checked. Look at the tides.")
    );
    assert_eq!(
        subagents[2].found.as_deref(),
        Some("Checked. Read the harbour log.")
    );
    let took = |one: &Subagent| one.ended_ms.expect("an end") - one.started_ms;
    assert!((5_000..12_000).contains(&took(&subagents[0])));
    assert!(took(&subagents[2]) >= 12_000);

    let stored = rig.conversation(&id);
    println!("stored: {:?}", super::shell::lines(&stored));
    assert_eq!(told(&stored), told(&live));
    watcher
        .until("no sign any more", |s| sign(s, &id) != Some(Mark::Working))
        .await;
}

/// He stops one of two, and the other goes on to its end.
pub async fn he_stops_one(rig: &Rig) {
    use SubagentState::{Finished, Running, Stopped};
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let text = format!(
        "[[tool 0.1 | I ask two.]] [[delegate {TIDES} | 60 || {BOATS} | 12]] [[say They are off.]]"
    );
    let id = starts(&mut shell, &text).await;
    shell
        .until("both as tasks", |s| s.conversation(&id).tasks.len() == 2)
        .await;
    let tasks = shell.conversation(&id).tasks.clone();
    let task = tasks.iter().find(|task| task.title == TIDES);
    let task = task.expect("the first one is a task").id.clone();

    shell.intent("stopTask", &id, json!({"taskId": task})).await;
    shell
        .until("the stop", |s| {
            states(s.conversation(&id)) == [Stopped, Running]
        })
        .await;
    println!("stopped: {:?}", group(shell.conversation(&id)));
    shell
        .until("the other end, and the answer to the note", |s| {
            let conversation = s.conversation(&id);
            states(conversation) == [Stopped, Finished]
                && conversation.items.len() == FIRST_TURN + 1
                && over(conversation)
        })
        .await;

    let live = shell.conversation(&id).clone();
    let (line, _, subagents) = group(&live).expect("the group");
    println!("over: {line:?}, {subagents:?}");
    assert_eq!(
        line.as_deref(),
        Some("1 of 2 subagents finished, 1 stopped")
    );
    // It said nothing, and what the gateway writes in the place of that is for the model.
    assert_eq!(subagents[0].found, None);
    assert_eq!(told(&rig.conversation(&id)), told(&live));
}

/// He stops one that had said something: its row opens to that, and to nothing of the gateway's.
pub async fn a_stopped_one_keeps_what_it_said(rig: &Rig) {
    use SubagentState::Stopped;
    const HALF: &str = "Half of the tides are read.";
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let text = format!(
        "[[tool 0.1 | I ask one.]] [[delegate {TIDES} | 60 | {HALF}]] [[say It is off.]]"
    );
    let id = starts(&mut shell, &text).await;
    shell
        .until("it as a task", |s| s.conversation(&id).tasks.len() == 1)
        .await;
    let task = shell.conversation(&id).tasks[0].id.clone();

    shell.intent("stopTask", &id, json!({"taskId": task})).await;
    shell
        .until("the stop, and the answer to the note", |s| {
            let conversation = s.conversation(&id);
            states(conversation) == [Stopped]
                && conversation.items.len() == FIRST_TURN + 1
                && over(conversation)
        })
        .await;

    let live = shell.conversation(&id).clone();
    let (line, _, subagents) = group(&live).expect("the group");
    println!("over: {line:?}, {subagents:?}");
    assert_eq!(subagents[0].found.as_deref(), Some(HALF));
    assert_eq!(told(&rig.conversation(&id)), told(&live));
}

/// The gateway goes away under one, and its row does not stay on running.
pub async fn none_runs_after_a_restart(rig: &Rig, rig_name: &str) {
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let text = format!("[[tool 0.1 | I ask one.]] [[delegate {TIDES} | 60]] [[say It is off.]]");
    let id = starts(&mut shell, &text).await;

    tokio::task::block_in_place(|| restart(rig_name));

    shell
        .until("the gateway again", |s| {
            s.state() == Some(ConnectionState::Online)
        })
        .await;
    shell
        .until("the end of what is gone", |s| {
            states(s.conversation(&id)) == [SubagentState::Ended]
        })
        .await;
    println!("after the restart: {:?}", shell.lines(&id));
    shell
        .until("no sign", |s| sign(s, &id) != Some(Mark::Working))
        .await;
}
