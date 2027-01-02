//! Push daemon HTTP client (`docs/push.md`, section 2), presence state machine (3-minute active
//! window, 30-second heartbeat, immediate send on `active` or `open` changes), and the
//! Notifications settings view model joined with the roster.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode, Url};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::Clock;
use crate::OrtziError;
use crate::gateway::auth::{self, SignIn};
use crate::handle::refused;
use crate::view::{BotPushSetting, BotRow, PushApp, PushSettingsView, PushStatus, PushSwitch};

/// Input within the last 3 minutes keeps the app active while in front (`docs/push.md`, section 2).
pub const IDLE_MS: i64 = 3 * 60 * 1000;
/// Heartbeat interval while active (`docs/push.md`, section 2).
pub const BEAT_MS: i64 = 30 * 1000;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const USER_AGENT: &str = concat!("ortzi/", env!("CARGO_PKG_VERSION"));

const BAD_PUSH_ADDRESS: &str = "Enter a valid http or https push address";
const BAD_RELAY_ADDRESS: &str = "Enter a valid http or https relay address";
const NO_PUSH_ADDRESS: &str = "Set a push address first";
const DAEMON_UNREACHABLE: &str = "Could not reach the push daemon";
const DAEMON_TIMEOUT: &str = "The push daemon did not answer in time";
const RELAY_UNREACHABLE: &str = "Could not reach the push relay";
const RELAY_TIMEOUT: &str = "The push relay did not answer in time";
const BAD_RESPONSE: &str = "The push daemon gave an unreadable answer";
const UNAUTHORIZED: &str = "The push daemon refused the gateway token";

/// How the daemon client obtains the app's gateway bearer token.
#[derive(Clone)]
pub(crate) enum PushAuth {
    Token(String),
    Password { base: Url, sign_in: Arc<SignIn> },
}

impl PushAuth {
    async fn bearer(&self) -> Result<String, String> {
        match self {
            PushAuth::Token(token) => Ok(token.clone()),
            PushAuth::Password { base, sign_in } => sign_in
                .bearer(base)
                .await
                .map_err(|_| UNAUTHORIZED.to_string()),
        }
    }

    async fn retry_after_401(&self, old: &str) -> Result<String, String> {
        match self {
            PushAuth::Token(_) => Err(UNAUTHORIZED.to_string()),
            PushAuth::Password { base, sign_in } => {
                sign_in.forget(old).await;
                sign_in
                    .bearer(base)
                    .await
                    .map_err(|_| UNAUTHORIZED.to_string())
            }
        }
    }
}

/// Per-bot notification switches from the daemon (`GET /v1/settings` and `PATCH`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotSwitches {
    pub bot_chat: bool,
    pub sessions: bool,
}

impl Default for BotSwitches {
    fn default() -> Self {
        Self {
            bot_chat: true,
            sessions: true,
        }
    }
}

/// One presence report sent to `PUT /v1/presence/<device_id>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresenceReport {
    pub active: bool,
    pub open: Option<String>,
}

/// Pure presence state machine on epoch milliseconds (`docs/push.md`, section 2).
///
/// The shells only report facts (`set_front`, `record_input`, `set_open`). This machine decides
/// whether the app is `active` (in front and input in the last 3 minutes) and when to beat
/// (immediately on any change of `active` or `open`, every 30 s while active, and `active:false`
/// when leaving the front).
#[derive(Debug, Default)]
pub struct Presence {
    in_front: bool,
    last_input_ms: Option<i64>,
    open: Option<String>,
    last_sent: Option<PresenceReport>,
    last_sent_ms: Option<i64>,
    others_active: bool,
}

impl Presence {
    pub fn is_active(&self, now_ms: i64) -> bool {
        self.in_front
            && self
                .last_input_ms
                .is_some_and(|at| now_ms >= at && now_ms.saturating_sub(at) < IDLE_MS)
    }

    pub fn current(&self, now_ms: i64) -> PresenceReport {
        let active = self.is_active(now_ms);
        let open = if self.in_front {
            self.open.clone()
        } else {
            None
        };
        PresenceReport { active, open }
    }

    pub fn set_front(&mut self, in_front: bool, now_ms: i64) -> Option<PresenceReport> {
        self.in_front = in_front;
        self.evaluate(now_ms)
    }

    pub fn record_input(&mut self, now_ms: i64) -> Option<PresenceReport> {
        self.last_input_ms = Some(now_ms);
        self.evaluate(now_ms)
    }

    pub fn set_open(&mut self, open: Option<String>, now_ms: i64) -> Option<PresenceReport> {
        self.open = open.filter(|id| !id.is_empty());
        self.evaluate(now_ms)
    }

    pub fn tick(&mut self, now_ms: i64) -> Option<PresenceReport> {
        self.evaluate(now_ms)
    }

    /// Resets the last-sent tracking (for example when a daemon address is configured) so the
    /// next evaluation sends current active/open state right away.
    pub fn reset_sent(&mut self) {
        self.last_sent = None;
        self.last_sent_ms = None;
    }

    /// Next epoch ms when a periodic beat or the 3-minute idle transition is due.
    pub fn next_due_ms(&self, now_ms: i64) -> Option<i64> {
        if !self.is_active(now_ms) {
            return None;
        }
        let idle_due = self.last_input_ms?.saturating_add(IDLE_MS);
        let beat_due = self
            .last_sent_ms
            .map_or(now_ms, |at| at.saturating_add(BEAT_MS));
        Some(beat_due.min(idle_due))
    }

    pub fn others_active(&self) -> bool {
        self.others_active
    }

    pub fn set_others_active(&mut self, others_active: bool) -> bool {
        let changed = self.others_active != others_active;
        self.others_active = others_active;
        changed
    }

