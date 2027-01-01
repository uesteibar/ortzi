//! The daemon at work: the hook receiver, the apps' API (`docs/push.md`, section 2), what is read
//! from the gateway, the rules and the sender, joined by two queues so that a hook is answered
//! at once and messages go out in order.

use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyper::{Method, StatusCode};
use ortzi_core::{Bot, Clock, ReadError, Reader};
use ring::digest;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::home::{self, Device, Home};
use crate::hooks::{self, Heard};
use crate::http::{Request, Response};
use crate::rules::{Hook, Out, Place, Rules, Switches};
use crate::sender::{Devices, Sender};
use crate::webpush;

/// How long a token that the gateway took is taken without asking again.
pub const TOKEN_KEPT_MS: i64 = 5 * 60 * 1000;
/// How often time is looked at: deadlines and silent devices.
const TICK: Duration = Duration::from_secs(1);
const VERSION: &str = env!("CARGO_PKG_VERSION");
const APPS: [&str; 2] = ["phone", "mac"];

/// What the daemon reads from the gateway.
pub trait Gateway: Send + Sync + 'static {
    fn bots(&self) -> impl Future<Output = Result<Vec<Bot>, ReadError>> + Send;
    fn title(
        &self,
        profile: &str,
        session_id: &str,
    ) -> impl Future<Output = Result<String, ReadError>> + Send;
    fn last_reply(
        &self,
        profile: &str,
        session_id: &str,
    ) -> impl Future<Output = Result<Option<String>, ReadError>> + Send;
    fn token_works(&self, token: &str) -> impl Future<Output = Result<bool, ReadError>> + Send;
}

/// The gateway itself, through the core.
pub struct Live {
    pub url: String,
    pub reader: Reader,
}

impl Gateway for Live {
    async fn bots(&self) -> Result<Vec<Bot>, ReadError> {
        self.reader.bots().await
    }

    async fn title(&self, profile: &str, session_id: &str) -> Result<String, ReadError> {
        self.reader.title(profile, session_id).await
    }

    async fn last_reply(
        &self,
        profile: &str,
        session_id: &str,
    ) -> Result<Option<String>, ReadError> {
        self.reader.last_reply(profile, session_id).await
    }

    async fn token_works(&self, token: &str) -> Result<bool, ReadError> {
        ortzi_core::token_works(&self.url, token).await
    }
}

/// The ends of the two queues, which `work` drains.
pub struct Queues {
    heard: mpsc::UnboundedReceiver<Heard>,
    pub outs: mpsc::UnboundedReceiver<Out>,
}

pub struct Daemon<G: Gateway> {
    gateway: G,
    clock: Arc<dyn Clock>,
    rules: Mutex<Rules>,
    home: Home,
    devices: Arc<Devices>,
    settings: Mutex<BTreeMap<String, Switches>>,
    /// The SHA-256 of a token that the gateway took, and until when it is taken.
    tokens: Mutex<HashMap<Vec<u8>, i64>>,
    /// The last bots that were read, for when the gateway cannot be read.
    bots: Mutex<Vec<Bot>>,
    hook_secret: Vec<u8>,
    relay_origin: String,
    heard: mpsc::UnboundedSender<Heard>,
    outs: mpsc::UnboundedSender<Out>,
}

impl<G: Gateway> Daemon<G> {
    pub fn new(
        gateway: G,
        clock: Arc<dyn Clock>,
        home: Home,
        devices: Arc<Devices>,
        hook_secret: &str,
        relay_origin: String,
    ) -> Result<(Arc<Self>, Queues), String> {
        let settings = home.settings()?;
        let mut rules = Rules::new(clock.clone());
        for (profile, switches) in &settings {
            rules.set_switches(profile, *switches);
        }
        let (heard, heard_end) = mpsc::unbounded_channel();
        let (outs, outs_end) = mpsc::unbounded_channel();
        let daemon = Self {
            gateway,
            clock,
            rules: Mutex::new(rules),
            home,
            devices,
            settings: Mutex::new(settings),
            tokens: Mutex::default(),
            bots: Mutex::default(),
            hook_secret: hook_secret.as_bytes().to_vec(),
            relay_origin,
            heard,
            outs,
        };
        let queues = Queues {
            heard: heard_end,
            outs: outs_end,
        };
        Ok((Arc::new(daemon), queues))
    }

