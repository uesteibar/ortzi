//! A TCP relay between a core and the rig: it cuts the connection as a network does, it can send
//! the gateway a `Host` header that it does not allow, and it can lose the gateway's answer to a
//! message.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

pub struct Relay {
    address: SocketAddr,
    up: watch::Sender<bool>,
    losses: Arc<Losses>,
}

/// What the gateway says that is not passed on.
#[derive(Default)]
struct Losses {
    /// How many of the next answers to a message.
    answers: AtomicUsize,
    /// Whether the next of those takes everything after it too.
    deafen: AtomicBool,
    /// Nothing that the gateway says arrives.
    deaf: AtomicBool,
}

impl Relay {
    /// Relays to the gateway at `url`, an `http` address. With `host`, the first request of each
    /// connection names it in place of the address that was asked.
    pub async fn start(url: &str, host: Option<&'static str>) -> Self {
        let target = url.trim_start_matches("http://").trim_end_matches('/');
        let target = target.to_string();
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let address = listener.local_addr().expect("an address");
        let (up, watched) = watch::channel(true);
        let losses = Arc::new(Losses::default());
        let losing = losses.clone();
        tokio::spawn(async move {
            while let Ok((near, _)) = listener.accept().await {
                let mut watched = watched.clone();
                if !*watched.borrow_and_update() {
                    continue;
                }
                let (target, losing) = (target.clone(), losing.clone());
                tokio::spawn(async move {
                    tokio::select! {
                        _ = pass(near, target, host, &losing) => {}
                        _ = watched.changed() => {}
                    }
                });
            }
        });
        Self {
            address,
            up,
            losses,
        }
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    /// Drops every connection, and takes no new one until `restore`.
    pub fn cut(&self) {
        self.up.send_replace(false);
    }

    pub fn restore(&self) {
        self.up.send_replace(true);
    }

    /// The gateway takes the next message, and its answer does not arrive.
    pub fn lose_the_next_answer(&self) {
        self.losses.answers.fetch_add(1, Ordering::SeqCst);
    }

    /// As `lose_the_next_answer`, and nothing that the gateway says after it arrives either,
    /// until `hear`.
    pub fn go_deaf_at_the_next_answer(&self) {
        self.losses.deafen.store(true, Ordering::SeqCst);
        self.lose_the_next_answer();
    }

    pub fn hear(&self) {
        self.losses.deaf.store(false, Ordering::SeqCst);
    }

    /// Whether an answer that was to be lost has not come yet.
    pub fn still_to_lose(&self) -> bool {
        self.losses.answers.load(Ordering::SeqCst) > 0
    }
}

async fn pass(
    mut near: TcpStream,
    target: String,
    host: Option<&str>,
    losses: &Losses,
) -> std::io::Result<()> {
    let mut far = TcpStream::connect(target).await?;
    if let Some(host) = host {
        let mut head = Vec::new();
        let mut part = [0; 4096];
        while !head.windows(4).any(|w| w == b"\r\n\r\n") {
            let read = near.read(&mut part).await?;
            if read == 0 {
                return Ok(());
            }
            head.extend_from_slice(&part[..read]);
        }
        far.write_all(&with_host(&head, host)).await?;
    }
    let (mut near_read, mut near_write) = near.split();
    let (mut far_read, mut far_write) = far.split();
    let sent = tokio::io::copy(&mut near_read, &mut far_write);
    let received = frames(&mut far_read, &mut near_write, losses);
    tokio::try_join!(sent, received)?;
    Ok(())
}

/// Passes on what the gateway says, WebSocket frame by frame, so that one can be left out.
/// The gateway's frames are plain text: neither masked nor compressed.
async fn frames(
    from: &mut (impl AsyncReadExt + Unpin),
    to: &mut (impl AsyncWriteExt + Unpin),
    losses: &Losses,
) -> std::io::Result<()> {
    let mut held = Vec::new();
    let mut part = [0; 16 * 1024];
    let mut upgraded = false;
    loop {
        let read = from.read(&mut part).await?;
        if read == 0 {
            // A plain HTTP answer ends here, whatever was held of it.
            to.write_all(&held).await?;
            return to.shutdown().await;
        }
        held.extend_from_slice(&part[..read]);
        if !upgraded {
            if !held.starts_with(b"HTTP/1.1 101") {
                to.write_all(&held).await?;
                held.clear();
                tokio::io::copy(from, to).await?;
                return to.shutdown().await;
            }
            let Some(end) = held.windows(4).position(|w| w == b"\r\n\r\n") else {
                continue;
            };
            to.write_all(&held[..end + 4]).await?;
            held.drain(..end + 4);
            upgraded = true;
        }
        while let Some((start, end)) = frame(&held) {
            if !losses.takes(held[0] & 0x0f, &held[start..end]) {
                to.write_all(&held[..end]).await?;
            }
            held.drain(..end);
        }
    }
}

impl Losses {
    /// Whether this frame is lost. Only text frames are: pings and the close of a socket pass.
    fn takes(&self, opcode: u8, payload: &[u8]) -> bool {
        const TEXT: u8 = 1;
        if opcode != TEXT {
            return false;
        }
        let lost = is_answer_to_a_message(payload)
            && self
                .answers
                .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
                .is_ok();
        if lost && self.deafen.swap(false, Ordering::SeqCst) {
            self.deaf.store(true, Ordering::SeqCst);
        }
        lost || self.deaf.load(Ordering::SeqCst)
    }
}

/// Where the payload of the first frame in `held` starts and ends, once the whole of it is there.
fn frame(held: &[u8]) -> Option<(usize, usize)> {
    let number = |bytes: &[u8]| {
        bytes
            .iter()
            .fold(0, |n, byte| (n << 8) | usize::from(*byte))
    };
    let (start, length) = match held.get(1)? & 0x7f {
        126 => (4, number(held.get(2..4)?)),
        127 => (10, number(held.get(2..10)?)),
        short => (2, usize::from(short)),
    };
    (held.len() >= start + length).then_some((start, start + length))
}

/// The answer to `prompt.submit`: the only one that names the admission it made.
fn is_answer_to_a_message(payload: &[u8]) -> bool {
    let Ok(said) = serde_json::from_slice::<serde_json::Value>(payload) else {
        return false;
    };
    said.get("method").is_none() && said["result"].get("admission_id").is_some()
}

fn with_host(head: &[u8], host: &str) -> Vec<u8> {
    let lines = head.split_inclusive(|byte| *byte == b'\n');
    let changed = lines.map(|line| {
        let name = line.get(..5).unwrap_or_default();
        if name.eq_ignore_ascii_case(b"host:") {
            format!("Host: {host}\r\n").into_bytes()
        } else {
            line.to_vec()
        }
    });
    changed.collect::<Vec<_>>().concat()
}
