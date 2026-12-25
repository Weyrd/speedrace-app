use std::time::Duration;

#[cfg(windows)]
use super::{capture_pipe::FramePipe, gamecapture::GameSession, wgc::WgcSession};
use super::{ffmpeg_args::VideoArgs, sources::CaptureSource};

pub struct Capture {
    source: CaptureSource,
    fps: u32,
    backend: Backend,
}

enum Backend {
    #[cfg(windows)]
    Wgc(WgcSession),
    #[cfg(windows)]
    Game(GameSession),
    Ddagrab {
        monitor_index: u32,
    },
}

pub enum Feed {
    #[cfg(windows)]
    Pipe(FramePipe),
    Ddagrab {
        monitor_index: u32,
    },
}

impl Feed {
    pub fn args(&self) -> VideoArgs<'_> {
        match self {
            #[cfg(windows)]
            Self::Pipe(pipe) => VideoArgs::Pipe {
                path: &pipe.path,
                width: pipe.width,
                height: pipe.height,
            },
            Self::Ddagrab { monitor_index } => VideoArgs::Ddagrab {
                monitor_index: *monitor_index,
            },
        }
    }
}

impl Capture {
    pub async fn open(source: &CaptureSource, fps: u32) -> Result<Self, String> {
        #[cfg(windows)]
        let opened = windows_only::open(source, fps).await;
        #[cfg(not(windows))]
        let opened = Err::<Backend, _>("capture only works on Windows".to_string());
        Ok(Self {
            source: source.clone(),
            fps,
            backend: opened?,
        })
    }

    pub async fn keep_or_open(
        old: Option<Self>,
        source: &CaptureSource,
        fps: u32,
    ) -> Result<Self, String> {
        if let Some(old) = old {
            if old.source == *source && old.fps == fps && old.backend.is_current(source) {
                return Ok(old);
            }
            old.close().await;
        }
        Self::open(source, fps).await
    }

    pub fn feed(&self, fps: u32) -> Result<Feed, String> {
        match &self.backend {
            #[cfg(windows)]
            Backend::Wgc(session) => Ok(Feed::Pipe(FramePipe::open(&session.image, fps)?)),
            #[cfg(windows)]
            Backend::Game(session) => Ok(Feed::Pipe(FramePipe::open(&session.image, fps)?)),
            Backend::Ddagrab { monitor_index } => Ok(Feed::Ddagrab {
                monitor_index: *monitor_index,
            }),
        }
    }

    pub async fn close(self) {
        match self.backend {
            #[cfg(windows)]
            Backend::Wgc(session) => session.close().await,
            #[cfg(windows)]
            Backend::Game(session) => session.close().await,
            Backend::Ddagrab { .. } => {}
        }
    }
}

impl Backend {
    fn is_current(&self, source: &CaptureSource) -> bool {
        match self {
            #[cfg(windows)]
            Self::Wgc(session) => windows_only::is_current(source, &session.image, false),
            #[cfg(windows)]
            Self::Game(session) => {
                !session.has_ended() && windows_only::is_current(source, &session.image, true)
            }
            Self::Ddagrab { .. } => false,
        }
    }
}

pub fn frames_due(elapsed: Duration, fps: u32, written: u64) -> u64 {
    let due = elapsed.as_micros() * u128::from(fps) / 1_000_000 + 1;
    (due as u64).saturating_sub(written)
}

#[cfg(windows)]
pub use windows_only::diagnostics;

#[cfg(not(windows))]
pub fn diagnostics(source: &CaptureSource) -> String {
    format!("source: {source:?}\n")
}

#[cfg(windows)]
mod windows_only;
