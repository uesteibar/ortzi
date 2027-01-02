//! The core behind the window: none yet, the demo, or a gateway. The app holds one at a time.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use ortzi_core::bridge::{Begun, Call};
use ortzi_core::{
    ConnectionState, Conversation, ConversationPatch, CoreListener, FoundMessages, ModelPrefs,
    Notice, OrtziCore, OrtziError, Push, Roster,
};
use serde::Serialize;
use serde_json::Value;

use crate::vault::{Secret, SignIn, Stored, Vault};

/// Where the pushes of the core go.
pub type Emit = Arc<dyn Fn(Push) + Send + Sync>;

const NOT_CONNECTED: &str = "Not connected";
const UNREACHABLE: &str = "The gateway cannot be reached";
const NOT_KEPT: &str = "The gateway address could not be saved";
const NOT_FORGOTTEN: &str = "The gateway address could not be removed";

/// How long Connect waits for a gateway that does not say no.
const PATIENCE: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Nothing to show: the Connect screen.
    #[default]
    Connect,
    Demo,
    Gateway,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub mode: Mode,
    /// The gateway in use, or the one that was kept.
    pub address: Option<String>,
    /// Whether a sign-in outlasts this run.
    pub keychain: bool,
}

/// The listener of one core. Only the pushes of the core in front reach the window.
struct Listener {
    number: u64,
    front: Arc<AtomicU64>,
    emit: Emit,
}

impl Listener {
    fn push(&self, push: Push) {
        if self.front.load(Ordering::Acquire) == self.number {
            (self.emit)(push);
        }
    }
}

impl CoreListener for Listener {
    fn roster_changed(&self, roster: Roster) {
        self.push(Push::Roster(roster));
    }

    fn conversation_opened(&self, conversation: Conversation) {
        self.push(Push::Conversation(conversation));
    }

    fn conversation_changed(&self, patch: ConversationPatch) {
        self.push(Push::Patch(patch));
    }

    fn model_prefs_changed(&self, prefs: ModelPrefs) {
        self.push(Push::ModelPrefsChanged(prefs));
    }

    fn messages_found(&self, found: FoundMessages) {
        self.push(Push::MessagesFound(found));
    }

    fn notice_changed(&self, notice: Notice) {
        self.push(Push::Notice(notice));
    }
}

/// A core on a gateway, with either sign-in. It keeps its roster in `folder`.
fn start(
    listener: Arc<Listener>,
    address: &str,
    sign_in: &SignIn,
    folder: Option<String>,
) -> Result<Arc<OrtziCore>, OrtziError> {
    let address = address.to_string();
    match sign_in {
        SignIn::Token(token) => {
            OrtziCore::gateway(listener, address, token.expose().to_string(), folder)
        }
        SignIn::Password { username, password } => OrtziCore::gateway_with_password(
            listener,
            address,
            username.expose().to_string(),
            password.expose().to_string(),
            folder,
        ),
    }
}

/// What was typed, without the blanks that a paste brings. A password is taken as it is.
fn trimmed(sign_in: SignIn) -> SignIn {
    match sign_in {
        SignIn::Token(token) => SignIn::token(token.expose().trim()),
        SignIn::Password { username, password } => SignIn::Password {
            username: Secret::new(username.expose().trim()),
            password,
        },
    }
}

/// Until the core says whether it has the gateway.
fn settle(core: &OrtziCore, patience: Duration) -> Result<(), String> {
    let started = Instant::now();
    loop {
        let Some(connection) = core.roster().connection else {
            return Ok(());
        };
        let message = || connection.message.clone();
        match connection.state {
            ConnectionState::Online => return Ok(()),
            ConnectionState::Offline => {
                return Err(message().unwrap_or_else(|| UNREACHABLE.to_string()));
            }
            ConnectionState::Connecting | ConnectionState::Returning => {
                if started.elapsed() >= patience {
                    return Err(message().unwrap_or_else(|| UNREACHABLE.to_string()));
                }
                thread::sleep(POLL);
            }
        }
    }
}

