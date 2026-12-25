use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::race::lobby::PlayerResult;
use crate::race::{Race, RaceResult, Stage};
use crate::replay::upload::Upload;
use crate::settings::Settings;
use crate::splits::Source;
use crate::state::{changes, read, Activity, Blocked, ConnectionStatus, State};
use crate::stream::{encoder::Encoder, sources::CaptureSource, StreamStatus};
use crate::training::TrainingView;

const FAILURES_BEFORE_UNAVAILABLE: u32 = 3;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AppView {
    pub username: Option<String>,
    pub connection: ConnectionStatus,
    pub clock: ClockView,
    pub settings: Settings,
    pub source: CaptureSource,
    pub encoders: Vec<Encoder>,
    pub screen: Screen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ClockView {
    pub offset_ms: i64,
    pub measured_at_ms: Option<i64>,
    pub measuring: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "name", rename_all = "snake_case")]
pub enum Screen {
    Outdated,
    Banned,
    Login { opening: bool },
    Race(RaceView),
    Training(TrainingView),
    Result(ResultView),
    Unavailable { retrying: bool },
    Home,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RaceView {
    pub lobby_id: String,
    pub code: String,
    pub game_name: String,
    pub category_name: Vec<String>,
    pub stage: Stage,
    pub stream: StreamStatus,
    pub failed_encoder: Option<Encoder>,
    pub whep_url: String,
    pub has_splits: bool,
    pub segments: Vec<String>,
    pub splits: Vec<Option<u64>>,
    pub autosplit: AutosplitView,
    pub started_at_ms: Option<i64>,
    pub finish_by_hand: bool,
    pub finish_sent: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct AutosplitView {
    pub autosplitter: bool,
    pub livesplit: bool,
    pub names_match: bool,
    pub run_in_progress: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ResultView {
    pub result: PlayerResult,
    pub replay_saved: bool,
    pub upload: Option<Upload>,
}

pub fn view(state: &State) -> AppView {
    let screen = screen(state);
    let shows_name = matches!(
        screen,
        Screen::Race(_) | Screen::Training(_) | Screen::Result(_) | Screen::Home
    );
    let account = state.account.as_ref().filter(|_| shows_name);
    AppView {
        username: account.map(|account| account.user.username.clone()),
        connection: state.connection.status,
        clock: ClockView {
            offset_ms: state.clock.offset_ms,
            measured_at_ms: state.clock.measured_at_ms,
            measuring: state.clock.measuring,
        },
        settings: state.settings.clone(),
        source: state.source.clone(),
        encoders: state.encoders.clone(),
        screen,
    }
}

fn screen(state: &State) -> Screen {
    match state.blocked {
        Some(Blocked::Outdated) => return Screen::Outdated,
        Some(Blocked::Banned) => return Screen::Banned,
        None => {}
    }
    if state.account.is_none() {
        return Screen::Login {
            opening: state.login.is_some(),
        };
    }
    match &state.activity {
        Activity::Race(race) => Screen::Race(race_view(state, race)),
        Activity::Training(training) => {
            Screen::Training(training.view(&state.clock, state.waiting_attempts))
        }
        Activity::Result(result) => Screen::Result(result_view(state, result)),
        Activity::Nothing if state.connection.failures >= FAILURES_BEFORE_UNAVAILABLE => {
            Screen::Unavailable {
                retrying: state.connection.status == ConnectionStatus::Connecting,
            }
        }
        Activity::Nothing => Screen::Home,
    }
}

fn race_view(state: &State, race: &Race) -> RaceView {
    let lobby = &race.lobby;
    let [autosplitter, livesplit] =
        [Source::Autosplitter, Source::LiveSplit].map(|source| &race.sources[source as usize]);
    RaceView {
        lobby_id: lobby.lobby_id.clone(),
        code: lobby.code.clone(),
        game_name: lobby.game_name.clone(),
        category_name: lobby.category_name.clone(),
        stage: race.stage(),
        stream: race.stream,
        failed_encoder: race.failed_encoder,
        whep_url: lobby.whep_url.clone(),
        has_splits: lobby.has_splits(),
        segments: race.segments.clone(),
        splits: race.sent.clone(),
        autosplit: AutosplitView {
            autosplitter: autosplitter.connected,
            livesplit: livesplit.connected,
            names_match: livesplit.names_match,
            run_in_progress: race.run_in_progress(),
        },
        started_at_ms: race.starts_at_ms.map(|ms| ms - state.clock.offset_ms),
        finish_by_hand: race.is_finished_by_hand(),
        finish_sent: race.finish_ms.is_some(),
    }
}

fn result_view(state: &State, result: &RaceResult) -> ResultView {
    let upload = state.upload.as_ref();
    ResultView {
        result: result.result.clone(),
        replay_saved: result.recorded,
        upload: upload
            .filter(|upload| upload.lobby_id == result.lobby_id)
            .cloned(),
    }
}

pub async fn follow(app: AppHandle) {
    let mut changes = changes(&app);
    let mut sent = None;
    loop {
        let view = Some(read(&app, view));
        if view != sent {
            let _ = app.emit("app:view", &view);
            sent = view;
        }
        if changes.changed().await.is_err() {
            return;
        }
    }
}
