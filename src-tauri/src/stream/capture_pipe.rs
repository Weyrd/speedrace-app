use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tauri::async_runtime::JoinHandle;
use tokio::io::AsyncWriteExt;
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use tokio::time::{sleep, sleep_until};

use super::capture::frames_due;
use crate::logging::info;

const FIRST_IMAGE_LIMIT: Duration = Duration::from_secs(2);
const IMAGE_CHECK: Duration = Duration::from_millis(15);
const LOG_EVERY: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    shared: Arc<Mutex<Pixels>>,
}

pub struct Pixels {
    pub bytes: Vec<u8>,
    pub came_at: Option<Instant>,
}

impl Image {
    pub fn new((width, height): (u32, u32)) -> Self {
        let bytes = vec![0; width as usize * height as usize * 4];
        Self {
            width,
            height,
            shared: Arc::new(Mutex::new(Pixels {
                bytes,
                came_at: None,
            })),
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, Pixels> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_older_than(&self, limit: Duration) -> bool {
        self.lock().came_at.is_none_or(|at| at.elapsed() > limit)
    }

    pub async fn has_come(&self, limit: Duration) -> bool {
        let started = Instant::now();
        while self.lock().came_at.is_none() {
            if started.elapsed() >= limit {
                return false;
            }
            sleep(IMAGE_CHECK).await;
        }
        true
    }
}

pub struct FramePipe {
    pub path: String,
    pub width: u32,
    pub height: u32,
    writer: JoinHandle<()>,
}

impl FramePipe {
    pub fn open(image: &Image, fps: u32) -> Result<Self, String> {
        let (path, server) = new_pipe(PipeKind::Video)?;
        let writer = tauri::async_runtime::spawn(write(server, image.clone(), fps));
        Ok(Self {
            path,
            width: image.width,
            height: image.height,
            writer,
        })
    }
}

impl Drop for FramePipe {
    fn drop(&mut self) {
        self.writer.abort();
    }
}

#[derive(Clone, Copy, Debug)]
pub enum PipeKind {
    Video,
    Audio,
    Preview,
}

pub fn new_pipe(kind: PipeKind) -> Result<(String, NamedPipeServer), String> {
    let path = format!(
        r"\\.\pipe\speedrace_{kind:?}_{:016x}",
        rand::random::<u64>()
    );
    let server = ServerOptions::new()
        .first_pipe_instance(true)
        .access_outbound(!matches!(kind, PipeKind::Preview))
        .create(&path)
        .map_err(|e| format!("{kind:?} pipe not created: {e}"))?;
    Ok((path, server))
}

async fn write(mut server: NamedPipeServer, image: Image, fps: u32) {
    if server.connect().await.is_err() {
        return;
    }
    let connected = Instant::now();
    let has_come = image.has_come(FIRST_IMAGE_LIMIT).await;
    info!(
        "[capture] first frame after {}ms, received: {has_come}",
        connected.elapsed().as_millis()
    );
    let started = Instant::now();
    let mut logged_at = started;
    let mut written = 0;
    let mut out = Vec::new();
    loop {
        if frames_due(started.elapsed(), fps, written) == 0 {
            let next = started + Duration::from_micros(written * 1_000_000 / u64::from(fps));
            sleep_until(next.into()).await;
            continue;
        }
        out.clone_from(&image.lock().bytes);
        if server.write_all(&out).await.is_err() {
            return;
        }
        written += 1;
        if logged_at.elapsed() >= LOG_EVERY {
            logged_at = Instant::now();
            let late = frames_due(started.elapsed(), fps, written);
            info!("[capture] {written} frames written, {late} late");
        }
    }
}
