use std::sync::{atomic::AtomicBool, Arc};
use std::time::{Duration, Instant};

use super::messages::{
    AttemptBody, AttemptView, Counter, Frame, LiveAttempt, LiveCounter, LiveState, Phase,
    RunResult, Source, Status, TrainingSetup, TrainingView,
};
use crate::autosplit::now_epoch_ms;

pub struct Attempt {
    id: String,
    number: u32,
    source: Source,
    started: Instant,
    started_at_ms: i64,
    splits: Vec<Option<u64>>,
    counters: Vec<Counter>,
    run_result: Option<RunResult>,
    has_split_times: bool,
}

impl Attempt {
    pub fn is_running(&self) -> bool {
        self.run_result.is_none()
    }

    fn elapsed_ms(&self) -> u64 {
        match (self.run_result, self.splits.last()) {
            (Some(RunResult::Finished), Some(Some(end_ms))) => *end_ms,
            _ => self.started.elapsed().as_millis() as u64,
        }
    }

    pub fn body(&self) -> AttemptBody {
        AttemptBody {
            attempt_id: self.id.clone(),
            attempt_number: self.number,
            run_result: self.run_result.unwrap_or(RunResult::Reset),
            started_at_ms: self.started_at_ms,
            duration_ms: self.elapsed_ms(),
            splits: self.splits.clone(),
            counters: self.counters.clone(),
        }
    }

    fn live(&self) -> LiveAttempt<'_> {
        LiveAttempt {
            attempt_id: &self.id,
            attempt_number: self.number,
            phase: if self.is_running() {
                Phase::Running
            } else {
                Phase::Finished
            },
            timer_ms: self.elapsed_ms(),
            splits: &self.splits,
            counters: self
                .counters
                .iter()
                .map(|counter| LiveCounter {
                    counter_name: &counter.counter_name,
                    value: counter.value,
                })
                .collect(),
        }
    }
}

pub struct Session {
    pub setup: TrainingSetup,
    pub user_id: String,
    pub cancel: Arc<AtomicBool>,
    pub segments: usize,
    pub loading: bool,
    pub has_autosplitter: bool,
    pub wasm_attached: bool,
    pub livesplit_connected: bool,
    pub livesplit_reset: bool,
    livesplit_ms: Option<u64>,
    pub attempt: Option<Attempt>,
    next_number: u32,
}

fn started_instant(elapsed_ms: u64) -> Instant {
    let now = Instant::now();
    now.checked_sub(Duration::from_millis(elapsed_ms))
        .unwrap_or(now)
}

impl Session {
    pub fn new(setup: TrainingSetup, user_id: String, next_number: u32) -> Self {
        Self {
            setup,
            user_id,
            cancel: Arc::new(AtomicBool::new(false)),
            segments: 0,
            loading: true,
            has_autosplitter: false,
            wasm_attached: false,
            livesplit_connected: false,
            livesplit_reset: false,
            livesplit_ms: None,
            attempt: None,
            next_number,
        }
    }

    pub fn running(&mut self) -> Option<&mut Attempt> {
        self.attempt.as_mut().filter(|a| a.is_running())
    }

    pub fn running_splits(&self, source: Source) -> Option<usize> {
        self.attempt
            .as_ref()
            .filter(|a| a.is_running() && a.source == source)
            .map(|a| a.splits.len())
    }

    pub fn start(&mut self, source: Source, elapsed_ms: u64, server_now_ms: i64) -> bool {
        if self.running().is_some() {
            return false;
        }
        self.attempt = Some(Attempt {
            id: uuid::Uuid::new_v4().to_string(),
            number: self.next_number,
            source,
            started: started_instant(elapsed_ms),
            started_at_ms: server_now_ms - elapsed_ms as i64,
            splits: Vec::new(),
            counters: Vec::new(),
            run_result: None,
            has_split_times: false,
        });
        true
    }

    pub fn split(&mut self) -> bool {
        let segments = self.segments;
        let Some(attempt) = self.running() else {
            return false;
        };
        attempt.splits.push(Some(attempt.elapsed_ms()));
        if attempt.splits.len() >= segments {
            attempt.run_result = Some(RunResult::Finished);
        }
        self.next_number = attempt.number + 1;
        true
    }

    pub fn skip(&mut self) -> bool {
        let segments = self.segments;
        let Some(attempt) = self.running() else {
            return false;
        };
        if attempt.splits.len() + 1 >= segments {
            return false;
        }
        attempt.splits.push(None);
        self.next_number = attempt.number + 1;
        true
    }

