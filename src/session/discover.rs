use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BrowserKind {
    Firefox,
    Chrome,
    Chromium,
}

impl BrowserKind {
    pub fn label(self) -> &'static str {
        match self {
            BrowserKind::Firefox => "Firefox",
            BrowserKind::Chrome => "Chrome",
            BrowserKind::Chromium => "Chromium",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSource {
    pub id: String,
    pub browser: BrowserKind,
    pub profile_name: String,
    pub profile_dir: PathBuf,
    pub cookie_db: PathBuf,
}

impl SessionSource {
    pub fn label(&self) -> String {
        format!("{} — {}", self.browser.label(), self.profile_name)
    }
}

struct FirefoxProfile {
    name: Option<String>,
    path: String,
    relative: bool,
}

fn finish_firefox_profile(map: HashMap<String, String>, out: &mut Vec<FirefoxProfile>) {
    let Some(path) = map.get("Path").cloned() else {
        return;
    };
    let name = map
        .get("Name")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let relative = map.get("IsRelative").map(String::as_str) != Some("0");
    out.push(FirefoxProfile {
        name,
        path,
        relative,
    });
}

fn parse_firefox_profiles_ini(text: &str) -> Vec<FirefoxProfile> {
    let mut profiles = Vec::new();
    let mut current: Option<HashMap<String, String>> = None;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            if let Some(map) = current.take() {
                finish_firefox_profile(map, &mut profiles);
            }
            let section = &line[1..line.len() - 1];
            if section.starts_with("Profile") {
                current = Some(HashMap::new());
            }
        } else if let Some(map) = current.as_mut() {
            if let Some((key, value)) = line.split_once('=') {
                map.insert(key.trim().to_string(), value.trim().to_string());
            }
        }
    }
    if let Some(map) = current.take() {
        finish_firefox_profile(map, &mut profiles);
    }
    profiles
}

fn discover_firefox_dir(base: &Path, out: &mut Vec<SessionSource>) {
    let Ok(text) = std::fs::read_to_string(base.join("profiles.ini")) else {
        return;
    };
    for profile in parse_firefox_profiles_ini(&text) {
        let profile_dir = if profile.relative {
            base.join(&profile.path)
        } else {
            PathBuf::from(&profile.path)
        };
        let cookie_db = profile_dir.join("cookies.sqlite");
        if !cookie_db.is_file() {
            continue;
        }
        let dir_name = profile_dir
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(&profile.path)
            .to_string();
        let profile_name = profile.name.unwrap_or_else(|| dir_name.clone());
        out.push(SessionSource {
            id: format!("firefox:{dir_name}"),
            browser: BrowserKind::Firefox,
            profile_name,
            profile_dir,
            cookie_db,
        });
    }
}

fn discover_chromium_dir(base: &Path, kind: BrowserKind, out: &mut Vec<SessionSource>) {
    let mut entries: Vec<(String, String)> = Vec::new();
    if let Ok(text) = std::fs::read_to_string(base.join("Local State")) {
        if let Ok(value) = serde_json::from_str::<Value>(&text) {
            if let Some(cache) = value
                .pointer("/profile/info_cache")
                .and_then(Value::as_object)
            {
                for (dir_name, info) in cache {
                    let display = info
                        .get("name")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|name| !name.is_empty())
                        .unwrap_or(dir_name)
                        .to_string();
                    entries.push((dir_name.clone(), display));
                }
            }
        }
    }
    if entries.is_empty() && base.join("Default").is_dir() {
        entries.push(("Default".to_string(), "Default".to_string()));
    }

    let slug = match kind {
        BrowserKind::Chrome => "chrome",
        BrowserKind::Chromium => "chromium",
        BrowserKind::Firefox => return,
    };
    for (dir_name, profile_name) in entries {
        let profile_dir = base.join(&dir_name);
        let network_db = profile_dir.join("Network").join("Cookies");
        let legacy_db = profile_dir.join("Cookies");
        let cookie_db = if network_db.is_file() {
            Some(network_db)
        } else if legacy_db.is_file() {
            Some(legacy_db)
        } else {
            None
        };
        if let Some(cookie_db) = cookie_db {
            out.push(SessionSource {
                id: format!("{slug}:{dir_name}"),
                browser: kind,
                profile_name,
                profile_dir,
                cookie_db,
            });
        }
    }
}

