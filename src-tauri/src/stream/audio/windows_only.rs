use std::collections::VecDeque;
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use tauri::async_runtime::JoinHandle;
use tokio::io::AsyncWriteExt;
use tokio::net::windows::named_pipe::NamedPipeServer;
use tokio::sync::oneshot;
use tokio::time::{interval, timeout};

use super::AudioSource;
use crate::logging::warn;
use crate::stream::capture_pipe::{new_pipe, PipeKind};

const OPEN_LIMIT: Duration = Duration::from_secs(2);
const WRITE_EVERY: Duration = Duration::from_millis(20);
const KEPT_PER_SECOND: usize = 5;

type Samples = Arc<Mutex<VecDeque<f32>>>;

struct Heard {
    samples: Samples,
    rate: u32,
    channels: u16,
    _alive: mpsc::Sender<()>,
}

impl Heard {
    fn kept(rate: u32, channels: u16) -> usize {
        rate as usize * usize::from(channels) / KEPT_PER_SECOND
    }
}

pub async fn start() -> Result<(AudioSource, JoinHandle<()>), String> {
    let (path, server) = new_pipe(PipeKind::Audio)?;
    let (send, opened) = oneshot::channel();
    std::thread::spawn(move || listen(send));
    let heard = timeout(OPEN_LIMIT, opened).await;
    let heard = heard.map_err(|_| "device too slow")?;
    let heard = heard.map_err(|_| "device thread ended")??;
    let source = AudioSource::Pipe {
        path,
        rate: heard.rate,
        channels: heard.channels,
    };
    let writer = tauri::async_runtime::spawn(write(server, heard));
    Ok((source, writer))
}

fn listen(send: oneshot::Sender<Result<Heard, String>>) {
    let (alive, ended) = mpsc::channel();
    match open(alive) {
        Ok((stream, heard)) => {
            let _ = send.send(Ok(heard));
            let _ = ended.recv();
            drop(stream);
        }
        Err(e) => {
            let _ = send.send(Err(e));
        }
    }
}

fn open(alive: mpsc::Sender<()>) -> Result<(cpal::Stream, Heard), String> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("no default output device")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    if config.sample_format() != cpal::SampleFormat::F32 {
        return Err(format!("device is not f32: {:?}", config.sample_format()));
    }
    let (rate, channels) = (config.sample_rate(), config.channels());
    let samples = Samples::default();
    let filled = Arc::clone(&samples);
    let kept = Heard::kept(rate, channels);
    let stream = device
        .build_input_stream(
            config.into(),
            move |data: &[f32], _| {
                let mut samples = filled.lock().unwrap_or_else(PoisonError::into_inner);
                samples.extend(data);
                let extra = samples.len().saturating_sub(kept);
                samples.drain(..extra);
            },
            |e| warn!("[audio] device error: {e}"),
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    let heard = Heard {
        samples,
        rate,
        channels,
        _alive: alive,
    };
    Ok((stream, heard))
}

async fn write(mut server: NamedPipeServer, heard: Heard) {
    if server.connect().await.is_err() {
        return;
    }
    let channels = usize::from(heard.channels);
    let started = Instant::now();
    let mut written = 0;
    let mut ticks = interval(WRITE_EVERY);
    loop {
        ticks.tick().await;
        let due = (started.elapsed().as_secs_f64() * f64::from(heard.rate)) as usize;
        let needed = (due - written) * channels;
        let mut bytes: Vec<u8> = {
            let mut samples = heard.samples.lock().unwrap_or_else(PoisonError::into_inner);
            let ready = needed.min(samples.len());
            samples.drain(..ready).flat_map(f32::to_le_bytes).collect()
        };
        bytes.resize(needed * 4, 0);
        if server.write_all(&bytes).await.is_err() {
            return;
        }
        written = due;
    }
}
