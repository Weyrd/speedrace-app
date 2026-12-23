use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};
use reqwest::{Response, StatusCode};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::auth::token_store::TokenStore;
use crate::config;
use crate::logging::{mlog, LogCat};
use std::time::Duration;
use tauri::AppHandle;

#[derive(Debug, Deserialize)]
pub struct ApiResponse<T> {
    pub data: T,
}

#[derive(Debug, Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ApiErrorCode {
    UploadNotEligible,
    UploadQuotaInsufficient,
    UploadVideoMismatch,
    UploadVideoNotFound,
    UploadTicketInvalid,
    RaceHistoryNotFound,
    LobbyNotFound,
    PlayerNotInLobby,
    RaceNotStarted,
    StreamNotReady,
    TokenExpired,
    TooManyAttempts,
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
pub struct ApiError {
    pub error_code: ApiErrorCode,
}

pub enum PostOutcome<R> {
    Ok(R),
    Rejected(ApiErrorCode),
    Transient,
}

impl<R> PostOutcome<R> {
    fn map<U>(self, f: impl FnOnce(R) -> U) -> PostOutcome<U> {
        match self {
            PostOutcome::Ok(v) => PostOutcome::Ok(f(v)),
            PostOutcome::Rejected(code) => PostOutcome::Rejected(code),
            PostOutcome::Transient => PostOutcome::Transient,
        }
    }
}

pub fn is_retryable(status: StatusCode, code: ApiErrorCode) -> bool {
    status.is_server_error()
        || status == StatusCode::UNAUTHORIZED
        || status == StatusCode::TOO_MANY_REQUESTS
        || code == ApiErrorCode::RaceNotStarted
}

async fn error_code(resp: Response) -> ApiErrorCode {
    resp.json::<ApiError>()
        .await
        .map(|e| e.error_code)
        .unwrap_or(ApiErrorCode::Other)
}

async fn send_check(req: reqwest::RequestBuilder, log_tag: &str) -> Option<Response> {
    let resp = req
        .send()
        .await
        .map_err(|e| mlog!(LogCat::Api, "[{log_tag}] fetch error: {e}"))
        .ok()?;
    if resp.status() == StatusCode::NOT_FOUND {
        return None;
    }
    if !resp.status().is_success() {
        mlog!(
            LogCat::Api,
            "[{log_tag}] unexpected status: {}",
            resp.status()
        );
        return None;
    }
    Some(resp)
}

async fn send_outcome<B: Serialize>(
    app: &AppHandle,
    path: &str,
    body: Option<&B>,
    log_tag: &str,
) -> PostOutcome<Response> {
    let Some(authed) = ApiClient::new(app).authenticated() else {
        return PostOutcome::Transient;
    };
    let req = authed.post(path);
    let req = match body {
        Some(b) => req.json(b),
        None => req,
    };
    let resp = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            mlog!(LogCat::Api, "[{log_tag}] post error: {e}");
            return PostOutcome::Transient;
        }
    };
    let status = resp.status();
    if status.is_success() {
        return PostOutcome::Ok(resp);
    }
    let code = error_code(resp).await;
    if is_retryable(status, code) {
        mlog!(LogCat::Api, "[{log_tag}] retryable: {status} {code:?}");
        PostOutcome::Transient
    } else {
        mlog!(LogCat::Api, "[{log_tag}] rejected: {status} {code:?}");
        PostOutcome::Rejected(code)
    }
}

async fn parse_json<T: DeserializeOwned>(resp: Response, log_tag: &str) -> Option<T> {
    resp.json::<ApiResponse<T>>()
        .await
        .map_err(|e| mlog!(LogCat::Api, "[{log_tag}] parse error: {e}"))
        .ok()
        .map(|b| b.data)
}

pub async fn authed_get_json<T: DeserializeOwned>(
    app: &AppHandle,
    path: &str,
    log_tag: &str,
) -> Option<T> {
    let resp = send_check(ApiClient::new(app).authenticated()?.get(path), log_tag).await?;
    parse_json(resp, log_tag).await
}

