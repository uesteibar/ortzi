//! The core behind the window: none yet, the demo, or a gateway. The app holds one at a time.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use ortzi_core::bridge::Call;
use ortzi_core::{
    ConnectionState, Conversation, ConversationPatch, CoreListener, OrtziCore, OrtziError, Push,
    Roster,
};
use serde::Serialize;
use serde_json::Value;

use crate::vault::{Stored, Token, Vault};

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
    /// Whether a token outlasts this run.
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
            ConnectionState::Connecting if started.elapsed() >= patience => {
                return Err(message().unwrap_or_else(|| UNREACHABLE.to_string()));
            }
            ConnectionState::Connecting => thread::sleep(POLL),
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
            token: Some(token),
        }) = self.vault.load()
        else {
            return;
        };
        let (number, listener) = self.listener();
        let Ok(core) = OrtziCore::gateway(listener, address.clone(), token.expose().to_string())
        else {
            return;
        };
        let open = Open {
            core: Some(core),
            mode: Mode::Gateway,
            address: Some(address),
        };
        self.adopt(number, open);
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
    pub fn connect(&self, address: &str, token: Token) -> Result<(), String> {
        let address = address.trim().to_string();
        let token = Token::new(token.expose().trim());
        let (number, listener) = self.listener();
        let core = OrtziCore::gateway(listener, address.clone(), token.expose().to_string())
            .map_err(|error| match error {
                OrtziError::Invalid { reason } | OrtziError::Refused { reason } => reason,
                OrtziError::NotFound { .. } => UNREACHABLE.to_string(),
            })?;
        settle(&core, PATIENCE)?;
        self.vault
            .save(&address, token)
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

    /// One call of `docs/seam.md`, as the dev bridge runs it.
    pub fn call(&self, request: &Value) -> Result<Value, OrtziError> {
        let call = Call::parse(request)?;
        // Not under the lock: the core calls its listener on this thread.
        let Some(core) = self.core() else {
            return Err(OrtziError::Refused {
                reason: NOT_CONNECTED.to_string(),
            });
        };
        call.run(&core)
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
            session.call(&roster_call()),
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
        let failed = session.connect("http://127.0.0.1:1", Token::new(SECRET));
        assert_eq!(failed, Err("The gateway cannot be reached".to_string()));
        assert_eq!(session.status().mode, Mode::Connect);
        assert!(Vault::new(folder, Box::new(keychain)).load().is_none());
    }

    #[test]
    fn a_refused_token_shows_the_cores_message() {
        let session = session(folder(), Fake::working());
        let failed = session.connect(&refusing_gateway(), Token::new(SECRET));
        assert_eq!(failed, Err("The gateway refused the token".to_string()));
    }

    #[test]
    fn a_bad_address_shows_the_cores_message() {
        let session = session(folder(), Fake::working());
        let failed = session.connect("gateway", Token::new(SECRET)).unwrap_err();
        assert!(failed.contains("http or https address"), "{failed}");
    }

    #[test]
    fn a_kept_gateway_opens_at_once_and_leaving_forgets_it() {
        let (folder, keychain) = (folder(), Fake::working());
        let address = "http://127.0.0.1:1";
        Vault::new(folder.clone(), Box::new(keychain.clone()))
            .save(address, Token::new(SECRET))
            .unwrap();

        let session = session(folder.clone(), keychain.clone());
        session.resume();
        let status = session.status();
        assert_eq!(status.mode, Mode::Gateway);
        assert_eq!(status.address.as_deref(), Some(address));
        assert!(session.call(&roster_call()).is_ok());

        session.disconnect().unwrap();
        assert_eq!(session.status().mode, Mode::Connect);
        assert_eq!(session.status().address, None);
        assert!(Vault::new(folder, Box::new(keychain)).load().is_none());
    }

    /// What the app does with a real gateway, with a fake keychain: never the machine's own.
    #[test]
    #[ignore = "needs a rig: just desktop-rig-e2e"]
    fn a_rig_gateway_connects_and_opens_again_on_the_next_run() {
        let variable = |name: &str| std::env::var(name).expect("run this with desktop-rig-e2e");
        let (address, token) = (variable("ORTZI_GATEWAY"), variable("ORTZI_TOKEN"));
        let (folder, keychain) = (folder(), Fake::working());

        let first = session(folder.clone(), keychain.clone());
        first.connect(&address, Token::new(&token)).unwrap();
        assert_eq!(first.status().mode, Mode::Gateway);
        let roster = first.call(&roster_call()).unwrap();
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
        drop(first);

        let next = session(folder, keychain);
        next.resume();
        assert_eq!(next.status().mode, Mode::Gateway);
        assert_eq!(next.status().address.as_deref(), Some(address.as_str()));
        settle(&next.core().unwrap(), PATIENCE).unwrap();
    }

    #[test]
    fn leaving_the_demo_keeps_the_address() {
        // Without a keychain a later run has the address, and asks for the token again.
        let folder = folder();
        let address = "http://127.0.0.1:1";
        Vault::new(folder.clone(), Box::new(Fake::missing()))
            .save(address, Token::new(SECRET))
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
