use std::io::{ErrorKind, SeekFrom};
use std::path::Path;
use std::time::Duration;

use reqwest::header::{CONTENT_LENGTH, CONTENT_RANGE, RANGE};
use reqwest::{Client, Response, StatusCode};
use serde::Deserialize;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use crate::logging::warn;

const CHUNK_BYTES: u64 = 8 * 1024 * 1024;
const CHUNK_LIMIT: Duration = Duration::from_secs(5 * 60);
const MOST_FAILURES: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YoutubeError {
    AddressExpired,
    FileMissing,
    NoConnection,
    Refused,
    Failed,
}

#[derive(Deserialize)]
struct UploadedVideo {
    id: String,
}

enum Answer {
    Received(u64),
    Complete(String),
    Expired,
}

pub async fn send_file(
    url: &str,
    file: &Path,
    on_progress: impl Fn(u64, u64),
) -> Result<String, YoutubeError> {
    let not_sent = |error: YoutubeError, e: &dyn std::fmt::Display| {
        warn!("replay not sent: {e}");
        error
    };
    let failed = |e: &dyn std::fmt::Display| not_sent(YoutubeError::Failed, e);
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| failed(&e))?;
    let mut file = File::open(file).await.map_err(|e| match e.kind() {
        ErrorKind::NotFound => not_sent(YoutubeError::FileMissing, &e),
        _ => failed(&e),
    })?;
    let total = file.metadata().await.map_err(|e| failed(&e))?.len();
    let mut received = None;
    let mut failures = 0;
    loop {
        let chunk = match received {
            Some(start) => {
                let bytes = read_chunk(&mut file, start, total).await;
                Some((start, bytes.map_err(|e| failed(&e))?))
            }
            None => None,
        };
        let (error, problem) = match put(&client, url, chunk, total).await {
            Ok(Answer::Complete(video_id)) => return Ok(video_id),
            Ok(Answer::Expired) => return Err(YoutubeError::AddressExpired),
            Ok(Answer::Received(next)) if next < total && received.is_none_or(|at| next > at) => {
                if received.is_some() {
                    failures = 0;
                }
                if next > 0 {
                    on_progress(next, total);
                }
                received = Some(next);
                continue;
            }
            Ok(Answer::Received(next)) => (
                YoutubeError::Failed,
                format!("stuck at {next} of {total} bytes"),
            ),
            Err(problem) => problem,
        };
        failures += 1;
        if failures > MOST_FAILURES {
            return Err(not_sent(error, &problem));
        }
        tokio::time::sleep(Duration::from_secs(1 << failures)).await;
        received = None;
    }
}

async fn read_chunk(file: &mut File, start: u64, total: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = vec![0; CHUNK_BYTES.min(total - start) as usize];
    file.seek(SeekFrom::Start(start)).await?;
    file.read_exact(&mut bytes).await?;
    Ok(bytes)
}

async fn put(
    client: &Client,
    url: &str,
    chunk: Option<(u64, Vec<u8>)>,
    total: u64,
) -> Result<Answer, (YoutubeError, String)> {
    let request = client.put(url).timeout(CHUNK_LIMIT);
    let request = match chunk {
        Some((start, bytes)) => {
            let end = start + bytes.len() as u64 - 1;
            request
                .header(CONTENT_RANGE, format!("bytes {start}-{end}/{total}"))
                .body(bytes)
        }
        None => request
            .header(CONTENT_LENGTH, 0)
            .header(CONTENT_RANGE, format!("bytes */{total}")),
    };
    let response = request
        .send()
        .await
        .map_err(|e| (YoutubeError::NoConnection, e.without_url().to_string()))?;
    match response.status() {
        StatusCode::PERMANENT_REDIRECT => Ok(Answer::Received(received_bytes(&response))),
        StatusCode::NOT_FOUND | StatusCode::GONE => Ok(Answer::Expired),
        status if status.is_success() => {
            let video: UploadedVideo = response
                .json()
                .await
                .map_err(|e| (YoutubeError::Failed, e.without_url().to_string()))?;
            Ok(Answer::Complete(video.id))
        }
        status => {
            let error = if status.is_client_error() {
                YoutubeError::Refused
            } else {
                YoutubeError::Failed
            };
            Err((error, format!("YouTube answered {status}")))
        }
    }
}

fn received_bytes(response: &Response) -> u64 {
    let range = response.headers().get(RANGE);
    let last = range.and_then(|range| range.to_str().ok()?.rsplit('-').next()?.parse::<u64>().ok());
    last.map_or(0, |last| last + 1)
}
