use std::future::pending;
use std::time::{Duration, Instant};

use tauri::async_runtime::JoinHandle;
use tauri::AppHandle;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::oneshot;
use tokio::time::{interval, sleep};

use super::audio::{self, Audio};
use super::capture::{Capture, Feed};
use super::encoder::{self, Encoder};
use super::ffmpeg::{self, Ffmpeg, Progress, Tail};
use super::ffmpeg_args::{self, LiveArgs, ReplayArgs};
use super::sources::CaptureSource;
use super::{overlay, preview, tell_stopped, StreamError, StreamFailure, StreamStatus};
use crate::logging::{info, warn};
use crate::race::Stage;
use crate::replay::{self, parts, Recording, ReplayFailure};
use crate::settings::Settings;
use crate::state::{change, read, wait_until};

const RELAUNCHES: u32 = 3;
const RELAUNCH_DELAY: Duration = Duration::from_secs(5);
const CONNECT_LIMIT: Duration = Duration::from_secs(20);
const FROZEN_LIMIT: Duration = Duration::from_secs(10);

type OnLive = oneshot::Sender<Result<(), StreamError>>;

pub struct Live {
    pub lobby_id: String,
    stop: oneshot::Sender<()>,
    task: JoinHandle<Option<Capture>>,
}

impl Live {
    pub fn start(
        app: &AppHandle,
        lobby_id: &str,
        whip_url: String,
        capture: Option<Capture>,
        on_live: OnLive,
    ) -> Self {
        let (stop, stopped) = oneshot::channel();
        let (source, settings) = read(app, |s| (s.source.clone(), s.settings.clone()));
        let job = Job {
            app: app.clone(),
            lobby_id: lobby_id.to_string(),
            whip_url,
            source,
            settings,
            encoder: Encoder::X264,
            recording: None,
            capture,
            on_live: Some(on_live),
            stopped,
        };
        Self {
            lobby_id: lobby_id.to_string(),
            stop,
            task: tauri::async_runtime::spawn(job.run()),
        }
    }

    pub async fn stop(self) -> Option<Capture> {
        let _ = self.stop.send(());
        self.task.await.ok().flatten()
    }
}

struct Job {
    app: AppHandle,
    lobby_id: String,
    whip_url: String,
    source: CaptureSource,
    settings: Settings,
    encoder: Encoder,
    recording: Option<Recording>,
    capture: Option<Capture>,
    on_live: Option<OnLive>,
    stopped: oneshot::Receiver<()>,
}

enum End {
    Stopped,
    NotStarted(StreamError),
    Died { was_live: bool, tail: Vec<String> },
}

impl Job {
    async fn run(mut self) -> Option<Capture> {
        let wants_x264 = self.settings.encoder == Some(Encoder::X264);
        tokio::select! {
            _ = &mut self.stopped => return self.capture,
            () = wait_until(&self.app, |state| wants_x264 || !state.encoders.is_empty()) => {}
        }
        let working = read(&self.app, |state| state.encoders.clone());
        self.use_encoder(encoder::choose(self.settings.encoder, &working));
        self.recording = replay::create(&self.app, &self.lobby_id, self.encoder);

        let mut relaunches = 0;
        loop {
            let (was_live, tail, error) = match self.launch().await {
                End::Stopped => break,
                End::NotStarted(error) => (false, Vec::new(), error),
                End::Died { was_live, tail } => {
                    let error = ffmpeg_args::rejected(&tail)
                        .map_or(StreamError::NotLive, StreamError::FfmpegRejectedArgs);
                    (was_live, tail, error)
                }
            };
            warn!("[ffmpeg] ended, was live: {was_live}, {error:?}");
            if self.recording.is_some() && is_disk_full(&tail) {
                warn!("[replay] disk full, live goes on without replay");
                replay::failed(&self.app, &self.lobby_id, ReplayFailure::DiskFull);
                self.drop_recording();
                continue;
            }
            if self.on_live.is_some() && encoder::is_missing(self.encoder, &tail) {
                self.use_encoder(Encoder::X264);
                if let Some(recording) = &mut self.recording {
                    recording.encoder = Encoder::X264;
                }
                continue;
            }
            if let Some(on_live) = self.on_live.take() {
                let _ = on_live.send(Err(error));
                break;
            }
            if was_live {
                relaunches = 0;
            }
            relaunches += 1;
            if relaunches > RELAUNCHES || !self.is_reconnecting() {
                let failure = stream_failure(&error, self.encoder, &tail);
                self.lost(failure).await;
                return None;
            }
            info!("[ffmpeg] relaunch {relaunches}/{RELAUNCHES}");
            tokio::select! {
                _ = &mut self.stopped => break,
                () = sleep(RELAUNCH_DELAY) => {}
            }
        }
        self.drop_recording();
        self.capture
    }

