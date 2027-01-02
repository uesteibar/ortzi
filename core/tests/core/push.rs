use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ortzi_core::*;
use serde_json::{Value, json};

use crate::support::fake_gateway::{FakeGateway, State, TOKEN};
use crate::support::scene::wait_for;
use crate::support::{Recorder, harness};

#[test]
fn fixture_core_serves_made_up_push_settings_and_updates_switches() {
    let h = harness();
    let initial = h.core.push_settings();
    assert_eq!(initial.error, None);
    assert!(!initial.bots.is_empty());

    let sentinel = initial
        .bots
        .iter()
        .find(|b| b.bot_id == "sentinel")
        .expect("sentinel in fixture");
    assert!(!sentinel.bot_chat);
    assert!(sentinel.sessions);

    let ledger = initial
        .bots
        .iter()
        .find(|b| b.bot_id == "ledger")
        .expect("ledger in fixture");
    assert!(!ledger.bot_chat);
    assert!(!ledger.sessions);

    let updated = h
        .core
        .set_bot_push_setting("sentinel".into(), PushSwitch::BotChat, true);
    let sentinel_after = updated
        .bots
        .iter()
        .find(|b| b.bot_id == "sentinel")
        .unwrap();
    assert!(sentinel_after.bot_chat);
    assert_eq!(sentinel_after.error, None);
}

#[derive(Default)]
struct StandInDaemonState {
    settings: BTreeMap<String, (bool, bool)>,
    fail_patch: bool,
    others_active: Option<bool>,
    presence: Vec<Value>,
    devices: Vec<(String, String)>,
}

struct StandInDaemon {
    url: String,
    state: Arc<Mutex<StandInDaemonState>>,
}

impl StandInDaemon {
    fn start(expected_bearer: &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new(Mutex::new(StandInDaemonState::default()));
        let shared = state.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let shared = shared.clone();
                thread::spawn(move || handle_conn(stream, expected_bearer, shared));
            }
        });
        Self { url, state }
    }
}

fn handle_conn(
    mut stream: std::net::TcpStream,
    expected_bearer: &str,
    state: Arc<Mutex<StandInDaemonState>>,
) {
    let mut buf = [0u8; 8192];
    let Ok(n) = stream.read(&mut buf) else {
        return;
    };
    if n == 0 {
        return;
    }
    let raw = String::from_utf8_lossy(&buf[..n]);
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
    let mut lines = head.lines();
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");
    let mut auth = None;
    for line in lines {
        if let Some((k, v)) = line.split_once(':')
            && k.eq_ignore_ascii_case("authorization")
        {
            auth = Some(v.trim().to_string());
        }
    }

    let (status, resp) = if auth.as_deref() != Some(&format!("Bearer {expected_bearer}")) {
        (
            "401 Unauthorized",
            json!({"error": {"code": "unauthorized", "message": "Bad bearer"}}).to_string(),
        )
    } else if method == "GET" && path == "/v1/status" {
        (
            "200 OK",
            json!({"ok": true, "version": "0.1.0", "devices": 1}).to_string(),
        )
    } else if method == "PUT" && path.starts_with("/v1/devices/") {
        let id = path.trim_start_matches("/v1/devices/").to_string();
        state
            .lock()
            .unwrap()
            .devices
            .push(("PUT".into(), id.clone()));
        (
            "200 OK",
            json!({"device": {"id": id, "created_at": 100}}).to_string(),
        )
    } else if method == "DELETE" && path.starts_with("/v1/devices/") {
        let id = path.trim_start_matches("/v1/devices/").to_string();
        state.lock().unwrap().devices.push(("DELETE".into(), id));
        ("204 No Content", String::new())
    } else if method == "PUT" && path.starts_with("/v1/presence/") {
        let mut guard = state.lock().unwrap();
        if let Ok(v) = serde_json::from_str::<Value>(body) {
            guard.presence.push(v);
        }
        let others = guard.others_active.unwrap_or(true);
        ("200 OK", json!({"others_active": others}).to_string())
    } else if method == "GET" && path == "/v1/settings" {
        let guard = state.lock().unwrap();
        let mut map = serde_json::Map::new();
        for (k, (bc, s)) in &guard.settings {
            map.insert(k.clone(), json!({"bot_chat": bc, "sessions": s}));
        }
        ("200 OK", json!({"bots": map}).to_string())
    } else if method == "PATCH" && path.starts_with("/v1/settings/bots/") {
        let bot = path.trim_start_matches("/v1/settings/bots/").to_string();
        let mut guard = state.lock().unwrap();
        if guard.fail_patch {
            (
                "503 Service Unavailable",
                json!({"error": {"code": "unavailable", "message": "Daemon busy"}}).to_string(),
            )
        } else {
            let entry = guard.settings.entry(bot).or_insert((true, true));
            if let Ok(v) = serde_json::from_str::<Value>(body) {
                if let Some(bc) = v.get("bot_chat").and_then(Value::as_bool) {
                    entry.0 = bc;
                }
                if let Some(s) = v.get("sessions").and_then(Value::as_bool) {
                    entry.1 = s;
                }
            }
            (
                "200 OK",
                json!({"bot_chat": entry.0, "sessions": entry.1}).to_string(),
            )
        }
    } else {
        (
            "404 Not Found",
            json!({"error": {"code": "not_found", "message": "Not found"}}).to_string(),
        )
    };

    let wire = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp}",
        resp.len()
    );
    let _ = stream.write_all(wire.as_bytes());
}

