//! Ortzi for the desktop: a window on the UI, with `ortzi-core` in the same process.
//!
//! The IPC carries the JSON of `docs/seam.md`: commands for calls (a voice note has its own, off
//! the main thread), one event for pushes. The `session_` commands open and close the core; they
//! are not part of that protocol.

pub mod links;
pub mod session;
pub mod vault;

use std::sync::Arc;

use ortzi_core::OrtziError;
use serde_json::Value;
use tauri::{AppHandle, Builder, Emitter, Manager, Runtime, State};

use crate::links::Browser;
use crate::session::{Emit, Session, Status};
use crate::vault::{Keychain, SignIn, Vault};

/// Its payload is a `Push`.
pub const PUSH_EVENT: &str = "core-push";

/// It runs on the main thread, so that calls run in the order the window made them. None of
/// them waits for the gateway: a call with a voice note does, and goes to `core_voice_call`.
#[tauri::command]
fn core_call(session: State<'_, Arc<Session>>, call: Value) -> Result<Value, OrtziError> {
    session.call(&call)
}

/// A call with a voice note waits for its transcript, up to 30 seconds: off the main thread.
#[tauri::command]
async fn core_voice_call(
    session: State<'_, Arc<Session>>,
    call: Value,
) -> Result<Value, OrtziError> {
    let session = session.inner().clone();
    tauri::async_runtime::spawn_blocking(move || session.call(&call))
        .await
        .map_err(|error| OrtziError::Refused {
            reason: error.to_string(),
        })?
}

#[tauri::command]
fn session_status(session: State<'_, Arc<Session>>) -> Status {
    session.status()
}

/// Runs off the main thread: it waits for the gateway and for the keychain.
async fn off_main<R: Runtime>(
    app: &AppHandle<R>,
    work: impl FnOnce(&Session) -> Result<(), String> + Send + 'static,
) -> Result<Status, String> {
    let session = app.state::<Arc<Session>>().inner().clone();
    tauri::async_runtime::spawn_blocking(move || work(&session).map(|()| session.status()))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn session_connect<R: Runtime>(
    app: AppHandle<R>,
    address: String,
    token: String,
) -> Result<Status, String> {
    let sign_in = SignIn::token(token);
    off_main(&app, move |session| session.connect(&address, sign_in)).await
}

#[tauri::command]
async fn session_connect_password<R: Runtime>(
    app: AppHandle<R>,
    address: String,
    username: String,
    password: String,
) -> Result<Status, String> {
    let sign_in = SignIn::password(username, password);
    off_main(&app, move |session| session.connect(&address, sign_in)).await
}

#[tauri::command]
async fn session_demo<R: Runtime>(app: AppHandle<R>) -> Result<Status, String> {
    off_main(&app, |session| {
        session.demo();
        Ok(())
    })
    .await
}

#[tauri::command]
async fn session_leave<R: Runtime>(app: AppHandle<R>) -> Result<Status, String> {
    off_main(&app, Session::disconnect).await
}

fn emitter<R: Runtime>(app: AppHandle<R>) -> Emit {
    Arc::new(move |push| {
        // A window that is going away misses nothing that it could show.
        let _ = app.emit(PUSH_EVENT, &push);
    })
}

/// The commands of the window.
fn commands<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        core_call,
        core_voice_call,
        session_status,
        session_connect,
        session_connect_password,
        session_demo,
        session_leave,
        links::open_link
    ])
}

