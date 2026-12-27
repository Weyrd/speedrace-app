use std::future::Future;
use std::time::Duration;

use reqwest::Method;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tokio::time::{sleep, timeout, timeout_at, Instant};

use super::youtube::{self, YoutubeError};
use super::{assemble, edit, finish_recordings, forget, load, Recording};
use crate::logging::{info, warn};
use crate::server::http::{
    call, retry, ApiError, ErrorCode, LobbyAction, FIRST_DELAY, LONGEST_DELAY,
};
use crate::state::{change, read, Activity, State};

const BACK_LIMIT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UploadPhase {
    Queued,
    Preparing,
    Uploading,
    Processing,
    Done,
    Failed,
    QuotaExhausted,
    Abandoned,
}

impl UploadPhase {
    pub fn is_active(self) -> bool {
        matches!(self, Self::Preparing | Self::Uploading | Self::Processing)
    }

    pub fn is_over(self) -> bool {
        matches!(self, Self::Done | Self::Abandoned)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UploadError {
    NoConnection,
    Refused,
    VideoNotFound,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Upload {
    pub lobby_id: String,
    pub game_name: String,
    pub category_name: Vec<String>,
    pub recorded_at_ms: i64,
    pub phase: UploadPhase,
    pub sent_bytes: u64,
    pub total_bytes: u64,
    pub error: Option<UploadError>,
}

impl Upload {
    pub fn queued(recording: &Recording) -> Self {
        Self {
            lobby_id: recording.lobby_id.clone(),
            game_name: recording.game_name.clone(),
            category_name: recording.category_name.clone(),
            recorded_at_ms: recording.created_at_ms,
            phase: UploadPhase::Queued,
            sent_bytes: 0,
            total_bytes: 0,
            error: None,
        }
    }

    fn queue(&mut self) {
        self.phase = UploadPhase::Queued;
        self.sent_bytes = 0;
        self.total_bytes = 0;
        self.error = None;
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    pub upload_ticket: String,
    pub resumable_url: String,
}

pub fn is_paused(state: &State) -> bool {
    matches!(state.activity, Activity::Race(_))
}

pub fn of<'a>(state: &'a State, lobby_id: &str) -> Option<&'a Upload> {
    state
        .uploads
        .iter()
        .find(|upload| upload.lobby_id == lobby_id)
}

fn shown_lobby(state: &State) -> Option<&str> {
    match &state.activity {
        Activity::Result(result) => Some(&result.lobby_id),
        _ => None,
    }
}

pub fn prune(state: &mut State) {
    let mut uploads = std::mem::take(&mut state.uploads);
    let shown = shown_lobby(state);
    uploads.retain(|upload| !upload.phase.is_over() || shown == Some(upload.lobby_id.as_str()));
    state.uploads = uploads;
}

pub fn pause(state: &mut State, raced_lobby_id: &str) {
    state
        .uploads
        .retain(|upload| upload.lobby_id != raced_lobby_id && !upload.phase.is_over());
    for upload in &mut state.uploads {
        if upload.phase.is_active() {
            upload.queue();
        }
    }
}

pub fn put_first(state: &mut State, lobby_id: &str, recording: Option<Recording>) {
    state.uploads.retain(|upload| upload.lobby_id != lobby_id);
    if let Some(recording) = recording {
        let upload = Upload {
            phase: UploadPhase::Preparing,
            ..Upload::queued(&recording)
        };
        state.uploads.insert(0, upload);
    }
    prune(state);
}

pub(super) fn enlist(app: &AppHandle, lobby_id: &str) {
    let is_known = read(app, |state| {
        of(state, lobby_id).is_some() || shown_lobby(state) == Some(lobby_id)
    });
    if is_known {
        return;
    }
    if let Some(recording) = load(app, lobby_id).filter(|recording| recording.upload) {
        change(app, |state| state.uploads.push(Upload::queued(&recording)));
    }
}

fn update(app: &AppHandle, lobby_id: &str, f: impl FnOnce(&mut Upload)) {
    change(app, |state| {
        let mut uploads = state.uploads.iter_mut();
        if let Some(upload) = uploads.find(|upload| upload.lobby_id == lobby_id) {
            f(upload);
        }
        prune(state);
    });
}

pub(super) fn requeue(app: &AppHandle, lobby_id: &str) {
    update(app, lobby_id, |upload| {
        if upload.phase.is_active() {
            upload.queue();
        }
    });
}

pub(super) fn show(app: &AppHandle, lobby_id: &str, phase: UploadPhase) {
    update(app, lobby_id, |upload| {
        if upload.phase != UploadPhase::Abandoned {
            upload.phase = phase;
            upload.error = None;
        }
    });
}

pub(super) fn fail(app: &AppHandle, lobby_id: &str, error: UploadError) {
    update(app, lobby_id, |upload| {
        if upload.phase != UploadPhase::Abandoned {
            upload.phase = UploadPhase::Failed;
            upload.error = Some(error);
        }
    });
}

pub(super) fn hide(app: &AppHandle, lobby_id: &str) {
    change(app, |state| {
        state.uploads.retain(|upload| upload.lobby_id != lobby_id);
    });
}

pub(super) fn is_abandoned(state: &State, lobby_id: &str) -> bool {
    let is_pending =
        of(state, lobby_id).is_some_and(|upload| upload.phase != UploadPhase::Abandoned);
    state.account.is_some() && !is_pending
}

async fn from_back<T>(result: impl Future<Output = Result<T, ApiError>>) -> Result<T, ApiError> {
    timeout(BACK_LIMIT, result)
        .await
        .unwrap_or(Err(ApiError::Unreachable))
}

#[derive(Serialize)]
struct VodCompleteRequest<'a> {
    upload_ticket: &'a str,
    video_id: &'a str,
}

pub async fn ask_ticket(app: &AppHandle, lobby_id: &str, fresh: bool) -> Result<Ticket, ApiError> {
    let path = LobbyAction::RequestUploadTicket.path(lobby_id);
    let path = format!("{path}?fresh={fresh}");
    from_back(retry(|| call(app, Method::POST, &path, None::<&()>))).await
}

async fn complete(
    app: &AppHandle,
    lobby_id: &str,
    ticket: &str,
    video_id: &str,
) -> Result<(), ApiError> {
    let path = LobbyAction::VodComplete.path(lobby_id);
    let body = VodCompleteRequest {
        upload_ticket: ticket,
        video_id,
    };
    let deadline = Instant::now() + BACK_LIMIT;
    let mut delay = FIRST_DELAY;
    let mut last = ApiError::Unreachable;
    loop {
        let request = call::<()>(app, Method::POST, &path, Some(&body));
        let Ok(answer) = timeout_at(deadline, request).await else {
            return Err(last);
        };
        let Err(e) = answer else {
            return Ok(());
        };
        if !is_worth_completing_again(&e) {
            return Err(e);
        }
        last = e;
        if timeout_at(deadline, sleep(delay)).await.is_err() {
            return Err(last);
        }
        delay = (delay * 2).min(LONGEST_DELAY);
    }
}

fn is_worth_completing_again(e: &ApiError) -> bool {
    let is_not_known_yet = matches!(
        e.code(),
        Some(ErrorCode::UploadVideoNotFound | ErrorCode::RaceHistoryNotFound)
    );
    e.is_temporary() || is_not_known_yet
}

fn upload_error(e: &ApiError) -> UploadError {
    match e {
        ApiError::Unreachable => UploadError::NoConnection,
        ApiError::Unreadable => UploadError::Unknown,
        ApiError::Refused { .. } if e.code() == Some(ErrorCode::UploadVideoNotFound) => {
            UploadError::VideoNotFound
        }
        ApiError::Refused { .. } => UploadError::Refused,
    }
}

fn after_refusal(e: &ApiError) -> Option<Result<UploadPhase, UploadError>> {
    match e.code() {
        Some(
            ErrorCode::UploadNotEligible
            | ErrorCode::YoutubeUploadDisabled
            | ErrorCode::LobbyNotFound
            | ErrorCode::PlayerNotInLobby
            | ErrorCode::RaceHistoryNotFound,
        ) => None,
        Some(ErrorCode::UploadQuotaInsufficient | ErrorCode::YoutubeQuotaExhausted) => {
            Some(Ok(UploadPhase::QuotaExhausted))
        }
        _ => Some(Err(upload_error(e))),
    }
}

pub async fn send(
    app: &AppHandle,
    recording: &Recording,
) -> Option<Result<UploadPhase, UploadError>> {
    let lobby_id = &recording.lobby_id;
    let mut kept_ticket = recording.ticket.clone();
    let mut sent_video = None;
    let mut error = UploadError::Unknown;
    for fresh in [false, true] {
        let ticket = match kept_ticket.take() {
            Some(ticket) => ticket,
            None => match ask_ticket(app, lobby_id, fresh).await {
                Ok(ticket) => ticket,
                Err(e) => return after_refusal(&e),
            },
        };
        edit(app, lobby_id, |recording| {
            recording.ticket = Some(ticket.clone())
        });
        let video_id = match sent_video.take() {
            Some(video_id) => video_id,
            None => match send_video(app, recording, &ticket).await {
                Ok(video_id) => video_id,
                Err(YoutubeError::AddressExpired) => {
                    warn!("upload address of {lobby_id} expired");
                    continue;
                }
                Err(failure) => {
                    error = failure.into();
                    break;
                }
            },
        };
        show(app, lobby_id, UploadPhase::Processing);
        match complete(app, lobby_id, &ticket.upload_ticket, &video_id).await {
            Ok(()) => return Some(Ok(UploadPhase::Done)),
            Err(e) if e.code() == Some(ErrorCode::UploadTicketInvalid) => {
                warn!("upload ticket of {lobby_id} expired");
                sent_video = Some(video_id);
                error = UploadError::Refused;
            }
            Err(e) => {
                error = upload_error(&e);
                break;
            }
        }
    }
    Some(Err(error))
}

impl From<YoutubeError> for UploadError {
    fn from(error: YoutubeError) -> Self {
        match error {
            YoutubeError::NoConnection => Self::NoConnection,
            YoutubeError::Refused => Self::Refused,
            YoutubeError::FileMissing => Self::VideoNotFound,
            YoutubeError::AddressExpired | YoutubeError::Failed => Self::Unknown,
        }
    }
}

async fn send_video(
    app: &AppHandle,
    recording: &Recording,
    ticket: &Ticket,
) -> Result<String, YoutubeError> {
    let lobby_id = &recording.lobby_id;
    let on_progress = |sent_bytes, total_bytes| {
        update(app, lobby_id, |upload| {
            if upload.phase != UploadPhase::Abandoned {
                upload.phase = UploadPhase::Uploading;
            }
            upload.sent_bytes = sent_bytes;
            upload.total_bytes = total_bytes;
        });
    };
    let video_id = youtube::send_file(&ticket.resumable_url, &recording.file, on_progress).await?;
    info!("video {video_id} sent for {lobby_id}");
    Ok(video_id)
}

pub fn abandon(app: &AppHandle, lobby_id: &str) -> Result<(), String> {
    let is_abandoned = change(app, |state| {
        let mut uploads = state.uploads.iter_mut();
        let upload = uploads.find(|upload| upload.lobby_id == lobby_id);
        let can_stop = upload.filter(|upload| {
            matches!(
                upload.phase,
                UploadPhase::Queued | UploadPhase::Preparing | UploadPhase::Uploading
            )
        });
        let Some(upload) = can_stop else {
            return false;
        };
        upload.phase = UploadPhase::Abandoned;
        prune(state);
        true
    });
    if !is_abandoned {
        return Err("no upload to abandon".to_string());
    }
    edit(app, lobby_id, |recording| recording.upload = false);
    Ok(())
}

pub fn try_again(app: &AppHandle, lobby_id: &str) -> Result<(), String> {
    let can_retry = read(app, |state| {
        of(state, lobby_id).is_some_and(|upload| {
            matches!(
                upload.phase,
                UploadPhase::Failed | UploadPhase::QuotaExhausted | UploadPhase::Abandoned
            )
        })
    });
    if !can_retry {
        return Err("no upload to retry".to_string());
    }
    let has_video = load(app, lobby_id).is_some_and(|recording| assemble::has_video(&recording));
    if !has_video {
        hide(app, lobby_id);
        forget(app, lobby_id);
        return Err("the recording is gone".to_string());
    }
    edit(app, lobby_id, |recording| recording.upload = true);
    change(app, |state| {
        queue_again(state, lobby_id);
        if let Some(account) = &mut state.account {
            let runtime = tauri::async_runtime::handle();
            let work = finish_recordings(app.clone());
            account.tasks.spawn_on(work, runtime.inner());
        }
    });
    Ok(())
}

fn queue_again(state: &mut State, lobby_id: &str) {
    for upload in &mut state.uploads {
        if upload.lobby_id == lobby_id || upload.phase == UploadPhase::QuotaExhausted {
            upload.queue();
        }
    }
    let mut uploads = std::mem::take(&mut state.uploads);
    let shown = shown_lobby(state);
    uploads.sort_by_key(|upload| shown != Some(upload.lobby_id.as_str()));
    state.uploads = uploads;
}
