pub mod counters;
pub mod lobby;
pub mod outbox;
pub mod status;

use std::time::{Duration, Instant};

use futures_util::future::join_all;
use reqwest::Method;
use serde::de::DeserializeOwned;
use serde::Serialize;
use tauri::AppHandle;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};
use tokio::task::JoinSet;

use crate::clock::{self, Clock};
use crate::logging::{info, warn};
use crate::replay::{self, upload, ReplayFailure};
use crate::server::http::{call, ApiError, ErrorCode, LobbyAction};
use crate::server::messages::LobbyStart;
use crate::server::socket::read_again;
use crate::server::split_files::{self, SplitFiles, WantedSplits};
use crate::splits::{
    run::{Run, Start},
    Engine, Source, SourceState, Update,
};
use crate::state::{change, changes, read, Activity, State};
use crate::stream::{self, encoder::Encoder, StreamFailure, StreamStatus};
use crate::window;
use counters::{Counters, Sample};
use lobby::{Lobby, LobbyClosedReason, PlayerResult, PlayerStatus, RaceType};
use outbox::{Message, Outbox};

const LOBBY_CHECK: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Setup,
    Waiting,
    Racing,
}

pub struct Race {
    pub lobby: Lobby,
    pub starts_at_ms: Option<i64>,
    pub countdown_at_ms: Option<i64>,
    pub stream: StreamStatus,
    pub stream_error: Option<StreamFailure>,
    pub failed_encoder: Option<Encoder>,
    pub recorded: bool,
    pub replay_error: Option<ReplayFailure>,
    pub autosplitter_failed: bool,
    pub resumed: bool,
    had_livesplit: bool,
    pub segments: Vec<String>,
    pub engine: Option<Engine>,
    pub sources: [SourceState; 2],
    pub source: Option<Source>,
    pub sent: Vec<Option<u64>>,
    pub finish_ms: Option<u64>,
    pub finish_refused: bool,
    start_sent: Option<(Source, u32)>,
    counters: Counters,
    outbox: Outbox,
    pub tasks: JoinSet<()>,
}

#[derive(Clone, Debug)]
pub struct RaceResult {
    pub lobby_id: String,
    pub code: String,
    pub race_type: RaceType,
    pub result: PlayerResult,
    pub recorded: bool,
    pub replay_error: Option<ReplayFailure>,
}

impl Race {
    pub fn new(lobby: Lobby) -> (Self, UnboundedReceiver<Message>) {
        let (outbox, messages) = Outbox::new();
        let race = Self {
            starts_at_ms: lobby.starts_at_ms(),
            lobby,
            countdown_at_ms: None,
            stream: StreamStatus::Off,
            stream_error: None,
            failed_encoder: None,
            recorded: false,
            replay_error: None,
            autosplitter_failed: false,
            resumed: false,
            had_livesplit: false,
            segments: Vec::new(),
            engine: None,
            sources: SourceState::both(0),
            source: None,
            sent: Vec::new(),
            finish_ms: None,
            finish_refused: false,
            start_sent: None,
            counters: Counters::default(),
            outbox,
            tasks: JoinSet::new(),
        };
        (race, messages)
    }

    pub fn stage(&self) -> Stage {
        if self.starts_at_ms.is_some() {
            Stage::Racing
        } else if matches!(self.stream, StreamStatus::Live | StreamStatus::Reconnecting) {
            Stage::Waiting
        } else {
            Stage::Setup
        }
    }

    pub fn has_started(&self, clock: &Clock) -> bool {
        self.starts_at_ms
            .is_some_and(|ms| Instant::now() >= clock.instant(ms))
    }

    pub fn is_finished_by_hand(&self) -> bool {
        let is_led = self.leading().is_some_and(|source| {
            let is_warm_up_over = self.finish_ms.is_none() && source.run.finished_at().is_some();
            source.connected && source.names_match && !is_warm_up_over
        });
        let has_missed_splits = self.resumed && self.source == Some(Source::Autosplitter);
        self.lobby.race_type != RaceType::Bingo
            && (self.finish_refused || has_missed_splits || !is_led)
    }

    pub fn can_finish_by_hand(&self) -> bool {
        self.finish_ms.is_none() && self.is_finished_by_hand()
    }

