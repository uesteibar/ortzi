//! What the app keeps between runs: the gateway address in its config folder, the session token
//! in the system keychain. The token never reaches a file, a log or an error message.

use std::fmt;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

const CONFIG_FILE: &str = "gateway.json";
const KEYCHAIN_SERVICE: &str = "com.uesteibar.ortzi";
const KEYCHAIN_ACCOUNT: &str = "session-token";

/// A session token. It does not show itself.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Token(***)")
    }
}

/// The keychain is not there, or would not answer. It says no more than that: a keychain's own
/// errors may quote the secret.
#[derive(Debug)]
pub struct NoKeychain;

/// Where the token goes.
pub trait Secrets: Send + Sync {
    fn read(&self) -> Result<Option<Token>, NoKeychain>;
    fn write(&self, token: &Token) -> Result<(), NoKeychain>;
    fn delete(&self) -> Result<(), NoKeychain>;
}

/// The macOS Keychain, or the Secret Service on Linux.
pub struct Keychain;

impl Keychain {
    fn entry() -> Result<keyring::Entry, NoKeychain> {
        keyring::Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT).map_err(|_| NoKeychain)
    }
}

impl Secrets for Keychain {
    fn read(&self) -> Result<Option<Token>, NoKeychain> {
        match Self::entry()?.get_password() {
            Ok(token) => Ok(Some(Token::new(token))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(NoKeychain),
        }
    }

    fn write(&self, token: &Token) -> Result<(), NoKeychain> {
        Self::entry()?
            .set_password(token.expose())
            .map_err(|_| NoKeychain)
    }

    fn delete(&self) -> Result<(), NoKeychain> {
        match Self::entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(NoKeychain),
        }
    }
}

/// The gateway as it was kept.
#[derive(Debug)]
pub struct Stored {
    pub address: String,
    /// None when there was no keychain to keep it in.
    pub token: Option<Token>,
}

#[derive(Serialize, Deserialize)]
struct Config {
    address: String,
}

struct Held {
    /// The token as this run knows it: the keychain is read once.
    token: Option<Token>,
    keychain: bool,
}

pub struct Vault {
    file: PathBuf,
    secrets: Box<dyn Secrets>,
    held: Mutex<Held>,
}

impl Vault {
    pub fn new(folder: PathBuf, secrets: Box<dyn Secrets>) -> Self {
        let held = match secrets.read() {
            Ok(token) => Held {
                token,
                keychain: true,
            },
            Err(NoKeychain) => Held {
                token: None,
                keychain: false,
            },
        };
        Self {
            file: folder.join(CONFIG_FILE),
            secrets,
            held: Mutex::new(held),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether a token outlasts this run.
    pub fn has_keychain(&self) -> bool {
        self.held().keychain
    }

    pub fn load(&self) -> Option<Stored> {
        let text = fs::read_to_string(&self.file).ok()?;
        let config: Config = serde_json::from_str(&text).ok()?;
        Some(Stored {
            address: config.address,
            token: self.held().token.clone(),
        })
    }

    pub fn save(&self, address: &str, token: Token) -> io::Result<()> {
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        let config = Config {
            address: address.to_string(),
        };
        fs::write(&self.file, serde_json::to_vec(&config)?)?;
        let mut held = self.held();
        held.keychain = self.secrets.write(&token).is_ok();
        held.token = Some(token);
        Ok(())
    }

    pub fn forget(&self) -> io::Result<()> {
        let mut held = self.held();
        held.token = None;
        // A keychain that will not answer keeps a token that nothing points to.
        let _ = self.secrets.delete();
        match fs::remove_file(&self.file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A keychain in memory. `None` stands for a machine without one.
    #[derive(Clone, Default)]
    pub struct Fake {
        pub kept: Option<Arc<Mutex<Option<Token>>>>,
    }

    impl Fake {
        pub fn working() -> Self {
            Self {
                kept: Some(Arc::default()),
            }
        }

        pub fn missing() -> Self {
            Self::default()
        }

        fn slot(&self) -> Result<MutexGuard<'_, Option<Token>>, NoKeychain> {
            Ok(self.kept.as_ref().ok_or(NoKeychain)?.lock().unwrap())
        }
    }

    impl Secrets for Fake {
        fn read(&self) -> Result<Option<Token>, NoKeychain> {
            Ok(self.slot()?.clone())
        }

        fn write(&self, token: &Token) -> Result<(), NoKeychain> {
            *self.slot()? = Some(token.clone());
            Ok(())
        }

        fn delete(&self) -> Result<(), NoKeychain> {
            *self.slot()? = None;
            Ok(())
        }
    }

    /// An empty folder of the test's own.
    pub fn folder() -> PathBuf {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let number = MADE.fetch_add(1, Ordering::Relaxed);
        let folder =
            std::env::temp_dir().join(format!("ortzi-test-{}-{number}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn written(folder: &Path) -> String {
        fs::read_dir(folder)
            .map(|entries| {
                entries
                    .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
                    .collect()
            })
            .unwrap_or_default()
    }

    const ADDRESS: &str = "http://gateway.test:9119";
    const SECRET: &str = "a-very-secret-token";

    #[test]
    fn the_next_run_has_the_gateway_and_no_file_has_the_token() {
        let (folder, keychain) = (folder(), Fake::working());
        let vault = Vault::new(folder.clone(), Box::new(keychain.clone()));
        vault.save(ADDRESS, Token::new(SECRET)).unwrap();

        let next = Vault::new(folder.clone(), Box::new(keychain));
        let stored = next.load().unwrap();
        assert_eq!(stored.address, ADDRESS);
        assert_eq!(stored.token, Some(Token::new(SECRET)));
        assert!(next.has_keychain());
        assert!(written(&folder).contains(ADDRESS));
        assert!(!written(&folder).contains(SECRET));
    }

    #[test]
    fn without_a_keychain_the_token_lasts_for_this_run_only() {
        let folder = folder();
        let vault = Vault::new(folder.clone(), Box::new(Fake::missing()));
        assert!(!vault.has_keychain());
        vault.save(ADDRESS, Token::new(SECRET)).unwrap();
        assert_eq!(vault.load().unwrap().token, Some(Token::new(SECRET)));
        assert!(!written(&folder).contains(SECRET));

        let next = Vault::new(folder, Box::new(Fake::missing()));
        let stored = next.load().unwrap();
        assert_eq!(stored.address, ADDRESS);
        assert_eq!(stored.token, None);
    }

    #[test]
    fn what_was_stored_does_not_show_the_token() {
        let vault = Vault::new(folder(), Box::new(Fake::working()));
        vault.save(ADDRESS, Token::new(SECRET)).unwrap();
        let shown = format!("{:?}", vault.load().unwrap());
        assert!(shown.contains(ADDRESS));
        assert!(!shown.contains(SECRET), "{shown}");
    }

    #[test]
    fn forgetting_removes_the_address_and_the_token() {
        let (folder, keychain) = (folder(), Fake::working());
        let vault = Vault::new(folder.clone(), Box::new(keychain.clone()));
        vault.save(ADDRESS, Token::new(SECRET)).unwrap();
        vault.forget().unwrap();
        assert!(vault.load().is_none());
        assert!(
            Vault::new(folder, Box::new(keychain.clone()))
                .load()
                .is_none()
        );
        assert_eq!(keychain.read().unwrap(), None);
    }
}