    fn send(&self, outs: Vec<Out>) {
        for out in outs {
            let _ = self.outs.send(out);
        }
    }

    fn rules(&self) -> std::sync::MutexGuard<'_, Rules> {
        self.rules.lock().expect("rules")
    }

    /// A hook: 401 and nothing more without the right signature, else taken at once.
    pub fn hook(&self, request: &Request) -> Response {
        if request.method != Method::POST {
            return Response::error(StatusCode::METHOD_NOT_ALLOWED, "method", "Hooks are POSTed");
        }
        let signature = request.header(hooks::SIGNATURE_HEADER);
        if !hooks::signed(&self.hook_secret, &request.body, signature) {
            log::warn!("a hook without the right signature was refused");
            return Response::error(
                StatusCode::UNAUTHORIZED,
                "signature",
                "Give the hooks.outbound entry the daemon's hook_secret",
            );
        }
        if let Some(heard) = hooks::read(&request.body) {
            let _ = self.heard.send(heard);
        }
        Response::empty(StatusCode::NO_CONTENT)
    }

    /// Reads what a hook needs from the gateway and gives it to the rules.
    pub async fn take(&self, heard: Heard) {
        let hook = match heard {
            Heard::Settled { prompt_id } => Some(Hook::Settled { prompt_id }),
            Heard::Prompt {
                profile,
                session_id,
                prompt_id,
                kind,
                text,
                deadline_ms,
            } => Some(Hook::Prompt {
                place: self.place(&profile, &session_id).await,
                prompt_id,
                kind,
                text,
                deadline_ms,
            }),
            Heard::TurnEnded {
                profile,
                session_id,
            } => self.reply(&profile, &session_id).await,
        };
        if let Some(hook) = hook {
            let outs = self.rules().hook(hook);
            self.send(outs);
        }
    }

    /// Every bot, or the last ones read when the gateway cannot be read now.
    async fn bots(&self) -> Result<Vec<Bot>, ReadError> {
        match self.gateway.bots().await {
            Ok(bots) => {
                *self.bots.lock().expect("bots") = bots.clone();
                Ok(bots)
            }
            Err(error) => {
                log::warn!("the bots were not read: {error:?}");
                let kept = self.bots.lock().expect("bots").clone();
                if kept.is_empty() {
                    Err(error)
                } else {
                    Ok(kept)
                }
            }
        }
    }

    async fn place(&self, profile: &str, session_id: &str) -> Place {
        let bots = self.bots().await.unwrap_or_default();
        let bot = bots.into_iter().find(|b| b.profile == profile);
        let name = bot
            .as_ref()
            .map_or_else(|| profile.to_string(), |b| b.name.clone());
        if let Some(chat) = bot.as_ref().filter(|b| b.owns_chat(session_id)) {
            return Place {
                conversation: chat.chat.clone().unwrap_or_else(|| session_id.to_string()),
                profile: profile.to_string(),
                bot: name,
                title: Reader::bot_chat_title().to_string(),
                bot_chat: true,
            };
        }
        let title = match self.gateway.title(profile, session_id).await {
            Ok(title) => title,
            Err(error) => {
                log::warn!("the title was not read: {error:?}");
                name.clone()
            }
        };
        Place {
            conversation: session_id.to_string(),
            profile: profile.to_string(),
            bot: name,
            title,
            bot_chat: false,
        }
    }

    /// The reply item of a turn that ended well, if it was in a bot chat.
    async fn reply(&self, profile: &str, session_id: &str) -> Option<Hook> {
        let bots = self.bots().await.ok()?;
        let bot = bots
            .into_iter()
            .find(|b| b.profile == profile && b.owns_chat(session_id))?;
        if !self.rules().switches(profile).bot_chat {
            return None;
        }
        let text = match self.gateway.last_reply(profile, session_id).await {
            Ok(text) => text?,
            Err(error) => {
                log::warn!("the reply was not read: {error:?}");
                return None;
            }
        };
        let place = Place {
            conversation: bot.chat.clone()?,
            profile: profile.to_string(),
            bot: bot.name,
            title: Reader::bot_chat_title().to_string(),
            bot_chat: true,
        };
        Some(Hook::Reply { place, text })
    }

    /// Deadlines and silent devices.
    pub fn tick(&self) {
        let outs = self.rules().tick();
        self.send(outs);
    }

    /// A call of an app.
    pub async fn app(&self, request: Request) -> Response {
        if let Err(refused) = self.authorized(&request).await {
            return refused;
        }
        let path: Vec<&str> = request.path.trim_matches('/').split('/').collect();
        match (request.method.clone(), path.as_slice()) {
            (Method::GET, ["v1", "status"]) => Response::json(
                StatusCode::OK,
                json!({"ok": true, "version": VERSION, "devices": self.devices.all().len()}),
            ),
            (Method::PUT, ["v1", "devices", id]) => self.put_device(id, &request.body),
            (Method::DELETE, ["v1", "devices", id]) => self.delete_device(id),
            (Method::PUT, ["v1", "presence", id]) => self.presence(id, &request.body),
            (Method::GET, ["v1", "settings"]) => self.settings().await,
            (Method::PATCH, ["v1", "settings", "bots", profile]) => {
                self.set_switches(profile, &request.body).await
            }
            _ => Response::error(
                StatusCode::NOT_FOUND,
                "not_found",
                "No such call: see docs/push.md",
            ),
        }
    }

    async fn authorized(&self, request: &Request) -> Result<(), Response> {
        let refused = |message| Response::error(StatusCode::UNAUTHORIZED, "unauthorized", message);
        let bearer = request
            .header("authorization")
            .and_then(|h| h.strip_prefix("Bearer "));
        let Some(token) = bearer.map(str::trim).filter(|t| !t.is_empty()) else {
            return Err(refused(
                "Send Authorization: Bearer <the app's gateway session token>",
            ));
        };
        let key = digest::digest(&digest::SHA256, token.as_bytes())
            .as_ref()
            .to_vec();
        let now = self.clock.now_ms();
        let kept = self.tokens.lock().expect("tokens").get(&key).copied();
        if kept.is_some_and(|until| now < until) {
            return Ok(());
        }
        match self.gateway.token_works(token).await {
            Ok(true) => {
                let mut tokens = self.tokens.lock().expect("tokens");
                tokens.retain(|_, until| now < *until);
                tokens.insert(key, now + TOKEN_KEPT_MS);
                Ok(())
            }
            Ok(false) => Err(refused(
                "The gateway does not take this token: sign in to the gateway again",
            )),
            Err(error) => Err(gateway_error(error)),
        }
    }

    fn put_device(&self, id: &str, body: &[u8]) -> Response {
        let bad = |message: &str| Response::error(StatusCode::BAD_REQUEST, "bad_request", message);
        if uuid::Uuid::parse_str(id).is_err() {
            return bad("The device id must be a UUID that the phone makes once and keeps");
        }
        let body: Value = serde_json::from_slice(body).unwrap_or_default();
        let field = |key: &str| body[key].as_str().map(str::to_string);
        let (Some(endpoint), Some(p256dh), Some(auth), Some(name)) = (
            field("endpoint"),
            field("p256dh"),
            field("auth"),
            field("name"),
        ) else {
            return bad("Send {\"endpoint\",\"p256dh\",\"auth\",\"name\"}, all strings");
        };
        if home::origin(&endpoint).as_deref() != Some(self.relay_origin.as_str()) {
            return Response::error(
                StatusCode::BAD_REQUEST,
                "endpoint_refused",
                "The endpoint is not under the relay that this daemon sends to: register with that relay",
            );
        }
        let keys = webpush::unb64(&p256dh).zip(webpush::unb64(&auth));
        if keys.is_none_or(|(key, auth)| webpush::check_keys(&key, &auth).is_err()) {
            return bad("p256dh must be a P-256 public key and auth 16 bytes, both in base64url");
        }
        let device = Device {
            id: id.to_string(),
            endpoint,
            p256dh,
            auth,
            name,
            created_at: self.clock.now_ms(),
        };
        match self.devices.upsert(device) {
            Ok(device) => Response::json(
                StatusCode::OK,
                json!({"device": {"id": device.id, "created_at": device.created_at}}),
            ),
            Err(error) => home_error(&error),
        }
    }

    fn delete_device(&self, id: &str) -> Response {
        if let Err(error) = self.devices.remove(id) {
            return home_error(&error);
        }
        let outs = self.rules().forget_device(id);
        self.send(outs);
        Response::empty(StatusCode::NO_CONTENT)
    }

    fn presence(&self, id: &str, body: &[u8]) -> Response {
        let body: Value = serde_json::from_slice(body).unwrap_or_default();
        let app = body["app"].as_str().filter(|app| APPS.contains(app));
        let open = match &body["open"] {
            Value::Null => Some(None),
            Value::String(open) => Some(Some(open.clone())),
            _ => None,
        };
        let (Some(_), Some(active), Some(open)) = (app, body["active"].as_bool(), open) else {
            return Response::error(
                StatusCode::BAD_REQUEST,
                "bad_request",
                "Send {\"app\":\"phone\"|\"mac\",\"active\":true|false,\"open\":<conversation id>|null}",
            );
        };
        let (outs, others_active) = self.rules().presence(id, active, open);
        self.send(outs);
        Response::json(StatusCode::OK, json!({"others_active": others_active}))
    }

    async fn settings(&self) -> Response {
        let bots = match self.bots().await {
            Ok(bots) => bots,
            Err(error) => return gateway_error(error),
        };
        let rules = self.rules();
        let listed: BTreeMap<String, Switches> = bots
            .into_iter()
            .map(|bot| {
                let switches = rules.switches(&bot.profile);
                (bot.profile, switches)
            })
            .collect();
        Response::json(StatusCode::OK, json!({"bots": listed}))
    }

    async fn set_switches(&self, profile: &str, body: &[u8]) -> Response {
        let bad = || {
            Response::error(
                StatusCode::BAD_REQUEST,
                "bad_request",
                "Send {\"bot_chat\":true|false}, {\"sessions\":true|false} or both",
            )
        };
        let Ok(Value::Object(changes)) = serde_json::from_slice::<Value>(body) else {
            return bad();
        };
        let known = ["bot_chat", "sessions"];
        let sound = changes
            .iter()
            .all(|(k, v)| known.contains(&k.as_str()) && v.is_boolean());
        if changes.is_empty() || !sound {
            return bad();
        }
        let bots = match self.bots().await {
            Ok(bots) => bots,
            Err(error) => return gateway_error(error),
        };
        if !bots.iter().any(|bot| bot.profile == profile) {
            return Response::error(
                StatusCode::NOT_FOUND,
                "not_found",
                "The gateway has no bot with this profile: GET /v1/settings lists them",
            );
        }
        let mut switches = self.rules().switches(profile);
        if let Some(on) = changes.get("bot_chat").and_then(Value::as_bool) {
            switches.bot_chat = on;
        }
        if let Some(on) = changes.get("sessions").and_then(Value::as_bool) {
            switches.sessions = on;
        }
        let saved = {
            let mut settings = self.settings.lock().expect("settings");
            settings.insert(profile.to_string(), switches);
            self.home.save_settings(&settings)
        };
        if let Err(error) = saved {
            return home_error(&error);
        }
        self.rules().set_switches(profile, switches);
        Response::json(StatusCode::OK, json!(switches))
    }
}