    pub fn run_in_progress(&self) -> bool {
        self.leading().is_some_and(|source| source.run.is_running())
    }

    fn first_connected(&self) -> Option<Source> {
        [Source::Autosplitter, Source::LiveSplit]
            .into_iter()
            .find(|source| self.sources[*source as usize].connected)
    }

    fn leading_source(&self) -> Option<Source> {
        self.source.or_else(|| self.first_connected())
    }

    fn leading(&self) -> Option<&SourceState> {
        Some(&self.sources[self.leading_source()? as usize])
    }

    fn current_start(&self, clock: &Clock) -> Option<Start> {
        let race_start = self.starts_at_ms.map(|ms| clock.instant(ms));
        let run = &self.leading()?.run;
        let is_warm_up_over = run
            .finished_at()
            .is_some_and(|end| race_start.is_none_or(|race_start| end < race_start));
        run.start.filter(|_| !is_warm_up_over)
    }

    fn load(&mut self, files: &SplitFiles) {
        self.segments = files.segments.clone();
        self.autosplitter_failed = files.autosplitter_failed;
        self.sent = vec![None; files.segments.len()];
        self.sources = SourceState::both(files.segments.len());
        self.counters = Counters::new(files.counters.clone());
    }

    pub fn on_update(&mut self, clock: &Clock, now: Instant, source: Source, update: Update) {
        let state = &mut self.sources[source as usize];
        match update {
            Update::Connection { connected, .. } => {
                let engine = self.engine.as_ref();
                let has_autosplitter = engine.is_some_and(Engine::has_autosplitter);
                let race_start = self.starts_at_ms.map(|ms| clock.instant(ms));
                let has_started = race_start.is_some_and(|race_start| now >= race_start);
                if connected && source == Source::LiveSplit && !has_started {
                    self.had_livesplit = true;
                }
                let is_too_late = connected
                    && source == Source::LiveSplit
                    && has_started
                    && !self.had_livesplit
                    && (!self.resumed || has_autosplitter);
                if is_too_late {
                    info!("LiveSplit connected after the start, ignored");
                    return;
                }
                state.connected = connected;
            }
            Update::SplitNames { matching } => state.names_match = matching,
            Update::Run(run) => {
                let is_abandoned = state.run.start.is_some() && run.start.is_none();
                state.run = run;
                if is_abandoned && self.source == Some(source) {
                    self.counters.keep_abandoned_run();
                } else if is_abandoned {
                    self.counters.forget_before_start();
                }
            }
            Update::Counter {
                name,
                value,
                at,
                split_index,
            } => self.count(clock, source, &name, value, at, split_index),
        }
        self.advance(clock, now);
    }

    pub fn advance(&mut self, clock: &Clock, now: Instant) {
        let race_start = self.starts_at_ms.map(|ms| clock.instant(ms));
        if self.source.is_none() {
            if let Some(race_start) = race_start.filter(|race_start| now >= *race_start) {
                self.choose_source(race_start);
            }
        }
        let Some(source) = self.source.or_else(|| self.first_connected()) else {
            return;
        };
        let state = &self.sources[source as usize];
        if !state.names_match || self.finish_ms.is_some() {
            return;
        }
        let run = state.run.clone();
        let Some(start) = run.start else {
            return;
        };
        if self.start_sent != Some((source, run.number)) {
            self.start_sent = Some((source, run.number));
            self.outbox.push(Message::RunStarted {
                at: start.at,
                guessed: start.guessed,
            });
        }
        let (Some(race_start), Some(_)) = (race_start, self.source) else {
            return;
        };
        if run.finished_at().is_some_and(|at| at < race_start) {
            return;
        }
        self.send_splits(&run, race_start);
        if let Some(at) = run.finished_at() {
            if !self.finish_refused {
                self.finish(clock, at);
            }
        }
    }

    pub fn finish(&mut self, clock: &Clock, at: Instant) {
        let race_start = self.starts_at_ms.map(|ms| clock.instant(ms));
        let Some(race_start) =
            race_start.filter(|race_start| self.finish_ms.is_none() && at >= *race_start)
        else {
            return;
        };
        let time_ms = millis_between(race_start, at);
        let start = self.current_start(clock);
        info!("finish set at {time_ms} ms");
        self.finish_ms = Some(time_ms);
        for message in self.counters.take_all() {
            self.outbox.push(message);
        }
        self.outbox.push(Message::Finish {
            time_ms,
            run_started_at_ms: start.map(|start| clock.server_ms(start.at)),
            start_rebuild: start.map(|start| start.guessed),
        });
    }

