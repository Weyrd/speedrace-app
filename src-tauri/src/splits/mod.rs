pub mod autosplitter;
pub mod livesplit;
pub mod run;

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use serde::Serialize;
use tauri::async_runtime::JoinHandle;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

use crate::server::split_files::SplitFiles;
use autosplitter::Autosplitter;
use livesplit::LiveSplitCommand;
use run::Run;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Autosplitter,
    LiveSplit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Update {
    Connection {
        connected: bool,
        pid: Option<u32>,
    },
    SplitNames {
        matching: bool,
    },
    Run(Run),
    Counter {
        name: String,
        value: i64,
        at: Instant,
        split_index: usize,
    },
}

pub type Updates = UnboundedSender<(Source, Update)>;

#[derive(Clone, Debug)]
pub struct SourceState {
    pub connected: bool,
    pub names_match: bool,
    pub run: Run,
}

impl SourceState {
    pub fn both(segments: usize) -> [Self; 2] {
        [Source::Autosplitter, Source::LiveSplit].map(|_| Self {
            connected: false,
            names_match: true,
            run: Run::new(segments),
        })
    }
}

pub struct Engine {
    autosplitter: Option<Autosplitter>,
    livesplit: JoinHandle<()>,
    livesplit_commands: UnboundedSender<LiveSplitCommand>,
}

impl Engine {
    pub fn start(files: &SplitFiles, guess_start: bool, updates: Updates) -> Self {
        let autosplitter = files.wasm.clone().map(|wasm| {
            Autosplitter::start(
                wasm,
                files.autosplitter_settings.clone(),
                files.segments.len(),
                guess_start,
                updates.clone(),
            )
        });
        let (livesplit_commands, commands) = unbounded_channel();
        let livesplit = tauri::async_runtime::spawn(livesplit::follow(
            livesplit::ADDRESS,
            files.segments.clone(),
            guess_start,
            commands,
            updates,
        ));
        Self {
            autosplitter,
            livesplit,
            livesplit_commands,
        }
    }

    pub fn has_autosplitter(&self) -> bool {
        let autosplitter = self.autosplitter.as_ref();
        autosplitter.is_some_and(Autosplitter::is_usable)
    }

    pub fn start_livesplit_timer(&self) {
        let _ = self.livesplit_commands.send(LiveSplitCommand::StartTimer);
    }

    pub fn race_started(&self, race_start: Instant) {
        if let Some(autosplitter) = &self.autosplitter {
            autosplitter.race_started(race_start);
        }
    }

    pub fn reset(&self, source: Source) {
        match source {
            Source::Autosplitter => {
                if let Some(autosplitter) = &self.autosplitter {
                    autosplitter.reset();
                }
            }
            Source::LiveSplit => {
                let _ = self.livesplit_commands.send(LiveSplitCommand::Reset);
            }
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.livesplit.abort();
    }
}

fn lock(run: &Mutex<Run>) -> MutexGuard<'_, Run> {
    run.lock().unwrap_or_else(PoisonError::into_inner)
}
