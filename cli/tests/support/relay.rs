//! A TCP relay between a core and the rig: it cuts the connection as a network does, and it can
//! send the gateway a `Host` header that it does not allow.

use std::net::SocketAddr;

use tokio::io::{AsyncReadExt, AsyncWriteExt, copy_bidirectional};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

pub struct Relay {
    address: SocketAddr,
    up: watch::Sender<bool>,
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
        tokio::spawn(async move {
            while let Ok((near, _)) = listener.accept().await {
                let mut watched = watched.clone();
                if !*watched.borrow_and_update() {
                    continue;
                }
                let target = target.clone();
                tokio::spawn(async move {
                    tokio::select! {
                        _ = pass(near, target, host) => {}
                        _ = watched.changed() => {}
                    }
                });
            }
        });
        Self { address, up }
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
}

async fn pass(mut near: TcpStream, target: String, host: Option<&str>) -> std::io::Result<()> {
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
    copy_bidirectional(&mut near, &mut far).await?;
    Ok(())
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
