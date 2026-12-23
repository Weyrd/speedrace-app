use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use super::messages::AttemptBody;
use super::{first_backoff, publish, wait};
use crate::api::client::PostOutcome;
use crate::api::training::post_attempt;
use crate::logging::{mlog, LogCat};
use crate::state::{GlobalState, LockGlobalState, SharedState};

#[derive(PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedAttempt {
    pub session_id: String,
    pub attempt: AttemptBody,
}

fn folder(app: &AppHandle, user_id: &str) -> Option<PathBuf> {
    let root = app.path().app_local_data_dir().ok()?;
    Some(root.join("training").join(user_id))
}

pub fn save(app: &AppHandle, user_id: &str, saved: &SavedAttempt) {
    let Some(folder) = folder(app, user_id) else {
        return;
    };
    let path = folder.join(format!("{}.json", saved.attempt.attempt_id));
    let written = serde_json::to_vec(saved)
        .map_err(Into::into)
        .and_then(|bytes| fs::create_dir_all(&folder).and_then(|()| fs::write(path, bytes)));
    if let Err(e) = written {
        mlog!(LogCat::Lifecycle, "[training] attempt not saved: {e}");
    }
}

fn read(path: &PathBuf) -> Option<SavedAttempt> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

pub fn saved_attempts(app: &AppHandle, user_id: &str) -> Vec<(PathBuf, SavedAttempt)> {
    folder(app, user_id)
        .and_then(|folder| fs::read_dir(folder).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| Some((entry.path(), read(&entry.path())?)))
        .collect()
}

fn ended_attempts(app: &AppHandle, g: &GlobalState) -> Vec<(PathBuf, SavedAttempt)> {
    let Some(user) = &g.user else {
        return Vec::new();
    };
    let running = g
        .training
        .session
        .as_ref()
        .and_then(|session| session.attempt.as_ref())
        .filter(|attempt| attempt.is_running())
        .map(|attempt| attempt.body().attempt_id);
    let mut ended = saved_attempts(app, &user.id);
    ended.retain(|(_, saved)| Some(&saved.attempt.attempt_id) != running.as_ref());
    ended
}

pub fn send_attempts(app: &AppHandle, state: &SharedState) {
    if std::mem::replace(&mut state.lock_state().training.sending, true) {
        return;
    }
    let app = app.clone();
    let state = state.clone();
    tauri::async_runtime::spawn(async move {
        let mut backoff = first_backoff();
        while let Some((path, saved)) = next_to_send(&app, &state) {
            match post_attempt(&app, &saved).await {
                PostOutcome::Ok(()) | PostOutcome::Rejected(_) => {
                    let _guard = state.lock_state();
                    if read(&path).as_ref() == Some(&saved) {
                        let _ = fs::remove_file(&path);
                    }
                    backoff = first_backoff();
                }
                PostOutcome::Transient => {
                    let pending = ended_attempts(&app, &state.lock_state()).len();
                    set_pending(&app, &state, pending);
                    wait(&mut backoff).await;
                }
            }
        }
        set_pending(&app, &state, 0);
    });
}

fn next_to_send(app: &AppHandle, state: &SharedState) -> Option<(PathBuf, SavedAttempt)> {
    let mut guard = state.lock_state();
    let next = ended_attempts(app, &guard).into_iter().next();
    guard.training.sending = next.is_some();
    next
}

fn set_pending(app: &AppHandle, state: &SharedState, pending: usize) {
    let before = std::mem::replace(&mut state.lock_state().training.pending_count, pending);
    if before != pending {
        publish(app, state);
    }
}
