pub mod audio;
pub mod capture;
#[cfg(windows)]
pub mod capture_pipe;
pub mod encoder;
pub mod ffmpeg;
pub mod ffmpeg_args;
#[cfg(windows)]
pub mod gamecapture;
pub mod live;
pub mod overlay;
pub mod preview;
pub mod sources;
pub mod thumbs;
#[cfg(windows)]
pub mod wgc;

use std::fmt::Write;

use reqwest::Method;
use serde::Serialize;
use tauri::{AppHandle, Manager};
use tokio::sync::oneshot;

use crate::logging::{info, warn};
use crate::race::Stage;
use crate::server::http::{call, ApiError, ErrorCode, LobbyAction};
use crate::server::socket;
use crate::state::{change, changes, read, wait_until, Activity, State};
use capture::Capture;
use live::Live;
use preview::{Preview, PreviewEvent};
use sources::CaptureSource;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamStatus {
    #[default]
    Off,
    Connecting,
    Live,
    Reconnecting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamFailure {
    ConnectionLost,
    EncoderStopped,
    SourceLost,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "code", content = "detail", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StreamError {
    NotInStreamSetup,
    NoWhipUrl,
    FfmpegMissing(String),
    CaptureFailed(String),
    FfmpegSpawn(String),
    FfmpegRejectedArgs(String),
    NotLive,
    StreamReadyFailed(String),
}

#[derive(Default)]
pub struct Video(tokio::sync::Mutex<VideoState>);

#[derive(Default)]
struct VideoState {
    capture: Option<Capture>,
    running: Running,
}

#[derive(Default)]
enum Running {
    #[default]
    Nothing,
    Preview {
        shown: Shown,
        preview: Option<Preview>,
    },
    Live(Live),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Shown {
    lobby_id: String,
    source: CaptureSource,
}

enum Wanted {
    Nothing,
    Preview(Shown),
    OnlyLive(String),
}

fn wanted(state: &State) -> Wanted {
    let Activity::Race(race) = &state.activity else {
        return Wanted::Nothing;
    };
    let lobby_id = race.lobby.lobby_id.clone();
    if race.stage() != Stage::Setup || race.stream == StreamStatus::Connecting {
        return Wanted::OnlyLive(lobby_id);
    }
    Wanted::Preview(Shown {
        lobby_id,
        source: state.source.clone(),
    })
}

pub async fn follow(app: AppHandle) {
    let mut changes = changes(&app);
    loop {
        {
            let video = app.state::<Video>();
            let mut video = video.0.lock().await;
            changes.mark_unchanged();
            match read(&app, wanted) {
                Wanted::Nothing => video.close().await,
                Wanted::Preview(shown) => video.show(&app, shown).await,
                Wanted::OnlyLive(lobby_id) => {
                    if !video.is_live(&lobby_id) {
                        video.close().await;
                    }
                }
            }
        }
        if changes.changed().await.is_err() {
            return;
        }
    }
}

pub async fn publish(app: &AppHandle, lobby_id: &str) -> Result<(), StreamError> {
    info!("[publish] start");
    let video = app.state::<Video>();
    let mut video = video.0.lock().await;
    let whip_url = change(app, |state| {
        let race = state.activity.race(lobby_id);
        let race = race.filter(|race| race.stage() == Stage::Setup);
        let race = race.ok_or(StreamError::NotInStreamSetup)?;
        if race.lobby.whip_url.is_empty() {
            return Err(StreamError::NoWhipUrl);
        }
        race.stream = StreamStatus::Connecting;
        race.stream_error = None;
        race.failed_encoder = None;
        Ok(race.lobby.whip_url.clone())
    })?;
    let (result, was_announced) = video.go_live(app, lobby_id, whip_url).await;
    let is_wanted = change(app, |state| {
        let race = state.activity.race(lobby_id);
        let Some(race) = race.filter(|race| race.stream == StreamStatus::Connecting) else {
            return false;
        };
        race.stream = match result {
            Ok(()) => StreamStatus::Live,
            Err(_) => StreamStatus::Off,
        };
        true
    });
    let result = match result {
        Ok(()) if !is_wanted => {
            video.halt().await;
            Err(StreamError::NotLive)
        }
        result => result,
    };
    if result.is_err() && was_announced {
        let _ = tell_stopped(app, lobby_id).await;
    }
    info!("[publish] end: {result:?}");
    result
}

pub async fn stop_live(app: &AppHandle, lobby_id: &str) -> Result<(), String> {
    let was_live = change(app, |state| {
        let race = state.activity.race(lobby_id)?;
        if race.stage() == Stage::Racing {
            return None;
        }
        let was_live = race.stage() == Stage::Waiting;
        race.stream = StreamStatus::Off;
        Some(was_live)
    });
    if was_live.is_none() && read(app, |state| state.activity.is_race(lobby_id)) {
        return Err("the race has started".to_string());
    }
    let video = app.state::<Video>();
    let mut video = video.0.lock().await;
    if video.is_live(lobby_id) {
        video.halt().await;
    }
    if was_live == Some(true) {
        let told = tell_stopped(app, lobby_id).await;
        told.map_err(|e| format!("{e:?}"))?;
    }
    Ok(())
}

pub async fn forget_failed_preview(app: &AppHandle) {
    let video = app.state::<Video>();
    let mut video = video.0.lock().await;
    let is_dead = match &video.running {
        Running::Preview { preview, .. } => preview.as_ref().is_none_or(Preview::has_ended),
        _ => false,
    };
    if is_dead {
        video.halt().await;
        change(app, |_| {});
    }
}

pub fn select_game_window(app: &AppHandle, pid: u32) {
    let Some((hwnd, title)) = sources::window_of(pid) else {
        return;
    };
    change(app, |state| {
        let is_open = matches!(wanted(state), Wanted::Preview(_));
        let is_chosen =
            matches!(state.source, CaptureSource::Window { hwnd: chosen, .. } if chosen == hwnd);
        if is_open && !is_chosen {
            info!("[capture] game window selected, pid {pid}");
            state.source = CaptureSource::Window { hwnd, title };
        }
    });
}

pub async fn close(app: &AppHandle) {
    change(app, |state| state.activity = Activity::Nothing);
    app.state::<Video>().0.lock().await.close().await;
}

pub async fn diagnostics(app: &AppHandle) -> String {
    let mut text = String::new();
    let running = match app.state::<Video>().0.try_lock() {
        Err(_) => "busy",
        Ok(video) => match &video.running {
            Running::Nothing => "nothing",
            Running::Preview { preview: None, .. } => "failed preview",
            Running::Preview { .. } => "preview",
            Running::Live(_) => "live",
        },
    };
    let _ = writeln!(text, "video: {running}");
    let _ = match ffmpeg::path() {
        Ok(path) => writeln!(text, "ffmpeg: {}", path.display()),
        Err(e) => writeln!(text, "ffmpeg: {e}"),
    };
    text + &capture::diagnostics(&read(app, |state| state.source.clone()))
}

async fn tell_stopped(app: &AppHandle, lobby_id: &str) -> Result<(), ApiError> {
    let is_before_race = read(app, |state| {
        matches!(&state.activity, Activity::Race(race)
            if race.lobby.lobby_id == lobby_id && race.stage() != Stage::Racing)
    });
    if !is_before_race {
        return Ok(());
    }
    let path = LobbyAction::StreamStopped.path(lobby_id);
    let told = call::<()>(app, Method::POST, &path, None::<&()>).await;
    told.inspect_err(|e| warn!("[publish] stream-stopped not sent: {e:?}"))
}

impl VideoState {
    fn is_live(&self, lobby_id: &str) -> bool {
        matches!(&self.running, Running::Live(live) if live.lobby_id == lobby_id)
    }

    async fn show(&mut self, app: &AppHandle, shown: Shown) {
        if let Running::Preview { shown: current, .. } = &self.running {
            if *current == shown {
                return;
            }
        }
        self.halt().await;
        info!("[preview] start");
        let fps = read(app, |state| state.settings.framerate);
        let started = match self.open(&shown.source, fps).await {
            Ok(capture) => Preview::start(app, &shown.source, capture),
            Err(e) => Err(e),
        };
        let preview = started.map_err(|error| {
            warn!("[preview] failed: {error}");
            preview::send(app, PreviewEvent::Error { error });
        });
        self.running = Running::Preview {
            shown,
            preview: preview.ok(),
        };
    }

    async fn open(&mut self, source: &CaptureSource, fps: u32) -> Result<&Capture, String> {
        let capture = Capture::keep_or_open(self.capture.take(), source, fps).await?;
        Ok(self.capture.insert(capture))
    }

    async fn go_live(
        &mut self,
        app: &AppHandle,
        lobby_id: &str,
        whip_url: String,
    ) -> (Result<(), StreamError>, bool) {
        self.halt().await;
        let (on_live, is_live) = oneshot::channel();
        let live = Live::start(app, lobby_id, whip_url, self.capture.take(), on_live);
        let mut was_announced = false;
        let accepted = async {
            is_live.await.unwrap_or(Err(StreamError::NotLive))?;
            was_announced = true;
            announce(app, lobby_id).await
        };
        let is_connecting = |state: &State| {
            matches!(&state.activity, Activity::Race(race)
                if race.lobby.lobby_id == lobby_id && race.stream == StreamStatus::Connecting)
        };
        let result = tokio::select! {
            result = accepted => result,
            () = wait_until(app, |state| !is_connecting(state)) => Err(StreamError::NotLive),
        };
        match result {
            Ok(()) => self.running = Running::Live(live),
            Err(_) => self.capture = live.stop().await,
        }
        (result, was_announced)
    }

    async fn halt(&mut self) {
        match std::mem::take(&mut self.running) {
            Running::Nothing => {}
            Running::Preview { preview, .. } => {
                if let Some(preview) = preview {
                    preview.stop().await;
                }
            }
            Running::Live(live) => self.capture = live.stop().await,
        }
    }

    async fn close(&mut self) {
        self.halt().await;
        if let Some(capture) = self.capture.take() {
            capture.close().await;
        }
    }
}

async fn announce(app: &AppHandle, lobby_id: &str) -> Result<(), StreamError> {
    const TRIES: u32 = 8;
    const PAUSE: std::time::Duration = std::time::Duration::from_secs(1);

    let path = LobbyAction::StreamReady.path(lobby_id);
    let mut tries = 0;
    loop {
        tries += 1;
        let answer = call::<()>(app, Method::POST, &path, None::<&()>).await;
        let error = match answer {
            Ok(()) => {
                info!("[publish] stream ready after {tries} tries");
                return Ok(());
            }
            Err(e) => e,
        };
        let is_early = error.code() == Some(ErrorCode::StreamNotReady) || error.is_temporary();
        if matches!(
            error.code(),
            Some(ErrorCode::PlayerNotInLobby | ErrorCode::LobbyNotFound)
        ) {
            socket::read_again(app);
        }
        if tries == TRIES || !is_early {
            return Err(StreamError::StreamReadyFailed(format!("{error:?}")));
        }
        tokio::time::sleep(PAUSE).await;
    }
}
