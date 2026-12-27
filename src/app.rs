use crate::config::{Config, Language, Theme};
use crate::events::{AppCommand, AppEvent, CopyTarget};
use crate::i18n::{tr, trf};
use crate::quality::{
    default_quality_index, guidance_text, quality_options, Orientation, QualityOption,
};
use crate::session::{SessionError, SessionSource, SourceStatus, VerifiedSession, VerifyError};
use crate::text_input::TextInput;
use crate::tiktok::client::ApiError;
use crate::tiktok::models::{
    CreateRoomRequest, GameTag, LiveStatus, RoomResult, Topic, TopicCatalog, TopicSearchItem,
    TopicTab,
};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Session,
    Setup,
    Credentials,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopicTarget {
    Topic,
    GameTag,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicPickerState {
    pub target: TopicTarget,
    pub tab: TopicTab,
    pub query: String,
    pub selected: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Overlay {
    None,
    TopicPicker(TopicPickerState),
    Settings,
    ConfirmEnd { room_id: String },
    ConfirmQuit,
    Help,
    Error(String),
}

impl Overlay {
    pub fn is_none(&self) -> bool {
        matches!(self, Overlay::None)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    pub kind: ToastKind,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TitleError {
    Empty,
    TooLong(usize),
}

#[derive(Debug, Clone, Default)]
pub struct BroadcastForm {
    pub title: TextInput,
    pub topic: Option<Topic>,
    pub game_tag: Option<GameTag>,
    pub age_restricted_18: bool,
    pub orientation: Orientation,
}

impl BroadcastForm {
    pub fn validate_title(&self) -> Result<String, TitleError> {
        let trimmed = self.title.value().trim();
        if trimmed.is_empty() {
            return Err(TitleError::Empty);
        }
        let count = trimmed.chars().count();
        if count > 100 {
            return Err(TitleError::TooLong(count));
        }
        Ok(trimmed.to_string())
    }

    pub fn to_request(&self, title: String) -> CreateRoomRequest {
        CreateRoomRequest {
            title,
            hashtag_id: self
                .topic
                .as_ref()
                .map(|topic| topic.id)
                .filter(|id| *id > 0),
            game_tag_id: self.game_tag.as_ref().map(|game| game.id),
            age_restricted_18: self.age_restricted_18,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveRoom {
    pub result: RoomResult,
    pub existing: bool,
    pub live_status: LiveStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceEntry {
    pub source: SessionSource,
    pub status: SourceStatus,
}

pub struct App {
    pub config: Config,
    pub screen: Screen,
    pub overlay: Overlay,
    pub sources: Vec<SourceEntry>,
    pub selected_source: usize,
    pub active_session: Option<VerifiedSession>,
    pub topics: Option<TopicCatalog>,
    pub form: BroadcastForm,
    pub form_error: Option<TitleError>,
    pub room: Option<LiveRoom>,
    pub selected_quality: usize,
    pub reveal_key: bool,
    pub setup_focus: usize,
    pub credentials_scroll: usize,
    pub setup_scroll: usize,
    pub toast: Option<Toast>,
    pub busy: bool,
    pub quit: bool,
    task_counter: u64,
    pending_check: Option<u64>,
    pending_verify: Option<u64>,
    pending_verify_source: Option<String>,
    pending_topics: Option<u64>,
    pending_create: Option<u64>,
    pending_status: Option<u64>,
    pending_end: Option<u64>,
    was_live_before_create: bool,
    last_verified_source: Option<String>,
    rate_limited_until: Option<Instant>,
}

impl App {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            screen: Screen::Session,
            overlay: Overlay::None,
            sources: Vec::new(),
            selected_source: 0,
            active_session: None,
            topics: None,
            form: BroadcastForm::default(),
            form_error: None,
            room: None,
            selected_quality: 0,
            reveal_key: false,
            setup_focus: 0,
            credentials_scroll: 0,
            setup_scroll: 0,
            toast: None,
            busy: false,
            quit: false,
            task_counter: 1,
            pending_check: None,
            pending_verify: None,
            pending_verify_source: None,
            pending_topics: None,
            pending_create: None,
            pending_status: None,
            pending_end: None,
            was_live_before_create: false,
            last_verified_source: None,
            rate_limited_until: None,
        }
    }

    pub fn is_creating(&self) -> bool {
        self.pending_create.is_some()
    }

    pub fn is_ending(&self) -> bool {
        self.pending_end.is_some()
    }

    pub fn is_rate_limited(&self) -> bool {
        self.is_rate_limited_at(Instant::now())
    }

    pub(crate) fn is_rate_limited_at(&self, now: Instant) -> bool {
        self.rate_limited_until.is_some_and(|until| now < until)
    }

    pub(crate) fn record_rate_limit_at(&mut self, retry_after: Option<u64>, now: Instant) -> u64 {
        let seconds = retry_after.filter(|seconds| *seconds > 0).unwrap_or(60);
        self.rate_limited_until = Some(now + Duration::from_secs(seconds));
        seconds
    }

    fn register_rate_limit_error(&mut self, error: &ApiError) -> bool {
        if let ApiError::RateLimited { retry_after, .. } = error {
            self.record_rate_limit_at(*retry_after, Instant::now());
            true
        } else {
            false
        }
    }

    fn warn_rate_limited(&mut self) {
        if self.is_rate_limited() {
            let message = tr(self.config.language, "errors.rate_limited").to_string();
            self.set_toast(ToastKind::Warning, message);
        }
    }

    fn action_blocked(&mut self) -> bool {
        if self.is_creating() || self.is_ending() {
            return true;
        }
        if self.is_rate_limited() {
            self.warn_rate_limited();
            return true;
        }
        false
    }

    fn next_task_id(&mut self) -> u64 {
        let id = self.task_counter;
        self.task_counter += 1;
        id
    }

    pub fn task_command_check_sources(&mut self) -> AppCommand {
        let task_id = self.next_task_id();
        self.pending_check = Some(task_id);
        for entry in &mut self.sources {
            entry.status = SourceStatus::Checking;
        }
        AppCommand::CheckSources { task_id }
    }

    pub fn select_highlighted_source(&mut self) -> Option<AppCommand> {
        if self.action_blocked() {
            return None;
        }
        let entry = self.sources.get(self.selected_source)?;
        let source = entry.source.clone();
        self.active_session = None;
        self.topics = None;
        self.room = None;
        self.overlay = Overlay::None;
        self.form_error = None;
        self.busy = true;
        self.pending_create = None;
        self.pending_status = None;
        self.pending_end = None;
        self.pending_topics = None;
        if let Some(entry) = self.sources.get_mut(self.selected_source) {
            entry.status = SourceStatus::Checking;
        }
        let task_id = self.next_task_id();
        self.pending_verify = Some(task_id);
        self.pending_verify_source = Some(source.id.clone());
        Some(AppCommand::VerifySource { task_id, source })
    }

    pub fn handle_event(&mut self, event: AppEvent) -> Vec<AppCommand> {
        let lang = self.config.language;
        match event {
            AppEvent::SourcesChecked { task_id, results } => {
                if self.pending_check != Some(task_id) {
                    return Vec::new();
                }
                self.pending_check = None;
                self.sources = results
                    .into_iter()
                    .map(|(source, status)| SourceEntry { source, status })
                    .collect();
                self.selected_source = self
                    .config
                    .last_source
                    .as_ref()
                    .and_then(|id| self.sources.iter().position(|entry| &entry.source.id == id))
                    .unwrap_or(0);
                if self.selected_source >= self.sources.len() {
                    self.selected_source = 0;
                }
                Vec::new()
            }
            AppEvent::SessionVerified { task_id, result } => {
                if self.pending_verify != Some(task_id) {
                    return Vec::new();
                }
                self.pending_verify = None;
                self.busy = false;
                match result {
                    Ok(session) => {
                        let source_id = session.source.id.clone();
                        let live_status = session.live_status;
                        let last_room_id = session.last_room_id.clone();
                        if self
                            .last_verified_source
                            .as_deref()
                            .is_some_and(|previous| previous != source_id)
                        {
                            self.form = BroadcastForm::default();
                        }
                        self.last_verified_source = Some(source_id.clone());
                        if let Some(entry) = self
                            .sources
                            .iter_mut()
                            .find(|entry| entry.source.id == source_id)
                        {
                            entry.status = SourceStatus::Verified {
                                live_status,
                                last_room_id,
                            };
                        }
                        self.config.last_source = Some(source_id);
                        let cookie = session.cookies.header.clone();
                        self.active_session = Some(session);
                        self.topics = None;
                        self.room = None;
                        self.screen = Screen::Setup;
                        self.overlay = Overlay::None;
                        self.form_error = None;
                        self.setup_focus = 0;
                        self.setup_scroll = 0;
                        self.credentials_scroll = 0;
                        self.pending_verify_source = None;
                        let topics_task = self.next_task_id();
                        self.pending_topics = Some(topics_task);
                        vec![
                            AppCommand::LoadTopics {
                                task_id: topics_task,
                                cookie,
                            },
                            AppCommand::SaveConfig,
                        ]
                    }
                    Err(error) => {
                        if let VerifyError::Api(api_error) = &error {
                            self.register_rate_limit_error(api_error);
                        }
                        let status = match &error {
                            VerifyError::Api(ApiError::SessionExpired { .. }) => {
                                SourceStatus::Expired
                            }
                            VerifyError::Session(SessionError::NoCookies) => {
                                SourceStatus::NotLoggedIn
                            }
                            _ => SourceStatus::Error(error.to_string()),
                        };
                        if let Some(source_id) = self.pending_verify_source.take() {
                            if let Some(entry) = self
                                .sources
                                .iter_mut()
                                .find(|entry| entry.source.id == source_id)
                            {
                                entry.status = status;
                            }
                        }
                        self.active_session = None;
                        self.topics = None;
                        self.room = None;
                        self.overlay = Overlay::Error(match &error {
                            VerifyError::Api(api_error) => api_error_message(lang, api_error),
                            VerifyError::Session(SessionError::NoCookies) => {
                                tr(lang, "errors.session_expired").to_string()
                            }
                            VerifyError::Session(SessionError::Extraction(message)) => {
                                message.clone()
                            }
                        });
                        Vec::new()
                    }
                }
            }
            AppEvent::TopicsLoaded { task_id, result } => {
                if self.pending_topics != Some(task_id) {
                    return Vec::new();
                }
                self.pending_topics = None;
                match result {
                    Ok(catalog) => self.topics = Some(catalog),
                    Err(error) => {
                        self.register_rate_limit_error(&error);
                        self.overlay = Overlay::Error(api_error_message(lang, &error));
                    }
                }
                Vec::new()
            }
            AppEvent::RoomCreated { task_id, result } => {
                if self.pending_create != Some(task_id) {
                    return Vec::new();
                }
                self.pending_create = None;
                self.busy = false;
                match result {
                    Ok(room) => {
                        let room_id = room.room_id.clone();
                        let options = quality_options(
                            &room.resolution_names,
                            &room.candidate_resolutions,
                            self.form.orientation,
                        );
                        self.selected_quality = default_quality_index(&options);
                        self.room = Some(LiveRoom {
                            result: room,
                            existing: self.was_live_before_create,
                            live_status: LiveStatus::Live,
                        });
                        if let Some(session) = self.active_session.as_mut() {
                            session.live_status = LiveStatus::Live;
                            session.last_room_id = Some(room_id.clone());
                            let source_id = session.source.id.clone();
                            if let Some(entry) = self
                                .sources
                                .iter_mut()
                                .find(|entry| entry.source.id == source_id)
                            {
                                entry.status = SourceStatus::Verified {
                                    live_status: LiveStatus::Live,
                                    last_room_id: Some(room_id),
                                };
                            }
                        }
                        self.screen = Screen::Credentials;
                        self.overlay = Overlay::None;
                        self.form_error = None;
                        self.reveal_key = false;
                        self.credentials_scroll = 0;
                        self.setup_scroll = 0;
                        self.pending_status = None;
                    }
                    Err(error) => {
                        self.register_rate_limit_error(&error);
                        self.overlay = Overlay::Error(api_error_message(lang, &error));
                    }
                }
                Vec::new()
            }
            AppEvent::StatusRefreshed { task_id, result } => {
                if self.pending_status != Some(task_id) {
                    return Vec::new();
                }
                self.pending_status = None;
                match result {
                    Ok(info) => {
                        if let Some(room) = self.room.as_mut() {
                            room.live_status = info.live_status;
                        }
                        if let Some(session) = self.active_session.as_mut() {
                            session.live_status = info.live_status;
                            if info.last_room_id.is_some() {
                                session.last_room_id = info.last_room_id.clone();
                            }
                            let source_id = session.source.id.clone();
                            let last_room_id = session.last_room_id.clone();
                            if let Some(entry) = self
                                .sources
                                .iter_mut()
                                .find(|entry| entry.source.id == source_id)
                            {
                                entry.status = SourceStatus::Verified {
                                    live_status: info.live_status,
                                    last_room_id,
                                };
                            }
                        }
                    }
                    Err(error) => {
                        self.register_rate_limit_error(&error);
                        self.toast = Some(Toast {
                            kind: ToastKind::Error,
                            message: api_error_message(lang, &error),
                        });
                    }
                }
                Vec::new()
            }
            AppEvent::StreamEnded { task_id, result } => {
                if self.pending_end != Some(task_id) {
                    return Vec::new();
                }
                self.pending_end = None;
                self.pending_status = None;
                self.busy = false;
                match result {
                    Ok(()) => {
                        if let Some(room) = self.room.as_mut() {
                            room.live_status = LiveStatus::Offline;
                        }
                        if let Some(session) = self.active_session.as_mut() {
                            session.live_status = LiveStatus::Offline;
                            let source_id = session.source.id.clone();
                            let last_room_id = session.last_room_id.clone();
                            if let Some(entry) = self
                                .sources
                                .iter_mut()
                                .find(|entry| entry.source.id == source_id)
                            {
                                entry.status = SourceStatus::Verified {
                                    live_status: LiveStatus::Offline,
                                    last_room_id,
                                };
                            }
                        }
                        self.toast = Some(Toast {
                            kind: ToastKind::Success,
                            message: tr(lang, "toast.stream_ended").to_string(),
                        });
                    }
                    Err(error) => {
                        self.register_rate_limit_error(&error);
                        self.overlay = Overlay::Error(api_error_message(lang, &error));
                    }
                }
                Vec::new()
            }
            AppEvent::CopyFinished { label, result } => {
                match result {
                    Ok(_) => {
                        self.toast = Some(Toast {
                            kind: ToastKind::Success,
                            message: copy_message(lang, label).to_string(),
                        });
                    }
                    Err(error) => {
                        self.overlay = Overlay::Error(trf(
                            lang,
                            "errors.clipboard",
                            &[("message", &error.to_string())],
                        ));
                    }
                }
                Vec::new()
            }
        }
    }

    pub fn validate_and_submit(&mut self) -> Option<AppCommand> {
        if self.action_blocked() {
            return None;
        }
        let (cookie, session_live) = {
            let session = self.active_session.as_ref()?;
            (session.cookies.header.clone(), session.live_status)
        };
        let title = match self.form.validate_title() {
            Ok(title) => title,
            Err(error) => {
                self.form_error = Some(error);
                return None;
            }
        };
        self.form_error = None;
        let task_id = self.next_task_id();
        self.pending_create = Some(task_id);
        self.busy = true;
        self.overlay = Overlay::None;
        self.was_live_before_create = session_live.is_live()
            || self
                .room
                .as_ref()
                .is_some_and(|room| room.live_status.is_live());
        let request = self.form.to_request(title);
        Some(AppCommand::CreateRoom {
            task_id,
            cookie,
            request,
        })
    }

    pub fn view_current_room(&mut self) -> Option<AppCommand> {
        if self.action_blocked() {
            return None;
        }
        let cookie = self.active_session.as_ref()?.cookies.header.clone();
        let title = self
            .form
            .validate_title()
            .unwrap_or_else(|_| "Live".to_string());
        let task_id = self.next_task_id();
        self.pending_create = Some(task_id);
        self.busy = true;
        self.overlay = Overlay::None;
        self.was_live_before_create = true;
        let request = self.form.to_request(title);
        Some(AppCommand::CreateRoom {
            task_id,
            cookie,
            request,
        })
    }

    pub fn refresh_status(&mut self) -> Option<AppCommand> {
        if self.action_blocked() {
            return None;
        }
        let cookie = self.active_session.as_ref()?.cookies.header.clone();
        let task_id = self.next_task_id();
        self.pending_status = Some(task_id);
        Some(AppCommand::RefreshStatus { task_id, cookie })
    }

    pub fn reload_topics(&mut self) -> Option<AppCommand> {
        if self.action_blocked() {
            return None;
        }
        let cookie = self.active_session.as_ref()?.cookies.header.clone();
        let task_id = self.next_task_id();
        self.pending_topics = Some(task_id);
        self.topics = None;
        Some(AppCommand::LoadTopics { task_id, cookie })
    }

    pub fn request_end_current(&mut self) {
        if self.action_blocked() {
            return;
        }
        if let Some(room) = self.room.as_ref() {
            self.overlay = Overlay::ConfirmEnd {
                room_id: room.result.room_id.clone(),
            };
        }
    }

    pub fn request_end_existing(&mut self) {
        if self.action_blocked() {
            return;
        }
        if let Some(session) = self.active_session.as_ref() {
            if let Some(room_id) = session.last_room_id.clone() {
                self.overlay = Overlay::ConfirmEnd { room_id };
            }
        }
    }

    pub fn confirm_end(&mut self) -> Option<AppCommand> {
        if self.is_creating() || self.is_ending() {
            return None;
        }
        if self.is_rate_limited() {
            self.warn_rate_limited();
            return None;
        }
        let Overlay::ConfirmEnd { room_id } = self.overlay.clone() else {
            return None;
        };
        let cookie = self.active_session.as_ref()?.cookies.header.clone();
        let task_id = self.next_task_id();
        self.pending_end = Some(task_id);
        self.pending_status = None;
        self.overlay = Overlay::None;
        self.busy = true;
        Some(AppCommand::EndStream {
            task_id,
            cookie,
            room_id,
        })
    }

    pub fn copy(&mut self, target: CopyTarget) -> Option<AppCommand> {
        let room = self.room.as_ref()?;
        let text = match target {
            CopyTarget::StreamKey => room.result.credentials.stream_key.clone(),
            CopyTarget::ServerUrl => room.result.credentials.server_url.clone(),
            CopyTarget::CombinedUrl => room.result.credentials.combined_url.clone(),
            CopyTarget::EncoderGuidance => self
                .selected_quality()
                .map(|option| guidance_text(&option))
                .unwrap_or_default(),
        };
        Some(AppCommand::Copy {
            label: target,
            text,
        })
    }

    pub fn open_topic_picker(&mut self, target: TopicTarget) {
        let tab = if target == TopicTarget::GameTag {
            TopicTab::Games
        } else {
            TopicTab::Studio
        };
        self.overlay = Overlay::TopicPicker(TopicPickerState {
            target,
            tab,
            query: String::new(),
            selected: 0,
        });
    }

    pub fn picker_items(&self) -> Vec<TopicSearchItem> {
        let Overlay::TopicPicker(state) = &self.overlay else {
            return Vec::new();
        };
        let Some(catalog) = &self.topics else {
            return Vec::new();
        };
        catalog.search(state.tab, &state.query)
    }

    pub fn move_picker_selection(&mut self, delta: i32) {
        let count = match &self.overlay {
            Overlay::TopicPicker(state) => self
                .topics
                .as_ref()
                .map(|catalog| catalog.search(state.tab, &state.query).len())
                .unwrap_or(0),
            _ => return,
        };
        if let Overlay::TopicPicker(state) = &mut self.overlay {
            if count == 0 {
                state.selected = 0;
            } else {
                state.selected =
                    (state.selected as i32 + delta).clamp(0, count as i32 - 1) as usize;
            }
        }
    }

    pub fn set_picker_tab(&mut self, tab: TopicTab) {
        if let Overlay::TopicPicker(state) = &mut self.overlay {
            state.tab = tab;
            state.selected = 0;
        }
    }

    pub fn push_picker_char(&mut self, ch: char) {
        if let Overlay::TopicPicker(state) = &mut self.overlay {
            state.query.push(ch);
            state.selected = 0;
        }
    }

    pub fn pop_picker_char(&mut self) {
        if let Overlay::TopicPicker(state) = &mut self.overlay {
            state.query.pop();
            state.selected = 0;
        }
    }

    pub fn select_picker_item(&mut self) {
        let item = {
            let selected = match &self.overlay {
                Overlay::TopicPicker(state) => state.selected,
                _ => return,
            };
            self.picker_items().into_iter().nth(selected)
        };
        let Some(item) = item else {
            return;
        };
        match item {
            TopicSearchItem::Topic(topic) => {
                self.form.topic = if topic.id == 0 { None } else { Some(topic) };
            }
            TopicSearchItem::Game(game) => {
                if self.form.topic.is_none() {
                    if let Some(first) = game.hashtag_ids.first().copied() {
                        if let Some(topic) = self
                            .topics
                            .as_ref()
                            .and_then(|catalog| catalog.topic_by_id(first))
                        {
                            self.form.topic = Some(topic);
                        }
                    }
                }
                self.form.game_tag = Some(game);
            }
        }
        self.overlay = Overlay::None;
    }

    pub fn close_overlay(&mut self) {
        self.overlay = Overlay::None;
    }

    pub fn clear_game_tag(&mut self) {
        self.form.game_tag = None;
    }

    pub fn scroll_setup(&mut self, delta: i32) {
        self.setup_scroll = (self.setup_scroll as i32 + delta).clamp(0, 10_000) as usize;
    }

    pub fn scroll_credentials(&mut self, delta: i32) {
        self.credentials_scroll =
            (self.credentials_scroll as i32 + delta).clamp(0, 10_000) as usize;
    }

    pub fn back_to_session(&mut self) {
        if self.is_creating() || self.is_ending() {
            return;
        }
        self.active_session = None;
        self.topics = None;
        self.room = None;
        self.screen = Screen::Session;
        self.overlay = Overlay::None;
        self.busy = false;
        self.pending_create = None;
        self.pending_status = None;
        self.pending_end = None;
        self.pending_topics = None;
        self.setup_scroll = 0;
        self.credentials_scroll = 0;
    }

    pub fn selected_quality_options(&self) -> Vec<QualityOption> {
        let Some(room) = self.room.as_ref() else {
            return Vec::new();
        };
        quality_options(
            &room.result.resolution_names,
            &room.result.candidate_resolutions,
            self.form.orientation,
        )
    }

    pub fn selected_quality(&self) -> Option<QualityOption> {
        let options = self.selected_quality_options();
        if options.is_empty() {
            return None;
        }
        let index = self.selected_quality.min(options.len() - 1);
        options.get(index).cloned()
    }

    pub fn cycle_quality(&mut self, delta: i32) {
        let len = self.selected_quality_options().len();
        if len == 0 {
            self.selected_quality = 0;
            return;
        }
        self.selected_quality =
            (self.selected_quality as i32 + delta).clamp(0, len as i32 - 1) as usize;
    }

    pub fn set_toast(&mut self, kind: ToastKind, message: String) {
        self.toast = Some(Toast { kind, message });
    }

    pub fn set_language(&mut self, language: Language) -> AppCommand {
        self.config.language = language;
        AppCommand::SaveConfig
    }

    pub fn set_theme(&mut self, theme: Theme) -> AppCommand {
        self.config.theme = theme;
        AppCommand::SaveConfig
    }

    pub fn toggle_reveal(&mut self) {
        self.reveal_key = !self.reveal_key;
    }

    pub fn toggle_age(&mut self) {
        self.form.age_restricted_18 = !self.form.age_restricted_18;
    }

    pub fn toggle_orientation(&mut self) {
        self.form.orientation = match self.form.orientation {
            Orientation::Portrait => Orientation::Landscape,
            Orientation::Landscape => Orientation::Portrait,
        };
    }

    pub fn request_quit(&mut self) {
        if self.is_creating() || self.is_ending() {
            return;
        }
        if self.live_status().is_some_and(|status| status.is_live()) {
            self.overlay = Overlay::ConfirmQuit;
        } else {
            self.quit = true;
            self.overlay = Overlay::None;
        }
    }

    pub fn confirm_quit(&mut self) {
        self.quit = true;
        self.overlay = Overlay::None;
    }

    pub fn live_status(&self) -> Option<LiveStatus> {
        self.room.as_ref().map(|room| room.live_status).or_else(|| {
            self.active_session
                .as_ref()
                .map(|session| session.live_status)
        })
    }
}

fn api_error_message(lang: Language, error: &ApiError) -> String {
    match error {
        ApiError::SessionExpired { .. } => tr(lang, "errors.session_expired").to_string(),
        ApiError::RateLimited {
            retry_after: Some(seconds),
            message,
        } => {
            let seconds = seconds.to_string();
            format!(
                "{} {}",
                trf(lang, "errors.rate_limited_wait", &[("seconds", &seconds)]),
                message
            )
        }
        ApiError::RateLimited {
            retry_after: None,
            message,
        } => format!("{} {}", tr(lang, "errors.rate_limited"), message),
        ApiError::Timeout => tr(lang, "errors.timeout").to_string(),
        ApiError::Network(_) => tr(lang, "errors.network").to_string(),
        ApiError::InvalidResponse(_) => tr(lang, "errors.invalid_response").to_string(),
        ApiError::Api { message, .. } => {
            format!("{} {}", tr(lang, "errors.api_error"), message)
        }
        ApiError::Http { status } => format!("{} (HTTP {status})", tr(lang, "errors.api_error")),
    }
}

fn copy_message(lang: Language, label: CopyTarget) -> String {
    let key = match label {
        CopyTarget::StreamKey => "toast.copied_key",
        CopyTarget::ServerUrl => "toast.copied_server",
        CopyTarget::CombinedUrl => "toast.copied_url",
        CopyTarget::EncoderGuidance => "toast.copied_guidance",
    };
    tr(lang, key).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, Language, Theme};
    use crate::events::{AppCommand, AppEvent, CopyTarget};
    use crate::quality::Orientation;
    use crate::session::cookies::SessionCookies;
    use crate::session::discover::{BrowserKind, SessionSource};
    use crate::session::{SourceStatus, VerifiedSession, VerifyError};
    use crate::tiktok::client::ApiError;
    use crate::tiktok::models::*;
    use crate::tiktok::parse::RtmpCredentials;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    fn source(id: &str) -> SessionSource {
        SessionSource {
            id: id.into(),
            browser: BrowserKind::Firefox,
            profile_name: id.into(),
            profile_dir: PathBuf::from("/tmp/none"),
            cookie_db: PathBuf::from("/tmp/none/cookies.sqlite"),
        }
    }

    fn session(id: &str, cookie: &str, live: LiveStatus, room: Option<&str>) -> VerifiedSession {
        VerifiedSession {
            source: source(id),
            cookies: SessionCookies {
                header: cookie.into(),
            },
            live_status: live,
            last_room_id: room.map(str::to_string),
            account_handle: None,
        }
    }

    fn topic(id: i64, title: &str) -> Topic {
        Topic {
            id,
            title: title.into(),
        }
    }

    fn room_result() -> RoomResult {
        RoomResult {
            room_id: "7724".into(),
            credentials: RtmpCredentials {
                server_url: "rtmp://host/stage".into(),
                stream_key: "stream-secret?sign=1".into(),
                combined_url: "rtmp://host/stage/stream-secret?sign=1".into(),
            },
            candidate_resolutions: vec!["SD1".into(), "HD1".into()],
            resolution_names: vec![
                ("AUTO".into(), "Auto".into()),
                ("HD1".into(), "720p".into()),
            ],
            hashtag: Some(topic(43, "News & Event")),
            applied: AppliedSettings {
                title: FieldStatus::Unverified(UnverifiedReason::TitleNotConfirmed),
                topic: FieldStatus::Applied,
                age_restricted: FieldStatus::Applied,
                game_tag: FieldStatus::NotRequested,
            },
        }
    }

    fn catalog() -> TopicCatalog {
        TopicCatalog {
            studio: vec![topic(5, "Gaming"), topic(7, "Music")],
            general: vec![topic(43, "News & Event")],
            voice: vec![],
            third_party: vec![],
            games: vec![GameTag {
                id: 106,
                full_name: "Mobile Legends: Bang Bang".into(),
                short_name: "MLBB".into(),
                hashtag_ids: vec![5],
            }],
        }
    }

    fn task_id(cmd: &AppCommand) -> u64 {
        match cmd {
            AppCommand::CheckSources { task_id }
            | AppCommand::VerifySource { task_id, .. }
            | AppCommand::LoadTopics { task_id, .. }
            | AppCommand::CreateRoom { task_id, .. }
            | AppCommand::RefreshStatus { task_id, .. }
            | AppCommand::EndStream { task_id, .. } => *task_id,
            other => panic!("command has no task id: {other:?}"),
        }
    }

    fn app_with_sources(ids: &[&str]) -> App {
        let mut app = App::new(Config::default());
        let cmd = app.task_command_check_sources();
        let task_id = task_id(&cmd);
        let results = ids
            .iter()
            .map(|id| (source(id), SourceStatus::NotLoggedIn))
            .collect();
        app.handle_event(AppEvent::SourcesChecked { task_id, results });
        app
    }

    #[test]
    fn title_validation_counts_unicode_chars_and_trims() {
        let mut form = BroadcastForm::default();
        form.title.insert_str(&"😀".repeat(100));
        assert_eq!(form.validate_title().unwrap().chars().count(), 100);
        form.title.insert_char('😀');
        assert_eq!(form.validate_title(), Err(TitleError::TooLong(101)));
        form.title.set_value("   ");
        assert_eq!(form.validate_title(), Err(TitleError::Empty));
        form.title.set_value("  hello  ");
        assert_eq!(form.validate_title().unwrap(), "hello");
    }

    #[test]
    fn last_source_preselects_row_without_auto_using_session() {
        let mut app = App::new(Config {
            last_source: Some("chrome:Work".into()),
            ..Config::default()
        });
        let cmd = app.task_command_check_sources();
        let task_id = task_id(&cmd);
        app.handle_event(AppEvent::SourcesChecked {
            task_id,
            results: vec![
                (source("firefox:a"), SourceStatus::NotLoggedIn),
                (
                    source("chrome:Work"),
                    SourceStatus::Verified {
                        live_status: LiveStatus::Offline,
                        last_room_id: None,
                    },
                ),
            ],
        });
        assert_eq!(app.selected_source, 1);
        assert!(app.active_session.is_none());
        assert_eq!(app.screen, Screen::Session);
    }

    #[test]
    fn selecting_source_clears_previous_active_session() {
        let mut app = app_with_sources(&["firefox:a"]);
        app.active_session = Some(session(
            "firefox:a",
            "sessionid=old",
            LiveStatus::Offline,
            None,
        ));
        app.topics = Some(catalog());
        app.room = Some(LiveRoom {
            result: room_result(),
            existing: false,
            live_status: LiveStatus::Live,
        });
        let cmd = app.select_highlighted_source().unwrap();
        assert!(matches!(cmd, AppCommand::VerifySource { source, .. } if source.id == "firefox:a"));
        assert!(app.active_session.is_none());
        assert!(app.topics.is_none());
        assert!(app.room.is_none());
        assert_eq!(app.sources[0].status, SourceStatus::Checking);
    }

    #[test]
    fn failed_verification_leaves_no_active_session_and_marks_expired() {
        let mut app = app_with_sources(&["firefox:a"]);
        let cmd = app.select_highlighted_source().unwrap();
        let task_id = task_id(&cmd);
        app.handle_event(AppEvent::SessionVerified {
            task_id,
            result: Err(VerifyError::Api(ApiError::SessionExpired { code: 2000 })),
        });
        assert!(app.active_session.is_none());
        assert_eq!(app.sources[0].status, SourceStatus::Expired);
        assert_eq!(app.screen, Screen::Session);
        assert!(matches!(app.overlay, Overlay::Error(_)));
    }

    #[test]
    fn stale_verify_result_is_ignored() {
        let mut app = app_with_sources(&["firefox:a", "chrome:Work"]);
        let first = app.select_highlighted_source().unwrap();
        let first_id = task_id(&first);
        app.selected_source = 1;
        let second = app.select_highlighted_source().unwrap();
        assert_ne!(first_id, task_id(&second));
        app.handle_event(AppEvent::SessionVerified {
            task_id: first_id,
            result: Ok(session(
                "firefox:a",
                "sessionid=a",
                LiveStatus::Offline,
                None,
            )),
        });
        assert!(app.active_session.is_none());
        assert_eq!(app.screen, Screen::Session);
        assert_eq!(app.sources[0].status, SourceStatus::Checking);
    }

    #[test]
    fn topics_loaded_populates_catalog() {
        let mut app = App::new(Config::default());
        app.active_session = Some(session(
            "firefox:a",
            "sessionid=a",
            LiveStatus::Offline,
            None,
        ));
        let cmd = app.reload_topics().unwrap();
        let task_id = task_id(&cmd);
        app.handle_event(AppEvent::TopicsLoaded {
            task_id,
            result: Ok(catalog()),
        });
        assert_eq!(app.topics.as_ref().unwrap().studio.len(), 2);
    }

    #[test]
    fn successful_verify_requests_topics_and_persists_config() {
        let mut app = app_with_sources(&["firefox:a"]);
        let cmd = app.select_highlighted_source().unwrap();
        let task_id = task_id(&cmd);
        let commands = app.handle_event(AppEvent::SessionVerified {
            task_id,
            result: Ok(session(
                "firefox:a",
                "sessionid=new",
                LiveStatus::Offline,
                None,
            )),
        });
        assert_eq!(app.screen, Screen::Setup);
        assert_eq!(app.config.last_source.as_deref(), Some("firefox:a"));
        assert!(app.overlay.is_none());
        assert!(commands.iter().any(|c| matches!(c, AppCommand::SaveConfig)));
        assert!(commands.iter().any(|c| matches!(
            c,
            AppCommand::LoadTopics { cookie, .. } if cookie == "sessionid=new"
        )));
    }

    #[test]
    fn successful_switch_resets_form_for_new_account() {
        let mut app = app_with_sources(&["firefox:a", "chrome:Work"]);
        let first = app.select_highlighted_source().unwrap();
        app.handle_event(AppEvent::SessionVerified {
            task_id: task_id(&first),
            result: Ok(session(
                "firefox:a",
                "sessionid=a",
                LiveStatus::Offline,
                None,
            )),
        });
        app.form.title.set_value("kept title");
        app.selected_source = 1;
        let second = app.select_highlighted_source().unwrap();
        app.handle_event(AppEvent::SessionVerified {
            task_id: task_id(&second),
            result: Ok(session(
                "chrome:Work",
                "sessionid=b",
                LiveStatus::Offline,
                None,
            )),
        });
        assert_eq!(app.form.title.value(), "");
    }

    #[test]
    fn reload_topics_emits_load_topics_with_active_cookie() {
        let mut app = App::new(Config::default());
        app.active_session = Some(session(
            "firefox:a",
            "sessionid=abc",
            LiveStatus::Offline,
            None,
        ));
        let cmd = app.reload_topics().unwrap();
        assert!(matches!(cmd, AppCommand::LoadTopics { cookie, .. } if cookie == "sessionid=abc"));
    }

    #[test]
    fn back_to_session_clears_active_session() {
        let mut app = App::new(Config::default());
        app.active_session = Some(session(
            "firefox:a",
            "sessionid=abc",
            LiveStatus::Offline,
            None,
        ));
        app.topics = Some(catalog());
        app.room = Some(LiveRoom {
            result: room_result(),
            existing: false,
            live_status: LiveStatus::Live,
        });
        app.screen = Screen::Credentials;
        app.back_to_session();
        assert!(app.active_session.is_none());
        assert!(app.topics.is_none());
        assert!(app.room.is_none());
        assert_eq!(app.screen, Screen::Session);
        assert!(app.overlay.is_none());
    }

    #[test]
    fn room_created_sets_credentials_and_quality_default() {
        let mut app = App::new(Config::default());
        app.active_session = Some(session(
            "firefox:a",
            "sessionid=abc",
            LiveStatus::Offline,
            None,
        ));
        app.form.title.set_value("Hello");
        let cmd = app.validate_and_submit().unwrap();
        let task_id = task_id(&cmd);
        assert!(app.busy);
        app.handle_event(AppEvent::RoomCreated {
            task_id,
            result: Ok(room_result()),
        });
        assert_eq!(app.screen, Screen::Credentials);
        assert!(!app.busy);
        assert!(app.overlay.is_none());
        let room = app.room.as_ref().unwrap();
        assert_eq!(room.live_status, LiveStatus::Live);
        assert!(!room.existing);
        assert_eq!(app.selected_quality, 0);
        assert_eq!(app.selected_quality().unwrap().key, "AUTO");
    }

    #[test]
    fn room_create_validates_title_before_sending() {
        let mut app = App::new(Config::default());
        app.active_session = Some(session(
            "firefox:a",
            "sessionid=abc",
            LiveStatus::Offline,
            None,
        ));
        app.form.title.set_value("   ");
        assert!(app.validate_and_submit().is_none());
        assert_eq!(app.form_error, Some(TitleError::Empty));
        assert!(!app.busy);
        app.form.title.set_value("Valid title");
        let cmd = app.validate_and_submit().unwrap();
        assert!(
            matches!(cmd, AppCommand::CreateRoom { request, .. } if request.title == "Valid title")
        );
    }

    #[test]
    fn confirm_end_only_sends_after_confirmation() {
        let mut app = App::new(Config::default());
        app.active_session = Some(session(
            "firefox:a",
            "sessionid=abc",
            LiveStatus::Live,
            Some("7724"),
        ));
        app.room = Some(LiveRoom {
            result: room_result(),
            existing: false,
            live_status: LiveStatus::Live,
        });
        app.request_end_current();
        assert_eq!(
            app.overlay,
            Overlay::ConfirmEnd {
                room_id: "7724".into()
            }
        );
        let cmd = app.confirm_end().unwrap();
        assert!(matches!(cmd, AppCommand::EndStream { room_id, .. } if room_id == "7724"));
        assert!(app.overlay.is_none());
    }

    #[test]
    fn end_stream_failure_keeps_live_status_and_success_marks_offline() {
        let mut app = App::new(Config::default());
        app.active_session = Some(session(
            "firefox:a",
            "sessionid=abc",
            LiveStatus::Live,
            Some("7724"),
        ));
        app.room = Some(LiveRoom {
            result: room_result(),
            existing: false,
            live_status: LiveStatus::Live,
        });
        app.request_end_current();
        let first = app.confirm_end().unwrap();
        app.handle_event(AppEvent::StreamEnded {
            task_id: task_id(&first),
            result: Err(ApiError::Timeout),
        });
        assert_eq!(app.room.as_ref().unwrap().live_status, LiveStatus::Live);
        assert!(matches!(app.overlay, Overlay::Error(_)));
        app.close_overlay();
        app.request_end_current();
        let second = app.confirm_end().unwrap();
        app.handle_event(AppEvent::StreamEnded {
            task_id: task_id(&second),
            result: Ok(()),
        });
        assert_eq!(app.room.as_ref().unwrap().live_status, LiveStatus::Offline);
        assert_eq!(
            app.active_session.as_ref().unwrap().live_status,
            LiveStatus::Offline
        );
        assert_eq!(app.toast.as_ref().unwrap().kind, ToastKind::Success);
    }

    #[test]
    fn copy_targets_return_expected_text() {
        let mut app = App::new(Config::default());
        app.room = Some(LiveRoom {
            result: room_result(),
            existing: false,
            live_status: LiveStatus::Live,
        });
        app.selected_quality = 0;
        assert!(matches!(
            app.copy(CopyTarget::StreamKey).unwrap(),
            AppCommand::Copy { label: CopyTarget::StreamKey, text } if text == "stream-secret?sign=1"
        ));
        assert!(matches!(
            app.copy(CopyTarget::ServerUrl).unwrap(),
            AppCommand::Copy { label: CopyTarget::ServerUrl, text } if text == "rtmp://host/stage"
        ));
        assert!(matches!(
            app.copy(CopyTarget::CombinedUrl).unwrap(),
            AppCommand::Copy { label: CopyTarget::CombinedUrl, text } if text.ends_with("stream-secret?sign=1")
        ));
        assert!(matches!(
            app.copy(CopyTarget::EncoderGuidance).unwrap(),
            AppCommand::Copy { label: CopyTarget::EncoderGuidance, text } if text == "1080 × 1920 (portrait) · 60 fps · 6000 kbps CBR · keyframe 1s"
        ));
    }

    #[test]
    fn game_selection_sets_fallback_topic_from_catalog_without_overwriting_existing() {
        let mut app = App::new(Config::default());
        app.topics = Some(catalog());
        app.open_topic_picker(TopicTarget::GameTag);
        assert!(matches!(
            &app.overlay,
            Overlay::TopicPicker(state) if state.tab == TopicTab::Games
        ));
        app.push_picker_char('m');
        app.push_picker_char('l');
        assert_eq!(app.picker_items().len(), 1);
        app.select_picker_item();
        assert_eq!(app.form.game_tag.as_ref().unwrap().id, 106);
        assert_eq!(app.form.topic.as_ref().unwrap().id, 5);
        assert!(app.overlay.is_none());

        app.form.topic = Some(topic(7, "Music"));
        app.open_topic_picker(TopicTarget::GameTag);
        app.select_picker_item();
        assert_eq!(app.form.topic.as_ref().unwrap().id, 7);
    }

    #[test]
    fn language_and_theme_changes_return_save_config() {
        let mut app = App::new(Config::default());
        assert!(matches!(
            app.set_language(Language::Id),
            AppCommand::SaveConfig
        ));
        assert_eq!(app.config.language, Language::Id);
        assert!(matches!(
            app.set_theme(Theme::Light),
            AppCommand::SaveConfig
        ));
        assert_eq!(app.config.theme, Theme::Light);
    }

    #[test]
    fn quit_with_live_room_requires_confirmation() {
        let mut app = App::new(Config::default());
        app.room = Some(LiveRoom {
            result: room_result(),
            existing: false,
            live_status: LiveStatus::Live,
        });
        app.request_quit();
        assert!(!app.quit);
        assert_eq!(app.overlay, Overlay::ConfirmQuit);
        app.confirm_quit();
        assert!(app.quit);

        let mut idle = App::new(Config::default());
        idle.request_quit();
        assert!(idle.quit);
    }

    #[test]
    fn picker_navigation_clamps_and_tab_switch_resets_selection() {
        let mut app = App::new(Config::default());
        app.topics = Some(catalog());
        app.open_topic_picker(TopicTarget::Topic);
        app.move_picker_selection(10);
        assert_eq!(app.picker_items().len(), 2);
        let selected = match &app.overlay {
            Overlay::TopicPicker(state) => state.selected,
            _ => panic!(),
        };
        assert_eq!(selected, 1);
        app.set_picker_tab(TopicTab::General);
        let selected = match &app.overlay {
            Overlay::TopicPicker(state) => state.selected,
            _ => panic!(),
        };
        assert_eq!(selected, 0);
        let _ = Orientation::Portrait;
    }

    #[test]
    fn double_submit_and_navigation_are_blocked_while_create_pending() {
        let mut app = App::new(Config::default());
        app.screen = Screen::Setup;
        app.sources = vec![SourceEntry {
            source: source("firefox:a"),
            status: SourceStatus::Verified {
                live_status: LiveStatus::Offline,
                last_room_id: None,
            },
        }];
        app.active_session = Some(session(
            "firefox:a",
            "sessionid=abc",
            LiveStatus::Offline,
            None,
        ));
        app.form.title.set_value("Hello");
        let first = app.validate_and_submit().unwrap();
        assert!(matches!(first, AppCommand::CreateRoom { .. }));
        assert!(app.is_creating());
        assert!(app.validate_and_submit().is_none());
        assert!(app.view_current_room().is_none());
        assert!(app.select_highlighted_source().is_none());
        app.back_to_session();
        assert_eq!(app.screen, Screen::Setup);
        assert!(app.active_session.is_some());
        app.request_quit();
        assert!(!app.quit);
        assert!(app.overlay.is_none());
    }

    #[test]
    fn stale_status_refresh_after_confirmed_end_does_not_revert_live_status() {
        let mut app = App::new(Config::default());
        app.sources = vec![SourceEntry {
            source: source("firefox:a"),
            status: SourceStatus::Verified {
                live_status: LiveStatus::Live,
                last_room_id: Some("7724".into()),
            },
        }];
        app.active_session = Some(session(
            "firefox:a",
            "sessionid=abc",
            LiveStatus::Live,
            Some("7724"),
        ));
        app.room = Some(LiveRoom {
            result: room_result(),
            existing: false,
            live_status: LiveStatus::Live,
        });
        let refresh = app.refresh_status().unwrap();
        let refresh_id = task_id(&refresh);
        app.request_end_current();
        let end = app.confirm_end().unwrap();
        let end_id = task_id(&end);
        assert!(app.refresh_status().is_none());
        app.handle_event(AppEvent::StreamEnded {
            task_id: end_id,
            result: Ok(()),
        });
        app.handle_event(AppEvent::StatusRefreshed {
            task_id: refresh_id,
            result: Ok(RoomInfo {
                live_status: LiveStatus::Live,
                last_room_id: Some("7724".into()),
            }),
        });
        assert_eq!(app.room.as_ref().unwrap().live_status, LiveStatus::Offline);
        assert_eq!(
            app.active_session.as_ref().unwrap().live_status,
            LiveStatus::Offline
        );
        assert_eq!(
            app.sources[0].status,
            SourceStatus::Verified {
                live_status: LiveStatus::Offline,
                last_room_id: Some("7724".into())
            }
        );
    }

    #[test]
    fn game_tag_can_be_cleared() {
        let mut app = App::new(Config::default());
        app.form.game_tag = Some(GameTag {
            id: 106,
            full_name: "Mobile Legends: Bang Bang".into(),
            short_name: "MLBB".into(),
            hashtag_ids: vec![5],
        });
        app.clear_game_tag();
        assert!(app.form.game_tag.is_none());
    }

    #[test]
    fn rate_limit_message_includes_retry_after_and_blocks_requests() {
        let mut app = App::new(Config::default());
        app.active_session = Some(session(
            "firefox:a",
            "sessionid=abc",
            LiveStatus::Offline,
            None,
        ));
        app.form.title.set_value("Hello");
        let cmd = app.reload_topics().unwrap();
        let tid = task_id(&cmd);
        app.handle_event(AppEvent::TopicsLoaded {
            task_id: tid,
            result: Err(ApiError::RateLimited {
                retry_after: Some(60),
                message: "slow down".into(),
            }),
        });
        assert!(app.is_rate_limited());
        let message = match &app.overlay {
            Overlay::Error(message) => message.clone(),
            _ => panic!("expected error overlay"),
        };
        assert!(message.contains("60"), "message was: {message}");
        assert!(message.contains("slow down"), "message was: {message}");
        assert!(app.validate_and_submit().is_none());
        assert!(app.reload_topics().is_none());
        app.room = Some(LiveRoom {
            result: room_result(),
            existing: false,
            live_status: LiveStatus::Live,
        });
        assert!(app.refresh_status().is_none());
        app.close_overlay();
        app.request_end_current();
        assert!(app.overlay.is_none());
        app.overlay = Overlay::ConfirmEnd {
            room_id: "7724".into(),
        };
        assert!(app.confirm_end().is_none());
        assert!(matches!(app.overlay, Overlay::ConfirmEnd { .. }));
    }

    #[test]
    fn rate_limit_cooldown_expires_at_retry_after_boundary() {
        let mut app = App::new(Config::default());
        let now = Instant::now();
        app.record_rate_limit_at(Some(30), now);
        assert!(app.is_rate_limited_at(now));
        assert!(app.is_rate_limited_at(now + Duration::from_secs(29)));
        assert!(!app.is_rate_limited_at(now + Duration::from_secs(30)));
    }
}
