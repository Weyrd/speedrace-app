use std::ffi::c_void;
use std::time::Duration;

use tokio::sync::{oneshot, Semaphore};
use tokio::task::spawn_blocking;
use tokio::time::timeout;
use windows_capture::capture::{Context, GraphicsCaptureApiHandler};
use windows_capture::encoder::{ImageEncoder, ImageEncoderPixelFormat, ImageFormat};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, MinimumUpdateIntervalSettings,
    SecondaryWindowSettings, Settings,
};
use windows_capture::window::Window;

use crate::stream::wgc::border;

const LIMIT: Duration = Duration::from_secs(3);
const AT_ONCE: usize = 2; // take 2 screenshot max in the same time

type Answer = oneshot::Sender<Result<Vec<u8>, String>>;

struct OneShot {
    answer: Option<Answer>,
}

impl GraphicsCaptureApiHandler for OneShot {
    type Flags = Answer;
    type Error = Box<dyn std::error::Error + Send + Sync>;

    fn new(context: Context<Answer>) -> Result<Self, Self::Error> {
        Ok(Self {
            answer: Some(context.flags),
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        if let Some(answer) = self.answer.take() {
            let _ = answer.send(jpeg(frame).map_err(|e| e.to_string()));
            control.stop();
        }
        Ok(())
    }
}

fn jpeg(frame: &mut Frame) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let buffer = frame.buffer()?;
    let (width, height) = (buffer.width(), buffer.height());
    let mut bytes = Vec::new();
    let encoder = ImageEncoder::new(ImageFormat::Jpeg, ImageEncoderPixelFormat::Bgra8)?;
    Ok(encoder.encode(buffer.as_nopadding_buffer(&mut bytes), width, height)?)
}

pub async fn window(hwnd: u64) -> Result<Vec<u8>, String> {
    static TURNS: Semaphore = Semaphore::const_new(AT_ONCE);
    let _turn = TURNS.acquire().await.map_err(|e| e.to_string())?;
    let (answer, image) = oneshot::channel();
    let control = spawn_blocking(move || {
        let window = Window::from_raw_hwnd(hwnd as *mut c_void);
        if !window.is_valid() {
            return Err("window is gone".to_string());
        }
        let settings = Settings::new(
            window,
            CursorCaptureSettings::WithoutCursor,
            border(),
            SecondaryWindowSettings::Default,
            MinimumUpdateIntervalSettings::Default,
            DirtyRegionSettings::Default,
            ColorFormat::Bgra8,
            answer,
        );
        OneShot::start_free_threaded(settings).map_err(|e| e.to_string())
    });
    let control = control.await.map_err(|e| e.to_string())??;
    let image = timeout(LIMIT, image).await;
    let _ = spawn_blocking(move || control.stop()).await;
    image
        .map_err(|_| "window thumbnail timed out")?
        .map_err(|_| "window capture ended")?
}
