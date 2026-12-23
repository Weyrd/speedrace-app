use tauri::AppHandle;

use super::client::{
    authed_get_json, authed_post_body_void_outcome, authed_post_void_outcome, PostOutcome,
};
use crate::config;
use crate::training::messages::TrainingSetup;
use crate::training::upload::SavedAttempt;

pub async fn fetch_current_session(app: &AppHandle) -> Option<Option<TrainingSetup>> {
    authed_get_json(app, config::TRAINING_CURRENT_PATH, "training").await
}

pub async fn post_attempt(app: &AppHandle, saved: &SavedAttempt) -> PostOutcome<()> {
    let path = config::training_attempts_path(&saved.session_id);
    authed_post_body_void_outcome(app, &path, &saved.attempt, "training").await
}

pub async fn post_end(app: &AppHandle, session_id: &str) -> PostOutcome<()> {
    let path = config::training_end_path(session_id);
    authed_post_void_outcome(app, &path, "training").await
}
