pub mod cookies;
pub mod discover;
pub mod verify;

pub use cookies::{build_cookie_header, load_cookies, SessionCookies};
pub use discover::{discover_sources, discover_sources_in, BrowserKind, SessionSource};
pub use verify::{
    check_cookie_header, check_source, resolve_account_handle, verify_session, VerifiedSession,
};

use crate::tiktok::client::ApiError;
use crate::tiktok::models::LiveStatus;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceStatus {
    Checking,
    Verified {
        live_status: LiveStatus,
        last_room_id: Option<String>,
    },
    NotLoggedIn,
    Expired,
    Error(String),
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SessionError {
    #[error("no TikTok cookies found in this profile")]
    NoCookies,
    #[error("cookie extraction failed: {0}")]
    Extraction(String),
}

#[derive(Debug, Error, PartialEq)]
pub enum VerifyError {
    #[error(transparent)]
    Api(#[from] ApiError),
    #[error(transparent)]
    Session(#[from] SessionError),
}