pub fn discover_sources_in(
    firefox_dirs: &[PathBuf],
    chrome_dirs: &[PathBuf],
    chromium_dirs: &[PathBuf],
) -> Vec<SessionSource> {
    let mut sources = Vec::new();
    for dir in firefox_dirs {
        discover_firefox_dir(dir, &mut sources);
    }
    for dir in chrome_dirs {
        discover_chromium_dir(dir, BrowserKind::Chrome, &mut sources);
    }
    for dir in chromium_dirs {
        discover_chromium_dir(dir, BrowserKind::Chromium, &mut sources);
    }
    sources
}

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

#[cfg(target_os = "macos")]
fn default_dirs() -> (Vec<PathBuf>, Vec<PathBuf>, Vec<PathBuf>) {
    let home = env_path("HOME").unwrap_or_default();
    (
        vec![home.join("Library/Application Support/Firefox")],
        vec![home.join("Library/Application Support/Google/Chrome")],
        vec![home.join("Library/Application Support/Chromium")],
    )
}

#[cfg(target_os = "windows")]
fn default_dirs() -> (Vec<PathBuf>, Vec<PathBuf>, Vec<PathBuf>) {
    let appdata = env_path("APPDATA").unwrap_or_default();
    let local = env_path("LOCALAPPDATA").unwrap_or_default();
    (
        vec![appdata.join("Mozilla").join("Firefox")],
        vec![local.join("Google").join("Chrome").join("User Data")],
        vec![local.join("Chromium").join("User Data")],
    )
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn default_dirs() -> (Vec<PathBuf>, Vec<PathBuf>, Vec<PathBuf>) {
    let home = env_path("HOME").unwrap_or_default();
    (
        vec![
            home.join(".mozilla/firefox"),
            home.join(".config/mozilla/firefox"),
        ],
        vec![home.join(".config/google-chrome")],
        vec![home.join(".config/chromium")],
    )
}

pub fn discover_sources() -> Vec<SessionSource> {
    let (firefox, chrome, chromium) = default_dirs();
    discover_sources_in(&firefox, &chrome, &chromium)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn touch(path: &std::path::Path) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, b"x").unwrap();
    }

    #[test]
    fn discovers_firefox_and_chrome_profiles_from_fixture_dirs() {
        let root = tempdir().unwrap();
        let firefox = root.path().join("firefox");
        fs::create_dir_all(&firefox).unwrap();
        fs::write(
            firefox.join("profiles.ini"),
            "[Profile0]\nName=default-release\nIsRelative=1\nPath=abc.default-release\n\n[Profile1]\nName=work\nIsRelative=1\nPath=work.profile\n",
        )
        .unwrap();
        touch(&firefox.join("abc.default-release/cookies.sqlite"));
        touch(&firefox.join("work.profile/cookies.sqlite"));

        let chrome = root.path().join("chrome");
        fs::create_dir_all(&chrome).unwrap();
        fs::write(
            chrome.join("Local State"),
            r#"{"profile":{"info_cache":{"Default":{"name":"Default"},"Profile 1":{"name":"Work"}}}}"#,
        )
        .unwrap();
        touch(&chrome.join("Default/Network/Cookies"));
        touch(&chrome.join("Profile 1/Cookies"));

        let chromium = root.path().join("chromium");
        touch(&chromium.join("Default/Network/Cookies"));

        let sources = discover_sources_in(
            &[firefox],
            std::slice::from_ref(&chrome),
            std::slice::from_ref(&chromium),
        );
        let ids: Vec<&str> = sources.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "firefox:abc.default-release",
                "firefox:work.profile",
                "chrome:Default",
                "chrome:Profile 1",
                "chromium:Default"
            ]
        );
        assert_eq!(sources[0].label(), "Firefox — default-release");
        assert_eq!(sources[2].label(), "Chrome — Default");
        assert_eq!(sources[3].label(), "Chrome — Work");
        assert_eq!(sources[2].cookie_db, chrome.join("Default/Network/Cookies"));
        assert_eq!(sources[3].cookie_db, chrome.join("Profile 1/Cookies"));
        assert_eq!(sources[4].browser, BrowserKind::Chromium);
    }

    #[test]
    fn empty_dirs_yield_no_sources() {
        let root = tempdir().unwrap();
        let sources = discover_sources_in(
            &[root.path().join("missing-ff")],
            &[root.path().join("missing-chrome")],
            &[root.path().join("missing-chromium")],
        );
        assert!(sources.is_empty());
    }
}
