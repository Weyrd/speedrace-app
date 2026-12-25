use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, UserAttentionType, WebviewWindow};

use crate::logging::{info, warn};
use crate::storage::{self, Folders};
use crate::stream;

const EXIT_LIMIT: Duration = Duration::from_secs(5);

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}

pub fn show(app: &AppHandle) {
    if let Some(window) = main_window(app) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn hide(app: &AppHandle) {
    if let Some(window) = main_window(app) {
        let _ = window.hide();
    }
}

pub fn minimize(app: &AppHandle) {
    let hint = app.state::<Folders>().tray_hint();
    if hint.exists() {
        hide(app);
        return;
    }
    if let Err(e) = storage::write(&hint, b"1") {
        warn!("tray hint not remembered: {e}");
    }
    if let Some(window) = main_window(app) {
        let _ = window.unminimize();
        let _ = window.emit("window:tray_hint", ());
    }
}

pub fn ask_attention(app: &AppHandle) {
    if let Some(window) = main_window(app) {
        let _ = window.request_user_attention(Some(UserAttentionType::Informational));
    }
}

pub fn quit(app: &AppHandle) {
    app.exit(0);
}

pub fn before_exit(app: &AppHandle) {
    let closed = tauri::async_runtime::block_on(async {
        tokio::time::timeout(EXIT_LIMIT, stream::close(app)).await
    });
    if closed.is_err() {
        warn!("video still open after {} s", EXIT_LIMIT.as_secs());
    }
    info!("Speedrace closed");
}

#[cfg(target_os = "macos")]
pub fn add_tray(_: &AppHandle) -> tauri::Result<()> {
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub fn add_tray(app: &AppHandle) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    const SHOW: &str = "show";
    const QUIT: &str = "quit";

    let show_item = MenuItem::with_id(app, SHOW, "Show", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, QUIT, "Quit", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::new()
        .tooltip("Speedrace")
        .menu(&Menu::with_items(app, &[&show_item, &quit_item])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            SHOW => show(app),
            QUIT => quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn toggle(app: &AppHandle) {
    let is_visible = main_window(app).is_some_and(|window| window.is_visible().unwrap_or(false));
    if is_visible {
        hide(app);
    } else {
        show(app);
    }
}
