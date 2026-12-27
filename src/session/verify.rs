use crate::session::cookies::{load_cookies, SessionCookies};
use crate::session::discover::SessionSource;
use crate::session::{SessionError, SourceStatus, VerifyError};
use crate::tiktok::client::{ApiError, TikTokClient};
use crate::tiktok::models::LiveStatus;
use reqwest::Client;
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedSession {
    pub source: SessionSource,
    pub cookies: SessionCookies,
    pub live_status: LiveStatus,
    pub last_room_id: Option<String>,
    pub account_handle: Option<String>,
}

pub async fn check_cookie_header(client: &TikTokClient, cookie_header: &str) -> SourceStatus {
    match client.create_info(cookie_header).await {
        Ok(info) => SourceStatus::Verified {
            live_status: info.live_status,
            last_room_id: info.last_room_id,
        },
        Err(ApiError::SessionExpired { .. }) => SourceStatus::Expired,
        Err(error) => SourceStatus::Error(error.to_string()),
    }
}

pub async fn check_source(client: &TikTokClient, source: &SessionSource) -> SourceStatus {
    match load_cookies(source).await {
        Ok(cookies) => check_cookie_header(client, &cookies.header).await,
        Err(SessionError::NoCookies) => SourceStatus::NotLoggedIn,
        Err(SessionError::Extraction(message)) => SourceStatus::Error(message),
    }
}

pub async fn resolve_account_handle(cookie_header: &str, base: &str) -> Option<String> {
    let client = Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .ok()?;
    let url = format!(
        "{}/passport/web/account/info/?aid=1988",
        base.trim_end_matches('/')
    );
    let response = client
        .get(url)
        .header("cookie", cookie_header)
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let value: Value = response.json().await.ok()?;
    for pointer in ["/data/user/unique_id", "/data/unique_id", "/data/uniqueId"] {
        if let Some(raw) = value.pointer(pointer).and_then(Value::as_str) {
            let handle = raw.trim().trim_start_matches('@');
            if !handle.is_empty() {
                return Some(handle.to_string());
            }
        }
    }
    None
}

pub async fn verify_session(
    client: &TikTokClient,
    source: SessionSource,
) -> Result<VerifiedSession, VerifyError> {
    let cookies = load_cookies(&source).await?;
    let info = client.create_info(&cookies.header).await?;
    let account_handle = resolve_account_handle(&cookies.header, "https://www.tiktok.com").await;
    Ok(VerifiedSession {
        source,
        cookies,
        live_status: info.live_status,
        last_room_id: info.last_room_id,
        account_handle,
    })
}
