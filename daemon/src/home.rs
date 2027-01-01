//! The daemon's home: its configuration, its sign-in, its VAPID key, the devices and the settings.
//! Every file that it writes is for its user alone (mode 600).

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::SocketAddr;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use reqwest::Url;
use serde::{Deserialize, Serialize};

use crate::rules::Switches;
use crate::webpush::{self, Vapid};

pub const CONFIG: &str = "config.toml";
const SIGN_IN: &str = "sign-in.json";
const VAPID_KEY: &str = "vapid.key";
const DEVICES: &str = "devices.json";
const SETTINGS: &str = "settings.json";
const PRIVATE: u32 = 0o600;

/// `config.toml`, which he writes.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The gateway's http or https address.
    pub gateway: String,
    /// Where the hooks come: a loopback address.
    pub hook_listen: SocketAddr,
    /// The secret of the `hooks.outbound` entries.
    pub hook_secret: String,
    /// Where the apps call: the address on the tailnet.
    pub app_listen: SocketAddr,
    /// The relay's origin. Only endpoints under it are taken.
    pub relay: String,
    /// The VAPID `sub`, such as `mailto:…`. Left out unless set.
    #[serde(default)]
    pub vapid_subject: Option<String>,
}

impl Config {
    /// The relay's origin, as the endpoints and the VAPID `aud` carry it.
    pub fn relay_origin(&self) -> Result<String, String> {
        origin(&self.relay).ok_or_else(|| "relay must be an http or https address".to_string())
    }
}

/// The origin of an http or https address.
pub fn origin(url: &str) -> Option<String> {
    let url = Url::parse(url).ok()?;
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return None;
    }
    Some(url.origin().ascii_serialization())
}

/// What signs the daemon in to the gateway again when its bearer ends.
#[derive(Serialize, Deserialize)]
pub struct SignIn {
    pub username: String,
    pub password: String,
}

/// A phone that gets pushes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
    pub name: String,
    /// Epoch milliseconds.
    pub created_at: i64,
}

#[derive(Default, Serialize, Deserialize)]
struct Devices {
    devices: Vec<Device>,
}

#[derive(Default, Serialize, Deserialize)]
struct Settings {
    bots: BTreeMap<String, Switches>,
}

#[derive(Debug, Clone)]
pub struct Home {
    dir: PathBuf,
}

impl Home {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// Reads `config.toml`. It holds the hook secret, so only its user may read it.
    pub fn config(&self) -> Result<Config, String> {
        let path = self.path(CONFIG);
        let shown = path.display();
        let meta = fs::metadata(&path)
            .map_err(|_| format!("No {shown}: write it first (docs/push.md)"))?;
        if meta.permissions().mode() & 0o077 != 0 {
            return Err(format!("{shown} holds the hook secret: chmod 600 it"));
        }
        let text = fs::read_to_string(&path).map_err(|e| format!("{shown}: {e}"))?;
        let config: Config = toml::from_str(&text).map_err(|e| format!("{shown}: {e}"))?;
        if !config.hook_listen.ip().is_loopback() {
            return Err(format!(
                "{shown}: hook_listen must be a loopback address such as 127.0.0.1:<port>"
            ));
        }
        if config.hook_secret.trim().len() < 16 {
            return Err(format!("{shown}: hook_secret needs 16 characters at least"));
        }
        if origin(&config.gateway).is_none() {
            return Err(format!("{shown}: gateway must be an http or https address"));
        }
        config.relay_origin().map_err(|e| format!("{shown}: {e}"))?;
        Ok(config)
    }

    pub fn sign_in(&self) -> Result<SignIn, String> {
        let path = self.path(SIGN_IN);
        let text = fs::read(&path)
            .map_err(|_| "Not signed in: run `ortzi-daemon sign-in` first".to_string())?;
        serde_json::from_slice(&text)
            .map_err(|_| format!("{} is not readable: sign in again", path.display()))
    }

    pub fn save_sign_in(&self, sign_in: &SignIn) -> Result<(), String> {
        let text = serde_json::to_vec(sign_in).expect("a sign-in is JSON");
        self.write(SIGN_IN, &text)
    }

    /// The VAPID key, made on the first start.
    pub fn vapid(&self) -> Result<Vapid, String> {
        let path = self.path(VAPID_KEY);
        match fs::read_to_string(&path) {
            Ok(text) => {
                let bytes = webpush::unb64(text.trim());
                bytes
                    .and_then(|b| Vapid::from_bytes(&b))
                    .ok_or_else(|| format!("{} holds no key", path.display()))
            }
            Err(_) => {
                let vapid = Vapid::new();
                self.write(VAPID_KEY, webpush::b64(&vapid.to_bytes()).as_bytes())?;
                Ok(vapid)
            }
        }
    }

