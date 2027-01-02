//! Desktop notifications: wraps `tauri-plugin-notification` behind a testable backend, keeps one
//! stable numeric id per conversation so updates replace in place, removes closed notices, and
//! brings the main window to front on click.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use tauri::plugin::PermissionState;
use tauri::{App, AppHandle, Builder, Emitter, Manager, Runtime, State};
use tauri_plugin_notification::NotificationExt;

/// Emitted to the window with the conversation id when the user clicks a notification.
pub const OPEN_NOTIFICATION_EVENT: &str = "open-notification";

#[cfg(target_os = "macos")]
const MACOS_NOTIFICATION_SETTINGS_URL: &str =
    "x-apple.systempreferences:com.apple.Notifications-Settings.extension";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    #[default]
    Granted,
    Denied,
    Prompt,
}

impl From<PermissionState> for Permission {
    fn from(state: PermissionState) -> Self {
        match state {
            PermissionState::Granted => Permission::Granted,
            PermissionState::Denied => Permission::Denied,
            PermissionState::Prompt | PermissionState::PromptWithRationale => Permission::Prompt,
        }
    }
}

/// Platform notification operations, replaced by a stand-in in tests.
pub trait Backend: Send + Sync {
    /// Whether posting with the same id replaces an existing banner in place.
    /// False on macOS with `tauri-plugin-notification` 2.8.1 (which would post a second banner).
    fn replaces_in_place(&self) -> bool;
    fn permission(&self) -> Result<Permission, String>;
    fn request_permission(&self) -> Result<Permission, String>;
    fn show(&self, id: i32, title: &str, body: &str, alert: bool) -> Result<(), String>;
    fn remove(&self, id: i32) -> Result<(), String>;
    fn open_settings(&self) -> Result<(), String>;
}

struct PluginBackend<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> Backend for PluginBackend<R> {
    fn replaces_in_place(&self) -> bool {
        !cfg!(target_os = "macos")
    }
    fn permission(&self) -> Result<Permission, String> {
        self.app
            .notification()
            .permission_state()
            .map(Permission::from)
            .map_err(|error| error.to_string())
    }

    fn request_permission(&self) -> Result<Permission, String> {
        self.app
            .notification()
            .request_permission()
            .map(Permission::from)
            .map_err(|error| error.to_string())
    }

    fn show(&self, id: i32, title: &str, body: &str, alert: bool) -> Result<(), String> {
        let mut builder = self
            .app
            .notification()
            .builder()
            .id(id)
            .title(title)
            .body(body);
        if alert {
            builder = builder.sound("default");
        }
        builder.show().map_err(|error| error.to_string())
    }

    fn remove(&self, id: i32) -> Result<(), String> {
        self.app
            .notification()
            .remove_active(vec![id])
            .map_err(|error| error.to_string())
    }

    fn open_settings(&self) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            open::that_detached(MACOS_NOTIFICATION_SETTINGS_URL).map_err(|error| error.to_string())
        }
        #[cfg(not(target_os = "macos"))]
        {
            Ok(())
        }
    }
}

#[derive(Default)]
struct IdMap {
    next_id: i32,
    by_conv: HashMap<String, i32>,
    by_id: HashMap<i32, String>,
    /// Conversations that currently have a notification up (shown and not removed since).
    up: HashSet<String>,
}

pub struct Notifications {
    backend: Box<dyn Backend>,
    ids: Mutex<IdMap>,
}

impl Notifications {
    pub fn new(backend: impl Backend + 'static) -> Self {
        Self {
            backend: Box::new(backend),
            ids: Mutex::new(IdMap::default()),
        }
    }

    pub fn system<R: Runtime>(app: AppHandle<R>) -> Self {
        Self::new(PluginBackend { app })
    }

    fn ids(&self) -> std::sync::MutexGuard<'_, IdMap> {
        self.ids.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Stable numeric id for `conversation_id`, so later shows replace in place.
    fn id_for(&self, conversation_id: &str) -> i32 {
        let mut ids = self.ids();
        if let Some(&id) = ids.by_conv.get(conversation_id) {
            return id;
        }
        ids.next_id = ids.next_id.saturating_add(1);
        let id = ids.next_id;
        ids.by_conv.insert(conversation_id.to_string(), id);
        ids.by_id.insert(id, conversation_id.to_string());
        id
    }