pub async fn authed_post_void(app: &AppHandle, path: &str, log_tag: &str) -> Option<()> {
    send_check(ApiClient::new(app).authenticated()?.post(path), log_tag)
        .await
        .map(|_| ())
}

pub async fn authed_post_returning<R: DeserializeOwned>(
    app: &AppHandle,
    path: &str,
    log_tag: &str,
) -> Option<R> {
    let resp = send_check(ApiClient::new(app).authenticated()?.post(path), log_tag).await?;
    parse_json(resp, log_tag).await
}

pub async fn authed_post_body_void<B: Serialize>(
    app: &AppHandle,
    path: &str,
    body: &B,
    log_tag: &str,
) -> Option<()> {
    send_check(
        ApiClient::new(app).authenticated()?.post(path).json(body),
        log_tag,
    )
    .await
    .map(|_| ())
}

pub async fn authed_post_body_void_outcome<B: Serialize>(
    app: &AppHandle,
    path: &str,
    body: &B,
    log_tag: &str,
) -> PostOutcome<()> {
    send_outcome(app, path, Some(body), log_tag)
        .await
        .map(|_| ())
}

pub async fn authed_post_void_outcome(
    app: &AppHandle,
    path: &str,
    log_tag: &str,
) -> PostOutcome<()> {
    send_outcome::<()>(app, path, None, log_tag)
        .await
        .map(|_| ())
}

pub async fn authed_post_json_outcome<R: DeserializeOwned>(
    app: &AppHandle,
    path: &str,
    log_tag: &str,
) -> PostOutcome<R> {
    parse_outcome(send_outcome::<()>(app, path, None, log_tag).await, log_tag).await
}

pub async fn authed_post_body_json_outcome<B: Serialize, R: DeserializeOwned>(
    app: &AppHandle,
    path: &str,
    body: &B,
    log_tag: &str,
) -> PostOutcome<R> {
    parse_outcome(send_outcome(app, path, Some(body), log_tag).await, log_tag).await
}

async fn parse_outcome<R: DeserializeOwned>(
    outcome: PostOutcome<Response>,
    log_tag: &str,
) -> PostOutcome<R> {
    match outcome {
        PostOutcome::Ok(resp) => match parse_json(resp, log_tag).await {
            Some(data) => PostOutcome::Ok(data),
            None => PostOutcome::Transient,
        },
        PostOutcome::Rejected(code) => PostOutcome::Rejected(code),
        PostOutcome::Transient => PostOutcome::Transient,
    }
}

static HTTP: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();

pub fn shared_http() -> reqwest::Client {
    HTTP.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(config::HTTP_CONNECT_TIMEOUT_SECS))
            .timeout(Duration::from_secs(config::HTTP_TIMEOUT_SECS))
            .build()
            .unwrap_or_default()
    })
    .clone()
}

pub struct ApiClient {
    http: reqwest::Client,
    app: AppHandle,
}

impl ApiClient {
    pub fn new(app: &AppHandle) -> Self {
        Self {
            http: shared_http(),
            app: app.clone(),
        }
    }

    pub fn authenticated(&self) -> Option<AuthenticatedClient> {
        let token = TokenStore::new(self.app.clone()).get_access_token()?;
        Some(AuthenticatedClient {
            http: self.http.clone(),
            token,
        })
    }

    pub fn base_url(path: &str) -> String {
        config::api_url(path)
    }
}

pub struct AuthenticatedClient {
    http: reqwest::Client,
    token: String,
}

impl AuthenticatedClient {
    pub fn get(&self, path: &str) -> reqwest::RequestBuilder {
        self.request(reqwest::Method::GET, path)
    }

    pub fn post(&self, path: &str) -> reqwest::RequestBuilder {
        self.request(reqwest::Method::POST, path)
    }

    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        self.http
            .request(method, ApiClient::base_url(path))
            .headers(self.auth_headers())
    }

    fn auth_headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if let Ok(val) = HeaderValue::from_str(&format!("Bearer {}", self.token)) {
            headers.insert(AUTHORIZATION, val);
        }
        headers
    }
}
