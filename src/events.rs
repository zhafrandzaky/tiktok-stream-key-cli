use crate::clipboard::{ClipboardError, CopyMethod};
use crate::session::{SessionSource, SourceStatus, VerifiedSession, VerifyError};
use crate::tiktok::client::ApiError;
use crate::tiktok::models::{CreateRoomRequest, RoomInfo, RoomResult, TopicCatalog};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyTarget {
    StreamKey,
    ServerUrl,
    CombinedUrl,
    EncoderGuidance,
}

#[derive(Debug, Clone)]
pub enum AppCommand {
    CheckSources {
        task_id: u64,
    },
    VerifySource {
        task_id: u64,
        source: SessionSource,
    },
    LoadTopics {
        task_id: u64,
        cookie: String,
    },
    CreateRoom {
        task_id: u64,
        cookie: String,
        request: CreateRoomRequest,
    },
    RefreshStatus {
        task_id: u64,
        cookie: String,
    },
    EndStream {
        task_id: u64,
        cookie: String,
        room_id: String,
    },
    Copy {
        label: CopyTarget,
        text: String,
    },
    SaveConfig,
}

#[derive(Debug)]
pub enum AppEvent {
    SourcesChecked {
        task_id: u64,
        results: Vec<(SessionSource, SourceStatus)>,
    },
    SessionVerified {
        task_id: u64,
        result: Result<VerifiedSession, VerifyError>,
    },
    TopicsLoaded {
        task_id: u64,
        result: Result<TopicCatalog, ApiError>,
    },
    RoomCreated {
        task_id: u64,
        result: Result<RoomResult, ApiError>,
    },
    StatusRefreshed {
        task_id: u64,
        result: Result<RoomInfo, ApiError>,
    },
    StreamEnded {
        task_id: u64,
        result: Result<(), ApiError>,
    },
    CopyFinished {
        label: CopyTarget,
        result: Result<CopyMethod, ClipboardError>,
    },
}
