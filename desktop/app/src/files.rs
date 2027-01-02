//! The files of a message: opened in the system's app, or saved to Downloads. The window names the
//! item and the file of it. It never names a path, and it never gets one.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ortzi_core::keep::{self, FileOf, Kept, Played, Widgets};
use ortzi_core::locked::WidgetTheme;
use ortzi_core::{OrtziCore, OrtziError};
use tauri::http::{Request, Response, StatusCode, header};
use tauri::path::PathResolver;
use tauri::{AppHandle, Builder, Manager, Runtime};

use crate::session::Session;

/// The folder in the app's cache. The app empties it when it starts.
const OPENED: &str = "opened";
/// The files that play in the chat, in that folder.
const PLAYED: &str = "played";
/// The app's own protocol, by which a player asks for the bytes of a file that plays. Only the
/// window's content policy lets a player use it.
const MEDIA: &str = "media";
/// The app's own protocol that serves a bot's HTML, locked, at an origin of its own. Only the
/// window's content policy lets a frame load it.
pub const WIDGET: &str = "widget";
/// The locked pages, in that folder.
const WIDGETS: &str = "widgets";

const NOT_CONNECTED: &str = "Not connected";
const NOT_THERE: &str = "It is not in this chat";
const NO_APP: &str = "No app here opens it";
const NOT_MARKED: &str = "It could not be marked as a download";
const NOT_SAVED: &str = "It could not be saved to Downloads";

type Act = dyn Fn(&Path) -> io::Result<()> + Send + Sync;

/// Where files go, and what the system does with them, or a stand-in in a test.
pub struct Files {
    kept: Kept,
    played: Played,
    widgets: Widgets,
    downloads: PathBuf,
    /// Marks a file as one from outside, so that the system looks at it before it runs.
    mark: Box<Act>,
    show: Box<Act>,
}

impl Files {
    pub fn system<R: Runtime>(paths: &PathResolver<R>) -> tauri::Result<Self> {
        // A Linux desktop may name no such folder.
        let downloads = paths
            .download_dir()
            .or_else(|_| paths.home_dir().map(|home| home.join("Downloads")))?;
        Ok(Self::new(
            paths.app_cache_dir()?.join(OPENED),
            downloads,
            from_outside,
            open,
        ))
    }

    pub fn new(
        cache: PathBuf,
        downloads: PathBuf,
        mark: impl Fn(&Path) -> io::Result<()> + Send + Sync + 'static,
        show: impl Fn(&Path) -> io::Result<()> + Send + Sync + 'static,
    ) -> Self {
        Self {
            played: Played::new(cache.join(PLAYED)),
            widgets: Widgets::new(cache.join(WIDGETS)),
            kept: Kept::new(cache),
            downloads,
            mark: Box::new(mark),
            show: Box::new(show),
        }
    }

    /// Without the mark a file is not handed over, and it does not stay.
    fn marked(&self, path: &Path) -> Result<(), String> {
        (self.mark)(path).map_err(|_| {
            let _ = fs::remove_file(path);
            NOT_MARKED.to_string()
        })
    }
}

/// The mark that a browser puts on what it downloads. With it macOS asks before a program runs,
/// and looks at it first.
#[cfg(target_os = "macos")]
fn from_outside(path: &Path) -> io::Result<()> {
    use std::process::Command;
    use std::time::{SystemTime, UNIX_EPOCH};

    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let value = format!("0081;{:x};Ortzi;", now.unwrap_or_default().as_secs());
    let marked = Command::new("/usr/bin/xattr")
        .args(["-w", "com.apple.quarantine", &value])
        .arg(path)
        .status()?;
    if marked.success() {
        Ok(())
    } else {
        Err(io::ErrorKind::Other.into())
    }
}

#[cfg(not(target_os = "macos"))]
fn from_outside(_path: &Path) -> io::Result<()> {
    Ok(())
}

fn open(path: &Path) -> io::Result<()> {
    // On macOS it ends at once, and says whether there is an app for the file. Elsewhere it can go
    // on for as long as the app that it started.
    if cfg!(target_os = "macos") {
        open::that(path)
    } else {
        open::that_detached(path)
    }
}

