use std::fmt;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;

use livesplit_auto_splitting::{
    settings, AutoSplitter, CompiledAutoSplitter, LogLevel, Timer, TimerState,
};
use tauri::AppHandle;

use super::messages::Source;
use super::session::Session;
use super::{change, play};
use crate::autosplit::wasm::{compile, settings_map, tick, Tick, REINSTANTIATE_DELAY_MS};
use crate::logging::{mlog, LogCat};
use crate::state::{LockGlobalState, SharedState};

#[derive(Clone)]
struct TrainingTimer {
    app: AppHandle,
    state: SharedState,
    cancel: Arc<AtomicBool>,
}

impl TrainingTimer {
    fn split_count(&self) -> Option<usize> {
        let guard = self.state.lock_state();
        let session = guard.training.session.as_ref()?;
        session.running_splits(Source::Autosplitter)
    }

    fn drive(&self, f: impl FnOnce(&mut Session) -> bool) {
        play(&self.app, &self.state, &self.cancel, |session, _| {
            session.running_splits(Source::Autosplitter).is_some() && f(session)
        });
    }
}

impl Timer for TrainingTimer {
    fn state(&self) -> TimerState {
        if self.split_count().is_some() {
            TimerState::Running
        } else {
            TimerState::NotRunning
        }
    }

    fn current_split_index(&self) -> Option<usize> {
        self.split_count()
    }

    fn segment_splitted(&self, idx: usize) -> Option<bool> {
        self.split_count().map(|count| count > idx)
    }

    fn start(&mut self) {
        play(
            &self.app,
            &self.state,
            &self.cancel,
            |session, server_now_ms| session.start(Source::Autosplitter, 0, server_now_ms),
        );
    }

    fn split(&mut self) {
        self.drive(Session::split);
    }

    fn skip_split(&mut self) {
        self.drive(Session::skip);
    }

    fn undo_split(&mut self) {
        if let Some(previous) = self.split_count().and_then(|count| count.checked_sub(1)) {
            self.drive(|session| session.undo(previous));
        }
    }

    fn reset(&mut self) {
        self.drive(Session::reset);
    }

    fn set_variable(&mut self, key: &str, value: &str) {
        let Ok(value) = value.parse() else {
            return;
        };
        if crate::counter::is_valid_counter_name(key) {
            self.drive(|session| session.count(key, value));
        }
    }

    fn set_game_time(&mut self, _: livesplit_auto_splitting::time::Duration) {}
    fn pause_game_time(&mut self) {}
    fn resume_game_time(&mut self) {}

    fn log_auto_splitter(&mut self, msg: fmt::Arguments) {
        mlog!(LogCat::Wasm, "[wasm] {msg}");
    }

    fn log_runtime(&mut self, msg: fmt::Arguments, _: LogLevel) {
        mlog!(LogCat::Wasm, "[wasm-rt] {msg}");
    }
}

fn instantiate(
    compiled: &CompiledAutoSplitter,
    timer: &TrainingTimer,
    settings: Option<settings::Map>,
) -> Option<AutoSplitter<TrainingTimer>> {
    compiled
        .instantiate(timer.clone(), settings, None)
        .map_err(|e| mlog!(LogCat::Wasm, "[training] wasm instantiate error: {e}"))
        .ok()
}

pub fn start(
    app: &AppHandle,
    state: &SharedState,
    cancel: &Arc<AtomicBool>,
    wasm: &[u8],
    settings_xml: &str,
) -> bool {
    let timer = TrainingTimer {
        app: app.clone(),
        state: state.clone(),
        cancel: Arc::clone(cancel),
    };
    let settings = settings_map(settings_xml);
    let Some(compiled) = compile(wasm) else {
        return false;
    };
    let Some(splitter) = instantiate(&compiled, &timer, settings.clone()) else {
        return false;
    };
    tauri::async_runtime::spawn(supervise(compiled, splitter, timer, settings));
    true
}

async fn supervise(
    compiled: CompiledAutoSplitter,
    mut splitter: AutoSplitter<TrainingTimer>,
    timer: TrainingTimer,
    settings: Option<settings::Map>,
) {
    let mut last_attached = false;
    while !timer.cancel.load(Ordering::SeqCst) {
        let mut delay = splitter.tick_rate();
        let attached = match tick(&splitter) {
            Tick::Ran { attached, .. } => attached,
            Tick::Busy => last_attached,
            Tick::Trapped => {
                mlog!(LogCat::Wasm, "[training] wasm trapped, re-instantiating");
                if let Some(fresh) = instantiate(&compiled, &timer, settings.clone()) {
                    splitter = fresh;
                }
                delay = Duration::from_millis(REINSTANTIATE_DELAY_MS);
                false
            }
        };
        if attached != last_attached {
            last_attached = attached;
            change(&timer.app, &timer.state, &timer.cancel, |session, _| {
                session.wasm_attached = attached;
                true
            });
        }
        tokio::time::sleep(delay).await;
    }
    mlog!(LogCat::Wasm, "[training] wasm stopped");
}
