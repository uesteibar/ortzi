//! The roster is kept on the device. A start shows it at once, and the gateway corrects it when
//! it answers. Once the gateway has answered, all is as if nothing had been kept.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::{sleep, spawn};
use std::time::Duration;

use crate::support::fake_gateway::{FakeGateway, LISTING, NEW_SESSION, State, TOKEN};
use crate::support::scene::*;
use crate::support::{Harness, NOW, Recorder};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ortzi_core::*;
use serde_json::{Value, json};

const STATUSES: &str = "session.active_list";
const ASSET: &str = "profiles.get_asset";
/// Longer than any test waits.
const NEVER: Duration = Duration::from_secs(600);
/// The gap does not end by itself.
const PATIENT: GatewayTiming = GatewayTiming { gap: NEVER, ..FAST };
const LAST_ROW: &str = "Hi, how can I help?";

/// An empty folder of the test's own.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let number = MADE.fetch_add(1, Ordering::SeqCst);
        let name = format!("ortzi-kept-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }

    fn files(&self) -> Vec<PathBuf> {
        let entries = fs::read_dir(&self.0).into_iter().flatten();
        entries.map(|entry| entry.unwrap().path()).collect()
    }

    /// The one file that is kept.
    fn file(&self) -> PathBuf {
        let files = self.files();
        assert_eq!(files.len(), 1, "{files:?}");
        files.into_iter().next().unwrap()
    }

    fn path(&self) -> Option<String> {
        Some(self.0.to_str().unwrap().to_string())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn start_with(url: &str, token: &str, folder: Option<String>, timing: GatewayTiming) -> Harness {
    let recorder = Arc::new(Recorder::default());
    let clock = Arc::new(ManualClock::new(NOW));
    let core = OrtziCore::gateway_with_timing(
        recorder.clone(),
        clock.clone(),
        url.to_string(),
        token.to_string(),
        folder,
        timing,
    )
    .expect("a core");
    Harness {
        core,
        clock,
        recorder,
    }
}

fn start(gateway: &FakeGateway, folder: &Folder) -> Harness {
    start_with(&gateway.url, TOKEN, folder.path(), PATIENT)
}

fn set(gateway: &FakeGateway, change: impl FnOnce(&mut State)) {
    change(&mut gateway.state.lock().unwrap());
}

fn hold(gateway: &FakeGateway, method: &str) {
    set(gateway, |state| state.holding.push(method.into()));
}

/// What a core shows that starts now and is not answered: what is kept.
fn kept(gateway: &FakeGateway, folder: &Folder) -> Roster {
    set(gateway, |state| state.slow = NEVER);
    let roster = start(gateway, folder).roster();
    set(gateway, |state| state.slow = Duration::ZERO);
    roster
}

fn wait_until_kept(gateway: &FakeGateway, folder: &Folder, what: impl Fn(&Roster) -> bool) {
    wait_for("the roster is kept", || what(&kept(gateway, folder)));
}

/// A run of the app that ends with its roster kept.
fn a_run(gateway: &FakeGateway, folder: &Folder, what: impl Fn(&Roster) -> bool) -> Roster {
    let harness = start(gateway, folder);
    harness.core.wait_online(PATIENCE).expect("online");
    wait_for("what the gateway says", || what(&harness.roster()));
    wait_until_kept(gateway, folder, all_of_it);
    harness.roster()
}

fn png() -> String {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend(64u32.to_be_bytes());
    png.extend(64u32.to_be_bytes());
    format!("data:image/png;base64,{}", STANDARD.encode(png))
}

fn marked(session: &mut Value, unread: bool) {
    session["unread"] = unread.into();
    session["last_read_at"] = (THEN - 1000.0).into();
}

/// A gateway with something unread, a pin, an archived session and a picture.
fn full() -> State {
    let mut state = state("slow");
    // Order of `state`: slow, atlas-1, atlas-2, borealis-1, the chat of alpha, a cron job.
    state.sessions[1]["pinned"] = true.into();
    marked(&mut state.sessions[2], true);
    state.sessions[3]["archived"] = true.into();
    marked(&mut state.sessions[4], true);
    state.profiles[0]["has_avatar"] = true.into();
    state.pictures.insert("alpha".into(), png());
    state
}

fn bot<'a>(roster: &'a Roster, id: &str) -> Option<&'a BotRow> {
    roster.bots.iter().find(|bot| bot.id == id)
}

