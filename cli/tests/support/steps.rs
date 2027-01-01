//! What a turn of a rig gateway does, step by step: in the client that sent it, in one that comes
//! in the middle, and in a process that reads it from the history.

use ortzi_core::{Conversation, Item, ItemBody, Step};
use serde_json::json;

use super::shell::{Shell, as_history, over};
use crate::Rig;

const GOOD: &str = "echo rig-good";
const BAD: &str = "ls rig-no-such-folder";
const SLOW: &str = "sleep 12 && echo rig-tool-finished";

/// The line that stays after the turn, and its steps.
fn worked(conversation: &Conversation) -> (String, Vec<Step>) {
    let items = conversation.items.iter();
    let mut worked = items.filter_map(|item| match &item.body {
        ItemBody::Worked { line, steps } => Some((line.clone(), steps.clone())),
        _ => None,
    });
    let found = worked.next().expect("a line");
    assert!(worked.next().is_none(), "one line for the turn");
    found
}

fn lines_of(steps: &[Step]) -> Vec<&str> {
    steps.iter().map(|step| step.line.as_str()).collect()
}

/// The items of a history. Only the client that sent a steer knows the id of its bubble, after
/// which the reply below it is named.
fn told(conversation: &Conversation) -> Vec<Item> {
    let mut items = as_history(conversation);
    let steer = |item: &Item| matches!(item.body, ItemBody::User { steer: true, .. });
    let from = items.iter().position(steer).unwrap_or(items.len());
    for item in &mut items[from..] {
        if !matches!(item.body, ItemBody::Worked { .. }) {
            item.id.clear();
        }
    }
    items
}

/// A good command, a failed one, an edit, three reads at once, text, and a steer while a command
/// runs.
pub async fn each_shows_and_stays(rig: &Rig) {
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let place = json!({"botId": "alpha", "projectId": null});
    let text = format!(
        "[[together run {GOOD}]] [[together run cd . && {BAD}]] [[write rig-notes.md | rig-word]] \
         [[together read rig-notes.md || search rig-word || search rig-other]] \
         [[tool 12 | Now the slow one.]] [[say All done.]]"
    );
    let id = shell.new_session(&place, &text).await;
    let runs = |s: &Shell, what: &str| {
        let status = s.conversation(&id).status.as_ref();
        status.is_some_and(|status| status.text == what && status.command)
    };
    shell.until("the slow command", |s| runs(s, SLOW)).await;
    let said = shell.said(&id).to_vec();
    println!("the line, live: {said:?}");
    let wanted = [
        GOOD,
        BAD,
        "Writing rig-notes.md",
        "Reading rig-notes.md and 2 more",
        "Writing the reply",
        SLOW,
    ];
    let mut heard = said.iter();
    for text in wanted {
        assert!(heard.any(|said| said == text), "never {text:?}: {said:?}");
    }

    // A client that comes now has them all, and what runs.
    let mut late = Shell::start(&rig.url, &rig.token).await;
    late.open(&id).await;
    let steps = |s: &Shell| {
        let status = s.conversation(&id).status.clone();
        status.map(|status| status.steps).unwrap_or_default()
    };
    late.until("what runs, and the steps before it", |s| {
        runs(s, SLOW) && steps(s).len() == 7
    })
    .await;
    println!("the steps, late: {:?}", lines_of(&steps(&late)));
    let ended = |steps: &[Step]| steps.iter().filter(|step| step.ended_ms.is_some()).count();
    assert_eq!(ended(&steps(&late)), 6);
    assert_eq!(lines_of(&steps(&late)), lines_of(&steps(&shell)));

    let steer = json!({"text": "Hurry."});
    late.intent("send", &id, steer).await;
    for client in [&mut shell, &mut late] {
        client
            .until("the end of the turn", |s| {
                over(s.conversation(&id)) && s.lines(&id).contains(&"reply: All done.".into())
            })
            .await;
    }
    let live = shell.conversation(&id).clone();
    println!("items: {:?}", shell.lines(&id));
    let end = [
        "reply: Now the slow one.",
        "steer: Hurry.",
        "worked: 7",
        "reply: All done.",
    ];
    assert_eq!(shell.lines(&id)[1..], end);
    let (line, steps) = worked(&live);
    println!("{line}: {steps:#?}");
    assert!(line.starts_with("Worked for ") && line.ends_with(" · 7 steps"));
    assert_eq!(
        lines_of(&steps),
        [
            GOOD,
            BAD,
            "Wrote rig-notes.md",
            "Read rig-notes.md",
            "Searched for “rig-word”",
            "Searched for “rig-other”",
            SLOW,
        ]
    );
    let failed: Vec<bool> = steps.iter().map(|step| step.failed).collect();
    assert_eq!(failed[..2], [false, true]);
    assert!(!failed[2..].contains(&true), "{failed:?}");
    assert!(steps.iter().all(|step| step.started_ms.is_some()));

    // The other client and a new process have the same list.
    let fresh = rig.conversation(&id);
    assert_eq!(told(&fresh), told(&live));
    assert_eq!(told(late.conversation(&id)), told(&live));
    println!("fresh: {}", worked(&fresh).0);
}
