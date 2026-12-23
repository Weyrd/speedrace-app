use crate::api::lobby::{fetch_current_lobby, CurrentLobby};
use crate::auth::oauth::emit_auth_state;
use crate::auth::refresh::RefreshError;
use crate::auth::token_store::TokenStore;
use crate::config;
use crate::events::{APP_STATE, WS_LOBBY_SETUP};
use crate::logging::{mlog, LogCat};
use crate::models::{AppState, AuthStatePayload, AuthUser, LobbySetup, LobbyStatus, PlayerStatus};
use crate::state::{GlobalState, LockGlobalState, SharedState};
use crate::ws::handler::is_lobby_phase;
use crate::ws::messages::LobbyClosedMsg;
use std::time::Duration;
use tauri::AppHandle;
use tauri::Emitter;

pub enum LobbySync {
    InLobby {
        lobby: Box<LobbySetup>,
        player_done: bool,
    },
    NoLobby,
    Unavailable,
}

#[derive(PartialEq, Eq)]
struct LobbyMark {
    user_id: Option<String>,
    lobby_id: Option<String>,
    phase: Option<AppState>,
}

fn lobby_mark(g: &GlobalState) -> LobbyMark {
    LobbyMark {
        user_id: g.user.as_ref().map(|u| u.id.clone()),
        lobby_id: g.lobby.as_ref().map(|l| l.lobby_id.clone()),
        phase: (is_lobby_phase(&g.app_state) || g.app_state == AppState::Finished)
            .then(|| g.app_state.clone()),
    }
}

pub async fn fetch_and_apply_current_lobby(app: &AppHandle, state: &SharedState) -> LobbySync {
    let before = lobby_mark(&state.lock_state());
    match fetch_current_lobby(app).await {
        CurrentLobby::Active(lobby) => apply_active_lobby(app, state, &before, lobby),
        CurrentLobby::None => apply_no_lobby(app, state, &before),
        CurrentLobby::Unavailable => LobbySync::Unavailable,
    }
}

fn is_late(guard: &GlobalState, before: &LobbyMark) -> bool {
    let late = lobby_mark(guard) != *before;
    if late {
        mlog!(
            LogCat::Lifecycle,
            "[lobby] state changed while fetching the current lobby, dropping the late response"
        );
    }
    late
}

fn apply_active_lobby(
    app: &AppHandle,
    state: &SharedState,
    before: &LobbyMark,
    lobby: Box<LobbySetup>,
) -> LobbySync {
    if is_late(&state.lock_state(), before) {
        return LobbySync::Unavailable;
    }
    let player_done = matches!(
        lobby.player_status,
        PlayerStatus::Finished | PlayerStatus::Forfeited
    );
    if player_done && crate::training::is_active(state) {
        return LobbySync::NoLobby;
    }
    crate::training::leave(app, state);
    let mut guard = state.lock_state();
    if is_late(&guard, before) {
        return LobbySync::Unavailable;
    }
    guard.app_state = if player_done {
        AppState::Finished
    } else {
        LobbyStatus::to_app_state(&lobby.lobby_status)
    };
    guard.race_start_at = lobby.race_start_at_ms;
    guard.lobby = Some((*lobby).clone());
    drop(guard);
    LobbySync::InLobby { lobby, player_done }
}

