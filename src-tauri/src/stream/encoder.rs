use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tokio::time::timeout;

use super::ffmpeg::{path, run_with_input};
use super::ffmpeg_args::{encoder_test, TEST_SIZE};
use crate::logging::{info, warn};
use crate::state::change;

const TEST_LIMIT: Duration = Duration::from_secs(15);
const FRAMES: u32 = 4;
const SMALLEST_VIDEO_BYTES: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Encoder {
    #[serde(rename = "libx264", alias = "x264")]
    X264,
    #[serde(rename = "h264_nvenc", alias = "nvenc")]
    Nvenc,
    #[serde(rename = "h264_amf", alias = "amf")]
    Amf,
}

impl Encoder {
    pub fn name(self) -> &'static str {
        match self {
            Self::X264 => "libx264",
            Self::Nvenc => "h264_nvenc",
            Self::Amf => "h264_amf",
        }
    }
}

pub async fn find_working(app: AppHandle) {
    let video = test_video();
    let mut working = Vec::new();
    for encoder in [Encoder::Nvenc, Encoder::Amf] {
        if test(encoder, &video).await == Some(true) {
            working.push(encoder);
        }
    }
    working.push(Encoder::X264);
    change(&app, |state| state.encoders = working);
}

async fn test(encoder: Encoder, video: &[u8]) -> Option<bool> {
    let program = match path() {
        Ok(program) => program,
        Err(e) => {
            warn!("[encoder] {e}");
            return Some(false);
        }
    };
    let started = Instant::now();
    let args = encoder_test(encoder);
    let output = timeout(TEST_LIMIT, run_with_input(&program, &args, video)).await;
    let works = output.ok().map(|output| {
        output.is_ok_and(|output| {
            output.status.success() && output.stdout.len() >= SMALLEST_VIDEO_BYTES
        })
    });
    let name = encoder.name();
    info!(
        "[encoder] probe {name}: {works:?} in {:?}",
        started.elapsed()
    );
    works
}

fn test_video() -> Vec<u8> {
    let (width, height) = TEST_SIZE;
    let pixel = move |seed: u32, i: u32| {
        let grey = ((i % width) ^ (i / width))
            .wrapping_add(seed)
            .wrapping_mul(37) as u8;
        [grey, grey.wrapping_add(85), grey.wrapping_add(170), 255]
    };
    (0..FRAMES)
        .flat_map(|seed| (0..width * height).flat_map(move |i| pixel(seed, i)))
        .collect()
}

pub fn choose(preferred: Option<Encoder>, working: &[Encoder]) -> Encoder {
    preferred
        .filter(|encoder| working.contains(encoder))
        .or_else(|| working.first().copied())
        .unwrap_or(Encoder::X264)
}

pub fn is_missing(encoder: Encoder, tail: &[String]) -> bool {
    const SIGNS: [&str; 6] = [
        "No capable devices found",
        "OpenEncodeSessionEx failed",
        "Cannot load nvcuda",
        "Cannot load nvEncodeAPI",
        "amfrt64.dll",
        "AMFCreateContext",
    ];
    let is_sign = |line: &String| SIGNS.iter().any(|sign| line.contains(sign));
    encoder != Encoder::X264 && tail.iter().any(is_sign)
}
