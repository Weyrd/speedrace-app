use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Autosplitter,
    Livesplit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Loading,
    Ready,
    NoSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Running,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunResult {
    Finished,
    Reset,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TrainingSetup {
    pub session_id: String,
    pub game: TrainingGame,
    pub category_path: Vec<String>,
    pub category_split_id: String,
    pub split_resource_updated_at_ms: i64,
    pub autosplitter_updated_at_ms: Option<i64>,
    pub next_attempt_number: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TrainingGame {
    pub game_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TrainingClosedMsg {
    pub session_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counter {
    pub counter_name: String,
    pub value: i32,
    pub at_ms: Vec<u64>,
    pub deltas: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttemptBody {
    pub attempt_id: String,
    pub attempt_number: u32,
    pub run_result: RunResult,
    pub started_at_ms: i64,
    pub duration_ms: u64,
    pub splits: Vec<Option<u64>>,
    pub counters: Vec<Counter>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum Frame<'a> {
    TrainingState(LiveState<'a>),
}

#[derive(Debug, Serialize)]
pub struct LiveState<'a> {
    pub session_id: &'a str,
    pub status: Status,
    pub source: Option<Source>,
    pub attempt: Option<LiveAttempt<'a>>,
}

#[derive(Debug, Serialize)]
pub struct LiveAttempt<'a> {
    pub attempt_id: &'a str,
    pub attempt_number: u32,
    pub phase: Phase,
    pub timer_ms: u64,
    pub splits: &'a [Option<u64>],
    pub counters: Vec<LiveCounter<'a>>,
}

#[derive(Debug, Serialize)]
pub struct LiveCounter<'a> {
    pub counter_name: &'a str,
    pub value: i32,
}

#[derive(Debug, Clone, Serialize)]
pub struct TrainingView {
    pub session_id: String,
    pub game_name: String,
    pub category_name: Vec<String>,
    pub status: Status,
    pub source: Option<Source>,
    pub attempt_number: u32,
    pub attempt: Option<AttemptView>,
    pub pending_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct AttemptView {
    pub started_at_ms: i64,
    pub splits: Vec<Option<u64>>,
    pub finished: bool,
}
