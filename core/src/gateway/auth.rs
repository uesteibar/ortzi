//! Signing in with a username and a password: the gateway's native sign-in, walked without a
//! browser. The bearer that it gives is kept in memory only.

use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use reqwest::header::{CONTENT_TYPE, COOKIE, LOCATION, SET_COOKIE};
use reqwest::{RequestBuilder, Response, StatusCode, Url};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::sync::Mutex;
use uuid::Uuid;

use super::link::{LinkError, TIMEOUT};

const PROVIDERS_PATH: &str = "api/auth/providers";
const AUTHORIZE_PATH: &str = "auth/native/authorize";
const PASSWORD_PATH: &str = "auth/password-login";
const TOKEN_PATH: &str = "auth/native/token";
/// The gateway only takes a loopback address. Nothing has to listen there: the code is read from
/// the answer, and the address is not followed.
const REDIRECT_URI: &str = "http://127.0.0.1:1/callback";
pub(crate) const JSON: &str = "application/json";
/// How long no sign-in is tried after the gateway asked for that, or after it gave a bearer that
/// it did not take. The gateway counts the attempts of a minute.
const HOLD_OFF: Duration = Duration::from_secs(60);

#[derive(Deserialize)]
struct Providers {
    providers: Vec<Provider>,
}

#[derive(Deserialize)]
struct Provider {
    name: String,
    #[serde(default)]
    supports_password: bool,
}

#[derive(Deserialize)]
struct LoggedIn {
    /// The redirect address, with the code on it.
    next: String,
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
}

#[derive(Default)]
struct State {
    bearer: Option<String>,
    /// The username or the password was refused. Nothing is tried again: that could lock the
    /// account. A new core is how he asks for another try.
    refused: bool,
    held_until: Option<Instant>,
}

/// A username and a password, and the bearer that they gave. All calls to the gateway share it.
pub(crate) struct SignIn {
    username: String,
    password: String,
    client: reqwest::Client,
    state: Mutex<State>,
}

impl SignIn {
    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn new(username: &str, password: &str) -> Self {
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("an HTTP client");
        Self {
            username: username.to_string(),
            password: password.to_string(),
            client,
            state: Mutex::default(),
        }
    }

    /// The bearer for a call to the gateway at `base`, signing in if there is none.
    pub async fn bearer(&self, base: &Url) -> Result<String, LinkError> {
        // Held while signing in, so that calls that come meanwhile wait for the one sign-in.
        let mut state = self.state.lock().await;
        if state.refused {
            return Err(LinkError::Unauthorized);
        }
        if let Some(bearer) = &state.bearer {
            return Ok(bearer.clone());
        }
        if state.held_until.is_some_and(|until| Instant::now() < until) {
            return Err(LinkError::Busy);
        }
        match self.sign_in(base).await {
            Ok(bearer) => {
                state.bearer = Some(bearer.clone());
                Ok(bearer)
            }
            Err(error) => {
                state.refused = error == LinkError::Unauthorized;
                if error == LinkError::Busy {
                    state.held_until = Some(Instant::now() + HOLD_OFF);
                }
                Err(error)
            }
        }
    }

    /// The gateway did not take this bearer: the next call signs in again.
    pub async fn forget(&self, bearer: &str) {
        let mut state = self.state.lock().await;
        if state.bearer.as_deref() == Some(bearer) {
            state.bearer = None;
        }
    }

    /// The gateway did not take a bearer that it had just given. Another sign-in would not help.
    pub async fn hold_off(&self, bearer: &str) {
        self.forget(bearer).await;
        self.state.lock().await.held_until = Some(Instant::now() + HOLD_OFF);
    }

    async fn sign_in(&self, base: &Url) -> Result<String, LinkError> {
        let provider = self.provider(base).await?;

        let verifier = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let hash = ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes());
        let mut authorize = join(base, AUTHORIZE_PATH)?;
        authorize
            .query_pairs_mut()
            .append_pair("provider", &provider)
            .append_pair("code_challenge", &URL_SAFE_NO_PAD.encode(hash))
            .append_pair("code_challenge_method", "S256")
            .append_pair("redirect_uri", REDIRECT_URI);
        let cookies = cookies(&send(self.client.get(authorize)).await?)?;

        let body = json!({
            "provider": provider, "username": self.username, "password": self.password,
        });
        let request = self.post(base, PASSWORD_PATH, &body)?;
        let response = send(request.header(COOKIE, cookies)).await?;
        match response.status() {
            StatusCode::UNAUTHORIZED => return Err(LinkError::Unauthorized),
            StatusCode::TOO_MANY_REQUESTS => return Err(LinkError::Busy),
            _ => {}
        }
        let logged_in: LoggedIn = read(response).await?;
        let next = Url::parse(&logged_in.next).map_err(|_| LinkError::Failed)?;
        let code = next.query_pairs().find(|(name, _)| name == "code");
        let (_, code) = code.ok_or(LinkError::Failed)?;

        let body = json!({"code": code, "code_verifier": verifier});
        let response = send(self.post(base, TOKEN_PATH, &body)?).await?;
        let tokens: Tokens = read(response).await?;
        Ok(tokens.access_token)
    }

    /// The name of the gateway's way of signing in that takes a password.
    async fn provider(&self, base: &Url) -> Result<String, LinkError> {
        let response = send(self.client.get(join(base, PROVIDERS_PATH)?)).await?;
        match response.status() {
            StatusCode::BAD_REQUEST => return Err(LinkError::Address),
            // What the gateway answers when it has no way of signing in at all.
            StatusCode::SERVICE_UNAVAILABLE => return Err(LinkError::NoPassword),
            status if !status.is_success() => return Err(LinkError::Unreachable),
            _ => {}
        }
        let found: Providers = read(response).await?;
        let with_password = found.providers.into_iter().find(|p| p.supports_password);
        with_password.map(|p| p.name).ok_or(LinkError::NoPassword)
    }

    fn post(&self, base: &Url, path: &str, body: &Value) -> Result<RequestBuilder, LinkError> {
        let request = self.client.post(join(base, path)?);
        Ok(request.header(CONTENT_TYPE, JSON).body(body.to_string()))
    }
}

fn join(base: &Url, path: &str) -> Result<Url, LinkError> {
    base.join(path).map_err(|_| LinkError::Failed)
}

async fn send(request: RequestBuilder) -> Result<Response, LinkError> {
    request.send().await.map_err(|_| LinkError::Unreachable)
}

pub(crate) async fn read<T: DeserializeOwned>(response: Response) -> Result<T, LinkError> {
    serde_json::from_slice(body(response).await?.as_ref()).map_err(|_| LinkError::Failed)
}

/// The body of an answer that says yes.
pub(crate) async fn body(response: Response) -> Result<impl AsRef<[u8]>, LinkError> {
    if !response.status().is_success() {
        return Err(LinkError::Failed);
    }
    response.bytes().await.map_err(|_| LinkError::Failed)
}

/// What the gateway set to know this sign-in again, as a request gives it back.
fn cookies(response: &Response) -> Result<String, LinkError> {
    let set = response.headers().get_all(SET_COOKIE).iter();
    let pairs: Vec<&str> = set
        .filter_map(|value| value.to_str().ok()?.split(';').next())
        .collect();
    if !pairs.is_empty() {
        return Ok(pairs.join("; "));
    }
    // A gateway that has a public address sends a request for another name there.
    if response.headers().contains_key(LOCATION) {
        return Err(LinkError::Address);
    }
    Err(LinkError::Failed)
}
