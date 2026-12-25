use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use tokio::sync::oneshot;
use tokio::time::timeout;

use super::frame::SharedTextureReader;
use super::session::{inject_and_wait, Hook};
use crate::logging::{info, warn};
use crate::stream::capture_pipe::Image;

const HOOK_LIMIT: Duration = Duration::from_secs(10);
const HANDLE_CHECK: Duration = Duration::from_millis(250);
const NO_TEXTURE_PAUSE: Duration = Duration::from_millis(100);
const FAILING_LIMIT: Duration = Duration::from_secs(2);

pub struct GameSession {
    pub image: Image,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl GameSession {
    pub async fn open(hwnd: u64, size: (u32, u32), fps: u32) -> Result<Self, String> {
        let (send, hooked) = oneshot::channel();
        let image = Image::new(size);
        let stop = Arc::new(AtomicBool::new(false));
        let (copied, stopped) = (image.clone(), Arc::clone(&stop));
        let session = Self {
            image,
            stop,
            thread: Some(thread::spawn(move || {
                match inject_and_wait(hwnd, fps) {
                    Ok(hook) => {
                        if send.send(Ok(())).is_ok() {
                            copy(&hook, hwnd, fps, &copied, &stopped);
                        }
                        hook.release();
                    }
                    Err(e) => {
                        let _ = send.send(Err(e));
                    }
                };
            })),
        };
        let hooked = timeout(HOOK_LIMIT, hooked).await;
        hooked
            .map_err(|_| "injection timed out")?
            .map_err(|_| "injection thread ended")??;
        info!("[gc] armed {}x{} @ {fps}fps", size.0, size.1);
        Ok(session)
    }

    pub fn has_ended(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    pub async fn close(mut self) {
        self.stop.store(true, SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = tokio::task::spawn_blocking(move || thread.join()).await;
        }
        info!("[gc] capture stopped");
    }
}

impl Drop for GameSession {
    fn drop(&mut self) {
        self.stop.store(true, SeqCst);
    }
}

fn copy(hook: &Hook, hwnd: u64, fps: u32, image: &Image, stopped: &AtomicBool) {
    let mut reader = match SharedTextureReader::new() {
        Ok(reader) => reader,
        Err(e) => {
            warn!("[gc] D3D11 device failed: {e}");
            return;
        }
    };
    let period = Duration::from_secs(1) / fps;
    let mut read = image.lock().bytes.clone();
    let mut checked_at: Option<Instant> = None;
    let mut good_at = Instant::now();
    while !stopped.load(SeqCst) {
        let started = Instant::now();
        let is_known = reader.current_handle() != 0;
        if !is_known || checked_at.is_none_or(|at| at.elapsed() >= HANDLE_CHECK) {
            checked_at = Some(started);
            let texture = hook.try_texture(hwnd);
            if let Some(texture) = texture.filter(|new| *new != reader.current_handle()) {
                match reader.open_texture(texture) {
                    Ok((width, height)) => info!("[gc] texture {width}x{height}"),
                    Err(e) => warn!("[gc] texture not opened: {e}"),
                }
                good_at = started;
            }
        }
        if reader.current_handle() == 0 {
            thread::sleep(NO_TEXTURE_PAUSE);
            continue;
        }
        if reader
            .read_into(&mut read, image.width, image.height)
            .is_ok()
        {
            good_at = started;
            let mut pixels = image.lock();
            std::mem::swap(&mut pixels.bytes, &mut read);
            pixels.came_at = Some(started);
        } else if good_at.elapsed() > FAILING_LIMIT {
            warn!("[gc] texture unreadable, asked again");
            reader.clear();
            good_at = started;
        }
        thread::sleep(period.saturating_sub(started.elapsed()));
    }
}
