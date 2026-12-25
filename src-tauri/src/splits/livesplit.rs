use std::time::{Duration, Instant};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::TcpStream;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::{sleep, timeout};

use super::run::{Poll, Run};
use super::{Source, Update, Updates};
use crate::logging::{info, warn};

pub const ADDRESS: &str = "127.0.0.1:16834";
const CONNECT_LIMIT: Duration = Duration::from_millis(500);
const ANSWER_LIMIT: Duration = Duration::from_secs(3);
const POLL_DELAY: Duration = Duration::from_millis(100);
const RECONNECT_DELAY: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveSplitCommand {
    StartTimer,
    Reset,
}

pub async fn follow(
    address: &str,
    segments: Vec<String>,
    guess_start: bool,
    mut commands: UnboundedReceiver<LiveSplitCommand>,
    updates: Updates,
) {
    let mut run = Run::new(segments.len());
    loop {
        if let Some(mut livesplit) = LiveSplit::connect(address).await {
            info!("LiveSplit connected");
            livesplit
                .poll(&segments, guess_start, &mut run, &mut commands, &updates)
                .await;
            info!("LiveSplit disconnected");
            let connection = Update::Connection {
                connected: false,
                pid: None,
            };
            let _ = updates.send((Source::LiveSplit, connection));
        }
        sleep(RECONNECT_DELAY).await;
    }
}

struct LiveSplit {
    reader: BufReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
}

struct Position {
    index: Option<usize>,
    name: String,
    elapsed_ms: u64,
}

impl LiveSplit {
    async fn connect(address: &str) -> Option<Self> {
        let stream = timeout(CONNECT_LIMIT, TcpStream::connect(address)).await;
        let stream = stream.ok()?.ok()?;
        let _ = stream.set_nodelay(true);
        let (reader, writer) = stream.into_split();
        let mut livesplit = Self {
            reader: BufReader::new(reader),
            writer,
        };
        livesplit.write("getsplitindex").await?;
        livesplit.read_line().await?.parse::<i32>().ok()?;
        Some(livesplit)
    }

    async fn write(&mut self, command: &str) -> Option<()> {
        let line = format!("{command}\r\n");
        self.writer.write_all(line.as_bytes()).await.ok()
    }

    async fn read_line(&mut self) -> Option<String> {
        let mut line = String::new();
        let read = timeout(ANSWER_LIMIT, self.reader.read_line(&mut line)).await;
        (read.ok()?.ok()? > 0).then(|| line.trim().to_string())
    }

    async fn read_position(&mut self) -> Option<Option<Position>> {
        self.write("getsplitindex\r\ngetcurrentsplitname\r\ngetcurrentrealtime\r\ngetsplitindex")
            .await?;
        let index: i32 = self.read_line().await?.parse().ok()?;
        let mut name = self.read_line().await?;
        let mut elapsed = self.read_line().await?;
        let index_after = match elapsed.parse::<i32>() {
            Ok(index_after) => {
                elapsed = std::mem::take(&mut name);
                index_after
            }
            Err(_) => self.read_line().await?.parse().ok()?,
        };
        let position = Position {
            index: usize::try_from(index).ok(),
            name,
            elapsed_ms: parse_time_ms(&elapsed).map_or(0, |ms| ms.max(0) as u64),
        };
        Some((index == index_after).then_some(position))
    }

    async fn poll(
        &mut self,
        segments: &[String],
        guess_start: bool,
        run: &mut Run,
        commands: &mut UnboundedReceiver<LiveSplitCommand>,
        updates: &Updates,
    ) -> Option<()> {
        let mut is_connected = false;
        let mut last_match = None;
        let mut must_start = false;
        loop {
            while let Ok(command) = commands.try_recv() {
                match command {
                    LiveSplitCommand::StartTimer => must_start = true,
                    LiveSplitCommand::Reset => self.write("reset").await?,
                }
            }
            let Some(position) = self.read_position().await? else {
                continue;
            };
            let index = position.index;
            if must_start && index.is_none() {
                self.write("starttimer").await?;
            }
            must_start &= index.is_some() && !run.is_running();

            let mut has_split_time = false;
            if index.is_some_and(|index| index > run.splits.len()) {
                self.write("getlastsplittime").await?;
                let time = parse_time_ms(&self.read_line().await?);
                has_split_time = time.is_some_and(|ms| ms != 0);
            }

            let is_named = !matches!(position.name.as_str(), "" | "-");
            let expected = index.and_then(|index| segments.get(index));
            if let Some(expected) = expected.filter(|_| is_named) {
                let matching = position.name.eq_ignore_ascii_case(expected.trim());
                if last_match != Some(matching) {
                    last_match = Some(matching);
                    if !matching {
                        warn!(
                            "LiveSplit shows split {:?}, expected {expected:?}",
                            position.name
                        );
                    }
                    let _ = updates.send((Source::LiveSplit, Update::SplitNames { matching }));
                }
            }

            let poll = Poll {
                index,
                elapsed_ms: position.elapsed_ms,
                has_split_time,
            };
            if run.read_livesplit(poll, Instant::now(), guess_start) {
                let _ = updates.send((Source::LiveSplit, Update::Run(run.clone())));
            }
            if !is_connected {
                is_connected = true;
                let connection = Update::Connection {
                    connected: true,
                    pid: None,
                };
                let _ = updates.send((Source::LiveSplit, connection));
            }
            sleep(POLL_DELAY).await;
        }
    }
}

fn parse_time_ms(text: &str) -> Option<i64> {
    let text = text.trim();
    let body = text.strip_prefix('-').unwrap_or(text);
    let mut seconds = 0f64;
    let mut unit = 1f64;
    for part in body.split(':').rev() {
        seconds += part.parse::<f64>().ok()? * unit;
        unit *= 60.0;
    }
    let ms = (seconds * 1000.0).round() as i64;
    Some(if text.starts_with('-') { -ms } else { ms })
}