    pub fn undo(&mut self, to_index: usize) -> bool {
        let Some(attempt) = self.attempt.as_mut() else {
            return false;
        };
        attempt.splits.truncate(to_index);
        attempt.run_result = None;
        true
    }

    pub fn reset(&mut self) -> bool {
        let Some(attempt) = self.running() else {
            return false;
        };
        attempt.run_result = Some(RunResult::Reset);
        true
    }

    pub fn count(&mut self, name: &str, value: i32) -> bool {
        let Some(attempt) = self.running() else {
            return false;
        };
        let at_ms = attempt.elapsed_ms();
        let position = attempt.counters.iter().position(|c| c.counter_name == name);
        let index = position.unwrap_or_else(|| {
            attempt.counters.push(Counter {
                counter_name: name.to_string(),
                value: 0,
                at_ms: Vec::new(),
                deltas: Vec::new(),
            });
            attempt.counters.len() - 1
        });
        let counter = &mut attempt.counters[index];
        let delta = value.saturating_sub(counter.value);
        if delta != 0 {
            counter.value = value;
            counter.at_ms.push(at_ms);
            counter.deltas.push(delta);
        }
        position.is_none() || delta != 0
    }

    pub fn follow_livesplit(
        &mut self,
        index: Option<usize>,
        elapsed_ms: u64,
        has_split_time: bool,
        server_now_ms: i64,
    ) -> bool {
        let last_ms = std::mem::replace(&mut self.livesplit_ms, index.map(|_| elapsed_ms));
        let is_new_run = last_ms.is_none_or(|last_ms| elapsed_ms < last_ms);
        let Some(index) = index else {
            return self.running_splits(Source::Livesplit).is_some() && self.reset();
        };
        if is_new_run && self.running_splits(Source::Livesplit).is_some() {
            return self.reset();
        }
        let followed = self.attempt.as_mut().filter(|a| {
            !is_new_run && a.source == Source::Livesplit && a.run_result != Some(RunResult::Reset)
        });
        let Some(attempt) = followed else {
            return index == 0
                && !self.wasm_attached
                && self.start(Source::Livesplit, elapsed_ms, server_now_ms);
        };
        attempt.started = started_instant(elapsed_ms);
        let known = attempt.splits.len();
        if index < known {
            return self.undo(index);
        }
        if index == known || !attempt.is_running() {
            return false;
        }
        let is_skip = attempt.has_split_times && !has_split_time;
        if has_split_time && !attempt.has_split_times {
            attempt.has_split_times = true;
            attempt.splits.fill(None);
        }
        for _ in known + 1..index {
            self.skip();
        }
        if is_skip && index < self.segments {
            self.skip()
        } else {
            self.split()
        }
    }

    fn source(&self) -> Option<Source> {
        let running = self.attempt.as_ref().filter(|a| a.is_running());
        if let Some(attempt) = running {
            Some(attempt.source)
        } else if self.wasm_attached {
            Some(Source::Autosplitter)
        } else {
            self.livesplit_connected.then_some(Source::Livesplit)
        }
    }

    fn status(&self) -> Status {
        if self.loading {
            Status::Loading
        } else if self.has_autosplitter || self.source().is_some() {
            Status::Ready
        } else {
            Status::NoSource
        }
    }

    fn shown_attempt(&self) -> Option<&Attempt> {
        self.attempt
            .as_ref()
            .filter(|a| a.run_result != Some(RunResult::Reset))
    }

    pub fn frame(&self) -> Frame<'_> {
        Frame::TrainingState(LiveState {
            session_id: &self.setup.session_id,
            status: self.status(),
            source: self.source(),
            attempt: self.shown_attempt().map(Attempt::live),
        })
    }

    pub fn view(&self, pending_count: usize) -> TrainingView {
        let attempt = self.shown_attempt();
        TrainingView {
            session_id: self.setup.session_id.clone(),
            game_name: self.setup.game.name.clone(),
            category_name: self.setup.category_path.clone(),
            status: self.status(),
            source: self.source(),
            attempt_number: attempt.map_or(self.next_number, |a| a.number),
            attempt: attempt.map(|a| AttemptView {
                started_at_ms: now_epoch_ms() - a.elapsed_ms() as i64,
                splits: a.splits.clone(),
                finished: !a.is_running(),
            }),
            pending_count,
        }
    }
}
