use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tauri::{AppHandle, Emitter};
use tokio::net::TcpStream;
use tokio::time::{timeout, Instant};
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};

use crate::auth::oauth::emit_auth_state;
use crate::auth::refresh::RefreshError;
use crate::auth::token_store::TokenStore;
use crate::config;
use crate::events::{APP_STATE, WS_STATUS};
use crate::logging::{mlog, LogCat};
use crate::models::{AppState, AuthStatePayload, AuthUser, WsStatus};
use crate::state::{LockGlobalState, SharedState};
use crate::ws::messages::{ClientHello, ServerMessage};

const CLOSE_AUTH_INVALID: u16 = 4001;
const CLOSE_BANNED: u16 = 4003;
const CLOSE_CLIENT_OUTDATED: u16 = 4010;

type WsStream = WebSocketStream<MaybeTlsStream<TcpStream>>;

enum AttemptResult {
    Connected(Box<WsStream>),
    Invalid,
    Banned,
    Outdated,
    Transient,
}

enum RefreshOutcome {
    Refreshed,
    Unavailable,
    SessionEnded,
}

pub async fn ws_connect_loop(app: AppHandle, state: SharedState) {
    let mut backoff = Duration::from_secs(config::WS_RECONNECT_BASE_SECS);
    let mut transient_failures: u32 = 0;
    let my_gen = state.lock_state().ws_gen;

    loop {
        if state.lock_state().ws_gen != my_gen {
            mlog!(
                LogCat::Ws,
                "[ws] superseded generation, stopping connect loop"
            );
            return;
        }

        let token = match TokenStore::new(app.clone()).get_access_token() {
            Some(t) => t,
            None => {
                mlog!(LogCat::Ws, "[ws] no access token, aborting connect loop");
                break;
            }
        };

        match attempt_connection(&app, &state, &token).await {
            AttemptResult::Connected(stream) => {
                transient_failures = 0;
                backoff = Duration::from_secs(config::WS_RECONNECT_BASE_SECS);
                announce_connection(&app, &state).await;
                let shutdown = read_loop(&app, &state, *stream).await;
                emit_ws_status(&app, &state, WsStatus::Disconnected);
                if shutdown {
                    break;
                }
                tokio::time::sleep(backoff).await;
                backoff = (backoff * 2).min(Duration::from_secs(config::WS_RECONNECT_MAX_SECS));
            }
            AttemptResult::Invalid => {
                mlog!(
                    LogCat::Ws,
                    "[ws] auth rejected (4001), attempting token refresh"
                );
                match refresh_or_logout(&app, &state).await {
                    RefreshOutcome::Refreshed => {
                        backoff = Duration::from_secs(config::WS_RECONNECT_BASE_SECS);
                        continue;
                    }
                    RefreshOutcome::Unavailable => {
                        if register_transient(&app, &state, &mut transient_failures, &mut backoff)
                            .await
                        {
                            break;
                        }
                    }
                    RefreshOutcome::SessionEnded => break,
                }
            }
            AttemptResult::Banned => {
                mlog!(LogCat::Ws, "[ws] connection refused: banned (4003)");
                crate::stream::shutdown_spawn(&app, &state);
                emit_app_state(&app, &state, AppState::Banned);
                break;
            }
            AttemptResult::Outdated => {
                mlog!(
                    LogCat::Ws,
                    "[ws] connection refused: client outdated (4010)"
                );
                emit_app_state(&app, &state, AppState::Outdated);
                break;
            }
            AttemptResult::Transient => {
                if register_transient(&app, &state, &mut transient_failures, &mut backoff).await {
                    break;
                }
            }
        }
    }

    let mut guard = state.lock_state();
    if guard.ws_gen == my_gen {
        guard.ws_loop_running = false;
    }
}

pub async fn retry_once(app: AppHandle, state: SharedState) {
    if state.lock_state().ws_loop_running {
        return;
    }

    let token = match TokenStore::new(app.clone()).get_access_token() {
        Some(t) => t,
        None => {
            logout(&app, &state, &TokenStore::new(app.clone()));
            return;
        }
    };

    match attempt_connection(&app, &state, &token).await {
        AttemptResult::Connected(stream) => {
            announce_connection(&app, &state).await;
            state.lock_state().ws_loop_running = true;
            let app = app.clone();
            let state = state.clone();
            tauri::async_runtime::spawn(async move {
                read_loop(&app, &state, *stream).await;
                emit_ws_status(&app, &state, WsStatus::Disconnected);
                state.lock_state().ws_loop_running = false;
                crate::lifecycle::start_background_loops(&app, &state);
            });
        }
        AttemptResult::Invalid => {
            mlog!(LogCat::Ws, "[ws] retry auth rejected (4001), refreshing");
            match refresh_or_logout(&app, &state).await {
                RefreshOutcome::Refreshed => {
                    crate::lifecycle::start_background_loops(&app, &state);
                }
                RefreshOutcome::Unavailable => {
                    emit_app_state(&app, &state, AppState::ServerUnavailable);
                }
                RefreshOutcome::SessionEnded => {}
            }
        }
        AttemptResult::Banned => {
            mlog!(LogCat::Ws, "[ws] retry refused: banned (4003)");
            crate::stream::shutdown_spawn(&app, &state);
            emit_app_state(&app, &state, AppState::Banned);
        }
        AttemptResult::Outdated => {
            mlog!(LogCat::Ws, "[ws] retry refused: client outdated (4010)");
            emit_app_state(&app, &state, AppState::Outdated);
        }
        AttemptResult::Transient => {
            emit_app_state(&app, &state, AppState::ServerUnavailable);
        }
    }
}