fn row<'a>(roster: &'a Roster, id: &str) -> Option<&'a SessionRow> {
    let projects = roster.bots.iter().flat_map(|bot| &bot.projects);
    let mut rows = projects.flat_map(|project| &project.sessions);
    rows.find(|row| row.conversation_id == id)
}

/// All that `full` holds has arrived.
fn all_of_it(roster: &Roster) -> bool {
    bot(roster, "alpha").is_some_and(|alpha| {
        alpha.chat.unread && alpha.chat.preview == LAST_ROW && alpha.face.image.is_some()
    }) && row(roster, "atlas-2").is_some_and(|row| row.unread)
}

fn connection(roster: &Roster) -> ConnectionState {
    roster.connection.as_ref().expect("a connection").state
}

/// The rows without what only a live connection says.
fn apart_from_the_connection(roster: &Roster) -> Roster {
    Roster {
        revision: 0,
        connection: None,
        ..roster.clone()
    }
}

/// The rows without what is not kept: the quota, and what may be done with a session, which only
/// the gateway can allow.
fn what_is_kept(roster: &Roster) -> Roster {
    let mut roster = apart_from_the_connection(roster);
    roster.quota = None;
    let pinned = roster.pinned.iter_mut().map(|row| &mut row.session);
    let listed = roster.bots.iter_mut().flat_map(|bot| {
        let short = bot.short_list.iter_mut().flat_map(|g| &mut g.sessions);
        let all = bot.projects.iter_mut().flat_map(|p| &mut p.sessions);
        short.chain(all)
    });
    for row in pinned.chain(listed) {
        row.archive.allowed = false;
        row.archive.reason = None;
    }
    roster
}

#[test]
fn a_start_shows_the_bots_at_once_as_he_left_them() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    let left = a_run(&gateway, &folder, all_of_it);
    set(&gateway, |state| state.slow = NEVER);

    let harness = start(&gateway, &folder);

    let at_once = harness.roster();
    assert_eq!(connection(&at_once), ConnectionState::Returning);
    assert_eq!(what_is_kept(&at_once), what_is_kept(&left));
}

#[test]
fn what_works_and_what_needs_him_is_not_said_from_the_file() {
    let folder = Folder::new();
    let mut state = full();
    state.wait("atlas-1");
    state.prompts = vec![json!({"kind": "clarify", "prompt_id": "q1", "question": "Which?"})];
    let gateway = FakeGateway::start(state);
    let left = a_run(&gateway, &folder, |roster| {
        all_of_it(roster) && roster.needs_you.len() == 1
    });
    assert_eq!(row(&left, "atlas-1").unwrap().mark, Mark::NeedsYou);

    let at_once = kept(&gateway, &folder);

    assert!(at_once.needs_you.is_empty());
    let alpha = bot(&at_once, "alpha").unwrap();
    assert_eq!((alpha.sessions.needs_you, alpha.sessions.working), (0, 0));
    assert_eq!(alpha.sessions.unread, 1);
    assert!(
        alpha
            .projects
            .iter()
            .all(|project| !matches!(project.mark, Mark::NeedsYou | Mark::Working))
    );
    assert_eq!(row(&at_once, "atlas-1").unwrap().mark, Mark::None);
}

