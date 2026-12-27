pub mod attempt;
pub mod send;

use std::time::Instant;

use serde::Serialize;
use tauri::AppHandle;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use tokio::task::JoinSet;

use crate::clock::Clock;
use crate::logging::{error, info};
use crate::replay::upload;
use crate::server::http::retry;
use crate::server::split_files::{self, SplitFiles};
use crate::splits::{run::Run, Engine, Source, SourceState, Update};
use crate::state::{change, read, Activity};
use attempt::{Attempt, LiveTraining, SavedAttempt, TrainingSetup};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrainingStatus {
    Loading,
    Ready,
    NoSource,
}

pub struct Training {
    pub setup: TrainingSetup,
    pub segments: Vec<String>,
    pub loading: bool,
    pub engine: Option<Engine>,
    pub sources: [SourceState; 2],
    pub attempt: Option<Attempt>,
    pub next_number: u32,
    save: UnboundedSender<SavedAttempt>,
    pub tasks: JoinSet<()>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TrainingView {
    pub session_id: String,
    pub game_name: String,
    pub category_name: Vec<String>,
    pub status: TrainingStatus,
    pub source: Option<Source>,
    pub segments: Vec<String>,
    pub attempt_number: u32,
    pub attempt: Option<AttemptView>,
    pub pending_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AttemptView {
    pub started_at_ms: i64,
    pub splits: Vec<Option<u64>>,
    pub finished: bool,
}

impl Training {
    pub fn new(
        setup: TrainingSetup,
        next_number: u32,
        save: UnboundedSender<SavedAttempt>,
    ) -> Self {
        Self {
            setup,
            segments: Vec::new(),
            loading: true,
            engine: None,
            sources: SourceState::both(0),
            attempt: None,
            next_number,
            save,
            tasks: JoinSet::new(),
        }
    }

    pub fn source(&self) -> Option<Source> {
        let running = self.attempt.as_ref().filter(|attempt| attempt.is_running());
        running.map(|attempt| attempt.source).or_else(|| {
            [Source::Autosplitter, Source::LiveSplit]
                .into_iter()
                .find(|source| self.sources[*source as usize].connected)
        })
    }

    pub fn status(&self) -> TrainingStatus {
        if self.loading {
            TrainingStatus::Loading
        } else if self.source().is_some()
            || self.engine.as_ref().is_some_and(Engine::has_autosplitter)
        {
            TrainingStatus::Ready
        } else {
            TrainingStatus::NoSource
        }
    }

    pub fn view(&self, clock: &Clock, pending_count: usize) -> TrainingView {
        let attempt = self.shown_attempt();
        TrainingView {
            session_id: self.setup.session_id.clone(),
            game_name: self.setup.game.name.clone(),
            category_name: self.setup.category_path.clone(),
            status: self.status(),
            source: self.source(),
            segments: self.segments.clone(),
            attempt_number: attempt.map_or(self.next_number, |attempt| attempt.number),
            attempt: attempt.and_then(|attempt| {
                Some(AttemptView {
                    started_at_ms: clock.local_ms(attempt.run.start?.at),
                    splits: attempt.split_times(),
                    finished: !attempt.is_running(),
                })
            }),
            pending_count,
        }
    }

    fn shown_attempt(&self) -> Option<&Attempt> {
        self.attempt.as_ref().filter(|attempt| !attempt.reset)
    }

    pub fn live(&self) -> LiveTraining {
        LiveTraining {
            session_id: self.setup.session_id.clone(),
            status: self.status(),
            source: self.source(),
            attempt: self.shown_attempt().map(Attempt::live),
        }
    }

    fn use_splits(&mut self, segments: Vec<String>, engine: Engine) {
        self.sources = SourceState::both(segments.len());
        self.segments = segments;
        self.engine = Some(engine);
        self.loading = false;
    }

    pub fn on_update(&mut self, clock: &Clock, now: Instant, source: Source, update: Update) {
        let state = &mut self.sources[source as usize];
        match update {
            Update::Connection { connected, .. } => state.connected = connected,
            Update::SplitNames { matching } => state.names_match = matching,
            Update::Run(run) => {
                state.run = run.clone();
                self.follow_run(clock, now, source, run);
            }
            Update::Counter {
                name, value, at, ..
            } => self.count(now, source, name, value, at),
        }
    }

    fn follow_run(&mut self, clock: &Clock, now: Instant, source: Source, run: Run) {
        if let Some(attempt) = self.attempt.as_mut().filter(|a| a.source == source) {
            if attempt.run.number != run.number || run.start.is_none() {
                self.reset(now);
            } else if !attempt.reset {
                if !run.splits.is_empty() {
                    self.next_number = attempt.number + 1;
                }
                let has_moved = attempt.run.splits != run.splits;
                attempt.run = run;
                if has_moved {
                    self.save(now);
                }
                return;
            }
        }
        if self.can_begin(source, &run) {
            self.attempt = run.start.map(|start| Attempt {
                id: uuid::Uuid::new_v4().to_string(),
                number: self.next_number,
                source,
                started_at_ms: clock.server_ms(start.at),
                run,
                counters: Vec::new(),
                reset: false,
            });
            self.save(now);
        }
    }

    fn can_begin(&self, source: Source, run: &Run) -> bool {
        let is_same_run = |attempt: &Attempt| {
            attempt.is_running() || (attempt.source, attempt.run.number) == (source, run.number)
        };
        run.start.is_some()
            && run.splits.is_empty()
            && !self.attempt.as_ref().is_some_and(is_same_run)
            && (source == Source::Autosplitter
                || !self.sources[Source::Autosplitter as usize].connected)
    }

    fn count(&mut self, now: Instant, source: Source, name: String, value: i64, at: Instant) {
        let attempt = self.attempt.as_mut();
        let attempt = attempt.filter(|a| a.is_running() && a.source == source);
        let (Some(attempt), Ok(value)) = (attempt, i32::try_from(value)) else {
            return;
        };
        if attempt.count(name, value, at) {
            self.save(now);
        }
    }

    fn reset(&mut self, now: Instant) -> Option<Source> {
        let attempt = self.attempt.as_mut().filter(|a| a.is_running())?;
        attempt.reset = true;
        let source = attempt.source;
        self.save(now);
        Some(source)
    }

    fn save(&self, now: Instant) {
        if let Some(attempt) = &self.attempt {
            let _ = self.save.send(SavedAttempt {
                session_id: self.setup.session_id.clone(),
                attempt: attempt.body(now),
            });
        }
    }
}

impl Drop for Training {
    fn drop(&mut self) {
        self.reset(Instant::now());
    }
}

pub fn enter(app: &AppHandle, setup: TrainingSetup) {
    let user = read(app, |state| Some(state.account.as_ref()?.user.id.clone()));
    let Some(user_id) = user else {
        return;
    };
    let next_number = send::next_number(app, &user_id, &setup);
    let runtime = tauri::async_runtime::handle();
    change(app, |state| {
        let Some(account) = state.account.as_ref().filter(|a| a.user.id == user_id) else {
            return;
        };
        let is_free = match &state.activity {
            Activity::Nothing | Activity::Result(_) => true,
            Activity::Training(current) => current.setup.session_id != setup.session_id,
            Activity::Race(_) => false,
        };
        if !is_free || state.ended_training_id.as_ref() == Some(&setup.session_id) {
            return;
        }
        info!("training {} begins", setup.session_id);
        let mut training = Training::new(setup.clone(), next_number, account.attempts.clone());
        training
            .tasks
            .spawn_on(load(app.clone(), setup), runtime.inner());
        state.activity = Activity::Training(Box::new(training));
        state.closed_reason = None;
        upload::prune(state);
    });
}

async fn load(app: AppHandle, setup: TrainingSetup) {
    match split_files::load(&app, &setup.wanted_splits()).await {
        Some(files) => play(app, setup.session_id, files).await,
        None => error!("no splits for the training {}", setup.session_id),
    }
}

async fn play(app: AppHandle, session_id: String, files: SplitFiles) {
    let (sender, mut updates) = unbounded_channel();
    let engine = Engine::start(&files, false, sender);
    change(&app, |state| {
        if let Some(training) = state.activity.training(&session_id) {
            training.use_splits(files.segments, engine);
        }
    });
    while let Some((source, update)) = updates.recv().await {
        change(&app, |state| {
            if let Some(training) = state.activity.training(&session_id) {
                training.on_update(&state.clock, Instant::now(), source, update);
            }
        });
    }
}

pub fn closed(app: &AppHandle, session_id: &str) {
    change(app, |state| {
        if state.activity.training(session_id).is_some() {
            info!("training {session_id} closed by the back");
            state.activity = Activity::Nothing;
        }
    });
}

pub fn reset_attempt(app: &AppHandle) {
    change(app, |state| {
        let Activity::Training(training) = &mut state.activity else {
            return;
        };
        if let (Some(source), Some(engine)) = (training.reset(Instant::now()), &training.engine) {
            engine.reset(source);
        }
    });
}

pub fn end(app: &AppHandle) {
    let runtime = tauri::async_runtime::handle();
    change(app, |state| {
        let Activity::Training(training) = &state.activity else {
            return;
        };
        let session_id = training.setup.session_id.clone();
        info!("training {session_id} ended by the player");
        state.activity = Activity::Nothing;
        state.ended_training_id = Some(session_id.clone());
        if let Some(account) = &mut state.account {
            let end = keep_ending(app.clone(), session_id);
            account.tasks.spawn_on(end, runtime.inner());
        }
    });
}

async fn keep_ending(app: AppHandle, session_id: String) {
    let _ = retry(|| send::end_session(&app, &session_id)).await;
}
