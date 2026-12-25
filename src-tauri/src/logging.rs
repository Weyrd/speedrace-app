use std::fmt::{Arguments, Display};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use chrono::Local;

use crate::storage::Folders;

const FILE: &str = "speedrace.log";
const OLD_FILE: &str = "speedrace.log.old";
const LARGEST_FILE_BYTES: u64 = 5 * 1024 * 1024;
const REPORT_LINES: usize = 1500;

static LOG: Mutex<Option<Log>> = Mutex::new(None);

macro_rules! error {
    ($($message:tt)*) => {
        $crate::logging::record("ERROR", module_path!(), format_args!($($message)*))
    };
}
macro_rules! warn_ {
    ($($message:tt)*) => {
        $crate::logging::record("WARN", module_path!(), format_args!($($message)*))
    };
}
macro_rules! info {
    ($($message:tt)*) => {
        $crate::logging::record("INFO", module_path!(), format_args!($($message)*))
    };
}
pub(crate) use {error, info, warn_ as warn};

struct Log {
    folder: PathBuf,
    home: String,
    file: File,
    bytes: u64,
}

impl Log {
    fn open(folder: &Path, home: &Path) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(folder.join(FILE))?;
        Ok(Self {
            folder: folder.to_path_buf(),
            home: home.to_string_lossy().into_owned(),
            bytes: file.metadata()?.len(),
            file,
        })
    }

    fn write(&mut self, line: &str) -> io::Result<()> {
        if self.bytes >= LARGEST_FILE_BYTES {
            fs::rename(self.folder.join(FILE), self.folder.join(OLD_FILE))?;
            *self = Self::open(&self.folder, Path::new(&self.home))?;
        }
        let line = format!("{}\n", redact(line, &self.home));
        self.file.write_all(line.as_bytes())?;
        self.bytes += line.len() as u64;
        Ok(())
    }
}

fn lock() -> MutexGuard<'static, Option<Log>> {
    LOG.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn start(folders: &Folders, version: &str) {
    match Log::open(&folders.logs, &folders.home) {
        Ok(log) => *lock() = Some(log),
        Err(e) => eprintln!("no log file: {e}"),
    }
    let print = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        error!("{panic}");
        print(panic);
    }));
    let system = std::env::consts::OS;
    info!("Speedrace {version} started on {system}");
}

pub fn record(level: &str, module: &str, message: Arguments) {
    let line = line(
        &Local::now().format("%Y-%m-%d %H:%M:%S%.3f"),
        level,
        module,
        message,
    );
    if cfg!(debug_assertions) {
        eprintln!("{line}");
    }
    if let Some(log) = &mut *lock() {
        if let Err(e) = log.write(&line) {
            eprintln!("log line not written: {e}");
        }
    }
}

fn line(date: &impl Display, level: &str, module: &str, message: Arguments) -> String {
    let module = module.split_once("::").map_or(module, |(_, module)| module);
    format!("{date} {level} {module}: {message}")
}

pub fn redact(text: &str, home: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(scheme) = rest.find("://") {
        let (before, after) = rest.split_at(scheme + 3);
        out.push_str(before);
        let end = after
            .find(|c: char| c.is_whitespace() || "'\"()<>,".contains(c))
            .unwrap_or(after.len());
        let host = after[..end].find(['/', '?', '#']).unwrap_or(end);
        out.push_str(&after[..host]);
        if host < end {
            out.push_str("/...");
        }
        rest = &after[end..];
    }
    out.push_str(rest);
    if home.is_empty() {
        return out;
    }
    out.replace(&home.replace('\\', "\\\\"), "~")
        .replace(home, "~")
        .replace(&home.replace('\\', "/"), "~")
        .replace(&home.replace('\\', "/").replace(':', "\\:"), "~")
}

pub fn last_lines(folders: &Folders) -> String {
    let read = |file| fs::read(folders.logs.join(file)).unwrap_or_default();
    let bytes = [read(OLD_FILE), read(FILE)].concat();
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(REPORT_LINES)..].join("\n")
}
