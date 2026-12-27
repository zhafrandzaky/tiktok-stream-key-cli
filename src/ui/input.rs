use crate::app::{App, Overlay, Screen};
use crate::events::AppCommand;
use crate::tiktok::models::TopicTab;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn is_text_input_focused(app: &App) -> bool {
    app.screen == Screen::Setup && app.setup_focus == 0
}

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

fn handle_overlay_key(app: &mut App, key: KeyEvent) -> Vec<AppCommand> {
    if matches!(app.overlay, Overlay::TopicPicker(_)) {
        match key.code {
            KeyCode::Esc => app.close_overlay(),
            KeyCode::Enter => app.select_picker_item(),
            KeyCode::Backspace => app.pop_picker_char(),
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
        return Vec::new();
    }
    match key.code {
        KeyCode::Esc => app.close_overlay(),
        KeyCode::Enter => {
            if matches!(app.overlay, Overlay::Error(_)) {
                app.close_overlay();
            }
        }
        _ => {}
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
            vec![app.task_command_check_sources()]
        }
        _ => Vec::new(),
    }
}

pub fn handle_key(app: &mut App, key: KeyEvent) -> Vec<AppCommand> {
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        app.request_quit();
        return Vec::new();
    }
    if !matches!(app.overlay, Overlay::None) {
        return handle_overlay_key(app, key);
    }
    if is_text_input_focused(app) {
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
        Screen::Setup | Screen::Credentials => Vec::new(),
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
}
