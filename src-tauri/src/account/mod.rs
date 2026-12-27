pub mod login;
pub mod token;

use std::io;
use std::sync::{Mutex, PoisonError};

use reqwest::Method;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use tokio::task::JoinSet;

use crate::logging::{error, info};
use crate::replay;
use crate::server::http::{call_signed_out, ApiError};
use crate::server::socket;
use crate::state::{change, read, Activity, Blocked, Connection};
use crate::storage::{self, Folders};
use crate::training::{attempt::SavedAttempt, send};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub username: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tokens {
    pub access_token: String,
    pub refresh_token: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedAccount {
    pub tokens: Tokens,
    pub user: User,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum GrantType {
    AuthorizationCode,
    RefreshToken,
}

#[derive(Serialize)]
struct DesktopLogoutRequest {
    refresh_token: String,
}

#[derive(Default, Serialize, Deserialize)]
struct AccountFile {
    auth: Option<SavedAccount>,
}

pub struct Account {
    pub user: User,
    pub tokens: Tokens,
    pub attempts: UnboundedSender<SavedAttempt>,
    pub tasks: JoinSet<()>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignOut {
    ByPlayer,
    Refused,
    Banned,
}

pub fn restore(app: &AppHandle) {
    match load(&app.state::<Folders>()) {
        Some(saved) => sign_in(app, saved),
        None => info!("no saved account"),
    }
}

pub fn sign_in(app: &AppHandle, saved: SavedAccount) {
    info!("signed in: {}", saved.user.username);
    let runtime = tauri::async_runtime::handle();
    let (attempts, new_attempts) = unbounded_channel();
    let sending = send::follow(app.clone(), saved.user.id.clone(), new_attempts);
    let connection = socket::run(app.clone());
    let uploads = replay::waiting(&app.state::<Folders>(), &saved.user.id);
    change(app, |state| {
        let mut tasks = JoinSet::new();
        tasks.spawn_on(sending, runtime.inner());
        tasks.spawn_on(connection, runtime.inner());
        state.login = None;
        state.blocked = None;
        state.connection = Connection::default();
        state.activity = Activity::Nothing;
        state.uploads = uploads;
        state.account = Some(Account {
            user: saved.user,
            tokens: saved.tokens,
            attempts,
            tasks,
        });
    });
}

pub fn sign_out(app: &AppHandle, why: SignOut) -> io::Result<()> {
    let account = change(app, |state| {
        state.activity = Activity::Nothing;
        state.connection = Connection::default();
        state.uploads.clear();
        state.waiting_attempts = 0;
        state.ended_training_id = None;
        state.closed_reason = None;
        match why {
            SignOut::ByPlayer => state.blocked = None,
            SignOut::Banned => state.blocked = Some(Blocked::Banned),
            SignOut::Refused => {}
        }
        state.account.take()
    });
    let Some(account) = account else {
        return Ok(());
    };
    let forgotten =
        write_file(app).inspect_err(|e| error!("account not forgotten on this computer: {e}"));
    info!("signed out: {why:?}");
    if why == SignOut::ByPlayer {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let body = DesktopLogoutRequest {
                refresh_token: account.tokens.refresh_token,
            };
            let path = "/api/v1/auth/desktop/logout";
            let _: Result<(), ApiError> =
                call_signed_out(&app, Method::POST, path, Some(&body)).await;
        });
    }
    forgotten
}

fn load(folders: &Folders) -> Option<SavedAccount> {
    storage::read_json::<AccountFile>(&folders.account())?.auth
}

pub fn save(app: &AppHandle) {
    if let Err(e) = write_file(app) {
        error!("account not saved, the player will have to log in again: {e}");
    }
}

fn write_file(app: &AppHandle) -> io::Result<()> {
    static WRITING: Mutex<()> = Mutex::new(());
    let _turn = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let path = app.state::<Folders>().account();
    let auth = read(app, |state| {
        state.account.as_ref().map(|account| SavedAccount {
            tokens: account.tokens.clone(),
            user: account.user.clone(),
        })
    });
    if auth.is_none() {
        return storage::remove(&path);
    }
    storage::write_json(&path, &AccountFile { auth })
}