async fn attempt_connection(app: &AppHandle, state: &SharedState, token: &str) -> AttemptResult {
    let url = config::ws_url();
    emit_ws_status(app, state, WsStatus::Connecting);
    mlog!(LogCat::Ws, "[ws] connecting to {}", url);

    let connect_limit = Duration::from_secs(config::WS_CONNECT_TIMEOUT_SECS);
    let mut ws_stream = match timeout(connect_limit, connect_async(&url)).await {
        Ok(Ok((stream, _))) => stream,
        Ok(Err(e)) => {
            mlog!(LogCat::Ws, "[ws] connect failed: {e}");
            return AttemptResult::Transient;
        }
        Err(_) => {
            mlog!(LogCat::Ws, "[ws] connect timed out");
            return AttemptResult::Transient;
        }
    };

    let auth_limit = Duration::from_secs(config::WS_AUTH_TIMEOUT_SECS);
    match timeout(auth_limit, authenticate(&mut ws_stream, token)).await {
        Ok(Ok(())) => AttemptResult::Connected(Box::new(ws_stream)),
        Ok(Err(refusal)) => refusal,
        Err(_) => {
            mlog!(LogCat::Ws, "[ws] no auth_ok in time");
            AttemptResult::Transient
        }
    }
}

async fn authenticate(ws_stream: &mut WsStream, token: &str) -> Result<(), AttemptResult> {
    let auth_msg = ClientHello::auth(token).to_json();
    if ws_stream
        .send(Message::Text(auth_msg.into()))
        .await
        .is_err()
    {
        mlog!(LogCat::Ws, "[ws] failed to send auth message");
        return Err(AttemptResult::Transient);
    }

    loop {
        match ws_stream.next().await {
            Some(Ok(Message::Text(text))) => {
                if let Ok(ServerMessage::AuthOk(ok)) = ServerMessage::parse(&text) {
                    mlog!(
                        LogCat::Ws,
                        "[ws] auth_ok, server protocol {}",
                        ok.protocol_version
                    );
                }
                return Ok(());
            }
            Some(Ok(Message::Close(frame))) => {
                let code = frame.map(|f| u16::from(f.code)).unwrap_or(0);
                return Err(match code {
                    CLOSE_AUTH_INVALID => AttemptResult::Invalid,
                    CLOSE_BANNED => AttemptResult::Banned,
                    CLOSE_CLIENT_OUTDATED => AttemptResult::Outdated,
                    _ => AttemptResult::Transient,
                });
            }
            Some(Ok(_)) => continue,
            Some(Err(_)) | None => return Err(AttemptResult::Transient),
        }
    }
}

async fn announce_connection(app: &AppHandle, state: &SharedState) {
    let user = state.lock_state().user.clone();
    if let Some(user) = user {
        emit_auth_state(
            app,
            AuthStatePayload::Authenticated {
                user: AuthUser {
                    username: user.username,
                },
            },
        );
    }

    emit_ws_status(app, state, WsStatus::Connected);
    mlog!(LogCat::Ws, "[ws] connected successfully");

    crate::lifecycle::sync_current_lobby(app, state).await;
    crate::training::on_connected(app, state).await;
}

