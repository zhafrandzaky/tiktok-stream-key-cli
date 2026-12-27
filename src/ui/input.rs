use crate::app::{App, Overlay, Screen, TopicTarget};
use crate::config::{Language, Theme};
use crate::events::{AppCommand, CopyTarget};
use crate::tiktok::models::TopicTab;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn has_command_modifier(key: &KeyEvent) -> bool {
    key.modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
}

fn move_source(app: &mut App, delta: i32) {
    if app.sources.is_empty() {
        app.selected_source = 0;
        return;
    }
    let max = app.sources.len() as i32 - 1;
    app.selected_source = (app.selected_source as i32 + delta).clamp(0, max) as usize;
}

fn cycle_picker_tab(app: &mut App, delta: i32) {
    let current = match &app.overlay {
        Overlay::TopicPicker(state) => state.tab,
        _ => return,
    };
    let next = if delta > 0 {
        match current {
            TopicTab::Studio => TopicTab::General,
            TopicTab::General => TopicTab::Games,
            TopicTab::Games => TopicTab::Studio,
        }
    } else {
        match current {
            TopicTab::Studio => TopicTab::Games,
            TopicTab::General => TopicTab::Studio,
            TopicTab::Games => TopicTab::General,
        }
    };
    app.set_picker_tab(next);
}

fn handle_topic_picker_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Esc => app.close_overlay(),
        KeyCode::Enter => app.select_picker_item(),
        KeyCode::Backspace => {
            let clear_game_tag = matches!(
                &app.overlay,
                Overlay::TopicPicker(state)
                    if state.target == TopicTarget::GameTag && state.query.is_empty()
            );
            if clear_game_tag {
                app.clear_game_tag();
                app.close_overlay();
            } else {
                app.pop_picker_char();
            }
        }
        KeyCode::Tab => cycle_picker_tab(app, 1),
        KeyCode::BackTab => cycle_picker_tab(app, -1),
        KeyCode::Up => app.move_picker_selection(-1),
        KeyCode::Down => app.move_picker_selection(1),
        KeyCode::PageUp => app.move_picker_selection(-10),
        KeyCode::PageDown => app.move_picker_selection(10),
        KeyCode::Home => app.move_picker_selection(-1_000_000),
        KeyCode::End => app.move_picker_selection(1_000_000),
        KeyCode::Char(ch) if !has_command_modifier(&key) => app.push_picker_char(ch),
        _ => {}
    }
}

fn handle_overlay_key(app: &mut App, key: KeyEvent) -> Vec<AppCommand> {
    if matches!(app.overlay, Overlay::TopicPicker(_)) {
        handle_topic_picker_key(app, key);
        return Vec::new();
    }
    if matches!(app.overlay, Overlay::Settings) {
        match key.code {
            KeyCode::Esc => {
                app.close_overlay();
            }
            KeyCode::Char('l') if !has_command_modifier(&key) => {
                let next = match app.config.language {
                    Language::En => Language::Id,
                    Language::Id => Language::En,
                };
                return vec![app.set_language(next)];
            }
            KeyCode::Char('t') if !has_command_modifier(&key) => {
                let next = match app.config.theme {
                    Theme::Dark => Theme::Light,
                    Theme::Light => Theme::Dark,
                };
                return vec![app.set_theme(next)];
            }
            _ => {}
        }
        return Vec::new();
    }
    if matches!(app.overlay, Overlay::ConfirmEnd { .. }) {
        match key.code {
            KeyCode::Esc => {
                app.close_overlay();
            }
            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                return app.confirm_end().into_iter().collect();
            }
            _ => {}
        }
        return Vec::new();
    }
    if matches!(app.overlay, Overlay::ConfirmQuit) {
        match key.code {
            KeyCode::Esc => {
                app.close_overlay();
            }
            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                app.confirm_quit();
            }
            _ => {}
        }
        return Vec::new();
    }
    if matches!(app.overlay, Overlay::Error(_)) {
        if matches!(key.code, KeyCode::Esc | KeyCode::Enter) {
            app.close_overlay();
        }
        return Vec::new();
    }
    if matches!(app.overlay, Overlay::Help) {
        if matches!(key.code, KeyCode::Esc | KeyCode::Char('?')) {
            app.close_overlay();
        }
        return Vec::new();
    }
    Vec::new()
}

