//! The app's next release. A build made from a release tag has the `updater` feature: the window
//! asks here for a newer release and, on the owner's press, has it installed. Every other build has
//! none of that and only answers `app_about`.

use serde::Serialize;
use tauri::{AppHandle, Runtime};

#[cfg(feature = "updater")]
pub use release::add;

#[derive(Serialize)]
pub struct About {
    version: String,
    /// This build looks for releases.
    updates: bool,
}

#[tauri::command]
pub fn app_about<R: Runtime>(app: AppHandle<R>) -> About {
    About {
        version: app.package_info().version.to_string(),
        updates: cfg!(feature = "updater"),
    }
}

#[cfg(feature = "updater")]
pub mod release {
    use std::sync::Mutex;
    use std::time::Duration;

    use serde::Serialize;
    use serde_json::Value;
    use tauri::menu::{Menu, MenuItem, MenuItemKind};
    use tauri::{AppHandle, Builder, Emitter, Manager, Runtime, State};
    use tauri_plugin_updater::{Update, UpdaterExt};

    /// The menu item was chosen.
    const CHECK_EVENT: &str = "check-updates";
    /// How much of the download is here, in percent.
    const PROGRESS_EVENT: &str = "update-progress";
    const CHECK_ITEM: &str = "check-updates";
    const CHECK_PATIENCE: Duration = Duration::from_secs(30);
    const DOWNLOAD_PATIENCE: Duration = Duration::from_secs(10 * 60);

    /// The release that the last check found, kept until it is installed.
    #[derive(Default)]
    pub struct Found(Mutex<Option<Update>>);

    #[derive(Serialize)]
    pub struct Offer {
        version: String,
        /// The changelog of the new release, as `latest.json` carries it.
        releases: Value,
    }

    #[tauri::command]
    pub async fn update_check<R: Runtime>(
        app: AppHandle<R>,
        found: State<'_, Found>,
    ) -> Result<Option<Offer>, String> {
        let update = app
            .updater_builder()
            .timeout(CHECK_PATIENCE)
            .build()
            .map_err(|error| error.to_string())?
            .check()
            .await
            .map_err(|error| error.to_string())?;
        let offer = update.as_ref().map(|update| Offer {
            version: update.version.clone(),
            releases: update.raw_json["releases"].clone(),
        });
        *found.0.lock().unwrap() = update;
        Ok(offer)
    }

    /// Downloads the release that was found, checks its signature, puts it in the app's place and
    /// restarts. A failure leaves the app as it was.
    #[tauri::command]
    pub async fn update_install<R: Runtime>(
        app: AppHandle<R>,
        found: State<'_, Found>,
    ) -> Result<(), String> {
        let found = found.0.lock().unwrap().clone();
        let mut update = found.ok_or("There is no release to install. Check again.")?;
        update.timeout = Some(DOWNLOAD_PATIENCE);
        let mut here = 0;
        let mut said = None;
        let progress = app.clone();
        let bytes = update
            .download(
                move |chunk, total| {
                    here += chunk as u64;
                    let percent = total.filter(|total| *total > 0).map(|all| here * 100 / all);
                    if percent != said {
                        said = percent;
                        let _ = progress.emit(PROGRESS_EVENT, percent);
                    }
                },
                || {},
            )
            .await
            .map_err(|error| format!("The download failed: {error}"))?;
        tauri::async_runtime::spawn_blocking(move || update.install(bytes))
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| format!("The install failed: {error}"))?;
        app.request_restart();
        Ok(())
    }

    /// The app menu of macOS, with the check under "About".
    fn menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
        let menu = Menu::default(app)?;
        let check = MenuItem::with_id(app, CHECK_ITEM, "Check for updates…", true, None::<&str>)?;
        if let Some(MenuItemKind::Submenu(first)) = menu.items()?.first() {
            first.insert(&check, 1)?;
        }
        Ok(menu)
    }

    pub fn add<R: Runtime>(builder: Builder<R>) -> Builder<R> {
        builder
            .plugin(tauri_plugin_updater::Builder::new().build())
            .manage(Found::default())
            .menu(menu)
            .on_menu_event(|app, event| {
                if event.id() == CHECK_ITEM {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.set_focus();
                    }
                    let _ = app.emit(CHECK_EVENT, ());
                }
            })
    }
}