    pub fn finish_was_refused(&mut self) {
        self.finish_ms = None;
        self.finish_refused = true;
    }

    fn choose_source(&mut self, race_start: Instant) {
        self.source = self.first_connected();
        let Some(source) = self.source else {
            return;
        };
        info!("splits come from {source:?}");
        match source {
            Source::Autosplitter => {
                if let Some(engine) = &self.engine {
                    engine.race_started(race_start);
                }
                let index = self.sources[source as usize].run.splits.len();
                if index >= self.segments.len() {
                    self.counters.forget_before_start();
                }
                let split_index = Some(index as u32);
                for message in self.counters.release_at_start(split_index) {
                    self.outbox.push(message);
                }
            }
            Source::LiveSplit => {
                if let Some(engine) = &self.engine {
                    engine.start_livesplit_timer();
                }
            }
        }
    }

    fn send_splits(&mut self, run: &Run, race_start: Instant) {
        for (index, split) in run.splits.iter().enumerate() {
            let Some(split) = split else {
                continue;
            };
            if self.sent[index..].iter().any(Option::is_some) {
                continue;
            }
            let start_ms = self.sent.iter().flatten().max().copied().unwrap_or(0);
            let is_early = split.at < race_start;
            let end_ms = if is_early {
                0
            } else {
                millis_between(race_start, split.at).max(start_ms + 1)
            };
            self.sent[index] = Some(end_ms);
            self.outbox.push(Message::Split {
                index: index as u32,
                name: self.segments[index].clone(),
                start_ms,
                end_ms,
                before_gun_ms: is_early.then(|| millis_between(split.at, race_start)),
            });
            for message in self.counters.take_per_split() {
                self.outbox.push(message);
            }
        }
    }

    fn count(
        &mut self,
        clock: &Clock,
        source: Source,
        name: &str,
        value: i64,
        at: Instant,
        split_index: usize,
    ) {
        if self.finish_ms.is_some() || self.source.is_some_and(|chosen| chosen != source) {
            return;
        }
        let race_start = self.starts_at_ms.map(|ms| clock.instant(ms));
        let Some(race_start) =
            race_start.filter(|race_start| at >= *race_start && self.source.is_some())
        else {
            self.counters.hold_until_start(name, value);
            return;
        };
        if split_index >= self.segments.len() {
            return;
        }
        let sample = Sample {
            value: self.counters.race_total(name, value),
            split_index: Some(split_index as u32),
            at_ms: millis_between(race_start, at),
        };
        if let Some(message) = self.counters.add(name, sample) {
            self.outbox.push(message);
        }
    }
}

fn millis_between(from: Instant, to: Instant) -> u64 {
    to.saturating_duration_since(from).as_millis() as u64
}

pub fn enter(app: &AppHandle, lobby: Lobby) {
    let recorded = replay::load(app, &lobby.lobby_id).is_some();
    let is_new = change(app, |state| place(app, state, lobby, recorded));
    if is_new {
        clock::measure(app);
    }
}

fn place(app: &AppHandle, state: &mut State, lobby: Lobby, recorded: bool) -> bool {
    let is_done = matches!(
        lobby.player_status,
        PlayerStatus::Finished | PlayerStatus::Forfeited
    );
    if let Some(race) = state.activity.race(&lobby.lobby_id) {
        if !is_done {
            race.starts_at_ms = lobby.starts_at_ms().or(race.starts_at_ms);
            race.lobby = lobby;
        } else if race.finish_ms.is_none() {
            info!("lobby {} already done, back to home", lobby.lobby_id);
            state.activity = Activity::Nothing;
        }
        return false;
    }
    let is_shown = matches!(&state.activity, Activity::Result(result)
        if result.lobby_id == lobby.lobby_id);
    if is_done || is_shown || state.account.is_none() {
        return false;
    }
    info!("lobby {} entered", lobby.lobby_id);
    let runtime = tauri::async_runtime::handle();
    let lobby_id = lobby.lobby_id.clone();
    let wanted = lobby.wanted_splits();
    let (mut race, messages) = Race::new(lobby);
    race.recorded = recorded;
    race.resumed = race.has_started(&state.clock);
    race.tasks.spawn_on(
        send_messages(app.clone(), lobby_id.clone(), messages),
        runtime.inner(),
    );
    race.tasks.spawn_on(
        wait_for_start(app.clone(), lobby_id.clone()),
        runtime.inner(),
    );
    if let Some(wanted) = wanted {
        race.tasks.spawn_on(
            follow_splits(app.clone(), lobby_id, wanted),
            runtime.inner(),
        );
    }
    upload::pause(state, &race.lobby.lobby_id);
    state.activity = Activity::Race(Box::new(race));
    state.closed_reason = None;
    true
}

