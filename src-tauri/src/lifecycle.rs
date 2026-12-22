use crate::api::lobby::fetch_current_lobby;
use crate::auth::oauth::emit_auth_state;
use crate::auth::refresh::RefreshError;
use crate::auth::token_store::TokenStore;
use crate::events::{APP_STATE, WS_LOBBY_SETUP};
use crate::logging::{mlog, LogCat};
use crate::models::{AppState, AuthStatePayload, AuthUser, LobbySetup, LobbyStatus, PlayerStatus};
use crate::state::{LockGlobalState, SharedState};
use crate::ws::messages::LobbyClosedMsg;
use tauri::AppHandle;
use tauri::Emitter;

pub async fn fetch_and_apply_current_lobby(
    app: &AppHandle,
    state: &SharedState,
) -> Option<(LobbySetup, bool)> {
    let current = fetch_current_lobby(app).await;
    match current {
        Some(lobby_resp) => {
            let player_done = matches!(
                lobby_resp.player_status,
                PlayerStatus::Finished | PlayerStatus::Forfeited
            );
            {
                let mut guard = state.lock_state();
                guard.app_state = if player_done {
                    AppState::Finished
                } else {
                    LobbyStatus::to_app_state(&lobby_resp.lobby_status)
                };
                guard.race_start_at = lobby_resp.race_start_at_ms;
                guard.lobby = Some(lobby_resp.clone());
            }
            Some((lobby_resp, player_done))
        }
        None => {
            let mut guard = state.lock_state();
            if guard.app_state != AppState::Unauthenticated {
                guard.app_state = AppState::Idle;
                guard.lobby = None;
                guard.race_start_at = None;
                drop(guard);
                let _ = app.emit(APP_STATE, AppState::Idle);
            }
            None
        }
    }
}

pub fn broadcast_lobby_restore(
    app: &AppHandle,
    state: &SharedState,
    lobby: &LobbySetup,
    player_done: bool,
) {
    let app_state = state.lock_state().app_state.clone();
    let _ = app.emit(APP_STATE, &app_state);
    let _ = app.emit(WS_LOBBY_SETUP, lobby);
    crate::stream::preview::ensure_for_phase(app, state);
    if !player_done {
        if app_state != AppState::RaceInProgress {
            state.lock_state().last_autosplit_reported = None;
            let app = app.clone();
            let state = state.clone();
            tauri::async_runtime::spawn(async move {
                crate::ws::handler::report_autosplit_state(&app, &state).await;
            });
        }
        crate::ws::handler::resume_lobby_resources(app, state, lobby);
    }
}

pub async fn sync_current_lobby(app: &AppHandle, state: &SharedState) -> bool {
    match fetch_and_apply_current_lobby(app, state).await {
        Some((lobby, player_done)) => {
            broadcast_lobby_restore(app, state, &lobby, player_done);
            true
        }
        None => false,
    }
}

pub fn spawn_resync_if_still_in(app: &AppHandle, lobby_id: &str) {
    use tauri::Manager;
    let state = app.state::<SharedState>().inner().clone();
    let still_in = state
        .lock_state()
        .lobby
        .as_ref()
        .is_some_and(|l| l.lobby_id == lobby_id);
    if !still_in {
        return;
    }
    mlog!(
        LogCat::Lifecycle,
        "[lobby] the back no longer counts this player in lobby {lobby_id}, resyncing"
    );
    let app = app.clone();
    let lobby_id = lobby_id.to_string();
    tauri::async_runtime::spawn(async move {
        match fetch_current_lobby(&app).await {
            Some(current) if current.lobby_id == lobby_id => {}
            Some(_) => {
                sync_current_lobby(&app, &state).await;
            }
            None => {
                let still_in = state
                    .lock_state()
                    .lobby
                    .as_ref()
                    .is_some_and(|l| l.lobby_id == lobby_id);
                if still_in {
                    crate::ws::handler::close_lobby(
                        &app,
                        &state,
                        LobbyClosedMsg {
                            lobby_id,
                            reason: "kicked".to_string(),
                        },
                    );
                }
            }
        }
    });
}

