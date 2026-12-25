use std::future::Future;
use std::time::Duration;

use reqwest::{Client, Method, RequestBuilder, Response, StatusCode};
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::account::{token, Tokens};
use crate::config::BACKEND_URL;
use crate::logging::warn;
use crate::state::read;

pub const FIRST_DELAY: Duration = Duration::from_secs(1);
pub const LONGEST_DELAY: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    AccountBanned,
    LobbyNotFound,
    LobbyNotInProgress,
    PlayerAlreadyDone,
    PlayerNotInLobby,
    RaceHistoryNotFound,
    RaceNotStarted,
    StreamNotReady,
    UploadNotEligible,
    UploadQuotaInsufficient,
    UploadTicketInvalid,
    UploadVideoNotFound,
    YoutubeQuotaExhausted,
    YoutubeUploadDisabled,
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    Unreachable,
    Refused { status: StatusCode, code: ErrorCode },
    Unreadable,
}

impl ApiError {
    pub fn code(&self) -> Option<ErrorCode> {
        match self {
            ApiError::Refused { code, .. } => Some(*code),
            _ => None,
        }
    }

    pub fn is_temporary(&self) -> bool {
        match self {
            ApiError::Unreachable => true,
            ApiError::Unreadable => false,
            ApiError::Refused { status, code } => match code {
                ErrorCode::UploadQuotaInsufficient | ErrorCode::YoutubeQuotaExhausted => false,
                ErrorCode::RaceNotStarted => true,
                _ => status.is_server_error() || *status == StatusCode::TOO_MANY_REQUESTS,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyAction {
    AutosplitStatus,
    Counter,
    Finish,
    Forfeit,
    RequestUploadTicket,
    RunStarted,
    Split,
    StreamReady,
    StreamStopped,
    VodComplete,
}

impl LobbyAction {
    pub fn path(self, lobby_id: &str) -> String {
        let action = match self {
            Self::AutosplitStatus => "autosplit-status",
            Self::Counter => "counter",
            Self::Finish => "finish",
            Self::Forfeit => "forfeit",
            Self::RequestUploadTicket => "request-upload-ticket",
            Self::RunStarted => "run-started",
            Self::Split => "split",
            Self::StreamReady => "stream-ready",
            Self::StreamStopped => "stream-stopped",
            Self::VodComplete => "vod-complete",
        };
        format!("/api/v1/lobbies/{lobby_id}/{action}")
    }
}

#[derive(Deserialize)]
struct Success<T> {
    data: T,
}

#[derive(Deserialize)]
struct Failure {
    error_code: ErrorCode,
}

pub struct Server {
    pub renewing: tokio::sync::Mutex<()>,
    pub read_again: tokio::sync::Notify,
    http: Client,
}

impl Server {
    pub fn new() -> Self {
        let http = Client::builder()
            .http1_only()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(10))
            .build()
            .expect("the HTTP client cannot be built");
        Self {
            renewing: tokio::sync::Mutex::new(()),
            read_again: tokio::sync::Notify::new(),
            http,
        }
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.http.request(method, format!("{BACKEND_URL}{path}"))
    }
}

pub async fn call<R: DeserializeOwned>(
    app: &AppHandle,
    method: Method,
    path: &str,
    body: Option<&impl Serialize>,
) -> Result<R, ApiError> {
    let result = async {
        let request = app.state::<Server>().request(method.clone(), path);
        parse(send_signed_in(app, with_body(request, body)).await?).await
    };
    result
        .await
        .inspect_err(|e| warn!("{method} {path}: {e:?}"))
}

pub async fn call_signed_out<R: DeserializeOwned>(
    app: &AppHandle,
    method: Method,
    path: &str,
    body: Option<&impl Serialize>,
) -> Result<R, ApiError> {
    let result = async {
        let request = app.state::<Server>().request(method.clone(), path);
        parse(send(with_body(request, body)).await?).await
    };
    result
        .await
        .inspect_err(|e| warn!("{method} {path}: {e:?}"))
}

pub async fn download(app: &AppHandle, path: &str) -> Result<Vec<u8>, ApiError> {
    let result = async {
        let request = app.state::<Server>().request(Method::GET, path);
        let response = send_signed_in(app, request).await?;
        if !response.status().is_success() {
            return Err(refusal(response).await);
        }
        read_body(response).await
    };
    result.await.inspect_err(|e| warn!("GET {path}: {e:?}"))
}

pub async fn retry<T, F: Future<Output = Result<T, ApiError>>>(
    mut attempt: impl FnMut() -> F,
) -> Result<T, ApiError> {
    let mut delay = FIRST_DELAY;
    loop {
        match attempt().await {
            Err(e) if e.is_temporary() => {
                tokio::time::sleep(delay).await;
                delay = (delay * 2).min(LONGEST_DELAY);
            }
            result => return result,
        }
    }
}

fn with_body(request: RequestBuilder, body: Option<&impl Serialize>) -> RequestBuilder {
    match body {
        Some(body) => request.json(body),
        None => request,
    }
}

async fn send(request: RequestBuilder) -> Result<Response, ApiError> {
    request.send().await.map_err(|_| ApiError::Unreachable)
}

async fn send_signed_in(app: &AppHandle, request: RequestBuilder) -> Result<Response, ApiError> {
    let used = tokens(app)?;
    let again = request.try_clone().ok_or(ApiError::Unreadable)?;
    let response = send(request.bearer_auth(&used.access_token)).await?;
    if response.status() != StatusCode::UNAUTHORIZED {
        return Ok(response);
    }
    token::renew(app, used).await?;
    let response = send(again.bearer_auth(tokens(app)?.access_token)).await?;
    if response.status() == StatusCode::UNAUTHORIZED {
        return Err(ApiError::Unreachable);
    }
    Ok(response)
}

pub fn tokens(app: &AppHandle) -> Result<Tokens, ApiError> {
    read(app, |state| {
        state.account.as_ref().map(|account| account.tokens.clone())
    })
    .ok_or(ApiError::Unreachable)
}

async fn read_body(response: Response) -> Result<Vec<u8>, ApiError> {
    let bytes = response.bytes().await;
    bytes.map(Into::into).map_err(|_| ApiError::Unreachable)
}

async fn refusal(response: Response) -> ApiError {
    let status = response.status();
    let Ok(bytes) = read_body(response).await else {
        return ApiError::Unreachable;
    };
    match serde_json::from_slice::<Failure>(&bytes) {
        Ok(failure) => ApiError::Refused {
            status,
            code: failure.error_code,
        },
        Err(_) => ApiError::Unreachable,
    }
}

async fn parse<R: DeserializeOwned>(response: Response) -> Result<R, ApiError> {
    if !response.status().is_success() {
        return Err(refusal(response).await);
    }
    let bytes = read_body(response).await?;
    serde_json::from_slice::<Success<R>>(&bytes)
        .map(|success| success.data)
        .map_err(|_| match serde_json::from_slice::<IgnoredAny>(&bytes) {
            Ok(_) => ApiError::Unreadable,
            Err(_) => ApiError::Unreachable,
        })
}
