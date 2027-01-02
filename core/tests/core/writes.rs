//! What he says of a session: read, pin, name and archive. The gateway stores these with the
//! session, so they go with no take-up of it, which would build an agent there.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::support::Harness;
use crate::support::fake_gateway::{FakeGateway, State, TOKEN};
use crate::support::scene::*;
use ortzi_core::{
    Conversation, ConversationPatch, CoreListener, FoundMessages, GatewayTiming, ModelPrefs,
    Notice, OrtziCore, OrtziError, Roster, SystemClock,
};
use serde_json::{Value, json};

/// The gateway with every session at these numbers in the listing.
fn numbered(revision: u64, generation: u64) -> State {
    let mut state = state("slow");
    for session in &mut state.sessions {
        session["runtime_revision"] = revision.into();
        session["runtime_generation"] = generation.into();
    }
    state
}

/// The next write that the gateway was asked for: the session, what is written, and the numbers
/// that it names.
fn written(gateway: &FakeGateway) -> (String, Value, u64, u64) {
    let params = gateway.called("session.mutate");
    (
        params["session_id"].as_str().unwrap_or_default().into(),
        params["payload"].clone(),
        params["expected_revision"].as_u64().unwrap_or_default(),
        params["expected_generation"].as_u64().unwrap_or_default(),
    )
}

fn taken_up(gateway: &FakeGateway) -> usize {
    gateway.state.lock().unwrap().resumed.len()
}

#[test]
fn a_read_mark_a_pin_a_name_and_an_archive_are_written_with_no_take_up() {
    let gateway = FakeGateway::start(numbered(4, 2));
    let harness = online(&gateway);

    harness.core.mark_unread("slow".into()).unwrap();
    assert_eq!(
        written(&gateway),
        ("slow".into(), json!({"unread": true}), 4, 2)
    );
    harness.core.mark_read("slow".into()).unwrap();
    assert_eq!(
        written(&gateway),
        ("slow".into(), json!({"unread": false}), 4, 2)
    );
    harness
        .core
        .set_session_pinned("atlas-1".into(), true)
        .unwrap();
    assert_eq!(
        written(&gateway),
        ("atlas-1".into(), json!({"pinned": true}), 4, 2)
    );
    harness
        .core
        .rename_session("atlas-2".into(), "Index plan".into())
        .unwrap();
    assert_eq!(
        written(&gateway),
        ("atlas-2".into(), json!({"title": "Index plan"}), 4, 2)
    );
    harness.core.archive("borealis-1".into()).unwrap();
    assert_eq!(
        written(&gateway),
        ("borealis-1".into(), json!({"archived": true}), 4, 2)
    );

    assert_eq!(taken_up(&gateway), 0);
}

/// A Hermes gateway tells of no change when a write is undone before it looks: these tests send
/// no event.
const UNTOLD: GatewayTiming = GatewayTiming {
    notice_window: Duration::from_secs(2),
    ..FAST
};

fn untold(gateway: &FakeGateway) -> Harness {
    let harness = connect_with(gateway, Arc::new(SystemClock), UNTOLD);
    harness.core.wait_online(PATIENCE).expect("online");
    harness
}

/// Changes a session at the gateway, as another device does.
fn elsewhere(gateway: &FakeGateway, id: &str, key: &str, value: Value) {
    let mut state = gateway.state.lock().unwrap();
    let session = state.sessions.iter_mut().find(|s| s["id"] == id);
    session.expect("a session")[key] = value;
}

#[test]
fn a_pin_that_another_device_undoes_at_once_shows() -> Result<(), OrtziError> {
    let gateway = FakeGateway::start(state("slow"));
    let harness = untold(&gateway);
    let read_before = listings(&gateway);
    harness.core.set_session_pinned("atlas-1".into(), true)?;
    // The read that follows the answer still has his pin.
    wait_for("the read after the answer", || {
        listings(&gateway) > read_before
    });
    assert_eq!(harness.roster().pinned.len(), 1);

    elsewhere(&gateway, "atlas-1", "pinned", false.into());

    wait_for("the unpin of the other device", || {
        harness.roster().pinned.is_empty()
    });
    Ok(())
}

