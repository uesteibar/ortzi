//! The gateway as a service next to it reads it: signed in with a password of its own, it asks for
//! the bots, the title of a conversation and the last reply in it, and whether a token is taken.
//! No state of a conversation is kept here: that is the apps' part.

use std::sync::Arc;

use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::json;
use tokio::sync::Mutex;

use super::auth::SignIn;
use super::link::{self, Address, Credential, LinkError, Rest, Rpc};
use super::session::{BOT_CHAT, UNTITLED, listed_line};
use super::wire::{Method, Profiles, Transcript};
use super::{face, silent};

const ASSISTANT: &str = "assistant";
/// The rows read back for the last reply: the turn's tool rows come after its text.
const REPLY_ROWS: u32 = 20;
/// One small authenticated call: what tells whether a token is taken.
const PROBE_PATH: &str = "api/profiles/sessions?limit=1";

/// Why a read failed. It never carries the address or a credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    /// The address is no http or https address.
    Address,
    Unreachable,
    /// The username or the password is not taken.
    Unauthorized,
    /// The gateway has no sign-in with a password.
    NoPassword,
    /// The gateway takes no sign-in for a while.
    Busy,
    /// The gateway answered with something else than asked for.
    Failed,
}

impl From<LinkError> for ReadError {
    fn from(error: LinkError) -> Self {
        match error {
            LinkError::Unreachable | LinkError::Starting | LinkError::Unanswered => {
                ReadError::Unreachable
            }
            LinkError::Unauthorized => ReadError::Unauthorized,
            LinkError::NoPassword => ReadError::NoPassword,
            LinkError::Busy => ReadError::Busy,
            LinkError::Address => ReadError::Address,
            LinkError::Failed | LinkError::Refused(_) | LinkError::Moved { .. } => {
                ReadError::Failed
            }
        }
    }
}

/// A bot as the apps name it, and the id of its bot chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bot {
    pub profile: String,
    pub name: String,
    /// The conversation id of its bot chat, as the apps know it.
    pub chat: Option<String>,
    /// The session that carries the bot chat on after a compression.
    pub chat_resolved: Option<String>,
}

impl Bot {
    /// Whether a session id is this bot's chat, before or after a compression.
    pub fn owns_chat(&self, session_id: &str) -> bool {
        self.chat.as_deref() == Some(session_id)
            || self.chat_resolved.as_deref() == Some(session_id)
    }
}

#[derive(Deserialize)]
struct StoredTitle {
    title: Option<String>,
    preview: Option<String>,
}

/// Reads one gateway, signed in with a username and a password. Cheap to share.
pub struct Reader {
    rest: Rest,
    sign_in: Arc<SignIn>,
    rpc: Mutex<Option<Rpc>>,
}

impl Reader {
    /// `None` when the address is no http or https address.
    pub fn with_password(url: &str, username: &str, password: &str) -> Option<Self> {
        let sign_in = Arc::new(SignIn::new(username, password));
        let address = Address::parse(url, Credential::Password(sign_in.clone()))?;
        Some(Self {
            rest: Rest::new(address),
            sign_in,
            rpc: Mutex::default(),
        })
    }

    /// Signs in once, or says why it cannot.
    pub async fn sign_in(&self) -> Result<(), ReadError> {
        let base = self.rest.address().base();
        self.sign_in
            .bearer(base)
            .await
            .map(drop)
            .map_err(Into::into)
    }

    /// Every bot of the gateway.
    pub async fn bots(&self) -> Result<Vec<Bot>, ReadError> {
        let listed: Profiles = self.call(Method::Profiles, json!({})).await?;
        let bots = listed.profiles.into_iter().map(|profile| {
            let name = face::name(
                &profile.name,
                profile.display_name.as_deref(),
                profile.ui_meta.as_ref(),
            );
            let chat = profile.canonical_session;
            Bot {
                name,
                chat: chat.as_ref().map(|c| c.id.clone()),
                chat_resolved: chat.and_then(|c| c.resolved_id),
                profile: profile.name,
            }
        });
        Ok(bots.collect())
    }

    /// The title of a session as the apps list it. A bot chat has none of its own.
    pub async fn title(&self, profile: &str, session_id: &str) -> Result<String, ReadError> {
        let path = format!("api/sessions/{session_id}?profile={profile}");
        let stored: StoredTitle = self.rest.get(&path).await?;
        let lines = [stored.title, stored.preview].into_iter().flatten();
        let title = lines.map(|t| listed_line(Some(&t))).find(|t| !t.is_empty());
        Ok(title.unwrap_or_else(|| UNTITLED.to_string()))
    }

    /// What the apps call a bot chat.
    pub fn bot_chat_title() -> &'static str {
        BOT_CHAT
    }

    /// The first line of the newest reply in a session. `None` when there is none, or when it is
    /// the gateway's marker for nothing to say.
    pub async fn last_reply(
        &self,
        profile: &str,
        session_id: &str,
    ) -> Result<Option<String>, ReadError> {
        let params = json!({
            "profile": profile, "session_id": session_id, "limit": REPLY_ROWS, "order": "latest",
        });
        let page: Transcript = self.call(Method::Transcript, params).await?;
        let last = page.rows.into_iter().rev().find(|row| {
            row.role == ASSISTANT && row.text.as_deref().is_some_and(|t| !t.trim().is_empty())
        });
        let text = last
            .and_then(|row| row.text)
            .filter(|t| !silent::is_silent(t));
        Ok(text
            .map(|t| listed_line(Some(&t)))
            .filter(|t| !t.is_empty()))
    }

    /// A call over the socket, which is opened when there is none. A socket that was lost is
    /// opened again once.
    async fn call<T: serde::de::DeserializeOwned>(
        &self,
        method: Method,
        params: serde_json::Value,
    ) -> Result<T, ReadError> {
        let mut held = self.rpc.lock().await;
        for _ in 0..2 {
            let rpc = match held.as_ref() {
                Some(rpc) => rpc.clone(),
                None => {
                    let rpc = link::connect(&self.rest, |_| true).await?;
                    held.insert(rpc).clone()
                }
            };
            match rpc.call(method, params.clone()).await {
                Err(LinkError::Unreachable) => {
                    rpc.close();
                    *held = None;
                }
                answer => return answer.map_err(Into::into),
            }
        }
        Err(ReadError::Unreachable)
    }
}

/// Whether the gateway at `url` takes `token` as a bearer: one authenticated call. An app gives
/// the token that it signed in with.
pub async fn token_works(url: &str, token: &str) -> Result<bool, ReadError> {
    let address = Address::parse(url, Credential::Token(token.to_string()));
    let rest = Rest::new(address.ok_or(ReadError::Address)?);
    let status = rest.status(PROBE_PATH).await?;
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Ok(false),
        status if status.is_success() => Ok(true),
        _ => Err(ReadError::Failed),
    }
}