#[test]
fn the_file_is_for_its_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());

    a_run(&gateway, &folder, all_of_it);

    let mode = fs::metadata(folder.file()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

/// The roster and every conversation in it, without the counters of the pushes.
fn whole(harness: &Harness) -> (Roster, Vec<Conversation>, Roster) {
    let roster = harness.roster();
    let mut ids: Vec<String> = roster
        .bots
        .iter()
        .map(|b| b.chat.conversation_id.clone())
        .collect();
    let projects = roster.bots.iter().flat_map(|bot| &bot.projects);
    ids.extend(
        projects
            .flat_map(|p| &p.sessions)
            .map(|s| s.conversation_id.clone()),
    );
    let conversations = ids.into_iter().filter(|id| !id.is_empty()).map(|id| {
        open(harness, &id);
        // How this chat asks is read from the gateway once it is taken up, after its rows.
        wait_for("the approval selector", || {
            harness.conversation(&id).composer.approvals.is_some()
        });
        let conversation = harness.conversation(&id);
        harness.core.close_conversation(id).unwrap();
        Conversation {
            revision: 0,
            ..conversation
        }
    });
    let conversations = conversations.collect();
    (
        apart_from_the_connection(&roster),
        conversations,
        apart_from_the_connection(&harness.roster()),
    )
}

/// What the gateway holds after the app was closed: a session is gone, and a bot, one lost its
/// mark, one its pin and a new title, one is no longer archived and the chat of alpha has a new
/// reply, read elsewhere.
fn later() -> State {
    let mut state = full();
    state.profiles.remove(1);
    state.sessions[1]["title"] = json!("Renamed elsewhere");
    state.sessions[1]["pinned"] = false.into();
    let read = state.sessions[2].as_object_mut().unwrap();
    read.remove("unread");
    read.remove("last_read_at");
    state.sessions[3]["archived"] = false.into();
    marked(&mut state.sessions[4], false);
    state.sessions[4]["last_active"] = json!(THEN + 60.0);
    // After the reply: a gateway calls nothing read that was active since.
    state.sessions[4]["last_read_at"] = json!(THEN + 120.0);
    state.profiles[0]["canonical_session"]["last_active"] = json!(THEN + 60.0);
    let reply = crate::support::scene::row(3, "assistant", "The report is ready.");
    let rows = state.rows.get_mut(CHAT).unwrap();
    rows.as_array_mut().unwrap().push(reply);
    state.sessions.remove(0);
    state
        .sessions
        .push(session("fresh", "alpha", "New here", 0.5));
    state
}

/// How many listings of the sessions have been asked for.
fn asked(gateway: &FakeGateway) -> impl Fn() -> bool {
    let before = listings(gateway);
    move || listings(gateway) > before
}

#[test]
fn the_kept_roster_changes_nothing_once_the_gateway_has_answered() {
    let folder = Folder::new();
    let before = FakeGateway::start(full());
    a_run(&before, &folder, all_of_it);
    let after = later();
    let url = before.url.clone();
    {
        let mut state = before.state.lock().unwrap();
        // The sockets of the run before can still be closing.
        *state = State {
            open: state.open,
            ..after
        };
    }
    let read = |folder: Option<String>| {
        let harness = start_with(&url, TOKEN, folder, PATIENT);
        harness.core.wait_online(PATIENCE).expect("online");
        wait_for("the new reply", || {
            harness.bot("alpha").chat.preview == "The report is ready."
                && harness.bot("alpha").face.image.is_some()
                && !harness.bot("alpha").chat.unread
                // The models are asked for after the listing, and the quota names a provider
                // once they are in. The kept file has neither, so nothing above waits for them.
                && harness.roster().quota.is_some_and(|quota| !quota.is_empty())
        });
        harness
    };
    let without = read(None);
    let with = read(folder.path());

    assert_eq!(whole(&with), whole(&without));
}

#[test]
fn a_file_that_is_broken_of_another_version_or_of_another_gateway_is_no_file() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    a_run(&gateway, &folder, all_of_it);
    let path = folder.file();
    let written = fs::read_to_string(&path).unwrap();
    let mut newer: Value = serde_json::from_str(&written).unwrap();
    newer["version"] = json!(999);
    let shows_nothing = |url: &str, what: &str| {
        let harness = start_with(url, TOKEN, folder.path(), PATIENT);
        let roster = harness.roster();
        assert!(roster.bots.is_empty(), "{what}: {roster:?}");
        assert_eq!(connection(&roster), ConnectionState::Connecting, "{what}");
    };
    set(&gateway, |state| state.slow = NEVER);
    let other = FakeGateway::start(state("slow"));
    set(&other, |state| state.slow = NEVER);

    shows_nothing(&other.url, "another gateway");
    for (what, content) in [
        ("cut short", &written[..written.len() / 2]),
        ("another version", &newer.to_string()),
        ("empty", ""),
    ] {
        fs::write(&path, content).unwrap();
        shows_nothing(&gateway.url, what);
    }
}