    pub fn devices(&self) -> Result<Vec<Device>, String> {
        Ok(self.read::<Devices>(DEVICES)?.devices)
    }

    pub fn save_devices(&self, devices: &[Device]) -> Result<(), String> {
        let kept = Devices {
            devices: devices.to_vec(),
        };
        self.write(DEVICES, &serde_json::to_vec_pretty(&kept).expect("JSON"))
    }

    pub fn settings(&self) -> Result<BTreeMap<String, Switches>, String> {
        Ok(self.read::<Settings>(SETTINGS)?.bots)
    }

    pub fn save_settings(&self, bots: &BTreeMap<String, Switches>) -> Result<(), String> {
        let kept = Settings { bots: bots.clone() };
        self.write(SETTINGS, &serde_json::to_vec_pretty(&kept).expect("JSON"))
    }

    fn read<T: Default + for<'a> Deserialize<'a>>(&self, name: &str) -> Result<T, String> {
        let path = self.path(name);
        match fs::read(&path) {
            Ok(bytes) => {
                serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))
            }
            Err(_) => Ok(T::default()),
        }
    }

    /// Writes a file for its user alone, whole or not at all.
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", self.path(name).display());
        fs::create_dir_all(&self.dir).map_err(fail)?;
        let _ = fs::set_permissions(&self.dir, fs::Permissions::from_mode(0o700));
        let temporary = self.path(&format!(".{name}.new"));
        let _ = fs::remove_file(&temporary);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(PRIVATE)
            .open(&temporary)
            .map_err(fail)?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(fail)?;
        fs::rename(&temporary, self.path(name)).map_err(fail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> (Home, PathBuf) {
        let dir = std::env::temp_dir().join(format!("ortzi-daemon-home-{}", uuid::Uuid::new_v4()));
        (Home::new(dir.clone()), dir)
    }

    fn config(home: &Home, text: &str, mode: u32) {
        fs::create_dir_all(home.dir()).unwrap();
        fs::write(home.path(CONFIG), text).unwrap();
        fs::set_permissions(home.path(CONFIG), fs::Permissions::from_mode(mode)).unwrap();
    }

    const GOOD: &str = r#"
gateway = "http://127.0.0.1:8080"
hook_listen = "127.0.0.1:8643"
hook_secret = "a-made-up-secret-of-some-length"
app_listen = "127.0.0.1:8644"
relay = "https://relay.example/"
"#;

    #[test]
    fn the_config_is_read_only_when_it_is_private_and_sound() {
        let (home, dir) = home();
        assert!(home.config().unwrap_err().contains("write it first"));
        config(&home, GOOD, 0o644);
        assert!(home.config().unwrap_err().contains("chmod 600"));
        config(&home, GOOD, 0o600);
        let read = home.config().expect("a config");
        assert_eq!(read.relay_origin(), Ok("https://relay.example".to_string()));
        let open_hooks = GOOD.replace("127.0.0.1:8643", "0.0.0.0:8643");
        config(&home, &open_hooks, 0o600);
        assert!(home.config().unwrap_err().contains("loopback"));
        let short = GOOD.replace("a-made-up-secret-of-some-length", "short");
        config(&home, &short, 0o600);
        assert!(home.config().unwrap_err().contains("16 characters"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_it_writes_only_its_user_can_read_and_the_vapid_key_stays() {
        let (home, dir) = home();
        let sign_in = SignIn {
            username: "ortzi".to_string(),
            password: "made-up".to_string(),
        };
        home.save_sign_in(&sign_in).unwrap();
        let first = home.vapid().unwrap().public_key();
        assert_eq!(home.vapid().unwrap().public_key(), first);
        let device = Device {
            id: "4f1c2a8e-0000-4000-8000-000000000001".to_string(),
            endpoint: "https://relay.example/p/abc".to_string(),
            p256dh: "key".to_string(),
            auth: "auth".to_string(),
            name: "Pixel".to_string(),
            created_at: 1,
        };
        home.save_devices(std::slice::from_ref(&device)).unwrap();
        assert_eq!(home.devices().unwrap(), [device]);
        let mut bots = BTreeMap::new();
        bots.insert(
            "alpha".to_string(),
            Switches {
                bot_chat: false,
                sessions: true,
            },
        );
        home.save_settings(&bots).unwrap();
        assert_eq!(home.settings().unwrap(), bots);
        for name in [SIGN_IN, VAPID_KEY, DEVICES, SETTINGS] {
            let mode = fs::metadata(home.path(name)).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "{name}");
        }
        assert_eq!(home.sign_in().unwrap().username, "ortzi");
        fs::remove_dir_all(dir).unwrap();
    }
}
