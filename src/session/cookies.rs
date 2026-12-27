use crate::session::discover::{BrowserKind, SessionSource};
use crate::session::SessionError;
use cookie_scoop::{get_cookies, BrowserName, ChromiumBrowser, Cookie, GetCookiesOptions};
use std::fmt;

#[derive(Clone, PartialEq, Eq)]
pub struct SessionCookies {
    pub header: String,
}

impl fmt::Debug for SessionCookies {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SessionCookies([REDACTED])")
    }
}

fn is_tiktok_domain(domain: &str) -> bool {
    let normalized = domain.trim_start_matches('.').to_ascii_lowercase();
    normalized == "tiktok.com" || normalized.ends_with(".tiktok.com")
}

pub fn build_cookie_header(cookies: &[Cookie]) -> String {
    cookies
        .iter()
        .filter(|cookie| {
            !cookie.value.is_empty() && cookie.domain.as_deref().is_some_and(is_tiktok_domain)
        })
        .map(|cookie| format!("{}={}", cookie.name, cookie.value))
        .collect::<Vec<_>>()
        .join("; ")
}

pub async fn load_cookies(source: &SessionSource) -> Result<SessionCookies, SessionError> {
    let selector = source.cookie_db.to_string_lossy().to_string();
    let mut options = GetCookiesOptions::new("https://www.tiktok.com").origins(vec![
        "https://www.tiktok.com".to_string(),
        "https://webcast.tiktok.com".to_string(),
    ]);
    options = match source.browser {
        BrowserKind::Firefox => options
            .browsers(vec![BrowserName::Firefox])
            .firefox_profile(selector),
        BrowserKind::Chrome => options
            .browsers(vec![BrowserName::Chrome])
            .chrome_profile(selector),
        BrowserKind::Chromium => options
            .browsers(vec![BrowserName::Chrome])
            .chromium_browser(ChromiumBrowser::Chromium)
            .chrome_profile(selector),
    };
    let result = get_cookies(options).await;
    let header = build_cookie_header(&result.cookies);
    if header.is_empty() {
        if !result.warnings.is_empty() {
            return Err(SessionError::Extraction(result.warnings.join("; ")));
        }
        return Err(SessionError::NoCookies);
    }
    Ok(SessionCookies { header })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cookie(name: &str, value: &str, domain: &str) -> Cookie {
        Cookie {
            name: name.into(),
            value: value.into(),
            domain: Some(domain.into()),
            host_only: None,
            path: None,
            url: None,
            expires: None,
            secure: None,
            http_only: None,
            same_site: None,
            source: None,
        }
    }

    #[test]
    fn cookie_header_filters_domains_and_empty_values() {
        let cookies = vec![
            cookie("sessionid", "abc", ".tiktok.com"),
            cookie("empty", "", ".tiktok.com"),
            cookie("other", "nope", "example.com"),
            cookie("not_tt", "nope", "not-tiktok.com"),
            cookie("sid_tt", "def", "www.tiktok.com"),
        ];
        assert_eq!(build_cookie_header(&cookies), "sessionid=abc; sid_tt=def");
    }

    #[test]
    fn session_cookies_debug_is_redacted() {
        let cookies = SessionCookies {
            header: "sessionid=supersecret".into(),
        };
        let debug = format!("{cookies:?}");
        assert!(!debug.contains("supersecret"));
        assert_eq!(debug, "SessionCookies([REDACTED])");
    }
}
