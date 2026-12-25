use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tauri::AppHandle;
use tokio::time::sleep;

use crate::logging::warn;
use crate::state::{read, Activity, State};

const FONT: &str = "FiraMonoNerdFont-Regular.otf";
const SMALLEST_FONT_PX: u32 = 12;
const TIMER_FILE: &str = "overlay_timer.txt";
const SHOWN_SPLITS: usize = 3;
const NAME_CHARS: usize = 20;
const REDRAW_EVERY: Duration = Duration::from_millis(100);

fn split_file(row: usize) -> String {
    format!("overlay_row{row}.txt")
}

fn files() -> impl Iterator<Item = String> {
    std::iter::once(TIMER_FILE.to_string()).chain((0..SHOWN_SPLITS).map(split_file))
}

pub fn filter(folder: &Path, height: u32) -> Option<String> {
    let made = font().and_then(|font| {
        for file in files() {
            write(&folder.join(file), "").map_err(|e| e.to_string())?;
        }
        texts(&font, folder, height).ok_or("path with a quote".into())
    });
    made.inspect_err(|e| warn!("[overlay] no text in the replay: {e}"))
        .ok()
}

fn texts(font: &Path, folder: &Path, height: u32) -> Option<String> {
    let px = |share: f32| ((share * height as f32).round() as u32).max(1);
    let (margin, pad, gap) = (px(0.015), px(0.008), px(0.006));
    let timer_size = px(0.025).max(SMALLEST_FONT_PX);
    let split_size = px(0.020).max(SMALLEST_FONT_PX);
    let row = |size: u32| size * 6 / 5 + 2 * pad;
    let font = escape(font)?;
    let mut drawn = Vec::new();
    for (position, file) in files().enumerate() {
        let (size, alpha, top) = match position.checked_sub(1) {
            None => (timer_size, "1", 0),
            Some(below) => (
                split_size,
                "0.9",
                row(timer_size) + gap + below as u32 * (row(split_size) + gap),
            ),
        };
        let file = escape(&folder.join(file))?;
        let y = margin + top;
        drawn.push(format!(
            "drawtext=fontfile='{font}':textfile='{file}':reload=1:fontcolor=white@{alpha}:fontsize={size}:box=1:boxcolor=black@0.45:boxborderw={pad}:x=w-tw-{margin}:y={y}"
        ));
    }
    Some(drawn.join(","))
}

fn escape(path: &Path) -> Option<String> {
    let path = path.to_str()?.replace('\\', "/");
    (!path.contains('\'')).then(|| path.replace(':', "\\:"))
}

fn font() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let beside = exe.parent().unwrap_or(Path::new(""));
    let mut folders = vec![beside.join("fonts"), beside.join("resources").join("fonts")];
    if cfg!(debug_assertions) {
        folders.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/fonts"));
    }
    let mut fonts = folders.into_iter().map(|folder| folder.join(FONT));
    fonts
        .find(|font| font.exists())
        .ok_or("font not found".into())
}

fn write(path: &Path, text: &str) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    file.write_all(text.as_bytes())?;
    file.set_len(text.len() as u64)
}

pub async fn follow(app: AppHandle, lobby_id: String, folder: PathBuf) {
    let mut shown: Vec<String> = vec![String::new(); SHOWN_SPLITS + 1];
    loop {
        if let Some(lines) = read(&app, |state| lines(state, &lobby_id)) {
            for ((file, old), new) in files().zip(&mut shown).zip(lines) {
                if *old != new && write(&folder.join(file), &new).is_ok() {
                    *old = new;
                }
            }
        }
        sleep(REDRAW_EVERY).await;
    }
}

fn lines(state: &State, lobby_id: &str) -> Option<Vec<String>> {
    let Activity::Race(race) = &state.activity else {
        return None;
    };
    let starts_at_ms = race.starts_at_ms?;
    if race.lobby.lobby_id != lobby_id {
        return None;
    }
    let elapsed_ms = state.clock.server_ms(Instant::now()) - starts_at_ms;
    let passed = race.segments.iter().zip(&race.sent).rev();
    let splits = passed.filter_map(|(name, ms)| Some(split_text(name, (*ms)?)));
    let mut lines = vec![timer_text(elapsed_ms)];
    lines.extend(splits.take(SHOWN_SPLITS));
    lines.resize(SHOWN_SPLITS + 1, String::new());
    Some(lines)
}

fn timer_text(elapsed_ms: i64) -> String {
    let sign = if elapsed_ms < 0 { "-" } else { "" };
    let tenths = elapsed_ms.unsigned_abs() / 100;
    let (hours, minutes) = (tenths / 36_000, tenths / 600 % 60);
    let (seconds, tenths) = (tenths / 10 % 60, tenths % 10);
    format!("{sign}{hours:02}:{minutes:02}:{seconds:02}.{tenths}")
}

fn split_text(name: &str, ms: u64) -> String {
    let is_safe = |c: &char| c.is_ascii_alphanumeric() || " _.()-".contains(*c);
    let name: String = name.chars().filter(is_safe).take(NAME_CHARS).collect();
    let (hours, minutes) = (ms / 3_600_000, ms / 60_000 % 60);
    let (seconds, tenths) = (ms / 1000 % 60, ms / 100 % 10);
    let time = if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}.{tenths}")
    } else {
        format!("{minutes}:{seconds:02}.{tenths}")
    };
    format!("{name:<NAME_CHARS$} {time:>10}")
}
