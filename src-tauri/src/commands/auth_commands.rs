use crate::auth::oauth::{emit_auth_state, open_browser_login};
use crate::auth::token_store::TokenStore;
use crate::config;
use crate::models::{AppState, AuthStatePayload, LoginError};
use crate::state::{LockGlobalState, SharedState};
use tauri::{AppHandle, State};

#[tauri::command]
pub fn get_app_state(state: State<SharedState>) -> Result<AppState, String> {
    let guard = state.lock_state();
    Ok(guard.app_state.clone())
}

#[tauri::command]
pub async fn retry_connection(app: AppHandle, state: State<'_, SharedState>) -> Result<(), String> {
    let state = state.inner().clone();
    crate::ws::client::retry_once(app, state).await;
    Ok(())
}

#[tauri::command]
pub fn open_login(app: AppHandle) -> Result<(), LoginError> {
    open_browser_login(&app)
}

#[tauri::command]
pub fn get_current_user(state: State<SharedState>) -> Result<Option<CurrentUser>, String> {
    let guard = state.lock_state();
    Ok(guard.user.as_ref().map(|u| CurrentUser {
        username: u.username.clone(),
    }))
}

#[derive(serde::Serialize)]
pub struct CurrentUser {
    pub username: String,
}

#[tauri::command]
pub async fn logout(app: AppHandle, state: State<'_, SharedState>) -> Result<(), String> {
    let refresh_token = TokenStore::new(app.clone())
        .load()
        .map(|a| a.tokens.refresh_token);
    TokenStore::new(app.clone()).clear()?;
    crate::training::leave(&app, state.inner());

    crate::stream::shutdown(&app, state.inner(), true).await;

    let ws_shutdown = {
        let mut guard = state.lock_state();
        guard.app_state = AppState::Unauthenticated;
        guard.user = None;
        guard.lobby = None;
        guard.race_start_at = None;
        guard.ws_gen = guard.ws_gen.wrapping_add(1);
        guard.ws_loop_running = false;
        guard.ws_status = crate::models::WsStatus::Disconnected;
        guard.ws_shutdown.clone()
    };
    ws_shutdown.notify_waiters();

    emit_auth_state(&app, AuthStatePayload::Unauthenticated);

    if let Some(rt) = refresh_token {
        #[derive(serde::Serialize)]
        struct LogoutRequest {
            refresh_token: String,
        }

        let _ = crate::api::client::shared_http()
            .post(config::api_url(config::AUTH_LOGOUT_PATH))
            .json(&LogoutRequest { refresh_token: rt })
            .send()
            .await;
    }

    Ok(())
}
