use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use super::outbox::{Message, MAX_SAMPLES};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Total,
    PerSplit,
    Timeline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cadence {
    Instant,
    PerSplit,
    EndOnly,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CounterConfig {
    pub counter_name: String,
    pub enabled: bool,
    pub mode: Mode,
    pub cadence: Cadence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Sample {
    pub value: i64,
    pub split_index: Option<u32>,
    pub at_ms: u64,
}

#[derive(Clone, Default)]
pub struct Counters {
    config: Vec<CounterConfig>,
    before_start: BTreeMap<String, i64>,
    held: BTreeMap<String, Vec<Sample>>,
    last: HashMap<String, i64>,
    this_run: HashMap<String, i64>,
    earlier_runs: HashMap<String, i64>,
}

impl Counters {
    pub fn new(config: Vec<CounterConfig>) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    pub fn race_total(&mut self, name: &str, value: i64) -> i64 {
        self.this_run.insert(name.to_string(), value);
        self.earlier_runs.get(name).copied().unwrap_or(0) + value
    }

    pub fn keep_abandoned_run(&mut self) {
        for (name, value) in self.this_run.drain() {
            *self.earlier_runs.entry(name).or_default() += value;
        }
    }

    pub fn hold_until_start(&mut self, name: &str, value: i64) {
        self.this_run.insert(name.to_string(), value);
        self.before_start.insert(name.to_string(), value);
    }

    pub fn forget_before_start(&mut self) {
        self.before_start.clear();
        self.this_run.clear();
    }

    pub fn release_at_start(&mut self, split_index: Option<u32>) -> Vec<Message> {
        std::mem::take(&mut self.before_start)
            .into_iter()
            .filter_map(|(name, value)| {
                let sample = Sample {
                    value,
                    split_index,
                    at_ms: 0,
                };
                self.add(&name, sample)
            })
            .collect()
    }

    pub fn add(&mut self, name: &str, sample: Sample) -> Option<Message> {
        let config = self.config.iter().find(|c| c.counter_name == name);
        if config.is_some_and(|c| !c.enabled) {
            return None;
        }
        if config.is_some_and(|c| c.cadence == Cadence::Instant) {
            let last = self.last.insert(name.to_string(), sample.value);
            return (last != Some(sample.value)).then(|| Message::Counter {
                name: name.to_string(),
                samples: vec![sample],
            });
        }
        let held = self.held.entry(name.to_string()).or_default();
        match config.map_or(Mode::Total, |c| c.mode) {
            Mode::Total => held.clear(),
            Mode::PerSplit => held.retain(|other| other.split_index != sample.split_index),
            Mode::Timeline => {}
        }
        held.push(sample);
        None
    }

    pub fn take_per_split(&mut self) -> Vec<Message> {
        self.take(|cadence| cadence == Some(Cadence::PerSplit))
    }

    pub fn take_all(&mut self) -> Vec<Message> {
        self.take(|_| true)
    }

    fn take(&mut self, wanted: impl Fn(Option<Cadence>) -> bool) -> Vec<Message> {
        let mut messages = Vec::new();
        for (name, held) in &mut self.held {
            let config = self.config.iter().find(|c| c.counter_name == *name);
            if held.is_empty() || !wanted(config.map(|c| c.cadence)) {
                continue;
            }
            messages.extend(held.chunks(MAX_SAMPLES).map(|samples| Message::Counter {
                name: name.clone(),
                samples: samples.to_vec(),
            }));
            held.clear();
        }
        messages
    }
}
