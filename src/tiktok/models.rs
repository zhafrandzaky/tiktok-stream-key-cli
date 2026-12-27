use crate::tiktok::parse::RtmpCredentials;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topic {
    pub id: i64,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameTag {
    pub id: i64,
    pub full_name: String,
    pub short_name: String,
    pub hashtag_ids: Vec<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopicTab {
    Studio,
    General,
    Games,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TopicSearchItem {
    Topic(Topic),
    Game(GameTag),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TopicCatalog {
    pub studio: Vec<Topic>,
    pub general: Vec<Topic>,
    pub voice: Vec<Topic>,
    pub third_party: Vec<Topic>,
    pub games: Vec<GameTag>,
}

fn matches_query(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack
        .to_ascii_lowercase()
        .contains(&needle.to_ascii_lowercase())
}

impl TopicCatalog {
    pub fn search(&self, tab: TopicTab, query: &str) -> Vec<TopicSearchItem> {
        let needle = query.trim();
        match tab {
            TopicTab::Studio => self
                .studio
                .iter()
                .filter(|topic| matches_query(&topic.title, needle))
                .cloned()
                .map(TopicSearchItem::Topic)
                .collect(),
            TopicTab::General => self
                .general
                .iter()
                .filter(|topic| matches_query(&topic.title, needle))
                .cloned()
                .map(TopicSearchItem::Topic)
                .collect(),
            TopicTab::Games => self
                .games
                .iter()
                .filter(|game| {
                    matches_query(&game.full_name, needle)
                        || matches_query(&game.short_name, needle)
                })
                .cloned()
                .map(TopicSearchItem::Game)
                .collect(),
        }
    }

    pub fn topic_by_id(&self, id: i64) -> Option<Topic> {
        self.studio
            .iter()
            .chain(self.general.iter())
            .chain(self.voice.iter())
            .chain(self.third_party.iter())
            .find(|topic| topic.id == id)
            .cloned()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveStatus {
    Live,
    Offline,
    Suspended,
    LiveAndLeave,
    Unknown(i32),
}

impl LiveStatus {
    pub fn from_code(code: i32) -> Self {
        match code {
            1..=3 => LiveStatus::Live,
            0 | 4 => LiveStatus::Offline,
            -1 => LiveStatus::Suspended,
            -2 => LiveStatus::LiveAndLeave,
            other => LiveStatus::Unknown(other),
        }
    }

    pub fn is_live(self) -> bool {
        matches!(self, LiveStatus::Live)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomInfo {
    pub live_status: LiveStatus,
    pub last_room_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateRoomRequest {
    pub title: String,
    pub hashtag_id: Option<i64>,
    pub game_tag_id: Option<i64>,
    pub age_restricted_18: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnverifiedReason {
    TitleNotConfirmed,
    TopicNotConfirmed,
    AgeMayNotPersist,
    GameTagUnconfirmed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldStatus {
    Applied,
    Unverified(UnverifiedReason),
    NotRequested,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedSettings {
    pub title: FieldStatus,
    pub topic: FieldStatus,
    pub age_restricted: FieldStatus,
    pub game_tag: FieldStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomResult {
    pub room_id: String,
    pub credentials: RtmpCredentials,
    pub candidate_resolutions: Vec<String>,
    pub resolution_names: Vec<(String, String)>,
    pub hashtag: Option<Topic>,
    pub applied: AppliedSettings,
}

pub fn create_room_form(request: &CreateRoomRequest) -> Vec<(&'static str, String)> {
    let mut form = vec![("title", request.title.clone())];
    if let Some(id) = request.hashtag_id.filter(|id| *id > 0) {
        form.push(("hashtag_id", id.to_string()));
    }
    if let Some(id) = request.game_tag_id.filter(|id| *id > 0) {
        form.push(("game_tag_id", id.to_string()));
    }
    form.push((
        "age_restricted",
        if request.age_restricted_18 { "4" } else { "0" }.to_string(),
    ));
    form
}
