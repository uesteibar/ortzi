//! The live proof: the real daemon between a rig gateway and the fake relay. The rig's bot
//! profiles get a `hooks.outbound` entry to the daemon, and the rig's fake model asks and
//! answers. `just daemon-rig-test` runs it at Hermes v1.1.3 and stops the rig also when a step
//! fails.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener as StdListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::time::{Duration, Instant};

use ortzi_daemon::fake_relay::{FakeRelay, Received, TEST_AUTH, TEST_PUBLIC};
use serde_json::{Value, json};

const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
const SECRET: &str = "a-made-up-hook-secret-for-the-rig";
const DEVICE: &str = "4f1c2a8e-0000-4000-8000-00000000a11a";
const EVENTS: &str = "[on_session_prompt, on_session_prompt_settled, on_session_end]";
/// How long a hook that should send nothing is given to send it anyway.
const QUIET: Duration = Duration::from_secs(4);
const PATIENCE: Duration = Duration::from_secs(60);

struct Rig {
    name: String,
    home: PathBuf,
    url: String,
    username: String,
    password: String,
}

fn rig_up() -> Rig {
    let name = std::env::var("ORTZI_RIG").expect("run this with: just daemon-rig-test");
    let gateway_ref = std::env::var("ORTZI_RIG_REF").unwrap_or_default();
    let output = Command::new("just")
        .args(["rig-up", &name, &gateway_ref, "password"])
        .current_dir(REPO)
        .stderr(Stdio::inherit())
        .output()
        .expect("just runs");
    assert!(output.status.success(), "rig-up failed");
    // The line holds what signs in to the rig: it never goes into a message.
    let line = String::from_utf8_lossy(&output.stdout);
    let rig: Value = serde_json::from_str(line.lines().last().expect("a line")).expect("JSON");
    println!("rig {name}: Hermes {} at {}", rig["version"], rig["sha"]);
    let field = |value: &Value| value.as_str().expect("a field of the rig").to_string();
    Rig {
        name,
        home: PathBuf::from(field(&rig["home"])),
        url: field(&rig["http_url"]),
        username: field(&rig["auth"]["username"]),
        password: field(&rig["auth"]["password"]),
    }
}

fn free_port() -> u16 {
    let listener = StdListener::bind("127.0.0.1:0").expect("a port");
    listener.local_addr().expect("an address").port()
}

/// The `hooks.outbound` entry of the brief, in each bot profile's `config.yaml`.
fn hook_bots(rig: &Rig, hook_port: u16) {
    for bot in ["alpha", "beta"] {
        let path = rig.home.join("profiles").join(bot).join("config.yaml");
        let text = fs::read_to_string(&path).expect("the bot's config");
        assert!(
            !text.lines().any(|l| l.starts_with("hooks:")),
            "{bot} has hooks already"
        );
        let entry = format!(
            "hooks:\n  outbound:\n  - name: ortzi-push\n    url: http://127.0.0.1:{hook_port}/hook\n    \
             events: {EVENTS}\n    secret: {SECRET}\n    timeout: 5\n"
        );
        fs::write(&path, format!("{}\n{entry}", text.trim_end())).expect("written");
    }
    let restarted = Command::new("just")
        .args(["rig-restart", &rig.name])
        .current_dir(REPO)
        .status()
        .expect("just runs");
    assert!(restarted.success(), "rig-restart failed");
}

fn private(path: &Path, text: &str) {
    fs::write(path, text).expect("written");
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).expect("mode 600");
}

/// Signs the daemon in, and starts it.
fn daemon(rig: &Rig, home: &Path, hook_port: u16, app_port: u16, relay: &str) -> Child {
    fs::create_dir_all(home).expect("a home");
    let config = format!(
        "gateway = \"{}\"\nhook_listen = \"127.0.0.1:{hook_port}\"\nhook_secret = \"{SECRET}\"\n\
         app_listen = \"127.0.0.1:{app_port}\"\nrelay = \"{relay}\"\n",
        rig.url
    );
    private(&home.join("config.toml"), &config);
    let password = home.join("password");
    private(&password, &rig.password);
    let signed_in = Command::new(env!("CARGO_BIN_EXE_ortzi-daemon"))
        .arg("--home")
        .arg(home)
        .args(["sign-in", "--username", &rig.username, "--password-file"])
        .arg(&password)
        .status()
        .expect("the daemon runs");
    fs::remove_file(&password).expect("removed");
    assert!(signed_in.success(), "sign-in failed");
    Command::new(env!("CARGO_BIN_EXE_ortzi-daemon"))
        .arg("--home")
        .arg(home)
        .arg("run")
        .spawn()
        .expect("the daemon runs")
}