    pub fn in_front(&self) -> bool {
        self.in_front
    }

    pub fn open(&self) -> Option<&str> {
        self.open.as_deref()
    }

    /// Next epoch ms when the 3-minute idle transition is due (used by Mac even without a daemon).
    pub fn idle_due_ms(&self, now_ms: i64) -> Option<i64> {
        if !self.is_active(now_ms) {
            return None;
        }
        Some(self.last_input_ms?.saturating_add(IDLE_MS))
    }

    /// Next epoch ms when the Mac should poll `PUT /v1/presence` to refresh `others_active`
    /// while idle/away (`docs/push.md`, section 6).
    pub fn mac_poll_due_ms(&self, now_ms: i64) -> i64 {
        self.last_sent_ms
            .map_or(now_ms, |at| at.saturating_add(BEAT_MS))
    }

    /// Forces a presence report for the Mac's periodic `others_active` poll while idle.
    pub fn poll_now(&mut self, now_ms: i64) -> PresenceReport {
        let report = self.current(now_ms);
        self.last_sent = Some(report.clone());
        self.last_sent_ms = Some(now_ms);
        report
    }

    fn evaluate(&mut self, now_ms: i64) -> Option<PresenceReport> {
        let report = self.current(now_ms);
        let changed = match &self.last_sent {
            None => report.active || report.open.is_some(),
            Some(prev) => *prev != report,
        };
        let beat_due = report.active
            && self
                .last_sent_ms
                .is_none_or(|at| now_ms.saturating_sub(at) >= BEAT_MS);
        if changed || beat_due {
            self.last_sent = Some(report.clone());
            self.last_sent_ms = Some(now_ms);
            Some(report)
        } else {
            None
        }
    }
}

/// Notifications settings state joined with the roster.
pub struct PushSettingsState {
    fixture: bool,
    loaded: bool,
    bots: BTreeMap<String, BotSwitches>,
    bot_errors: HashMap<String, String>,
    error: Option<String>,
}

impl PushSettingsState {
    pub fn new(fixture: bool) -> Self {
        let mut bots = BTreeMap::new();
        if fixture {
            // Made-up defaults matching the approved Notifications sheet demo.
            bots.insert(
                "sentinel".to_string(),
                BotSwitches {
                    bot_chat: false,
                    sessions: true,
                },
            );
            bots.insert(
                "ledger".to_string(),
                BotSwitches {
                    bot_chat: false,
                    sessions: false,
                },
            );
            bots.insert(
                "tinker".to_string(),
                BotSwitches {
                    bot_chat: true,
                    sessions: false,
                },
            );
        }
        Self {
            fixture,
            loaded: fixture,
            bots,
            bot_errors: HashMap::new(),
            error: None,
        }
    }

    pub fn reset(&mut self) {
        if self.fixture {
            return;
        }
        self.loaded = false;
        self.bots.clear();
        self.bot_errors.clear();
        self.error = None;
    }

    pub fn apply_loaded(&mut self, bots: BTreeMap<String, BotSwitches>) {
        self.loaded = true;
        self.bots = bots;
        self.bot_errors.clear();
        self.error = None;
    }

    pub fn apply_load_error(&mut self, reason: String) {
        self.error = Some(reason);
    }

    pub fn apply_patch_ok(&mut self, bot_id: &str, switches: BotSwitches) {
        self.loaded = true;
        self.bots.insert(bot_id.to_string(), switches);
        self.bot_errors.remove(bot_id);
        self.error = None;
    }

    pub fn apply_patch_err(&mut self, bot_id: &str, reason: String) {
        // Keep the old value for `bot_id` and record why the change failed.
        self.bot_errors.insert(bot_id.to_string(), reason);
    }

    pub fn set_fixture_switch(&mut self, bot_id: &str, switch: PushSwitch, enabled: bool) {
        let entry = self.bots.entry(bot_id.to_string()).or_default();
        match switch {
            PushSwitch::BotChat => entry.bot_chat = enabled,
            PushSwitch::Sessions => entry.sessions = enabled,
        }
        self.bot_errors.remove(bot_id);
    }

    pub fn all_switches(&self) -> BTreeMap<String, BotSwitches> {
        self.bots.clone()
    }

    /// Joins the roster's bots (in display order, with name and face) with the daemon's settings.
    pub fn view(&self, roster_bots: &[BotRow]) -> PushSettingsView {
        if !self.fixture && !self.loaded {
            return PushSettingsView {
                bots: Vec::new(),
                error: self.error.clone(),
            };
        }
        let bots = roster_bots
            .iter()
            .map(|bot| {
                let switches = self.bots.get(&bot.id).copied().unwrap_or_default();
                BotPushSetting {
                    bot_id: bot.id.clone(),
                    name: bot.name.clone(),
                    face: bot.face.clone(),
                    bot_chat: switches.bot_chat,
                    sessions: switches.sessions,
                    error: self.bot_errors.get(&bot.id).cloned(),
                }
            })
            .collect();
        PushSettingsView {
            bots,
            error: self.error.clone(),
        }
    }
}

fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .user_agent(USER_AGENT)
        .timeout(REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("an HTTP client")
}

