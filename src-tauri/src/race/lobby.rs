use reqwest::Method;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::server::http::{call, ApiError};
use crate::server::messages::known_or_none;
use crate::server::split_files::WantedSplits;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RaceType {
    #[default]
    Casual,
    Ranked,
    Bingo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerStatus {
    Preparing,
    InProgress,
    Finished,
    Forfeited,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForfeitCause {
    AdminForced,
    Disconnected,
    StreamStopped,
    AutosplitLost,
    SplitsInvalid,
    Kicked,
    Expired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LobbyClosedReason {
    Left,
    Deleted,
    DeletedByReferee,
    Kicked,
    DeletedByAdmin,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Lobby {
    pub lobby_id: String,
    pub code: String,
    #[serde(default)]
    pub race_type: RaceType,
    pub player_status: PlayerStatus,
    pub whip_url: String,
    #[serde(default)]
    pub whep_url: String,
    pub game_name: String,
    pub category_name: Vec<String>,
    pub race_start_at_ms: Option<i64>,
    #[serde(default)]
    pub handicap: Option<Handicap>,
    #[serde(default)]
    pub game_id: String,
    #[serde(default)]
    pub race_config: Option<RaceConfig>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Handicap {
    #[serde(default)]
    pub start_delay_ms: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RaceConfig {
    pub category_split_id: Option<String>,
    pub split_resource_updated_at_ms: Option<i64>,
    pub autosplitter_updated_at_ms: Option<i64>,
    pub counter_config_updated_at_ms: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerResult {
    pub player_status: PlayerStatus,
    pub finishing_time_ms: Option<u64>,
    pub finish_position: Option<u32>,
    #[serde(default)]
    pub bingo: Option<BingoResult>,
    #[serde(default, deserialize_with = "known_or_none")]
    pub cause: Option<ForfeitCause>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BingoResult {
    pub outcome: String,
    pub claimed_squares: u32,
    pub total_squares: u32,
    pub duration_ms: i64,
    pub lobby_code: String,
    #[serde(default)]
    pub winners: Vec<String>,
}

impl Lobby {
    pub fn starts_at_ms(&self) -> Option<i64> {
        let delay_ms = self.handicap.map_or(0, |handicap| handicap.start_delay_ms);
        self.race_start_at_ms.map(|ms| ms + delay_ms)
    }

    pub fn has_splits(&self) -> bool {
        self.race_config
            .as_ref()
            .is_some_and(|config| config.split_resource_updated_at_ms.is_some())
    }

    pub fn wanted_splits(&self) -> Option<WantedSplits> {
        let config = self.race_config.as_ref()?;
        Some(WantedSplits {
            category_split_id: config.category_split_id.clone()?,
            splits_updated_at_ms: config.split_resource_updated_at_ms?,
            game_id: self.game_id.clone(),
            autosplitter_updated_at_ms: config.autosplitter_updated_at_ms,
            counters_updated_at_ms: config.counter_config_updated_at_ms,
        })
    }
}

pub async fn read_current(app: &AppHandle) -> Result<Option<Lobby>, ApiError> {
    call(app, Method::GET, "/api/v1/lobbies/current", None::<&()>).await
}