    fn use_encoder(&mut self, encoder: Encoder) {
        self.encoder = encoder;
        let failed = self.settings.encoder.filter(|wanted| *wanted != encoder);
        info!("[stream] encoder {}, failed {failed:?}", encoder.name());
        change(&self.app, |state| {
            if let Some(race) = state.activity.race(&self.lobby_id) {
                race.failed_encoder = failed;
            }
        });
    }

    fn drop_recording(&mut self) {
        if let Some(recording) = self.recording.take() {
            parts::remove_if_never_raced(&recording);
        }
    }

    fn is_reconnecting(&self) -> bool {
        change(&self.app, |state| {
            let race = state.activity.race(&self.lobby_id);
            let Some(race) = race.filter(|race| race.stage() != Stage::Setup) else {
                return false;
            };
            race.stream = StreamStatus::Reconnecting;
            true
        })
    }

    async fn lost(mut self, failure: StreamFailure) {
        self.drop_recording();
        if let Some(capture) = self.capture.take() {
            capture.close().await;
        }
        let was_waiting = change(&self.app, |state| {
            let race = state.activity.race(&self.lobby_id)?;
            let stage = race.stage();
            if matches!(race.stream, StreamStatus::Live | StreamStatus::Reconnecting) {
                race.stream_error = Some(failure);
            }
            race.stream = StreamStatus::Off;
            Some(stage == Stage::Waiting)
        });
        warn!("[stream] lost: {failure:?}");
        if was_waiting == Some(true) {
            let _ = tell_stopped(&self.app, &self.lobby_id).await;
        }
    }

    async fn launch(&mut self) -> End {
        let fps = self.settings.framerate;
        let opening = Capture::keep_or_open(self.capture.take(), &self.source, fps);
        let (opened, audio) = tokio::select! {
            _ = &mut self.stopped => return End::Stopped,
            both = async { tokio::join!(opening, audio::start()) } => both,
        };
        let end = match opened {
            Ok(capture) => {
                let feed = capture.feed(fps);
                self.capture = Some(capture);
                match feed {
                    Ok(feed) => self.stream(feed, &audio).await,
                    Err(e) => End::NotStarted(StreamError::CaptureFailed(e)),
                }
            }
            Err(e) => End::NotStarted(StreamError::CaptureFailed(e)),
        };
        audio.stop().await;
        end
    }

    async fn stream(&mut self, feed: Feed, audio: &Audio) -> End {
        let shown = self
            .settings
            .debug_stream
            .then(|| preview::of_live(&self.app));
        let shown = shown.flatten();
        let recording = self.recording.as_ref();
        let part = recording.and_then(|recording| parts::prepare(&self.app, recording));
        let folder = self.recording.as_ref().map(replay::parts_folder);
        let replay = part.zip(folder.as_deref());
        let args = ffmpeg_args::live(&LiveArgs {
            video: feed.args(),
            audio: &audio.source,
            whip_url: &self.whip_url,
            encoder: self.encoder,
            fps: self.settings.framerate,
            kbps: self.settings.bitrate_kbps,
            resolution: self.settings.resolution,
            replay: replay.map(|(part, folder)| ReplayArgs { folder, part }),
            preview_pipe: shown.as_ref().map(|shown| shown.path.as_str()),
        });
        info!("[ffmpeg] spawn: {}", args.join(" "));
        let program = match ffmpeg::path() {
            Ok(program) => program,
            Err(e) => return End::NotStarted(StreamError::FfmpegMissing(e)),
        };
        let ffmpeg = match Ffmpeg::start(&program, &args) {
            Ok(ffmpeg) => ffmpeg,
            Err(e) => return End::NotStarted(StreamError::FfmpegSpawn(e)),
        };

        let (ended, has_ended) = oneshot::channel();
        let mut watched = Watched {
            app: &self.app,
            lobby_id: &self.lobby_id,
            encoder: self.encoder,
            on_live: &mut self.on_live,
            stopped: &mut self.stopped,
        };
        let watching = async {
            let end = watched.watch(ffmpeg).await;
            let _ = ended.send(());
            end
        };
        let recording = async {
            if let (Some(recording), Some(_), Some(folder)) = (&mut self.recording, part, folder) {
                tokio::select! {
                    () = parts::record(&self.app, recording, has_ended) => {}
                    () = overlay::follow(self.app.clone(), self.lobby_id.clone(), folder) => {}
                }
            }
        };
        tokio::join!(watching, recording).0
    }
}

