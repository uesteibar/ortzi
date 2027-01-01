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
        if let Ok(v) = serde_json::from_str::<Value>(body) {
            state.lock().unwrap().presence.push(v);
        }
        ("200 OK", json!({"others_active": true}).to_string())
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
