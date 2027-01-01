//! The daemon whole, with a fake gateway, against the fake relay: hooks in, decrypted pushes out,
//! and the apps' calls.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use hyper::header::{HeaderMap, HeaderName, HeaderValue};
use hyper::{Method, StatusCode};
use ortzi_core::{Bot, ManualClock, ReadError};
use ortzi_daemon::daemon::{self, Daemon, Gateway, TOKEN_KEPT_MS};
use ortzi_daemon::fake_relay::{FakeRelay, Received, TEST_AUTH, TEST_PUBLIC};
use ortzi_daemon::home::Home;
use ortzi_daemon::http::{Request, Response};
use ortzi_daemon::sender::{Devices, Sender};
use ortzi_daemon::webpush::{self, Vapid};
use ring::hmac;
use serde_json::{Value, json};

const SECRET: &str = "a-made-up-hook-secret";
const TOKEN: &str = "made-up-app-token";
const DEVICE: &str = "4f1c2a8e-0000-4000-8000-000000000001";
const SESSION: &str = "local-session-1";
const CHAT: &str = "local-chat-alpha";

#[derive(Default)]
struct FakeGateway {
    token_checks: AtomicUsize,
    replies: Mutex<HashMap<String, String>>,
}

/// The test keeps one end, the daemon the other.
struct Shared(Arc<FakeGateway>);

impl Gateway for Shared {
    async fn bots(&self) -> Result<Vec<Bot>, ReadError> {
        let bot = |profile: &str, name: &str, chat: Option<&str>| Bot {
            profile: profile.to_string(),
            name: name.to_string(),
            chat: chat.map(str::to_string),
            chat_resolved: None,
        };
        Ok(vec![
            bot("alpha", "Alpha", Some(CHAT)),
            bot("beta", "Beta", Some("local-chat-beta")),
            bot("default", "Harbor", None),
        ])
    }

    async fn title(&self, _profile: &str, session_id: &str) -> Result<String, ReadError> {
        Ok(format!("Title of {session_id}"))
    }

    async fn last_reply(
        &self,
        _profile: &str,
        session_id: &str,
    ) -> Result<Option<String>, ReadError> {
        Ok(self.0.replies.lock().unwrap().get(session_id).cloned())
    }

    async fn token_works(&self, token: &str) -> Result<bool, ReadError> {
        self.0.token_checks.fetch_add(1, Ordering::SeqCst);
        Ok(token == TOKEN)
    }
}

struct Test {
    daemon: Arc<Daemon<Shared>>,
    gateway: Arc<FakeGateway>,
    clock: Arc<ManualClock>,
    relay: FakeRelay,
    home: Home,
    devices: Arc<Devices>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

async fn setup() -> Test {
    let relay = FakeRelay::start("127.0.0.1:0".parse().unwrap())
        .await
        .unwrap();
    let dir = std::env::temp_dir().join(format!("ortzi-daemon-test-{}", uuid::Uuid::new_v4()));
    let home = Home::new(dir);
    let clock = Arc::new(ManualClock::new(now_ms()));
    let devices = Arc::new(Devices::load(home.clone()).unwrap());
    let sender = Sender::new(
        Vapid::new(),
        None,
        relay.origin.clone(),
        Duration::ZERO,
        clock.clone(),
        devices.clone(),
    );
    let gateway = Arc::new(FakeGateway::default());
    let (daemon, queues) = Daemon::new(
        Shared(gateway.clone()),
        clock.clone(),
        home.clone(),
        devices.clone(),
        SECRET,
        relay.origin.clone(),
    )
    .unwrap();
    tokio::spawn(daemon::work(daemon.clone(), queues, Arc::new(sender)));
    Test {
        daemon,
        gateway,
        clock,
        relay,
        home,
        devices,
    }
}

fn request(method: Method, path: &str, headers: &[(&str, &str)], body: Vec<u8>) -> Request {
    let mut map = HeaderMap::new();
    for (name, value) in headers {
        map.insert(
            HeaderName::from_bytes(name.as_bytes()).unwrap(),
            HeaderValue::from_str(value).unwrap(),
        );
    }
    Request {
        method,
        path: path.to_string(),
        headers: map,
        body: Bytes::from(body),
    }
}

fn sign(body: &[u8]) -> String {
    let tag = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, SECRET.as_bytes()), body);
    let hex: String = tag.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256={hex}")
}

