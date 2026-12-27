use crate::tiktok::models::{
    create_room_form, CreateRoomRequest, RoomInfo, RoomResult, TopicCatalog,
};
use crate::tiktok::parse::{
    parse_create_info, parse_room_create_response, parse_topic_catalog, ParseError,
};
use reqwest::{Client, StatusCode};
use serde_json::Value;
use std::time::Duration;
use thiserror::Error;

pub const ROOM_API_BASE: &str = "https://webcast.tiktok.com/webcast/room";
pub const ROOM_API_QUERY: &str =
    "aid=8311&device_platform=web_pc&app_language=en-US&webcast_language=en-US&version_code=180800";
const ORIGIN: &str = "https://livecenter.tiktok.com";
const REFERER: &str = "https://livecenter.tiktok.com/";

#[derive(Debug, Error, PartialEq)]
pub enum ApiError {
    #[error("session expired or not logged in ({code})")]
    SessionExpired { code: i64 },
    #[error("TikTok API error {code}: {message}")]
    Api { code: i64, message: String },
    #[error("rate limited: {message}")]
    RateLimited {
        retry_after: Option<u64>,
        message: String,
    },
    #[error("unexpected HTTP status {status}")]
    Http { status: u16 },
    #[error("request timed out")]
    Timeout,
    #[error("network error: {0}")]
    Network(String),
    #[error("invalid response: {0}")]
    InvalidResponse(String),
}

pub fn map_status_code(code: i64, message: String) -> ApiError {
    match code {
        2000 | 20003 => ApiError::SessionExpired { code },
        _ => ApiError::Api { code, message },
    }
}

fn map_parse_error(error: ParseError) -> ApiError {
    match error {
        ParseError::UnexpectedStatus { code, message } => map_status_code(code, message),
        other => ApiError::InvalidResponse(other.to_string()),
    }
}

fn message_from_value(value: &Value) -> Option<String> {
    for pointer in ["/status_msg", "/message", "/data/message"] {
        if let Some(text) = value.pointer(pointer).and_then(Value::as_str) {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn message_from_body(body: &str) -> String {
    if let Ok(value) = serde_json::from_str::<Value>(body) {
        if let Some(message) = message_from_value(&value) {
            return message;
        }
    }
    body.trim().chars().take(200).collect()
}

fn is_timeout(error: &reqwest::Error) -> bool {
    error.is_timeout()
}

#[derive(Debug, Clone)]
pub struct TikTokClient {
    http: Client,
    base: String,
}

impl Default for TikTokClient {
    fn default() -> Self {
        Self::new()
    }
}

impl TikTokClient {
    pub fn new() -> Self {
        Self::with_base_and_timeout(ROOM_API_BASE.to_string(), Duration::from_secs(20))
    }

    pub fn with_base(base: impl Into<String>) -> Self {
        Self::with_base_and_timeout(base.into(), Duration::from_secs(20))
    }

    pub fn with_base_and_timeout(base: impl Into<String>, timeout: Duration) -> Self {
        let http = Client::builder()
            .timeout(timeout)
            .build()
            .expect("reqwest client should build with static TLS configuration");
        Self {
            http,
            base: base.into(),
        }
    }

    fn endpoint(&self, name: &str) -> String {
        format!(
            "{}/{}/?{}",
            self.base.trim_end_matches('/'),
            name,
            ROOM_API_QUERY
        )
    }

    async fn post_form(
        &self,
        cookie_header: &str,
        endpoint: &str,
        form: &[(&str, String)],
    ) -> Result<String, ApiError> {
        let response = self
            .http
            .post(self.endpoint(endpoint))
            .header("origin", ORIGIN)
            .header("referer", REFERER)
            .header("cookie", cookie_header)
            .form(form)
            .send()
            .await
            .map_err(|error| {
                if is_timeout(&error) {
                    ApiError::Timeout
                } else {
                    ApiError::Network(error.to_string())
                }
            })?;

        let status = response.status();
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse::<u64>().ok());
        let body = response.text().await.map_err(|error| {
            if is_timeout(&error) {
                ApiError::Timeout
            } else {
                ApiError::Network(error.to_string())
            }
        })?;

        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(ApiError::RateLimited {
                retry_after,
                message: message_from_body(&body),
            });
        }
        if !status.is_success() {
            return Err(ApiError::Http {
                status: status.as_u16(),
            });
        }
        Ok(body)
    }

    pub async fn create_info(&self, cookie_header: &str) -> Result<RoomInfo, ApiError> {
        let body = self.post_form(cookie_header, "create_info", &[]).await?;
        parse_create_info(&body).map_err(map_parse_error)
    }

    pub async fn hashtag_list(&self, cookie_header: &str) -> Result<TopicCatalog, ApiError> {
        let body = self.post_form(cookie_header, "hashtag/list", &[]).await?;
        parse_topic_catalog(&body).map_err(map_parse_error)
    }

    pub async fn create_room(
        &self,
        cookie_header: &str,
        request: &CreateRoomRequest,
    ) -> Result<RoomResult, ApiError> {
        let form = create_room_form(request);
        let body = self.post_form(cookie_header, "create", &form).await?;
        parse_room_create_response(&body, request).map_err(map_parse_error)
    }

    pub async fn finish_abnormal(
        &self,
        cookie_header: &str,
        room_id: &str,
    ) -> Result<(), ApiError> {
        let form = vec![("room_id", room_id.to_string())];
        let body = self
            .post_form(cookie_header, "finish_abnormal", &form)
            .await?;
        let value: Value = serde_json::from_str(&body)
            .map_err(|_| ApiError::InvalidResponse("invalid JSON".into()))?;
        let code = value
            .get("status_code")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        if code != 0 {
            let message = message_from_value(&value).unwrap_or_default();
            return Err(map_status_code(code, message));
        }
        Ok(())
    }
}