#[test]
fn another_user_of_the_gateway_does_not_see_it() {
    let folder = Folder::new();
    let mut state = full();
    state.password = Some(crate::support::fake_gateway::PASSWORD.into());
    let gateway = FakeGateway::start(state);
    let sign_in = |username: &str| {
        OrtziCore::gateway_with_password_and_timing(
            Arc::new(Recorder::default()),
            gateway.url.clone(),
            username.into(),
            crate::support::fake_gateway::PASSWORD.into(),
            folder.path(),
            PATIENT,
        )
        .expect("a core")
    };
    let first = sign_in(crate::support::fake_gateway::USERNAME);
    first.wait_online(PATIENCE).expect("online");
    wait_for("the file", || !folder.files().is_empty());
    drop(first);
    set(&gateway, |state| state.slow = NEVER);

    assert!(sign_in("someone-else").roster().bots.is_empty());
    assert_eq!(
        sign_in(crate::support::fake_gateway::USERNAME)
            .roster()
            .bots
            .len(),
        3
    );
}

#[test]
fn a_disconnect_deletes_the_file_and_it_stays_deleted() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    let harness = start(&gateway, &folder);
    harness.core.wait_online(PATIENCE).expect("online");
    wait_for("the file", || !folder.files().is_empty());

    harness.core.forget_roster();

    assert!(folder.files().is_empty(), "{:?}", folder.files());
    set(&gateway, |state| {
        state.sessions[0]["title"] = json!("Renamed")
    });
    wait_for_listing(&gateway);
    sleep(FAST.keep_gap * 5);
    assert!(folder.files().is_empty(), "{:?}", folder.files());
}

#[test]
fn nothing_is_written_before_the_gateway_has_said_it() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    a_run(&gateway, &folder, all_of_it);
    let written = fs::read_to_string(folder.file()).unwrap();
    hold(&gateway, LISTING);
    let listing_asked = asked(&gateway);
    let harness = start(&gateway, &folder);
    wait_for("the listing asked", listing_asked);

    harness.core.mark_read("atlas-2".into()).unwrap();
    sleep(FAST.keep_gap * 5);

    assert_eq!(fs::read_to_string(folder.file()).unwrap(), written);
}

#[test]
fn what_he_sends_before_the_gateway_answers_goes_out_when_the_roster_is_in() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    a_run(&gateway, &folder, all_of_it);
    gateway.arrived();
    hold(&gateway, LISTING);
    let listing_asked = asked(&gateway);
    let harness = start(&gateway, &folder);
    let place = PlaceRef {
        bot_id: "alpha".into(),
        project_id: Some("p-atlas".into()),
    };

    harness
        .core
        .send("atlas-2".into(), "Go on.".into(), None)
        .unwrap();
    // A new session is answered when it is made, so the call waits beside.
    let maker = harness.core.clone();
    let making = spawn(move || maker.create_session(place, "Map it.".into(), None, None, None));
    // Connected, but it is not known yet what is there.
    wait_for("the listing asked", listing_asked);
    sleep(FAST.gap);
    let early = gateway.arrived();
    gateway.release();

    assert_eq!(making.join().unwrap().unwrap(), NEW_SESSION);
    let early: Vec<&str> = early.iter().map(|(method, _)| method.as_str()).collect();
    assert!(
        !early.contains(&"prompt.submit") && !early.contains(&"session.create"),
        "{early:?}"
    );
    let (mut created, mut said) = (None, Vec::new());
    wait_for("both sent", || {
        for (method, params) in gateway.arrived() {
            match method.as_str() {
                "session.create" => created = Some(params),
                "prompt.submit" => said.push(params["text"].clone()),
                _ => {}
            }
        }
        created.is_some() && said.len() == 2
    });
    assert_eq!(created.unwrap()["cwd"], "/work/Atlas");
    assert!(said.contains(&json!("Go on.")), "{said:?}");
    wait_for("the new session", || {
        row(&harness.roster(), NEW_SESSION).is_some()
    });
}