/// Validates and normalizes an http/https base URL (no trailing slash).
pub fn normalize_base_url(raw: &str, invalid_msg: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let parsed = Url::parse(trimmed).map_err(|_| invalid_msg.to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host().is_none() {
        return Err(invalid_msg.to_string());
    }
    Ok(trimmed.trim_end_matches('/').to_string())
}

fn error_message(body: &[u8], status: StatusCode) -> String {
    if let Ok(value) = serde_json::from_slice::<Value>(body)
        && let Some(msg) = value
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(Value::as_str)
        && !msg.trim().is_empty()
    {
        return msg.trim().to_string();
    }
    if status == StatusCode::UNAUTHORIZED {
        return UNAUTHORIZED.to_string();
    }
    format!("The push daemon answered {}", status.as_u16())
}

/// HTTP client for the push daemon API (`docs/push.md`, section 2).
#[derive(Clone)]
pub(crate) struct DaemonClient {
    client: reqwest::Client,
    auth: PushAuth,
}

impl DaemonClient {
    pub fn new(auth: PushAuth) -> Self {
        Self {
            client: http_client(),
            auth,
        }
    }

    async fn send(
        &self,
        method: Method,
        base_url: &str,
        path: &str,
        body: Option<String>,
    ) -> Result<(StatusCode, Vec<u8>), String> {
        let base = normalize_base_url(base_url, BAD_PUSH_ADDRESS)?;
        let url = format!("{base}{path}");
        let call = async |bearer: &str| {
            let mut req = self
                .client
                .request(method.clone(), &url)
                .bearer_auth(bearer);
            if let Some(json_body) = &body {
                req = req.header(CONTENT_TYPE, auth::JSON).body(json_body.clone());
            }
            req.send().await.map_err(|err| {
                if err.is_timeout() && !err.is_connect() {
                    DAEMON_TIMEOUT.to_string()
                } else {
                    DAEMON_UNREACHABLE.to_string()
                }
            })
        };

        let bearer = self.auth.bearer().await?;
        let mut resp = call(&bearer).await?;
        if resp.status() == StatusCode::UNAUTHORIZED
            && let Ok(fresh) = self.auth.retry_after_401(&bearer).await
        {
            resp = call(&fresh).await?;
        }
        let status = resp.status();
        let bytes = resp
            .bytes()
            .await
            .map_err(|_| DAEMON_UNREACHABLE.to_string())?
            .to_vec();
        Ok((status, bytes))
    }

    pub async fn status(&self, base_url: &str) -> Result<PushStatus, String> {
        #[derive(Deserialize)]
        struct WireStatus {
            ok: bool,
            version: String,
            devices: u32,
        }
        let (status, bytes) = self.send(Method::GET, base_url, "/v1/status", None).await?;
        if !status.is_success() {
            return Err(error_message(&bytes, status));
        }
        let wire: WireStatus =
            serde_json::from_slice(&bytes).map_err(|_| BAD_RESPONSE.to_string())?;
        Ok(PushStatus {
            ok: wire.ok,
            version: wire.version,
            devices: wire.devices,
        })
    }

    pub async fn upsert_device(
        &self,
        base_url: &str,
        device_id: &str,
        endpoint: &str,
        p256dh: &str,
        auth_secret: &str,
        name: &str,
    ) -> Result<(), String> {
        let body = json!({
            "endpoint": endpoint,
            "p256dh": p256dh,
            "auth": auth_secret,
            "name": name,
        })
        .to_string();
        let path = format!("/v1/devices/{device_id}");
        let (status, bytes) = self.send(Method::PUT, base_url, &path, Some(body)).await?;
        if !status.is_success() {
            return Err(error_message(&bytes, status));
        }
        Ok(())
    }

    pub async fn delete_device(&self, base_url: &str, device_id: &str) -> Result<(), String> {
        let path = format!("/v1/devices/{device_id}");
        let (status, bytes) = self.send(Method::DELETE, base_url, &path, None).await?;
        if !status.is_success() && status != StatusCode::NOT_FOUND {
            return Err(error_message(&bytes, status));
        }
        Ok(())
    }

    pub async fn presence(
        &self,
        base_url: &str,
        device_id: &str,
        app: PushApp,
        report: &PresenceReport,
    ) -> Result<bool, String> {
        #[derive(Deserialize)]
        struct WirePresence {
            others_active: bool,
        }
        let app_str = match app {
            PushApp::Phone => "phone",
            PushApp::Mac => "mac",
        };
        let body = json!({
            "app": app_str,
            "active": report.active,
            "open": report.open,
        })
        .to_string();
        let path = format!("/v1/presence/{device_id}");
        let (status, bytes) = self.send(Method::PUT, base_url, &path, Some(body)).await?;
        if !status.is_success() {
            return Err(error_message(&bytes, status));
        }
        let wire: WirePresence =
            serde_json::from_slice(&bytes).map_err(|_| BAD_RESPONSE.to_string())?;
        Ok(wire.others_active)
    }

    pub async fn settings(&self, base_url: &str) -> Result<BTreeMap<String, BotSwitches>, String> {
        #[derive(Deserialize)]
        struct WireSettings {
            bots: BTreeMap<String, BotSwitches>,
        }
        let (status, bytes) = self
            .send(Method::GET, base_url, "/v1/settings", None)
            .await?;
        if !status.is_success() {
            return Err(error_message(&bytes, status));
        }
        let wire: WireSettings =
            serde_json::from_slice(&bytes).map_err(|_| BAD_RESPONSE.to_string())?;
        Ok(wire.bots)
    }

    pub async fn patch_bot(
        &self,
        base_url: &str,
        profile: &str,
        switch: PushSwitch,
        enabled: bool,
    ) -> Result<BotSwitches, String> {
        let body = match switch {
            PushSwitch::BotChat => json!({ "bot_chat": enabled }),
            PushSwitch::Sessions => json!({ "sessions": enabled }),
        }
        .to_string();
        let path = format!("/v1/settings/bots/{profile}");
        let (status, bytes) = self
            .send(Method::PATCH, base_url, &path, Some(body))
            .await?;
        if !status.is_success() {
            return Err(error_message(&bytes, status));
        }
        serde_json::from_slice(&bytes).map_err(|_| BAD_RESPONSE.to_string())
    }
}

/// Registers an FCM token with the push relay (`POST <relay_origin>/register`) and returns the
/// sealed Web Push endpoint URL (`docs/push.md`, section 3).
pub async fn register_relay_async(relay_origin: &str, fcm_token: &str) -> Result<String, String> {
    #[derive(Deserialize)]
    struct WireRegistered {
        endpoint: String,
    }
    if fcm_token.trim().is_empty() {
        return Err("Missing FCM token".to_string());
    }
    let origin = normalize_base_url(relay_origin, BAD_RELAY_ADDRESS)?;
    let url = format!("{origin}/register");
    let body = json!({ "token": fcm_token }).to_string();
    let resp = http_client()
        .post(&url)
        .header(CONTENT_TYPE, auth::JSON)
        .body(body)
        .send()
        .await
        .map_err(|err| {
            if err.is_timeout() && !err.is_connect() {
                RELAY_TIMEOUT.to_string()
            } else {
                RELAY_UNREACHABLE.to_string()
            }
        })?;
    let status = resp.status();
    let bytes = resp
        .bytes()
        .await
        .map_err(|_| RELAY_UNREACHABLE.to_string())?;
    if !status.is_success() {
        return Err(error_message(&bytes, status));
    }
    let wire: WireRegistered = serde_json::from_slice(&bytes)
        .map_err(|_| "The push relay gave an unreadable answer".to_string())?;
    Ok(wire.endpoint)
}

/// Blocking UniFFI helper to register an FCM token at `<relay_origin>/register`.
#[uniffi::export]
pub fn register_push_relay(relay_origin: String, fcm_token: String) -> Result<String, OrtziError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| refused(e.to_string()))?;
    runtime
        .block_on(register_relay_async(&relay_origin, &fcm_token))
        .map_err(refused)
}

