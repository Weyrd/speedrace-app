use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::race::lobby::{Lobby, LobbyClosedReason, PlayerResult};
use crate::training::attempt::{LiveTraining, TrainingSetup};

const PROTOCOL_VERSION: u32 = 4;

#[derive(Debug, Deserialize)]
#[serde(tag = "event", content = "payload", rename_all = "snake_case")]
pub enum ServerMessage {
    AuthOk {
        #[serde(default)]
        protocol_version: u32,
    },
    LobbySetup(Box<Lobby>),
    LobbyStart(LobbyStart),
    LobbyClosed {
        lobby_id: String,
        #[serde(default, deserialize_with = "known_or_none")]
        reason: Option<LobbyClosedReason>,
    },
    PlayerResult(PlayerResult),
    TrainingSetup(TrainingSetup),
    TrainingClosed {
        session_id: String,
    },
    Ping,
    #[serde(other)]
    Unknown,
}

pub fn known_or_none<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let value = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct LobbyStart {
    pub race_start_at_ms: i64,
    #[serde(default)]
    pub start_delay_ms: i64,
    #[serde(default)]
    pub countdown_start_at_ms: Option<i64>,
}

impl LobbyStart {
    pub fn starts_at_ms(&self) -> i64 {
        self.race_start_at_ms + self.start_delay_ms
    }
}

impl ServerMessage {
    pub fn parse(text: &str) -> serde_json::Result<Self> {
        #[derive(Serialize, Deserialize)]
        struct Name {
            event: String,
        }
        serde_json::from_str(text).or_else(|e| {
            let name: Name = serde_json::from_str(text)?;
            let without_payload = serde_json::to_value(name)?;
            match serde_json::from_value(without_payload) {
                Ok(Self::Unknown) => Ok(Self::Unknown),
                _ => Err(e),
            }
        })
    }
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage<'a> {
    Auth {
        token: &'a str,
        protocol_version: u32,
    },
    TrainingState {
        payload: LiveTraining,
    },
}

impl<'a> ClientMessage<'a> {
    pub fn auth(token: &'a str) -> Self {
        Self::Auth {
            token,
            protocol_version: PROTOCOL_VERSION,
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}