pub fn start_background_loops(app: &AppHandle, state: &SharedState) -> bool {
    let should_spawn_refresh = {
        let mut guard = state.lock_state();
        if guard.refresh_loop_running {
            false
        } else {
            guard.refresh_loop_running = true;
            true
        }
    };
    if should_spawn_refresh {
        let app_clone = app.clone();
        let state_clone = state.clone();
        tauri::async_runtime::spawn(async move {
            crate::auth::refresh::token_refresh_loop(app_clone, state_clone).await;
        });
    }

    let should_spawn_ws = {
        let mut guard = state.lock_state();
        if guard.ws_loop_running {
            false
        } else {
            guard.ws_loop_running = true;
            true
        }
    };
    if should_spawn_ws {
        let app_clone = app.clone();
        let state_clone = state.clone();
        tauri::async_runtime::spawn(async move {
            crate::ws::client::ws_connect_loop(app_clone, state_clone).await;
        });
    }
    should_spawn_ws
}

pub async fn restore_session(app: AppHandle, shared_state: SharedState) {
    let store = TokenStore::new(app.clone());

    let stored = match store.load() {
        Some(s) => s,
        None => return,
    };

    let user = if store.is_expired() {
        mlog!(
            LogCat::Lifecycle,
            "[startup] access token expired, attempting refresh"
        );
        match crate::auth::refresh::do_refresh(&stored.tokens.refresh_token).await {
            Ok(new_tokens) => {
                if let Err(e) = store.update_tokens(new_tokens) {
                    mlog!(
                        LogCat::Lifecycle,
                        "[startup] failed to persist refreshed tokens: {e}"
                    );
                    store.clear().ok();
                    emit_auth_state(&app, AuthStatePayload::Unauthenticated);
                    return;
                }
                stored.user
            }
            Err(RefreshError::Transient(e)) => {
                mlog!(
                    LogCat::Lifecycle,
                    "[startup] refresh unavailable, keeping the session: {e}"
                );
                {
                    let mut guard = shared_state.lock_state();
                    guard.user = Some(stored.user);
                    guard.app_state = AppState::ServerUnavailable;
                }
                let _ = app.emit(APP_STATE, AppState::ServerUnavailable);
                return;
            }
            Err(RefreshError::Banned) => {
                mlog!(LogCat::Lifecycle, "[startup] account banned");
                crate::auth::refresh::end_session_banned(&app, &store);
                return;
            }
            Err(e @ RefreshError::Revoked(_)) => {
                mlog!(
                    LogCat::Lifecycle,
                    "[startup] refresh failed (session expired): {e}"
                );
                store.clear().ok();
                emit_auth_state(&app, AuthStatePayload::Unauthenticated);
                return;
            }
        }
    } else {
        stored.user
    };

    {
        let mut guard = shared_state.lock_state();
        guard.app_state = AppState::Connecting;
        guard.user = Some(user.clone());
    }

    let restored = fetch_and_apply_current_lobby(&app, &shared_state).await;

    emit_auth_state(
        &app,
        AuthStatePayload::Authenticated {
            user: AuthUser {
                username: user.username,
            },
        },
    );

    match restored {
        Some((lobby, player_done)) => {
            broadcast_lobby_restore(&app, &shared_state, &lobby, player_done);
        }
        None => {
            if let Some(pending) = crate::settings::load_pending_upload(&app) {
                mlog!(
                    LogCat::Lifecycle,
                    "[startup] pending upload found for lobby {}",
                    pending.lobby_id
                );
                let app_clone = app.clone();
                let state_clone = shared_state.clone();
                tauri::async_runtime::spawn(async move {
                    crate::upload::resume_pending(app_clone, state_clone, pending).await;
                });
            }
        }
    }

    start_background_loops(&app, &shared_state);
}
