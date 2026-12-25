use chrono::Local;
use tauri::{AppHandle, Manager};

use crate::logging::{last_lines, redact};
use crate::state::read;
use crate::storage::Folders;
use crate::stream::{self, sources::CaptureSource};
use crate::view::{view, AppView};

pub async fn build(app: &AppHandle) -> String {
    let video = stream::diagnostics(app).await;
    let folders = app.state::<Folders>();
    text(
        &app.package_info().version.to_string(),
        read(app, view),
        &video,
        &last_lines(&folders),
        &folders.home.to_string_lossy(),
    )
}

fn text(version: &str, mut view: AppView, video: &str, log: &str, home: &str) -> String {
    if let CaptureSource::Window { title, .. } = &mut view.source {
        *title = "(hidden)".to_string();
    }
    let date = Local::now().format("%Y-%m-%d %H:%M:%S");
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let (system, processor) = (std::env::consts::OS, std::env::consts::ARCH);
    let view = serde_json::to_string_pretty(&view).unwrap_or_default();
    let report = format!(
        "=== Speedrace debug report ===\n\
         generated: {date}\n\
         version: {version} ({build})\n\
         platform: {system}/{processor}\n\n\
         === App state ===\n{view}\n\n\
         === Video ===\n{video}\n\n\
         === Log ===\n{log}\n"
    );
    redact(&report, home)
}