/// Runs off the main thread: a file takes its time. The error is fit to show.
async fn off_main<R: Runtime>(
    app: AppHandle<R>,
    work: impl FnOnce(&Files, &OrtziCore) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    let core = app.state::<Arc<Session>>().core();
    let core = core.ok_or(NOT_CONNECTED)?;
    tauri::async_runtime::spawn_blocking(move || work(&app.state::<Files>(), &core))
        .await
        .map_err(|error| error.to_string())?
}

fn in_words(error: OrtziError) -> String {
    match error {
        OrtziError::NotFound { .. } => NOT_THERE.to_string(),
        OrtziError::Invalid { reason } | OrtziError::Refused { reason } => reason,
    }
}

#[tauri::command]
pub async fn open_file<R: Runtime>(
    app: AppHandle<R>,
    conversation_id: String,
    item_id: String,
    file_id: String,
) -> Result<(), String> {
    let of = FileOf {
        conversation_id,
        item_id,
        file_id,
    };
    off_main(app, move |files, core| {
        let got = files.kept.get_to_open(core, &of).map_err(in_words)?;
        files.marked(&got)?;
        (files.show)(&got).map_err(|_| NO_APP.to_string())
    })
    .await
}

#[tauri::command]
pub async fn save_file<R: Runtime>(
    app: AppHandle<R>,
    conversation_id: String,
    item_id: String,
    file_id: String,
) -> Result<(), String> {
    let of = FileOf {
        conversation_id,
        item_id,
        file_id,
    };
    off_main(app, move |files, core| {
        let got = files.kept.get(core, &of).map_err(in_words)?;
        files.marked(&got)?;
        keep::put(&got, &files.downloads)
            .map(drop)
            .map_err(|_| NOT_SAVED.to_string())
    })
    .await
}

/// Gets a file that plays in the chat into the cache, once, and gives the address at which its
/// player asks for its bytes. The address names no path: a token that the app made.
#[tauri::command]
pub async fn media_file<R: Runtime>(
    app: AppHandle<R>,
    conversation_id: String,
    item_id: String,
    file_id: String,
) -> Result<String, String> {
    let of = FileOf {
        conversation_id,
        item_id,
        file_id,
    };
    let (sender, got) = std::sync::mpsc::channel();
    off_main(app, move |files, core| {
        let token = files.played.get(core, &of).map_err(in_words)?;
        let _ = sender.send(token);
        Ok(())
    })
    .await?;
    let token = got.recv().map_err(|error| error.to_string())?;
    // WebKit reaches the app's protocols as such; WebView2 as a host of its own.
    Ok(match cfg!(windows) {
        true => format!("http://{MEDIA}.localhost/{token}"),
        false => format!("{MEDIA}://localhost/{token}"),
    })
}

/// Where a frame loads a bot's HTML: the file got anew and locked, with the hosts that he allowed
/// for it. With it, a digest of the file: the same digest, the same file.
#[derive(serde::Serialize)]
pub struct WidgetAddress {
    url: String,
    digest: String,
}

#[tauri::command]
pub async fn widget_page<R: Runtime>(
    app: AppHandle<R>,
    conversation_id: String,
    item_id: String,
    file_id: String,
    theme: WidgetTheme,
    allowed: Vec<String>,
) -> Result<WidgetAddress, String> {
    let of = FileOf {
        conversation_id,
        item_id,
        file_id,
    };
    let (sender, got) = std::sync::mpsc::channel();
    off_main(app, move |files, core| {
        let shown = files
            .widgets
            .get(core, &of, theme, allowed)
            .map_err(in_words)?;
        let _ = sender.send(shown);
        Ok(())
    })
    .await?;
    let shown = got.recv().map_err(|error| error.to_string())?;
    Ok(WidgetAddress {
        url: match cfg!(windows) {
            true => format!("http://{WIDGET}.localhost/{}", shown.token),
            false => format!("{WIDGET}://localhost/{}", shown.token),
        },
        digest: shown.digest,
    })
}

/// Adds the protocol by which a player asks for a piece of a file that plays, and the one that
/// serves a locked page.
pub fn add<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder
        .register_asynchronous_uri_scheme_protocol(MEDIA, |context, request, responder| {
            let app = context.app_handle().clone();
            std::thread::spawn(move || responder.respond(answer(&app.state::<Files>(), &request)));
        })
        .register_uri_scheme_protocol(WIDGET, |context, request| {
            widget(&context.app_handle().state::<Files>(), &request)
        })
}

