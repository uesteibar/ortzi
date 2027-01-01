//! `ortzi-fake-relay [address]`: the fake relay of the tests on its own, for the phone's tests.
//! It prints one JSON line, its origin and the test keys to register a device with, and serves
//! until it is stopped. Default address: 127.0.0.1:0.

use std::net::SocketAddr;

use ortzi_daemon::fake_relay::{FakeRelay, TEST_AUTH, TEST_PUBLIC};

#[tokio::main]
async fn main() {
    let address = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:0".to_string());
    let address: SocketAddr = address.parse().expect("an address such as 127.0.0.1:8650");
    let relay = FakeRelay::start(address)
        .await
        .expect("the address is free");
    let line =
        serde_json::json!({"origin": relay.origin, "p256dh": TEST_PUBLIC, "auth": TEST_AUTH});
    println!("{line}");
    let _ = tokio::signal::ctrl_c().await;
}
