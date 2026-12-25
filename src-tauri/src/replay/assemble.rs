use std::fs;
use std::path::{Path, PathBuf};

use super::parts::{segments, Segment};
use super::{parts_folder, Recording};
use crate::logging::{info, warn};
use crate::stream::{ffmpeg, ffmpeg_args};

const LONGEST_BLACK_MS: i64 = 120_000;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    Whole {
        file: PathBuf,
        ms: Option<i64>,
    },
    Cut {
        file: PathBuf,
        skip_ms: i64,
        ms: Option<i64>,
    },
    Black {
        ms: i64,
    },
}

struct Clip {
    file: PathBuf,
    ms: Option<i64>,
    is_made: bool,
}

pub(super) fn has_video(recording: &Recording) -> bool {
    is_filled(&recording.file) || !segments(recording).is_empty()
}

fn is_filled(file: &Path) -> bool {
    fs::metadata(file).is_ok_and(|file| file.len() > 0)
}

pub async fn assemble(recording: &Recording) -> Result<PathBuf, String> {
    if is_filled(&recording.file) {
        return Ok(recording.file.clone());
    }
    let pieces = pieces(recording, &segments(recording));
    let raw: Vec<PathBuf> = pieces
        .iter()
        .filter_map(|piece| match piece {
            Piece::Whole { file, .. } | Piece::Cut { file, .. } => Some(file.clone()),
            Piece::Black { .. } => None,
        })
        .collect();
    let first = raw.first().ok_or("no segment")?;

    let mut clips = Vec::new();
    for (position, piece) in pieces.into_iter().enumerate() {
        clips.extend(make(recording, position, piece, first).await);
    }
    let files: Vec<PathBuf> = clips.iter().map(|clip| clip.file.clone()).collect();
    let mut joined = join(recording, &files).await?;
    if let Err(e) = check(&joined, &clips).await {
        warn!("replay rebuilt without cut nor black: {e}");
        joined = join(recording, &raw).await?;
    }
    fs::rename(&joined, &recording.file).map_err(|e| format!("not renamed: {e}"))?;
    info!("replay assembled: {}", recording.file.display());
    Ok(recording.file.clone())
}

fn pieces(recording: &Recording, segments: &[Segment]) -> Vec<Piece> {
    let started = |segment: &Segment| recording.parts_started_at_ms.get(segment.part);
    let start_ms = |segment: &Segment| Some(started(segment)? + segment.times?.start_ms);
    let end_ms = |segment: &Segment| Some(started(segment)? + segment.times?.end_ms);

    let last_part = segments.last().map(|segment| segment.part);
    let kept: Vec<&Segment> = segments
        .iter()
        .filter(|segment| segment.times.is_some() || Some(segment.part) == last_part)
        .collect();
    let countdown_ms = recording.countdown_at_ms.unwrap_or(i64::MIN);
    let head = kept
        .iter()
        .position(|segment| end_ms(segment).is_none_or(|end| end > countdown_ms))
        .unwrap_or(0);

    let mut pieces = Vec::new();
    let mut previous: Option<&Segment> = None;
    for segment in &kept[head..] {
        let ms = segment.times.map(|times| times.end_ms - times.start_ms);
        let file = segment.file.clone();
        if let Some(previous) = previous.filter(|previous| previous.part != segment.part) {
            let next_ms = started(segment).copied();
            let hole = next_ms.zip(end_ms(previous)).map(|(next, end)| next - end);
            match hole {
                Some(ms) if ms > LONGEST_BLACK_MS => warn!("hole of {ms} ms not filled"),
                Some(ms) if ms > 0 => pieces.push(Piece::Black { ms }),
                _ => {}
            }
        }
        let early = start_ms(segment).map_or(0, |start| countdown_ms.saturating_sub(start));
        pieces.push(if previous.is_none() && early > 0 {
            Piece::Cut {
                file,
                skip_ms: early,
                ms: ms.map(|ms| ms - early),
            }
        } else {
            Piece::Whole { file, ms }
        });
        previous = Some(segment);
    }
    pieces
}

