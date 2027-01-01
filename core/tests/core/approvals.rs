//! The approval selector: the mode of a bot, set in its bot chat, and the switch of one chat.

use crate::support::Harness;
use crate::support::fake_gateway::{FakeGateway, NEW_SESSION};
use crate::support::scene::*;
use ortzi_core::{Approval, Approvals, Effort, PlaceRef, Push};
use serde_json::json;

const SESSION: &str = "slow";

fn shown(harness: &Harness, id: &str) -> Option<Approvals> {
    harness.conversation(id).composer.approvals
}

fn current(harness: &Harness, id: &str) -> Option<Approval> {
    shown(harness, id).map(|approvals| approvals.current)
}

fn waits_for(harness: &Harness, id: &str, choice: Approval) {
    wait_for("the approval setting", || {
        current(harness, id) == Some(choice)
    });
}

fn rows(approvals: &Approvals) -> Vec<(Approval, &str, bool)> {
    approvals
        .rows
        .iter()
        .map(|row| (row.choice, row.detail.as_str(), row.disabled))
        .collect()
}

/// A gateway where `alpha` is in this mode, and these chats run without asking.
fn set_to(mode: &str, without_asking: &[&str]) -> FakeGateway {
    let mut state = state(SESSION);
    state.modes.insert("alpha".into(), mode.into());
    state.unasked = without_asking.iter().map(|id| id.to_string()).collect();
    FakeGateway::start(state)
}

fn alpha() -> PlaceRef {
    PlaceRef {
        bot_id: "alpha".into(),
        project_id: None,
    }
}

fn draft_shows(harness: &Harness) -> Option<Approvals> {
    harness.core.draft(alpha()).unwrap().composer.approvals
}

#[test]
fn a_session_asks_as_its_bot_is_set_and_can_be_told_to_run_without_asking() {
    let gateway = set_to("smart", &[]);
    let harness = opened(&gateway, SESSION);
    waits_for(&harness, SESSION, Approval::Ask);

    let approvals = shown(&harness, SESSION).unwrap();
    assert_eq!(approvals.title, "Approvals · this chat");
    assert_eq!(
        rows(&approvals),
        [
            (Approval::Ask, "As Alpha is set: Smart", false),
            (
                Approval::Off,
                "Run without asking, in this chat only",
                false
            ),
        ]
    );

    harness
        .core
        .set_approval(SESSION.into(), Approval::Off)
        .unwrap();

    assert_eq!(current(&harness, SESSION), Some(Approval::Off));
    let sent = gateway.called("config.set");
    assert_eq!(
        sent,
        json!({"profile": "alpha", "session_id": SESSION, "key": "yolo", "value": "1"})
    );
}

#[test]
fn a_session_of_a_bot_that_is_off_is_off_and_cannot_be_told_to_ask() {
    let gateway = set_to("off", &[]);
    let harness = opened(&gateway, SESSION);
    waits_for(&harness, SESSION, Approval::Off);

    let approvals = shown(&harness, SESSION).unwrap();
    assert_eq!(
        rows(&approvals)[0],
        (
            Approval::Ask,
            "Alpha is set to Off. Change it in its bot chat.",
            true
        )
    );
    let refused = harness.core.set_approval(SESSION.into(), Approval::Ask);
    assert!(refused.is_err());
    // The draft of a session of that bot shows the same.
    assert_eq!(draft_shows(&harness), Some(approvals));
}

/// The row is in use already. Taken as a choice of the chat, it would outlast the bot's Off unseen.
#[test]
fn off_under_a_bot_that_is_off_sets_nothing_of_the_chat_itself() {
    let gateway = set_to("off", &[]);
    let harness = opened(&gateway, SESSION);
    waits_for(&harness, SESSION, Approval::Off);

    harness
        .core
        .set_approval(SESSION.into(), Approval::Off)
        .unwrap();
    harness
        .core
        .create_session_with_files(
            alpha(),
            "Go.".into(),
            None,
            Some(Effort::High),
            None,
            Vec::new(),
            Some(Approval::Off),
        )
        .unwrap();

    let before = gateway.called_until("prompt.submit");
    assert!(before.iter().all(|(method, _)| method != "config.set"));
    let info = json!({"approval_mode": "manual", "yolo": false});
    gateway.event(Some(SESSION), "session.info", info);
    waits_for(&harness, SESSION, Approval::Ask);
}

