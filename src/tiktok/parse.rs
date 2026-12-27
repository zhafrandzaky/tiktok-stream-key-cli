use serde_json::Value;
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
}