fn handle_session_key(app: &mut App, key: KeyEvent) -> Vec<AppCommand> {
    match key.code {
        KeyCode::Up => {
            move_source(app, -1);
            Vec::new()
        }
        KeyCode::Down => {
            move_source(app, 1);
            Vec::new()
        }
        KeyCode::Enter => app.select_highlighted_source().into_iter().collect(),
        KeyCode::Char('r') if !has_command_modifier(&key) => {
            if app.is_rate_limited() {
                Vec::new()
            } else {
                vec![app.task_command_check_sources()]
            }
        }
        _ => Vec::new(),
    }
}

fn handle_title_key(app: &mut App, key: KeyEvent) -> bool {
    if has_command_modifier(&key) {
        return false;
    }
    match key.code {
        KeyCode::Char(ch) => {
            app.form.title.insert_char(ch);
            app.form_error = None;
            true
        }
        KeyCode::Backspace => {
            app.form.title.backspace();
            app.form_error = None;
            true
        }
        KeyCode::Delete => {
            app.form.title.delete();
            app.form_error = None;
            true
        }
        KeyCode::Left => {
            app.form.title.left();
            true
        }
        KeyCode::Right => {
            app.form.title.right();
            true
        }
        KeyCode::Home => {
            app.form.title.home();
            true
        }
        KeyCode::End => {
            app.form.title.end();
            true
        }
        _ => false,
    }
}

fn handle_setup_key(app: &mut App, key: KeyEvent) -> Vec<AppCommand> {
    match key.code {
        KeyCode::Backspace | KeyCode::Delete if app.setup_focus == 2 => {
            app.clear_game_tag();
            Vec::new()
        }
        KeyCode::PageUp => {
            app.scroll_setup(-10);
            Vec::new()
        }
        KeyCode::PageDown => {
            app.scroll_setup(10);
            Vec::new()
        }
        KeyCode::Tab | KeyCode::Down => {
            app.setup_focus = (app.setup_focus + 1) % 7;
            Vec::new()
        }
        KeyCode::BackTab | KeyCode::Up => {
            app.setup_focus = (app.setup_focus + 6) % 7;
            Vec::new()
        }
        KeyCode::Enter => match app.setup_focus {
            1 => {
                app.open_topic_picker(TopicTarget::Topic);
                Vec::new()
            }
            2 => {
                app.open_topic_picker(TopicTarget::GameTag);
                Vec::new()
            }
            3 => {
                app.toggle_age();
                Vec::new()
            }
            4 => {
                app.toggle_orientation();
                Vec::new()
            }
            5 => {
                if app.live_status().is_some_and(|status| status.is_live()) {
                    app.view_current_room().into_iter().collect()
                } else {
                    app.validate_and_submit().into_iter().collect()
                }
            }
            6 => {
                app.back_to_session();
                Vec::new()
            }
            _ => Vec::new(),
        },
        KeyCode::Char(' ') | KeyCode::Left | KeyCode::Right => {
            match app.setup_focus {
                3 => app.toggle_age(),
                4 => app.toggle_orientation(),
                _ => {}
            }
            Vec::new()
        }
        KeyCode::Char('r') if !has_command_modifier(&key) && app.topics.is_none() => {
            app.reload_topics().into_iter().collect()
        }
        KeyCode::Char('e') if !has_command_modifier(&key) => {
            if app.live_status().is_some_and(|status| status.is_live()) {
                app.request_end_existing();
            }
            Vec::new()
        }
        KeyCode::Char('a') if !has_command_modifier(&key) => {
            app.back_to_session();
            Vec::new()
        }
        _ => Vec::new(),
    }
}

fn handle_credentials_key(app: &mut App, key: KeyEvent) -> Vec<AppCommand> {
    if has_command_modifier(&key) {
        return Vec::new();
    }
    match key.code {
        KeyCode::Char('c') => app.copy(CopyTarget::StreamKey).into_iter().collect(),
        KeyCode::Char('u') => app.copy(CopyTarget::ServerUrl).into_iter().collect(),
        KeyCode::Char('f') => app.copy(CopyTarget::CombinedUrl).into_iter().collect(),
        KeyCode::Char('g') => app.copy(CopyTarget::EncoderGuidance).into_iter().collect(),
        KeyCode::Char('v') => {
            app.toggle_reveal();
            Vec::new()
        }
        KeyCode::Char('r') => app.refresh_status().into_iter().collect(),
        KeyCode::Char('e') => {
            app.request_end_current();
            Vec::new()
        }
        KeyCode::Char('a') => {
            app.back_to_session();
            Vec::new()
        }
        KeyCode::Char('[') => {
            app.cycle_quality(-1);
            Vec::new()
        }
        KeyCode::Char(']') => {
            app.cycle_quality(1);
            Vec::new()
        }
        KeyCode::PageUp => {
            app.scroll_credentials(-10);
            Vec::new()
        }
        KeyCode::PageDown => {
            app.scroll_credentials(10);
            Vec::new()
        }
        _ => Vec::new(),
    }
}

