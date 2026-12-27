use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{fs, io};

use tauri::AppHandle;
use tokio::sync::oneshot;
use tokio::time::timeout;

use super::{failed, parts_folder, save, Recording, ReplayFailure};
use crate::logging::warn;
use crate::state::{change, read, Activity};
use crate::storage;

const READ_EVERY: Duration = Duration::from_millis(200);
const KEPT_BEFORE_RACE: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Times {
    pub index: u32,
    pub start_ms: i64,
    pub end_ms: i64,
}

pub fn segment_pattern(part: u32) -> String {
    format!("r{part}_s%05d.mp4")
}

pub fn list_name(part: u32) -> String {
    format!("r{part}.csv")
}

fn segment_name(part: u32, index: u32) -> String {
    format!("r{part}_s{index:05}.mp4")
}

pub(super) fn parse_segment_name(name: &str) -> Option<(u32, u32)> {
    let (part, index) = name
        .strip_prefix('r')?
        .strip_suffix(".mp4")?
        .split_once("_s")?;
    Some((part.parse().ok()?, index.parse().ok()?))
}

pub(super) fn read_list(path: &Path) -> Vec<Times> {
    let text = fs::read_to_string(path).unwrap_or_default();
    let complete = text.rfind('\n').map_or("", |end| &text[..end]);
    complete.lines().filter_map(parse_line).collect()
}

fn parse_line(line: &str) -> Option<Times> {
    let mut fields = line.split(',');
    let (_, index) = parse_segment_name(fields.next()?)?;
    let mut ms = || Some((fields.next()?.trim().parse::<f64>().ok()? * 1000.0) as i64);
    Some(Times {
        index,
        start_ms: ms()?,
        end_ms: ms()?,
    })
}

fn next_part(recording: &Recording) -> u32 {
    recording.parts_started_at_ms.len() as u32
}

pub fn prepare(app: &AppHandle, recording: &Recording) -> Option<u32> {
    let part = next_part(recording);
    match clear(&parts_folder(recording), part) {
        Ok(()) => Some(part),
        Err(e) => {
            warn!("no replay for this launch: {e}");
            failed(app, &recording.lobby_id, ReplayFailure::of(&e));
            None
        }
    }
}

fn clear(folder: &Path, part: u32) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    storage::remove(&folder.join(list_name(part)))?;
    for file in fs::read_dir(folder)? {
        let file = file?;
        let key = file.file_name().to_str().and_then(parse_segment_name);
        if key.is_some_and(|(of_part, _)| of_part == part) {
            storage::remove(&file.path())?;
        }
    }
    Ok(())
}

pub async fn record(app: &AppHandle, recording: &mut Recording, mut ended: oneshot::Receiver<()>) {
    let part = next_part(recording);
    let folder = parts_folder(recording);
    let mut started_at: Option<Instant> = None;
    let mut has_race_started = part > 0;
    let mut is_written = false;
    let (mut read_lines, mut removed) = (0, 0);

    loop {
        let has_ended = timeout(READ_EVERY, &mut ended).await.is_ok();
        let segments = read_list(&folder.join(list_name(part)));
        let now = Instant::now();
        for times in segments.iter().skip(read_lines) {
            let start = now.checked_sub(Duration::from_millis(times.end_ms as u64));
            started_at = started_at.into_iter().chain(start).min();
        }
        read_lines = segments.len();

        let (race_start, started_at_ms) = read(app, |state| {
            let race_start = match &state.activity {
                Activity::Race(race) if race.lobby.lobby_id == recording.lobby_id => {
                    Some((race.starts_at_ms.is_some(), race.countdown_at_ms))
                }
                _ => None,
            };
            let started_at_ms = started_at.map(|at| state.clock.server_ms(at));
            (race_start, started_at_ms)
        });
        if let Some((has_started, countdown_at_ms)) = race_start {
            has_race_started |= has_started;
            recording.countdown_at_ms = recording.countdown_at_ms.or(countdown_at_ms);
        }
        if race_start.is_some() && !has_race_started {
            let old = segments.len().saturating_sub(KEPT_BEFORE_RACE);
            for times in segments[..old].iter().skip(removed) {
                let _ = fs::remove_file(folder.join(segment_name(part, times.index)));
            }
            removed = old;
        }
        if let Some(ms) = started_at_ms {
            if has_race_started && (has_ended || !is_written) {
                recording.parts_started_at_ms.truncate(part as usize);
                recording.parts_started_at_ms.push(ms);
                write(app, recording);
                is_written = true;
            }
        }
        if has_ended {
            return;
        }
    }
}

fn write(app: &AppHandle, recording: &Recording) {
    if let Err(e) = save(app, recording) {
        warn!("recording {} not saved: {e}", recording.lobby_id);
        failed(app, &recording.lobby_id, ReplayFailure::of(&e));
        return;
    }
    change(app, |state| {
        if let Some(race) = state.activity.race(&recording.lobby_id) {
            race.recorded = true;
            race.replay_error = None;
        }
    });
}

pub fn remove_if_never_raced(recording: &Recording) {
    if recording.parts_started_at_ms.is_empty() {
        let _ = fs::remove_dir_all(parts_folder(recording));
    }
}

pub(super) struct Segment {
    pub part: usize,
    pub file: PathBuf,
    pub times: Option<Times>,
}

pub(super) fn segments(recording: &Recording) -> Vec<Segment> {
    let folder = parts_folder(recording);
    let files = fs::read_dir(&folder).into_iter().flatten().flatten();
    let mut keys: Vec<(u32, u32)> = files
        .filter_map(|file| parse_segment_name(file.file_name().to_str()?))
        .collect();
    keys.sort_unstable();
    let mut segments = Vec::new();
    for of_part in keys.chunk_by(|a, b| a.0 == b.0) {
        let part = of_part[0].0;
        let list = read_list(&folder.join(list_name(part)));
        segments.extend(of_part.iter().map(|(_, index)| Segment {
            part: part as usize,
            file: folder.join(segment_name(part, *index)),
            times: list.iter().find(|times| times.index == *index).copied(),
        }));
    }
    segments
}
