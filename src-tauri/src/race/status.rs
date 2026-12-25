use std::time::Duration;

use serde::Serialize;
use tauri::AppHandle;

use super::{post, Stage};
use crate::logging::{info, warn};
use crate::server::http::{ErrorCode, LobbyAction};
use crate::state::{changes, read, Activity, State};
use crate::stream::StreamStatus;

const RETRY_DELAY: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct AutosplitStatus {
    pub connected: bool,
    pub splits_valid: bool,
    pub run_in_progress: bool,
}

#[derive(Clone, Default, PartialEq, Eq)]
struct Told {
    lobby_id: String,
    autosplit: Option<AutosplitStatus>,
    stream_ready: bool,
}

fn wanted(state: &State) -> Option<Told> {
    let Activity::Race(race) = &state.activity else {
        return None;
    };
    let needs_source = race.engine.is_some() && race.finish_ms.is_none();
    let autosplit = needs_source.then(|| {
        let source = race.leading();
        AutosplitStatus {
            connected: source.is_some_and(|source| source.connected),
            splits_valid: source.is_none_or(|source| source.names_match),
            run_in_progress: race.run_in_progress(),
        }
    });
    Some(Told {
        lobby_id: race.lobby.lobby_id.clone(),
        autosplit,
        stream_ready: race.stage() == Stage::Waiting && race.stream == StreamStatus::Live,
    })
}

pub async fn follow(app: &AppHandle) {
    let mut changes = changes(app);
    let mut told = Told::default();
    loop {
        if let Some(wanted) = read(app, wanted) {
            if told.lobby_id != wanted.lobby_id {
                told = Told {
                    lobby_id: wanted.lobby_id.clone(),
                    ..Told::default()
                };
            }
            if !tell(app, &mut told, wanted).await {
                tokio::time::sleep(RETRY_DELAY).await;
                continue;
            }
        }
        if changes.changed().await.is_err() {
            return std::future::pending().await;
        }
    }
}

async fn tell(app: &AppHandle, told: &mut Told, wanted: Told) -> bool {
    let lobby_id = &wanted.lobby_id;
    told.stream_ready &= wanted.stream_ready;
    let mut is_told = true;
    if let Some(status) = wanted.autosplit {
        if told.autosplit != Some(status) {
            info!("autosplit status: {status:?}");
            if is_answered(app, lobby_id, LobbyAction::AutosplitStatus, Some(&status)).await {
                told.autosplit = Some(status);
            } else {
                is_told = false;
            }
        }
    }
    if wanted.stream_ready && !told.stream_ready {
        told.stream_ready = is_answered(app, lobby_id, LobbyAction::StreamReady, None::<&()>).await;
        is_told &= told.stream_ready;
    }
    is_told
}

async fn is_answered(
    app: &AppHandle,
    lobby_id: &str,
    action: LobbyAction,
    body: Option<&impl Serialize>,
) -> bool {
    match post(app, lobby_id, action, body).await {
        Ok(()) => true,
        Err(e) if e.is_temporary() || e.code() == Some(ErrorCode::StreamNotReady) => false,
        Err(e) => {
            warn!("{action:?} refused, not sent again: {e:?}");
            true
        }
    }
}