#[test]
fn the_bot_chat_sets_the_mode_that_its_chats_ask_by() {
    let gateway = set_to("manual", &[]);
    let harness = opened(&gateway, CHAT);
    waits_for(&harness, CHAT, Approval::Manual);
    harness.core.open_conversation(SESSION.into()).unwrap();
    harness.core.wait_loaded(SESSION, PATIENCE).unwrap();
    waits_for(&harness, SESSION, Approval::Ask);

    let approvals = shown(&harness, CHAT).unwrap();
    assert_eq!(approvals.title, "Approvals · every chat of Alpha");
    assert_eq!(
        rows(&approvals),
        [
            (Approval::Manual, "Ask before every risky action", false),
            (
                Approval::Smart,
                "Judge each action, ask when in doubt",
                false
            ),
            (Approval::Off, "Run without asking", false),
        ]
    );

    harness
        .core
        .set_approval(CHAT.into(), Approval::Smart)
        .unwrap();

    assert_eq!(
        gateway.called("config.set"),
        json!({"profile": "alpha", "key": "approvals.mode", "value": "smart"})
    );
    assert_eq!(current(&harness, CHAT), Some(Approval::Smart));
    let detail = |approvals: Approvals| approvals.rows[0].detail.clone();
    assert_eq!(
        shown(&harness, SESSION).map(detail),
        Some("As Alpha is set: Smart".to_string())
    );
    assert_eq!(
        draft_shows(&harness).map(detail),
        Some("As Alpha is set: Smart".to_string())
    );
}

#[test]
fn a_bot_chat_that_runs_without_asking_shows_off_and_a_pick_ends_that() {
    let gateway = set_to("manual", &[CHAT]);
    let harness = opened(&gateway, CHAT);
    waits_for(&harness, CHAT, Approval::Off);

    harness
        .core
        .set_approval(CHAT.into(), Approval::Manual)
        .unwrap();

    let sent = gateway.called("config.set");
    assert_eq!(sent["key"], "yolo");
    assert_eq!(sent["value"], "0");
    waits_for(&harness, CHAT, Approval::Manual);
}

#[test]
fn a_refused_change_goes_back_and_says_why() {
    let gateway = set_to("manual", &[]);
    let harness = opened(&gateway, SESSION);
    waits_for(&harness, SESSION, Approval::Ask);
    let refusals = [("config.set".to_string(), "locked".to_string())];
    gateway.state.lock().unwrap().refusals = refusals.into();

    harness
        .core
        .set_approval(SESSION.into(), Approval::Off)
        .unwrap();

    waits_for(&harness, SESSION, Approval::Ask);
    wait_for("the line", || {
        harness.conversation(SESSION).composer.refused
            == Some("The gateway refused the approval setting: locked.".to_string())
    });
}

#[test]
fn a_message_does_not_overtake_a_change_of_the_switch() {
    let gateway = set_to("manual", &[]);
    let harness = opened(&gateway, SESSION);
    waits_for(&harness, SESSION, Approval::Ask);
    gateway.state.lock().unwrap().holding = vec!["config.set".into()];

    harness
        .core
        .set_approval(SESSION.into(), Approval::Off)
        .unwrap();
    gateway.called("config.set");
    harness
        .core
        .send(SESSION.into(), "Go.".into(), None)
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(gateway.calls("prompt.submit"), 0);

    gateway.release();
    gateway.called("prompt.submit");
}

#[test]
fn a_new_session_of_a_draft_set_to_off_is_switched_before_its_first_message() {
    let gateway = set_to("manual", &[]);
    let harness = online(&gateway);
    wait_for("the mode", || draft_shows(&harness).is_some());

    let id = harness
        .core
        .create_session_with_files(
            alpha(),
            "Go.".into(),
            None,
            Some(Effort::High),
            None,
            Vec::new(),
            Some(Approval::Off),
        )
        .unwrap();

    let before = gateway.called_until("prompt.submit");
    let switched = before.iter().find(|(method, _)| method == "config.set");
    let (_, params) = switched.expect("the switch before the message");
    assert_eq!(params["session_id"], NEW_SESSION);
    assert_eq!(params["value"], "1");
    harness.core.open_conversation(id.clone()).unwrap();
    waits_for(&harness, &id, Approval::Off);
}

