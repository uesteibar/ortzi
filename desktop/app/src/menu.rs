//! The app menu of macOS: the usual one, with the app's own items under "About". "Settings…" is in
//! every build, "Check for updates…" only in one with the updater.

use tauri::menu::{Menu, MenuItem, MenuItemKind};
use tauri::{AppHandle, Builder, Emitter, Manager, Runtime};

/// The id of the item, and the name of the event that tells the window that it was chosen.
pub const SETTINGS: &str = "open-settings";
#[cfg(feature = "updater")]
pub const CHECK_UPDATES: &str = "check-updates";

/// From "About" down: the id, the words and the keys of each.
const ITEMS: &[(&str, &str, Option<&str>)] = &[
    (SETTINGS, "Settings…", Some("CmdOrCtrl+,")),
    #[cfg(feature = "updater")]
    (CHECK_UPDATES, "Check for updates…", None),
];

pub fn menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let menu = Menu::default(app)?;
    if let Some(MenuItemKind::Submenu(first)) = menu.items()?.first() {
        for (above, &(id, words, keys)) in ITEMS.iter().enumerate() {
            let item = MenuItem::with_id(app, id, words, true, keys)?;
            first.insert(&item, above + 1)?;
        }
    }
    Ok(menu)
}

/// Brings the window forward and tells it. The other items of the menu do their own work.
pub fn chosen<R: Runtime>(app: &AppHandle<R>, item: &str) {
    if ITEMS.iter().any(|&(id, ..)| id == item) {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.set_focus();
        }
        let _ = app.emit(item, ());
    }
}

/// The other systems keep their window without a menu bar.
pub fn add<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    if !cfg!(target_os = "macos") {
        return builder;
    }
    builder
        .menu(menu)
        .on_menu_event(|app, event| chosen(app, &event.id().0))
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use tauri::Listener;
    #[cfg(not(target_os = "macos"))]
    use tauri::menu::MenuItemKind;
    use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};

    use super::*;

    fn app() -> tauri::App<MockRuntime> {
        mock_builder().build(mock_context(noop_assets())).unwrap()
    }

    /// The ids of the first submenu, from the top. On macOS it is the app's own.
    #[cfg(not(target_os = "macos"))]
    fn first_submenu(menu: &Menu<MockRuntime>) -> Vec<String> {
        let items = menu.items().unwrap();
        let Some(MenuItemKind::Submenu(first)) = items.first() else {
            panic!("no submenu");
        };
        let items = first.items().unwrap();
        items.iter().map(|item| item.id().0.clone()).collect()
    }

    // macOS builds a menu on the main thread only, and a test runs on another one.
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn the_app_menu_has_its_items_under_about() {
        let app = app();

        let ids = first_submenu(&menu(app.handle()).unwrap());

        assert_eq!(ids[1], SETTINGS, "{ids:?}");
        #[cfg(feature = "updater")]
        assert_eq!(ids[2], CHECK_UPDATES, "{ids:?}");
    }

    #[test]
    fn a_chosen_item_tells_the_window_and_another_does_not() {
        let app = app();
        let (sender, heard) = channel();
        app.listen_any(SETTINGS, move |_| sender.send(()).unwrap());

        chosen(app.handle(), "quit");
        assert!(heard.try_recv().is_err());
        chosen(app.handle(), SETTINGS);
        heard.recv_timeout(Duration::from_secs(5)).unwrap();
    }
}
