pub mod assemble;
pub mod parts;
pub mod upload;
pub mod youtube;

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use std::{fs, io};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex;

use crate::logging::{info, warn};
use crate::race::lobby::RaceType;
use crate::state::{change, read, wait_until, Activity, State};
use crate::storage::{self, Folders};
use crate::stream::{self, encoder::Encoder};
use upload::{Ticket, Upload, UploadError, UploadPhase};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplayFailure {
    DiskFull,
    Unknown,
}

impl ReplayFailure {
    fn of(error: &io::Error) -> Self {
        if error.kind() == io::ErrorKind::StorageFull {
            Self::DiskFull
        } else {
            Self::Unknown
        }
    }
}

pub fn failed(app: &AppHandle, lobby_id: &str, failure: ReplayFailure) {
    change(app, |state| {
        if let Some(race) = state.activity.race(lobby_id) {
            race.replay_error = Some(failure);
        }
    });
}

const FILE_PREFIX: &str = "speedrace_";
const KEPT_FOR: Duration = Duration::from_secs(7 * 86_400);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recording {
    pub user_id: String,
    pub lobby_id: String,
    pub game_name: String,
    pub category_name: Vec<String>,
    pub created_at_ms: i64,
    pub file: PathBuf,
    pub upload: bool,
    pub encoder: Encoder,
    pub fps: u32,
    pub kbps: u32,
    pub countdown_at_ms: Option<i64>,
    pub parts_started_at_ms: Vec<i64>,
    pub ticket: Option<Ticket>,
}

pub fn create(app: &AppHandle, lobby_id: &str, encoder: Encoder) -> Option<Recording> {
    read(app, |state| new_recording(state, lobby_id, encoder))
}

fn new_recording(state: &State, lobby_id: &str, encoder: Encoder) -> Option<Recording> {
    let Activity::Race(race) = &state.activity else {
        return None;
    };
    let lobby = &race.lobby;
    let is_ranked = lobby.race_type == RaceType::Ranked;
    if lobby.lobby_id != lobby_id || !(is_ranked || state.settings.replay_casual) {
        return None;
    }
    let user = &state.account.as_ref()?.user;
    let date = chrono::Local::now()
        .format("%d-%m-%Y %Hh%Mm%Ss")
        .to_string();
    let name = file_name(
        &lobby.game_name,
        &lobby.category_name,
        &user.username,
        &date,
    );
    Some(Recording {
        user_id: user.id.clone(),
        lobby_id: lobby.lobby_id.clone(),
        game_name: lobby.game_name.clone(),
        category_name: lobby.category_name.clone(),
        created_at_ms: chrono::Utc::now().timestamp_millis(),
        file: Path::new(&state.settings.replay_dir).join(name),
        upload: is_ranked,
        encoder,
        fps: state.settings.framerate,
        kbps: state.settings.bitrate_kbps,
        countdown_at_ms: None,
        parts_started_at_ms: Vec::new(),
        ticket: None,
    })
}

fn file_name(game: &str, category: &[String], username: &str, date: &str) -> String {
    let category = match category {
        [] => String::new(),
        [only] => only.clone(),
        [.., parent, leaf] => format!("{parent} ({leaf})"),
    };
    let mut words: Vec<String> = [game, &category, username].map(safe_name).into();
    words.retain(|word| !word.is_empty());
    words.push(date.to_string());
    format!("{FILE_PREFIX}{}.mp4", words.join(" - "))
}

fn safe_name(text: &str) -> String {
    let safe = text.chars().filter(|c| *c != '\'').map(|c| match c {
        '%' => '％',
        c if r#"<>:"/\|?*"#.contains(c) || c.is_control() => '-',
        c => c,
    });
    safe.collect::<String>().trim().to_string()
}

pub fn parts_folder(recording: &Recording) -> PathBuf {
    recording.file.with_extension("parts")
}

fn path(app: &AppHandle, lobby_id: &str) -> PathBuf {
    let folder = app.state::<Folders>().recordings();
    folder.join(format!("{lobby_id}.json"))
}

pub fn load(app: &AppHandle, lobby_id: &str) -> Option<Recording> {
    storage::read_json(&path(app, lobby_id))
}

pub fn save(app: &AppHandle, recording: &Recording) -> std::io::Result<()> {
    storage::write_json(&path(app, &recording.lobby_id), recording)
}

fn edit(app: &AppHandle, lobby_id: &str, f: impl FnOnce(&mut Recording)) -> bool {
    let Some(mut recording) = load(app, lobby_id) else {
        return false;
    };
    f(&mut recording);
    if let Err(e) = save(app, &recording) {
        warn!("recording {lobby_id} not saved: {e}");
    }
    true
}

fn forget(app: &AppHandle, lobby_id: &str) {
    if let Err(e) = storage::remove(&path(app, lobby_id)) {
        warn!("recording {lobby_id} not forgotten: {e}");
    }
}

fn load_all(folders: &Folders) -> Vec<Recording> {
    let files = fs::read_dir(folders.recordings()).into_iter().flatten();
    files
        .flatten()
        .map(|file| file.path())
        .filter(|path| path.extension().is_some_and(|x| x == "json"))
        .filter_map(|path| storage::read_json(&path))
        .collect()
}

