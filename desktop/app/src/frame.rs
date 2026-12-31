//! The size and the place of the window, and whether it is maximized: Tauri's window-state plugin
//! keeps them and gives them back at the next start. Without any kept, `tauri.conf.json` says how
//! the window opens.

use tauri::{App, Builder, LogicalSize, Manager, Runtime};
use tauri_plugin_window_state::StateFlags;

pub fn add<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    let kept = StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED;
    let plugin = tauri_plugin_window_state::Builder::new().with_state_flags(kept);
    builder.plugin(plugin.build())
}

/// The kept size is in the pixels of the screen that the window was on. On a denser screen it can
/// come out under the minimum, and a size that code sets is not held to that.
pub fn hold_minimum<R: Runtime>(app: &App<R>) -> tauri::Result<()> {
    for config in &app.config().app.windows {
        let Some(window) = app.get_webview_window(&config.label) else {
            continue;
        };
        let min = LogicalSize::new(
            config.min_width.unwrap_or(0.0),
            config.min_height.unwrap_or(0.0),
        );
        let size = window.inner_size()?.to_logical(window.scale_factor()?);
        if let Some(size) = raised(size, min) {
            window.set_size(size)?;
        }
    }
    Ok(())
}

/// The size that `size` must grow to, when it is under `min`.
fn raised(size: LogicalSize<f64>, min: LogicalSize<f64>) -> Option<LogicalSize<f64>> {
    let held = LogicalSize::new(size.width.max(min.width), size.height.max(min.height));
    (held != size).then_some(held)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_under_the_minimum_grows_to_it() {
        let min = LogicalSize::new(900.0, 600.0);
        let at = |width, height| raised(LogicalSize::new(width, height), min);

        assert_eq!(at(640.0, 400.0), Some(min));
        assert_eq!(at(1000.0, 400.0), Some(LogicalSize::new(1000.0, 600.0)));
        assert_eq!(at(900.0, 600.0), None);
        assert_eq!(at(1600.0, 1000.0), None);
    }
}
