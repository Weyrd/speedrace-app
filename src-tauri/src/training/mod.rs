mod livesplit;
pub mod messages;
mod session;
pub mod upload;
mod wasm;

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;

use tauri::{AppHandle, Emitter};
use tokio::sync::Notify;

use crate::api::autosplitter::fetch_game_autosplitter;
use crate::api::category_split::fetch_split_resource_lss;
use crate::api::client::PostOutcome;
use crate::api::training::{fetch_current_session, post_end};
use crate::commands::settings_commands::{register_finish_hotkey, unregister_finish_hotkey};
use crate::config;
use crate::events::{SPLIT_LOADED, TRAINING_STATE};
use crate::logging::{mlog, LogCat};
use crate::models::AppState;
use crate::state::{GlobalState, LockGlobalState, SharedState};

use messages::{Source, TrainingSetup, TrainingView};
use session::Session;
use upload::{save, saved_attempts, send_attempts, SavedAttempt};

#[derive(Default)]
pub struct Training {
    session: Option<Session>,
    ended_session_id: Option<String>,
    sending: bool,
    pending_count: usize,
    pub changed: Arc<Notify>,
}

fn first_backoff() -> Duration {
    Duration::from_secs(config::WS_RECONNECT_BASE_SECS)
}

async fn wait(backoff: &mut Duration) {
    tokio::time::sleep(*backoff).await;
    *backoff = (*backoff * 2).min(Duration::from_secs(config::WS_RECONNECT_MAX_SECS));
}

pub fn is_active(state: &SharedState) -> bool {
    state.lock_state().training.session.is_some()
}

pub fn view(g: &GlobalState) -> Option<TrainingView> {
    let session = g.training.session.as_ref()?;
    Some(session.view(g.training.pending_count))
}

pub fn frame(state: &SharedState) -> Option<String> {
    let guard = state.lock_state();
    serde_json::to_string(&guard.training.session.as_ref()?.frame()).ok()
}

fn publish(app: &AppHandle, state: &SharedState) {
    let current = {
        let guard = state.lock_state();
        guard.training.changed.notify_one();
        view(&guard)
    };
    let _ = app.emit(TRAINING_STATE, current);
}

fn with_session<R>(
    g: &mut GlobalState,
    cancel: &AtomicBool,
    f: impl FnOnce(&mut Session, i64) -> R,
) -> Option<R> {
    if cancel.load(Ordering::SeqCst) {
        return None;
    }
    let server_now_ms = g.server_now_ms();
    g.training.session.as_mut().map(|s| f(s, server_now_ms))
}

fn change(
    app: &AppHandle,
    state: &SharedState,
    cancel: &AtomicBool,
    f: impl FnOnce(&mut Session, i64) -> bool,
) {
    if with_session(&mut state.lock_state(), cancel, f) == Some(true) {
        publish(app, state);
    }
}

fn play(
    app: &AppHandle,
    state: &SharedState,
    cancel: &AtomicBool,
    f: impl FnOnce(&mut Session, i64) -> bool,
) {
    let mut has_ended = false;
    change(app, state, cancel, |session, server_now_ms| {
        let has_changed = f(session, server_now_ms);
        if has_changed {
            save_attempt(app, session);
            has_ended = session.running().is_none();
        }
        has_changed
    });
    if has_ended {
        send_attempts(app, state);
    }
}

fn save_attempt(app: &AppHandle, session: &Session) {
    if let Some(attempt) = &session.attempt {
        let saved = SavedAttempt {
            session_id: session.setup.session_id.clone(),
            attempt: attempt.body(),
        };
        save(app, &session.user_id, &saved);
    }
}

pub async fn on_connected(app: &AppHandle, state: &SharedState) {
    state.lock_state().training.changed.notify_one();
    send_attempts(app, state);
    match fetch_current_session(app).await {
        Some(Some(setup)) => enter(app, state, setup),
        Some(None) => leave(app, state),
        None => {}
    }
}

pub fn on_closed(app: &AppHandle, state: &SharedState, session_id: &str) {
    if is_current(state, session_id) {
        leave(app, state);
    }
}

fn is_current(state: &SharedState, session_id: &str) -> bool {
    let guard = state.lock_state();
    let session = guard.training.session.as_ref();
    session.is_some_and(|s| s.setup.session_id == session_id)
}

