use crate::api::client::PostOutcome;
use crate::autosplit::now_epoch_ms;
use crate::logging::{mlog, LogCat};
use crate::state::{LockGlobalState, PendingRunStarted, SharedState};
use std::time::Duration;

fn server_start_ms(server_now_ms: i64, elapsed_ms: i64) -> i64 {
    server_now_ms - elapsed_ms
}

pub fn mark_run_start(
    app: &tauri::AppHandle,
    state: &SharedState,
    instant: i64,
    start_rebuild: bool,
) {
    let pending = {
        let mut g = state.lock_state();
        if g.run_start_instant.is_some() {
            return;
        }
        let elapsed_ms = (now_epoch_ms() - instant).max(0);
        let started_at_ms = server_start_ms(g.server_now_ms(), elapsed_ms);
        g.run_start_instant = Some(started_at_ms);
        g.start_rebuild = start_rebuild;
        let Some(lobby) = g.lobby.as_ref() else {
            return;
        };
        let lobby_id = lobby.lobby_id.clone();
        g.run_active = true;
        PendingRunStarted {
            lobby_id,
            run_start_instant: started_at_ms,
            start_rebuild,
            elapsed_at_capture_ms: elapsed_ms,
            captured_at: std::time::Instant::now(),
        }
    };
    mlog!(
        LogCat::Autosplit,
        "[run-started] signaling run_start_instant={}",
        pending.run_start_instant
    );
    start_durable_run_started(app, state, pending);
}

fn start_durable_run_started(
    app: &tauri::AppHandle,
    state: &SharedState,
    pending: PendingRunStarted,
) {
    let already_running = {
        let mut g = state.lock_state();
        g.pending_run_started = Some(pending);
        if g.retry.run_started {
            true
        } else {
            g.retry.run_started = true;
            false
        }
    };
    let app = app.clone();
    let state = state.clone();
    if already_running {
        tauri::async_runtime::spawn(async move {
            crate::ws::handler::report_autosplit_state(&app, &state).await;
        });
        return;
    }
    tauri::async_runtime::spawn(async move {
        crate::ws::handler::report_autosplit_state(&app, &state).await;
        durable_run_started_loop(app, state).await;
    });
}

async fn durable_run_started_loop(app: tauri::AppHandle, state: SharedState) {
    let mut backoff = Duration::from_secs(crate::config::WS_RECONNECT_BASE_SECS);
    while let Some(pending) = {
        let g = state.lock_state();
        g.pending_run_started.clone()
    } {
        let elapsed_ms =
            pending.elapsed_at_capture_ms + pending.captured_at.elapsed().as_millis() as i64;
        match crate::api::lobby::submit_run_started(
            &app,
            &pending.lobby_id,
            elapsed_ms,
            pending.start_rebuild,
        )
        .await
        {
            PostOutcome::Ok(()) | PostOutcome::Rejected(_) => {
                let mut g = state.lock_state();
                let superseded = g
                    .pending_run_started
                    .as_ref()
                    .is_some_and(|p| p.run_start_instant != pending.run_start_instant);
                if !superseded {
                    g.pending_run_started = None;
                    break;
                }
            }
            PostOutcome::Transient => {
                mlog!(
                    LogCat::Api,
                    "[run-started] back unreachable, retrying in {backoff:?}"
                );
                tokio::time::sleep(backoff).await;
                backoff =
                    (backoff * 2).min(Duration::from_secs(crate::config::WS_RECONNECT_MAX_SECS));
            }
        }
    }
    state.lock_state().retry.run_started = false;
}
