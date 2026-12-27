use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use livesplit_core::run::parser::composite;
use reqwest::Method;
use serde::Deserialize;
use tauri::{AppHandle, Manager};
use tokio::time::timeout;

use super::http::{call, download, retry};
use crate::logging::{info, warn};
use crate::race::counters::CounterConfig;
use crate::storage::{self, Folders};

const EXTRAS_LIMIT: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WantedSplits {
    pub category_split_id: String,
    pub splits_updated_at_ms: i64,
    pub game_id: String,
    pub autosplitter_updated_at_ms: Option<i64>,
    pub counters_updated_at_ms: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SplitFiles {
    pub segments: Vec<String>,
    pub autosplitter_settings: String,
    pub wasm: Option<Vec<u8>>,
    pub autosplitter_failed: bool,
    pub counters: Vec<CounterConfig>,
}

#[derive(Deserialize)]
struct SplitsAnswer {
    lss_content: String,
    updated_at_ms: i64,
}

#[derive(Clone, Copy)]
enum CacheKind {
    Splits,
    Autosplitters,
    Counters,
}

impl CacheKind {
    fn folder(self) -> &'static str {
        match self {
            Self::Splits => "splits",
            Self::Autosplitters => "autosplitters",
            Self::Counters => "counters",
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Self::Splits => "lss",
            Self::Autosplitters => "wasm",
            Self::Counters => "json",
        }
    }
}

struct Cache {
    content: PathBuf,
    date: PathBuf,
}

struct Cached {
    bytes: Vec<u8>,
    date: String,
}

impl Cache {
    fn new(app: &AppHandle, kind: CacheKind, id: &str) -> Self {
        let folder = app.state::<Folders>().cache(kind.folder());
        Self {
            content: folder.join(format!("{id}.{}", kind.extension())),
            date: folder.join(format!("{id}.date")),
        }
    }

    fn read(&self) -> Option<Cached> {
        Some(Cached {
            bytes: fs::read(&self.content).ok()?,
            date: fs::read_to_string(&self.date).ok()?.trim().to_string(),
        })
    }

    fn write(&self, bytes: &[u8], date: &str) {
        let written = storage::write(&self.content, bytes)
            .and_then(|()| storage::write(&self.date, date.as_bytes()));
        if let Err(e) = written {
            warn!("{} not kept: {e}", self.content.display());
        }
    }
}

impl Cached {
    fn is_from(&self, updated_at_ms: i64) -> bool {
        self.date == updated_at_ms.to_string()
    }
}

pub async fn load(app: &AppHandle, wanted: &WantedSplits) -> Option<SplitFiles> {
    let splits = load_splits(app, wanted).await?;
    let (wasm, counters) = tokio::join!(
        timeout(EXTRAS_LIMIT, load_wasm(app, wanted)),
        timeout(EXTRAS_LIMIT, load_counters(app, wanted)),
    );
    if wasm.is_err() || counters.is_err() {
        warn!("autosplitter or counters not received after {EXTRAS_LIMIT:?}, left out");
    }
    let wasm = wasm.ok().flatten();
    let counters = counters.ok().flatten().unwrap_or_default();
    info!(
        "splits ready: {} segments, autosplitter {}, {} counters",
        splits.segments.len(),
        wasm.is_some(),
        counters.len(),
    );
    Some(SplitFiles {
        autosplitter_failed: wanted.autosplitter_updated_at_ms.is_some() && wasm.is_none(),
        wasm,
        counters,
        ..splits
    })
}

async fn load_splits(app: &AppHandle, wanted: &WantedSplits) -> Option<SplitFiles> {
    let id = &wanted.category_split_id;
    let cache = Cache::new(app, CacheKind::Splits, id);
    let cached = cache.read();
    let kept = cached.filter(|cached| cached.is_from(wanted.splits_updated_at_ms));
    if let Some(splits) = kept.and_then(|cached| parse(&cached.bytes)) {
        return Some(splits);
    }
    let path = format!("/api/v1/split-resources/{id}");
    let answer = retry(|| call::<SplitsAnswer>(app, Method::GET, &path, None::<&()>)).await;
    let answer = answer.ok()?;
    let bytes = answer.lss_content.as_bytes();
    let splits = parse(bytes)?;
    cache.write(bytes, &answer.updated_at_ms.to_string());
    Some(splits)
}

fn parse(bytes: &[u8]) -> Option<SplitFiles> {
    let run = composite::parse(bytes, None)
        .inspect_err(|e| warn!("splits not readable: {e}"))
        .ok()?
        .run;
    Some(SplitFiles {
        segments: run
            .segments()
            .iter()
            .map(|segment| segment.name().to_string())
            .collect(),
        autosplitter_settings: run.auto_splitter_settings().to_string(),
        ..SplitFiles::default()
    })
}

async fn load_wasm(app: &AppHandle, wanted: &WantedSplits) -> Option<Vec<u8>> {
    let updated_at_ms = wanted.autosplitter_updated_at_ms?;
    let cache = Cache::new(app, CacheKind::Autosplitters, &wanted.game_id);
    let kept = cache.read().filter(|cached| cached.is_from(updated_at_ms));
    if let Some(cached) = kept {
        return Some(cached.bytes);
    }
    let path = format!("/api/v1/games/{}/autosplitter/download", wanted.game_id);
    let bytes = retry(|| download(app, &path)).await.ok()?;
    cache.write(&bytes, &updated_at_ms.to_string());
    Some(bytes)
}

async fn load_counters(app: &AppHandle, wanted: &WantedSplits) -> Option<Vec<CounterConfig>> {
    let updated_at_ms = wanted.counters_updated_at_ms?;
    let cache = Cache::new(app, CacheKind::Counters, &wanted.game_id);
    let cached = cache.read();
    let kept = cached.filter(|cached| cached.is_from(updated_at_ms));
    if let Some(counters) = kept.and_then(|cached| serde_json::from_slice(&cached.bytes).ok()) {
        return Some(counters);
    }
    let path = format!("/api/v1/games/{}/counters", wanted.game_id);
    let answer: Result<Vec<CounterConfig>, _> =
        retry(|| call(app, Method::GET, &path, None::<&()>)).await;
    let counters = answer.ok()?;
    if let Ok(bytes) = serde_json::to_vec(&counters) {
        cache.write(&bytes, &updated_at_ms.to_string());
    }
    Some(counters)
}