fn apply_no_lobby(app: &AppHandle, state: &SharedState, before: &LobbyMark) -> LobbySync {
    let mut guard = state.lock_state();
    if is_late(&guard, before) {
        return LobbySync::Unavailable;
    }
    if matches!(
        guard.app_state,
        AppState::Unauthenticated | AppState::Training
    ) {
        return LobbySync::NoLobby;
    }
    let abandoned = guard
        .lobby
        .as_ref()
        .filter(|_| {
            (is_lobby_phase(&guard.app_state) || guard.app_state == AppState::ServerUnavailable)
                && guard.pending_finish.is_none()
        })
        .map(|l| l.lobby_id.clone());
    if let Some(lobby_id) = abandoned {
        drop(guard);
        crate::ws::handler::close_lobby(
            app,
            state,
            LobbyClosedMsg {
                lobby_id,
                reason: "kicked".to_string(),
            },
        );
        return LobbySync::NoLobby;
    }
    guard.app_state = AppState::Idle;
    guard.lobby = None;
    guard.race_start_at = None;
    drop(guard);
    let _ = app.emit(APP_STATE, AppState::Idle);
    LobbySync::NoLobby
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

pub async fn sync_current_lobby(app: &AppHandle, state: &SharedState) {
    let sync_gen = {
        let mut guard = state.lock_state();
        guard.lobby_sync_gen = guard.lobby_sync_gen.wrapping_add(1);
        guard.lobby_sync_gen
    };
    match fetch_and_apply_current_lobby(app, state).await {
        LobbySync::InLobby { lobby, player_done } => {
            broadcast_lobby_restore(app, state, &lobby, player_done);
        }
        LobbySync::NoLobby => {}
        LobbySync::Unavailable => spawn_lobby_sync_retry(app, state, sync_gen),
    }
}

fn spawn_lobby_sync_retry(app: &AppHandle, state: &SharedState, sync_gen: u64) {
    let app = app.clone();
    let state = state.clone();
    tauri::async_runtime::spawn(async move {
        let mut backoff = Duration::from_secs(config::WS_RECONNECT_BASE_SECS);
        loop {
            tokio::time::sleep(backoff).await;
            let superseded = state.lock_state().lobby_sync_gen != sync_gen;
            if superseded || TokenStore::new(app.clone()).get_access_token().is_none() {
                return;
            }
            match fetch_and_apply_current_lobby(&app, &state).await {
                LobbySync::InLobby { lobby, player_done } => {
                    broadcast_lobby_restore(&app, &state, &lobby, player_done);
                    return;
                }
                LobbySync::NoLobby => return,
                LobbySync::Unavailable => {
                    backoff = (backoff * 2).min(Duration::from_secs(config::WS_RECONNECT_MAX_SECS));
                }
            }
        }
    });
}

fn still_in_lobby(state: &SharedState, lobby_id: &str) -> bool {
    state
        .lock_state()
        .lobby
        .as_ref()
        .is_some_and(|l| l.lobby_id == lobby_id)
}

pub fn spawn_resync_if_still_in(app: &AppHandle, lobby_id: &str) {
    use tauri::Manager;
    let state = app.state::<SharedState>().inner().clone();
    if !still_in_lobby(&state, lobby_id) {
        return;
    }
    {
        let mut guard = state.lock_state();
        if guard.retry.lobby_check {
            return;
        }
        guard.retry.lobby_check = true;
    }
    mlog!(
        LogCat::Lifecycle,
        "[lobby] the back no longer counts this player in lobby {lobby_id}, resyncing"
    );
    let app = app.clone();
    let lobby_id = lobby_id.to_string();
    tauri::async_runtime::spawn(async move {
        resync_while_still_in(&app, &state, &lobby_id).await;
        state.lock_state().retry.lobby_check = false;
    });
}

async fn resync_while_still_in(app: &AppHandle, state: &SharedState, lobby_id: &str) {
    let mut backoff = Duration::from_secs(config::WS_RECONNECT_BASE_SECS);
    loop {
        let current = fetch_current_lobby(app).await;
        if !still_in_lobby(state, lobby_id) {
            return;
        }
        match current {
            CurrentLobby::Active(current) if current.lobby_id == lobby_id => return,
            CurrentLobby::Active(_) => {
                sync_current_lobby(app, state).await;
                return;
            }
            CurrentLobby::None => {
                crate::ws::handler::close_lobby(
                    app,
                    state,
                    LobbyClosedMsg {
                        lobby_id: lobby_id.to_string(),
                        reason: "kicked".to_string(),
                    },
                );
                return;
            }
            CurrentLobby::Unavailable => {
                tokio::time::sleep(backoff).await;
                backoff = (backoff * 2).min(Duration::from_secs(config::WS_RECONNECT_MAX_SECS));
            }
        }
    }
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
        LobbySync::InLobby { lobby, player_done } => {
            broadcast_lobby_restore(&app, &shared_state, &lobby, player_done);
        }
        LobbySync::Unavailable => {}
        LobbySync::NoLobby => {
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