    fn existing_id(&self, conversation_id: &str) -> Option<i32> {
        self.ids().by_conv.get(conversation_id).copied()
    }

    fn is_up(&self, conversation_id: &str) -> bool {
        self.ids().up.contains(conversation_id)
    }

    fn mark_up(&self, conversation_id: &str) {
        self.ids().up.insert(conversation_id.to_string());
    }

    fn mark_down(&self, conversation_id: &str) {
        self.ids().up.remove(conversation_id);
    }

    pub fn conversation_for(&self, id: i32) -> Option<String> {
        self.ids().by_id.get(&id).cloned()
    }
}

/// Registers the Tauri notification plugin.
pub fn add<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder.plugin(tauri_plugin_notification::init())
}

/// Installs the live backend and listens for clicks on notifications.
pub fn setup<R: Runtime>(app: &App<R>) -> tauri::Result<()> {
    app.manage(Notifications::system(app.handle().clone()));
    let handle = app.handle().clone();
    let _ = app.notification().on_action(move |performed| {
        if performed.action_id() == "tap"
            && let Some(id) = performed.notification().map(|n| n.id())
        {
            clicked(&handle, id);
        }
    });
    Ok(())
}

/// Brings the main window to front and asks it to open the notification's conversation.
pub fn clicked<R: Runtime>(app: &AppHandle<R>, id: i32) {
    let Some(conversation_id) = app.state::<Notifications>().conversation_for(id) else {
        return;
    };
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    let _ = app.emit(OPEN_NOTIFICATION_EVENT, conversation_id);
}

#[tauri::command]
pub fn notification_permission(state: State<'_, Notifications>) -> Result<Permission, String> {
    state.backend.permission()
}

#[tauri::command]
pub fn notification_request_permission(
    state: State<'_, Notifications>,
) -> Result<Permission, String> {
    state.backend.request_permission()
}

#[tauri::command]
pub fn notification_show(
    state: State<'_, Notifications>,
    conversation_id: String,
    title: String,
    body: String,
    alert: bool,
) -> Result<(), String> {
    if !state.backend.replaces_in_place() && !alert && state.is_up(&conversation_id) {
        return Ok(());
    }
    let id = state.id_for(&conversation_id);
    state.backend.show(id, &title, &body, alert)?;
    state.mark_up(&conversation_id);
    Ok(())
}

#[tauri::command]
pub fn notification_remove(
    state: State<'_, Notifications>,
    conversation_id: String,
) -> Result<(), String> {
    state.mark_down(&conversation_id);
    if let Some(id) = state.existing_id(&conversation_id) {
        state.backend.remove(id)?;
    }
    Ok(())
}

