use std::time::Duration;
use tiktok_stream_key_cli::tiktok::client::{map_status_code, ApiError, TikTokClient};
use tiktok_stream_key_cli::tiktok::models::{CreateRoomRequest, LiveStatus};
use wiremock::matchers::{body_string_contains, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn catalog_json() -> &'static str {
    r#"{"status_code":0,"data":{"live_studio_hashtag":[{"id":5,"title":"Gaming"},{"id":43,"title":"News & Event"}],"hashtag":[],"game_tag_list":[{"id":106,"full_name":"Mobile Legends: Bang Bang","short_name":"MLBB","hashtag_id":[5]}]}}"#
}

fn room_json() -> &'static str {
    r#"{"status_code":0,"data":{"id_str":"7724","title":"","hashtag":{"id":43,"title":"News & Event"},"age_restricted":{"AgeInterval":4,"restricted":false,"source":0},"game_tag":[],"stream_url":{"rtmp_push_url":"rtmp://push-host/stage/stream-1561840?amun=true&sign=abc","candidate_resolution":["SD1","HD1"],"resolution_name":{"AUTO":"Auto","HD1":"720p"}}}}"#
}

fn base_for(server: &MockServer) -> String {
    format!("{}/webcast/room", server.uri())
}

#[tokio::test]
async fn create_info_sends_headers_and_parses_status() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/webcast/room/create_info/"))
        .and(query_param("aid", "8311"))
        .and(query_param("device_platform", "web_pc"))
        .and(query_param("version_code", "180800"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"status_code":0,"data":{"live_status":1,"last_room_id_str":"7724"}}"#,
        ))
        .mount(&server)
        .await;
    let client = TikTokClient::with_base(base_for(&server));
    let info = client
        .create_info("sessionid=abc; sid_tt=def")
        .await
        .unwrap();
    assert_eq!(info.live_status, LiveStatus::Live);
    assert_eq!(info.last_room_id.as_deref(), Some("7724"));

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    let req = &requests[0];
    assert_eq!(
        req.headers.get("origin").unwrap().to_str().unwrap(),
        "https://livecenter.tiktok.com"
    );
    assert_eq!(
        req.headers.get("referer").unwrap().to_str().unwrap(),
        "https://livecenter.tiktok.com/"
    );
    assert_eq!(
        req.headers.get("cookie").unwrap().to_str().unwrap(),
        "sessionid=abc; sid_tt=def"
    );
    assert!(req.body.is_empty());
}

#[tokio::test]
async fn hashtag_list_parses_topic_catalog() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/webcast/room/hashtag/list/"))
        .respond_with(ResponseTemplate::new(200).set_body_string(catalog_json()))
        .mount(&server)
        .await;
    let client = TikTokClient::with_base(base_for(&server));
    let catalog = client.hashtag_list("sessionid=abc").await.unwrap();
    assert_eq!(catalog.studio.len(), 2);
    assert_eq!(catalog.games.len(), 1);
    assert_eq!(catalog.games[0].id, 106);
}

#[tokio::test]
async fn create_room_posts_form_without_studio_only_fields() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/webcast/room/create/"))
        .and(body_string_contains("title=Hello+World"))
        .and(body_string_contains("hashtag_id=43"))
        .and(body_string_contains("age_restricted=4"))
        .respond_with(ResponseTemplate::new(200).set_body_string(room_json()))
        .mount(&server)
        .await;
    let client = TikTokClient::with_base(base_for(&server));
    let request = CreateRoomRequest {
        title: "Hello World".into(),
        hashtag_id: Some(43),
        game_tag_id: None,
        age_restricted_18: true,
    };
    let result = client.create_room("sessionid=abc", &request).await.unwrap();
    assert_eq!(result.room_id, "7724");
    assert_eq!(result.credentials.server_url, "rtmp://push-host/stage");
    assert_eq!(result.applied.topic, crate::models::FieldStatus::Applied);

    let requests = server.received_requests().await.unwrap();
    let body = String::from_utf8_lossy(&requests[0].body);
    assert!(!body.contains("third_party"));
    assert!(!body.contains("use_virtual_stream"));
}

