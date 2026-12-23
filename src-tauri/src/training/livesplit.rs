use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;

use tauri::AppHandle;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::OwnedReadHalf;
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};

use super::messages::Source;
use super::{change, play, with_session};
use crate::autosplit::early_start::parse_livesplit_time_ms;
use crate::autosplit::tcp::{connect, POLL_MS, READ_TIMEOUT_MS, RECONNECT_DELAY_MS};
use crate::logging::{mlog, LogCat};
use crate::state::{LockGlobalState, SharedState};

pub async fn supervise(app: &AppHandle, state: &SharedState, cancel: &Arc<AtomicBool>) {
    while !cancel.load(Ordering::SeqCst) {
        if let Some(stream) = connect().await {
            follow(app, state, cancel, stream).await;
            mlog!(LogCat::LiveSplit, "[training] LiveSplit poll stopped");
            change(app, state, cancel, |session, _| {
                session.livesplit_connected = false;
                true
            });
        }
        sleep(Duration::from_millis(RECONNECT_DELAY_MS)).await;
    }
}

async fn read_line(reader: &mut BufReader<OwnedReadHalf>) -> Option<String> {
    let mut line = String::new();
    let limit = Duration::from_millis(READ_TIMEOUT_MS);
    let read = timeout(limit, reader.read_line(&mut line))
        .await
        .ok()?
        .ok()?;
    (read > 0).then(|| line.trim().to_string())
}

async fn follow(
    app: &AppHandle,
    state: &SharedState,
    cancel: &Arc<AtomicBool>,
    stream: TcpStream,
) -> Option<()> {
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    change(app, state, cancel, |session, _| {
        session.livesplit_connected = true;
        true
    });

    while !cancel.load(Ordering::SeqCst) {
        let (wants_reset, known) = with_session(&mut state.lock_state(), cancel, |session, _| {
            (
                std::mem::take(&mut session.livesplit_reset),
                session.running_splits(Source::Livesplit),
            )
        })?;
        if wants_reset {
            writer.write_all(b"reset\r\n").await.ok()?;
        }

        writer
            .write_all(b"getsplitindex\r\ngetcurrentrealtime\r\n")
            .await
            .ok()?;
        let index: i32 = read_line(&mut reader).await?.parse().ok()?;
        let index = usize::try_from(index).ok();
        let elapsed_ms = parse_livesplit_time_ms(&read_line(&mut reader).await?);

        let mut has_split_time = false;
        if index.zip(known).is_some_and(|(index, known)| index > known) {
            writer.write_all(b"getlastsplittime\r\n").await.ok()?;
            let time = parse_livesplit_time_ms(&read_line(&mut reader).await?);
            has_split_time = time.is_some_and(|ms| ms != 0);
        }

        let elapsed_ms = elapsed_ms.map_or(0, |ms| ms.max(0) as u64);
        play(app, state, cancel, |session, server_now_ms| {
            !session.livesplit_reset
                && session.follow_livesplit(index, elapsed_ms, has_split_time, server_now_ms)
        });
        sleep(Duration::from_millis(POLL_MS)).await;
    }
    None
}