#[test]
fn an_archive_that_another_device_undoes_at_once_shows() -> Result<(), OrtziError> {
    let gateway = FakeGateway::start(state("slow"));
    let harness = untold(&gateway);

    harness.core.archive("atlas-1".into())?;

    assert!(harness.conversation("atlas-1").archive.archived);
    // The gateway lists it as not archived: another device has restored it.
    wait_for("the restore of the other device", || {
        !harness.conversation("atlas-1").archive.archived
    });
    Ok(())
}

#[test]
fn a_read_mark_that_another_device_undoes_at_once_shows() -> Result<(), OrtziError> {
    let mut state = state("slow");
    let session = state.sessions.iter_mut().find(|s| s["id"] == "atlas-1");
    let session = session.expect("a session");
    session["unread"] = true.into();
    session["last_read_at"] = 0.0.into();
    let gateway = FakeGateway::start(state);
    let harness = untold(&gateway);
    let unread = || harness.session("alpha", "atlas-1").unwrap().unread;
    assert!(unread());

    gateway.state.lock().unwrap().holding = vec!["session.mutate".to_string()];
    harness.core.mark_read("atlas-1".into())?;
    assert!(!unread());

    // Another device marks it unread again before the write is answered.
    wait_for("the write", || {
        !gateway.state.lock().unwrap().held.is_empty()
    });
    elsewhere(&gateway, "atlas-1", "unread", true.into());
    elsewhere(&gateway, "atlas-1", "last_read_at", 0.0.into());
    gateway.release();

    wait_for("the mark of the other device", unread);
    Ok(())
}

/// Pins `atlas-1` as another device does, and has the gateway answer the next list that is asked
/// for as it was before. A Hermes gateway keeps its list of sessions for 5 s, and can keep one
/// that was read while a write landed. It tells of the write once.
fn pinned_elsewhere_and_listed_old_once(gateway: &FakeGateway) {
    let mut state = gateway.state.lock().unwrap();
    let mut after = state.sessions.clone();
    let session = after.iter_mut().find(|s| s["id"] == "atlas-1");
    session.expect("a session")["pinned"] = true.into();
    state.becomes = Some((1, after));
}

fn changed(gateway: &FakeGateway, bot: &str) {
    gateway.event(None, "sessions.changed", json!({ "profiles": [bot] }));
}

#[test]
fn a_pin_of_another_device_shows_when_the_list_after_its_notice_is_an_old_one() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = untold(&gateway);

    pinned_elsewhere_and_listed_old_once(&gateway);
    changed(&gateway, "alpha");

    wait_for("the pin of the other device", || {
        !harness.roster().pinned.is_empty()
    });
}

#[test]
fn a_bot_that_goes_on_changing_does_not_put_off_the_second_reading_of_another() {
    let gateway = FakeGateway::start(state("slow"));
    let harness = untold(&gateway);
    let read_before = listings(&gateway);

    pinned_elsewhere_and_listed_old_once(&gateway);
    changed(&gateway, "alpha");
    wait_for("the reading after the notice", || {
        listings(&gateway) > read_before
    });

    wait_for("the pin of the other device", || {
        changed(&gateway, "beta");
        !harness.roster().pinned.is_empty()
    });
}

