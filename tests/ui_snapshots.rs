use std::fs;
use std::path::PathBuf;
use tiktok_stream_key_cli::app::App;
use tiktok_stream_key_cli::config::Config;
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

#[test]
fn renders_without_panic_at_tiny_sizes() {
    let app = App::new(Config::default());
    for width in [1u16, 2, 10, 40, 60, 79, 80, 120] {
        for height in [1u16, 2, 10, 20, 24, 40] {
            let _ = render_to_string(&app, width, height);
        }
    }
}
