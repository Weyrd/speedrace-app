use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::Rng;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;
use url::Url;

use super::{save, sign_in, GrantType, SavedAccount, Tokens, User};
use crate::config::{login_redirect, BACKEND_URL, CLIENT_ID};
use crate::logging::{info, warn};
use crate::server::http::{call_signed_out, ApiError};
use crate::state::{change, read, State};

pub struct Login {
    pub verifier: String,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum ResponseType {
    Code,
}

#[derive(Serialize)]
enum PkceMethod {
    S256,
}

#[derive(Serialize)]
struct DesktopAuthorizeRequest {
    client_id: &'static str,
    redirect_uri: String,
    response_type: ResponseType,
    code_challenge: String,
    code_challenge_method: PkceMethod,
}

#[derive(Default, Deserialize)]
struct LoginLink {
    code: Option<String>,
}

#[derive(Serialize)]
struct TokenExchangeRequest<'a> {
    auth_code: &'a str,
    client_id: &'static str,
    redirect_uri: String,
    grant_type: GrantType,
    code_verifier: &'a str,
}

#[derive(Deserialize)]
struct LoginAnswer {
    #[serde(flatten)]
    tokens: Tokens,
    user: User,
}

pub fn open(app: &AppHandle) -> Result<(), String> {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    let verifier = URL_SAFE_NO_PAD.encode(bytes);
    let page = login_page(&verifier)?;
    app.opener()
        .open_url(page, None::<&str>)
        .map_err(|e| e.to_string())?;
    info!("login page opened");
    change(app, |state| state.login = Some(Login { verifier }));
    Ok(())
}

fn login_page(verifier: &str) -> Result<Url, String> {
    let request = DesktopAuthorizeRequest {
        client_id: CLIENT_ID,
        redirect_uri: login_redirect(),
        response_type: ResponseType::Code,
        code_challenge: URL_SAFE_NO_PAD.encode(Sha256::digest(verifier)),
        code_challenge_method: PkceMethod::S256,
    };
    let query = serde_urlencoded::to_string(request).map_err(|e| e.to_string())?;
    let page = format!("{BACKEND_URL}/auth/desktop?{query}");
    Url::parse(&page).map_err(|e| e.to_string())
}

pub async fn finish(app: AppHandle, link: Url) {
    if !link.as_str().starts_with(&login_redirect()) {
        return;
    }
    let Some(verifier) = read(&app, verifier) else {
        warn!("login link ignored, no login was opened here");
        return;
    };
    let query = link.query().unwrap_or_default();
    let link: LoginLink = serde_urlencoded::from_str(query).unwrap_or_default();
    let answer = match link.code {
        Some(code) => exchange(&app, &code, &verifier).await,
        None => {
            warn!("login link without a code");
            None
        }
    };
    match answer {
        Some(LoginAnswer { tokens, user }) => {
            sign_in(&app, SavedAccount { tokens, user });
            save(&app);
        }
        None => change(&app, |state| {
            if self::verifier(state) == Some(verifier) {
                state.login = None;
            }
        }),
    }
}

fn verifier(state: &State) -> Option<String> {
    Some(state.login.as_ref()?.verifier.clone())
}

async fn exchange(app: &AppHandle, code: &str, verifier: &str) -> Option<LoginAnswer> {
    let body = TokenExchangeRequest {
        auth_code: code,
        client_id: CLIENT_ID,
        redirect_uri: login_redirect(),
        grant_type: GrantType::AuthorizationCode,
        code_verifier: verifier,
    };
    let answer: Result<LoginAnswer, ApiError> =
        call_signed_out(app, Method::POST, "/api/v1/auth/token", Some(&body)).await;
    answer.ok()
}
