//! Sends each message to every device as Web Push, in the order the rules gave them.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use ortzi_core::Clock;
use reqwest::StatusCode;
use reqwest::header::{AUTHORIZATION, CONTENT_ENCODING, CONTENT_TYPE};
use tokio::task::JoinSet;

use crate::home::{self, Device, Home};
use crate::rules::Out;
use crate::webpush::{self, Vapid};

/// What the relay keeps a message for, in seconds.
const TTL: &str = "86400";
const TRIES: u32 = 3;
const PATIENCE: Duration = Duration::from_secs(15);
/// The relay sits behind a proxy that refuses some default user agents: every call names this
/// daemon.
const USER_AGENT: &str = concat!("ortzi-daemon/", env!("CARGO_PKG_VERSION"));

/// The devices, kept in the home.
pub struct Devices {
    home: Home,
    list: Mutex<Vec<Device>>,
}

impl Devices {
    pub fn load(home: Home) -> Result<Self, String> {
        let list = Mutex::new(home.devices()?);
        Ok(Self { home, list })
    }

    pub fn all(&self) -> Vec<Device> {
        self.list.lock().expect("devices").clone()
    }

    /// Adds a device or replaces it, keeping when it was first added.
    pub fn upsert(&self, mut device: Device) -> Result<Device, String> {
        let mut list = self.list.lock().expect("devices");
        if let Some(known) = list.iter().find(|d| d.id == device.id) {
            device.created_at = known.created_at;
        }
        list.retain(|d| d.id != device.id);
        list.push(device.clone());
        self.home.save_devices(&list)?;
        Ok(device)
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        let mut list = self.list.lock().expect("devices");
        let before = list.len();
        list.retain(|d| d.id != id);
        if list.len() < before {
            self.home.save_devices(&list)?;
        }
        Ok(())
    }
}

/// How one device took a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    Sent,
    /// 404 or 410: the subscription is gone, and so is the device.
    Gone,
    Failed,
}

pub struct Sender {
    client: reqwest::Client,
    vapid: Vapid,
    subject: Option<String>,
    relay_origin: String,
    /// The wait before the second try; it doubles before the third.
    backoff: Duration,
    clock: Arc<dyn Clock>,
    devices: Arc<Devices>,
}

impl Sender {
    pub fn new(
        vapid: Vapid,
        subject: Option<String>,
        relay_origin: String,
        backoff: Duration,
        clock: Arc<dyn Clock>,
        devices: Arc<Devices>,
    ) -> Self {
        let client = reqwest::Client::builder()
            .no_proxy()
            .user_agent(USER_AGENT)
            .timeout(PATIENCE)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("an HTTP client");
        Self {
            client,
            vapid,
            subject,
            relay_origin,
            backoff,
            clock,
            devices,
        }
    }

    /// Sends one message to every device at once, and forgets the devices that are gone.
    pub async fn deliver(self: &Arc<Self>, out: &Out) -> Vec<(String, Delivery)> {
        let payload = Arc::new(out.payload());
        let urgency = out.urgency();
        let topic = webpush::topic(out.conversation());
        let mut sending = JoinSet::new();
        for device in self.devices.all() {
            let sender = self.clone();
            let (payload, topic) = (payload.clone(), topic.clone());
            sending.spawn(async move {
                let delivery = sender.send(&device, &payload, urgency, &topic).await;
                (device, delivery)
            });
        }
        let mut done = Vec::new();
        while let Some(Ok((device, delivery))) = sending.join_next().await {
            log::info!("push to {}: {delivery:?}", device.name);
            if delivery == Delivery::Gone
                && let Err(error) = self.devices.remove(&device.id)
            {
                log::warn!("the device was not forgotten: {error}");
            }
            done.push((device.id, delivery));
        }
        done
    }

    async fn send(&self, device: &Device, payload: &[u8], urgency: &str, topic: &str) -> Delivery {
        if home::origin(&device.endpoint).as_deref() != Some(self.relay_origin.as_str()) {
            return Delivery::Failed;
        }
        let keys = webpush::unb64(&device.p256dh).zip(webpush::unb64(&device.auth));
        let Some((p256dh, auth)) = keys else {
            return Delivery::Failed;
        };
        for attempt in 0..TRIES {
            if attempt > 0 {
                tokio::time::sleep(self.backoff * 2u32.pow(attempt - 1)).await;
            }
            let Ok(body) = webpush::encrypt(payload, &p256dh, &auth) else {
                return Delivery::Failed;
            };
            let now_s = (self.clock.now_ms() / 1000) as u64;
            let vapid = self
                .vapid
                .header(&self.relay_origin, now_s, self.subject.as_deref());
            let sent = self
                .client
                .post(&device.endpoint)
                .header("TTL", TTL)
                .header("Urgency", urgency)
                .header("Topic", topic)
                .header(AUTHORIZATION, vapid)
                .header(CONTENT_ENCODING, "aes128gcm")
                .header(CONTENT_TYPE, "application/octet-stream")
                .body(body)
                .send()
                .await;
            let status = match sent {
                Ok(response) => response.status(),
                Err(_) => continue,
            };
            match status {
                status if status.is_success() => return Delivery::Sent,
                StatusCode::NOT_FOUND | StatusCode::GONE => return Delivery::Gone,
                StatusCode::TOO_MANY_REQUESTS => continue,
                status if status.is_server_error() => continue,
                status => {
                    log::warn!("the relay refused a push: {status}");
                    return Delivery::Failed;
                }
            }
        }
        Delivery::Failed
    }
}
