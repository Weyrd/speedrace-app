use std::future::Future;
use std::time::Duration;

use reqwest::Method;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tokio::time::timeout;

use super::youtube::{self, YoutubeError};
use super::{edit, finish_recordings, Recording};
use crate::logging::{info, warn};
use crate::server::http::{call, retry, ApiError, ErrorCode, LobbyAction};
use crate::state::{change, State};

const BACK_LIMIT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UploadPhase {
    Preparing,
    Uploading,
    Processing,
    Done,
    Failed,
    QuotaExhausted,
    Abandoned,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Upload {
    pub lobby_id: String,
    pub phase: UploadPhase,
    pub sent_bytes: u64,
    pub total_bytes: u64,
}

impl Upload {
    pub fn preparing(lobby_id: &str) -> Self {
        Self {
            lobby_id: lobby_id.to_string(),
            phase: UploadPhase::Preparing,
            sent_bytes: 0,
            total_bytes: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    pub upload_ticket: String,
    pub resumable_url: String,
}

fn update(app: &AppHandle, lobby_id: &str, f: impl FnOnce(&mut Upload)) {
    change(app, |state| {
        let shown = state.upload.as_mut();
        if let Some(upload) = shown.filter(|upload| upload.lobby_id == lobby_id) {
            f(upload);
        }
    });
}

pub(super) fn show(app: &AppHandle, lobby_id: &str, phase: UploadPhase) {
    update(app, lobby_id, |upload| {
        if upload.phase != UploadPhase::Abandoned {
            upload.phase = phase;
        }
    });
}

pub(super) fn hide(app: &AppHandle, lobby_id: &str) {
    change(app, |state| {
        state.upload.take_if(|upload| upload.lobby_id == lobby_id);
    });
}

pub(super) fn is_abandoned(state: &State, lobby_id: &str) -> bool {
    state
        .upload
        .as_ref()
        .is_some_and(|upload| upload.lobby_id == lobby_id && upload.phase == UploadPhase::Abandoned)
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
    from_back(retry(|| async {
        let answer = call(app, Method::POST, &path, Some(&body)).await;
        answer.map_err(|e| match e.code() {
            Some(ErrorCode::UploadVideoNotFound | ErrorCode::RaceHistoryNotFound) => {
                ApiError::Unreachable
            }
            _ => e,
        })
    }))
    .await
}

fn after_refusal(e: &ApiError) -> Option<UploadPhase> {
    match e.code() {
        Some(
            ErrorCode::UploadNotEligible
            | ErrorCode::YoutubeUploadDisabled
            | ErrorCode::LobbyNotFound
            | ErrorCode::PlayerNotInLobby
            | ErrorCode::RaceHistoryNotFound,
        ) => None,
        Some(ErrorCode::UploadQuotaInsufficient | ErrorCode::YoutubeQuotaExhausted) => {
            Some(UploadPhase::QuotaExhausted)
        }
        _ => Some(UploadPhase::Failed),
    }
}

pub async fn send(app: &AppHandle, recording: &Recording) -> Option<UploadPhase> {
    let lobby_id = &recording.lobby_id;
    let mut kept_ticket = recording.ticket.clone();
    let mut sent_video = None;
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
                Err(YoutubeError::Failed) => break,
            },
        };
        show(app, lobby_id, UploadPhase::Processing);
        match complete(app, lobby_id, &ticket.upload_ticket, &video_id).await {
            Ok(()) => return Some(UploadPhase::Done),
            Err(e) if e.code() == Some(ErrorCode::UploadTicketInvalid) => {
                warn!("upload ticket of {lobby_id} expired");
                sent_video = Some(video_id);
            }
            Err(_) => break,
        }
    }
    Some(UploadPhase::Failed)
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

pub fn abandon(app: &AppHandle) {
    let lobby_id = change(app, |state| {
        let upload = state.upload.as_mut()?;
        let can_stop = matches!(
            upload.phase,
            UploadPhase::Preparing | UploadPhase::Uploading
        );
        if !can_stop {
            return None;
        }
        upload.phase = UploadPhase::Abandoned;
        Some(upload.lobby_id.clone())
    });
    if let Some(lobby_id) = lobby_id {
        edit(app, &lobby_id, |recording| recording.upload = false);
    }
}

pub fn try_again(app: &AppHandle) {
    let lobby_id = change(app, |state| {
        let upload = state.upload.as_mut()?;
        let can_retry = matches!(
            upload.phase,
            UploadPhase::Failed | UploadPhase::QuotaExhausted | UploadPhase::Abandoned
        );
        if !can_retry {
            return None;
        }
        *upload = Upload::preparing(&upload.lobby_id);
        Some(upload.lobby_id.clone())
    });
    let Some(lobby_id) = lobby_id else {
        return;
    };
    if !edit(app, &lobby_id, |recording| recording.upload = true) {
        hide(app, &lobby_id);
    }
    change(app, |state| {
        if let Some(account) = &mut state.account {
            let runtime = tauri::async_runtime::handle();
            let work = finish_recordings(app.clone());
            account.tasks.spawn_on(work, runtime.inner());
        }
    });
}
