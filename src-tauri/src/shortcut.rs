use tauri::AppHandle;
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use crate::logging::{info, warn};
use crate::race::{self, Stage};
use crate::state::{changes, read, Activity, State};
use crate::{training, window};

fn wanted(state: &State) -> Option<String> {
    let is_useful = match &state.activity {
        Activity::Training(_) => true,
        Activity::Race(race) => race.stage() == Stage::Racing && race.can_finish_by_hand(),
        Activity::Nothing | Activity::Result(_) => false,
    };
    (is_useful && !state.shortcut_paused).then(|| state.settings.shortcut.clone())
}

pub async fn follow(app: AppHandle) {
    let mut changes = changes(&app);
    let mut registered = None;
    loop {
        let wanted = read(&app, wanted);
        if wanted != registered {
            register(&app, wanted.as_deref());
            registered = wanted;
        }
        if changes.changed().await.is_err() {
            return;
        }
    }
}

fn register(app: &AppHandle, shortcut: Option<&str>) {
    let shortcuts = app.global_shortcut();
    if let Err(e) = shortcuts.unregister_all() {
        warn!("old shortcut still active: {e}");
    }
    let Some(shortcut) = shortcut else {
        info!("shortcut off");
        return;
    };
    match shortcuts.register(shortcut) {
        Ok(()) => info!("shortcut on: {shortcut}"),
        Err(e) => warn!("shortcut {shortcut} refused by the system: {e}"),
    }
}

enum Press {
    ResetAttempt,
    Finish(String),
    Nothing,
}

fn meaning(state: &State) -> Press {
    match &state.activity {
        Activity::Training(_) => Press::ResetAttempt,
        Activity::Race(race) if race.has_started(&state.clock) => {
            Press::Finish(race.lobby.lobby_id.clone())
        }
        _ => Press::Nothing,
    }
}

pub fn press(app: &AppHandle) {
    match read(app, meaning) {
        Press::ResetAttempt => training::reset_attempt(app),
        Press::Finish(lobby_id) => {
            window::show(app);
            race::finish_by_hand(app, &lobby_id);
        }
        Press::Nothing => {}
    }
}
