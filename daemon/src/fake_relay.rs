//! A relay for tests, which answers as the real one does (`docs/push.md`, section 3) and keeps
//! what it gets, decrypted. Its subscription keys are the test key pair of RFC 8291, Appendix A:
//! public, and never a phone's.
//!
//! - `POST /register` `{"token"}` → `{"endpoint": "<origin>/p/<token in base64url>"}`.
//! - `POST /p/<sealed>`: a Web Push request. 400 bad VAPID, 404 unknown endpoint, 413 too big,
//!   else 201, or the status that `/fail` set.
//! - `GET /keys` → `{"p256dh","auth"}` to register a device with.
//! - `GET /pushes` → every request to `/p/…`, with its headers and its decrypted payload.
//! - `POST /fail` `{"status": 410, "times": 1}`: the next pushes get that status.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use hyper::{Method, StatusCode};
use p256::SecretKey;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use crate::http::{self, Request, Response};
use crate::webpush;

pub const TEST_PUBLIC: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const TEST_PRIVATE: &str = "q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94";
pub const TEST_AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";
const PUSH_PATH: &str = "/p/";
const MOST_BYTES: usize = 3000;

/// One request to an endpoint.
#[derive(Debug, Clone, Serialize)]
pub struct Received {
    /// The FCM token that the endpoint was made for.
    pub token: String,
    pub status: u16,
    pub ttl: Option<String>,
    pub urgency: Option<String>,
    pub topic: Option<String>,
    pub user_agent: Option<String>,
    pub vapid_ok: bool,
    /// The plaintext, when it decrypted and is JSON.
    pub payload: Option<Value>,
}

#[derive(Default)]
struct State {
    pushes: Vec<Received>,
    fail: VecDeque<u16>,
}

pub struct FakeRelay {
    pub origin: String,
    state: Arc<Mutex<State>>,
    task: JoinHandle<()>,
}

impl Drop for FakeRelay {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl FakeRelay {
    /// Listens at `listen`, such as 127.0.0.1:0.
    pub async fn start(listen: SocketAddr) -> std::io::Result<Self> {
        let listener = TcpListener::bind(listen).await?;
        let origin = format!("http://{}", listener.local_addr()?);
        let state = Arc::new(Mutex::new(State::default()));
        let (shared, at) = (state.clone(), origin.clone());
        let task = tokio::spawn(http::serve(listener, move |request| {
            let (state, origin) = (shared.clone(), at.clone());
            async move { handle(&state, &origin, request) }
        }));
        Ok(Self {
            origin,
            state,
            task,
        })
    }

    /// The endpoint of a token, as `/register` gives it.
    pub fn endpoint(&self, token: &str) -> String {
        format!(
            "{}{PUSH_PATH}{}",
            self.origin,
            webpush::b64(token.as_bytes())
        )
    }

    pub fn pushes(&self) -> Vec<Received> {
        self.state.lock().expect("relay").pushes.clone()
    }

    pub fn fail(&self, status: u16, times: usize) {
        let mut state = self.state.lock().expect("relay");
        state.fail.extend(std::iter::repeat_n(status, times));
    }
}

fn handle(state: &Mutex<State>, origin: &str, request: Request) -> Response {
    let body: Value = serde_json::from_slice(&request.body).unwrap_or_default();
    match (request.method.clone(), request.path.as_str()) {
        (Method::POST, "/register") => match body["token"].as_str() {
            Some(token) if !token.is_empty() => {
                let endpoint = format!("{origin}{PUSH_PATH}{}", webpush::b64(token.as_bytes()));
                Response::json(StatusCode::OK, json!({"endpoint": endpoint}))
            }
            _ => Response::error(StatusCode::BAD_REQUEST, "bad_request", "Send {\"token\"}"),
        },
        (Method::GET, "/keys") => Response::json(
            StatusCode::OK,
            json!({"p256dh": TEST_PUBLIC, "auth": TEST_AUTH}),
        ),
        (Method::GET, "/pushes") => {
            let pushes = state.lock().expect("relay").pushes.clone();
            Response::json(StatusCode::OK, json!(pushes))
        }
        (Method::POST, "/fail") => {
            let status = body["status"].as_u64().unwrap_or(500) as u16;
            let times = body["times"].as_u64().unwrap_or(1) as usize;
            let mut state = state.lock().expect("relay");
            state.fail.extend(std::iter::repeat_n(status, times));
            Response::empty(StatusCode::NO_CONTENT)
        }
        (Method::POST, path) if path.starts_with(PUSH_PATH) => push(state, origin, &request),
        _ => Response::error(StatusCode::NOT_FOUND, "not_found", "No such path"),
    }
}

fn push(state: &Mutex<State>, origin: &str, request: &Request) -> Response {
    let sealed = &request.path[PUSH_PATH.len()..];
    let token = webpush::unb64(sealed).and_then(|t| String::from_utf8(t).ok());
    let now_s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let vapid = request.header("authorization").unwrap_or_default();
    let vapid_ok = webpush::check_vapid(vapid, origin, now_s);
    let secret = SecretKey::from_slice(&webpush::unb64(TEST_PRIVATE).expect("the test key"))
        .expect("the test key");
    let auth = webpush::unb64(TEST_AUTH).expect("the test auth");
    let plaintext = webpush::decrypt(&request.body, &secret, &auth).ok();
    let mut state = state.lock().expect("relay");
    let status = match &token {
        None => StatusCode::NOT_FOUND,
        Some(_) if !vapid_ok => StatusCode::BAD_REQUEST,
        Some(_) if request.body.len() > MOST_BYTES => StatusCode::PAYLOAD_TOO_LARGE,
        Some(_) => state
            .fail
            .pop_front()
            .and_then(|s| StatusCode::from_u16(s).ok())
            .unwrap_or(StatusCode::CREATED),
    };
    let header = |name: &str| request.header(name).map(str::to_string);
    state.pushes.push(Received {
        token: token.unwrap_or_default(),
        status: status.as_u16(),
        ttl: header("ttl"),
        urgency: header("urgency"),
        topic: header("topic"),
        user_agent: header("user-agent"),
        vapid_ok,
        payload: plaintext.and_then(|p| serde_json::from_slice(&p).ok()),
    });
    Response::empty(status)
}