/// Snapshot of presence and per-bot switches read by `MacNotices`.
#[derive(Debug, Clone)]
pub(crate) struct PushPresenceSnapshot {
    pub is_mac: bool,
    pub mac_active: bool,
    pub quiet: bool,
    pub in_front: bool,
    pub open: Option<String>,
    pub switches: BTreeMap<String, BotSwitches>,
}

#[derive(Clone, PartialEq, Eq)]
struct PushConfig {
    daemon_url: String,
    device_id: String,
    app: PushApp,
}

type OnChange = Arc<dyn Fn() + Send + Sync>;

struct SharedPush {
    app: Option<PushApp>,
    config: Option<PushConfig>,
    presence: Presence,
    settings: PushSettingsState,
    on_change: Option<OnChange>,
}

enum WorkerMsg {
    Check,
    Send(PresenceReport),
}

/// Owned by `OrtziCore`: runs the presence loop and daemon HTTP requests.
pub(crate) struct PushController {
    fixture: bool,
    clock: Arc<dyn Clock>,
    client: Option<DaemonClient>,
    shared: Arc<Mutex<SharedPush>>,
    worker: Mutex<Option<mpsc::UnboundedSender<WorkerMsg>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl PushController {
    pub fn new(fixture: bool, clock: Arc<dyn Clock>, auth: Option<PushAuth>) -> Self {
        Self {
            fixture,
            clock,
            client: auth.map(DaemonClient::new),
            shared: Arc::new(Mutex::new(SharedPush {
                app: None,
                config: None,
                presence: Presence::default(),
                settings: PushSettingsState::new(fixture),
                on_change: None,
            })),
            worker: Mutex::new(None),
        }
    }

    pub fn set_on_change(&self, cb: OnChange) {
        lock(&self.shared).on_change = Some(cb);
    }

    pub fn is_mac(&self) -> bool {
        lock(&self.shared).app == Some(PushApp::Mac)
    }

    pub fn snapshot(&self, now_ms: i64) -> PushPresenceSnapshot {
        let s = lock(&self.shared);
        let mac_active = s.presence.is_active(now_ms);
        let others_active = s.presence.others_active();
        PushPresenceSnapshot {
            is_mac: s.app == Some(PushApp::Mac),
            mac_active,
            quiet: mac_active || others_active,
            in_front: s.presence.in_front(),
            open: s.presence.open().map(str::to_string),
            switches: s.settings.all_switches(),
        }
    }

    pub fn configure(&self, daemon_url: Option<String>, device_id: String, app: PushApp) {
        let next = daemon_url
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty())
            .filter(|_| !device_id.trim().is_empty())
            .map(|daemon_url| PushConfig {
                daemon_url,
                device_id: device_id.trim().to_string(),
                app,
            });
        let changed = {
            let mut shared = lock(&self.shared);
            shared.app = Some(app);
            if shared.config == next {
                false
            } else {
                shared.config = next.clone();
                shared.presence.reset_sent();
                shared.presence.set_others_active(false);
                shared.settings.reset();
                true
            }
        };
        if changed && (next.is_some() || app == PushApp::Mac) {
            self.notify_worker();
        }
    }

    pub fn report_front(&self, in_front: bool) {
        let now_ms = self.clock.now_ms();
        let report = lock(&self.shared).presence.set_front(in_front, now_ms);
        if let Some(report) = report {
            self.send_presence_now(report);
        } else {
            self.notify_worker();
        }
    }

    pub fn report_input(&self) {
        let now_ms = self.clock.now_ms();
        let report = lock(&self.shared).presence.record_input(now_ms);
        if let Some(report) = report {
            self.send_presence_now(report);
        } else {
            self.notify_worker();
        }
    }