#[derive(Default)]
struct Open {
    core: Option<Arc<OrtziCore>>,
    mode: Mode,
    address: Option<String>,
}

pub struct Session {
    vault: Vault,
    emit: Emit,
    made: AtomicU64,
    front: Arc<AtomicU64>,
    open: Mutex<Open>,
}

impl Session {
    pub fn new(vault: Vault, emit: Emit) -> Self {
        let open = Open {
            address: vault.load().map(|stored| stored.address),
            ..Open::default()
        };
        Self {
            vault,
            emit,
            made: AtomicU64::new(0),
            front: Arc::new(AtomicU64::new(0)),
            open: Mutex::new(open),
        }
    }

    fn open(&self) -> MutexGuard<'_, Open> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn listener(&self) -> (u64, Arc<Listener>) {
        let number = self.made.fetch_add(1, Ordering::Relaxed) + 1;
        let listener = Listener {
            number,
            front: self.front.clone(),
            emit: self.emit.clone(),
        };
        (number, Arc::new(listener))
    }

    /// Puts a core in front. The one before it ends here.
    fn adopt(&self, number: u64, open: Open) {
        self.front.store(number, Ordering::Release);
        let before = std::mem::replace(&mut *self.open(), open);
        drop(before);
    }

    /// Opens the gateway that was kept, without waiting for it to answer.
    pub fn resume(&self) {
        let Some(Stored {
            address,
            sign_in: Some(sign_in),
        }) = self.vault.load()
        else {
            return;
        };
        let (number, listener) = self.listener();
        let Ok(core) = start(listener, &address, &sign_in, self.vault.folder()) else {
            return;
        };
        let open = Open {
            core: Some(core),
            mode: Mode::Gateway,
            address: Some(address),
        };
        self.adopt(number, open);
    }

    /// The app quits: its process ends and drops nothing.
    pub fn quit(&self) {
        if let Some(core) = self.core() {
            core.finish();
        }
    }

    pub fn status(&self) -> Status {
        let open = self.open();
        Status {
            mode: open.mode,
            address: open.address.clone(),
            keychain: self.vault.has_keychain(),
        }
    }

    /// Connects, and keeps the gateway only when it answers. The error is fit to show.
    pub fn connect(&self, address: &str, sign_in: SignIn) -> Result<(), String> {
        let address = address.trim().to_string();
        let sign_in = trimmed(sign_in);
        let (number, listener) = self.listener();
        let folder = self.vault.folder();
        let core = start(listener, &address, &sign_in, folder).map_err(|error| match error {
            OrtziError::Invalid { reason } | OrtziError::Refused { reason } => reason,
            OrtziError::NotFound { .. } => UNREACHABLE.to_string(),
        })?;
        settle(&core, PATIENCE)?;
        self.vault
            .save(&address, sign_in)
            .map_err(|_| NOT_KEPT.to_string())?;
        let open = Open {
            core: Some(core),
            mode: Mode::Gateway,
            address: Some(address),
        };
        self.adopt(number, open);
        Ok(())
    }

    pub fn demo(&self) {
        let (number, listener) = self.listener();
        let open = Open {
            core: Some(OrtziCore::fixture(listener)),
            mode: Mode::Demo,
            address: self.open().address.clone(),
        };
        self.adopt(number, open);
    }

    /// Ends the session. Leaving a gateway forgets it.
    pub fn disconnect(&self) -> Result<(), String> {
        let (mode, kept) = {
            let open = self.open();
            (open.mode, open.address.clone())
        };
        let address = if mode == Mode::Gateway {
            self.vault.forget().map_err(|_| NOT_FORGOTTEN.to_string())?;
            if let Some(core) = self.core() {
                core.forget_roster();
            }
            None
        } else {
            kept
        };
        let open = Open {
            address,
            ..Open::default()
        };
        self.adopt(0, open);
        Ok(())
    }

    /// The core in front.
    pub(crate) fn core(&self) -> Option<Arc<OrtziCore>> {
        self.open().core.clone()
    }

    /// One call of `docs/seam.md`, which the core takes at once. See `Call::begin`.
    pub fn take(&self, request: &Value) -> Begun {
        let call = match Call::parse(request) {
            Ok(call) => call,
            Err(error) => return Begun::Done(Err(error)),
        };
        // Not under the lock: the core calls its listener on this thread.
        let Some(core) = self.core() else {
            return Begun::Done(Err(OrtziError::Refused {
                reason: NOT_CONNECTED.to_string(),
            }));
        };
        call.begin(&core)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::tests::{Fake, folder};
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::path::PathBuf;

    const SECRET: &str = "a-very-secret-token";

    fn session(folder: PathBuf, keychain: Fake) -> Session {
        Session::new(Vault::new(folder, Box::new(keychain)), Arc::new(|_| {}))
    }

    fn roster_call() -> Value {
        json!({"method": "roster", "params": {}})
    }

    /// A gateway that answers every request with "401 Unauthorized".
    fn refusing_gateway() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let _ = stream.read(&mut [0; 4096]);
                let _ = stream.write_all(
                    b"HTTP/1.1 401 Unauthorized\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
                );
            }
        });
        address
    }

    #[test]
    fn a_first_run_has_nothing_to_show() {
        let session = session(folder(), Fake::working());
        session.resume();
        assert_eq!(session.status().mode, Mode::Connect);
        assert_eq!(
            session.take(&roster_call()).finish(),
            Err(OrtziError::Refused {
                reason: NOT_CONNECTED.to_string()
            })
        );
    }

    #[test]
    fn a_gateway_that_does_not_answer_is_not_kept() {
        let (folder, keychain) = (folder(), Fake::working());
        let session = session(folder.clone(), keychain.clone());
        // Nothing listens on port 1.
        let failed = session.connect("http://127.0.0.1:1", SignIn::token(SECRET));
        assert_eq!(failed, Err("The gateway cannot be reached".to_string()));
        assert_eq!(session.status().mode, Mode::Connect);
        assert!(Vault::new(folder, Box::new(keychain)).load().is_none());
    }

    #[test]
    fn a_password_that_does_not_sign_in_is_not_kept() {
        let (folder, keychain) = (folder(), Fake::working());
        let session = session(folder.clone(), keychain.clone());
        let failed = session.connect("http://127.0.0.1:1", SignIn::password("ada", SECRET));
        assert!(failed.is_err());
        assert_eq!(session.status().mode, Mode::Connect);
        assert!(Vault::new(folder, Box::new(keychain)).load().is_none());
    }

    #[test]
    fn a_refused_token_shows_the_cores_message() {
        let session = session(folder(), Fake::working());
        let failed = session.connect(&refusing_gateway(), SignIn::token(SECRET));
        assert_eq!(failed, Err("The gateway refused the token".to_string()));
    }

    #[test]
    fn a_bad_address_shows_the_cores_message() {
        let session = session(folder(), Fake::working());
        let failed = session
            .connect("gateway", SignIn::token(SECRET))
            .unwrap_err();
        assert!(failed.contains("http or https address"), "{failed}");
    }

    #[test]
    fn a_kept_gateway_opens_at_once_and_leaving_forgets_it() {
        let (folder, keychain) = (folder(), Fake::working());
        let address = "http://127.0.0.1:1";
        Vault::new(folder.clone(), Box::new(keychain.clone()))
            .save(address, SignIn::token(SECRET))
            .unwrap();

        let session = session(folder.clone(), keychain.clone());
        session.resume();
        let status = session.status();
        assert_eq!(status.mode, Mode::Gateway);
        assert_eq!(status.address.as_deref(), Some(address));
        assert!(session.take(&roster_call()).finish().is_ok());

        session.disconnect().unwrap();
        assert_eq!(session.status().mode, Mode::Connect);
        assert_eq!(session.status().address, None);
        assert!(Vault::new(folder, Box::new(keychain)).load().is_none());
    }

    #[test]
    fn disconnect_deletes_what_was_kept_of_the_roster() {
        let (folder, keychain) = (folder(), Fake::working());
        let address = "http://127.0.0.1:1";
        Vault::new(folder.clone(), Box::new(keychain.clone()))
            .save(address, SignIn::token(SECRET))
            .unwrap();
        let session = session(folder.clone(), keychain);
        session.resume();
        // As a run before this one leaves it.
        let kept = folder.join("roster.json");
        std::fs::write(&kept, "{}").unwrap();

        session.disconnect().unwrap();

        assert!(!kept.exists());
    }

    /// What the app does with a real gateway, with a fake keychain: never the machine's own.
    #[test]
    #[ignore = "needs a rig: just desktop-rig-e2e"]
    fn a_rig_gateway_connects_and_opens_again_on_the_next_run() {
        let variable = |name: &str| std::env::var(name).expect("run this with desktop-rig-e2e");
        let (address, token) = (variable("ORTZI_GATEWAY"), variable("ORTZI_TOKEN"));
        connects_and_opens_again(&address, SignIn::token(token));
    }

    #[test]
    #[ignore = "needs a gateway that takes a password: ORTZI_GATEWAY, ORTZI_USER, ORTZI_PASSWORD"]
    fn a_rig_gateway_takes_a_password_also_on_the_next_run() {
        let variable = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
        let sign_in = SignIn::password(variable("ORTZI_USER"), variable("ORTZI_PASSWORD"));
        connects_and_opens_again(&variable("ORTZI_GATEWAY"), sign_in);
    }

    fn connects_and_opens_again(address: &str, sign_in: SignIn) {
        let (folder, keychain) = (folder(), Fake::working());

        let first = session(folder.clone(), keychain.clone());
        first.connect(address, sign_in).unwrap();
        assert_eq!(first.status().mode, Mode::Gateway);
        // A connect ends at the first roster. What is kept is the whole one.
        first.core().unwrap().wait_online(PATIENCE).unwrap();
        let roster = first.take(&roster_call()).finish().unwrap();
        for bot in ["alpha", "beta", "default"] {
            assert!(
                roster["bots"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|b| b["id"] == bot),
                "no bot {bot}"
            );
        }
        first.quit();
        drop(first);

        let next = session(folder.clone(), keychain);
        next.resume();
        assert_eq!(next.status().mode, Mode::Gateway);
        assert_eq!(next.status().address.as_deref(), Some(address));
        let at_once = next.core().unwrap().roster();
        let state = at_once.connection.map(|connection| connection.state);
        assert_eq!(state, Some(ConnectionState::Returning));
        assert_eq!(at_once.bots.len(), roster["bots"].as_array().unwrap().len());
        settle(&next.core().unwrap(), PATIENCE).unwrap();

        next.disconnect().unwrap();
        assert!(!folder.join("roster.json").exists());
    }

    #[test]
    fn leaving_the_demo_keeps_the_address() {
        // Without a keychain a later run has the address, and asks for the sign-in again.
        let folder = folder();
        let address = "http://127.0.0.1:1";
        Vault::new(folder.clone(), Box::new(Fake::missing()))
            .save(address, SignIn::token(SECRET))
            .unwrap();

        let session = session(folder, Fake::missing());
        session.resume();
        assert_eq!(session.status().mode, Mode::Connect);
        assert_eq!(session.status().address.as_deref(), Some(address));
        assert!(!session.status().keychain);

        session.demo();
        assert_eq!(session.status().mode, Mode::Demo);
        session.disconnect().unwrap();
        assert_eq!(session.status().address.as_deref(), Some(address));
    }
}