#[test]
fn a_new_session_that_cannot_be_switched_still_gets_its_message_and_says_so() {
    let gateway = set_to("manual", &[]);
    let harness = online(&gateway);
    let refusals = [("config.set".to_string(), "locked".to_string())];
    gateway.state.lock().unwrap().refusals = refusals.into();

    let id = harness
        .core
        .create_session_with_files(
            alpha(),
            "Go.".into(),
            None,
            Some(Effort::High),
            None,
            Vec::new(),
            Some(Approval::Off),
        )
        .unwrap();

    gateway.called("prompt.submit");
    harness.core.open_conversation(id.clone()).unwrap();
    waits_for(&harness, &id, Approval::Ask);
    wait_for("the line", || {
        harness.conversation(&id).composer.refused.is_some()
    });
}

#[test]
fn nothing_is_shown_until_the_switch_is_read() {
    let gateway = set_to("manual", &[SESSION]);
    gateway.state.lock().unwrap().holding = vec!["config.get".into()];
    let harness = opened(&gateway, SESSION);
    gateway.called("config.get");

    assert_eq!(shown(&harness, SESSION), None);
    gateway.state.lock().unwrap().holding.clear();
    gateway.release();
    waits_for(&harness, SESSION, Approval::Off);
}

/// What was read before he left a chat is not shown as read when he comes back to it.
#[test]
fn a_chat_that_opens_again_shows_no_approvals_until_they_are_read() {
    let gateway = set_to("manual", &[SESSION]);
    let harness = opened(&gateway, SESSION);
    waits_for(&harness, SESSION, Approval::Off);
    harness.core.close_conversation(SESSION.into()).unwrap();
    // Another device turns the switch off while he is away.
    gateway.state.lock().unwrap().unasked.clear();
    gateway.state.lock().unwrap().holding = vec!["config.get".into()];
    let before = harness.pushes().len();
    harness.core.open_conversation(SESSION.into()).unwrap();

    let opening = harness.pushes().split_off(before);
    let opening = opening.into_iter().find_map(|push| match push {
        Push::Conversation(c) if c.id == SESSION => Some(c),
        _ => None,
    });
    // The first that the shell gets of it, before anything could be asked.
    assert_eq!(opening.expect("a snapshot").composer.approvals, None);
    gateway.state.lock().unwrap().holding.clear();
    gateway.release();
    waits_for(&harness, SESSION, Approval::Ask);
}

/// The catch up that is on its way has read the switch already, and will not read it again.
#[test]
fn a_chat_that_opens_again_while_it_is_caught_up_gets_its_approvals() {
    let gateway = set_to("manual", &[SESSION]);
    let harness = mid_turn(&gateway, SESSION);
    waits_for(&harness, SESSION, Approval::Off);
    // The catch up of the next connection stays on its way, after it has read the settings.
    gateway.state.lock().unwrap().holding = vec!["session.events.since".into()];
    gateway.drop_clients();
    gateway.called("session.events.since");
    waits_for(&harness, SESSION, Approval::Off);

    harness.core.close_conversation(SESSION.into()).unwrap();
    open(&harness, SESSION);

    waits_for(&harness, SESSION, Approval::Off);
}

/// As after a restart of the gateway: what it says on resume is not what the chat does.
#[test]
fn the_switch_is_read_again_after_a_reconnect() {
    let gateway = set_to("manual", &[]);
    let harness = opened(&gateway, SESSION);
    waits_for(&harness, SESSION, Approval::Ask);
    gateway.state.lock().unwrap().unasked = [SESSION.to_string()].into();

    gateway.drop_clients();

    waits_for(&harness, SESSION, Approval::Off);
}

#[test]
fn a_session_info_brings_the_new_mode_of_the_bot() {
    let gateway = set_to("manual", &[]);
    let harness = opened(&gateway, SESSION);
    waits_for(&harness, SESSION, Approval::Ask);

    let info = json!({"approval_mode": "off", "yolo": false});
    gateway.event(Some(SESSION), "session.info", info);

    waits_for(&harness, SESSION, Approval::Off);
}
