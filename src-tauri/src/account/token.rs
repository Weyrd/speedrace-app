use reqwest::Method;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::{save, sign_out, GrantType, SignOut, Tokens};
use crate::logging::info;
use crate::server::http::{call_signed_out, ApiError, ErrorCode, Server};
use crate::state::{change, read};

#[derive(Serialize)]
struct DesktopRefreshRequest<'a> {
    grant_type: GrantType,
    refresh_token: &'a str,
}

pub async fn renew(app: &AppHandle, refused: Tokens) -> Result<(), ApiError> {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let server = app.state::<Server>();
        let _turn = server.renewing.lock().await;
        if !is_current(&app, &refused) {
            return Ok(());
        }
        let body = DesktopRefreshRequest {
            grant_type: GrantType::RefreshToken,
            refresh_token: &refused.refresh_token,
        };
        let path = "/api/v1/auth/desktop/refresh";
        let answer: Result<Tokens, ApiError> =
            call_signed_out(&app, Method::POST, path, Some(&body)).await;
        if !is_current(&app, &refused) {
            return Err(ApiError::Unreachable);
        }
        match answer {
            Ok(tokens) => {
                change(&app, |state| {
                    if let Some(account) = &mut state.account {
                        if account.tokens == refused {
                            account.tokens = tokens;
                        }
                    }
                });
                save(&app);
                info!("token renewed");
                Ok(())
            }
            Err(e) => {
                match e.code() {
                    Some(ErrorCode::AccountBanned) => {
                        let _ = sign_out(&app, SignOut::Banned);
                    }
                    Some(_) if !e.is_temporary() => {
                        let _ = sign_out(&app, SignOut::Refused);
                    }
                    _ => {}
                }
                Err(e)
            }
        }
    })
    .await
    .unwrap_or(Err(ApiError::Unreachable))
}

fn is_current(app: &AppHandle, tokens: &Tokens) -> bool {
    read(app, |state| {
        let account = state.account.as_ref();
        account.is_some_and(|account| account.tokens == *tokens)
    })
}
