//! The dev bridge, from a client's side: a real `ortzi serve` and a real WebSocket.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

struct Server {
    child: Child,
    url: String,
}

impl Server {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ortzi"))
            .args(["serve", "--port", "0"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let url = line.split_whitespace().last().unwrap().to_string();
        Self { child, url }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Client(WebSocketStream<MaybeTlsStream<TcpStream>>);

impl Client {
    async fn connect(server: &Server) -> Self {
        Self(connect_async(&server.url).await.unwrap().0)
    }

    async fn call(&mut self, id: u32, method: &str, params: Value) {
        let text = json!({"id": id, "method": method, "params": params}).to_string();
        self.0.send(Message::text(text)).await.unwrap();
    }

    async fn next(&mut self) -> Value {
        let message = timeout(Duration::from_secs(10), self.0.next())
            .await
            .expect("no message in time")
            .unwrap()
            .unwrap();
        serde_json::from_str(message.to_text().unwrap()).unwrap()
    }

    /// The messages up to and including the first that fits.
    async fn until(&mut self, fits: impl Fn(&Value) -> bool) -> Vec<Value> {
        let mut seen = Vec::new();
        loop {
            let message = self.next().await;
            let done = fits(&message);
            seen.push(message);
            if done {
                return seen;
            }
        }
    }
}

/// A browser lets any page open a socket to this machine, and names the page in `Origin`.
#[tokio::test]
async fn only_pages_of_this_machine_may_use_the_bridge() {
    let server = Server::start();
    let from = |origin: &'static str| {
        let mut request = server.url.as_str().into_client_request().unwrap();
        request
            .headers_mut()
            .insert("Origin", origin.parse().unwrap());
        connect_async(request)
    };

    for local in [
        "http://localhost:5173",
        "http://127.0.0.1:4173",
        "http://[::1]:5173",
        "tauri://localhost",
        "http://tauri.localhost",
    ] {
        assert!(from(local).await.is_ok(), "{local} was refused");
    }
    for other in [
        "https://example.com",
        "http://localhost.example.com",
        "null",
    ] {
        assert!(from(other).await.is_err(), "{other} was let in");
    }
}

fn added_item_type(message: &Value) -> Option<&str> {
    let change = &message["payload"]["change"];
    (change["type"] == "itemAdded")
        .then(|| change["item"]["body"]["type"].as_str())
        .flatten()
}

#[tokio::test]
async fn a_client_opens_a_running_session_steers_it_and_gets_the_patches_in_order() {
    let server = Server::start();
    let mut client = Client::connect(&server).await;
    assert_eq!(client.next().await["event"], "roster");

    client
        .call(1, "openConversation", json!({"conversationId": "s_mer378"}))
        .await;
    let opened = client.until(|m| m["event"] == "conversation").await;
    let snapshot = opened.last().unwrap()["payload"].clone();

    client
        .call(
            2,
            "send",
            json!({"conversationId": "s_mer378", "text": "Use a flag"}),
        )
        .await;
    let seen = client.until(|m| added_item_type(m) == Some("reply")).await;

    let patches: Vec<&Value> = seen.iter().filter(|m| m["event"] == "patch").collect();
    let revisions: Vec<u64> = patches
        .iter()
        .map(|m| m["payload"]["revision"].as_u64().unwrap())
        .collect();
    let first = snapshot["revision"].as_u64().unwrap() + 1;
    let expected: Vec<u64> = (first..first + revisions.len() as u64).collect();
    assert_eq!(revisions, expected);

    let closed = patches
        .iter()
        .position(|m| m["payload"]["change"]["type"] == "itemReplaced")
        .expect("the old reply closes");
    let steer = patches
        .iter()
        .position(|m| added_item_type(m) == Some("user"))
        .expect("the steer shows");
    assert_eq!(
        patches[steer]["payload"]["change"]["item"]["body"]["steer"],
        true
    );
    assert!(closed < steer && steer < patches.len() - 1);
}

#[tokio::test]
async fn a_client_that_created_a_session_gets_its_snapshot() {
    let server = Server::start();
    let mut client = Client::connect(&server).await;

    client
        .call(
            1,
            "createSession",
            json!({"place": {"botId": "civic"}, "text": "Draft the agenda"}),
        )
        .await;

    let seen = client.until(|m| m["event"] == "conversation").await;
    assert_eq!(seen.last().unwrap()["payload"]["title"], "Draft the agenda");
}

#[tokio::test]
async fn a_client_gets_no_patches_for_what_it_did_not_open() {
    let server = Server::start();
    let mut watcher = Client::connect(&server).await;
    let mut actor = Client::connect(&server).await;
    actor
        .call(1, "openConversation", json!({"conversationId": "c_civic"}))
        .await;
    actor.until(|m| m["event"] == "conversation").await;

    actor
        .call(
            2,
            "send",
            json!({"conversationId": "c_civic", "text": "Hi"}),
        )
        .await;
    actor.until(|m| m["event"] == "patch").await;
    watcher.call(7, "roster", json!({})).await;
    let seen = watcher.until(|m| m["id"] == 7).await;

    assert!(seen.iter().all(|m| m["event"] != "patch"));
}

#[tokio::test]
async fn a_bad_request_gets_an_error_with_its_id() {
    let server = Server::start();
    let mut client = Client::connect(&server).await;

    client.call(1, "nothingLikeThis", json!({})).await;
    client
        .call(2, "archive", json!({"conversationId": "c_civic"}))
        .await;

    let unknown = client.until(|m| m["id"] == 1).await.pop().unwrap();
    assert_eq!(unknown["error"]["type"], "invalid");
    let refused = client.until(|m| m["id"] == 2).await.pop().unwrap();
    assert_eq!(refused["error"]["reason"], "A bot chat stays");
}

/// A browser sends a message as one frame, and files of a message make a large one.
#[tokio::test]
async fn a_client_can_send_a_large_file() {
    let server = Server::start();
    let mut client = Client::connect(&server).await;
    let file = json!({
        "name": "notes.txt",
        "mimeType": "text/plain",
        "dataBase64": "A".repeat(24 * 1024 * 1024),
    });

    client
        .call(
            1,
            "send",
            json!({"conversationId": "c_civic", "text": "Read this", "attachments": [file]}),
        )
        .await;

    let answered = client.until(|m| m["id"] == 1).await.pop().unwrap();
    assert_eq!(answered["result"], Value::Null);
    assert_eq!(answered["error"], Value::Null);
}
