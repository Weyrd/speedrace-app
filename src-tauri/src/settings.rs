use std::io;
use std::str::FromStr;
use std::sync::{Mutex, PoisonError};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::Shortcut;

use crate::clock::Clock;
use crate::logging::error;
use crate::state::{change, read, State};
use crate::storage::{self, Folders};
use crate::stream::{encoder::Encoder, sources::CaptureSource};

const DEFAULT_SHORTCUT: &str = "CmdOrCtrl+Shift+F";
const LOWEST_BITRATE_KBPS: u32 = 500;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub shortcut: String,
    pub bitrate_kbps: u32,
    pub framerate: u32,
    pub resolution: u32,
    pub encoder: Option<Encoder>,
    pub replay_dir: String,
    pub replay_autodelete: bool,
    pub replay_casual: bool,
    pub replay_delete_uploaded: bool,
    pub debug_stream: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            shortcut: DEFAULT_SHORTCUT.to_string(),
            bitrate_kbps: 2000,
            framerate: 60,
            resolution: 720,
            encoder: None,
            replay_dir: String::new(),
            replay_autodelete: true,
            replay_casual: false,
            replay_delete_uploaded: false,
            debug_stream: false,
        }
    }
}

impl Settings {
    fn fill_empty(mut self, folders: &Folders) -> Self {
        if self.shortcut.is_empty() {
            self.shortcut = DEFAULT_SHORTCUT.to_string();
        }
        if self.replay_dir.is_empty() {
            self.replay_dir = folders.replays().to_string_lossy().into_owned();
        }
        self.bitrate_kbps = self.bitrate_kbps.max(LOWEST_BITRATE_KBPS);
        self.framerate = self.framerate.max(1);
        self
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SettingsFile {
    #[serde(deserialize_with = "readable")]
    finish_hotkey: Option<String>,
    #[serde(deserialize_with = "readable")]
    stream_bitrate_kbps: Option<u32>,
    #[serde(deserialize_with = "readable")]
    stream_framerate: Option<u32>,
    #[serde(deserialize_with = "readable")]
    stream_resolution: Option<u32>,
    #[serde(deserialize_with = "readable")]
    stream_encoder: Option<Encoder>,
    #[serde(deserialize_with = "readable")]
    stream_replay_dir: Option<String>,
    #[serde(deserialize_with = "readable")]
    stream_replay_autodelete: Option<bool>,
    #[serde(deserialize_with = "readable")]
    stream_replay_casual: Option<bool>,
    #[serde(deserialize_with = "readable")]
    stream_replay_delete_uploaded: Option<bool>,
    #[serde(deserialize_with = "readable")]
    stream_debug: Option<bool>,
    #[serde(deserialize_with = "readable")]
    stream_monitor_index: Option<u32>,
    #[serde(deserialize_with = "readable")]
    clock_offset_ms: Option<i64>,
    #[serde(deserialize_with = "readable")]
    clock_synced_at: Option<i64>,
    #[serde(flatten)]
    unknown: Map<String, Value>,
}

fn readable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let value = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

pub fn first_state(folders: &Folders) -> State {
    let file: SettingsFile = storage::read_json(&folders.settings()).unwrap_or_default();
    from_file(file, folders)
}

fn from_file(file: SettingsFile, folders: &Folders) -> State {
    let default = Settings::default();
    let settings = Settings {
        shortcut: file.finish_hotkey.unwrap_or_default(),
        bitrate_kbps: file.stream_bitrate_kbps.unwrap_or(default.bitrate_kbps),
        framerate: file.stream_framerate.unwrap_or(default.framerate),
        resolution: file.stream_resolution.unwrap_or(default.resolution),
        encoder: file.stream_encoder,
        replay_dir: file.stream_replay_dir.unwrap_or_default(),
        replay_autodelete: file
            .stream_replay_autodelete
            .unwrap_or(default.replay_autodelete),
        replay_casual: file.stream_replay_casual.unwrap_or(default.replay_casual),
        replay_delete_uploaded: file
            .stream_replay_delete_uploaded
            .unwrap_or(default.replay_delete_uploaded),
        debug_stream: file.stream_debug.unwrap_or(default.debug_stream),
    };
    let clock = match (file.clock_offset_ms, file.clock_synced_at) {
        (Some(offset_ms), Some(measured_at_ms)) => Clock::new(offset_ms, Some(measured_at_ms)),
        _ => Clock::default(),
    };
    State {
        settings: settings.fill_empty(folders),
        source: CaptureSource::Monitor {
            index: file.stream_monitor_index.unwrap_or(0),
        },
        clock,
        ..State::default()
    }
}

fn to_file(state: &State, file: &mut SettingsFile) {
    let settings = state.settings.clone();
    file.finish_hotkey = Some(settings.shortcut);
    file.stream_bitrate_kbps = Some(settings.bitrate_kbps);
    file.stream_framerate = Some(settings.framerate);
    file.stream_resolution = Some(settings.resolution);
    file.stream_encoder = settings.encoder;
    file.stream_replay_dir = Some(settings.replay_dir);
    file.stream_replay_autodelete = Some(settings.replay_autodelete);
    file.stream_replay_casual = Some(settings.replay_casual);
    file.stream_replay_delete_uploaded = Some(settings.replay_delete_uploaded);
    file.stream_debug = Some(settings.debug_stream);
    if let CaptureSource::Monitor { index } = state.source {
        file.stream_monitor_index = Some(index);
    }
    if let Some(measured_at_ms) = state.clock.measured_at_ms {
        file.clock_offset_ms = Some(state.clock.offset_ms);
        file.clock_synced_at = Some(measured_at_ms);
    }
}

pub fn set(app: &AppHandle, settings: Settings) -> Result<(), String> {
    let settings = settings.fill_empty(&app.state::<Folders>());
    Shortcut::from_str(&settings.shortcut).map_err(|e| e.to_string())?;
    change(app, |state| state.settings = settings);
    save(app);
    Ok(())
}

pub fn save(app: &AppHandle) {
    if let Err(e) = write_file(app) {
        error!("settings not saved: {e}");
    }
}

fn write_file(app: &AppHandle) -> io::Result<()> {
    static WRITING: Mutex<()> = Mutex::new(());
    let _turn = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let path = app.state::<Folders>().settings();
    let mut file = storage::read_json(&path).unwrap_or_default();
    read(app, |state| to_file(state, &mut file));
    storage::write_json(&path, &file)
}
