use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tauri::{AppHandle, Manager};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout, Instant};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

use super::http::{retry, tokens, Server, FIRST_DELAY, LONGEST_DELAY};
use super::messages::{ClientMessage, ServerMessage};
use crate::account::{sign_out, token, SignOut};
use crate::config::socket_url;
use crate::logging::{info, warn};
use crate::race::lobby::{self, Lobby};
use crate::race::{self, status};
use crate::replay::{self, upload};
use crate::state::{
    change, changes, read, wait_until, Activity, Blocked, Connection, ConnectionStatus,
};
use crate::training::attempt::{LiveTraining, TrainingSetup};
use crate::training::{self, send};

const CONNECT_LIMIT: Duration = Duration::from_secs(10);
const AUTH_LIMIT: Duration = Duration::from_secs(10);
const WRITE_LIMIT: Duration = Duration::from_secs(10);
const SILENCE_LIMIT: Duration = Duration::from_secs(75);

const TOKEN_REFUSED: u16 = 4001;
const ACCOUNT_BANNED: u16 = 4003;
const APP_OUTDATED: u16 = 4010;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    Unreachable,
    TokenRefused,
    Banned,
    Outdated,
}

pub fn connect(app: &AppHandle) {
    set_connection(app, |connection| {
        if connection.status == ConnectionStatus::Disconnected {
            connection.status = ConnectionStatus::Connecting;
        }
    });
}

pub fn read_again(app: &AppHandle) {
    app.state::<Server>().read_again.notify_one();
}

fn set_connection(app: &AppHandle, f: impl FnOnce(&mut Connection)) {
    change(app, |state| {
        if state.account.is_some() {
            f(&mut state.connection);
        }
    });
}

pub async fn run(app: AppHandle) {
    let mut delay = FIRST_DELAY;
    loop {
        set_connection(&app, |connection| {
            connection.status = ConnectionStatus::Connecting;
        });
        match open(&app).await {
            Ok(socket) => {
                delay = FIRST_DELAY;
                set_connection(&app, |connection| {
                    *connection = Connection {
                        status: ConnectionStatus::Connected,
                        was_connected: true,
                        ..Connection::default()
                    };
                });
                tokio::select! {
                    () = listen(&app, socket) => {}
                    () = status::follow(&app) => {}
                }
                set_connection(&app, |connection| {
                    connection.status = ConnectionStatus::Disconnected;
                });
            }
            Err(Refusal::Banned) => {
                let _ = sign_out(&app, SignOut::Banned);
                return;
            }
            Err(Refusal::Outdated) => {
                return change(&app, |state| {
                    state.blocked = Some(Blocked::Outdated);
                    state.connection = Connection::default();
                    state.activity = Activity::Nothing;
                    upload::prune(state);
                });
            }
            Err(Refusal::Unreachable | Refusal::TokenRefused) => {
                set_connection(&app, |connection| {
                    connection.status = ConnectionStatus::Disconnected;
                    connection.failures += 1;
                });
            }
        }
        tokio::select! {
            () = sleep(delay) => {}
            () = wait_until(&app, |state| {
                state.connection.status == ConnectionStatus::Connecting
            }) => {}
        }
        delay = (delay * 2).min(LONGEST_DELAY);
    }
}

async fn open(app: &AppHandle) -> Result<Socket, Refusal> {
    let used = tokens(app).map_err(|_| Refusal::Unreachable)?;
    let first = log_in(&used.access_token).await;
    if !matches!(first, Err(Refusal::TokenRefused)) {
        return first;
    }
    let renewed = token::renew(app, used).await.and_then(|()| tokens(app));
    let tokens = renewed.map_err(|_| Refusal::Unreachable)?;
    log_in(&tokens.access_token).await
}

async fn log_in(token: &str) -> Result<Socket, Refusal> {
    let url = socket_url();
    let connected = timeout(CONNECT_LIMIT, connect_async(url)).await;
    let mut socket = match connected {
        Ok(Ok((socket, _))) => socket,
        Ok(Err(e)) => {
            warn!("not connected: {e}");
            return Err(Refusal::Unreachable);
        }
        Err(_) => {
            warn!("not connected after {CONNECT_LIMIT:?}");
            return Err(Refusal::Unreachable);
        }
    };
    let answer = timeout(AUTH_LIMIT, authenticate(&mut socket, token)).await;
    match answer.unwrap_or(Err(Refusal::Unreachable)) {
        Ok(protocol_version) => {
            info!("connected, the back speaks protocol {protocol_version}");
            Ok(socket)
        }
        Err(refusal) => {
            warn!("login on the socket refused: {refusal:?}");
            Err(refusal)
        }
    }
}

async fn authenticate(socket: &mut Socket, token: &str) -> Result<u32, Refusal> {
    let hello = ClientMessage::auth(token).to_json();
    let sent = socket.send(Message::Text(hello.into())).await;
    sent.map_err(|_| Refusal::Unreachable)?;
    while let Some(Ok(message)) = socket.next().await {
        match message {
            Message::Text(text) => {
                if let Ok(ServerMessage::AuthOk { protocol_version }) = ServerMessage::parse(&text)
                {
                    return Ok(protocol_version);
                }
            }
            Message::Close(frame) => {
                return Err(match frame.map(|frame| u16::from(frame.code)) {
                    Some(TOKEN_REFUSED) => Refusal::TokenRefused,
                    Some(ACCOUNT_BANNED) => Refusal::Banned,
                    Some(APP_OUTDATED) => Refusal::Outdated,
                    _ => Refusal::Unreachable,
                });
            }
            _ => {}
        }
    }
    Err(Refusal::Unreachable)
}

