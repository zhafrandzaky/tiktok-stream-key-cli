use std::fs;
use std::path::PathBuf;
use std::path::PathBuf as StdPathBuf;
use tiktok_stream_key_cli::app::TitleError;
use tiktok_stream_key_cli::app::{App, LiveRoom, Overlay, Screen, SourceEntry, TopicTarget};
use tiktok_stream_key_cli::config::{Config, Language, Theme};
use tiktok_stream_key_cli::session::cookies::SessionCookies;
use tiktok_stream_key_cli::session::discover::{BrowserKind, SessionSource};
use tiktok_stream_key_cli::session::{SourceStatus, VerifiedSession};
use tiktok_stream_key_cli::tiktok::models::{
    AppliedSettings, FieldStatus, GameTag, LiveStatus, RoomResult, Topic, TopicCatalog,
    UnverifiedReason,
};
use tiktok_stream_key_cli::tiktok::parse::RtmpCredentials;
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

fn verified_session(
    source: SessionSource,
    live: LiveStatus,
    last_room: Option<&str>,
) -> VerifiedSession {
    VerifiedSession {
        source,
        cookies: SessionCookies {
            header: "sessionid=redacted".into(),
        },
        live_status: live,
        last_room_id: last_room.map(str::to_string),
        account_handle: Some("truegod4k".into()),
    }
}

fn fake_room() -> RoomResult {
    RoomResult {
        room_id: "7724".into(),
        credentials: RtmpCredentials {
            server_url: "rtmp://push-host/stage".into(),
            stream_key: "stream-secret?sign=1".into(),
            combined_url: "rtmp://push-host/stage/stream-secret?sign=1".into(),
        },
        candidate_resolutions: vec!["SD1".into(), "HD1".into()],
        resolution_names: vec![
            ("AUTO".into(), "Auto".into()),
            ("HD1".into(), "720p".into()),
        ],
        hashtag: Some(Topic {
            id: 5,
            title: "Gaming".into(),
        }),
        applied: AppliedSettings {
            title: FieldStatus::Unverified(UnverifiedReason::TitleNotConfirmed),
            topic: FieldStatus::Applied,
            age_restricted: FieldStatus::Applied,
            game_tag: FieldStatus::NotRequested,
        },
    }
}

fn setup_app(config: Config) -> App {
    let source = source(BrowserKind::Chrome, "Default");
    let mut app = App::new(config);
    app.screen = Screen::Setup;
    app.active_session = Some(verified_session(source, LiveStatus::Offline, None));
    app.topics = Some(catalog());
    app.form.title.set_value("Ngobrol santai malam ini");
    app.form.topic = Some(Topic {
        id: 5,
        title: "Gaming".into(),
    });
    app
}

fn credentials_app(config: Config) -> App {
    let source = source(BrowserKind::Chrome, "Default");
    let mut app = App::new(config);
    app.screen = Screen::Credentials;
    app.active_session = Some(verified_session(source, LiveStatus::Live, Some("7724")));
    app.room = Some(LiveRoom {
        result: fake_room(),
        existing: false,
        live_status: LiveStatus::Live,
    });
    app.selected_quality = 0;
    app
}

#[test]
fn setup_120x40_en() {
    let app = setup_app(Config::default());
    let out = render_to_string(&app, 120, 40);
    assert!(out.contains("Broadcast Setup"));
    assert!(out.contains("Ngobrol santai malam ini"));
    assert!(out.contains("Gaming (5)"));
    assert!(out.contains("Create Broadcast"));
    assert_snapshot("setup_120x40_en", &out);
}

#[test]
fn setup_80x24_id() {
    let app = setup_app(Config {
        language: Language::Id,
        ..Config::default()
    });
    let out = render_to_string(&app, 80, 24);
    assert!(out.contains("Persiapan Siaran"));
    assert!(out.contains("Judul"));
    assert!(out.contains("Buat Siaran"));
    assert_snapshot("setup_80x24_id", &out);
}

#[test]
fn setup_live_banner_120x40() {
    let mut app = setup_app(Config::default());
    let chrome = source(BrowserKind::Chrome, "Default");
    app.active_session = Some(verified_session(chrome, LiveStatus::Live, Some("7724")));
    let out = render_to_string(&app, 120, 40);
    assert!(out.contains("Existing live room detected (room 7724)"));
    assert!(out.contains("View Current Room"));
    assert_snapshot("setup_live_banner_120x40", &out);
}

#[test]
fn credentials_live_120x40_en_masked() {
    let app = credentials_app(Config::default());
    let out = render_to_string(&app, 120, 40);
    assert!(out.contains("Server URL"));
    assert!(out.contains("Stream Key"));
    assert!(out.contains("•••"));
    assert!(out.contains("✓ Applied"));
    assert!(!out.contains("stream-secret"));
    assert_snapshot("credentials_live_120x40_en_masked", &out);
}

