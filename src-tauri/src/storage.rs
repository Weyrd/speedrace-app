use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::logging::warn;

#[derive(Clone, Debug)]
pub struct Folders {
    pub data: PathBuf,
    pub local_data: PathBuf,
    pub config: PathBuf,
    pub logs: PathBuf,
    pub videos: PathBuf,
    pub home: PathBuf,
}

impl Folders {
    pub fn of(app: &AppHandle) -> tauri::Result<Self> {
        let path = app.path();
        let data = path.app_data_dir()?;
        Ok(Self {
            local_data: path.app_local_data_dir()?,
            config: path.app_config_dir()?,
            logs: path.app_log_dir()?,
            videos: path.video_dir().unwrap_or_else(|_| data.clone()),
            home: path.home_dir()?,
            data,
        })
    }

    pub fn settings(&self) -> PathBuf {
        self.data.join("speedrace_settings.json")
    }

    pub fn account(&self) -> PathBuf {
        self.data.join("speedrace_auth.json")
    }

    pub fn tray_hint(&self) -> PathBuf {
        self.config.join("tray_hint_shown")
    }

    pub fn recordings(&self) -> PathBuf {
        self.data.join("recordings")
    }

    pub fn attempts(&self, user_id: &str) -> PathBuf {
        self.local_data.join("training").join(user_id)
    }

    pub fn cache(&self, kind: &str) -> PathBuf {
        self.local_data.join(kind)
    }

    pub fn replays(&self) -> PathBuf {
        self.videos.join("Speedrace")
    }
}

pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut unfinished = path.as_os_str().to_owned();
    unfinished.push(".tmp");
    let mut file = File::create(&unfinished)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(unfinished, path)
}

pub fn write_json(path: &Path, value: &impl Serialize) -> io::Result<()> {
    write(path, &serde_json::to_vec_pretty(value)?)
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let read = fs::read(path).and_then(|bytes| Ok(serde_json::from_slice(&bytes)?));
    match read {
        Ok(value) => Some(value),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => {
            warn!("{} not read: {e}", path.display());
            None
        }
    }
}

pub fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
