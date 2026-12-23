use crate::state::SharedState;
use tauri::{AppHandle, State};

#[tauri::command]
pub fn reset_training_attempt(app: AppHandle, state: State<SharedState>) {
    crate::training::reset_by_player(&app, state.inner());
}

#[tauri::command]
pub fn end_training(app: AppHandle, state: State<SharedState>) {
    crate::training::end_by_player(&app, state.inner());
}