async fn follow_splits(app: AppHandle, lobby_id: String, wanted: WantedSplits) {
    let Some(files) = split_files::load(&app, &wanted).await else {
        warn!("no splits for lobby {lobby_id}, finish by hand only");
        return;
    };
    let (updates, receiver) = unbounded_channel();
    change(&app, |state| {
        let Some(race) = state.activity.race(&lobby_id) else {
            return;
        };
        race.load(&files);
        if race.lobby.race_type != RaceType::Bingo {
            race.engine = Some(Engine::start(&files, true, updates));
        }
    });
    apply_updates(app, lobby_id, receiver).await;
}

async fn apply_updates(
    app: AppHandle,
    lobby_id: String,
    mut updates: UnboundedReceiver<(Source, Update)>,
) {
    while let Some((source, update)) = updates.recv().await {
        let game_pid = match &update {
            Update::Connection { pid, .. } => *pid,
            _ => None,
        };
        change(&app, |state| {
            if let Some(race) = state.activity.race(&lobby_id) {
                race.on_update(&state.clock, Instant::now(), source, update);
            }
        });
        if let Some(pid) = game_pid {
            stream::select_game_window(&app, pid);
        }
    }
}

async fn wait_for_start(app: AppHandle, lobby_id: String) {
    let mut changes = changes(&app);
    let mut next_check = tokio::time::Instant::now() + LOBBY_CHECK;
    loop {
        let race_start = read(&app, |state| match &state.activity {
            Activity::Race(race) => race.starts_at_ms.map(|ms| state.clock.instant(ms)),
            _ => None,
        });
        let wait =
            race_start.map(|race_start| race_start.saturating_duration_since(Instant::now()));
        match wait {
            Some(Duration::ZERO) => {
                change(&app, |state| {
                    if let Some(race) = state.activity.race(&lobby_id) {
                        race.advance(&state.clock, Instant::now());
                    }
                });
                return;
            }
            Some(wait) => {
                let _ = tokio::time::timeout(wait, changes.changed()).await;
            }
            None => match tokio::time::timeout_at(next_check, changes.changed()).await {
                Ok(Ok(())) => {}
                Ok(Err(_)) => return,
                Err(_) => {
                    read_again(&app);
                    next_check += LOBBY_CHECK;
                }
            },
        }
    }
}

async fn send_messages(app: AppHandle, lobby_id: String, messages: UnboundedReceiver<Message>) {
    outbox::run(messages, |message| send(&app, &lobby_id, message)).await;
}

async fn send(app: &AppHandle, lobby_id: &str, message: Message) -> Result<(), ApiError> {
    let is_outdated = matches!(message, Message::RunStarted { .. })
        && read(app, |state| match &state.activity {
            Activity::Race(race) => race.current_start(&state.clock).is_none(),
            _ => true,
        });
    if is_outdated {
        return Ok(());
    }
    let (action, body) = (message.action(), message.request(Instant::now()));
    if !matches!(message, Message::Finish { .. }) {
        return post(app, lobby_id, action, Some(&body)).await;
    }
    match post(app, lobby_id, action, Some(&body)).await {
        Ok(result) => {
            show_result(app, lobby_id, result);
            Ok(())
        }
        Err(e) => {
            if !e.is_temporary() {
                change(app, |state| {
                    if let Some(race) = state.activity.race(lobby_id) {
                        race.finish_was_refused();
                    }
                });
                read_again(app);
            }
            Err(e)
        }
    }
}

