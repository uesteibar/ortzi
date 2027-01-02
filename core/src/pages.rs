//! The pages that a bot opens with its tool `desktop_preview`, which another app shows in a tab of
//! its own. Here a page is a card in the chat, where the bot opened it.

use reqwest::Url;
use serde_json::Value;

use crate::chat_files::id_of;
use crate::files;
use crate::parts::path_of;
use crate::view::{FileKind, FileRef, Page, PageKind};

const TOOL: &str = "desktop_preview";
/// The tool that calls other ones, which the gateway keeps out of the list of the model.
const BRIDGE: &str = "tool_call";
const OPEN: &str = "open";

/// A page that a call opens, with the path of its file on the gateway's machine.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Opened {
    pub page: Page,
    pub path: Option<String>,
}

/// The page that a call of a tool opens. `None`: it opens none, as `close` does.
pub(crate) fn opened(tool: &str, args: &Value) -> Option<Opened> {
    let args = match tool {
        TOOL => args,
        BRIDGE => {
            let calls = args["calls"].as_array()?;
            let call = calls.iter().find(|call| call["name"] == TOOL)?;
            &call["arguments"]
        }
        _ => return None,
    };
    // A small model writes the arguments as a text.
    let read = args
        .as_str()
        .and_then(|text| serde_json::from_str(text).ok());
    let args = read.as_ref().unwrap_or(args);
    if args["action"].as_str().unwrap_or(OPEN) != OPEN {
        return None;
    }
    let url = args["url"]
        .as_str()
        .map(str::trim)
        .filter(|url| !url.is_empty())?;
    let label = args["label"]
        .as_str()
        .map(str::trim)
        .filter(|l| !l.is_empty());
    page_of(url, label)
}

fn page_of(url: &str, label: Option<&str>) -> Option<Opened> {
    let named = |name: String| label.map_or(name, files::shown_name);
    if let Some(path) = path_of(url) {
        let name = files::shown_name(&path);
        let file = FileRef {
            id: id_of(&path),
            mime_type: files::type_of(&name).to_string(),
            kind: FileKind::File,
            size_bytes: None,
            image: None,
            opens: files::opens(&name),
            gone: None,
            name: name.clone(),
        };
        let kind = match files::is_html(&path) {
            true => PageKind::Html { file },
            false => PageKind::File { file },
        };
        let page = Page {
            label: named(name),
            kind,
        };
        return Some(Opened {
            page,
            path: Some(path),
        });
    }
    let address = Url::parse(url).ok()?;
    if !matches!(address.scheme(), "http" | "https") {
        return None;
    }
    let host = address.host_str()?.to_string();
    let url = address.to_string();
    let kind = match is_local(&host) {
        true => PageKind::Local { address: url },
        false => PageKind::Web { address: url },
    };
    Some(Opened {
        page: Page {
            label: named(host),
            kind,
        },
        path: None,
    })
}

/// Whether a host is the machine itself, where the gateway runs.
fn is_local(host: &str) -> bool {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let host = host.to_ascii_lowercase();
    host == "localhost"
        || host.ends_with(".localhost")
        || host == "::1"
        || host == "0.0.0.0"
        || host.starts_with("127.")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn kind(tool: &str, args: Value) -> Option<(String, &'static str, String)> {
        let opened = opened(tool, &args)?;
        let (kind, what) = match opened.page.kind {
            PageKind::Html { file } => ("html", file.name),
            PageKind::File { file } => ("file", file.name),
            PageKind::Web { address } => ("web", address),
            PageKind::Local { address } => ("local", address),
        };
        Some((opened.page.label, kind, what))
    }

    #[test]
    fn a_page_is_a_file_of_html_a_file_or_an_address() {
        let open = |url: &str| json!({"action": "open", "url": url});
        let cases = [
            (
                open("/w/runs.html"),
                Some(("runs.html", "html", "runs.html")),
            ),
            (
                open("file:///w/my%20page.htm"),
                Some(("my page.htm", "html", "my page.htm")),
            ),
            (open("/w/runs.csv"), Some(("runs.csv", "file", "runs.csv"))),
            (
                open("https://example.com/a?b=1"),
                Some(("example.com", "web", "https://example.com/a?b=1")),
            ),
            (
                open("http://localhost:5173/"),
                Some(("localhost", "local", "http://localhost:5173/")),
            ),
            (
                open("http://127.0.0.1:8080"),
                Some(("127.0.0.1", "local", "http://127.0.0.1:8080/")),
            ),
            (open("javascript:alert(1)"), None),
            (open("x"), None),
            (json!({"action": "close"}), None),
        ];
        for (args, want) in cases {
            let got = kind(TOOL, args.clone());
            let want = want.map(|(l, k, w)| (l.to_string(), k, w.to_string()));
            assert_eq!(got, want, "{args}");
        }
    }

    #[test]
    fn a_page_keeps_its_label_and_comes_through_the_bridge() {
        let args = json!({"calls": [
            {"name": "web_search", "arguments": {"query": "x"}},
            {"name": TOOL, "arguments": "{\"action\":\"open\",\"url\":\"/w/a.html\",\"label\":\"Dashboard mockup\"}"},
        ]});
        assert_eq!(
            kind(BRIDGE, args),
            Some(("Dashboard mockup".to_string(), "html", "a.html".to_string()))
        );
        assert_eq!(kind("terminal", json!({"url": "/w/a.html"})), None);
    }
}