/// The rig's fake model and gateway, one step at a time.
struct Driver {
    child: Child,
    stdin: ChildStdin,
    lines: std::io::Lines<BufReader<std::process::ChildStdout>>,
}

impl Driver {
    fn start(rig: &Rig) -> Self {
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/rig_drive.py");
        let mut child = Command::new("/usr/bin/python3")
            .args(["-B", script, REPO, &rig.name])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the driver runs");
        let stdin = child.stdin.take().expect("a pipe");
        let lines = BufReader::new(child.stdout.take().expect("a pipe")).lines();
        Self {
            child,
            stdin,
            lines,
        }
    }

    fn step(&mut self, step: &str) -> Value {
        writeln!(self.stdin, "{step}").expect("the driver reads");
        let line = tokio::task::block_in_place(|| self.lines.next());
        let line = line.expect("the driver answered").expect("a line");
        let answer: Value = serde_json::from_str(&line).expect("JSON from the driver");
        assert!(answer.get("error").is_none(), "{answer}");
        answer
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        let _ = writeln!(self.stdin, "quit");
        let _ = self.child.wait();
    }
}

struct Stop(Child);

impl Drop for Stop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct App {
    client: reqwest::Client,
    base: String,
    bearer: String,
}

impl App {
    async fn call(&self, method: reqwest::Method, path: &str, body: Value) -> (u16, Value) {
        let start = Instant::now();
        loop {
            let request = self
                .client
                .request(method.clone(), format!("{}{path}", self.base));
            let request = request.bearer_auth(&self.bearer);
            let request = match &body {
                Value::Null => request,
                body => request
                    .header("content-type", "application/json")
                    .body(body.to_string()),
            };
            match request.send().await {
                Ok(response) => {
                    let status = response.status().as_u16();
                    let bytes = response.bytes().await.unwrap_or_default();
                    return (status, serde_json::from_slice(&bytes).unwrap_or_default());
                }
                // The daemon may still be starting.
                Err(_) if start.elapsed() < Duration::from_secs(20) => {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
                Err(error) => panic!("the daemon does not answer: {error}"),
            }
        }
    }

    async fn presence(&self, active: bool, open: Option<&str>) {
        let body = json!({"app": "phone", "active": active, "open": open});
        let (status, _) = self
            .call(
                reqwest::Method::PUT,
                &format!("/v1/presence/{DEVICE}"),
                body,
            )
            .await;
        assert_eq!(status, 200);
    }
}

async fn pushes(relay: &FakeRelay, count: usize) -> Vec<Received> {
    let start = Instant::now();
    loop {
        let pushes = relay.pushes();
        if pushes.len() >= count || start.elapsed() > PATIENCE {
            assert_eq!(pushes.len(), count, "{pushes:#?}");
            return pushes;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The payload of the newest push, without its time.
async fn newest(relay: &FakeRelay, count: usize) -> Value {
    let pushes = pushes(relay, count).await;
    let push = pushes.last().expect("a push");
    assert_eq!(push.status, 201);
    assert!(push.vapid_ok);
    let mut payload = push.payload.clone().expect("a decrypted payload");
    payload.as_object_mut().expect("an object").remove("at");
    println!("push {count}: {payload}");
    payload
}

async fn nothing_more(relay: &FakeRelay, count: usize) {
    tokio::time::sleep(QUIET).await;
    pushes(relay, count).await;
    println!("push {count} stays the last");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a rig: just daemon-rig-test"]
async fn the_daemon_rings_the_relay_for_a_rig_gateway() {
    let rig = rig_up();
    let (hook_port, app_port) = (free_port(), free_port());
    hook_bots(&rig, hook_port);
    let relay = FakeRelay::start("127.0.0.1:0".parse().unwrap())
        .await
        .unwrap();
    let home = rig.home.join("daemon-home");
    let _daemon = Stop(daemon(&rig, &home, hook_port, app_port, &relay.origin));
    let mut drive = Driver::start(&rig);
    let bearer = drive.step("bearer")["bearer"]
        .as_str()
        .expect("a bearer")
        .to_string();
    let app = App {
        client: reqwest::Client::builder().no_proxy().build().unwrap(),
        base: format!("http://127.0.0.1:{app_port}"),
        bearer,
    };

    // The phone registers with the relay, then with the daemon.
    let registered = app
        .client
        .post(format!("{}/register", relay.origin))
        .body(json!({"token": "made-up-fcm-token"}).to_string())
        .send()
        .await
        .unwrap();
    let endpoint: Value = serde_json::from_slice(&registered.bytes().await.unwrap()).unwrap();
    let device = json!({
        "endpoint": endpoint["endpoint"], "p256dh": TEST_PUBLIC, "auth": TEST_AUTH, "name": "Rig phone",
    });
    let path = format!("/v1/devices/{DEVICE}");
    let (status, answer) = app.call(reqwest::Method::PUT, &path, device).await;
    assert_eq!(status, 200, "{answer}");
    let (_, status_answer) = app
        .call(reqwest::Method::GET, "/v1/status", Value::Null)
        .await;
    assert_eq!(status_answer["devices"], 1);

    // 1. An approval in a session, then its answer.
    let asked = drive.step("open-approval");
    let session = asked["session"].as_str().unwrap().to_string();
    let show = newest(&relay, 1).await;
    assert_eq!(show["type"], "show");
    assert_eq!(show["conversation"], session);
    assert_eq!(show["profile"], "alpha");
    assert_eq!(show["bot_chat"], false);
    assert_eq!(show["kind"], "approval");
    assert_eq!(show["count"], 1);
    assert_eq!(show["alert"], true);
    let text = show["text"].as_str().unwrap();
    assert!(
        text.starts_with("recursive delete: rm -rf ./ortzi-rig-scratch-"),
        "{text}"
    );
    drive.step("answer-approval");
    let clear = newest(&relay, 2).await;
    assert_eq!(
        clear,
        json!({"v": 1, "type": "clear", "conversation": session})
    );

    // 2. A question.
    let asked = drive.step("open-question");
    let show = newest(&relay, 3).await;
    assert_eq!(show["conversation"], asked["session"]);
    assert_eq!(show["kind"], "question");
    assert_eq!(show["text"], "Which colour?");
    drive.step("answer-question");
    assert_eq!(newest(&relay, 4).await["type"], "clear");

    // 3. A reply in alpha's bot chat, which the phone then opens.
    let replied = drive.step("chat-reply");
    let chat = replied["session"].as_str().unwrap().to_string();
    let show = newest(&relay, 5).await;
    assert_eq!(show["conversation"], chat);
    assert_eq!(show["bot_chat"], true);
    assert_eq!(show["kind"], "reply");
    assert_eq!(show["title"], "Bot chat");
    assert_eq!(show["text"], "Hello from the bot chat.");
    app.presence(false, Some(&chat)).await;
    assert_eq!(newest(&relay, 6).await["type"], "clear");

    // 4. An approval answered while the phone is active sends nothing.
    app.presence(true, None).await;
    drive.step("open-approval");
    drive.step("answer-approval");
    nothing_more(&relay, 6).await;

    // 5. An approval still open when the phone goes away rings then.
    let asked = drive.step("open-approval");
    nothing_more(&relay, 6).await;
    app.presence(false, None).await;
    let show = newest(&relay, 7).await;
    assert_eq!(show["conversation"], asked["session"]);
    assert_eq!(show["alert"], true);
    drive.step("answer-approval");
    assert_eq!(newest(&relay, 8).await["type"], "clear");

    // 6. With alpha's bot chat switched off, its reply sends nothing.
    let patch = json!({"bot_chat": false});
    let (status, switches) = app
        .call(reqwest::Method::PATCH, "/v1/settings/bots/alpha", patch)
        .await;
    assert_eq!(
        (status, switches),
        (200, json!({"bot_chat": false, "sessions": true}))
    );
    let (_, settings) = app
        .call(reqwest::Method::GET, "/v1/settings", Value::Null)
        .await;
    println!("settings: {settings}");
    assert_eq!(
        settings["bots"]["beta"],
        json!({"bot_chat": true, "sessions": true})
    );
    drive.step("chat-reply");
    nothing_more(&relay, 8).await;
    println!(
        "the relay got the calls with User-Agent {:?}",
        relay.pushes()[0].user_agent
    );
}