struct Watched<'a> {
    app: &'a AppHandle,
    lobby_id: &'a str,
    encoder: Encoder,
    on_live: &'a mut Option<OnLive>,
    stopped: &'a mut oneshot::Receiver<()>,
}

impl Watched<'_> {
    async fn watch(&mut self, mut ffmpeg: Ffmpeg) -> End {
        let started = Instant::now();
        let tail = Tail::of(ffmpeg.child.stderr.take());
        let mut lines = ffmpeg
            .child
            .stdout
            .take()
            .map(|out| BufReader::new(out).lines());
        let mut progress = Progress::default();
        let mut moves = 0;
        let mut moved_at = started;
        let mut every_second = interval(Duration::from_secs(1));
        let mut is_live = false;
        loop {
            let next_line = async {
                match &mut lines {
                    Some(lines) => lines.next_line().await,
                    None => pending().await,
                }
            };
            tokio::select! {
                _ = &mut *self.stopped => {
                    ffmpeg.stop().await;
                    return End::Stopped;
                }
                line = next_line => {
                    let Ok(Some(line)) = line else { break };
                    match progress.read(&line) {
                        Some(true) => moves += 1,
                        Some(false) => {
                            moves = 0;
                            continue;
                        }
                        None => continue,
                    }
                    moved_at = Instant::now();
                    if moves == 2 && !is_live {
                        is_live = true;
                        let name = self.encoder.name();
                        info!("[ffmpeg] live: {name} after {:?} (frame={})", started.elapsed(), progress.frames);
                        self.tell_live();
                    }
                }
                _ = every_second.tick() => {
                    if is_live && moved_at.elapsed() > FROZEN_LIMIT {
                        warn!("[ffmpeg] frozen at frame {}", progress.frames);
                        break;
                    }
                    if !is_live && started.elapsed() > CONNECT_LIMIT {
                        warn!("[ffmpeg] never live");
                        break;
                    }
                }
            }
        }
        ffmpeg.kill().await;
        let tail = tail.finish().await;
        End::Died {
            was_live: is_live,
            tail,
        }
    }

    fn tell_live(&mut self) {
        if let Some(on_live) = self.on_live.take() {
            let _ = on_live.send(Ok(()));
            return;
        }
        change(self.app, |state| {
            let race = state.activity.race(self.lobby_id);
            if let Some(race) = race.filter(|race| race.stream == StreamStatus::Reconnecting) {
                race.stream = StreamStatus::Live;
            }
        });
    }
}

fn is_disk_full(tail: &[String]) -> bool {
    tail.iter()
        .any(|line| line.contains("No space left on device"))
}

fn is_connection_lost(tail: &[String]) -> bool {
    const SIGNS: [&str; 2] = ["Failed to resolve hostname", "Connection to tcp://"];
    let is_sign = |line: &String| SIGNS.iter().any(|sign| line.contains(sign));
    tail.iter().any(is_sign)
}

fn stream_failure(error: &StreamError, encoder: Encoder, tail: &[String]) -> StreamFailure {
    match error {
        StreamError::CaptureFailed(_) => StreamFailure::SourceLost,
        StreamError::FfmpegMissing(_)
        | StreamError::FfmpegSpawn(_)
        | StreamError::FfmpegRejectedArgs(_) => StreamFailure::EncoderStopped,
        _ if encoder::is_missing(encoder, tail) => StreamFailure::EncoderStopped,
        _ if is_connection_lost(tail) => StreamFailure::ConnectionLost,
        _ => StreamFailure::Unknown,
    }
}
