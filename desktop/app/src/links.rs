//! Links in a reply. The one thing the window may open outside itself is a web page, in the
//! system's browser, and the window itself never leaves the app.

use std::io;

use tauri::plugin::{self, TauriPlugin};
use tauri::{Manager, Runtime, State, Url};

const NOT_A_WEB_PAGE: &str = "Only web pages open from a reply";
/// The scheme of the app's own pages.
const APP_SCHEME: &str = "tauri";

type Show = dyn Fn(&str) -> io::Result<()> + Send + Sync;

/// What shows a web page: the system's browser, or a stand-in in a test.
pub struct Browser(Box<Show>);

impl Browser {
    pub fn new(show: impl Fn(&str) -> io::Result<()> + Send + Sync + 'static) -> Self {
        Self(Box::new(show))
    }

    pub fn system() -> Self {
        Self::new(|url| open::that_detached(url))
    }
}

#[tauri::command]
pub fn open_link(browser: State<'_, Browser>, url: String) -> Result<(), String> {
    let page = Url::parse(&url)
        .ok()
        .filter(|page| matches!(page.scheme(), "http" | "https"))
        .ok_or(NOT_A_WEB_PAGE)?;
    (browser.0)(page.as_str()).map_err(|error| error.to_string())
}

/// Refuses every navigation away from the app's own pages: a menu or a drop could ask for one.
pub fn stay_in_the_app<R: Runtime>() -> TauriPlugin<R> {
    plugin::Builder::new("links")
        .on_navigation(|webview, url| {
            let config = webview.config();
            let dev = config.build.dev_url.as_ref().filter(|_| tauri::is_dev());
            is_own_page(url, dev)
        })
        .build()
}

/// `dev` is the address of the UI's development server, while the app runs from it.
fn is_own_page(url: &Url, dev: Option<&Url>) -> bool {
    url.scheme() == APP_SCHEME || dev.is_some_and(|dev| dev.origin() == url.origin())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    #[test]
    fn the_window_stays_on_the_apps_own_pages() {
        let dev = url("http://127.0.0.1:5173");
        assert!(is_own_page(&url("tauri://localhost/index.html"), None));
        assert!(is_own_page(&url("http://127.0.0.1:5173/"), Some(&dev)));
        for elsewhere in [
            "http://127.0.0.1:5173/",
            "https://example.com/",
            "file:///etc/passwd",
            "ortzi://x",
        ] {
            assert!(!is_own_page(&url(elsewhere), None), "{elsewhere}");
        }
        assert!(!is_own_page(&url("https://example.com/"), Some(&dev)));
    }
}
