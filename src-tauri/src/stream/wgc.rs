use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::async_runtime::JoinHandle;
use tokio::sync::oneshot;
use tokio::task::spawn_blocking;
use tokio::time::sleep;
use windows_capture::capture::{CaptureControl, Context, GraphicsCaptureApiHandler};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::{GraphicsCaptureApi, InternalCaptureControl};
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};
use windows_capture::window::Window;

use super::capture_pipe::Image;
use crate::logging::{info, warn};

const CHECK_EVERY: Duration = Duration::from_millis(250);
const FROZEN_AFTER: Duration = Duration::from_secs(2);
const YOUNGEST_RESTART: Duration = Duration::from_secs(3);
const RETRY_DELAY: Duration = Duration::from_secs(1);

type Failure = Box<dyn std::error::Error + Send + Sync>;
type Control = CaptureControl<Copier, Failure>;

#[derive(Clone, Copy)]
pub enum Target {
    Window { hwnd: u64 },
    Monitor { hmonitor: isize },
}

pub struct WgcSession {
    pub image: Image,
    stop: Arc<AtomicBool>,
    session: Option<JoinHandle<()>>,
}

impl WgcSession {
    pub async fn open(target: Target, size: (u32, u32), fps: u32) -> Result<Self, String> {
        let image = Image::new(size);
        let stop = Arc::new(AtomicBool::new(false));
        let (send, opened) = oneshot::channel();
        let session = run(target, image.clone(), fps, send, Arc::clone(&stop));
        let session = Self {
            image,
            stop,
            session: Some(tauri::async_runtime::spawn(session)),
        };
        opened.await.map_err(|_| "capture task ended")??;
        info!("[wgc] capturing {}x{} @ {fps}fps", size.0, size.1);
        Ok(session)
    }

    pub async fn close(mut self) {
        self.stop.store(true, SeqCst);
        if let Some(session) = self.session.take() {
            let _ = session.await;
        }
        info!("[wgc] capture stopped");
    }
}

impl Drop for WgcSession {
    fn drop(&mut self) {
        self.stop.store(true, SeqCst);
    }
}

struct Running {
    control: Control,
    closed: Arc<AtomicBool>,
}

struct Copier {
    image: Image,
    closed: Arc<AtomicBool>,
    last_size: (u32, u32),
}

impl GraphicsCaptureApiHandler for Copier {
    type Flags = (Image, Arc<AtomicBool>);
    type Error = Failure;

    fn new(context: Context<Self::Flags>) -> Result<Self, Failure> {
        let (image, closed) = context.flags;
        Ok(Self {
            image,
            closed,
            last_size: (0, 0),
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        _: InternalCaptureControl,
    ) -> Result<(), Failure> {
        let mut buffer = frame.buffer()?;
        let from = (buffer.width(), buffer.height());
        let from_row = buffer.row_pitch() as usize;
        let to = (self.image.width, self.image.height);
        let read = buffer.as_raw_buffer();
        let mut pixels = self.image.lock();
        if self.last_size != from {
            pixels.bytes.fill(0);
            self.last_size = from;
        }
        let copied = (from.0.min(to.0) as usize, from.1.min(to.1) as usize);
        let margin = |whole: u32, part: usize| (whole as usize - part) / 2;
        let to_row = to.0 as usize * 4;
        for row in 0..copied.1 {
            let start = (margin(from.1, copied.1) + row) * from_row + margin(from.0, copied.0) * 4;
            let end = (margin(to.1, copied.1) + row) * to_row + margin(to.0, copied.0) * 4;
            let (Some(source), Some(target)) = (
                read.get(start..start + copied.0 * 4),
                pixels.bytes.get_mut(end..end + copied.0 * 4),
            ) else {
                break;
            };
            target.copy_from_slice(source);
        }
        pixels.came_at = Some(Instant::now());
        Ok(())
    }

    fn on_closed(&mut self) -> Result<(), Failure> {
        self.closed.store(true, SeqCst);
        Ok(())
    }
}

pub fn can_hide_border() -> bool {
    GraphicsCaptureApi::is_border_settings_supported().unwrap_or(false)
}

pub fn border() -> DrawBorderSettings {
    if can_hide_border() {
        DrawBorderSettings::WithoutBorder
    } else {
        DrawBorderSettings::Default
    }
}

fn interval(fps: u32) -> MinimumUpdateIntervalSettings {
    match GraphicsCaptureApi::is_minimum_update_interval_supported() {
        Ok(true) => {
            MinimumUpdateIntervalSettings::Custom(Duration::from_micros(1_000_000 / u64::from(fps)))
        }
        _ => MinimumUpdateIntervalSettings::Default,
    }
}

fn start(target: Target, image: Image, fps: u32) -> Result<Running, String> {
    let closed = Arc::new(AtomicBool::new(false));
    let flags = (image, Arc::clone(&closed));
    macro_rules! run {
        ($item:expr) => {
            Copier::start_free_threaded(Settings::new(
                $item,
                CursorCaptureSettings::WithCursor,
                border(),
                SecondaryWindowSettings::Default,
                interval(fps),
                DirtyRegionSettings::Default,
                ColorFormat::Bgra8,
                flags,
            ))
        };
    }
    let control = match target {
        Target::Window { hwnd } => {
            let window = Window::from_raw_hwnd(hwnd as *mut c_void);
            if !window.is_valid() {
                return Err("window is gone; pick another source".into());
            }
            run!(window)
        }
        Target::Monitor { hmonitor } => run!(Monitor::from_raw_hmonitor(hmonitor as *mut c_void)),
    };
    let control = control.map_err(|e| e.to_string())?;
    Ok(Running { control, closed })
}

async fn stop(running: Running) {
    let _ = spawn_blocking(move || running.control.stop()).await;
}

async fn run(
    target: Target,
    image: Image,
    fps: u32,
    opened: oneshot::Sender<Result<(), String>>,
    stopped: Arc<AtomicBool>,
) {
    let copied = image.clone();
    let first = spawn_blocking(move || start(target, copied, fps)).await;
    let first = match first.unwrap_or_else(|e| Err(e.to_string())) {
        Ok(first) => first,
        Err(e) => {
            let _ = opened.send(Err(e));
            return;
        }
    };
    let _ = opened.send(Ok(()));
    let mut running = Some(first);
    let mut started = Instant::now();
    while !stopped.load(SeqCst) {
        sleep(CHECK_EVERY).await;
        let is_closed = running
            .as_ref()
            .is_none_or(|running| running.closed.load(SeqCst));
        let is_frozen = started.elapsed() > YOUNGEST_RESTART && image.is_older_than(FROZEN_AFTER);
        if stopped.load(SeqCst) || !(is_closed || is_frozen) {
            continue;
        }
        if let Some(old) = running.take() {
            stop(old).await;
        }
        info!("[wgc] restart, closed: {is_closed}");
        let copied = image.clone();
        match spawn_blocking(move || start(target, copied, fps)).await {
            Ok(Ok(new)) => {
                running = Some(new);
                started = Instant::now();
            }
            result => {
                warn!("[wgc] not restarted: {:?}", result.map(|new| new.err()));
                sleep(RETRY_DELAY).await;
            }
        }
    }
    if let Some(running) = running {
        stop(running).await;
    }
}
