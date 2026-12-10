use crate::api;
use crate::api::client::PostOutcome;
use crate::events::{SPLIT_FIRED, WS_PLAYER_RESULT};
use crate::logging::{mlog, LogCat};
use crate::models::AppState;
use crate::state::{
    AutosplitSource, BufferedEarlySplit, LockGlobalState, PendingSplit, SharedState,
};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(serde::Serialize, Clone)]
struct SplitFiredPayload {
    index: u32,
    segment_ms: u64,
    new_start_ms: u64,
}

pub fn fire_split(app: &AppHandle, state: &SharedState) {
    fire_split_impl(app, state, false);
}

pub fn skip_split(app: &AppHandle, state: &SharedState) {
    fire_split_impl(app, state, true);
}

enum Outcome {
    Split {
        lobby_id: String,
        split_index: u32,
        segment_name: String,
        start_ms: u64,
        end_ms: u64,
        is_final: bool,
        skip: bool,
    },
    Forfeit {
        lobby_id: String,
    },
}

fn fire_split_impl(app: &AppHandle, state: &SharedState, force_skip: bool) {
    let outcome = {
        let mut guard = state.lock_state();

        if guard.app_state != AppState::RaceInProgress {
            return;
        }

        if guard.autosplit.splits_are_invalid() {
            return;
        }

        let Some(lobby) = guard.lobby.as_ref() else {
            return;
        };
        let lobby_id = lobby.lobby_id.clone();

        if guard.run_start_instant.is_none() && !force_skip {
            if guard.run_forfeited {
                return;
            }
            guard.run_forfeited = true;
            Outcome::Forfeit { lobby_id }
        } else {
            let Some(race_start_at) = guard.race_start_at else {
                return;
            };
            let raw_end_ms = guard.server_now_ms() - race_start_at;
            if raw_end_ms < 0 {
                mlog!(
                    LogCat::Autosplit,
                    "[split] negative elapsed at split (raw={raw_end_ms}ms), clamping to 0, clock offset likely stale"
                );
            }
            let end_ms = raw_end_ms.max(0) as u64;

            let Some(run) = guard.split_run.as_ref() else {
                return;
            };
            let seg_count = run.len() as u32;
            let index = guard.current_split_index;
            if index >= seg_count {
                return;
            }

            let segment_name = run.segment(index as usize).name().to_string();
            let start_ms = guard.segment_start_ms;

            if end_ms < start_ms {
                mlog!(
                    LogCat::Autosplit,
                    "[split] segment {index} end_ms={end_ms} before start_ms={start_ms}, clamping, segment time is unreliable"
                );
            }
            let end_ms = end_ms.max(start_ms);

            let skip = force_skip;

            guard.current_split_index = index + 1;
            if !skip {
                guard.segment_start_ms = end_ms;
            }
            let is_final = guard.current_split_index >= seg_count;

            Outcome::Split {
                lobby_id,
                split_index: index,
                segment_name,
                start_ms,
                end_ms,
                is_final,
                skip,
            }
        }
    };

    match outcome {
        Outcome::Forfeit { lobby_id } => {
            let app = app.clone();
            let state = state.clone();
            tauri::async_runtime::spawn(async move {
                crate::counter::flush_all_counter_buffers(&app, &state, &lobby_id).await;
                match api::lobby::post_player_forfeited(&app, &lobby_id).await {
                    Ok(result) => {
                        {
                            let mut g = state.lock_state();
                            g.app_state = AppState::Finished;
                            g.race_start_at = None;
                            g.run_start_instant = None;
                        }
                        crate::stream::shutdown(&app, &state, true).await;
                        crate::upload::spawn_local_assembly(&app, &state);
                        let _ = app.emit(WS_PLAYER_RESULT, result);
                    }
                    Err(e) => {
                        mlog!(
                            LogCat::Autosplit,
                            "[autosplit] unverified-start forfeit: {e}"
                        );
                        state.lock_state().run_forfeited = false;
                    }
                }
            });
        }
        Outcome::Split {
            lobby_id,
            split_index,
            segment_name,
            start_ms,
            end_ms,
            is_final,
            skip,
        } => {
            if !skip {
                let _ = app.emit(
                    SPLIT_FIRED,
                    SplitFiredPayload {
                        index: split_index,
                        segment_ms: end_ms.saturating_sub(start_ms),
                        new_start_ms: end_ms,
                    },
                );
            }

            if !skip {
                crate::stream::record_split(state, &segment_name, end_ms);
                enqueue_split(
                    app,
                    state,
                    PendingSplit {
                        lobby_id: lobby_id.clone(),
                        split_index,
                        segment_name,
                        start_ms,
                        end_ms,
                        before_gun_ms: None,
                    },
                );
            }

            let app = app.clone();
            let state = state.clone();
            tauri::async_runtime::spawn(async move {
                crate::counter::flush_counter_buffers(
                    &app,
                    &state,
                    &lobby_id,
                    Some(crate::api::counter_config::CounterCadence::PerSplit),
                )
                .await;

                if is_final {
                    crate::commands::lobby_commands::start_durable_finish(
                        &app, &state, lobby_id, end_ms,
                    );
                }
            });
        }
    }
}

