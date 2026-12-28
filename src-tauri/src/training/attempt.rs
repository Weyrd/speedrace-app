use std::time::Instant;

use serde::{Deserialize, Serialize, Serializer};

use super::TrainingStatus;
use crate::server::split_files::WantedSplits;
use crate::splits::{run::Run, Source};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct TrainingSetup {
    pub session_id: String,
    pub game: TrainingGame,
    pub category_path: Vec<String>,
    pub category_split_id: String,
    pub split_resource_updated_at_ms: i64,
    pub autosplitter_updated_at_ms: Option<i64>,
    pub next_attempt_number: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct TrainingGame {
    pub game_id: String,
    pub name: String,
}

impl TrainingSetup {
    pub fn wanted_splits(&self) -> WantedSplits {
        WantedSplits {
            category_split_id: self.category_split_id.clone(),
            splits_updated_at_ms: self.split_resource_updated_at_ms,
            game_id: self.game.game_id.clone(),
            autosplitter_updated_at_ms: self.autosplitter_updated_at_ms,
            counters_updated_at_ms: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunResult {
    Finished,
    Reset,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counter {
    pub counter_name: String,
    pub value: i32,
    pub at_ms: Vec<u64>,
    pub deltas: Vec<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttemptBody {
    pub attempt_id: String,
    pub attempt_number: u32,
    pub run_result: RunResult,
    pub started_at_ms: i64,
    pub duration_ms: u64,
    pub splits: Vec<Option<u64>>,
    pub counters: Vec<Counter>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedAttempt {
    pub session_id: String,
    pub attempt: AttemptBody,
}

pub struct Attempt {
    pub id: String,
    pub number: u32,
    pub source: Source,
    pub started_at_ms: i64,
    pub run: Run,
    pub counters: Vec<Counter>,
    pub reset: bool,
}

impl Attempt {
    pub fn is_running(&self) -> bool {
        !self.reset && self.run.is_running()
    }

    pub fn split_times(&self) -> Vec<Option<u64>> {
        let splits = self.run.splits.iter();
        splits
            .map(|split| split.map(|split| split.run_ms))
            .collect()
    }

    pub fn count(&mut self, name: String, value: i32, at: Instant) -> bool {
        let at_ms = self.run_ms(at);
        let known = self.counters.iter_mut().find(|c| c.counter_name == name);
        let is_new = known.is_none();
        let (before, counter) = match known {
            Some(counter) => (counter.value, counter),
            None => {
                self.counters.push(Counter {
                    counter_name: name,
                    value,
                    at_ms: Vec::new(),
                    deltas: Vec::new(),
                });
                (0, self.counters.last_mut().expect("just added"))
            }
        };
        counter.value = value;
        if value != before {
            counter.at_ms.push(at_ms);
            counter.deltas.push(value.saturating_sub(before));
        }
        is_new || value != before
    }

    pub fn body(&self, now: Instant) -> AttemptBody {
        let finish_ms = self.finish_ms();
        AttemptBody {
            attempt_id: self.id.clone(),
            attempt_number: self.number,
            run_result: match finish_ms {
                Some(_) => RunResult::Finished,
                None => RunResult::Reset,
            },
            started_at_ms: self.started_at_ms,
            duration_ms: finish_ms.unwrap_or_else(|| self.run_ms(now)),
            splits: self.split_times(),
            counters: self.counters.clone(),
        }
    }

    pub fn live(&self) -> LiveAttempt {
        let (phase, timer) = match (self.finish_ms(), self.run.start) {
            (None, Some(start)) => (LivePhase::Running, LiveTimer::Since(start.at)),
            (finish_ms, _) => (
                LivePhase::Finished,
                LiveTimer::Stopped(finish_ms.unwrap_or(0)),
            ),
        };
        let counters = self.counters.iter();
        LiveAttempt {
            attempt_id: self.id.clone(),
            attempt_number: self.number,
            phase,
            timer,
            splits: self.split_times(),
            counters: counters
                .map(|counter| LiveCounter {
                    counter_name: counter.counter_name.clone(),
                    value: counter.value,
                    at_ms: counter.at_ms.clone(),
                    deltas: counter.deltas.clone(),
                })
                .collect(),
        }
    }

    fn finish_ms(&self) -> Option<u64> {
        self.run.finished_at()?;
        self.run.splits.last()?.map(|split| split.run_ms)
    }

    fn run_ms(&self, at: Instant) -> u64 {
        self.run.start.map_or(0, |start| {
            at.saturating_duration_since(start.at).as_millis() as u64
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LiveTraining {
    pub session_id: String,
    pub status: TrainingStatus,
    pub source: Option<Source>,
    pub attempt: Option<LiveAttempt>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LivePhase {
    Running,
    Finished,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LiveAttempt {
    pub attempt_id: String,
    pub attempt_number: u32,
    pub phase: LivePhase,
    #[serde(rename = "timer_ms")]
    pub timer: LiveTimer,
    pub splits: Vec<Option<u64>>,
    pub counters: Vec<LiveCounter>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveTimer {
    Since(Instant),
    Stopped(u64),
}

impl Serialize for LiveTimer {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let ms = match self {
            Self::Since(at) => at.elapsed().as_millis() as u64,
            Self::Stopped(ms) => *ms,
        };
        serializer.serialize_u64(ms)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LiveCounter {
    pub counter_name: String,
    pub value: i32,
    pub at_ms: Vec<u64>,
    pub deltas: Vec<i32>,
}
