//! Ortzi for the desktop: a window on the UI, with `ortzi-core` in the same process.
//!
//! The IPC carries the JSON of `docs/seam.md`: one command for calls, one event for pushes. The
//! `session_` commands open and close the core; they are not part of that protocol.

pub mod files;
pub mod frame;
pub mod links;
pub mod menu;
pub mod notifications;
pub mod peers;
pub mod session;
pub mod updates;
pub mod vault;

use std::sync::Arc;

use ortzi_core::OrtziError;
use ortzi_core::bridge::Begun;
use serde_json::Value;
use tauri::ipc::{Invoke, InvokeBody, InvokeError};
use tauri::{AppHandle, Builder, Emitter, Manager, RunEvent, Runtime, State};

use crate::links::Browser;
use crate::session::{Emit, Session, Status};
use crate::vault::{Keychain, SignIn, Vault};

/// Its payload is a `Push`.
pub const PUSH_EVENT: &str = "core-push";

/// The command of the calls of the core. Its argument is `call`.
const CALL_COMMAND: &str = "core_call";

/// Runs on the main thread, and the core takes the call there, so calls reach it in the order in
/// which the window made them. What can wait for the gateway is waited for off the main thread.
///
/// Not a `tauri::command`: a command runs on the one thread or on the other, as a whole.
fn core_call<R: Runtime>(invoke: Invoke<R>) {
    let Invoke {
        message, resolver, ..
    } = invoke;
    let call = match message.payload() {
        InvokeBody::Json(arguments) => &arguments["call"],
        InvokeBody::Raw(_) => &Value::Null,
    };
    match message.webview_ref().state::<Arc<Session>>().take(call) {
        Begun::Done(answer) => resolver.respond(answer.map_err(InvokeError::from)),
        Begun::Waits(rest) => resolver.respond_async(async move {
            let answer = tauri::async_runtime::spawn_blocking(rest).await;
            answer
                .unwrap_or_else(|error| {
                    Err(OrtziError::Refused {
                        reason: error.to_string(),
                    })
                })
                .map_err(InvokeError::from)
        }),
    }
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
    let others: Box<dyn Fn(Invoke<R>) -> bool + Send + Sync> = Box::new(tauri::generate_handler![
        session_status,
        session_connect,
        session_connect_password,
        session_demo,
        session_leave,
        links::open_link,
        files::open_file,
        files::save_file,
        files::media_file,
        files::widget_page,
        notifications::notification_permission,
        notifications::notification_request_permission,
        notifications::notification_show,
        notifications::notification_remove,
        notifications::notification_open_settings,
        updates::app_about,
        #[cfg(feature = "updater")]
        updates::release::update_check,
        #[cfg(feature = "updater")]
        updates::release::update_install
    ]);
    builder.invoke_handler(move |invoke| {
        if invoke.message.command() != CALL_COMMAND {
            return others(invoke);
        }
        core_call(invoke);
        true
    })
}