#[test]
fn gateway_core_talks_to_stand_in_daemon_and_handles_failed_patch() {
    let gw = FakeGateway::start(State {
        profiles: vec![json!({
            "name": "alpha",
            "display_name": "Alpha",
            "canonical_session": {"id": "chat-alpha", "preview": "Hi.", "last_active": 1_798_490_000.0},
        })],
        ..State::default()
    });
    let daemon = StandInDaemon::start(TOKEN);

    let recorder = Arc::new(Recorder::default());
    let core =
        OrtziCore::gateway(recorder.clone(), gw.url.clone(), TOKEN.into(), None).expect("core");

    wait_for("roster loads bots from fake gateway", || {
        !core.roster().bots.is_empty()
    });
    let first_bot_id = core.roster().bots[0].id.clone();
    daemon
        .state
        .lock()
        .unwrap()
        .settings
        .insert(first_bot_id.clone(), (true, false));

    // Configure push + status + register + unregister
    core.configure_push(
        Some(daemon.url.clone()),
        "11111111-1111-4111-8111-111111111111".into(),
        PushApp::Phone,
    );
    let status = core.push_status(daemon.url.clone()).expect("status");
    assert!(status.ok);
    assert_eq!(status.devices, 1);

    core.register_push_device(
        daemon.url.clone(),
        "11111111-1111-4111-8111-111111111111".into(),
        "https://relay.example/p/abc".into(),
        "p256dh".into(),
        "auth".into(),
        "Pixel 9".into(),
    )
    .expect("register");

    // Refresh settings joins roster with daemon settings.
    let view = core.refresh_push_settings();
    assert_eq!(view.error, None);
    let row = view
        .bots
        .iter()
        .find(|b| b.bot_id == first_bot_id)
        .expect("bot row");
    assert!(row.bot_chat);
    assert!(!row.sessions);

    // Patch succeeds and updates row.
    let view = core.set_bot_push_setting(first_bot_id.clone(), PushSwitch::BotChat, false);
    let row = view.bots.iter().find(|b| b.bot_id == first_bot_id).unwrap();
    assert!(!row.bot_chat);
    assert_eq!(row.error, None);

    // Failed patch keeps the old value (false) and surfaces the daemon's error line.
    daemon.state.lock().unwrap().fail_patch = true;
    let view = core.set_bot_push_setting(first_bot_id.clone(), PushSwitch::BotChat, true);
    let row = view.bots.iter().find(|b| b.bot_id == first_bot_id).unwrap();
    assert!(!row.bot_chat, "failed patch must keep old value");
    assert_eq!(row.error.as_deref(), Some("Daemon busy"));

    // Presence facts reach the daemon and update `others_active`.
    core.report_front(true);
    core.report_input();
    core.report_open(Some("conv-1".into()));

    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        let seen = daemon.state.lock().unwrap().presence.clone();
        if seen
            .iter()
            .any(|p| p["open"] == "conv-1" && p["active"] == true)
            && core.others_active()
        {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let seen = daemon.state.lock().unwrap().presence.clone();
    assert!(
        seen.iter()
            .any(|p| p["open"] == "conv-1" && p["active"] == true && p["app"] == "phone"),
        "expected active presence with open=conv-1, got: {seen:?}"
    );
    assert!(core.others_active());

    // Leaving front sends active:false immediately.
    core.report_front(false);
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        let seen = daemon.state.lock().unwrap().presence.clone();
        if seen.last().is_some_and(|p| p["active"] == false) {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let last = daemon.state.lock().unwrap().presence.last().cloned();
    assert_eq!(
        last,
        Some(json!({"app": "phone", "active": false, "open": null}))
    );

    // Unregister deletes device.
    core.unregister_push_device(
        daemon.url.clone(),
        "11111111-1111-4111-8111-111111111111".into(),
    )
    .expect("unregister");
    assert_eq!(
        daemon.state.lock().unwrap().devices.last().cloned(),
        Some((
            "DELETE".into(),
            "11111111-1111-4111-8111-111111111111".into()
        ))
    );
}

#[test]
fn mac_notices_cover_requests_bot_chat_replies_idle_hold_switches_and_rate_limit_on_clock() {
    let h = harness();
    h.core.configure_push(
        None,
        "22222222-2222-4222-8222-222222222222".into(),
        PushApp::Mac,
    );
    // Initial fixture requests do not fire at startup.
    assert!(h.notices().is_empty());

    // Create a session of juno, finish its first turn, then trigger an approval while Mac is active -> held.
    let session_id = h
        .core
        .create_session(
            PlaceRef {
                bot_id: "juno".into(),
                project_id: None,
            },
            "hello".into(),
            None,
            None,
            None,
        )
        .unwrap();
    h.settle();
    h.core.report_front(true);
    h.core.report_input();
    h.core.report_open(Some("c_orbit".into()));

    h.core
        .send(session_id.clone(), "ask edit".into(), None)
        .unwrap();
    assert!(
        h.notices().is_empty(),
        "must hold notices while Mac is active: {:?}",
        h.notices()
    );

    // 1 ms before 3-minute idle: still held.
    h.advance(IDLE_MS - 1);
    assert!(h.notices().is_empty());

    // At 3-minute idle mark: held notice appears with alert=true.
    h.advance(1);
    let emitted = h.notices();
    assert_eq!(emitted.len(), 1);
    assert!(matches!(
        &emitted[0],
        Notice::Show {
            conversation_id,
            kind: PushKind::Approval,
            title,
            alert: true,
            replace: false,
            ..
        } if conversation_id == &session_id && title == "Juno wants approval"
    ));

    // Answering the approval removes the notice.
    let req_id = h
        .conversation(&session_id)
        .request
        .unwrap()
        .id()
        .to_string();
    h.core
        .answer_approval(session_id.clone(), req_id, ApprovalDecision::AllowOnce)
        .unwrap();
    assert_eq!(
        h.notices().last(),
        Some(&Notice::Remove {
            conversation_id: session_id.clone()
        })
    );

    // Unfocused: a reply in a session opens nothing.
    h.core.report_front(false);
    let before = h.notices().len();
    h.core
        .send(session_id.clone(), "hello session".into(), None)
        .unwrap();
    h.settle();
    assert_eq!(h.notices().len(), before);

    // Unfocused: a finished reply in a bot chat opens an alerting notice.
    h.core
        .send("c_juno".into(), "hello bot chat".into(), None)
        .unwrap();
    h.settle();
    let after_first = h.notices();
    assert_eq!(after_first.len(), before + 1);
    assert!(matches!(
        after_first.last().unwrap(),
        Notice::Show {
            conversation_id,
            kind: PushKind::Reply,
            title,
            alert: true,
            replace: false,
            ..
        } if conversation_id == "c_juno" && title == "Juno"
    ));

    // Second bot chat reply within 2 minutes replaces silently.
    h.core
        .send("c_juno".into(), "second message".into(), None)
        .unwrap();
    h.settle();
    let after_second = h.notices();
    assert_eq!(after_second.len(), before + 2);
    assert!(matches!(
        after_second.last().unwrap(),
        Notice::Show {
            conversation_id,
            kind: PushKind::Reply,
            alert: false,
            replace: true,
            ..
        } if conversation_id == "c_juno"
    ));

    // Opening that bot chat on the Mac removes the notice.
    h.core.report_front(true);
    h.core.report_open(Some("c_juno".into()));
    assert_eq!(
        h.notices().last(),
        Some(&Notice::Remove {
            conversation_id: "c_juno".into()
        })
    );

    // Turning off juno's bot_chat switch suppresses subsequent bot chat replies.
    h.core.report_front(false);
    h.core
        .set_bot_push_setting("juno".into(), PushSwitch::BotChat, false);
    let before_muted = h.notices().len();
    h.core
        .send("c_juno".into(), "muted reply".into(), None)
        .unwrap();
    h.settle();
    assert_eq!(h.notices().len(), before_muted);

    // Re-enable bot_chat, send a message, and stop it mid-turn -> stopped turn opens nothing.
    h.core
        .set_bot_push_setting("juno".into(), PushSwitch::BotChat, true);
    h.core
        .send("c_juno".into(), "will stop".into(), None)
        .unwrap();
    h.advance(500);
    h.core.stop("c_juno".into()).unwrap();
    h.settle();
    assert_eq!(h.notices().len(), before_muted);
}

#[test]
fn mac_notices_hold_while_others_active_and_release_when_other_device_leaves() {
    let gw = FakeGateway::start(State {
        profiles: vec![json!({
            "name": "alpha",
            "display_name": "Alpha",
            "canonical_session": {"id": "chat-alpha", "preview": "Hi.", "last_active": 1_798_490_000.0},
        })],
        ..State::default()
    });
    let daemon = StandInDaemon::start(TOKEN);
    daemon.state.lock().unwrap().others_active = Some(true);

    let recorder = Arc::new(Recorder::default());
    let core =
        OrtziCore::gateway(recorder.clone(), gw.url.clone(), TOKEN.into(), None).expect("core");
    wait_for("roster online", || {
        core.roster()
            .connection
            .is_some_and(|c| c.state == ConnectionState::Online)
            && !core.roster().bots.is_empty()
    });

    core.configure_push(
        Some(daemon.url.clone()),
        "33333333-3333-4333-8333-333333333333".into(),
        PushApp::Mac,
    );
    // Report unfocused -> Mac sends presence and learns others_active=true.
    core.report_front(true);
    core.report_input();
    core.report_front(false);
    wait_for("others_active becomes true", || core.others_active());

    // Push a prompt on the fake gateway while others_active=true -> held on Mac.
    {
        let mut s = gw.state.lock().unwrap();
        s.prompts.push(json!({
            "kind": "approval",
            "prompt_id": "p-mac-hold",
            "command": "rm -rf ./tmp",
            "description": "delete temp",
            "choices": ["once", "deny"],
        }));
        s.wait("chat-alpha");
    }
    core.wake();
    wait_for("request arrives in roster", || {
        !core.roster().needs_you.is_empty()
    });
    let notices_while_held: Vec<_> = recorder
        .pushes_snapshot()
        .into_iter()
        .filter(|p| matches!(p, Push::Notice(_)))
        .collect();
    assert!(
        notices_while_held.is_empty(),
        "must hold notice while others_active is true: {notices_while_held:?}"
    );

    // Other device goes inactive; Mac reports presence -> learns others_active=false -> held notice appears.
    daemon.state.lock().unwrap().others_active = Some(false);
    // Trigger an immediate presence update while unfocused (Mac stays inactive).
    core.report_open(Some("other-conv".into()));
    core.report_front(true);
    core.report_front(false);
    wait_for(
        "held notice released when others_active becomes false",
        || {
            recorder.pushes_snapshot().iter().any(|p| {
                matches!(
                    p,
                    Push::Notice(Notice::Show {
                        conversation_id,
                        kind: PushKind::Approval,
                        alert: true,
                        ..
                    }) if conversation_id == "chat-alpha"
                )
            })
        },
    );
}