#[tokio::test]
async fn finish_abnormal_posts_room_id() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/webcast/room/finish_abnormal/"))
        .and(body_string_contains("room_id=7724"))
        .respond_with(ResponseTemplate::new(200).set_body_string(r#"{"status_code":0}"#))
        .mount(&server)
        .await;
    let client = TikTokClient::with_base(base_for(&server));
    client
        .finish_abnormal("sessionid=abc", "7724")
        .await
        .unwrap();
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn session_expired_maps_codes_2000_and_20003() {
    assert_eq!(
        map_status_code(2000, "User doesn't login".into()),
        ApiError::SessionExpired { code: 2000 }
    );
    assert_eq!(
        map_status_code(20003, "bad".into()),
        ApiError::SessionExpired { code: 20003 }
    );
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/webcast/room/create_info/"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(r#"{"status_code":2000,"data":{"message":"User doesn't login"}}"#),
        )
        .mount(&server)
        .await;
    let client = TikTokClient::with_base(base_for(&server));
    let result = client.create_info("sessionid=expired").await;
    assert_eq!(result, Err(ApiError::SessionExpired { code: 2000 }));
}

#[tokio::test]
async fn http_429_maps_rate_limited_with_retry_after() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/webcast/room/create_info/"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("retry-after", "60")
                .set_body_string(r#"{"message":"too many requests"}"#),
        )
        .mount(&server)
        .await;
    let client = TikTokClient::with_base(base_for(&server));
    let result = client.create_info("sessionid=abc").await;
    assert_eq!(
        result,
        Err(ApiError::RateLimited {
            retry_after: Some(60),
            message: "too many requests".into()
        })
    );
}

#[tokio::test]
async fn invalid_json_and_missing_push_url_are_invalid_response() {
    let server = MockServer::start().await;
    let client = TikTokClient::with_base(base_for(&server));

    Mock::given(method("POST"))
        .and(path("/webcast/room/create_info/"))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>oops</html>"))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    assert!(matches!(
        client.create_info("sessionid=abc").await,
        Err(ApiError::InvalidResponse(_))
    ));

    Mock::given(method("POST"))
        .and(path("/webcast/room/create/"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(r#"{"status_code":0,"data":{"id_str":"7724","stream_url":{}}}"#),
        )
        .mount(&server)
        .await;
    let request = CreateRoomRequest {
        title: "Hi".into(),
        hashtag_id: None,
        game_tag_id: None,
        age_restricted_18: false,
    };
    assert!(matches!(
        client.create_room("sessionid=abc", &request).await,
        Err(ApiError::InvalidResponse(_))
    ));
}

#[tokio::test]
async fn finish_abnormal_requires_numeric_status_code() {
    for body in ["{}", r#"{"status_code":"0"}"#] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/webcast/room/finish_abnormal/"))
            .respond_with(ResponseTemplate::new(200).set_body_string(body))
            .mount(&server)
            .await;
        let client = TikTokClient::with_base(base_for(&server));
        let result = client.finish_abnormal("sessionid=abc", "7724").await;
        assert!(
            matches!(result, Err(ApiError::InvalidResponse(_))),
            "body {body} must not count as confirmed end"
        );
    }
}

#[tokio::test]
async fn create_info_requires_numeric_status_code() {
    for body in ["{}", r#"{"status_code":"0","data":{"live_status":4}}"#] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/webcast/room/create_info/"))
            .respond_with(ResponseTemplate::new(200).set_body_string(body))
            .mount(&server)
            .await;
        let client = TikTokClient::with_base(base_for(&server));
        let result = client.create_info("sessionid=abc").await;
        assert!(
            matches!(result, Err(ApiError::InvalidResponse(_))),
            "body {body} must not count as valid status response"
        );
    }
}

#[tokio::test]
async fn timeout_maps_to_timeout_without_retry() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/webcast/room/create_info/"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_millis(300))
                .set_body_string(r#"{"status_code":0,"data":{"live_status":4}}"#),
        )
        .mount(&server)
        .await;
    let client = TikTokClient::with_base_and_timeout(base_for(&server), Duration::from_millis(50));
    let result = client.create_info("sessionid=abc").await;
    assert_eq!(result, Err(ApiError::Timeout));
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

mod models {
    pub use tiktok_stream_key_cli::tiktok::models::FieldStatus;
}
