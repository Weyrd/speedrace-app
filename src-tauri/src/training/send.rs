use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use reqwest::Method;
use serde::Serialize;
use tauri::{AppHandle, Manager};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::Notify;

use super::attempt::{SavedAttempt, TrainingSetup};
use crate::logging::{error, warn};
use crate::server::http::{call, retry, ApiError};
use crate::state::{change, read, Activity};
use crate::storage::{self, Folders};

struct Files {
    folder: PathBuf,
    attempts: Vec<SavedAttempt>,
}

impl Files {
    fn open(app: &AppHandle, user_id: &str) -> Self {
        let folder = app.state::<Folders>().attempts(user_id);
        let entries = fs::read_dir(&folder).into_iter().flatten().flatten();
        let paths = entries.map(|entry| entry.path());
        let mut attempts: Vec<SavedAttempt> = paths
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
            })
            .filter_map(|path| storage::read_json(&path))
            .collect();
        attempts.sort_by_key(|saved| saved.attempt.started_at_ms);
        Self { folder, attempts }
    }

    fn path(&self, saved: &SavedAttempt) -> PathBuf {
        let id = &saved.attempt.attempt_id;
        self.folder.join(format!("{id}.json"))
    }

    fn keep(&mut self, saved: SavedAttempt) {
        if let Err(e) = storage::write_json(&self.path(&saved), &saved) {
            error!("attempt not saved on the disk: {e}");
        }
        let id = &saved.attempt.attempt_id;
        let mut attempts = self.attempts.iter_mut();
        match attempts.find(|known| known.attempt.attempt_id == *id) {
            Some(known) => *known = saved,
            None => self.attempts.push(saved),
        }
    }

    fn forget(&mut self, sent: &SavedAttempt) {
        let Some(index) = self.attempts.iter().position(|known| known == sent) else {
            return;
        };
        self.attempts.remove(index);
        if let Err(e) = storage::remove(&self.path(sent)) {
            warn!("attempt sent but not removed from the disk: {e}");
        }
    }

    fn ended(&self, app: &AppHandle) -> Vec<&SavedAttempt> {
        let running = read(app, |state| match &state.activity {
            Activity::Training(training) => {
                let attempt = training.attempt.as_ref().filter(|a| a.is_running());
                attempt.map(|attempt| attempt.id.clone())
            }
            _ => None,
        });
        let attempts = self.attempts.iter();
        attempts
            .filter(|saved| Some(&saved.attempt.attempt_id) != running.as_ref())
            .collect()
    }
}

fn lock(files: &Mutex<Files>) -> MutexGuard<'_, Files> {
    files.lock().unwrap_or_else(PoisonError::into_inner)
}

pub async fn follow(app: AppHandle, user_id: String, mut new: UnboundedReceiver<SavedAttempt>) {
    let files = Mutex::new(Files::open(&app, &user_id));
    let changed = Notify::new();
    let write = async {
        while let Some(saved) = new.recv().await {
            lock(&files).keep(saved);
            changed.notify_one();
        }
    };
    let send = async {
        loop {
            match retry(|| send_next(&app, &user_id, &files)).await {
                Ok(true) => {}
                Ok(false) | Err(_) => changed.notified().await,
            }
        }
    };
    tokio::join!(write, send);
}

async fn send_next(app: &AppHandle, user_id: &str, files: &Mutex<Files>) -> Result<bool, ApiError> {
    let next = lock(files).ended(app).first().copied().cloned();
    let Some(saved) = next else {
        show_waiting(app, user_id, 0);
        return Ok(false);
    };
    let path = format!("/api/v1/training/sessions/{}/attempts", saved.session_id);
    match post(app, &path, Some(&saved.attempt)).await {
        Err(e) if e.is_temporary() => {
            let waiting = lock(files).ended(app).len();
            show_waiting(app, user_id, waiting);
            return Err(e);
        }
        Err(e) => error!("attempt {} dropped: {e:?}", saved.attempt.attempt_id),
        Ok(()) => {}
    }
    lock(files).forget(&saved);
    Ok(true)
}

fn show_waiting(app: &AppHandle, user_id: &str, count: usize) {
    if read(app, |state| state.waiting_attempts) == count {
        return;
    }
    change(app, |state| {
        if state.account.as_ref().is_some_and(|a| a.user.id == user_id) {
            state.waiting_attempts = count;
        }
    });
}

pub fn next_number(app: &AppHandle, user_id: &str, setup: &TrainingSetup) -> u32 {
    let saved = Files::open(app, user_id).attempts;
    let numbers = saved
        .iter()
        .filter(|saved| saved.session_id == setup.session_id && !saved.attempt.splits.is_empty())
        .map(|saved| saved.attempt.attempt_number + 1);
    numbers.fold(setup.next_attempt_number, u32::max)
}

pub async fn read_current(app: &AppHandle) -> Result<Option<TrainingSetup>, ApiError> {
    let path = "/api/v1/training/sessions/current";
    call(app, Method::GET, path, None::<&()>).await
}

pub async fn end_session(app: &AppHandle, session_id: &str) -> Result<(), ApiError> {
    let path = format!("/api/v1/training/sessions/{session_id}/end");
    post(app, &path, None::<&()>).await
}

async fn post(app: &AppHandle, path: &str, body: Option<&impl Serialize>) -> Result<(), ApiError> {
    let answer = call(app, Method::POST, path, body).await;
    answer.map_err(|e| match e {
        ApiError::Unreadable => ApiError::Unreachable,
        e => e,
    })
}