fn hook_body(event: &str, session: &str, extra: Value) -> Vec<u8> {
    let body = json!({"hook_event_name": event, "profile": "alpha", "session_id": session, "extra": extra});
    body.to_string().into_bytes()
}

fn approval(id: &str) -> Vec<u8> {
    let params = json!({"command": "rm -rf ./scratch", "description": "recursive delete"});
    hook_body(
        "on_session_prompt",
        SESSION,
        json!({"kind": "approval", "prompt_id": id, "params": params}),
    )
}

fn settled(id: &str) -> Vec<u8> {
    hook_body(
        "on_session_prompt_settled",
        SESSION,
        json!({"kind": "approval", "prompt_id": id}),
    )
}

fn turn_end(session: &str) -> Vec<u8> {
    let extra = json!({"completed": true, "failed": false, "interrupted": false});
    hook_body("on_session_end", session, extra)
}

impl Test {
    fn hook(&self, body: Vec<u8>) -> Response {
        let signature = sign(&body);
        let headers = [("x-hermes-signature-256", signature.as_str())];
        self.daemon
            .hook(&request(Method::POST, "/hook", &headers, body))
    }

    async fn app(&self, method: Method, path: &str, body: Value) -> Response {
        let bearer = format!("Bearer {TOKEN}");
        let headers = [("authorization", bearer.as_str())];
        let body = if body.is_null() {
            Vec::new()
        } else {
            body.to_string().into_bytes()
        };
        self.daemon.app(request(method, path, &headers, body)).await
    }

    async fn register(&self, id: &str) -> Response {
        let body = json!({
            "endpoint": self.relay.endpoint(&format!("fcm-{id}")), "p256dh": TEST_PUBLIC,
            "auth": TEST_AUTH, "name": "Pixel 9",
        });
        self.app(Method::PUT, &format!("/v1/devices/{id}"), body)
            .await
    }

    async fn presence(&self, active: bool, open: Option<&str>) -> Value {
        let body = json!({"app": "phone", "active": active, "open": open});
        let answer = self
            .app(Method::PUT, &format!("/v1/presence/{DEVICE}"), body)
            .await;
        assert_eq!(answer.status, StatusCode::OK);
        answer.body.unwrap()
    }