pub fn run() -> tauri::Result<()> {
    let builder = notifications::add(frame::add(menu::add(commands(Builder::default()))));
    let builder = files::add(builder);
    #[cfg(feature = "updater")]
    let builder = updates::add(builder);
    builder
        .plugin(links::stay_in_the_app())
        .plugin(peers::none())
        .manage(Browser::system())
        .setup(|app| {
            frame::hold_minimum(app)?;
            notifications::setup(app)?;
            app.manage(files::Files::system(app.path())?);
            let folder = app.path().app_config_dir()?;
            let vault = Vault::new(folder, Box::new(Keychain));
            let session = Session::new(vault, emitter(app.handle().clone()));
            session.resume();
            app.manage(Arc::new(session));
            Ok(())
        })
        .build(tauri::generate_context!())?
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<Arc<Session>>().quit();
            }
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Duration;

    use ortzi_core::bridge::Call;
    use serde_json::{Value, json};
    use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponse};
    use tauri::test::{
        INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
    };
    use tauri::webview::InvokeRequest;
    use tauri::{App, Listener, Manager, WebviewWindow, WebviewWindowBuilder};

    use super::*;
    use crate::files::Files;
    use crate::vault::Vault;
    use crate::vault::tests::{Fake, folder};

    const CHAT: &str = "c_juno";
    const PATIENCE: Duration = Duration::from_secs(10);
    /// How long a held push waits for its release: a test that waits on it fails, and ends.
    const HELD: Duration = Duration::from_secs(5);

    /// Holds the pushes of the core back.
    #[derive(Clone, Default)]
    struct Slow(Arc<Mutex<Option<Receiver<()>>>>);

    impl Slow {
        /// No push gets through until what this gives is dropped.
        fn hold(&self) -> Sender<()> {
            let (release, held) = channel();
            *self.0.lock().unwrap() = Some(held);
            release
        }

        fn pass(&self) {
            if let Some(held) = &*self.0.lock().unwrap() {
                let _ = held.recv_timeout(HELD);
            }
        }
    }

    /// Keeps busy the threads that run what is not on the main thread, until what this gives is
    /// dropped.
    fn hold_the_other_threads() -> Sender<()> {
        let (release, held) = channel::<()>();
        let held = Arc::new(Mutex::new(held));
        let (started, starts) = channel();
        let threads = std::thread::available_parallelism().unwrap().get();
        for _ in 0..threads {
            let (held, started) = (held.clone(), started.clone());
            tauri::async_runtime::spawn(async move {
                let _ = started.send(());
                let _ = held.lock().unwrap().recv_timeout(HELD);
            });
        }
        for _ in 0..threads {
            starts.recv_timeout(PATIENCE).expect("a busy thread");
        }
        release
    }

    pub(crate) struct Window {
        pub(crate) app: App<MockRuntime>,
        webview: WebviewWindow<MockRuntime>,
        pushes: Receiver<Value>,
        /// The pages that the window asked the system's browser to show.
        opened: Receiver<String>,
        /// What the system was asked to do with files: "mark" or "show".
        pub(crate) acts: Receiver<(&'static str, PathBuf)>,
        pub(crate) cache: PathBuf,
        pub(crate) downloads: PathBuf,
    }

    /// The system without its apps. `marks`: whether it can mark a file.
    fn system(
        cache: &Path,
        downloads: &Path,
        marks: bool,
    ) -> (Files, Receiver<(&'static str, PathBuf)>) {
        let (done, acts) = channel();
        let marked = done.clone();
        let files = Files::new(
            cache.to_owned(),
            downloads.to_owned(),
            move |path| {
                if !marks {
                    return Err(std::io::ErrorKind::Unsupported.into());
                }
                let _ = marked.send(("mark", path.to_owned()));
                Ok(())
            },
            move |path| {
                let _ = done.send(("show", path.to_owned()));
                Ok(())
            },
        );
        (files, acts)
    }

    impl Window {
        fn new() -> Self {
            Self::with(Slow::default(), true)
        }

        fn demo_that_can_be_slow() -> (Self, Slow) {
            let slow = Slow::default();
            let window = Self::with(slow.clone(), true);
            window.invoke("session_demo", json!({})).unwrap();
            (window, slow)
        }

        pub(crate) fn demo_without_marks() -> Self {
            let window = Self::with(Slow::default(), false);
            window.invoke("session_demo", json!({})).unwrap();
            window
        }

        fn with(slow: Slow, marks: bool) -> Self {
            let app = commands(crate::files::add(mock_builder()))
                .build(mock_context(noop_assets()))
                .unwrap();
            let vault = Vault::new(folder(), Box::new(Fake::working()));
            let emit = emitter(app.handle().clone());
            let emit: Emit = Arc::new(move |push| {
                slow.pass();
                emit(push);
            });
            app.manage(Arc::new(Session::new(vault, emit)));
            let (show, opened) = channel();
            app.manage(Browser::new(move |url| {
                let _ = show.send(url.to_string());
                Ok(())
            }));
            let (cache, downloads) = (folder(), folder());
            let (files, acts) = system(&cache, &downloads, marks);
            app.manage(files);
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
                acts,
                cache,
                downloads,
            }
        }

        pub(crate) fn demo() -> Self {
            let window = Self::new();
            window.invoke("session_demo", json!({})).unwrap();
            window
        }

        fn request(command: &str, arguments: Value) -> InvokeRequest {
            InvokeRequest {
                cmd: command.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: "tauri://localhost".parse().unwrap(),
                body: InvokeBody::Json(arguments),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            }
        }

        pub(crate) fn invoke(&self, command: &str, arguments: Value) -> Result<Value, Value> {
            let request = Self::request(command, arguments);
            get_ipc_response(&self.webview, request).map(|body| body.deserialize().unwrap())
        }

        /// Hands the call to the window as the IPC does, on this thread, which stands for the
        /// main thread. It returns when the main thread is free again, answered or not.
        fn post(&self, call: &Value) -> Receiver<Result<Value, Value>> {
            let (answer, answers) = channel();
            self.webview.as_ref().clone().on_message(
                Self::request("core_call", json!({ "call": call })),
                Box::new(move |_, _, response, _, _| {
                    let _ = answer.send(match response {
                        InvokeResponse::Ok(body) => Ok(body.deserialize().unwrap()),
                        InvokeResponse::Err(error) => Err(error.0),
                    });
                }),
            );
            answers
        }

        pub(crate) fn call(&self, call: &Value) -> Result<Value, Value> {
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

    /// A frame of a bot's page has the origin of the app's `widget` protocol, which Tauri counts
    /// as the app's own. What keeps it out is the key that Tauri gives the main frame only: a
    /// call without it is dropped, unanswered.
    #[test]
    fn a_call_from_a_widgets_frame_without_the_apps_key_is_dropped() {
        let window = Window::demo();
        let from_a_frame = |key: &str| {
            let mut request = Window::request("session_status", json!({}));
            request.url = "widget://localhost/0a1b".parse().unwrap();
            request.invoke_key = key.into();
            let webview = window.webview.clone();
            let (sent, answered) = channel();
            // The test's own receiver panics when the call is dropped unanswered.
            std::thread::spawn(move || {
                let _ = sent.send(
                    get_ipc_response(&webview, request)
                        .map(drop)
                        .map_err(|e| e.to_string()),
                );
            });
            answered.recv_timeout(Duration::from_secs(2))
        };
        assert_eq!(
            from_a_frame("a-guess"),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
        );
        // With the key, the same call would be the app's own: the key is what keeps it out.
        assert_eq!(from_a_frame(INVOKE_KEY), Ok(Ok(())));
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

    fn voice() -> Value {
        json!({"audioBase64": "c291bmQ=", "mimeType": "audio/mp4", "seconds": 7})
    }

    fn create(text: &str, voice: Value) -> Value {
        let place = json!({"botId": "juno", "projectId": null});
        json!({"method": "createSession", "params": {"place": place, "text": text, "voice": voice}})
    }

    #[test]
    fn a_slow_call_does_not_hold_up_the_next_one() {
        let (window, slow) = Window::demo_that_can_be_slow();
        // The core's next push does not get through, so the call that makes it takes long.
        let release = slow.hold();

        let made = window.post(&create("Start.", Value::Null));

        assert!(made.try_recv().is_err(), "the main thread waited");
        window.call(&json!({"method": "roster"})).unwrap();
        drop(release);
        let id = made.recv_timeout(PATIENCE).expect("an answer").unwrap();
        assert!(id.is_string(), "{id}");
    }

    #[test]
    fn what_is_typed_after_a_voice_note_reaches_the_core_after_it() {
        let window = Window::demo();
        let session = window.call(&create("Start.", Value::Null)).unwrap();
        let send = |text: &str, voice: Value| {
            let params = json!({"conversationId": session, "text": text, "voice": voice});
            window.post(&json!({"method": "send", "params": params}))
        };

        // Nothing gets done off this thread until both are posted: the worst that can happen.
        let release = hold_the_other_threads();
        let note = send("", voice());
        let typed = send("After the note.", Value::Null);
        drop(release);

        for answer in [note, typed] {
            answer.recv_timeout(PATIENCE).expect("an answer").unwrap();
        }
        let read = json!({"method": "conversation", "params": {"conversationId": session}});
        let conversation = window.call(&read).unwrap();
        let items = conversation["items"].as_array().unwrap();
        let spoken = items.iter().position(|i| i["body"]["voiceSeconds"] == 7);
        let typed = items
            .iter()
            .position(|i| i["body"]["text"] == "After the note.");
        assert!(
            spoken.is_some() && typed.is_some() && spoken < typed,
            "{conversation}"
        );
    }

    #[test]
    fn a_voice_note_makes_a_session() {
        let window = Window::demo();

        let id = window.call(&create("", voice())).unwrap();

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