#[test]
fn writes_made_at_once_on_numbers_that_have_passed_all_arrive() -> Result<(), OrtziError> {
    let mut state = numbered(1, 1);
    state.revision = Some(7);
    let gateway = FakeGateway::start(state);
    let harness = online(&gateway);

    harness.core.mark_unread("atlas-1".into())?;
    harness.core.set_session_pinned("atlas-1".into(), true)?;
    harness.core.set_session_pinned("atlas-1".into(), false)?;

    let asked: Vec<(Value, u64, u64)> = (0..4)
        .map(|_| written(&gateway))
        .map(|(_, payload, revision, generation)| (payload, revision, generation))
        .collect();
    // The first is told the present numbers and goes again. Each later one names what the
    // one before it was answered.
    assert_eq!(
        asked,
        [
            (json!({"unread": true}), 1, 1),
            (json!({"unread": true}), 7, 9),
            (json!({"pinned": true}), 8, 9),
            (json!({"pinned": false}), 9, 9),
        ]
    );
    assert_eq!(taken_up(&gateway), 0);
    Ok(())
}

/// How long a wait must go on to be taken for one that has not ended.
const STILL_WAITS: Duration = Duration::from_millis(300);

#[test]
fn a_quit_waits_for_what_he_wrote() {
    let gateway = FakeGateway::start(numbered(4, 2));
    let harness = online(&gateway);
    gateway.state.lock().unwrap().holding = vec!["session.mutate".into()];
    harness.core.mark_unread("slow".into()).unwrap();
    gateway.called("session.mutate");

    let core = harness.core.clone();
    let (finished, finish) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        core.finish();
        let _ = finished.send(());
    });
    assert!(finish.recv_timeout(STILL_WAITS).is_err(), "it did not wait");
    gateway.release();
    finish
        .recv_timeout(PATIENCE)
        .expect("it ends at the answer");
}

#[test]
fn a_core_that_is_closed_still_sends_what_he_wrote() {
    let gateway = FakeGateway::start(numbered(4, 2));
    let harness = online(&gateway);
    gateway.state.lock().unwrap().holding = vec!["session.mutate".into()];
    harness.core.mark_unread("slow".into()).unwrap();
    gateway.called("session.mutate");
    // One write goes at a time: this one has not gone out.
    harness.core.archive("atlas-1".into()).unwrap();

    drop(harness);
    gateway.release();

    assert_eq!(gateway.called("session.mutate")["session_id"], "atlas-1");
}

/// A listener that can keep the engine busy: the next roster after it is armed waits.
#[derive(Default)]
struct Stall {
    armed: Mutex<Option<(Sender<()>, Receiver<()>)>>,
}

impl CoreListener for Stall {
    fn roster_changed(&self, _: Roster) {
        let armed = self.armed.lock().unwrap().take();
        if let Some((there, go)) = armed {
            there.send(()).unwrap();
            let _ = go.recv_timeout(PATIENCE);
        }
    }
    fn conversation_opened(&self, _: Conversation) {}
    fn conversation_changed(&self, _: ConversationPatch) {}
    fn model_prefs_changed(&self, _: ModelPrefs) {}
    fn messages_found(&self, _: FoundMessages) {}
    fn notice_changed(&self, _: Notice) {}
}

#[test]
fn a_core_closed_while_it_is_busy_still_sends_what_he_wrote() {
    let gateway = FakeGateway::start(numbered(4, 2));
    let listener = Arc::new(Stall::default());
    let core = OrtziCore::gateway_with_timing(
        listener.clone(),
        Arc::new(SystemClock),
        gateway.url.clone(),
        TOKEN.to_string(),
        None,
        FAST,
    )
    .expect("a core");
    core.wait_online(PATIENCE).expect("online");

    // A new title gives a roster, which is said on the engine's thread.
    let (there, busy) = channel();
    let (go, waits) = channel();
    *listener.armed.lock().unwrap() = Some((there, waits));
    gateway.state.lock().unwrap().sessions[0]["title"] = "Renamed elsewhere".into();
    gateway.event(None, "sessions.changed", json!({}));
    busy.recv_timeout(PATIENCE).expect("the engine is busy");

    core.archive("atlas-1".into()).unwrap();
    drop(core);
    go.send(()).unwrap();

    assert_eq!(gateway.called("session.mutate")["session_id"], "atlas-1");
}