    /// Waits for the relay to have `count` pushes, and gives them.
    async fn pushes(&self, count: usize) -> Vec<Received> {
        let start = Instant::now();
        loop {
            let pushes = self.relay.pushes();
            if pushes.len() >= count || start.elapsed() > Duration::from_secs(5) {
                assert_eq!(pushes.len(), count, "{pushes:#?}");
                return pushes;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

fn payload(received: &Received) -> Value {
    let mut payload = received.payload.clone().expect("a decrypted payload");
    payload.as_object_mut().unwrap().remove("at");
    payload
}

#[tokio::test]
async fn an_approval_reaches_the_relay_encrypted_with_its_headers_and_its_clear_follows() {
    let t = setup().await;
    assert_eq!(t.register(DEVICE).await.status, StatusCode::OK);
    assert_eq!(t.hook(approval("p1")).status, StatusCode::NO_CONTENT);
    let pushes = t.pushes(1).await;
    let push = &pushes[0];
    assert_eq!(push.status, 201);
    assert!(push.vapid_ok);
    assert_eq!(push.token, format!("fcm-{DEVICE}"));
    assert_eq!(push.ttl.as_deref(), Some("86400"));
    let agent = format!("ortzi-daemon/{}", env!("CARGO_PKG_VERSION"));
    assert_eq!(push.user_agent.as_deref(), Some(agent.as_str()));
    assert_eq!(push.urgency.as_deref(), Some("high"));
    assert_eq!(
        push.topic.as_deref(),
        Some(webpush::topic(SESSION).as_str())
    );
    assert_eq!(
        payload(push),
        json!({
            "v": 1, "type": "show", "conversation": SESSION, "profile": "alpha", "bot": "Alpha",
            "title": "Title of local-session-1", "bot_chat": false, "kind": "approval",
            "text": "recursive delete: rm -rf ./scratch", "count": 1, "alert": true,
        })
    );
    t.hook(settled("p1"));
    let pushes = t.pushes(2).await;
    assert_eq!(pushes[1].urgency.as_deref(), Some("normal"));
    assert_eq!(
        payload(&pushes[1]),
        json!({"v": 1, "type": "clear", "conversation": SESSION})
    );
}

#[tokio::test]
async fn a_hook_with_a_bad_signature_is_refused_and_does_nothing() {
    let t = setup().await;
    t.register(DEVICE).await;
    let body = approval("p1");
    for signature in [None, Some("sha256=00"), Some(sign(b"other").leak() as &str)] {
        let headers: Vec<(&str, &str)> = signature
            .map(|s| ("x-hermes-signature-256", s))
            .into_iter()
            .collect();
        let refused = t
            .daemon
            .hook(&request(Method::POST, "/hook", &headers, body.clone()));
        assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
    }
    // The next good hook is the first push.
    t.hook(approval("p2"));
    let pushes = t.pushes(1).await;
    assert_eq!(payload(&pushes[0])["count"], 1);
}

#[tokio::test]
async fn a_bot_chat_reply_rings_and_a_session_reply_does_not() {
    let t = setup().await;
    t.register(DEVICE).await;
    let replies = [
        (SESSION, "Session answer."),
        (CHAT, "Hello from the bot chat.\nMore."),
    ];
    for (session, text) in replies {
        t.gateway
            .replies
            .lock()
            .unwrap()
            .insert(session.to_string(), text.to_string());
    }
    t.hook(turn_end(SESSION));
    t.hook(turn_end(CHAT));
    let pushes = t.pushes(1).await;
    assert_eq!(
        payload(&pushes[0]),
        json!({
            "v": 1, "type": "show", "conversation": CHAT, "profile": "alpha", "bot": "Alpha",
            "title": "Bot chat", "bot_chat": true, "kind": "reply",
            "text": "Hello from the bot chat.", "count": 1, "alert": true,
        })
    );
    let open = t.presence(false, Some(CHAT)).await;
    assert_eq!(open, json!({"others_active": false}));
    let pushes = t.pushes(2).await;
    assert_eq!(payload(&pushes[1])["type"], "clear");
}

#[tokio::test]
async fn an_approval_answered_while_active_sends_nothing_and_one_left_open_rings_on_leaving() {
    let t = setup().await;
    t.register(DEVICE).await;
    t.presence(true, None).await;
    t.hook(approval("p1"));
    t.hook(settled("p1"));
    t.hook(approval("p2"));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(t.relay.pushes().is_empty());
    t.presence(false, None).await;
    let pushes = t.pushes(1).await;
    assert_eq!(payload(&pushes[0])["alert"], true);
    assert_eq!(payload(&pushes[0])["count"], 1);
}

#[tokio::test]
async fn a_gone_endpoint_loses_its_device_and_a_busy_one_is_tried_3_times() {
    let t = setup().await;
    t.register(DEVICE).await;
    t.relay.fail(429, 2);
    t.hook(approval("p1"));
    let pushes = t.pushes(3).await;
    let statuses: Vec<u16> = pushes.iter().map(|p| p.status).collect();
    assert_eq!(statuses, [429, 429, 201]);

    t.relay.fail(503, 3);
    t.hook(approval("p2"));
    t.pushes(6).await;
    assert_eq!(t.devices.all().len(), 1);

    t.relay.fail(410, 1);
    t.hook(approval("p3"));
    t.pushes(7).await;
    let start = Instant::now();
    while !t.devices.all().is_empty() && start.elapsed() < Duration::from_secs(5) {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(t.devices.all().is_empty());
    assert!(
        !std::fs::read_to_string(t.home.dir().join("devices.json"))
            .unwrap()
            .contains(DEVICE)
    );
}

#[tokio::test]
async fn a_device_is_taken_only_with_a_relay_endpoint_a_uuid_and_sound_keys() {
    let t = setup().await;
    let t = &t;
    let put = |id: &str, endpoint: String, p256dh: &str| {
        let body =
            json!({"endpoint": endpoint, "p256dh": p256dh, "auth": TEST_AUTH, "name": "Pixel"});
        let path = format!("/v1/devices/{id}");
        async move { t.app(Method::PUT, &path, body).await }
    };
    let good = t.relay.endpoint("fcm");
    let other = put(
        DEVICE,
        "https://elsewhere.example/p/x".to_string(),
        TEST_PUBLIC,
    )
    .await;
    assert_eq!(other.status, StatusCode::BAD_REQUEST);
    assert_eq!(other.body.unwrap()["error"]["code"], "endpoint_refused");
    assert_eq!(
        put("phone-1", good.clone(), TEST_PUBLIC).await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        put(DEVICE, good.clone(), "AAAA").await.status,
        StatusCode::BAD_REQUEST
    );

    let first = put(DEVICE, good.clone(), TEST_PUBLIC).await;
    assert_eq!(first.status, StatusCode::OK);
    let created = first.body.unwrap()["device"]["created_at"].clone();
    t.clock.advance(1000);
    let again = put(DEVICE, good, TEST_PUBLIC).await.body.unwrap();
    assert_eq!(
        again["device"],
        json!({"id": DEVICE, "created_at": created})
    );
    let status = t
        .app(Method::GET, "/v1/status", Value::Null)
        .await
        .body
        .unwrap();
    assert_eq!(
        status,
        json!({"ok": true, "version": env!("CARGO_PKG_VERSION"), "devices": 1})
    );
    let gone = t
        .app(
            Method::DELETE,
            &format!("/v1/devices/{DEVICE}"),
            Value::Null,
        )
        .await;
    assert_eq!(gone, Response::empty(StatusCode::NO_CONTENT));
    assert!(t.devices.all().is_empty());
}

#[tokio::test]
async fn a_token_is_checked_with_the_gateway_and_a_good_one_kept_for_5_minutes() {
    let t = setup().await;
    let status = |header: Option<&str>| {
        let headers: Vec<(&str, &str)> = header.map(|h| ("authorization", h)).into_iter().collect();
        t.daemon
            .app(request(Method::GET, "/v1/status", &headers, Vec::new()))
    };
    assert_eq!(status(None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        status(Some("Bearer wrong")).await.status,
        StatusCode::UNAUTHORIZED
    );
    let good = format!("Bearer {TOKEN}");
    assert_eq!(status(Some(&good)).await.status, StatusCode::OK);
    assert_eq!(status(Some(&good)).await.status, StatusCode::OK);
    assert_eq!(t.gateway.token_checks.load(Ordering::SeqCst), 2);
    t.clock.advance(TOKEN_KEPT_MS);
    assert_eq!(status(Some(&good)).await.status, StatusCode::OK);
    assert_eq!(t.gateway.token_checks.load(Ordering::SeqCst), 3);
    // A bad answer is not kept.
    assert_eq!(
        status(Some("Bearer wrong")).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(t.gateway.token_checks.load(Ordering::SeqCst), 4);
}

#[tokio::test]
async fn presence_says_whether_another_device_is_active() {
    let t = setup().await;
    let mac = json!({"app": "mac", "active": true, "open": null});
    t.app(Method::PUT, "/v1/presence/mac-1", mac).await;
    assert_eq!(t.presence(true, None).await, json!({"others_active": true}));
    let wrong = json!({"app": "watch", "active": true, "open": null});
    let refused = t.app(Method::PUT, "/v1/presence/mac-1", wrong).await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn settings_list_every_bot_and_a_switch_acts_from_then_on() {
    let t = setup().await;
    t.register(DEVICE).await;
    let listed = t
        .app(Method::GET, "/v1/settings", Value::Null)
        .await
        .body
        .unwrap();
    let on = json!({"bot_chat": true, "sessions": true});
    assert_eq!(
        listed,
        json!({"bots": {"alpha": on, "beta": on, "default": on}})
    );

    let path = "/v1/settings/bots/alpha";
    let off = t.app(Method::PATCH, path, json!({"sessions": false})).await;
    assert_eq!(
        off,
        Response::json(StatusCode::OK, json!({"bot_chat": true, "sessions": false}))
    );
    let unknown = t
        .app(
            Method::PATCH,
            "/v1/settings/bots/zeta",
            json!({"sessions": false}),
        )
        .await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    for wrong in [json!({}), json!({"sessions": "no"}), json!({"other": true})] {
        assert_eq!(
            t.app(Method::PATCH, path, wrong).await.status,
            StatusCode::BAD_REQUEST
        );
    }
    let kept = std::fs::read_to_string(t.home.dir().join("settings.json")).unwrap();
    let kept: Value = serde_json::from_str(&kept).unwrap();
    assert_eq!(
        kept,
        json!({"bots": {"alpha": {"bot_chat": true, "sessions": false}}})
    );

    t.hook(approval("p1"));
    t.gateway
        .replies
        .lock()
        .unwrap()
        .insert(CHAT.to_string(), "Done.".to_string());
    t.hook(turn_end(CHAT));
    let pushes = t.pushes(1).await;
    assert_eq!(payload(&pushes[0])["kind"], "reply");
}
