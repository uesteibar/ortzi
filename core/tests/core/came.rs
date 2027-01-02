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

/// The line of what a turn did, on a gateway: it can show at the end of the turn, or only once the
/// stored rows take the place of the live turn.
mod live_gateway {
    use ortzi_core::Conversation;
    use serde_json::{Value, json};

    use super::worked;
    use crate::support::fake_gateway::FakeGateway;
    use crate::support::scene::*;
    use crate::support::{Harness, transcript};

    const ID: &str = "slow";

    fn step(gateway: &FakeGateway, call: &str) {
        let call = json!({"name": "terminal", "tool_call_id": call, "args": {"command": "make"}});
        gateway.event(Some(ID), "tool.start", call.clone());
        gateway.event(Some(ID), "tool.complete", call);
    }

    /// An earlier turn with a step, as the gateway stores it.
    fn history() -> Vec<Value> {
        vec![
            row(1, "user", "Earlier."),
            ran("old", "terminal", &json!({"command": "ls"})),
            row(2, "assistant", "Listed."),
        ]
    }

    fn store(gateway: &FakeGateway, rows: &[Value]) {
        let mut state = gateway.state.lock().unwrap();
        state.rows.insert(ID.into(), json!(rows));
    }

    /// A chat with that history, open, and a turn that runs in it with one step.
    fn running() -> (FakeGateway, Harness, Value) {
        let mut state = state(ID);
        state.rows.insert(ID.into(), json!(history()));
        let gateway = FakeGateway::start(state);
        let harness = opened(&gateway, ID);
        harness.core.send(ID.into(), "Go.".into(), None).unwrap();
        let submission = gateway.called("prompt.submit")["submission_id"].clone();
        gateway.event(Some(ID), "message.start", json!({"turn_id": "t1"}));
        step(&gateway, "c1");
        wait_for("the step", || {
            let status = harness.conversation(ID).status;
            status.is_some_and(|status| !status.steps.is_empty())
        });
        (gateway, harness, submission)
    }

    /// The rows of that turn are stored, and it ends.
    fn ends(gateway: &FakeGateway, submission: &Value) {
        let mut rows = history();
        let mut asked = row(3, "user", "Go.");
        asked["display_metadata"] = json!({"submission_id": submission});
        rows.push(asked);
        rows.push(ran("c1", "terminal", &json!({"command": "make"})));
        rows.push(row(4, "assistant", "Made."));
        store(gateway, &rows);
        let persisted = json!({"submission_id": submission, "user_row_id": 3,
            "final_assistant_row_id": 4});
        let end = json!({"text": "Made.", "status": "complete", "usage": {},
            "persisted_turn": persisted});
        gateway.event(Some(ID), "message.complete", end);
        let idle = json!({"running": false, "pending": []});
        gateway.event(Some(ID), "session.info", idle);
    }

    /// Once both lines are there and the turn is over.
    fn ended(harness: &Harness) -> Conversation {
        wait_for("the line of the turn", || {
            let conversation = harness.conversation(ID);
            conversation.status.is_none() && worked(&conversation).len() == 2
        });
        harness.caught_up(ID)
    }

    #[test]
    fn the_worked_line_of_a_turn_that_ends_comes_live_and_is_named_before_it_comes() {
        let (gateway, harness, submission) = running();

        ends(&gateway, &submission);

        let ended = ended(&harness);
        let line = worked(&ended).remove(1);
        assert!(
            ended.came.contains(&line),
            "{:?} {:?}",
            ended.came,
            transcript(&ended)
        );
        assert!(!ended.came.contains(&worked(&ended)[0]), "{:?}", ended.came);
        let changes = harness.patches(ID).into_iter().map(|patch| patch.change);
        let changes: Vec<_> = changes.map(|change| format!("{change:?}")).collect();
        let first = |what: &str| {
            let found = changes
                .iter()
                .position(|c| c.starts_with(what) && c.contains(&line));
            found.unwrap_or_else(|| panic!("no {what} of {line}: {changes:#?}"))
        };
        assert!(first("CameChanged") < first("Item"), "{changes:#?}");
    }

    #[test]
    fn the_line_of_a_turn_of_another_device_that_ends_while_open_comes_live() {
        let mut state = state(ID);
        state.rows.insert(ID.into(), json!(history()));
        let gateway = FakeGateway::start(state);
        let harness = opened(&gateway, ID);
        let theirs = json!({"input_id": "theirs", "admission_id": "a1", "status": "started",
            "kind": "user", "text": "Go."});
        let busy = json!({"running": true, "pending": [theirs]});
        gateway.event(Some(ID), "session.info", busy);
        gateway.event(
            Some(ID),
            "message.start",
            json!({"turn_id": "t1", "admission_id": "a1"}),
        );
        step(&gateway, "c1");

        ends(&gateway, &json!("theirs"));

        let ended = ended(&harness);
        let line = worked(&ended).remove(1);
        assert!(
            ended.came.contains(&line),
            "{:?} {:?}",
            ended.came,
            transcript(&ended)
        );
        assert!(!ended.came.contains(&worked(&ended)[0]), "{:?}", ended.came);
    }

    #[test]
    fn the_lines_of_the_stored_history_are_not_named() {
        let (gateway, harness, submission) = running();
        ends(&gateway, &submission);
        let line = worked(&ended(&harness)).remove(1);
        harness.core.close_conversation(ID.into()).unwrap();

        open(&harness, ID);
        wait_for_listing(&gateway);

        let again = harness.caught_up(ID);
        assert_eq!(worked(&again).len(), 2, "{:?}", transcript(&again));
        assert!(!again.came.contains(&line), "{:?}", again.came);
        assert!(again.came.is_empty(), "{:?}", again.came);

        let fresh = opened(&gateway, ID);
        wait_for_listing(&gateway);
        let first = fresh.caught_up(ID);
        assert_eq!(worked(&first).len(), 2, "{:?}", transcript(&first));
        assert!(first.came.is_empty(), "{:?}", first.came);
    }
}
