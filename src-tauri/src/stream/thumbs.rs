use std::time::Duration;

use base64::prelude::{Engine, BASE64_STANDARD};
use tokio::time::timeout;

use super::sources::CaptureSource;
use super::{ffmpeg, ffmpeg_args, preview};

const MONITOR_LIMIT: Duration = Duration::from_secs(4);

pub async fn monitor(index: u32) -> Result<String, String> {
    if let Some(jpeg) = preview::last_frame(&CaptureSource::Monitor { index }) {
        return Ok(BASE64_STANDARD.encode(jpeg));
    }
    let program = ffmpeg::path()?;
    let args = ffmpeg_args::thumbnail(index);
    let output = timeout(MONITOR_LIMIT, ffmpeg::run_ffmpeg(&program, &args)).await;
    match output {
        Ok(Ok(output)) if !output.stdout.is_empty() => Ok(BASE64_STANDARD.encode(output.stdout)),
        _ => Err("monitor thumbnail failed".into()),
    }
}

#[cfg(windows)]
pub async fn window(hwnd: u64) -> Result<String, String> {
    windows_only::window(hwnd)
        .await
        .map(|jpeg| BASE64_STANDARD.encode(jpeg))
}

#[cfg(not(windows))]
pub async fn window(_: u64) -> Result<String, String> {
    Err("window capture only works on Windows".into())
}

#[cfg(windows)]
mod windows_only;