async fn post<R: DeserializeOwned>(
    app: &AppHandle,
    lobby_id: &str,
    action: LobbyAction,
    body: Option<&impl Serialize>,
) -> Result<R, ApiError> {
    let result = call(app, Method::POST, &action.path(lobby_id), body).await;
    let code = result.as_ref().err().and_then(ApiError::code);
    if matches!(
        code,
        Some(
            ErrorCode::LobbyNotFound
                | ErrorCode::LobbyNotInProgress
                | ErrorCode::PlayerNotInLobby
                | ErrorCode::PlayerAlreadyDone
        )
    ) {
        read_again(app);
    }
    result
}

pub fn started(app: &AppHandle, start: LobbyStart) {
    let is_known = change(app, |state| {
        let Activity::Race(race) = &mut state.activity else {
            return false;
        };
        race.starts_at_ms = Some(start.starts_at_ms());
        race.countdown_at_ms = start.countdown_start_at_ms;
        true
    });
    if is_known {
        info!("start received, race at {}", start.starts_at_ms());
        clock::measure(app);
    } else {
        warn!("start received without a lobby, ignored");
    }
}

pub fn show_result(app: &AppHandle, lobby_id: &str, result: PlayerResult) {
    let is_finished = result.player_status == PlayerStatus::Finished;
    let recording = replay::load(app, lobby_id);
    let is_shown = change(app, |state| {
        let Some(race) = state.activity.race(lobby_id) else {
            return false;
        };
        let recorded = race.recorded;
        let race_type = race.lobby.race_type;
        let is_uploaded = recorded && is_finished && race_type == RaceType::Ranked;
        let shown = RaceResult {
            lobby_id: lobby_id.to_string(),
            code: race.lobby.code.clone(),
            race_type,
            result,
            recorded,
            replay_error: race.replay_error,
        };
        state.activity = Activity::Result(shown);
        upload::put_first(state, lobby_id, recording.filter(|_| is_uploaded));
        true
    });
    if !is_shown {
        return;
    }
    info!("result of lobby {lobby_id} shown, finished: {is_finished}");
    if is_finished {
        window::ask_attention(app);
    }
    read_again(app);
}

pub fn closed(app: &AppHandle, lobby_id: &str, reason: Option<LobbyClosedReason>) {
    let was_shown = change(app, |state| {
        let was_shown = state.activity.is_race(lobby_id);
        if was_shown {
            state.activity = Activity::Nothing;
            state.closed_reason = reason;
        }
        was_shown
    });
    if was_shown {
        read_again(app);
    }
}

pub fn finish_by_hand(app: &AppHandle, lobby_id: &str) {
    change(app, |state| {
        let Some(race) = state.activity.race(lobby_id) else {
            return;
        };
        if race.can_finish_by_hand() {
            race.finish(&state.clock, Instant::now());
        }
    });
}

pub fn reset_timer(app: &AppHandle, lobby_id: &str) {
    change(app, |state| {
        let Some(race) = state.activity.race(lobby_id) else {
            return;
        };
        if race.has_started(&state.clock) {
            return;
        }
        if let (Some(source), Some(engine)) = (race.leading_source(), &race.engine) {
            engine.reset(source);
        }
    });
}

pub async fn forfeit(app: &AppHandle, lobby_id: &str) -> Result<(), ApiError> {
    let counters = read(app, |state| match &state.activity {
        Activity::Race(race) if race.lobby.lobby_id == lobby_id => race.counters.clone().take_all(),
        _ => Vec::new(),
    });
    let now = Instant::now();
    join_all(counters.iter().map(|message| async move {
        let body = message.request(now);
        let _: Result<(), _> = post(app, lobby_id, message.action(), Some(&body)).await;
    }))
    .await;
    let result = post(app, lobby_id, LobbyAction::Forfeit, None::<&()>).await?;
    show_result(app, lobby_id, result);
    Ok(())
}

pub fn leave_result(app: &AppHandle) {
    change(app, |state| {
        let Activity::Result(result) = &state.activity else {
            return;
        };
        let shown = upload::of(state, &result.lobby_id);
        if !shown.is_some_and(|upload| upload.phase.is_active()) {
            state.activity = Activity::Nothing;
            upload::prune(state);
        }
    });
}
