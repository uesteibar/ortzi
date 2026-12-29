//! Empty projects, the order of the bots and the running tasks, on the fixture backend.

mod support;

use ortzi_core::*;
use support::{Harness, harness};

const MER378: &str = "s_mer378";
const EMPTY_PROJECT: &str = "p_atlas";

fn order(h: &Harness) -> Vec<String> {
    h.roster().bots.into_iter().map(|b| b.id).collect()
}

fn pin(h: &Harness, ids: &[&str]) {
    h.core
        .set_pinned_bots(ids.iter().map(|id| id.to_string()).collect())
        .unwrap();
}

#[test]
fn a_project_without_a_session_shows_under_its_bot() {
    let orbit = harness().bot("orbit");

    let empty = orbit
        .projects
        .iter()
        .find(|p| p.id.as_deref() == Some(EMPTY_PROJECT))
        .expect("the empty project");
    assert_eq!((empty.count, empty.sessions.len()), (0, 0));
}

#[test]
fn pinned_bots_lead_in_his_order_and_the_others_keep_theirs() {
    let h = harness();
    let before = order(&h);

    pin(&h, &["ledger", "nobody", "juno"]);

    let others: Vec<&String> = before
        .iter()
        .filter(|id| *id != "ledger" && *id != "juno")
        .collect();
    let after = order(&h);
    assert_eq!(after[..2], ["ledger", "juno"]);
    assert_eq!(after[2..].iter().collect::<Vec<_>>(), others);
    assert!(h.bot("juno").pinned);
    assert!(!h.bot("orbit").pinned);
}

#[test]
fn the_bot_with_the_latest_activity_comes_first_after_the_pinned_ones() {
    let h = harness();
    let last = order(&h).pop().unwrap();
    pin(&h, &["juno"]);
    h.advance(1000);

    h.core
        .send(format!("c_{last}"), "Are you there?".into(), None)
        .unwrap();

    assert_eq!(order(&h)[..2], ["juno".to_string(), last]);
}

#[test]
fn a_running_task_leaves_the_conversation_when_it_ends() {
    let h = harness();
    let opened = h.open(MER378);
    let kinds: Vec<TaskKind> = opened.tasks.iter().map(|t| t.kind).collect();
    assert_eq!(kinds, [TaskKind::Process, TaskKind::Subagent]);

    h.advance(5_000);

    let kinds: Vec<TaskKind> = h
        .conversation(MER378)
        .tasks
        .iter()
        .map(|t| t.kind)
        .collect();
    assert_eq!(kinds, [TaskKind::Subagent]);
    let (replayed, _) = h.replay(MER378);
    assert_eq!(replayed.tasks, h.conversation(MER378).tasks);
}
