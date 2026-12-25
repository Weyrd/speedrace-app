use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use base64::prelude::{Engine, BASE64_STANDARD};
use serde::Serialize;
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::sync::oneshot;
use tokio::time::timeout;

use super::capture::{Capture, Feed};
use super::ffmpeg::{self, Ffmpeg, Tail};
use super::ffmpeg_args::{self, PREVIEW_FPS};
use super::sources::CaptureSource;
use crate::logging::{info, warn};

const EVENT: &str = "stream:preview";
const CLOSE_LIMIT: Duration = Duration::from_secs(3);
const LARGEST_JPEG_BYTES: usize = 8 * 1024 * 1024;

static LAST_FRAME: Mutex<Option<(CaptureSource, Vec<u8>)>> = Mutex::new(None);

pub struct Preview {
    stop: oneshot::Sender<()>,
    task: JoinHandle<()>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum PreviewEvent {
    Frame { frame: String },
    Error { error: String },
}

pub fn send(app: &AppHandle, event: PreviewEvent) {
    let _ = app.emit(EVENT, event);
}

fn send_frame(app: &AppHandle, jpeg: &[u8]) {
    let frame = BASE64_STANDARD.encode(jpeg);
    send(app, PreviewEvent::Frame { frame });
}

pub fn last_frame(wanted: &CaptureSource) -> Option<Vec<u8>> {
    let last = LAST_FRAME.lock().unwrap_or_else(PoisonError::into_inner);
    let (source, jpeg) = last.as_ref()?;
    (source == wanted).then(|| jpeg.clone())
}

impl Preview {
    pub fn start(
        app: &AppHandle,
        source: &CaptureSource,
        capture: &Capture,
    ) -> Result<Self, String> {
        let feed = capture.feed(PREVIEW_FPS)?;
        let args = ffmpeg_args::preview(&feed.args());
        info!("[preview] spawn: {}", args.join(" "));
        let ffmpeg = Ffmpeg::start(&ffmpeg::path()?, &args)?;
        let (stop, stopped) = oneshot::channel();
        let showing = show(app.clone(), source.clone(), feed, ffmpeg, stopped);
        Ok(Self {
            stop,
            task: tauri::async_runtime::spawn(showing),
        })
    }

    pub fn has_ended(&self) -> bool {
        self.task.inner().is_finished()
    }

    pub async fn stop(self) {
        let _ = self.stop.send(());
        let _ = timeout(CLOSE_LIMIT, self.task).await;
        info!("[preview] stopped");
    }
}

async fn show(
    app: AppHandle,
    source: CaptureSource,
    _feed: Feed,
    mut ffmpeg: Ffmpeg,
    mut stopped: oneshot::Receiver<()>,
) {
    let started = Instant::now();
    let tail = Tail::of(ffmpeg.child.stderr.take());
    let mut is_first = true;
    if let Some(stdout) = ffmpeg.child.stdout.take() {
        let mut images = BufReader::new(stdout);
        loop {
            let jpeg = tokio::select! {
                _ = &mut stopped => {
                    let _ = ffmpeg.child.kill().await;
                    return;
                }
                jpeg = read_mpjpeg_frame(&mut images) => jpeg,
            };
            let Some(jpeg) = jpeg else { break };
            if std::mem::take(&mut is_first) {
                info!("[preview] first frame after {:?}", started.elapsed());
            }
            send_frame(&app, &jpeg);
            let mut last = LAST_FRAME.lock().unwrap_or_else(PoisonError::into_inner);
            *last = Some((source.clone(), jpeg));
        }
    }
    ffmpeg.kill().await;
    warn!("[preview] ended: {:?}", tail.finish().await.last());
    let error = "preview ended".to_string();
    send(&app, PreviewEvent::Error { error });
}

pub struct LivePreview {
    pub path: String,
    reader: JoinHandle<()>,
}

impl Drop for LivePreview {
    fn drop(&mut self) {
        self.reader.abort();
    }
}

#[cfg(windows)]
pub fn of_live(app: &AppHandle) -> Option<LivePreview> {
    use super::capture_pipe::{new_pipe, PipeKind};

    let (path, server) = new_pipe(PipeKind::Preview)
        .inspect_err(|e| warn!("[preview] {e}"))
        .ok()?;
    let app = app.clone();
    let reader = tauri::async_runtime::spawn(async move {
        if server.connect().await.is_ok() {
            let mut images = BufReader::new(server);
            while let Some(jpeg) = read_mpjpeg_frame(&mut images).await {
                send_frame(&app, &jpeg);
            }
        }
    });
    Some(LivePreview { path, reader })
}

#[cfg(not(windows))]
pub fn of_live(_: &AppHandle) -> Option<LivePreview> {
    None
}

async fn read_mpjpeg_frame(reader: &mut (impl AsyncBufRead + Unpin)) -> Option<Vec<u8>> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).await.ok()? == 0 {
            return None;
        }
        let line = line.trim().to_ascii_lowercase();
        if let Some(value) = line.strip_prefix("content-length:") {
            length = value.trim().parse().ok();
        } else if line.is_empty() {
            let Some(length) = length.take() else {
                continue;
            };
            if length == 0 || length > LARGEST_JPEG_BYTES {
                return None;
            }
            let mut jpeg = vec![0; length];
            reader.read_exact(&mut jpeg).await.ok()?;
            return Some(jpeg);
        }
    }
}
