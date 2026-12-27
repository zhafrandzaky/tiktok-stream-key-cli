use ratatui::crossterm::event::{
    self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyEventKind,
};
use ratatui::crossterm::execute;
use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tiktok_stream_key_cli::app::{App, Screen, ToastKind};
use tiktok_stream_key_cli::config::Config;
use tiktok_stream_key_cli::events::{AppCommand, AppEvent};
use tiktok_stream_key_cli::i18n::tr;
use tiktok_stream_key_cli::runtime::{spawn_command, status_refresh_due};
use tiktok_stream_key_cli::tiktok::client::TikTokClient;
use tiktok_stream_key_cli::ui;
use tokio::sync::mpsc;

enum CliAction {
    Run,
    Help,
    Version,
}

fn parse_args<I: Iterator<Item = String>>(mut args: I) -> Result<CliAction, String> {
    let Some(first) = args.next() else {
        return Ok(CliAction::Run);
    };
    match first.as_str() {
        "--help" | "-h" => Ok(CliAction::Help),
        "--version" | "-V" => Ok(CliAction::Version),
        other => Err(format!("unknown option: {other}")),
    }
}

fn help_text() -> String {
    [
        "TikTok Live Studio CLI",
        "",
        "Usage: tiktok-stream-key-cli [--help] [--version]",
        "",
        "Launch the full-screen TUI to import a browser session, create a TikTok LIVE room,",
        "and copy the RTMP server/stream key for OBS, Streamlabs, Prism, or any RTMP app.",
        "",
        "Options:",
        "  -h, --help      Show this help",
        "  -V, --version   Show version",
        "",
        "Screens & keybindings:",
        "  Session          ↑↓ select · Enter use session · r rescan · s settings · ? help · q quit",
        "  Broadcast Setup  Tab move · Enter activate · type to edit title · e end live · a switch session",
        "  Topic Picker     type to search · Tab switch tab · ↑↓ move · Enter select · Esc cancel",
        "  RTMP Credentials c/u/f/g copy · v reveal key · [/] quality · r refresh · e end · a switch session",
        "  Global           ? help · s settings · q quit · Ctrl+C quit",
        "",
        "Session cookies are read from Firefox/Chrome/Chromium in memory only and never saved.",
    ]
    .join("\n")
}

fn dispatch_commands(
    app: &mut App,
    commands: Vec<AppCommand>,
    client: &Arc<TikTokClient>,
    tx: &mpsc::UnboundedSender<AppEvent>,
) {
    for command in commands {
        match command {
            AppCommand::SaveConfig => {
                if app.config.save().is_err() {
                    let message = tr(app.config.language, "errors.config_save").to_string();
                    app.set_toast(ToastKind::Warning, message);
                }
            }
            other => spawn_command(other, client.clone(), tx.clone()),
        }
    }
}

fn run_tui() -> Result<(), Box<dyn std::error::Error>> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let _guard = runtime.enter();
    let client = Arc::new(TikTokClient::new());
    let (tx, mut rx) = mpsc::unbounded_channel::<AppEvent>();
    let mut app = App::new(Config::load());
    let initial = app.task_command_check_sources();
    spawn_command(initial, client.clone(), tx.clone());
    let mut last_refresh: Option<Instant> = None;

    let mut terminal = ratatui::init();
    let _ = execute!(io::stdout(), EnableBracketedPaste);
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        while !app.quit {
            terminal.draw(|frame| ui::render(frame, &app))?;

            while let Ok(event) = rx.try_recv() {
                let commands = app.handle_event(event);
                dispatch_commands(&mut app, commands, &client, &tx);
            }

            if event::poll(Duration::from_millis(100))? {
                match event::read()? {
                    Event::Key(key) if key.kind == KeyEventKind::Press => {
                        let commands = ui::input::handle_key(&mut app, key);
                        dispatch_commands(&mut app, commands, &client, &tx);
                    }
                    Event::Paste(text) if app.screen == Screen::Setup && app.setup_focus == 0 => {
                        app.form.title.insert_str(&text);
                        app.form_error = None;
                    }
                    _ => {}
                }
            }

            if app.screen == Screen::Credentials
                && app.overlay.is_none()
                && !app.is_creating()
                && !app.is_ending()
                && !app.is_rate_limited()
                && app.live_status().is_some_and(|status| status.is_live())
            {
                let now = Instant::now();
                if status_refresh_due(last_refresh, now) {
                    if let Some(command) = app.refresh_status() {
                        last_refresh = Some(now);
                        dispatch_commands(&mut app, vec![command], &client, &tx);
                    }
                }
            }
        }
        Ok(())
    })();

    let _ = execute!(io::stdout(), DisableBracketedPaste);
    ratatui::restore();
    result
}

fn main() {
    match parse_args(std::env::args().skip(1)) {
        Ok(CliAction::Help) => {
            println!("{}", help_text());
        }
        Ok(CliAction::Version) => {
            println!("tiktok-stream-key-cli {}", env!("CARGO_PKG_VERSION"));
        }
        Err(message) => {
            eprintln!("error: {message}\nRun with --help for usage.");
            std::process::exit(2);
        }
        Ok(CliAction::Run) => {
            let original_hook = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                let _ = execute!(io::stdout(), DisableBracketedPaste);
                ratatui::restore();
                original_hook(info);
            }));
            if let Err(error) = run_tui() {
                eprintln!("error: {error}");
                std::process::exit(1);
            }
        }
    }
}