pub fn waiting(folders: &Folders, user_id: &str) -> Vec<Upload> {
    let mut recordings = load_all(folders);
    recordings.retain(|recording| recording.user_id == user_id && recording.upload);
    recordings.sort_by_key(|recording| recording.created_at_ms);
    recordings.iter().map(Upload::queued).collect()
}

pub async fn finish_recordings(app: AppHandle) {
    static TURN: Mutex<()> = Mutex::const_new(());
    let _turn = TURN.lock().await;
    let mut is_quota_reached = false;
    for recording in unfinished(&app) {
        let lobby_id = recording.lobby_id;
        if is_quota_reached && recording.upload {
            upload::enlist(&app, &lobby_id);
            continue;
        }
        if read(&app, |state| must_stop(state, &lobby_id)) {
            return;
        }
        let _ = stream::stop_live(&app, &lobby_id).await;
        tokio::select! {
            biased;
            () = wait_until(&app, |state| must_stop(state, &lobby_id)) => {
                upload::requeue(&app, &lobby_id);
                return;
            }
            is_refused = finish(&app, &lobby_id) => is_quota_reached |= is_refused,
        }
    }
}

fn must_stop(state: &State, lobby_id: &str) -> bool {
    let is_other_awaited = state
        .uploads
        .iter()
        .any(|upload| upload.lobby_id != lobby_id && upload.phase == UploadPhase::Preparing);
    upload::is_paused(state) || is_other_awaited
}

fn unfinished(app: &AppHandle) -> Vec<Recording> {
    let mut recordings = load_all(&app.state::<Folders>());
    read(app, |state| {
        let Some(account) = &state.account else {
            return Vec::new();
        };
        recordings.retain(|recording| recording.user_id == account.user.id);
        recordings.sort_by_key(|recording| {
            let mut queue = state.uploads.iter();
            let place = queue.position(|upload| upload.lobby_id == recording.lobby_id);
            (place.unwrap_or(usize::MAX), recording.created_at_ms)
        });
        recordings
    })
}

async fn finish(app: &AppHandle, lobby_id: &str) -> bool {
    upload::enlist(app, lobby_id);
    let is_listed = read(app, |state| upload::of(state, lobby_id).is_some());
    upload::show(app, lobby_id, UploadPhase::Preparing);
    let Some(recording) = load(app, lobby_id) else {
        upload::hide(app, lobby_id);
        return false;
    };
    if !assemble::has_video(&recording) {
        warn!("recording {lobby_id} has no video left");
        upload::hide(app, lobby_id);
        forget(app, lobby_id);
        return false;
    }
    if let Err(e) = assemble::assemble(&recording).await {
        warn!("replay of {lobby_id} not assembled: {e}");
        upload::fail(app, lobby_id, UploadError::Unknown);
        return false;
    }
    let _ = fs::remove_dir_all(parts_folder(&recording));
    if !recording.upload && !is_listed {
        forget(app, lobby_id);
        return false;
    }
    let phase = tokio::select! {
        biased;
        () = wait_until(app, |state| is_listed && upload::is_abandoned(state, lobby_id)) => {
            Some(Ok(UploadPhase::Abandoned))
        }
        phase = upload::send(app, &recording) => phase,
    };
    info!("upload of {lobby_id}: {phase:?}");
    match phase {
        None => {
            upload::hide(app, lobby_id);
            forget(app, lobby_id);
        }
        Some(Ok(UploadPhase::Done)) => {
            forget(app, lobby_id);
            if read(app, |state| state.settings.replay_delete_uploaded) {
                let _ = storage::remove(&recording.file);
            }
            upload::show(app, lobby_id, UploadPhase::Done);
        }
        Some(Ok(UploadPhase::Abandoned)) => {
            edit(app, lobby_id, |recording| recording.upload = false);
        }
        Some(Ok(phase)) => {
            upload::show(app, lobby_id, phase);
            return phase == UploadPhase::QuotaExhausted;
        }
        Some(Err(error)) => upload::fail(app, lobby_id, error),
    }
    false
}

pub async fn remove_old(app: AppHandle) {
    let settings = read(&app, |state| state.settings.clone());
    if !settings.replay_autodelete {
        return;
    }
    let due: Vec<PathBuf> = load_all(&app.state::<Folders>())
        .iter()
        .filter(|recording| recording.upload)
        .flat_map(|recording| [recording.file.clone(), parts_folder(recording)])
        .collect();
    let files = fs::read_dir(&settings.replay_dir).into_iter().flatten();
    for path in files.flatten().map(|file| file.path()) {
        if !is_ours(&path) || due.contains(&path) || !is_old(&path) {
            continue;
        }
        let removed = if path.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        match removed {
            Ok(()) => info!("old replay removed: {}", path.display()),
            Err(e) => warn!("old replay {} not removed: {e}", path.display()),
        }
    }
}

fn is_ours(path: &Path) -> bool {
    let name = path.file_name().and_then(|name| name.to_str());
    let kind = if path.is_dir() { "parts" } else { "mp4" };
    name.is_some_and(|name| name.starts_with(FILE_PREFIX))
        && path.extension().is_some_and(|x| x == kind)
}

fn is_old(path: &Path) -> bool {
    let changed = fs::metadata(path).and_then(|file| file.modified());
    changed.is_ok_and(|changed| {
        SystemTime::now()
            .duration_since(changed)
            .is_ok_and(|age| age > KEPT_FOR)
    })
}