#[test]
fn credentials_revealed_120x40() {
    let mut app = credentials_app(Config::default());
    app.reveal_key = true;
    let out = render_to_string(&app, 120, 40);
    assert!(out.contains("stream-secret?sign=1"));
    assert_snapshot("credentials_revealed_120x40", &out);
}

#[test]
fn credentials_warnings_80x24_id() {
    let mut app = credentials_app(Config {
        language: Language::Id,
        ..Config::default()
    });
    if let Some(room) = app.room.as_mut() {
        room.result.applied.age_restricted =
            FieldStatus::Unverified(UnverifiedReason::AgeMayNotPersist);
        room.result.applied.game_tag =
            FieldStatus::Unverified(UnverifiedReason::GameTagUnconfirmed);
    }
    let out = render_to_string(&app, 80, 24);
    assert!(out.contains("⚠"));
    assert!(out.contains("Kredensial RTMP"));
    assert!(!out.contains("Title was sent but not confirmed by TikTok"));
    assert!(!out.contains("Age restriction may not persist"));
    assert!(!out.contains("Game tag persistence is unconfirmed"));
    assert_snapshot("credentials_warnings_80x24_id", &out);
}

#[test]
fn setup_id_validation_error_is_localized() {
    let mut app = setup_app(Config {
        language: Language::Id,
        ..Config::default()
    });
    app.form.title.set_value("x".repeat(101));
    let _ = app.validate_and_submit();
    assert_eq!(app.form_error, Some(TitleError::TooLong(101)));
    let out = render_to_string(&app, 120, 40);
    assert!(out.contains("Judul maksimal 100 karakter"));
    assert!(!out.contains("Title is too long"));
}

#[test]
fn credentials_light_120x40() {
    let app = credentials_app(Config {
        theme: Theme::Light,
        ..Config::default()
    });
    assert_snapshot("credentials_light_120x40", &render_to_string(&app, 120, 40));
}

#[test]
fn confirm_end_modal_120x40() {
    let mut app = credentials_app(Config::default());
    app.request_end_current();
    let out = render_to_string(&app, 120, 40);
    assert!(out.contains("End Stream?"));
    assert!(out.contains("7724"));
    assert_snapshot("confirm_end_modal_120x40", &out);
}

#[test]
fn settings_modal_id() {
    let mut app = App::new(Config {
        language: Language::Id,
        ..Config::default()
    });
    app.overlay = Overlay::Settings;
    let out = render_to_string(&app, 120, 40);
    assert!(out.contains("Pengaturan"));
    assert!(out.contains("Bahasa"));
    assert_snapshot("settings_modal_id", &out);
}

#[test]
fn help_modal_en() {
    let mut app = App::new(Config::default());
    app.overlay = Overlay::Help;
    let out = render_to_string(&app, 120, 40);
    assert!(out.contains("Help"));
    assert!(out.contains("Global"));
    assert_snapshot("help_modal_en", &out);
}

#[test]
fn error_modal_en() {
    let mut app = App::new(Config::default());
    app.overlay = Overlay::Error("Session expired. Test only.".into());
    let out = render_to_string(&app, 120, 40);
    assert!(out.contains("Something went wrong"));
    assert!(out.contains("Session expired. Test only."));
    assert_snapshot("error_modal_en", &out);
}

#[test]
fn wide_layout_engages_at_100_columns() {
    let setup = setup_app(Config::default());
    let out = render_to_string(&setup, 100, 30);
    assert!(
        out.lines()
            .any(|line| line.contains("Broadcast Setup") && line.contains("Session & Guidance")),
        "setup should use two columns at 100 cols:\n{out}"
    );
    let credentials = credentials_app(Config::default());
    let out = render_to_string(&credentials, 100, 30);
    assert!(
        out.lines().any(|line| {
            line.contains("RTMP Credentials") && line.contains("Live Status & Applied Settings")
        }),
        "credentials should use two columns at 100 cols:\n{out}"
    );
}

#[test]
fn credentials_80x24_scroll_reaches_encoder_guidance() {
    let mut app = credentials_app(Config::default());
    let top = render_to_string(&app, 80, 24);
    assert!(!top.contains("keyframe 1s"));
    app.credentials_scroll = 100;
    let bottom = render_to_string(&app, 80, 24);
    assert!(bottom.contains("Encoder guidance"));
    assert!(bottom.contains("Quality:"));
    assert!(bottom.contains("keyframe 1s"));
    assert!(bottom.contains("PgUp/PgDn Scroll"));
    assert_snapshot("credentials_80x24_scrolled_en", &bottom);
}

#[test]
fn setup_80x24_scroll_reaches_side_guidance() {
    let mut app = setup_app(Config::default());
    let top = render_to_string(&app, 80, 24);
    app.setup_scroll = 100;
    let bottom = render_to_string(&app, 80, 24);
    assert_ne!(top, bottom);
    assert!(bottom.contains("Session & Guidance"));
    assert!(bottom.contains("Vertical 9:16 output"));
    assert_snapshot("setup_80x24_scrolled_en", &bottom);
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