pub fn run() -> tauri::Result<()> {
    commands(Builder::default())
        .plugin(links::stay_in_the_app())
        .manage(Browser::system())
        .setup(|app| {
            let folder = app.path().app_config_dir()?;
            let vault = Vault::new(folder, Box::new(Keychain));
            let session = Session::new(vault, emitter(app.handle().clone()));
            session.resume();
            app.manage(Arc::new(session));
            Ok(())
        })
        .run(tauri::generate_context!())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    use ortzi_core::bridge::Call;
    use serde_json::{Value, json};
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{
        INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
    };
    use tauri::webview::InvokeRequest;
    use tauri::{App, Listener, Manager, WebviewWindow, WebviewWindowBuilder};

    use super::*;
    use crate::vault::Vault;
    use crate::vault::tests::{Fake, folder};

    const CHAT: &str = "c_juno";

    struct Window {
        app: App<MockRuntime>,
        webview: WebviewWindow<MockRuntime>,
        pushes: Receiver<Value>,
        /// The pages that the window asked the system's browser to show.
        opened: Receiver<String>,
    }

    impl Window {
        fn new() -> Self {
            let app = commands(mock_builder())
                .build(mock_context(noop_assets()))
                .unwrap();
            let vault = Vault::new(folder(), Box::new(Fake::working()));
            app.manage(Arc::new(Session::new(vault, emitter(app.handle().clone()))));
            let (show, opened) = channel();
            app.manage(Browser::new(move |url| {
                let _ = show.send(url.to_string());
                Ok(())
            }));
            let (sender, pushes) = channel();
            app.listen_any(PUSH_EVENT, move |event| {
                let _ = sender.send(serde_json::from_str(event.payload()).unwrap());
            });
            let webview = WebviewWindowBuilder::new(&app, "main", Default::default())
                .build()
                .unwrap();
            Self {
                app,
                webview,
                pushes,
                opened,
            }
        }

        fn demo() -> Self {
            let window = Self::new();
            window.invoke("session_demo", json!({})).unwrap();
            window
        }

        fn invoke(&self, command: &str, arguments: Value) -> Result<Value, Value> {
            let request = InvokeRequest {
                cmd: command.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: "tauri://localhost".parse().unwrap(),
                body: InvokeBody::Json(arguments),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            };
            get_ipc_response(&self.webview, request).map(|body| body.deserialize().unwrap())
        }

        fn call(&self, call: &Value) -> Result<Value, Value> {
            self.invoke("core_call", json!({ "call": call }))
        }

        /// The same call as the dev bridge runs it, on the same core.
        fn bridge(&self, call: &Value) -> Result<Value, Value> {
            let core = self.app.state::<Arc<Session>>().core().unwrap();
            Call::parse(call)
                .and_then(|call| call.run(&core))
                .map_err(|error| serde_json::to_value(error).unwrap())
        }
    }

    #[test]
    fn a_call_answers_as_the_dev_bridge_does() {
        let window = Window::demo();
        let calls = [
            json!({"method": "roster", "params": {}}),
            json!({"method": "conversation", "params": {"conversationId": CHAT}}),
            json!({"method": "search", "params": {"query": "a"}}),
            json!({"method": "models", "params": {"query": ""}}),
            json!({"method": "draft", "params": {"place": {"botId": "juno", "projectId": null}}}),
            json!({"method": "openConversation", "params": {"conversationId": CHAT}}),
            json!({"method": "conversation", "params": {"conversationId": "nothing"}}),
        ];
        for call in calls {
            assert_eq!(window.call(&call), window.bridge(&call), "{call}");
        }
    }

    #[test]
    fn a_wrong_call_gives_the_bridges_error() {
        let window = Window::demo();
        for call in [
            json!({"method": "dance"}),
            json!({"method": "send", "params": {}}),
        ] {
            let error = window.call(&call).unwrap_err();
            assert_eq!(error["type"], "invalid", "{error}");
            assert_eq!(Err(error), window.bridge(&call));
        }
    }

    #[test]
    fn a_voice_note_is_sent_by_its_own_command() {
        let window = Window::demo();
        let voice = json!({"audioBase64": "c291bmQ=", "mimeType": "audio/mp4", "seconds": 7});
        let create = json!({
            "method": "createSession",
            "params": {"place": {"botId": "juno", "projectId": null}, "text": "", "voice": voice},
        });

        let id = window
            .invoke("core_voice_call", json!({ "call": create }))
            .unwrap();

        let read = json!({"method": "conversation", "params": {"conversationId": id}});
        let conversation = window.call(&read).unwrap();
        let items = conversation["items"].as_array().unwrap();
        assert!(
            items.iter().any(|item| item["body"]["voiceSeconds"] == 7),
            "{conversation}"
        );
    }

    #[test]
    fn a_web_page_opens_in_the_systems_browser() {
        let window = Window::new();
        for url in ["https://example.com", "http://example.com/a?b=1#c"] {
            window.invoke("open_link", json!({ "url": url })).unwrap();
        }
        let opened: Vec<String> = window.opened.try_iter().collect();
        assert_eq!(
            opened,
            ["https://example.com/", "http://example.com/a?b=1#c"]
        );
    }

    #[test]
    fn nothing_else_opens() {
        let window = Window::new();
        for url in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "ortzi://x",
            "mailto:someone@example.com",
            "/etc/passwd",
            "",
        ] {
            let answer = window.invoke("open_link", json!({ "url": url }));
            assert!(answer.is_err(), "{url}");
        }
        assert_eq!(window.opened.try_iter().next(), None);
    }

    #[test]
    fn a_call_before_the_session_is_refused() {
        let error = Window::new()
            .call(&json!({"method": "roster"}))
            .unwrap_err();
        assert_eq!(error["type"], "refused", "{error}");
    }

    #[test]
    fn pushes_arrive_in_the_order_of_the_core() {
        let window = Window::demo();
        let params = json!({"conversationId": CHAT});
        window
            .call(&json!({"method": "openConversation", "params": params}))
            .unwrap();
        window
            .call(&json!({"method": "send", "params": {"conversationId": CHAT, "text": "Hello"}}))
            .unwrap();

        let mut revision = None;
        let mut patches = 0;
        while patches < 5 {
            let push = window
                .pushes
                .recv_timeout(Duration::from_secs(10))
                .expect("another push");
            let payload = &push["payload"];
            match push["event"].as_str().unwrap() {
                "conversation" => revision = payload["revision"].as_u64(),
                "patch" => {
                    let held = revision.expect("the snapshot comes first");
                    assert_eq!(payload["revision"].as_u64(), Some(held + 1), "{push}");
                    revision = Some(held + 1);
                    patches += 1;
                }
                _ => {}
            }
        }
    }
}
