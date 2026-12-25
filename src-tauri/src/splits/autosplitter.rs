use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use livesplit_auto_splitting::{
    settings, time, AutoSplitter, CompiledAutoSplitter, Config, InterruptHandle, LogLevel, Runtime,
    Timer, TimerState,
};

use super::run::{Run, Start};
use super::{lock, Source, Update, Updates};
use crate::logging::{error, info, warn};

const RESTART_DELAY: Duration = Duration::from_secs(1);

pub struct Autosplitter {
    run: Arc<Mutex<Run>>,
    updates: Updates,
    alive: Option<Sender<()>>,
    interrupt: Arc<OnceLock<InterruptHandle>>,
    broken: Arc<AtomicBool>,
}

impl Autosplitter {
    pub fn start(
        wasm: Vec<u8>,
        settings: String,
        segments: usize,
        guess_start: bool,
        updates: Updates,
    ) -> Self {
        let run = Arc::new(Mutex::new(Run::new(segments)));
        let interrupt = Arc::new(OnceLock::new());
        let (alive, stopped) = channel();
        let timer = SplitsTimer {
            run: Arc::clone(&run),
            guess_start,
            last_game_time: None,
            updates: updates.clone(),
        };
        let broken = Arc::new(AtomicBool::new(false));
        let (handle, is_broken) = (Arc::clone(&interrupt), Arc::clone(&broken));
        thread::spawn(
            move || match play(&wasm, &settings, &timer, &handle, &stopped) {
                Ok(()) => info!("autosplitter stopped"),
                Err(e) => {
                    error!("autosplitter not usable: {e}");
                    is_broken.store(true, SeqCst);
                    timer.send_connection(None);
                }
            },
        );
        Self {
            run,
            updates,
            alive: Some(alive),
            interrupt,
            broken,
        }
    }

    pub fn is_usable(&self) -> bool {
        !self.broken.load(SeqCst)
    }

    pub fn race_started(&self, race_start: Instant) {
        lock(&self.run).race_start = Some(race_start);
    }

    pub fn reset(&self) {
        let mut run = lock(&self.run);
        if run.reset() {
            let _ = self
                .updates
                .send((Source::Autosplitter, Update::Run(run.clone())));
        }
    }
}

impl Drop for Autosplitter {
    fn drop(&mut self) {
        self.alive = None;
        if let Some(interrupt) = self.interrupt.get() {
            interrupt.interrupt();
        }
    }
}

fn play(
    wasm: &[u8],
    settings: &str,
    timer: &SplitsTimer,
    interrupt: &OnceLock<InterruptHandle>,
    stopped: &Receiver<()>,
) -> Result<(), String> {
    let compiled = Runtime::new(Config::default())
        .and_then(|runtime| runtime.compile(wasm))
        .map_err(|e| e.to_string())?;
    let mut splitter = instantiate(&compiled, timer, settings)?;
    interrupt.get_or_init(|| splitter.interrupt_handle());
    info!("autosplitter started");
    let mut attached = None;

    while stopped.try_recv() != Err(TryRecvError::Disconnected) {
        let result = update(&splitter);
        let pid = result.as_ref().copied().unwrap_or(None);
        if pid != attached {
            attached = pid;
            info!("autosplitter game: {pid:?}");
            timer.send_connection(pid);
        }
        if let Err(e) = result {
            if stopped.recv_timeout(RESTART_DELAY) == Err(RecvTimeoutError::Disconnected) {
                break;
            }
            warn!("autosplitter crashed, starting again: {e}");
            match instantiate(&compiled, timer, settings) {
                Ok(restarted) => splitter = restarted,
                Err(e) => warn!("autosplitter not restarted: {e}"),
            }
        }
        thread::sleep(splitter.tick_rate());
    }
    Ok(())
}

#[allow(clippy::unnecessary_cast)]
fn update(splitter: &AutoSplitter<SplitsTimer>) -> Result<Option<u32>, String> {
    let mut guard = splitter.lock();
    guard.update().map_err(|e| e.to_string())?;
    let pid = guard.attached_processes().next().map(|p| p.pid() as u32);
    Ok(pid)
}

fn instantiate(
    compiled: &CompiledAutoSplitter,
    timer: &SplitsTimer,
    xml: &str,
) -> Result<AutoSplitter<SplitsTimer>, String> {
    let mut map = settings::Map::new();
    if !xml.is_empty() {
        map.insert(
            "autosplitter_settings".into(),
            settings::Value::String(xml.into()),
        );
    }
    compiled
        .instantiate(timer.clone(), Some(map), None)
        .map_err(|e| e.to_string())
}

#[derive(Clone)]
pub struct SplitsTimer {
    run: Arc<Mutex<Run>>,
    guess_start: bool,
    last_game_time: Option<time::Duration>,
    updates: Updates,
}

impl SplitsTimer {
    fn act(&self, f: impl FnOnce(&mut Run) -> bool) {
        let mut run = lock(&self.run);
        if f(&mut run) {
            let _ = self
                .updates
                .send((Source::Autosplitter, Update::Run(run.clone())));
        }
    }

    fn send_connection(&self, pid: Option<u32>) {
        let connected = pid.is_some();
        let connection = Update::Connection { connected, pid };
        let _ = self.updates.send((Source::Autosplitter, connection));
    }
}

impl Timer for SplitsTimer {
    fn state(&self) -> TimerState {
        if lock(&self.run).is_running() {
            TimerState::Running
        } else {
            TimerState::NotRunning
        }
    }

    fn current_split_index(&self) -> Option<usize> {
        let run = lock(&self.run);
        run.is_running().then_some(run.splits.len())
    }

    fn segment_splitted(&self, index: usize) -> Option<bool> {
        let run = lock(&self.run);
        if !run.is_running() {
            return None;
        }
        run.splits.get(index).map(Option::is_some)
    }

    fn start(&mut self) {
        self.act(|run| {
            run.start(Start {
                at: Instant::now(),
                guessed: false,
            })
        });
    }

    fn split(&mut self) {
        self.act(|run| run.split(Instant::now()));
    }

    fn skip_split(&mut self) {}

    fn undo_split(&mut self) {}

    fn reset(&mut self) {
        self.last_game_time = None;
        self.act(Run::reset);
    }

    fn set_game_time(&mut self, game_time: time::Duration) {
        let last = self.last_game_time.replace(game_time);
        let is_moving = last.is_some_and(|last| game_time > last);
        if !self.guess_start || !is_moving || !game_time.is_positive() {
            return;
        }
        let elapsed = Duration::from_millis(game_time.whole_milliseconds() as u64);
        self.act(|run| {
            let Some(at) = Instant::now().checked_sub(elapsed) else {
                return false;
            };
            run.start.is_none() && run.start(Start { at, guessed: true })
        });
    }

    fn pause_game_time(&mut self) {}

    fn resume_game_time(&mut self) {}

    fn set_variable(&mut self, name: &str, value: &str) {
        let Ok(value) = value.parse() else {
            return;
        };
        if !is_counter_name(name) {
            warn!("counter name {name:?} refused");
            return;
        }
        let split_index = lock(&self.run).splits.len();
        let counter = Update::Counter {
            name: name.to_string(),
            value,
            at: Instant::now(),
            split_index,
        };
        let _ = self.updates.send((Source::Autosplitter, counter));
    }

    fn log_auto_splitter(&mut self, message: fmt::Arguments) {
        info!("{message}");
    }

    fn log_runtime(&mut self, message: fmt::Arguments, _: LogLevel) {
        info!("{message}");
    }
}

fn is_counter_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'_' | b'-'))
}