/// A locked page, with the headers that lock it.
fn widget(files: &Files, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let token = request.uri().path().trim_start_matches('/');
    let Some(page) = files.widgets.page(token) else {
        let mut none = Response::new(Vec::new());
        *none.status_mut() = StatusCode::NOT_FOUND;
        return none;
    };
    Response::builder()
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::CONTENT_SECURITY_POLICY, &page.policy)
        .header("Permissions-Policy", &page.permissions)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::REFERRER_POLICY, "no-referrer")
        .header(header::CACHE_CONTROL, "no-store")
        .header("X-DNS-Prefetch-Control", "off")
        .body(page.html.clone().into_bytes())
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

/// A piece of a file that plays, as the `Range` of the request asks for it.
fn answer(files: &Files, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let token = request.uri().path().trim_start_matches('/');
    let range = request.headers().get(header::RANGE);
    let range = range.and_then(|range| range.to_str().ok());
    let piece = files.played.file(token).and_then(|(path, mime_type)| {
        let piece = keep::piece_of(&path, range).ok()?;
        Some((piece, mime_type))
    });
    let Some((piece, mime_type)) = piece else {
        let mut none = Response::new(Vec::new());
        *none.status_mut() = StatusCode::NOT_FOUND;
        return none;
    };
    let mut response = Response::builder()
        .status(piece.status)
        .header(header::CONTENT_TYPE, mime_type)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "no-store");
    if let Some(range) = piece.content_range {
        response = response.header(header::CONTENT_RANGE, range);
    }
    response
        .body(piece.body)
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use serde_json::{Value, json};

    use super::*;
    use crate::tests::Window;

    /// The demo's chat with files.
    const CHAT: &str = "s_mer366";
    const PATIENCE: Duration = Duration::from_secs(10);

    /// Every file of an object, however deep, with the item that it is in.
    fn files_in(item: &str, value: &Value, found: &mut Vec<(Value, String)>) {
        match value {
            Value::Object(fields) if fields.contains_key("opens") => {
                let of = json!({"conversationId": CHAT, "itemId": item, "fileId": fields["id"]});
                found.push((of, fields["name"].as_str().unwrap().to_string()));
            }
            Value::Object(fields) => fields.values().for_each(|v| files_in(item, v, found)),
            Value::Array(values) => values.iter().for_each(|v| files_in(item, v, found)),
            _ => {}
        }
    }

    impl Window {
        fn items(&self) -> Vec<Value> {
            let read = json!({"method": "conversation", "params": {"conversationId": CHAT}});
            let conversation = self.call(&read).unwrap();
            conversation["items"].as_array().unwrap().clone()
        }

        /// What the window names the file of this name by.
        fn file(&self, name: &str) -> Value {
            let started = Instant::now();
            loop {
                let mut found = Vec::new();
                for item in self.items() {
                    files_in(item["id"].as_str().unwrap(), &item["body"], &mut found);
                }
                if let Some((of, _)) = found.into_iter().find(|(_, shown)| shown == name) {
                    return of;
                }
                assert!(started.elapsed() < PATIENCE, "no file {name}");
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        /// He sends a file of this name.
        fn send(&self, name: &str) {
            let file = json!({"name": name, "mimeType": "", "dataBase64": "b25l"});
            let params = json!({"conversationId": CHAT, "text": "", "attachments": [file]});
            self.call(&json!({"method": "send", "params": params}))
                .unwrap();
        }

        /// The names in Downloads, in their order.
        fn saved(&self) -> Vec<String> {
            let Ok(entries) = fs::read_dir(&self.downloads) else {
                return Vec::new();
            };
            let name = |entry: io::Result<fs::DirEntry>| entry.unwrap().file_name();
            let mut names: Vec<_> = entries.map(name).collect();
            names.sort();
            names
                .into_iter()
                .map(|n| n.into_string().unwrap())
                .collect()
        }

        /// What was done to files so far, as "mark a.pdf".
        fn done(&self) -> Vec<String> {
            let named = |(act, path): (&'static str, PathBuf)| {
                format!("{act} {}", path.file_name().unwrap().to_str().unwrap())
            };
            self.acts.try_iter().map(named).collect()
        }
    }

    /// The demo's chat with a widget.
    const SHAPED: &str = "s_ortzi_shape";

    fn theme() -> Value {
        json!({"foreground": "#111", "mutedForeground": "#666", "accent": "#35c", "border": "#ddd",
            "card": "#fff", "font": "Inter, sans-serif", "dark": false})
    }

    /// What the window names the first widget of the chat by.
    fn widget_of(window: &Window) -> Value {
        let started = Instant::now();
        loop {
            let read = json!({"method": "conversation", "params": {"conversationId": SHAPED}});
            let items = window.call(&read).unwrap()["items"].clone();
            let found = items.as_array().unwrap().iter().find_map(|item| {
                let parts = item["body"]["parts"].as_array()?;
                let widget = parts.iter().find(|part| part["type"] == "widget")?;
                Some(json!({"conversationId": SHAPED, "itemId": item["id"],
                    "fileId": widget["file"]["id"]}))
            });
            if let Some(of) = found {
                return of;
            }
            assert!(started.elapsed() < PATIENCE, "no widget");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn a_bots_html_is_served_locked_at_an_address_without_a_path() {
        let window = Window::demo();
        let mut asked = widget_of(&window);
        asked["theme"] = theme();
        asked["allowed"] = json!(["cdn.jsdelivr.net", "*", "evil.example; script-src *"]);
        let shown = window.invoke("widget_page", asked.clone()).unwrap();
        let url = shown["url"].as_str().unwrap();
        assert!(url.starts_with("widget://localhost/"), "{url}");
        let request = Request::builder().uri(url).body(Vec::new()).unwrap();
        let page = widget(&window.app.state::<Files>(), &request);
        assert_eq!(page.status(), StatusCode::OK);
        let policy = page.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(policy.starts_with("default-src 'none';"), "{policy}");
        assert!(
            policy.contains("connect-src https://cdn.jsdelivr.net;"),
            "{policy}"
        );
        assert!(policy.ends_with("sandbox allow-scripts"), "{policy}");
        assert!(
            !policy.contains('*') && !policy.contains("evil"),
            "{policy}"
        );
        assert!(
            page.headers()["permissions-policy"]
                .to_str()
                .unwrap()
                .contains("camera=()")
        );
        let html = String::from_utf8(page.body().clone()).unwrap();
        assert!(html.contains("--accent:#35c") && html.contains("Runs per day"));

        // Asked again, the file is got again: a new address, the same digest.
        let again = window.invoke("widget_page", asked).unwrap();
        assert_ne!(again["url"], shown["url"]);
        assert_eq!(again["digest"], shown["digest"]);
        let gone = Request::builder()
            .uri("widget://localhost/0123")
            .body(Vec::new())
            .unwrap();
        assert_eq!(
            widget(&window.app.state::<Files>(), &gone).status(),
            StatusCode::NOT_FOUND
        );
    }

    #[test]
    fn what_is_not_a_page_is_not_served_as_one() {
        let window = Window::demo();
        let mut asked = window.file("monday-load.pdf");
        asked["theme"] = theme();
        asked["allowed"] = json!([]);
        assert_eq!(
            window.invoke("widget_page", asked),
            Err(json!("It is not a page"))
        );
    }

    #[test]
    fn a_document_opens_in_the_systems_app_marked_as_from_outside() {
        let window = Window::demo();

        window
            .invoke("open_file", window.file("monday-load.pdf"))
            .unwrap();

        let acts: Vec<_> = window.acts.try_iter().collect();
        assert_eq!(
            acts.iter().map(|act| act.0).collect::<Vec<_>>(),
            ["mark", "show"]
        );
        assert_eq!(acts[0].1, acts[1].1);
        assert!(acts[1].1.starts_with(&window.cache), "{acts:?}");
        assert!(fs::read(&acts[1].1).unwrap().starts_with(b"%PDF"));
        assert_eq!(window.saved(), [""; 0]);
    }

    #[test]
    fn a_video_is_got_once_and_its_player_gets_it_by_range_at_an_address_without_a_path() {
        let window = Window::demo();
        let of = window.file("board-run.mp4");

        let url = window.invoke("media_file", of.clone()).unwrap();
        let url = url.as_str().unwrap().to_string();
        assert!(url.starts_with("media://localhost/"), "{url}");
        assert!(!url.contains("board-run"), "{url}");
        let again = window.invoke("media_file", of).unwrap();
        assert_eq!(again.as_str(), Some(url.as_str()));

        let request = Request::builder()
            .uri(url.as_str())
            .header(header::RANGE, "bytes=4-7")
            .body(Vec::new())
            .unwrap();
        let files = window.app.state::<Files>();
        let response = answer(&files, &request);
        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "video/mp4");
        assert_eq!(response.body(), b"ftyp");

        let other = Request::builder()
            .uri("media://localhost/0123")
            .body(Vec::new())
            .unwrap();
        assert_eq!(answer(&files, &other).status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn a_program_is_saved_and_never_opens() {
        let window = Window::demo();
        for name in ["a.pdf.command", "report\u{202E}fdp.app", "Makefile"] {
            window.send(name);
        }
        for name in [
            "clean-exports.sh",
            "a.pdf.command",
            "reportfdp.app",
            "Makefile",
        ] {
            let file = window.file(name);
            assert!(window.invoke("open_file", file.clone()).is_err(), "{name}");
            assert_eq!(window.done(), [""; 0], "{name}");

            window.invoke("save_file", file).unwrap();
            assert_eq!(window.done(), [format!("mark {name}")]);
        }
        let saved = [
            "Makefile",
            "a.pdf.command",
            "clean-exports.sh",
            "reportfdp.app",
        ];
        assert_eq!(window.saved(), saved);
    }

    #[test]
    fn a_saved_file_takes_no_place_but_its_own() {
        let window = Window::demo();
        fs::create_dir_all(&window.downloads).unwrap();
        fs::write(window.downloads.join("passwd.txt"), "his").unwrap();
        window.send("../../passwd.txt");
        window.send(".hidden.txt");

        for name in ["passwd.txt", "passwd.txt", ".hidden.txt"] {
            window.invoke("save_file", window.file(name)).unwrap();
        }

        let saved = [
            "hidden.txt",
            "passwd (1).txt",
            "passwd (2).txt",
            "passwd.txt",
        ];
        assert_eq!(window.saved(), saved);
        let content = |name: &str| fs::read_to_string(window.downloads.join(name)).unwrap();
        assert_eq!(content("passwd.txt"), "his");
        assert_eq!(content("passwd (1).txt"), "one");
    }

    #[test]
    fn what_no_item_shows_as_a_file_is_refused() {
        let window = Window::demo();
        let file = window.file("monday-load.pdf");
        let picture = window
            .items()
            .iter()
            .find_map(|item| {
                let parts = item["body"]["parts"].as_array()?;
                let part = parts.iter().find(|part| part["type"] == "unloaded")?;
                Some(json!({
                    "conversationId": CHAT, "itemId": item["id"], "fileId": part["id"],
                }))
            })
            .expect("a picture of the web");
        let with = |field: &str, value: &str| {
            let mut file = file.clone();
            file[field] = json!(value);
            file
        };
        let wrong = [
            picture,
            with("fileId", "/etc/passwd"),
            with("fileId", "https://example.com/a.pdf"),
            with("itemId", "nothing"),
            with("conversationId", "nothing"),
            window.file("orders-may.csv"),
        ];
        for of in wrong {
            for command in ["open_file", "save_file"] {
                assert!(
                    window.invoke(command, of.clone()).is_err(),
                    "{command} {of}"
                );
            }
        }
        assert_eq!(window.done(), [""; 0]);
        assert_eq!(window.saved(), [""; 0]);
    }

    #[test]
    fn a_file_that_cannot_be_marked_is_not_handed_over() {
        let window = Window::demo_without_marks();
        let file = window.file("monday-load.pdf");
        for command in ["open_file", "save_file"] {
            assert!(window.invoke(command, file.clone()).is_err(), "{command}");
        }
        assert_eq!(window.done(), [""; 0]);
        assert_eq!(window.saved(), [""; 0]);
    }
}