async fn make(recording: &Recording, position: usize, piece: Piece, like: &Path) -> Option<Clip> {
    let out = parts_folder(recording).join(format!("made_{position}.mp4"));
    let clip = |file, ms, is_made| Some(Clip { file, ms, is_made });
    match piece {
        Piece::Whole { file, ms } => clip(file, ms, false),
        Piece::Cut { file, skip_ms, ms } => {
            let input = ["-ss".into(), seconds(skip_ms), "-i".into(), text(&file)];
            match encode(recording, &input, &out).await {
                Ok(()) => clip(out, ms, true),
                Err(e) => {
                    warn!("replay not cut at the countdown: {e}");
                    clip(file, ms.map(|ms| ms + skip_ms), false)
                }
            }
        }
        Piece::Black { ms } => {
            let (width, height) = parse_size(&describe(like).await)?;
            let input = words(&format!(
                "-f lavfi -i color=c=black:s={width}x{height}:r={} \
                 -f lavfi -i anullsrc=r=48000:cl=stereo -t {}",
                recording.fps,
                seconds(ms)
            ));
            let made = encode(recording, &input, &out).await;
            made.inspect_err(|e| warn!("hole not filled: {e}")).ok()?;
            clip(out, Some(ms), true)
        }
    }
}

async fn encode(recording: &Recording, input: &[String], out: &Path) -> Result<(), String> {
    let mut args = words("-hide_banner -loglevel error -y");
    args.extend_from_slice(input);
    args.extend(ffmpeg_args::replay_encoder(
        recording.encoder,
        recording.fps,
        recording.kbps,
    ));
    args.extend(ffmpeg_args::replay_audio());
    args.extend(words("-movflags +frag_keyframe+empty_moov"));
    args.push(text(out));
    let errors = run(&args).await?;
    is_filled(out).then_some(()).ok_or(errors)
}

async fn join(recording: &Recording, files: &[PathBuf]) -> Result<PathBuf, String> {
    let folder = parts_folder(recording);
    let (list, joined) = (folder.join("concat.txt"), folder.join("joined.mp4"));
    let lines: String = files
        .iter()
        .map(|file| {
            let path = text(file).replace('\\', "/").replace('\'', r"'\''");
            format!("file '{path}'\n")
        })
        .collect();
    fs::write(&list, lines).map_err(|e| format!("list not written: {e}"))?;
    let mut args = words("-y -f concat -safe 0 -i");
    args.push(text(&list));
    args.extend(words("-c copy"));
    args.push(text(&joined));
    run(&args).await?;
    Ok(joined)
}

async fn check(joined: &Path, clips: &[Clip]) -> Result<(), String> {
    let total: Option<i64> = clips.iter().map(|clip| clip.ms).sum();
    if let (Some(expected), Some(found)) = (total, parse_duration_ms(&describe(joined).await)) {
        let allowed = 2000 + 50 * clips.len() as i64;
        if (found - expected).abs() > allowed {
            return Err(format!("{found} ms instead of {expected}"));
        }
    }
    let mut at_ms = 0;
    for pair in clips.windows(2) {
        at_ms += pair[0].ms.unwrap_or(0);
        if !(pair[0].is_made || pair[1].is_made) {
            continue;
        }
        let mut args = words("-hide_banner -v error -y -ss");
        args.push(seconds((at_ms - 2000).max(0)));
        args.extend(words("-t 4 -i"));
        args.push(text(joined));
        args.extend(words("-an -vf scale=64:-2 -c:v mjpeg -f mjpeg"));
        args.push(text(&joined.with_file_name("check.mjpeg")));
        let errors = run(&args).await?;
        if !errors.trim().is_empty() {
            return Err(format!("unreadable at {at_ms} ms: {}", errors.trim()));
        }
    }
    Ok(())
}

async fn run(args: &[String]) -> Result<String, String> {
    let output = ffmpeg::run_ffmpeg(&ffmpeg::path()?, args).await?;
    let errors = String::from_utf8_lossy(&output.stderr).into_owned();
    if output.status.success() {
        Ok(errors)
    } else {
        Err(errors)
    }
}

async fn describe(file: &Path) -> String {
    let mut args = words("-hide_banner -i");
    args.push(text(file));
    run(&args).await.unwrap_or_else(|errors| errors)
}

fn parse_size(description: &str) -> Option<(u32, u32)> {
    let line = description.lines().find(|line| line.contains("Video:"))?;
    line.split([' ', ',']).find_map(|word| {
        let (width, height) = word.split_once('x')?;
        let size = (width.parse().ok()?, height.parse().ok()?);
        (size.0 >= 16 && size.1 >= 16).then_some(size)
    })
}

fn parse_duration_ms(description: &str) -> Option<i64> {
    let mut lines = description.lines();
    let text = lines.find_map(|line| line.trim().strip_prefix("Duration: "))?;
    let mut fields = text.split(',').next()?.split(':');
    let mut field = || fields.next()?.parse::<f64>().ok();
    let (hours, minutes, seconds) = (field()?, field()?, field()?);
    Some(((hours * 3600.0 + minutes * 60.0 + seconds) * 1000.0) as i64)
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(String::from).collect()
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn seconds(ms: i64) -> String {
    format!("{:.3}", ms as f64 / 1000.0)
}
