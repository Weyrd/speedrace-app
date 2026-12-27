use tauri::{AppHandle, Manager};
use tokio::sync::watch;

use crate::account::{login::Login, Account};
use crate::clock::Clock;
use crate::race::lobby::LobbyClosedReason;
use crate::race::{Race, RaceResult};
use crate::replay::upload::Upload;
use crate::settings::Settings;
use crate::stream::{encoder::Encoder, sources::CaptureSource};
use crate::training::Training;

#[derive(Default)]
pub struct State {
    pub account: Option<Account>,
    pub login: Option<Login>,
    pub blocked: Option<Blocked>,
    pub connection: Connection,
    pub activity: Activity,
    pub closed_reason: Option<LobbyClosedReason>,
    pub ended_training_id: Option<String>,
    pub waiting_attempts: usize,
    pub source: CaptureSource,
    pub encoders: Vec<Encoder>,
    pub uploads: Vec<Upload>,
    pub settings: Settings,
    pub clock: Clock,
    pub shortcut_paused: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    Banned,
    Outdated,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Connection {
    pub status: ConnectionStatus,
    pub failures: u32,
    pub was_connected: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionStatus {
    #[default]
    Disconnected,
    Connecting,
    Connected,
}

#[derive(Default)]
pub enum Activity {
    #[default]
    Nothing,
    Race(Box<Race>),
    Training(Box<Training>),
    Result(RaceResult),
}

impl Activity {
    pub fn race(&mut self, lobby_id: &str) -> Option<&mut Race> {
        match self {
            Activity::Race(race) if race.lobby.lobby_id == lobby_id => Some(race),
            _ => None,
        }
    }

    pub fn is_race(&self, lobby_id: &str) -> bool {
        matches!(self, Activity::Race(race) if race.lobby.lobby_id == lobby_id)
    }

    pub fn training(&mut self, session_id: &str) -> Option<&mut Training> {
        match self {
            Activity::Training(training) if training.setup.session_id == session_id => {
                Some(training)
            }
            _ => None,
        }
    }
}

pub type Shared = watch::Sender<State>;

pub fn read<R>(app: &AppHandle, f: impl FnOnce(&State) -> R) -> R {
    f(&app.state::<Shared>().borrow())
}

pub fn change<R>(app: &AppHandle, f: impl FnOnce(&mut State) -> R) -> R {
    let mut result = None;
    app.state::<Shared>()
        .send_modify(|state| result = Some(f(state)));
    result.expect("send_modify runs its closure")
}

pub fn changes(app: &AppHandle) -> watch::Receiver<State> {
    app.state::<Shared>().subscribe()
}

pub async fn wait_until(app: &AppHandle, f: impl Fn(&State) -> bool) {
    let _ = changes(app).wait_for(|state| f(state)).await;
}
