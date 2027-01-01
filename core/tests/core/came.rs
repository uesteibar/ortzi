//! The rows that come while a conversation is open move in as they come; what the opening snapshot
//! holds, what loads above it and what came while it was closed is history and does not move.

use crate::support::{harness, transcript};
use ortzi_core::*;

const MER378: &str = "s_mer378";

fn worked(c: &Conversation) -> Vec<String> {
    let lines = c
        .items
        .iter()
        .filter(|i| matches!(i.body, ItemBody::Worked { .. }));
    lines.map(|i| i.id.clone()).collect()
}

#[test]
fn his_message_from_this_device_comes_live_and_is_named_before_it_comes() {
    let h = harness();
    let opened = h.open("c_civic");
    assert!(opened.came.is_empty(), "the opening snapshot is history");

    h.core
        .send("c_civic".into(), "One more thing".into(), None)
        .unwrap();

    let sent = h.caught_up("c_civic");
    let his = sent.items.last().unwrap().id.clone();
    assert_eq!(sent.came, std::slice::from_ref(&his));
    let changes: Vec<Change> = h.patches("c_civic").into_iter().map(|p| p.change).collect();
    let named = changes
        .iter()
        .position(|c| matches!(c, Change::CameChanged { came } if came.contains(&his)));
    let added = changes
        .iter()
        .position(|c| matches!(c, Change::ItemAdded { item } if item.id == his));
    assert!(
        named.unwrap() < added.unwrap(),
        "named before it comes: {changes:?}"
    );

    // The reply streams in: it is not one of them.
    h.settle();
    assert_eq!(h.caught_up("c_civic").came, [his]);
}

#[test]
fn the_worked_line_of_a_turn_that_ends_while_open_comes_live() {
    let h = harness();
    let opened = h.open(MER378);
    assert!(opened.status.is_some(), "its turn runs");
    let before = worked(&opened);

    h.core.stop(MER378.into()).unwrap();

    let ended = h.caught_up(MER378);
    let new: Vec<String> = worked(&ended)
        .into_iter()
        .filter(|id| !before.contains(id))
        .collect();
    assert_eq!(new.len(), 1, "{:?}", transcript(&ended));
    assert_eq!(ended.came, new);
    assert!(before.iter().all(|id| !ended.came.contains(id)));
}

#[test]
fn what_came_while_it_was_closed_or_before_it_opened_again_is_history() {
    let h = harness();
    h.core.send("c_civic".into(), "Ping".into(), None).unwrap();
    h.settle();
    assert!(h.open("c_civic").came.is_empty());

    h.core.send("c_civic".into(), "Pong".into(), None).unwrap();
    h.settle();
    assert_eq!(h.caught_up("c_civic").came.len(), 1);
    h.core.close_conversation("c_civic".into()).unwrap();

    let again = h.open("c_civic");
    assert!(again.came.is_empty(), "{:?}", again.came);
    assert_eq!(h.caught_up("c_civic").came, Vec::<String>::new());
}

#[test]
fn the_receipt_of_his_answer_here_comes_live() {
    let h = harness();
    let open = h.open("s_mer377");
    assert!(open.came.is_empty());
    let request_id = open.request.unwrap().id().to_string();

    h.core
        .answer_approval("s_mer377".into(), request_id, ApprovalDecision::AllowOnce)
        .unwrap();

    let answered = h.caught_up("s_mer377");
    assert_eq!(
        transcript(&answered).last().unwrap(),
        "receipt: Allowed once"
    );
    assert_eq!(answered.came, [answered.items.last().unwrap().id.clone()]);
}

#[test]
fn the_line_of_a_turn_that_fails_while_open_comes_live() {
    let h = harness();
    h.open("c_civic");

    h.core
        .send("c_civic".into(), "fail please".into(), None)
        .unwrap();
    h.settle();

    let ended = h.caught_up("c_civic");
    let failed = ended.items.last().unwrap();
    assert!(
        matches!(failed.body, ItemBody::Failed { .. }),
        "{:?}",
        transcript(&ended)
    );
    assert!(ended.came.contains(&failed.id), "{:?}", ended.came);
}
