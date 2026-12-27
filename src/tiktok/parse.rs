use crate::tiktok::models::{
    AppliedSettings, CreateRoomRequest, FieldStatus, GameTag, LiveStatus, RoomInfo, RoomResult,
    Topic, TopicCatalog, UnverifiedReason,
};
use serde::Deserialize;
use serde_json::{Map, Value};
use thiserror::Error;

const MAX_DEPTH: usize = 10;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("payload is not valid JSON")]
    InvalidJson,
    #[error("unexpected status code {code}: {message}")]
    UnexpectedStatus { code: i64, message: String },
    #[error("missing field: {0}")]
    MissingField(&'static str),
    #[error("invalid push url: {0}")]
    InvalidPushUrl(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtmpCredentials {
    pub server_url: String,
    pub stream_key: String,
    pub combined_url: String,
}

fn is_rtmp_url(value: &str) -> bool {
    let lower = value.trim().to_ascii_lowercase();
    lower.starts_with("rtmp://") || lower.starts_with("rtmps://")
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' => {
                if index + 2 >= bytes.len() {
                    return None;
                }
                let hi = (bytes[index + 1] as char).to_digit(16)?;
                let lo = (bytes[index + 2] as char).to_digit(16)?;
                out.push(((hi << 4) | lo) as u8);
                index += 3;
            }
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

fn strip_query_key(url: &str, keys: &[&str]) -> Option<(String, String)> {
    let (path, query) = match url.split_once('?') {
        Some((path, query)) => (path, query),
        None => return None,
    };
    let mut remaining = Vec::new();
    let mut found: Option<String> = None;
    for segment in query.split('&') {
        if segment.is_empty() {
            continue;
        }
        let (key, value) = segment.split_once('=').unwrap_or((segment, ""));
        if found.is_none() && keys.contains(&key) {
            let decoded = percent_decode(value)?;
            if decoded.is_empty() {
                remaining.push(segment.to_string());
                continue;
            }
            found = Some(decoded);
        } else {
            remaining.push(segment.to_string());
        }
    }
    let key = found?;
    let cleaned = if remaining.is_empty() {
        path.to_string()
    } else {
        format!("{}?{}", path, remaining.join("&"))
    };
    Some((cleaned, key))
}

fn split_path_key(url: &str) -> Option<RtmpCredentials> {
    let (path_part, query_part) = match url.split_once('?') {
        Some((path, query)) => (path, format!("?{query}")),
        None => (url, String::new()),
    };
    let last_slash = path_part.rfind('/')?;
    let key_part = &path_part[last_slash + 1..];
    if key_part.len() < 6 {
        return None;
    }
    if !key_part
        .chars()
        .any(|c| c == '-' || c == '_' || c.is_ascii_digit())
    {
        return None;
    }
    let server_url = path_part[..last_slash].to_string();
    if server_url.is_empty() {
        return None;
    }
    let stream_key = format!("{key_part}{query_part}");
    Some(RtmpCredentials {
        server_url,
        stream_key,
        combined_url: url.to_string(),
    })
}

pub fn parse_push_url(push_url: &str) -> Result<RtmpCredentials, ParseError> {
    let url = push_url.trim();
    if !is_rtmp_url(url) {
        return Err(ParseError::InvalidPushUrl("not an rtmp url".into()));
    }
    if let Some((server_url, stream_key)) =
        strip_query_key(url, &["stream_key", "key", "streamKey"])
    {
        return Ok(RtmpCredentials {
            server_url,
            stream_key,
            combined_url: url.to_string(),
        });
    }
    split_path_key(url)
        .ok_or_else(|| ParseError::InvalidPushUrl("push url has no valid stream key".into()))
}

#[derive(Default)]
struct RtmpFields {
    stream_url: Option<String>,
    push_url: Option<String>,
    stream_key: Option<String>,
}

fn visit(value: &Value, depth: usize, found: &mut RtmpFields) {
    if depth > MAX_DEPTH {
        return;
    }
    match value {
        Value::Array(items) => {
            for item in items {
                visit(item, depth + 1, found);
            }
        }
        Value::Object(map) => {
            for (key, val) in map {
                if let Value::String(text) = val {
                    let trimmed = text.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let lower = key.to_ascii_lowercase();
                    let is_stream_url = matches!(
                        lower.as_str(),
                        "stream_url" | "streamurl" | "rtmp_url" | "rtmpurl"
                    );
                    let is_push_url = matches!(
                        lower.as_str(),
                        "push_url" | "pushurl" | "rtmp_push_url" | "rtmppushurl"
                    );
                    let is_stream_key = matches!(lower.as_str(), "stream_key" | "streamkey");
                    if is_stream_url && found.stream_url.is_none() && is_rtmp_url(trimmed) {
                        found.stream_url = Some(trimmed.to_string());
                    } else if is_push_url && found.push_url.is_none() && is_rtmp_url(trimmed) {
                        found.push_url = Some(trimmed.to_string());
                    } else if is_stream_key && found.stream_key.is_none() {
                        found.stream_key = Some(trimmed.to_string());
                    }
                }
            }
            for val in map.values() {
                if val.is_object() || val.is_array() {
                    visit(val, depth + 1, found);
                }
            }
        }
        _ => {}
    }
}

fn join_combined(server_url: &str, stream_key: &str) -> String {
    if server_url.ends_with('/') {
        format!("{server_url}{stream_key}")
    } else {
        format!("{server_url}/{stream_key}")
    }
}

pub fn extract_rtmp(body: &str) -> Result<RtmpCredentials, ParseError> {
    let parsed: Value = serde_json::from_str(body).map_err(|_| ParseError::InvalidJson)?;
    let mut fields = RtmpFields::default();
    visit(&parsed, 0, &mut fields);

    if let Some(stream_key) = fields.stream_key {
        if let Some(stream_url) = fields.stream_url {
            let combined_url = join_combined(&stream_url, &stream_key);
            return Ok(RtmpCredentials {
                server_url: stream_url,
                stream_key,
                combined_url,
            });
        }
        if let Some(push_url) = fields.push_url {
            let server_url = if let Some((cleaned, _)) =
                strip_query_key(&push_url, &["stream_key", "key", "streamKey"])
            {
                cleaned
            } else if let Some(split) = split_path_key(&push_url) {
                split.server_url
            } else {
                push_url.clone()
            };
            let combined_url = join_combined(&server_url, &stream_key);
            return Ok(RtmpCredentials {
                server_url,
                stream_key,
                combined_url,
            });
        }
        return Err(ParseError::MissingField("stream_url"));
    }

    if let Some(push_url) = fields.push_url {
        return parse_push_url(&push_url);
    }
    Err(ParseError::MissingField("rtmp_push_url"))
}

fn api_message(root: &Value) -> String {
    for pointer in ["/status_msg", "/message", "/data/message"] {
        if let Some(text) = root.pointer(pointer).and_then(Value::as_str) {
            if !text.trim().is_empty() {
                return text.trim().to_string();
            }
        }
    }
    String::new()
}

fn parse_status_body(body: &str) -> Result<(Value, Map<String, Value>), ParseError> {
    let root: Value = serde_json::from_str(body).map_err(|_| ParseError::InvalidJson)?;
    let root_obj = root.as_object().ok_or(ParseError::InvalidJson)?;
    let code = root_obj
        .get("status_code")
        .and_then(Value::as_i64)
        .ok_or(ParseError::MissingField("status_code"))?;
    if code != 0 {
        return Err(ParseError::UnexpectedStatus {
            code,
            message: api_message(&root),
        });
    }
    let data = root_obj
        .get("data")
        .and_then(Value::as_object)
        .ok_or(ParseError::MissingField("data"))?
        .clone();
    Ok((root, data))
}

pub fn parse_status_only(body: &str) -> Result<(), ParseError> {
    let root: Value = serde_json::from_str(body).map_err(|_| ParseError::InvalidJson)?;
    let root_obj = root.as_object().ok_or(ParseError::InvalidJson)?;
    let code = root_obj
        .get("status_code")
        .and_then(Value::as_i64)
        .ok_or(ParseError::MissingField("status_code"))?;
    if code != 0 {
        return Err(ParseError::UnexpectedStatus {
            code,
            message: api_message(&root),
        });
    }
    Ok(())
}

#[derive(Deserialize)]
struct RawTopic {
    id: i64,
    title: String,
}

#[derive(Deserialize)]
struct RawGameTag {
    id: i64,
    #[serde(default)]
    full_name: String,
    #[serde(default)]
    short_name: String,
    #[serde(default)]
    hashtag_id: Vec<i64>,
}

fn parse_topics(value: Option<&Value>) -> Vec<Topic> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    serde_json::from_value::<RawTopic>(item.clone())
                        .ok()
                        .map(|raw| Topic {
                            id: raw.id,
                            title: raw.title,
                        })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_games(value: Option<&Value>) -> Vec<GameTag> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    serde_json::from_value::<RawGameTag>(item.clone())
                        .ok()
                        .map(|raw| GameTag {
                            id: raw.id,
                            full_name: raw.full_name,
                            short_name: raw.short_name,
                            hashtag_ids: raw.hashtag_id,
                        })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn parse_topic_catalog(body: &str) -> Result<TopicCatalog, ParseError> {
    let (_, data) = parse_status_body(body)?;
    Ok(TopicCatalog {
        studio: parse_topics(data.get("live_studio_hashtag")),
        general: parse_topics(data.get("hashtag")),
        voice: parse_topics(data.get("live_voice_hashtag")),
        third_party: parse_topics(data.get("third_party_hashtag")),
        games: parse_games(data.get("game_tag_list")),
    })
}

pub fn parse_create_info(body: &str) -> Result<RoomInfo, ParseError> {
    let (_, data) = parse_status_body(body)?;
    let code = data
        .get("live_status")
        .and_then(Value::as_i64)
        .ok_or(ParseError::MissingField("live_status"))? as i32;
    let last_room_id = data
        .get("last_room_id_str")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty() && *id != "0")
        .map(ToString::to_string);
    Ok(RoomInfo {
        live_status: LiveStatus::from_code(code),
        last_room_id,
    })
}

fn parse_response_hashtag(data: &Map<String, Value>) -> Option<Topic> {
    let hashtag = data.get("hashtag")?.as_object()?;
    let id = hashtag.get("id").and_then(Value::as_i64)?;
    let title = hashtag
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    Some(Topic { id, title })
}

pub fn parse_room_create_response(
    body: &str,
    request: &CreateRoomRequest,
) -> Result<RoomResult, ParseError> {
    let (_, data) = parse_status_body(body)?;
    let room_id = data
        .get("id_str")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .ok_or(ParseError::MissingField("id_str"))?
        .to_string();
    let credentials = extract_rtmp(body)?;

    let stream_url = data
        .get("stream_url")
        .and_then(Value::as_object)
        .ok_or(ParseError::MissingField("stream_url"))?;
    let candidate_resolutions = stream_url
        .get("candidate_resolution")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default();
    let resolution_names = stream_url
        .get("resolution_name")
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .filter_map(|(key, value)| {
                    value.as_str().map(|label| (key.clone(), label.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();

    let hashtag = parse_response_hashtag(&data);

    let title_status = match data.get("title").and_then(Value::as_str) {
        Some(title) if !title.is_empty() && title == request.title => FieldStatus::Applied,
        _ => FieldStatus::Unverified(UnverifiedReason::TitleNotConfirmed),
    };
    let topic_status = match request.hashtag_id {
        None => FieldStatus::NotRequested,
        Some(id) => {
            if hashtag.as_ref().is_some_and(|topic| topic.id == id) {
                FieldStatus::Applied
            } else {
                FieldStatus::Unverified(UnverifiedReason::TopicNotConfirmed)
            }
        }
    };
    let expected_age = if request.age_restricted_18 { 4 } else { 0 };
    let response_age = data
        .get("age_restricted")
        .and_then(Value::as_object)
        .and_then(|age| age.get("AgeInterval"))
        .and_then(Value::as_i64);
    let age_status = if response_age == Some(expected_age) {
        FieldStatus::Applied
    } else {
        FieldStatus::Unverified(UnverifiedReason::AgeMayNotPersist)
    };
    let game_tag_status = match request.game_tag_id {
        None => FieldStatus::NotRequested,
        Some(id) => {
            let confirmed = data
                .get("game_tag")
                .and_then(Value::as_array)
                .is_some_and(|items| {
                    items
                        .iter()
                        .any(|item| item.get("id").and_then(Value::as_i64) == Some(id))
                });
            if confirmed {
                FieldStatus::Applied
            } else {
                FieldStatus::Unverified(UnverifiedReason::GameTagUnconfirmed)
            }
        }
    };
    Ok(RoomResult {
        room_id,
        credentials,
        candidate_resolutions,
        resolution_names,
        hashtag,
        applied: AppliedSettings {
            title: title_status,
            topic: topic_status,
            age_restricted: age_status,
            game_tag: game_tag_status,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_signed_push_url_preserving_query_in_key() {
        let c = parse_push_url(
            "rtmp://push-rtmp-l10-sg01.tiktokcdn.com/stage/stream-1561840?amun=true&sign=abc",
        )
        .unwrap();
        assert_eq!(
            c.server_url,
            "rtmp://push-rtmp-l10-sg01.tiktokcdn.com/stage"
        );
        assert_eq!(c.stream_key, "stream-1561840?amun=true&sign=abc");
        assert_eq!(
            c.combined_url,
            "rtmp://push-rtmp-l10-sg01.tiktokcdn.com/stage/stream-1561840?amun=true&sign=abc"
        );
    }

    #[test]
    fn strips_explicit_stream_key_query_param_and_decodes_it() {
        let c = parse_push_url("rtmp://host/live?stream_key=abc%2Fdef&x=1").unwrap();
        assert_eq!(c.server_url, "rtmp://host/live?x=1");
        assert_eq!(c.stream_key, "abc/def");
    }

    #[test]
    fn rejects_push_url_without_valid_key() {
        assert!(parse_push_url("rtmp://host/live/abc").is_err());
        assert!(parse_push_url("rtmp://host/live/").is_err());
    }

    #[test]
    fn extracts_nested_rtmp_fields_from_json() {
        let body = r#"{"data":{"stream_url":{"stream_url":"rtmp://host/live","stream_key":"abc_def123"}}}"#;
        let c = extract_rtmp(body).unwrap();
        assert_eq!(c.server_url, "rtmp://host/live");
        assert_eq!(c.stream_key, "abc_def123");
        assert_eq!(c.combined_url, "rtmp://host/live/abc_def123");
    }

    #[test]
    fn invalid_json_is_a_parse_error() {
        assert!(matches!(
            extract_rtmp("<html>"),
            Err(ParseError::InvalidJson)
        ));
    }

    fn topic_catalog_body(extra_game_tag: &str) -> String {
        format!(
            r#"{{"status_code":0,"data":{{"live_studio_hashtag":[{{"id":5,"title":"Gaming"}},{{"id":7,"title":"Music"}}],"hashtag":[{{"id":0,"title":"none"}}],"game_tag_list":[{{"id":106,"full_name":"Mobile Legends: Bang Bang","short_name":"MLBB","hashtag_id":[5]}}{extra_game_tag}]}}}}"#
        )
    }

    #[test]
    fn parses_catalog_and_searches_case_insensitively() {
        use crate::tiktok::models::*;
        let catalog = parse_topic_catalog(&topic_catalog_body("")).unwrap();
        assert_eq!(catalog.studio.len(), 2);
        assert_eq!(catalog.games[0].hashtag_ids, vec![5]);
        assert_eq!(catalog.search(TopicTab::Studio, "gam").len(), 1);
        assert!(matches!(
            catalog.search(TopicTab::Games, "ml").as_slice(),
            [TopicSearchItem::Game(_)]
        ));
        assert_eq!(catalog.topic_by_id(5).unwrap().title, "Gaming");
        assert!(catalog.search(TopicTab::Studio, "zzz").is_empty());
    }

    #[test]
    fn create_info_maps_statuses() {
        use crate::tiktok::models::*;
        for (code, expected) in [
            (1, LiveStatus::Live),
            (2, LiveStatus::Live),
            (3, LiveStatus::Live),
            (4, LiveStatus::Offline),
            (0, LiveStatus::Offline),
            (-1, LiveStatus::Suspended),
            (-2, LiveStatus::LiveAndLeave),
            (99, LiveStatus::Unknown(99)),
        ] {
            let info = parse_create_info(&format!(
                r#"{{"status_code":0,"data":{{"live_status":{code},"last_room_id_str":"7724"}}}}"#
            ))
            .unwrap();
            assert_eq!(info.live_status, expected);
            assert_eq!(info.last_room_id.as_deref(), Some("7724"));
        }
        let none = parse_create_info(
            r#"{"status_code":0,"data":{"live_status":4,"last_room_id_str":"0"}}"#,
        )
        .unwrap();
        assert_eq!(none.last_room_id, None);
        assert!(matches!(
            parse_create_info(r#"{"status_code":2000,"data":{"message":"User doesn't login"}}"#),
            Err(ParseError::UnexpectedStatus { code: 2000, .. })
        ));
        assert!(matches!(
            parse_create_info(r#"{"data":{"live_status":4}}"#),
            Err(ParseError::MissingField("status_code"))
        ));
    }

    #[test]
    fn create_form_omits_none_and_forbids_studio_only_fields() {
        use crate::tiktok::models::*;
        let form = create_room_form(&CreateRoomRequest {
            title: "Hi".into(),
            hashtag_id: Some(43),
            game_tag_id: None,
            age_restricted_18: true,
        });
        assert_eq!(
            form,
            vec![
                ("title", "Hi".to_string()),
                ("hashtag_id", "43".into()),
                ("age_restricted", "4".into())
            ]
        );
        assert!(!form
            .iter()
            .any(|(k, _)| *k == "third_party" || *k == "use_virtual_stream"));
        let off = create_room_form(&CreateRoomRequest {
            title: "T".into(),
            hashtag_id: None,
            game_tag_id: Some(106),
            age_restricted_18: false,
        });
        assert_eq!(
            off,
            vec![
                ("title", "T".to_string()),
                ("game_tag_id", "106".into()),
                ("age_restricted", "0".into())
            ]
        );
    }

    fn room_body(title: &str, age_interval: i64, game_tag: &str) -> String {
        format!(
            r#"{{"status_code":0,"data":{{"id_str":"7724","title":"{title}","hashtag":{{"id":43,"title":"News & Event"}},"age_restricted":{{"AgeInterval":{age_interval},"restricted":false,"source":0}},"game_tag":{game_tag},"stream_url":{{"rtmp_push_url":"rtmp://push-host/stage/stream-1561840?amun=true&sign=abc","candidate_resolution":["SD1","HD1"],"resolution_name":{{"AUTO":"Auto","HD1":"720p"}}}}}}}}"#
        )
    }

    fn base_request() -> crate::tiktok::models::CreateRoomRequest {
        use crate::tiktok::models::CreateRoomRequest;
        CreateRoomRequest {
            title: "RISET FINAL 1080".into(),
            hashtag_id: Some(43),
            game_tag_id: None,
            age_restricted_18: true,
        }
    }

    #[test]
    fn room_create_marks_topic_applied_but_title_unverified() {
        use crate::tiktok::models::*;
        let result = parse_room_create_response(&room_body("", 4, "[]"), &base_request()).unwrap();
        assert_eq!(result.room_id, "7724");
        assert_eq!(result.credentials.server_url, "rtmp://push-host/stage");
        assert_eq!(
            result.credentials.stream_key,
            "stream-1561840?amun=true&sign=abc"
        );
        assert_eq!(result.candidate_resolutions, vec!["SD1", "HD1"]);
        assert_eq!(result.applied.topic, FieldStatus::Applied);
        assert_eq!(
            result.applied.title,
            FieldStatus::Unverified(UnverifiedReason::TitleNotConfirmed)
        );
        assert_eq!(result.applied.age_restricted, FieldStatus::Applied);
        assert_eq!(result.applied.game_tag, FieldStatus::NotRequested);
    }

    #[test]
    fn room_create_marks_game_tag_and_age_from_response() {
        use crate::tiktok::models::*;
        let mut req = base_request();
        req.game_tag_id = Some(106);
        let result =
            parse_room_create_response(&room_body("RISET FINAL 1080", 4, r#"[{"id":106}]"#), &req)
                .unwrap();
        assert_eq!(result.applied.game_tag, FieldStatus::Applied);
        assert_eq!(result.applied.title, FieldStatus::Applied);
    }

    #[test]
    fn room_create_warns_when_age_or_game_mismatch() {
        use crate::tiktok::models::*;
        let mut req = base_request();
        req.hashtag_id = Some(7);
        req.game_tag_id = Some(106);
        let result = parse_room_create_response(&room_body("", 0, "[]"), &req).unwrap();
        assert_eq!(
            result.applied.title,
            FieldStatus::Unverified(UnverifiedReason::TitleNotConfirmed)
        );
        assert_eq!(
            result.applied.topic,
            FieldStatus::Unverified(UnverifiedReason::TopicNotConfirmed)
        );
        assert_eq!(
            result.applied.age_restricted,
            FieldStatus::Unverified(UnverifiedReason::AgeMayNotPersist)
        );
        assert_eq!(
            result.applied.game_tag,
            FieldStatus::Unverified(UnverifiedReason::GameTagUnconfirmed)
        );
    }

    #[test]
    fn non_zero_room_create_status_is_reported() {
        let body = r#"{"status_code":20800,"data":{"message":"bad fields"}}"#;
        assert!(matches!(
            parse_room_create_response(body, &base_request()),
            Err(ParseError::UnexpectedStatus { code: 20800, .. })
        ));
    }
}