#[test]
fn a_session_from_the_file_cannot_be_archived_until_the_gateway_has_said() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    a_run(&gateway, &folder, all_of_it);
    hold(&gateway, STATUSES);
    let harness = start(&gateway, &folder);
    let allowed = |harness: &Harness| row(&harness.roster(), "atlas-2").unwrap().archive.allowed;
    assert!(!allowed(&harness));
    assert!(harness.core.archive("atlas-2".into()).is_err());

    // The first roster is in, which does not say what works.
    wait_for("the first roster", || {
        connection(&harness.roster()) == ConnectionState::Online
    });
    assert!(!allowed(&harness));

    gateway.release();

    wait_for("archiving is offered", || allowed(&harness));
    harness.core.archive("atlas-2".into()).unwrap();
}

#[test]
fn what_is_gone_at_the_gateway_goes_also_when_he_has_opened_it() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    a_run(&gateway, &folder, all_of_it);
    set(&gateway, |state| {
        state.profiles.remove(1);
        state.sessions.remove(2);
    });
    hold(&gateway, LISTING);
    let harness = start(&gateway, &folder);
    harness.core.open_conversation("atlas-2".into()).unwrap();
    harness.core.open_conversation("chat-beta".into()).unwrap();

    gateway.release();

    harness.core.wait_online(PATIENCE).expect("online");
    let roster = harness.roster();
    assert!(bot(&roster, "beta").is_none());
    assert!(row(&roster, "atlas-2").is_none());
    assert!(harness.core.conversation("atlas-2".into()).is_err());
    assert!(harness.core.conversation("chat-beta".into()).is_err());
}

#[test]
fn a_kept_chat_that_he_leaves_before_it_loads_stays_unread() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    a_run(&gateway, &folder, all_of_it);
    hold(&gateway, LISTING);
    let harness = start(&gateway, &folder);
    for id in ["atlas-2", CHAT] {
        harness.core.open_conversation(id.into()).unwrap();
        harness.core.close_conversation(id.into()).unwrap();
    }

    gateway.release();

    harness.core.wait_online(PATIENCE).expect("online");
    assert!(row(&harness.roster(), "atlas-2").unwrap().unread);
    assert!(harness.bot("alpha").chat.unread);
}

#[test]
fn a_chat_that_he_opens_before_the_gateway_answers_opens_when_it_does() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    a_run(&gateway, &folder, all_of_it);
    set(&gateway, |state| state.down = true);
    let harness = start_with(&gateway.url, TOKEN, folder.path(), FAST);
    harness.core.open_conversation(CHAT.into()).unwrap();
    wait_for("offline", || {
        connection(&harness.roster()) == ConnectionState::Offline
    });
    assert_eq!(harness.roster().bots.len(), 3);

    set(&gateway, |state| state.down = false);

    harness.core.wait_loaded(CHAT, PATIENCE).unwrap();
    wait_for_lines(
        &harness,
        CHAT,
        &["user: Hello.", "reply: Hi, how can I help?"],
    );
}

#[test]
fn a_wrong_token_is_said_at_once_over_the_kept_roster() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    a_run(&gateway, &folder, all_of_it);

    let harness = start_with(&gateway.url, "not-the-token", folder.path(), PATIENT);

    wait_for("the refusal", || {
        connection(&harness.roster()) == ConnectionState::Offline
    });
    let roster = harness.roster();
    assert_eq!(roster.bots.len(), 3);
    assert!(roster.connection.unwrap().message.is_some());
}

#[test]
fn a_chat_whose_rows_were_let_go_is_still_kept() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    let let_go = Duration::from_millis(100);
    let timing = GatewayTiming { let_go, ..PATIENT };
    let harness = start_with(&gateway.url, TOKEN, folder.path(), timing);
    harness.core.wait_online(PATIENCE).expect("online");
    wait_for("what the gateway says", || all_of_it(&harness.roster()));
    open(&harness, "atlas-2");
    harness.core.wait_loaded("atlas-2", PATIENCE).unwrap();

    harness.core.close_conversation("atlas-2".into()).unwrap();
    sleep(let_go * 10);
    drop(harness);

    let at_once = kept(&gateway, &folder);
    assert!(row(&at_once, "atlas-2").is_some());
}