async fn read_loop(app: &AppHandle, state: &SharedState, mut ws_stream: WsStream) -> bool {
    let (shutdown, training_changed) = {
        let guard = state.lock_state();
        (guard.ws_shutdown.clone(), guard.training.changed.clone())
    };
    let notified = shutdown.notified();
    tokio::pin!(notified);

    let silence_limit = Duration::from_secs(config::WS_SILENCE_TIMEOUT_SECS);
    let write_limit = Duration::from_secs(config::WS_WRITE_TIMEOUT_SECS);
    let silence = tokio::time::sleep(silence_limit);
    tokio::pin!(silence);

    loop {
        tokio::select! {
            _ = &mut notified => {
                mlog!(LogCat::Ws, "[ws] shutdown requested (logout)");
                return true;
            }
            () = &mut silence => {
                mlog!(LogCat::Ws, "[ws] server silent for {silence_limit:?}, reconnecting");
                return false;
            }
            () = training_changed.notified() => {
                let Some(frame) = crate::training::frame(state) else {
                    continue;
                };
                let sent = timeout(write_limit, ws_stream.send(Message::Text(frame.into()))).await;
                if !matches!(sent, Ok(Ok(()))) {
                    mlog!(LogCat::Ws, "[ws] send failed, reconnecting");
                    return false;
                }
            }
            msg = ws_stream.next() => {
                silence.as_mut().reset(Instant::now() + silence_limit);
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        mlog!(LogCat::Ws, "[ws] received message: {}", text);
                        crate::ws::handler::handle_message(&text, app, state);
                    }
                    Some(Ok(Message::Close(frame))) => {
                        match frame {
                            Some(f) => mlog!(
                                LogCat::Ws,
                                "[ws] connection closed by server: {} {}",
                                u16::from(f.code),
                                f.reason
                            ),
                            None => mlog!(LogCat::Ws, "[ws] connection closed by server"),
                        }
                        return false;
                    }
                    None => {
                        mlog!(LogCat::Ws, "[ws] connection closed by server");
                        return false;
                    }
                    Some(Err(e)) => {
                        mlog!(LogCat::Ws, "[ws] receive error: {e}");
                        return false;
                    }
                    _ => {}
                }
            }
        }
    }
}

async fn register_transient(
    app: &AppHandle,
    state: &SharedState,
    failures: &mut u32,
    backoff: &mut Duration,
) -> bool {
    *failures += 1;
    emit_ws_status(app, state, WsStatus::Disconnected);
    if *failures >= config::WS_MAX_RETRIES && !crate::training::is_active(state) {
        let (in_lobby, already_shown) = {
            let guard = state.lock_state();
            (
                guard.lobby.is_some(),
                guard.app_state == AppState::ServerUnavailable,
            )
        };
        if *failures == config::WS_MAX_RETRIES || (!in_lobby && !already_shown) {
            emit_app_state(app, state, AppState::ServerUnavailable);
        }
        if !in_lobby {
            return true;
        }
    }
    tokio::time::sleep(*backoff).await;
    *backoff = (*backoff * 2).min(Duration::from_secs(config::WS_RECONNECT_MAX_SECS));
    false
}

async fn refresh_or_logout(app: &AppHandle, state: &SharedState) -> RefreshOutcome {
    let store = TokenStore::new(app.clone());
    let refresh_token = match store.load() {
        Some(a) => a.tokens.refresh_token,
        None => {
            logout(app, state, &store);
            return RefreshOutcome::SessionEnded;
        }
    };
    match crate::auth::refresh::do_refresh(&refresh_token).await {
        Ok(tokens) => match store.update_tokens(tokens) {
            Ok(()) => RefreshOutcome::Refreshed,
            Err(e) => {
                mlog!(LogCat::Ws, "[ws] failed to persist refreshed tokens: {e}");
                logout(app, state, &store);
                RefreshOutcome::SessionEnded
            }
        },
        Err(RefreshError::Transient(e)) => {
            mlog!(LogCat::Ws, "[ws] token refresh unavailable: {e}");
            RefreshOutcome::Unavailable
        }
        Err(RefreshError::Banned) => {
            mlog!(LogCat::Ws, "[ws] token refresh refused: account banned");
            crate::auth::refresh::end_session_banned(app, &store);
            RefreshOutcome::SessionEnded
        }
        Err(e @ RefreshError::Revoked(_)) => {
            mlog!(LogCat::Ws, "[ws] token refresh failed: {e}");
            logout(app, state, &store);
            RefreshOutcome::SessionEnded
        }
    }
}

fn logout(app: &AppHandle, state: &SharedState, store: &TokenStore) {
    let _ = store.clear();
    crate::training::leave(app, state);
    crate::stream::shutdown_spawn(app, state);
    {
        let mut guard = state.lock_state();
        guard.app_state = AppState::Unauthenticated;
        guard.user = None;
        guard.lobby = None;
        guard.race_start_at = None;
        guard.pending_finish = None;
    }
    emit_auth_state(app, AuthStatePayload::Unauthenticated);
}

fn emit_app_state(app: &AppHandle, state: &SharedState, app_state: AppState) {
    if matches!(app_state, AppState::Banned | AppState::Outdated) {
        crate::training::leave(app, state);
    }
    {
        let mut guard = state.lock_state();
        guard.app_state = app_state.clone();
    }
    let _ = app.emit(APP_STATE, &app_state);
}

pub fn emit_ws_status(app: &AppHandle, state: &SharedState, ws_status: WsStatus) {
    let transitioned_to_idle;
    {
        let mut guard = state.lock_state();
        guard.ws_status = ws_status.clone();
        if ws_status == WsStatus::Connected && guard.app_state == AppState::Connecting {
            guard.app_state = AppState::Idle;
            transitioned_to_idle = true;
        } else {
            transitioned_to_idle = false;
        }
    }
    let _ = app.emit(WS_STATUS, &ws_status);
    if transitioned_to_idle {
        let _ = app.emit(APP_STATE, AppState::Idle);
    }
}
