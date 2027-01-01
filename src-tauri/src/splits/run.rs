use std::time::{Duration, Instant};

const START_TOLERANCE: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Split {
    pub at: Instant,
    pub run_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    pub at: Instant,
    pub guessed: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Poll {
    pub index: Option<usize>,
    pub elapsed_ms: u64,
    pub has_split_time: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub number: u32,
    pub start: Option<Start>,
    pub splits: Vec<Option<Split>>,
    pub segments: usize,
    pub race_start: Option<Instant>,
    last_poll_ms: Option<u64>,
    seen_stopped: bool,
    has_split_times: bool,
}

impl Run {
    pub fn new(segments: usize) -> Self {
        Self {
            number: 0,
            start: None,
            splits: Vec::new(),
            segments,
            race_start: None,
            last_poll_ms: None,
            seen_stopped: false,
            has_split_times: false,
        }
    }

    pub fn is_running(&self) -> bool {
        self.start.is_some() && self.splits.len() < self.segments
    }

    pub fn finished_at(&self) -> Option<Instant> {
        if self.start.is_none() || self.splits.len() < self.segments {
            return None;
        }
        self.splits.last().copied().flatten().map(|split| split.at)
    }

    pub fn start(&mut self, start: Start) -> bool {
        if self.is_running() {
            return false;
        }
        self.begin(start);
        true
    }

    pub fn split(&mut self, now: Instant) -> bool {
        let Some(start) = self.start.filter(|_| self.is_running()) else {
            return false;
        };
        let run_ms = now.saturating_duration_since(start.at).as_millis() as u64;
        self.splits.push(Some(Split { at: now, run_ms }));
        true
    }

    pub fn guess_start(&mut self, at: Instant) -> bool {
        self.start.is_none() && !self.seen_stopped && self.start(Start { at, guessed: true })
    }

    pub fn stop(&mut self) -> bool {
        self.seen_stopped = true;
        self.reset()
    }

    pub fn reset(&mut self) -> bool {
        if !self.is_running() || self.has_race_split() {
            return false;
        }
        self.start = None;
        self.splits.clear();
        true
    }

    pub fn read_livesplit(&mut self, poll: Poll, now: Instant, guess_start: bool) -> bool {
        let last_ms =
            std::mem::replace(&mut self.last_poll_ms, poll.index.map(|_| poll.elapsed_ms));
        let Some(index) = poll.index else {
            return self.stop();
        };
        let index = index.min(self.segments);
        let elapsed = Duration::from_millis(poll.elapsed_ms);
        let started_at = now.checked_sub(elapsed).unwrap_or(now);
        let is_other_run = last_ms.is_none_or(|last_ms| poll.elapsed_ms < last_ms);

        if is_other_run || self.start.is_none() {
            let had_a_run = self.start.take().is_some();
            self.splits.clear();
            if index == self.segments || (index > 0 && !guess_start) {
                return had_a_run;
            }
            self.begin(Start {
                at: started_at,
                guessed: last_ms.is_none() && !self.seen_stopped,
            });
            self.catch_up(index, poll, now);
            return true;
        }
        if index < self.splits.len() {
            self.splits.truncate(index);
            return true;
        }
        if self.splits.len() == self.segments {
            return false;
        }
        if index == self.segments {
            return self.catch_up(index, poll, self.end_time(elapsed, now));
        }
        let moved = self.correct_start(started_at);
        self.catch_up(index, poll, now) || moved
    }

    fn end_time(&self, elapsed: Duration, now: Instant) -> Instant {
        let ended_at = self.start.map_or(now, |start| start.at + elapsed);
        if now.saturating_duration_since(ended_at) <= START_TOLERANCE {
            return now;
        }
        ended_at
    }

    fn has_race_split(&self) -> bool {
        self.race_start.is_some_and(|race_start| {
            let mut splits = self.splits.iter().flatten();
            splits.any(|split| split.at >= race_start)
        })
    }

    fn begin(&mut self, start: Start) {
        self.number += 1;
        self.start = Some(start);
        self.splits.clear();
        self.has_split_times = false;
    }

    fn correct_start(&mut self, started_at: Instant) -> bool {
        let Some(start) = &mut self.start else {
            return false;
        };
        let gap = started_at
            .saturating_duration_since(start.at)
            .max(start.at.saturating_duration_since(started_at));
        if gap <= START_TOLERANCE {
            return false;
        }
        start.at = started_at;
        true
    }

    fn catch_up(&mut self, index: usize, poll: Poll, now: Instant) -> bool {
        if index <= self.splits.len() {
            return false;
        }
        let is_skip = self.has_split_times && !poll.has_split_time && index < self.segments;
        if poll.has_split_time && !self.has_split_times {
            self.has_split_times = true;
            self.splits.fill(None);
        }
        self.splits.resize(index - 1, None);
        self.splits.push((!is_skip).then_some(Split {
            at: now,
            run_ms: poll.elapsed_ms,
        }));
        true
    }
}