pub fn handle_key(app: &mut App, key: KeyEvent) -> Vec<AppCommand> {
    if app.is_creating() || app.is_ending() {
        return Vec::new();
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        app.request_quit();
        return Vec::new();
    }
    if !matches!(app.overlay, Overlay::None) {
        return handle_overlay_key(app, key);
    }
    if app.screen == Screen::Setup && app.setup_focus == 0 && handle_title_key(app, key) {
        return Vec::new();
    }
    if !has_command_modifier(&key) {
        match key.code {
            KeyCode::Char('?') => {
                app.overlay = Overlay::Help;
                return Vec::new();
            }
            KeyCode::Char('s') => {
                app.overlay = Overlay::Settings;
                return Vec::new();
            }
            KeyCode::Char('q') => {
                app.request_quit();
                return Vec::new();
            }
            _ => {}
        }
    }
    match app.screen {
        Screen::Session => handle_session_key(app, key),
        Screen::Setup => handle_setup_key(app, key),
        Screen::Credentials => handle_credentials_key(app, key),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{App, Overlay, SourceEntry, TopicTarget};
    use crate::config::Config;
    use crate::events::AppCommand;
    use crate::session::discover::SessionSource;
    use crate::session::SourceStatus;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn source(id: &str) -> SessionSource {
        SessionSource {
            id: id.into(),
            browser: crate::session::discover::BrowserKind::Firefox,
            profile_name: id.into(),
            profile_dir: std::path::PathBuf::from("/tmp/none"),
            cookie_db: std::path::PathBuf::from("/tmp/none/cookies.sqlite"),
        }
    }

    fn catalog() -> crate::tiktok::models::TopicCatalog {
        crate::tiktok::models::TopicCatalog {
            studio: vec![
                crate::tiktok::models::Topic {
                    id: 5,
                    title: "Gaming".into(),
                },
                crate::tiktok::models::Topic {
                    id: 7,
                    title: "Music".into(),
                },
            ],
            general: vec![crate::tiktok::models::Topic {
                id: 43,
                title: "News & Event".into(),
            }],
            voice: vec![],
            third_party: vec![],
            games: vec![crate::tiktok::models::GameTag {
                id: 106,
                full_name: "Mobile Legends: Bang Bang".into(),
                short_name: "MLBB".into(),
                hashtag_ids: vec![5],
            }],
        }
    }

    fn verified_session(
        source: SessionSource,
        live: crate::tiktok::models::LiveStatus,
        last_room: Option<&str>,
    ) -> crate::session::VerifiedSession {
        crate::session::VerifiedSession {
            source,
            cookies: crate::session::cookies::SessionCookies {
                header: "sessionid=redacted".into(),
            },
            live_status: live,
            last_room_id: last_room.map(str::to_string),
            account_handle: Some("truegod4k".into()),
        }
    }

    fn room_result() -> crate::tiktok::models::RoomResult {
        use crate::tiktok::models::*;
        use crate::tiktok::parse::RtmpCredentials;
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

    fn credentials_app() -> App {
        let mut app = App::new(Config::default());
        app.screen = crate::app::Screen::Credentials;
        app.active_session = Some(verified_session(
            source("chrome:Default"),
            crate::tiktok::models::LiveStatus::Live,
            Some("7724"),
        ));
        app.room = Some(crate::app::LiveRoom {
            result: room_result(),
            existing: false,
            live_status: crate::tiktok::models::LiveStatus::Live,
        });
        app.selected_quality = 0;
        app
    }

    #[test]
    fn enter_on_session_emits_verify_command_with_new_task_id() {
        let mut app = App::new(Config::default());
        app.sources = vec![SourceEntry {
            source: source("firefox:a"),
            status: SourceStatus::NotLoggedIn,
        }];
        let commands = handle_key(&mut app, key(KeyCode::Enter));
        assert_eq!(commands.len(), 1);
        assert!(matches!(
            &commands[0],
            AppCommand::VerifySource { task_id, source } if *task_id > 0 && source.id == "firefox:a"
        ));
        assert!(app.busy);
    }

    #[test]
    fn typing_in_topic_picker_filters_items_without_sending_commands() {
        let mut app = App::new(Config::default());
        app.topics = Some(catalog());
        app.open_topic_picker(TopicTarget::Topic);
        let commands = handle_key(&mut app, key(KeyCode::Char('g')));
        assert!(commands.is_empty());
        assert_eq!(app.picker_items().len(), 1);
        match &app.overlay {
            Overlay::TopicPicker(state) => assert_eq!(state.query, "g"),
            _ => panic!("expected topic picker"),
        }
    }

    #[test]
    fn tab_cycles_picker_tabs() {
        let mut app = App::new(Config::default());
        app.topics = Some(catalog());
        app.open_topic_picker(TopicTarget::Topic);
        let _ = handle_key(&mut app, key(KeyCode::Tab));
        assert!(matches!(
            &app.overlay,
            Overlay::TopicPicker(state) if state.tab == TopicTab::General
        ));
        let _ = handle_key(&mut app, key(KeyCode::BackTab));
        assert!(matches!(
            &app.overlay,
            Overlay::TopicPicker(state) if state.tab == TopicTab::Studio
        ));
    }

    #[test]
    fn escape_closes_topic_picker_without_selection() {
        let mut app = App::new(Config::default());
        app.topics = Some(catalog());
        app.open_topic_picker(TopicTarget::Topic);
        let commands = handle_key(&mut app, key(KeyCode::Esc));
        assert!(commands.is_empty());
        assert!(app.overlay.is_none());
        assert!(app.form.topic.is_none());
    }

    #[test]
    fn q_requests_quit_when_idle() {
        let mut app = App::new(Config::default());
        let _ = handle_key(&mut app, key(KeyCode::Char('q')));
        assert!(app.quit);
    }

    #[test]
    fn credentials_c_copies_stream_key_command() {
        let mut app = credentials_app();
        let commands = handle_key(&mut app, key(KeyCode::Char('c')));
        assert_eq!(commands.len(), 1);
        assert!(matches!(
            &commands[0],
            AppCommand::Copy { label: crate::events::CopyTarget::StreamKey, text }
                if text == "stream-secret?sign=1"
        ));
    }

    #[test]
    fn credentials_e_opens_confirm_before_ending() {
        let mut app = credentials_app();
        let commands = handle_key(&mut app, key(KeyCode::Char('e')));
        assert!(commands.is_empty());
        assert_eq!(
            app.overlay,
            Overlay::ConfirmEnd {
                room_id: "7724".into()
            }
        );
    }

    #[test]
    fn confirm_end_enter_emits_end_stream() {
        let mut app = credentials_app();
        let _ = handle_key(&mut app, key(KeyCode::Char('e')));
        let commands = handle_key(&mut app, key(KeyCode::Enter));
        assert!(matches!(
            commands.as_slice(),
            [AppCommand::EndStream { room_id, .. }] if room_id == "7724"
        ));
        assert!(app.overlay.is_none());
    }

    #[test]
    fn setup_enter_on_topic_opens_picker() {
        let mut app = App::new(Config::default());
        app.screen = crate::app::Screen::Setup;
        app.setup_focus = 1;
        app.topics = Some(catalog());
        let commands = handle_key(&mut app, key(KeyCode::Enter));
        assert!(commands.is_empty());
        assert!(matches!(app.overlay, Overlay::TopicPicker(_)));
        assert!(!app.picker_items().is_empty());
    }

    #[test]
    fn typing_in_title_edits_without_command() {
        let mut app = App::new(Config::default());
        app.screen = crate::app::Screen::Setup;
        app.setup_focus = 0;
        for ch in ['a', 'q', 'b'] {
            let commands = handle_key(&mut app, key(KeyCode::Char(ch)));
            assert!(commands.is_empty());
        }
        assert_eq!(app.form.title.value(), "aqb");
        assert!(!app.quit);
    }

    #[test]
    fn settings_toggles_language_and_returns_save_config() {
        let mut app = App::new(Config::default());
        app.overlay = Overlay::Settings;
        let commands = handle_key(&mut app, key(KeyCode::Char('l')));
        assert!(matches!(commands.as_slice(), [AppCommand::SaveConfig]));
        assert_eq!(app.config.language, crate::config::Language::Id);
        let commands = handle_key(&mut app, key(KeyCode::Char('t')));
        assert!(matches!(commands.as_slice(), [AppCommand::SaveConfig]));
        assert_eq!(app.config.theme, crate::config::Theme::Light);
    }

    #[test]
    fn left_right_change_quality_selection_clamped() {
        let mut app = credentials_app();
        let _ = handle_key(&mut app, key(KeyCode::Char(']')));
        assert_eq!(app.selected_quality, 1);
        let _ = handle_key(&mut app, key(KeyCode::Char(']')));
        assert_eq!(app.selected_quality, 1);
        let _ = handle_key(&mut app, key(KeyCode::Char('[')));
        assert_eq!(app.selected_quality, 0);
        let _ = handle_key(&mut app, key(KeyCode::Char('[')));
        assert_eq!(app.selected_quality, 0);
    }

    #[test]
    fn setup_live_enter_views_current_room() {
        let mut app = App::new(Config::default());
        app.screen = crate::app::Screen::Setup;
        app.setup_focus = 5;
        app.active_session = Some(verified_session(
            source("chrome:Default"),
            crate::tiktok::models::LiveStatus::Live,
            Some("7724"),
        ));
        let commands = handle_key(&mut app, key(KeyCode::Enter));
        assert!(matches!(
            commands.as_slice(),
            [AppCommand::CreateRoom { request, .. }] if request.title == "Live"
        ));
        assert!(app.busy);
    }

    #[test]
    fn keys_are_ignored_while_create_or_end_pending() {
        let mut app = App::new(Config::default());
        app.screen = crate::app::Screen::Setup;
        app.setup_focus = 5;
        app.active_session = Some(verified_session(
            source("chrome:Default"),
            crate::tiktok::models::LiveStatus::Offline,
            None,
        ));
        app.form.title.set_value("Hello");
        let first = handle_key(&mut app, key(KeyCode::Enter));
        assert!(matches!(first.as_slice(), [AppCommand::CreateRoom { .. }]));
        assert!(handle_key(&mut app, key(KeyCode::Enter)).is_empty());
        assert!(handle_key(&mut app, key(KeyCode::Char('a'))).is_empty());
        assert!(handle_key(&mut app, key(KeyCode::Char('q'))).is_empty());
        assert_eq!(app.screen, crate::app::Screen::Setup);
        assert!(app.active_session.is_some());
        assert!(!app.quit);

        let mut ending = credentials_app();
        let _ = handle_key(&mut ending, key(KeyCode::Char('e')));
        let end_cmd = handle_key(&mut ending, key(KeyCode::Enter));
        assert!(matches!(end_cmd.as_slice(), [AppCommand::EndStream { .. }]));
        assert!(handle_key(&mut ending, key(KeyCode::Char('q'))).is_empty());
        assert!(handle_key(&mut ending, key(KeyCode::Char('a'))).is_empty());
        assert_eq!(ending.screen, crate::app::Screen::Credentials);
        assert!(!ending.quit);
        assert!(ending.refresh_status().is_none());
    }

    #[test]
    fn setup_delete_clears_selected_game_tag() {
        let mut app = App::new(Config::default());
        app.screen = crate::app::Screen::Setup;
        app.setup_focus = 2;
        app.topics = Some(catalog());
        app.form.game_tag = Some(crate::tiktok::models::GameTag {
            id: 106,
            full_name: "Mobile Legends: Bang Bang".into(),
            short_name: "MLBB".into(),
            hashtag_ids: vec![5],
        });
        let commands = handle_key(&mut app, key(KeyCode::Delete));
        assert!(commands.is_empty());
        assert!(app.form.game_tag.is_none());
    }

    #[test]
    fn picker_backspace_empty_clears_game_tag() {
        let mut app = App::new(Config::default());
        app.topics = Some(catalog());
        app.form.game_tag = Some(crate::tiktok::models::GameTag {
            id: 106,
            full_name: "Mobile Legends: Bang Bang".into(),
            short_name: "MLBB".into(),
            hashtag_ids: vec![5],
        });
        app.open_topic_picker(TopicTarget::GameTag);
        let commands = handle_key(&mut app, key(KeyCode::Backspace));
        assert!(commands.is_empty());
        assert!(app.form.game_tag.is_none());
        assert!(app.overlay.is_none());
    }

    #[test]
    fn pgup_pgdn_scroll_setup_and_credentials() {
        let mut app = App::new(Config::default());
        app.screen = crate::app::Screen::Setup;
        app.setup_focus = 1;
        let _ = handle_key(&mut app, key(KeyCode::PageDown));
        assert_eq!(app.setup_scroll, 10);
        let _ = handle_key(&mut app, key(KeyCode::PageUp));
        assert_eq!(app.setup_scroll, 0);
        let _ = handle_key(&mut app, key(KeyCode::PageUp));
        assert_eq!(app.setup_scroll, 0);

        let mut creds = credentials_app();
        let _ = handle_key(&mut creds, key(KeyCode::PageDown));
        assert_eq!(creds.credentials_scroll, 10);
        let _ = handle_key(&mut creds, key(KeyCode::PageUp));
        assert_eq!(creds.credentials_scroll, 0);
    }
}