pub fn enter(app: &AppHandle, state: &SharedState, setup: TrainingSetup) {
    if is_current(state, &setup.session_id) {
        return;
    }
    leave(app, state);
    let cancel = {
        let mut guard = state.lock_state();
        let is_free = matches!(guard.app_state, AppState::Idle | AppState::Finished);
        let has_ended = guard.training.ended_session_id.as_ref() == Some(&setup.session_id);
        let Some(user_id) = guard.user.as_ref().map(|u| u.id.clone()) else {
            return;
        };
        if !is_free || has_ended {
            return;
        }
        mlog!(
            LogCat::Lifecycle,
            "[training] entering session {} ({})",
            setup.session_id,
            setup.game.name
        );
        let next_number = saved_attempts(app, &user_id)
            .iter()
            .filter(|(_, saved)| {
                saved.session_id == setup.session_id && !saved.attempt.splits.is_empty()
            })
            .map(|(_, saved)| saved.attempt.attempt_number + 1)
            .fold(setup.next_attempt_number, u32::max);
        let session = Session::new(setup.clone(), user_id, next_number);
        let cancel = Arc::clone(&session.cancel);
        guard.training.session = Some(session);
        guard.app_state = AppState::Training;
        guard.lobby = None;
        guard.race_start_at = None;
        guard.split_run = None;
        cancel
    };
    publish(app, state);
    log_hotkey(register_finish_hotkey(app.clone()));
    let app = app.clone();
    let state = state.clone();
    tauri::async_runtime::spawn(async move {
        load_resources(&app, &state, &cancel, &setup).await;
        livesplit::supervise(&app, &state, &cancel).await;
    });
}

fn log_hotkey(result: Result<(), String>) {
    if let Err(e) = result {
        mlog!(LogCat::Lifecycle, "[training] shortcut: {e}");
    }
}

async fn load_resources(
    app: &AppHandle,
    state: &SharedState,
    cancel: &Arc<AtomicBool>,
    setup: &TrainingSetup,
) {
    let mut backoff = first_backoff();
    let run = loop {
        if cancel.load(Ordering::SeqCst) {
            return;
        }
        if let Some(run) = fetch_run(app, setup).await {
            break run;
        }
        wait(&mut backoff).await;
    };
    let settings_xml = run.auto_splitter_settings().to_string();
    {
        let mut guard = state.lock_state();
        if with_session(&mut guard, cancel, |s, _| s.segments = run.len()).is_none() {
            return;
        }
        guard.split_run = Some(run);
    }
    let _ = app.emit(SPLIT_LOADED, ());

    let game_id = &setup.game.game_id;
    let wasm = fetch_game_autosplitter(app, game_id, setup.autosplitter_updated_at_ms).await;
    let has_autosplitter =
        wasm.is_some_and(|wasm| wasm::start(app, state, cancel, &wasm, &settings_xml));
    change(app, state, cancel, |session, _| {
        session.has_autosplitter = has_autosplitter;
        session.loading = false;
        true
    });
}

async fn fetch_run(app: &AppHandle, setup: &TrainingSetup) -> Option<livesplit_core::Run> {
    let updated_at = Some(setup.split_resource_updated_at_ms);
    let lss = fetch_split_resource_lss(app, &setup.category_split_id, updated_at).await?;
    livesplit_core::run::parser::composite::parse(lss.as_bytes(), None)
        .map(|parsed| parsed.run)
        .map_err(|e| mlog!(LogCat::Autosplit, "[training] splits parse error: {e}"))
        .ok()
}

pub fn leave(app: &AppHandle, state: &SharedState) {
    {
        let mut guard = state.lock_state();
        let Some(mut session) = guard.training.session.take() else {
            return;
        };
        session.cancel.store(true, Ordering::SeqCst);
        if session.reset() {
            save_attempt(app, &session);
        }
        guard.split_run = None;
        if guard.app_state == AppState::Training {
            guard.app_state = AppState::Idle;
        }
    }
    log_hotkey(unregister_finish_hotkey(app.clone()));
    publish(app, state);
    send_attempts(app, state);
}

pub fn end_by_player(app: &AppHandle, state: &SharedState) {
    let session_id = {
        let mut guard = state.lock_state();
        let Some(session) = &guard.training.session else {
            return;
        };
        let session_id = session.setup.session_id.clone();
        guard.training.ended_session_id = Some(session_id.clone());
        session_id
    };
    leave(app, state);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut backoff = first_backoff();
        while matches!(post_end(&app, &session_id).await, PostOutcome::Transient) {
            wait(&mut backoff).await;
        }
    });
}

pub fn reset_by_player(app: &AppHandle, state: &SharedState) {
    let cancel = match &state.lock_state().training.session {
        Some(session) => Arc::clone(&session.cancel),
        None => return,
    };
    play(app, state, &cancel, |session, _| {
        session.livesplit_reset = session.running_splits(Source::Livesplit).is_some();
        session.reset()
    });
}