    pub fn report_open(&self, conversation_id: Option<String>) {
        let now_ms = self.clock.now_ms();
        let report = lock(&self.shared)
            .presence
            .set_open(conversation_id, now_ms);
        if let Some(report) = report {
            self.send_presence_now(report);
        }
    }

    pub fn others_active(&self) -> bool {
        lock(&self.shared).presence.others_active()
    }

    pub fn status(&self, daemon_url: String) -> Result<PushStatus, OrtziError> {
        if self.fixture {
            let _ = normalize_base_url(&daemon_url, BAD_PUSH_ADDRESS).map_err(refused)?;
            return Ok(PushStatus {
                ok: true,
                version: env!("CARGO_PKG_VERSION").to_string(),
                devices: 1,
            });
        }
        let client = self
            .client
            .clone()
            .ok_or_else(|| refused("Not connected to a gateway"))?;
        self.block_on(client.status(&daemon_url)).map_err(refused)
    }

    pub fn register_device(
        &self,
        daemon_url: String,
        device_id: String,
        endpoint: String,
        p256dh: String,
        auth: String,
        name: String,
    ) -> Result<(), OrtziError> {
        if self.fixture {
            let _ = normalize_base_url(&daemon_url, BAD_PUSH_ADDRESS).map_err(refused)?;
            return Ok(());
        }
        let client = self
            .client
            .clone()
            .ok_or_else(|| refused("Not connected to a gateway"))?;
        self.block_on(client.upsert_device(
            &daemon_url,
            &device_id,
            &endpoint,
            &p256dh,
            &auth,
            &name,
        ))
        .map_err(refused)
    }

    pub fn unregister_device(
        &self,
        daemon_url: String,
        device_id: String,
    ) -> Result<(), OrtziError> {
        if self.fixture {
            return Ok(());
        }
        let client = self
            .client
            .clone()
            .ok_or_else(|| refused("Not connected to a gateway"))?;
        self.block_on(client.delete_device(&daemon_url, &device_id))
            .map_err(refused)
    }

    pub fn settings_view(&self, roster_bots: &[BotRow]) -> PushSettingsView {
        lock(&self.shared).settings.view(roster_bots)
    }

    pub fn refresh_settings(&self, roster_bots: &[BotRow]) -> PushSettingsView {
        if self.fixture {
            return self.settings_view(roster_bots);
        }
        let daemon_url = lock(&self.shared)
            .config
            .as_ref()
            .map(|c| c.daemon_url.clone());
        let Some(daemon_url) = daemon_url else {
            return self.settings_view(roster_bots);
        };
        let Some(client) = self.client.clone() else {
            return self.settings_view(roster_bots);
        };
        let result = self.block_on(client.settings(&daemon_url));
        let mut shared = lock(&self.shared);
        match result {
            Ok(bots) => shared.settings.apply_loaded(bots),
            Err(reason) => shared.settings.apply_load_error(reason),
        }
        shared.settings.view(roster_bots)
    }

    pub fn set_bot_setting(
        &self,
        roster_bots: &[BotRow],
        bot_id: &str,
        switch: PushSwitch,
        enabled: bool,
    ) -> PushSettingsView {
        if self.fixture {
            let mut shared = lock(&self.shared);
            shared.settings.set_fixture_switch(bot_id, switch, enabled);
            return shared.settings.view(roster_bots);
        }
        let daemon_url = lock(&self.shared)
            .config
            .as_ref()
            .map(|c| c.daemon_url.clone());
        let Some(daemon_url) = daemon_url else {
            let mut shared = lock(&self.shared);
            shared
                .settings
                .apply_patch_err(bot_id, NO_PUSH_ADDRESS.to_string());
            return shared.settings.view(roster_bots);
        };
        let Some(client) = self.client.clone() else {
            return self.settings_view(roster_bots);
        };
        let result = self.block_on(client.patch_bot(&daemon_url, bot_id, switch, enabled));
        let mut shared = lock(&self.shared);
        match result {
            Ok(switches) => shared.settings.apply_patch_ok(bot_id, switches),
            Err(reason) => shared.settings.apply_patch_err(bot_id, reason),
        }
        shared.settings.view(roster_bots)
    }

    fn block_on<F: std::future::Future>(&self, fut: F) -> F::Output {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a push runtime");
        rt.block_on(fut)
    }

    fn send_presence_now(&self, report: PresenceReport) {
        let has_daemon = self.client.is_some() && lock(&self.shared).config.is_some();
        if has_daemon {
            self.send_worker(WorkerMsg::Send(report));
        } else if self.is_mac() && !self.fixture {
            self.send_worker(WorkerMsg::Check);
        }
    }

    fn notify_worker(&self) {
        let has_daemon = self.client.is_some() && lock(&self.shared).config.is_some();
        if has_daemon || (self.is_mac() && !self.fixture) {
            self.send_worker(WorkerMsg::Check);
        }
    }

