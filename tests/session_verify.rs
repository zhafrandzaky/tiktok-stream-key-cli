use std::path::PathBuf;
use tiktok_stream_key_cli::session::discover::{BrowserKind, SessionSource};
use tiktok_stream_key_cli::session::verify::{
    check_cookie_header, check_source, resolve_account_handle,
};
use tiktok_stream_key_cli::session::SourceStatus;
use tiktok_stream_key_cli::tiktok::client::TikTokClient;
use tiktok_stream_key_cli::tiktok::models::LiveStatus;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn base_for(server: &MockServer) -> String {
    format!("{}/webcast/room", server.uri())
}

fn fake_source(cookie_db: PathBuf) -> SessionSource {
    SessionSource {
        id: "firefox:test".into(),
        browser: BrowserKind::Firefox,
        profile_name: "test".into(),
        profile_dir: cookie_db.parent().unwrap().to_path_buf(),
        cookie_db,
    }
}

#[tokio::test]
async fn check_cookie_header_maps_session_expired() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/webcast/room/create_info/"))
        .and(header("cookie", "sessionid=expired"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(r#"{"status_code":2000,"data":{"message":"User doesn't login"}}"#),
        )
        .mount(&server)
        .await;
    let client = TikTokClient::with_base(base_for(&server));
    let status = check_cookie_header(&client, "sessionid=expired").await;
    assert_eq!(status, SourceStatus::Expired);
}

#[tokio::test]
async fn check_cookie_header_maps_verified_status() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/webcast/room/create_info/"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"status_code":0,"data":{"live_status":1,"last_room_id_str":"7724"}}"#,
        ))
        .mount(&server)
        .await;
    let client = TikTokClient::with_base(base_for(&server));
    let status = check_cookie_header(&client, "sessionid=ok").await;
    assert_eq!(
        status,
        SourceStatus::Verified {
            live_status: LiveStatus::Live,
            last_room_id: Some("7724".into())
        }
    );
}

#[tokio::test]
async fn check_source_missing_db_is_not_logged_in_or_error() {
    let server = MockServer::start().await;
    let client = TikTokClient::with_base(base_for(&server));
    let source = fake_source(PathBuf::from("/nonexistent/tiktok-test/cookies.sqlite"));
    let status = check_source(&client, &source).await;
    assert!(matches!(
        status,
        SourceStatus::NotLoggedIn | SourceStatus::Error(_)
    ));
}

#[tokio::test]
async fn handle_parsed_when_present() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/passport/web/account/info/"))
        .and(query_param("aid", "1988"))
        .and(header("cookie", "sessionid=abc"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(r#"{"data":{"user":{"unique_id":"truegod4k"}}}"#),
        )
        .mount(&server)
        .await;
    let handle = resolve_account_handle("sessionid=abc", &server.uri()).await;
    assert_eq!(handle.as_deref(), Some("truegod4k"));
}

#[tokio::test]
async fn identity_failure_returns_none_without_failing() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/passport/web/account/info/"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    let handle = resolve_account_handle("sessionid=abc", &server.uri()).await;
    assert_eq!(handle, None);
    let missing =
        resolve_account_handle("sessionid=abc", &format!("{}/missing", server.uri())).await;
    assert_eq!(missing, None);
}