pub fn buffer_early_split(app: &AppHandle, state: &SharedState) {
    crate::autosplit::run_started::mark_run_start(
        app,
        state,
        crate::autosplit::now_epoch_ms(),
        true,
    );

    let mut guard = state.lock_state();
    let Some(lobby) = guard.lobby.as_ref() else {
        return;
    };
    let lobby_id = lobby.lobby_id.clone();
    let Some(run) = guard.split_run.as_ref() else {
        return;
    };
    let seg_count = run.len() as u32;
    let index = guard.current_split_index;
    if index >= seg_count {
        return;
    }
    let segment_name = run.segment(index as usize).name().to_string();
    guard.current_split_index = index + 1;
    let is_final = guard.current_split_index >= seg_count;
    guard.pending_early_splits.push(BufferedEarlySplit {
        lobby_id,
        split_index: index,
        segment_name,
        is_final,
        passed_at: Instant::now(),
    });
}

pub fn flush_early_splits(app: &AppHandle, state: &SharedState) {
    let buffered = {
        let mut g = state.lock_state();
        if g.autosplit.source != Some(AutosplitSource::Wasm)
            || g.app_state != AppState::RaceInProgress
            || g.pending_early_splits.is_empty()
        {
            return;
        }
        std::mem::take(&mut g.pending_early_splits)
    };

    for bs in buffered {
        emit_prestart_split(
            app,
            state,
            bs.lobby_id,
            bs.split_index,
            bs.segment_name,
            bs.is_final,
            Some(bs.passed_at),
        );
    }
}

pub fn fire_prestart_split(app: &AppHandle, state: &SharedState, passed_at: Option<Instant>) {
    let (lobby_id, split_index, segment_name, is_final) = {
        let mut guard = state.lock_state();
        if guard.app_state != AppState::RaceInProgress {
            return;
        }
        if guard.autosplit.splits_are_invalid() {
            return;
        }
        let Some(lobby) = guard.lobby.as_ref() else {
            return;
        };
        let lobby_id = lobby.lobby_id.clone();
        let Some(run) = guard.split_run.as_ref() else {
            return;
        };
        let seg_count = run.len() as u32;
        let index = guard.current_split_index;
        if index >= seg_count {
            return;
        }
        let segment_name = run.segment(index as usize).name().to_string();
        guard.current_split_index = index + 1;
        let is_final = guard.current_split_index >= seg_count;
        (lobby_id, index, segment_name, is_final)
    };

    emit_prestart_split(
        app,
        state,
        lobby_id,
        split_index,
        segment_name,
        is_final,
        passed_at,
    );
}

fn emit_prestart_split(
    app: &AppHandle,
    state: &SharedState,
    lobby_id: String,
    split_index: u32,
    segment_name: String,
    is_final: bool,
    passed_at: Option<Instant>,
) {
    let before_gun_ms = passed_at.and_then(|passed| {
        let g = state.lock_state();
        let passed_ms = g.server_now_ms() - passed.elapsed().as_millis() as i64;
        g.race_start_at
            .map(|start| (start - passed_ms).max(0) as u64)
    });
    let _ = app.emit(
        SPLIT_FIRED,
        SplitFiredPayload {
            index: split_index,
            segment_ms: 0,
            new_start_ms: 0,
        },
    );
    crate::stream::record_split(state, &segment_name, 0);
    enqueue_split(
        app,
        state,
        PendingSplit {
            lobby_id: lobby_id.clone(),
            split_index,
            segment_name,
            start_ms: 0,
            end_ms: 0,
            before_gun_ms,
        },
    );
    if is_final {
        crate::commands::lobby_commands::start_durable_finish(app, state, lobby_id, 0);
    }
}

pub fn enqueue_split(app: &AppHandle, state: &SharedState, split: PendingSplit) {
    {
        let mut guard = state.lock_state();
        guard.pending_splits.push(split);
        if guard.retry.split {
            return;
        }
        guard.retry.split = true;
    }
    let app = app.clone();
    let state = state.clone();
    tauri::async_runtime::spawn(async move {
        durable_split_loop(app, state).await;
    });
}

async fn durable_split_loop(app: AppHandle, state: SharedState) {
    let mut backoff = Duration::from_secs(crate::config::WS_RECONNECT_BASE_SECS);
    loop {
        let split = {
            let mut g = state.lock_state();
            match g.pending_splits.first().cloned() {
                Some(s) => s,
                None => {
                    g.retry.split = false;
                    return;
                }
            }
        };
        match api::lobby::submit_split(&app, &split).await {
            outcome @ (PostOutcome::Ok(()) | PostOutcome::Rejected(_)) => {
                if matches!(outcome, PostOutcome::Rejected(_)) {
                    mlog!(
                        LogCat::Api,
                        "[split] server rejected split {} for lobby {}: dropping, not retried",
                        split.split_index,
                        split.lobby_id
                    );
                }
                {
                    let mut g = state.lock_state();
                    if g.pending_splits.first().is_some_and(|s| {
                        s.lobby_id == split.lobby_id && s.split_index == split.split_index
                    }) {
                        g.pending_splits.remove(0);
                    }
                }
                backoff = Duration::from_secs(crate::config::WS_RECONNECT_BASE_SECS);
            }
            PostOutcome::Transient => {
                mlog!(
                    LogCat::Api,
                    "[split] back unreachable, retrying in {backoff:?}"
                );
                tokio::time::sleep(backoff).await;
                backoff =
                    (backoff * 2).min(Duration::from_secs(crate::config::WS_RECONNECT_MAX_SECS));
            }
        }
    }
}
