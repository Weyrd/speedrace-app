use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use reqwest::Method;
use serde::Deserialize;
use tauri::AppHandle;

use crate::logging::{info, warn};
use crate::server::http::{call_signed_out, ApiError};
use crate::settings;
use crate::state::{change, Activity, State};

const SAMPLES: usize = 3;

#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub offset_ms: i64,
    pub measured_at_ms: Option<i64>,
    pub measuring: bool,
    anchor: Instant,
    anchor_ms: i64,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

impl Clock {
    pub fn new(offset_ms: i64, measured_at_ms: Option<i64>) -> Self {
        Self {
            offset_ms,
            measured_at_ms,
            measuring: false,
            anchor: Instant::now(),
            anchor_ms: now_ms() + offset_ms,
        }
    }

    pub fn instant(&self, server_ms: i64) -> Instant {
        let distance = Duration::from_millis(server_ms.abs_diff(self.anchor_ms));
        if server_ms >= self.anchor_ms {
            self.anchor + distance
        } else {
            self.anchor.checked_sub(distance).unwrap_or(self.anchor)
        }
    }

    pub fn server_ms(&self, at: Instant) -> i64 {
        match at.checked_duration_since(self.anchor) {
            Some(after) => self.anchor_ms + after.as_millis() as i64,
            None => self.anchor_ms - self.anchor.duration_since(at).as_millis() as i64,
        }
    }

    pub fn local_ms(&self, at: Instant) -> i64 {
        self.server_ms(at) - self.offset_ms
    }
}

impl Default for Clock {
    fn default() -> Self {
        Self::new(0, None)
    }
}

pub fn measure(app: &AppHandle) {
    let already = change(app, |state| {
        std::mem::replace(&mut state.clock.measuring, true)
    });
    if already {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let offset = best_offset(&app).await;
        change(&app, |state| keep(state, offset, now_ms()));
        match offset {
            Some(offset_ms) => {
                info!("clock offset measured: {offset_ms} ms");
                settings::save(&app);
            }
            None => warn!("clock offset not measured, the back does not answer"),
        }
    });
}

fn keep(state: &mut State, offset: Option<i64>, measured_at_ms: i64) {
    state.clock.measuring = false;
    let Some(offset_ms) = offset else {
        return;
    };
    if state.clock.measured_at_ms.is_some() && has_race_started(state) {
        state.clock.measured_at_ms = Some(measured_at_ms);
        return;
    }
    state.clock = Clock::new(offset_ms, Some(measured_at_ms));
}

fn has_race_started(state: &State) -> bool {
    let Activity::Race(race) = &state.activity else {
        return false;
    };
    race.starts_at_ms
        .is_some_and(|ms| state.clock.server_ms(Instant::now()) >= ms)
}

#[derive(Deserialize)]
struct ServerTime {
    server_time_ms: i64,
}

async fn best_offset(app: &AppHandle) -> Option<i64> {
    let mut best: Option<(i64, i64)> = None;
    for _ in 0..SAMPLES {
        let asked_ms = now_ms();
        let answer: Result<ServerTime, ApiError> =
            call_signed_out(app, Method::GET, "/api/v1/time", None::<&()>).await;
        let answered_ms = now_ms();
        let Ok(time) = answer else {
            break;
        };
        let round_trip_ms = answered_ms - asked_ms;
        let offset_ms = time.server_time_ms - (asked_ms + answered_ms) / 2;
        if best.is_none_or(|(shortest_ms, _)| round_trip_ms < shortest_ms) {
            best = Some((round_trip_ms, offset_ms));
        }
    }
    best.map(|(_, offset_ms)| offset_ms)
}
