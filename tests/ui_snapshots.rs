use std::fs;
use std::path::PathBuf;
use std::path::PathBuf as StdPathBuf;
use tiktok_stream_key_cli::app::{App, SourceEntry, TopicTarget};
use tiktok_stream_key_cli::config::{Config, Language};
use tiktok_stream_key_cli::session::cookies::SessionCookies;
use tiktok_stream_key_cli::session::discover::{BrowserKind, SessionSource};
use tiktok_stream_key_cli::session::{SourceStatus, VerifiedSession};
use tiktok_stream_key_cli::tiktok::models::{GameTag, LiveStatus, Topic, TopicCatalog};
use tiktok_stream_key_cli::ui::render_to_string;

fn assert_snapshot(name: &str, actual: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(format!("{name}.txt"));
    if std::env::var("UPDATE_SNAPSHOTS").is_ok() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, actual).unwrap();
    }
    let expected = fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "missing snapshot {name}; run with UPDATE_SNAPSHOTS=1 cargo test --test ui_snapshots"
        )
    });
    assert_eq!(actual, expected, "snapshot mismatch: {name}");
}

#[test]
fn too_small_60x20_shows_resize_message() {
    let app = App::new(Config::default());
    let out = render_to_string(&app, 60, 20);
    assert!(out.contains("Terminal too small"));
    assert_snapshot("too_small_60x20", &out);
}

#[test]
fn header_footer_120x40() {
    let app = App::new(Config::default());
    let out = render_to_string(&app, 120, 40);
    assert!(out.contains("TikTok Live Studio CLI"));
    assert!(out.contains("Help"));
    assert_snapshot("header_footer_120x40", &out);
}

fn source(browser: BrowserKind, profile: &str) -> SessionSource {
    let slug = match browser {
        BrowserKind::Firefox => "firefox",
        BrowserKind::Chrome => "chrome",
        BrowserKind::Chromium => "chromium",
    };
    SessionSource {
        id: format!("{slug}:{profile}"),
        browser,
        profile_name: profile.into(),
        profile_dir: StdPathBuf::from("/tmp/fake"),
        cookie_db: StdPathBuf::from("/tmp/fake/cookies.sqlite"),
    }
}

fn mixed_session_app() -> App {
    let mut app = App::new(Config::default());
    let firefox = source(BrowserKind::Firefox, "default-release");
    let chrome = source(BrowserKind::Chrome, "Default");
    let chromium = source(BrowserKind::Chromium, "Default");
    let chrome_second = source(BrowserKind::Chrome, "Profile 1");
    app.sources = vec![
        SourceEntry {
            source: firefox,
            status: SourceStatus::Verified {
                live_status: LiveStatus::Offline,
                last_room_id: None,
            },
        },
        SourceEntry {
            source: chrome.clone(),
            status: SourceStatus::Verified {
                live_status: LiveStatus::Live,
                last_room_id: Some("7724".into()),
            },
        },
        SourceEntry {
            source: chromium,
            status: SourceStatus::NotLoggedIn,
        },
        SourceEntry {
            source: chrome_second,
            status: SourceStatus::Expired,
        },
    ];
    app.active_session = Some(VerifiedSession {
        source: chrome,
        cookies: SessionCookies {
            header: "sessionid=redacted".into(),
        },
        live_status: LiveStatus::Live,
        last_room_id: Some("7724".into()),
        account_handle: Some("truegod4k".into()),
    });
    app.selected_source = 1;
    app
}

fn catalog() -> TopicCatalog {
    TopicCatalog {
        studio: vec![
            Topic {
                id: 5,
                title: "Gaming".into(),
            },
            Topic {
                id: 7,
                title: "Music".into(),
            },
        ],
        general: vec![Topic {
            id: 43,
            title: "News & Event".into(),
        }],
        voice: vec![],
        third_party: vec![],
        games: vec![
            GameTag {
                id: 106,
                full_name: "Mobile Legends: Bang Bang".into(),
                short_name: "MLBB".into(),
                hashtag_ids: vec![5],
            },
            GameTag {
                id: 107,
                full_name: "Roblox".into(),
                short_name: "Roblox".into(),
                hashtag_ids: vec![],
            },
        ],
    }
}

#[test]
fn session_mixed_120x40() {
    let app = mixed_session_app();
    let out = render_to_string(&app, 120, 40);
    assert!(out.contains("Firefox — default-release"));
    assert!(out.contains("Chrome — Default"));
    assert!(out.contains("Verified"));
    assert!(out.contains("Not logged in"));
    assert!(out.contains("Expired"));
    assert!(out.contains("LIVE"));
    assert!(out.contains("@truegod4k"));
    assert_snapshot("session_mixed_120x40", &out);
}

#[test]
fn session_mixed_80x24() {
    let app = mixed_session_app();
    let out = render_to_string(&app, 80, 24);
    assert!(out.contains("Chrome — Default"));
    assert_snapshot("session_mixed_80x24", &out);
}

#[test]
fn session_no_sources_id() {
    let app = App::new(Config {
        language: Language::Id,
        ..Config::default()
    });
    let out = render_to_string(&app, 120, 40);
    assert!(out.contains("Tidak ada sesi browser ditemukan"));
    assert!(out.contains("Pindai ulang"));
    assert_snapshot("session_no_sources_id", &out);
}

#[test]
fn topic_picker_games_120x40() {
    let mut app = App::new(Config::default());
    app.topics = Some(catalog());
    app.open_topic_picker(TopicTarget::GameTag);
    let out = render_to_string(&app, 120, 40);
    assert!(out.contains("Select Game Tag"));
    assert!(out.contains("Mobile Legends: Bang Bang"));
    assert!(out.contains("Games"));
    assert_snapshot("topic_picker_games_120x40", &out);
}

#[test]
fn topic_picker_search_en() {
    let mut app = App::new(Config::default());
    app.topics = Some(catalog());
    app.open_topic_picker(TopicTarget::Topic);
    app.push_picker_char('g');
    app.push_picker_char('a');
    app.push_picker_char('m');
    let out = render_to_string(&app, 120, 40);
    assert!(out.contains("Gaming"));
    assert!(out.contains("1 results"));
    assert_snapshot("topic_picker_search_en", &out);
}

#[test]
fn renders_without_panic_at_tiny_sizes() {
    let app = App::new(Config::default());
    for width in [1u16, 2, 10, 40, 60, 79, 80, 120] {
        for height in [1u16, 2, 10, 20, 24, 40] {
            let _ = render_to_string(&app, width, height);
        }
    }
}