fn gateway_error(error: ReadError) -> Response {
    let message = match error {
        ReadError::Unauthorized => {
            "The gateway refused the daemon's sign-in: run `ortzi-daemon sign-in` again"
        }
        ReadError::Busy => "The gateway takes no sign-in for a while: try again in a minute",
        _ => {
            "The daemon cannot read the gateway: check that it runs and the daemon's gateway address"
        }
    };
    Response::error(StatusCode::BAD_GATEWAY, "gateway", message)
}

fn home_error(error: &str) -> Response {
    log::error!("{error}");
    Response::error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "home",
        "The daemon could not write its home: see its log",
    )
}

/// Drains the queues: hooks one after another, messages one after another, and the clock.
pub async fn work<G: Gateway>(daemon: Arc<Daemon<G>>, mut queues: Queues, sender: Arc<Sender>) {
    let taking = daemon.clone();
    let hooks = tokio::spawn(async move {
        while let Some(heard) = queues.heard.recv().await {
            taking.take(heard).await;
        }
    });
    let sending = tokio::spawn(async move {
        while let Some(out) = queues.outs.recv().await {
            sender.deliver(&out).await;
        }
    });
    let ticking = tokio::spawn(async move {
        let mut every = tokio::time::interval(TICK);
        loop {
            every.tick().await;
            daemon.tick();
        }
    });
    let _ = tokio::join!(hooks, sending, ticking);
}