#[test]
fn the_first_whole_list_is_kept_without_a_wait() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    let keep_gap = NEVER;
    let timing = GatewayTiming {
        keep_gap,
        ..PATIENT
    };
    let harness = start_with(&gateway.url, TOKEN, folder.path(), timing);
    harness.core.wait_online(PATIENCE).expect("online");

    // Nothing pauses or closes this core, as when the app quits or is killed.
    wait_until_kept(&gateway, &folder, |kept| row(kept, "atlas-2").is_some());
    drop(harness);
}

#[test]
fn what_the_roster_says_at_a_pause_is_written() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    let keep_gap = NEVER;
    let timing = GatewayTiming {
        keep_gap,
        ..PATIENT
    };
    let harness = start_with(&gateway.url, TOKEN, folder.path(), timing);
    harness.core.wait_online(PATIENCE).expect("online");
    wait_for("what the gateway says", || all_of_it(&harness.roster()));

    // The app can be killed at any time from here on.
    harness.core.pause();

    wait_until_kept(&gateway, &folder, all_of_it);
}

#[test]
fn what_he_sends_after_a_pause_at_the_start_waits_for_the_roster() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    a_run(&gateway, &folder, all_of_it);
    set(&gateway, |state| state.slow = NEVER);
    let harness = start(&gateway, &folder);
    harness.core.pause();
    // The pause is taken in before the gateway can answer.
    sleep(FAST.gap);
    set(&gateway, |state| state.slow = Duration::ZERO);
    hold(&gateway, LISTING);
    gateway.arrived();

    harness.core.resume();
    harness
        .core
        .send("atlas-2".into(), "Go on.".into(), None)
        .unwrap();
    sleep(FAST.gap);
    assert_eq!(connection(&harness.roster()), ConnectionState::Returning);
    gateway.release();

    wait_for("it goes out", || {
        let mut arrived = gateway.arrived().into_iter();
        arrived.any(|(method, params)| method == "prompt.submit" && params["text"] == "Go on.")
    });
}

#[test]
fn a_start_whose_first_try_hangs_goes_on_saying_connecting() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    a_run(&gateway, &folder, all_of_it);
    set(&gateway, |state| state.hole = true);
    let harness = start_with(&gateway.url, TOKEN, folder.path(), FAST);

    wait_for("connecting", || {
        connection(&harness.roster()) == ConnectionState::Connecting
    });
    let said = harness.roster().connection.expect("a connection");
    assert_eq!(said.retry, None);
}

#[test]
fn a_wake_over_a_kept_roster_that_is_offline_tries_as_a_return_does() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    a_run(&gateway, &folder, all_of_it);
    set(&gateway, |state| state.down = true);
    let gap = Duration::from_millis(500);
    let timing = GatewayTiming { gap, ..FAST };
    let harness = start_with(&gateway.url, TOKEN, folder.path(), timing);
    wait_for("offline", || {
        connection(&harness.roster()) == ConnectionState::Offline
    });

    harness.core.wake();

    wait_for("a new try", || {
        connection(&harness.roster()) == ConnectionState::Returning
    });
}

#[test]
fn a_picture_from_the_file_stays_until_the_gateway_gives_it_again() {
    let folder = Folder::new();
    let gateway = FakeGateway::start(full());
    a_run(&gateway, &folder, all_of_it);
    hold(&gateway, ASSET);
    let harness = start(&gateway, &folder);

    // The face names it from the first frame on, and the core holds what it shows.
    assert_eq!(harness.face_picture("alpha"), Some(png()));
    harness.core.wait_online(PATIENCE).expect("online");
    wait_for("the picture is asked for", || {
        !gateway.state.lock().unwrap().held.is_empty()
    });
    assert_eq!(harness.face_picture("alpha"), Some(png()));

    // He removed it: the face is the drawn one again.
    set(&gateway, |state| {
        state.profiles[0]["has_avatar"] = false.into();
        state.pictures.clear();
    });
    gateway.release();
    gateway.event(None, "sessions.changed", json!({}));
    wait_for("the picture goes", || {
        harness.bot("alpha").face.image.is_none()
    });
}
