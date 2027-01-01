use tauri::ipc::Invoke;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::account::{self, SignOut};
use crate::logging::record;
use crate::race;
use crate::replay::upload;
use crate::settings::{self, Settings};
use crate::state::{change, read};
use crate::stream::{
    self,
    sources::{self, CaptureSource, MonitorInfo, WindowInfo},
    thumbs, StreamError,
};
use crate::view::{view, AppView};
use crate::{clock, report, server::socket, training, window};

pub fn handler() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        get_view,
        login,
        logout,
        retry_connection,
        publish,
        stop_stream,
        finish,
        reset_timer,
        forfeit,
        leave_result,
        abandon_upload,
        retry_upload,
        reset_attempt,
        end_training,
        measure_clock,
        set_settings,
        pause_shortcut,
        set_source,
        list_monitors,
        list_windows,
        capture_supported,
        monitor_thumb,
        window_thumb,
        pick_replay_dir,
        open_replay_dir,
        hide_to_tray,
        debug_report,
        log_error,
    ]
}

#[tauri::command]
fn get_view(app: AppHandle) -> AppView {
    read(&app, view)
}

#[tauri::command]
fn login(app: AppHandle) -> Result<(), String> {
    account::login::open(&app)
}

#[tauri::command]
fn logout(app: AppHandle) -> Result<(), String> {
    account::sign_out(&app, SignOut::ByPlayer).map_err(|e| e.to_string())
}

#[tauri::command]
fn retry_connection(app: AppHandle) {
    socket::connect(&app);
}

#[tauri::command]
async fn publish(app: AppHandle, lobby_id: String) -> Result<(), StreamError> {
    stream::publish(&app, &lobby_id).await
}

#[tauri::command]
async fn stop_stream(app: AppHandle, lobby_id: String) -> Result<(), String> {
    stream::stop_live(&app, &lobby_id).await
}

#[tauri::command]
fn finish(app: AppHandle, lobby_id: String) {
    race::finish_by_hand(&app, &lobby_id);
}

#[tauri::command]
fn reset_timer(app: AppHandle, lobby_id: String) {
    race::reset_timer(&app, &lobby_id);
}

#[tauri::command]
async fn forfeit(app: AppHandle, lobby_id: String) -> Result<(), String> {
    let result = race::forfeit(&app, &lobby_id).await;
    result.map_err(|e| format!("{e:?}"))
}

#[tauri::command]
fn leave_result(app: AppHandle) {
    race::leave_result(&app);
}

#[tauri::command]
fn abandon_upload(app: AppHandle, lobby_id: String) -> Result<(), String> {
    upload::abandon(&app, &lobby_id)
}

#[tauri::command]
fn retry_upload(app: AppHandle, lobby_id: String) -> Result<(), String> {
    upload::try_again(&app, &lobby_id)
}

#[tauri::command]
fn reset_attempt(app: AppHandle) {
    training::reset_attempt(&app);
}

#[tauri::command]
fn end_training(app: AppHandle) {
    training::end(&app);
}

#[tauri::command]
fn measure_clock(app: AppHandle) {
    clock::measure(&app);
}

#[tauri::command]
fn set_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    settings::set(&app, settings)
}

#[tauri::command]
fn pause_shortcut(app: AppHandle, paused: bool) {
    change(&app, |state| state.shortcut_paused = paused);
}

#[tauri::command]
async fn set_source(app: AppHandle, source: CaptureSource) {
    let is_same = change(&app, |state| {
        std::mem::replace(&mut state.source, source.clone()) == source
    });
    settings::save(&app);
    if is_same {
        stream::forget_failed_preview(&app).await;
    }
}

#[tauri::command]
async fn list_monitors() -> Result<Vec<MonitorInfo>, String> {
    sources::list_monitors()
}

#[tauri::command]
async fn list_windows() -> Result<Vec<WindowInfo>, String> {
    sources::list_windows()
}

#[tauri::command]
fn capture_supported() -> bool {
    cfg!(windows)
}

#[tauri::command]
async fn monitor_thumb(index: u32) -> Result<String, String> {
    thumbs::monitor(index).await
}

#[tauri::command]
async fn window_thumb(hwnd: u64) -> Result<String, String> {
    thumbs::window(hwnd).await
}

#[tauri::command]
async fn pick_replay_dir(app: AppHandle) -> Option<String> {
    let (send, picked) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |folder| {
        let _ = send.send(folder);
    });
    let folder = picked.await.ok()??.into_path().ok()?;
    Some(folder.to_string_lossy().into_owned())
}

#[tauri::command]
fn open_replay_dir(app: AppHandle) -> Result<(), String> {
    let folder = read(&app, |state| state.settings.replay_dir.clone());
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let opened = app.opener().open_path(folder, None::<&str>);
    opened.map_err(|e| e.to_string())
}

#[tauri::command]
fn hide_to_tray(app: AppHandle) {
    window::hide(&app);
}

#[tauri::command]
async fn debug_report(app: AppHandle) -> String {
    report::build(&app).await
}

#[tauri::command]
fn log_error(message: String) {
    record("ERROR", "react", format_args!("{message}"));
}