async fn listen(app: &AppHandle, mut socket: Socket) {
    let server = app.state::<Server>();
    let mut changes = changes(app);
    let mut sent = None;
    let reading = read_current(app);
    let silence = sleep(SILENCE_LIMIT);
    tokio::pin!(reading, silence);
    let mut is_reading = true;
    loop {
        let live = live_training(app);
        if live != sent {
            if let Some(payload) = live.clone() {
                let frame = ClientMessage::TrainingState { payload }.to_json();
                let written = socket.send(Message::Text(frame.into()));
                if !matches!(timeout(WRITE_LIMIT, written).await, Ok(Ok(()))) {
                    warn!("training state not sent, reconnecting");
                    return;
                }
            }
            sent = live;
        }
        tokio::select! {
            _ = changes.changed() => {}
            () = server.read_again.notified() => {
                reading.set(read_current(app));
                is_reading = true;
            }
            () = &mut silence => {
                warn!("nothing received for {SILENCE_LIMIT:?}, reconnecting");
                return;
            }
            () = &mut reading, if is_reading => is_reading = false,
            message = socket.next() => {
                silence.as_mut().reset(Instant::now() + SILENCE_LIMIT);
                match message {
                    Some(Ok(Message::Text(text))) => {
                        if handle(app, &text) && is_reading {
                            reading.set(read_current(app));
                        }
                    }
                    Some(Ok(Message::Close(frame))) => {
                        let code = frame.map(|frame| u16::from(frame.code));
                        info!("closed by the back, code {code:?}");
                        return;
                    }
                    Some(Ok(_)) => {}
                    Some(Err(e)) => {
                        warn!("connection lost: {e}");
                        return;
                    }
                    None => return,
                }
            }
        }
    }
}

fn live_training(app: &AppHandle) -> Option<LiveTraining> {
    read(app, |state| match &state.activity {
        Activity::Training(training) => Some(training.live()),
        _ => None,
    })
}

fn finish_recordings(app: &AppHandle) {
    let runtime = tauri::async_runtime::handle();
    let recordings = replay::finish_recordings(app.clone());
    change(app, |state| {
        if let Some(account) = &mut state.account {
            while account.tasks.try_join_next().is_some() {}
            account.tasks.spawn_on(recordings, runtime.inner());
        }
    });
}

fn handle(app: &AppHandle, text: &str) -> bool {
    let message = match ServerMessage::parse(text) {
        Ok(message) => message,
        Err(e) => {
            warn!("unreadable message: {e}");
            return false;
        }
    };
    match message {
        ServerMessage::LobbySetup(lobby) => {
            info!("lobby_setup {}", lobby.lobby_id);
            race::enter(app, *lobby);
        }
        ServerMessage::LobbyStart(start) => {
            info!("lobby_start, race at {}", start.starts_at_ms());
            race::started(app, start);
        }
        ServerMessage::LobbyClosed { lobby_id, reason } => {
            info!("lobby_closed {lobby_id}: {reason:?}");
            race::closed(app, &lobby_id, reason);
        }
        ServerMessage::PlayerResult(result) => {
            info!("player_result: {:?}", result.player_status);
            let racing = read(app, |state| match &state.activity {
                Activity::Race(race) => Some(race.lobby.lobby_id.clone()),
                _ => None,
            });
            if let Some(lobby_id) = racing {
                race::show_result(app, &lobby_id, result);
            }
        }
        ServerMessage::TrainingSetup(setup) => {
            info!("training_setup {}", setup.session_id);
            training::enter(app, setup);
        }
        ServerMessage::TrainingClosed { session_id } => {
            info!("training_closed {session_id}");
            training::closed(app, &session_id);
        }
        ServerMessage::AuthOk { .. } | ServerMessage::Ping | ServerMessage::Unknown => {
            return false;
        }
    }
    true
}

async fn read_current(app: &AppHandle) {
    let read_lobby = async {
        if let Ok(lobby) = retry(|| lobby::read_current(app)).await {
            follow_lobby(app, lobby);
            finish_recordings(app);
        }
    };
    let read_training = async {
        if let Ok(setup) = retry(|| send::read_current(app)).await {
            follow_training(app, setup);
        }
    };
    tokio::join!(read_lobby, read_training);
}

fn follow_lobby(app: &AppHandle, lobby: Option<Lobby>) {
    let lobby_id = lobby.as_ref().map(|lobby| &lobby.lobby_id);
    info!("current lobby {lobby_id:?}");
    if let Some(lobby) = lobby {
        return race::enter(app, lobby);
    }
    let left = read(app, |state| match &state.activity {
        Activity::Race(race) if race.finish_ms.is_none() => Some(race.lobby.lobby_id.clone()),
        _ => None,
    });
    if let Some(lobby_id) = left {
        race::closed(app, &lobby_id, None);
    }
}

fn follow_training(app: &AppHandle, setup: Option<TrainingSetup>) {
    let session_id = setup.as_ref().map(|setup| &setup.session_id);
    info!("current training {session_id:?}");
    if let Some(setup) = setup {
        return training::enter(app, setup);
    }
    if let Some(live) = live_training(app) {
        training::closed(app, &live.session_id);
    }
}