#[tauri::command]
pub fn notification_open_settings(state: State<'_, Notifications>) -> Result<(), String> {
    state.backend.open_settings()
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use tauri::Listener;
    use tauri::test::{mock_builder, mock_context, noop_assets};

    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Call {
        Permission,
        RequestPermission,
        Show {
            id: i32,
            title: String,
            body: String,
            alert: bool,
        },
        Remove(i32),
        OpenSettings,
    }

    #[derive(Clone)]
    struct FakeBackend {
        replaces_in_place: bool,
        calls: Arc<Mutex<Vec<Call>>>,
        permission: Arc<Mutex<Permission>>,
    }

    impl FakeBackend {
        fn new(replaces_in_place: bool) -> Self {
            Self {
                replaces_in_place,
                calls: Arc::new(Mutex::new(Vec::new())),
                permission: Arc::new(Mutex::new(Permission::Granted)),
            }
        }
    }

    impl Default for FakeBackend {
        fn default() -> Self {
            Self::new(true)
        }
    }

    impl Backend for FakeBackend {
        fn replaces_in_place(&self) -> bool {
            self.replaces_in_place
        }
        fn permission(&self) -> Result<Permission, String> {
            self.calls.lock().unwrap().push(Call::Permission);
            Ok(*self.permission.lock().unwrap())
        }

        fn request_permission(&self) -> Result<Permission, String> {
            self.calls.lock().unwrap().push(Call::RequestPermission);
            Ok(*self.permission.lock().unwrap())
        }

        fn show(&self, id: i32, title: &str, body: &str, alert: bool) -> Result<(), String> {
            self.calls.lock().unwrap().push(Call::Show {
                id,
                title: title.to_string(),
                body: body.to_string(),
                alert,
            });
            Ok(())
        }

        fn remove(&self, id: i32) -> Result<(), String> {
            self.calls.lock().unwrap().push(Call::Remove(id));
            Ok(())
        }

        fn open_settings(&self) -> Result<(), String> {
            self.calls.lock().unwrap().push(Call::OpenSettings);
            Ok(())
        }
    }

    #[test]
    fn show_reuses_id_per_conversation_remove_clears_it_and_click_emits_open_event() {
        let fake = FakeBackend::default();
        let app = mock_builder().build(mock_context(noop_assets())).unwrap();
        app.manage(Notifications::new(fake.clone()));

        let state = app.state::<Notifications>();
        notification_show(
            state.clone(),
            "s_1".into(),
            "Alpha wants approval".into(),
            "rm -rf ./x".into(),
            true,
        )
        .unwrap();
        // Second show for same conversation reuses id 1 with alert=false.
        notification_show(
            state.clone(),
            "s_1".into(),
            "Alpha wants approval (2)".into(),
            "rm -rf ./y".into(),
            false,
        )
        .unwrap();
        // Another conversation gets id 2.
        notification_show(
            state.clone(),
            "c_alpha".into(),
            "Alpha".into(),
            "Done.".into(),
            true,
        )
        .unwrap();

        // Clicking notification 1 emits `open-notification` with "s_1".
        let (tx, rx) = channel::<String>();
        app.listen_any(OPEN_NOTIFICATION_EVENT, move |event| {
            let id: String = serde_json::from_str(event.payload()).unwrap();
            let _ = tx.send(id);
        });
        clicked(app.handle(), 1);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), "s_1");

        // Remove clears id 1, and removing an unknown conversation is a no-op.
        notification_remove(state.clone(), "s_1".into()).unwrap();
        notification_remove(state.clone(), "unknown".into()).unwrap();
        notification_open_settings(state.clone()).unwrap();

        assert_eq!(
            *fake.calls.lock().unwrap(),
            vec![
                Call::Show {
                    id: 1,
                    title: "Alpha wants approval".into(),
                    body: "rm -rf ./x".into(),
                    alert: true,
                },
                Call::Show {
                    id: 1,
                    title: "Alpha wants approval (2)".into(),
                    body: "rm -rf ./y".into(),
                    alert: false,
                },
                Call::Show {
                    id: 2,
                    title: "Alpha".into(),
                    body: "Done.".into(),
                    alert: true,
                },
                Call::Remove(1),
                Call::OpenSettings,
            ]
        );
    }

    #[test]
    fn macos_suppresses_silent_update_while_up_and_posts_again_after_remove() {
        let fake = FakeBackend::new(false);
        let app = mock_builder().build(mock_context(noop_assets())).unwrap();
        app.manage(Notifications::new(fake.clone()));

        let state = app.state::<Notifications>();
        // Initial alerting notice posts.
        notification_show(
            state.clone(),
            "s_1".into(),
            "Alpha wants approval".into(),
            "rm -rf ./x".into(),
            true,
        )
        .unwrap();
        // Silent update while still up on macOS posts nothing (would be a second banner).
        notification_show(
            state.clone(),
            "s_1".into(),
            "Alpha wants approval (2)".into(),
            "rm -rf ./y".into(),
            false,
        )
        .unwrap();
        // An alerting update (e.g. after 2 minutes) still posts with sound.
        notification_show(
            state.clone(),
            "s_1".into(),
            "Alpha needs sudo".into(),
            "Password for sudo: apt update".into(),
            true,
        )
        .unwrap();
        // Removing clears the "up" state, so a subsequent silent notice for a new request posts.
        notification_remove(state.clone(), "s_1".into()).unwrap();
        notification_show(
            state.clone(),
            "s_1".into(),
            "Alpha asks".into(),
            "Which colour?".into(),
            false,
        )
        .unwrap();

        assert_eq!(
            *fake.calls.lock().unwrap(),
            vec![
                Call::Show {
                    id: 1,
                    title: "Alpha wants approval".into(),
                    body: "rm -rf ./x".into(),
                    alert: true,
                },
                Call::Show {
                    id: 1,
                    title: "Alpha needs sudo".into(),
                    body: "Password for sudo: apt update".into(),
                    alert: true,
                },
                Call::Remove(1),
                Call::Show {
                    id: 1,
                    title: "Alpha asks".into(),
                    body: "Which colour?".into(),
                    alert: false,
                },
            ]
        );
    }
}