    fn send_worker(&self, msg: WorkerMsg) {
        let client = self.client.clone();
        let mut slot = lock(&self.worker);
        if slot.is_none() {
            let (tx, mut rx) = mpsc::unbounded_channel::<WorkerMsg>();
            let shared = self.shared.clone();
            let clock = self.clock.clone();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("a push worker runtime");
                rt.block_on(async move {
                    let mut pending: Option<PresenceReport> = None;
                    let mut was_mac_active = false;
                    loop {
                        let (maybe_send, sleep_ms, notify_cb) = {
                            let now_ms = clock.now_ms();
                            let mut s = lock(&shared);
                            let is_mac = s.app == Some(PushApp::Mac);
                            let config = s.config.clone();
                            let mac_active = s.presence.is_active(now_ms);
                            let mac_idled = is_mac && was_mac_active && !mac_active;
                            was_mac_active = is_mac && mac_active;
                            let report = if config.is_some() && client.is_some() {
                                pending.take().or_else(|| {
                                    s.presence.tick(now_ms).or_else(|| {
                                        (is_mac && now_ms >= s.presence.mac_poll_due_ms(now_ms))
                                            .then(|| s.presence.poll_now(now_ms))
                                    })
                                })
                            } else {
                                pending = None;
                                None
                            };
                            let due = if config.is_some() && client.is_some() {
                                s.presence
                                    .next_due_ms(now_ms)
                                    .or_else(|| is_mac.then(|| s.presence.mac_poll_due_ms(now_ms)))
                            } else if is_mac {
                                s.presence.idle_due_ms(now_ms)
                            } else {
                                None
                            };
                            let wait = due.map(|d| d.saturating_sub(now_ms).max(50) as u64);
                            let cb = mac_idled.then(|| s.on_change.clone()).flatten();
                            (config.zip(report), wait, cb)
                        };

                        if let Some(cb) = notify_cb {
                            cb();
                        }

                        if let (Some(client), Some((config, report))) = (client.clone(), maybe_send)
                        {
                            let shared = shared.clone();
                            tokio::spawn(async move {
                                if let Ok(others) = client
                                    .presence(
                                        &config.daemon_url,
                                        &config.device_id,
                                        config.app,
                                        &report,
                                    )
                                    .await
                                {
                                    let cb = {
                                        let mut s = lock(&shared);
                                        let changed = s.presence.set_others_active(others);
                                        changed.then(|| s.on_change.clone()).flatten()
                                    };
                                    if let Some(cb) = cb {
                                        cb();
                                    }
                                }
                            });
                        }

                        match sleep_ms {
                            Some(ms) => {
                                tokio::select! {
                                    msg = rx.recv() => match msg {
                                        None => break,
                                        Some(WorkerMsg::Send(r)) => pending = Some(r),
                                        Some(WorkerMsg::Check) => {}
                                    },
                                    () = tokio::time::sleep(Duration::from_millis(ms)) => {}
                                }
                            }
                            None => match rx.recv().await {
                                None => break,
                                Some(WorkerMsg::Send(r)) => pending = Some(r),
                                Some(WorkerMsg::Check) => {}
                            },
                        }
                    }
                });
            });
            *slot = Some(tx);
        }
        if let Some(tx) = slot.as_ref() {
            let _ = tx.send(msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ManualClock;
    use crate::view::{BotChatRow, Face, FaceShape, Mark, SessionCounts};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn bot_row(id: &str, name: &str) -> BotRow {
        BotRow {
            id: id.to_string(),
            name: name.to_string(),
            face: Face {
                shape: FaceShape::Circle,
                color: "#000000".to_string(),
                paths: Vec::new(),
                image: None,
            },
            pinned: false,
            chat: BotChatRow {
                conversation_id: format!("c_{id}"),
                preview: String::new(),
                time_ms: 0,
                mark: Mark::None,
                unread: false,
            },
            sessions: SessionCounts {
                needs_you: 0,
                working: 0,
                unread: 0,
                total: 0,
            },
            projects: Vec::new(),
            short_list: Vec::new(),
        }
    }

    #[test]
    fn presence_active_rule_beat_leaving_front_and_open_on_clock() {
        let clock = ManualClock::new(1_000_000);
        let mut p = Presence::default();

        // Not in front, no input: nothing sent.
        assert_eq!(p.tick(clock.now_ms()), None);
        assert!(!p.is_active(clock.now_ms()));

        // Comes to front with no input yet: still not active, nothing sent.
        assert_eq!(p.set_front(true, clock.now_ms()), None);
        assert!(!p.is_active(clock.now_ms()));

        // User input while in front -> active immediately and sends a beat.
        assert_eq!(
            p.record_input(clock.now_ms()),
            Some(PresenceReport {
                active: true,
                open: None,
            })
        );
        assert!(p.is_active(clock.now_ms()));
        assert_eq!(p.next_due_ms(clock.now_ms()), Some(1_000_000 + BEAT_MS));

        // 29 s later: no beat yet.
        clock.advance(29_000);
        assert_eq!(p.tick(clock.now_ms()), None);

        // At 30 s: periodic beat fires.
        clock.advance(1_000);
        assert_eq!(
            p.tick(clock.now_ms()),
            Some(PresenceReport {
                active: true,
                open: None,
            })
        );

        // Opening a conversation sends immediately with `open`.
        clock.advance(5_000);
        assert_eq!(
            p.set_open(Some("c_orbit".into()), clock.now_ms()),
            Some(PresenceReport {
                active: true,
                open: Some("c_orbit".into()),
            })
        );

        // Closing the conversation sends immediately with `open: None`.
        clock.advance(2_000);
        assert_eq!(
            p.set_open(None, clock.now_ms()),
            Some(PresenceReport {
                active: true,
                open: None,
            })
        );

        // Opening another conversation, then leaving the front -> active:false, open:None immediately.
        clock.advance(3_000);
        let _ = p.set_open(Some("s_1".into()), clock.now_ms());
        clock.advance(1_000);
        assert_eq!(
            p.set_front(false, clock.now_ms()),
            Some(PresenceReport {
                active: false,
                open: None,
            })
        );
        assert!(!p.is_active(clock.now_ms()));
        assert_eq!(p.next_due_ms(clock.now_ms()), None);

        // Returning to front within 3 minutes of last input restores active + open immediately.
        clock.advance(10_000);
        assert_eq!(
            p.set_front(true, clock.now_ms()),
            Some(PresenceReport {
                active: true,
                open: Some("s_1".into()),
            })
        );

        // Advance through periodic 30s beats up to 1 ms before the 3-minute idle mark.
        let idle_at = 1_000_000 + IDLE_MS;
        while let Some(due) = p.next_due_ms(clock.now_ms()) {
            if due >= idle_at {
                break;
            }
            clock.advance(due - clock.now_ms());
            assert_eq!(
                p.tick(clock.now_ms()),
                Some(PresenceReport {
                    active: true,
                    open: Some("s_1".into()),
                })
            );
        }
        assert!(p.is_active(clock.now_ms()));
        assert_eq!(p.next_due_ms(clock.now_ms()), Some(idle_at));

        clock.advance(idle_at - clock.now_ms() - 1);
        assert!(p.is_active(clock.now_ms()));
        assert_eq!(p.tick(clock.now_ms()), None);

        clock.advance(1);
        assert!(!p.is_active(clock.now_ms()));
        assert_eq!(
            p.tick(clock.now_ms()),
            Some(PresenceReport {
                active: false,
                open: Some("s_1".into()),
            })
        );
        // No periodic beats once idle.
        assert_eq!(p.next_due_ms(clock.now_ms()), None);
        clock.advance(60_000);
        assert_eq!(p.tick(clock.now_ms()), None);
    }

    #[test]
    fn notifications_view_model_joins_roster_and_keeps_old_value_on_failed_patch() {
        let roster = vec![
            bot_row("orbit", "Orbit"),
            bot_row("sentinel", "Sentinel"),
            bot_row("vesta", "Household paperwork and taxes"),
        ];
        let mut state = PushSettingsState::new(false);
        // Not loaded yet -> empty list.
        assert!(state.view(&roster).bots.is_empty());

        let mut loaded = BTreeMap::new();
        loaded.insert(
            "sentinel".into(),
            BotSwitches {
                bot_chat: false,
                sessions: true,
            },
        );
        state.apply_loaded(loaded);
        let view = state.view(&roster);
        assert_eq!(view.bots.len(), 3);
        assert_eq!(view.bots[0].name, "Orbit");
        assert!(view.bots[0].bot_chat && view.bots[0].sessions);
        assert_eq!(view.bots[1].name, "Sentinel");
        assert!(!view.bots[1].bot_chat && view.bots[1].sessions);
        assert_eq!(view.bots[2].name, "Household paperwork and taxes");

        // Failed patch keeps old value (sentinel.bot_chat = false) and records why.
        state.apply_patch_err("sentinel", "Could not reach the push daemon".into());
        let after_fail = state.view(&roster);
        assert!(!after_fail.bots[1].bot_chat);
        assert_eq!(
            after_fail.bots[1].error.as_deref(),
            Some("Could not reach the push daemon")
        );
        assert_eq!(after_fail.bots[0].error, None);

        // Successful patch updates the value and clears the error.
        state.apply_patch_ok(
            "sentinel",
            BotSwitches {
                bot_chat: true,
                sessions: true,
            },
        );
        let after_ok = state.view(&roster);
        assert!(after_ok.bots[1].bot_chat);
        assert_eq!(after_ok.bots[1].error, None);
    }

    type SeenReq = (String, String, Option<String>, String);

    /// Tiny stand-in HTTP server for testing `DaemonClient` and `register_relay_async`.
    struct StandIn {
        addr: String,
        seen: Arc<Mutex<Vec<SeenReq>>>,
        fail_patch: Arc<Mutex<bool>>,
    }

    impl StandIn {
        async fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = format!("http://{}", listener.local_addr().unwrap());
            let seen = Arc::new(Mutex::new(Vec::new()));
            let fail_patch = Arc::new(Mutex::new(false));
            let seen_c = seen.clone();
            let fail_c = fail_patch.clone();
            let addr_c = addr.clone();

            tokio::spawn(async move {
                while let Ok((mut sock, _)) = listener.accept().await {
                    let seen = seen_c.clone();
                    let fail = fail_c.clone();
                    let origin = addr_c.clone();
                    tokio::spawn(async move {
                        let mut buf = vec![0u8; 8192];
                        let n = sock.read(&mut buf).await.unwrap_or(0);
                        if n == 0 {
                            return;
                        }
                        let raw = String::from_utf8_lossy(&buf[..n]).to_string();
                        let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
                        let mut lines = head.lines();
                        let req_line = lines.next().unwrap_or("");
                        let mut parts = req_line.split_whitespace();
                        let method = parts.next().unwrap_or("").to_string();
                        let path = parts.next().unwrap_or("").to_string();
                        let mut auth = None;
                        for line in lines {
                            if let Some((k, v)) = line.split_once(':')
                                && k.eq_ignore_ascii_case("authorization")
                            {
                                auth = Some(v.trim().to_string());
                            }
                        }
                        seen.lock().unwrap().push((
                            method.clone(),
                            path.clone(),
                            auth.clone(),
                            body.to_string(),
                        ));

                        let (status, resp_body) = if path == "/register" && method == "POST" {
                            (
                                "200 OK",
                                json!({"endpoint": format!("{origin}/p/sealed")}).to_string(),
                            )
                        } else if auth.as_deref() != Some("Bearer good-token") {
                            (
                                "401 Unauthorized",
                                json!({"error": {"code": "unauthorized", "message": "Bad bearer"}})
                                    .to_string(),
                            )
                        } else if method == "GET" && path == "/v1/status" {
                            (
                                "200 OK",
                                json!({"ok": true, "version": "0.1.0", "devices": 2}).to_string(),
                            )
                        } else if method == "PUT" && path.starts_with("/v1/devices/") {
                            (
                                "200 OK",
                                json!({"device": {"id": "dev-1", "created_at": 100}}).to_string(),
                            )
                        } else if method == "DELETE" && path.starts_with("/v1/devices/") {
                            ("204 No Content", String::new())
                        } else if method == "PUT" && path.starts_with("/v1/presence/") {
                            ("200 OK", json!({"others_active": true}).to_string())
                        } else if method == "GET" && path == "/v1/settings" {
                            (
                                "200 OK",
                                json!({"bots": {"alpha": {"bot_chat": true, "sessions": false}}})
                                    .to_string(),
                            )
                        } else if method == "PATCH" && path == "/v1/settings/bots/alpha" {
                            if *fail.lock().unwrap() {
                                (
                                    "500 Internal Server Error",
                                    json!({"error": {"code": "failed", "message": "Disk full"}})
                                        .to_string(),
                                )
                            } else {
                                (
                                    "200 OK",
                                    json!({"bot_chat": false, "sessions": false}).to_string(),
                                )
                            }
                        } else {
                            (
                                "404 Not Found",
                                json!({"error": {"code": "not_found", "message": "Unknown bot"}})
                                    .to_string(),
                            )
                        };

                        let reply = format!(
                            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
                            resp_body.len()
                        );
                        let _ = sock.write_all(reply.as_bytes()).await;
                    });
                }
            });

            Self {
                addr,
                seen,
                fail_patch,
            }
        }
    }

    #[tokio::test]
    async fn daemon_client_calls_all_wire_endpoints_with_bearer() {
        let server = StandIn::start().await;
        let client = DaemonClient::new(PushAuth::Token("good-token".into()));

        // Relay registration
        let endpoint = register_relay_async(&server.addr, "fcm-tok-1")
            .await
            .expect("relay register");
        assert_eq!(endpoint, format!("{}/p/sealed", server.addr));

        // Status
        let status = client.status(&server.addr).await.expect("status");
        assert_eq!(
            status,
            PushStatus {
                ok: true,
                version: "0.1.0".into(),
                devices: 2,
            }
        );

        // Device upsert & delete
        client
            .upsert_device(
                &server.addr,
                "dev-1",
                &endpoint,
                "p256dh-val",
                "auth-val",
                "Pixel 9",
            )
            .await
            .expect("upsert");
        client
            .delete_device(&server.addr, "dev-1")
            .await
            .expect("delete");

        // Presence
        let others = client
            .presence(
                &server.addr,
                "dev-1",
                PushApp::Phone,
                &PresenceReport {
                    active: true,
                    open: Some("c_alpha".into()),
                },
            )
            .await
            .expect("presence");
        assert!(others);

        // Settings GET & PATCH
        let settings = client.settings(&server.addr).await.expect("settings");
        assert_eq!(
            settings.get("alpha"),
            Some(&BotSwitches {
                bot_chat: true,
                sessions: false,
            })
        );
        let patched = client
            .patch_bot(&server.addr, "alpha", PushSwitch::BotChat, false)
            .await
            .expect("patch");
        assert_eq!(
            patched,
            BotSwitches {
                bot_chat: false,
                sessions: false,
            }
        );

        // Failed patch surfaces the daemon's error message.
        *server.fail_patch.lock().unwrap() = true;
        let err = client
            .patch_bot(&server.addr, "alpha", PushSwitch::BotChat, true)
            .await
            .unwrap_err();
        assert_eq!(err, "Disk full");

        // Bad bearer surfaces 401 message.
        let bad = DaemonClient::new(PushAuth::Token("wrong".into()));
        let err = bad.status(&server.addr).await.unwrap_err();
        assert_eq!(err, "Bad bearer");

        // Verify presence body carried app, active, open.
        let seen = server.seen.lock().unwrap();
        let presence_req = seen
            .iter()
            .find(|(m, p, _, _)| m == "PUT" && p == "/v1/presence/dev-1")
            .expect("presence request");
        assert_eq!(presence_req.2.as_deref(), Some("Bearer good-token"));
        let body: Value = serde_json::from_str(&presence_req.3).unwrap();
        assert_eq!(
            body,
            json!({"app": "phone", "active": true, "open": "c_alpha"})
        );
    }

    #[test]
    fn presence_reporting_never_waits_on_slow_daemon() {
        use std::net::TcpListener as StdTcpListener;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::time::Instant;

        // Stand-in daemon that accepts connections and never replies.
        let listener = StdTcpListener::bind("127.0.0.1:0").unwrap();
        let addr = format!("http://{}", listener.local_addr().unwrap());
        let accepted = Arc::new(AtomicBool::new(false));
        let accepted_c = accepted.clone();
        let _server = std::thread::spawn(move || {
            let mut held = Vec::new();
            for stream in listener.incoming().flatten() {
                accepted_c.store(true, Ordering::SeqCst);
                held.push(stream);
                if held.len() >= 4 {
                    break;
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        });

        let clock = Arc::new(ManualClock::new(1_000_000));
        let controller = PushController::new(false, clock, Some(PushAuth::Token("tok".into())));
        controller.configure(Some(addr), "dev-slow".into(), PushApp::Phone);

        let start = Instant::now();
        controller.report_front(true);
        controller.report_input();
        controller.report_open(Some("c_alpha".into()));
        controller.report_front(false);
        let elapsed = start.elapsed();

        assert!(
            elapsed < Duration::from_millis(200),
            "presence calls must not wait on a slow daemon, took {elapsed:?}"
        );

        // Background worker still connects to the daemon asynchronously.
        let deadline = Instant::now() + Duration::from_secs(2);
        while !accepted.load(Ordering::SeqCst) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            accepted.load(Ordering::SeqCst),
            "background worker should still attempt presence HTTP delivery"
        );
    }
}
