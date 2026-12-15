use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::{Participant, ParticipantPermissions};

/// The state of a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum CallState {
    Initialized,
    Joining,
    Joined,
    Leaving,
    Left,
}

/// What [`join()`](crate::CallClient::join) returns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct JoinData {
    pub call_config: CallConfig,
    pub meeting_session: MeetingSession,
    /// The participants, by session ID; this client is `"local"`.
    pub participants: HashMap<String, Participant>,
}

/// The current session of a meeting: it lasts while anyone is in the room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct MeetingSession {
    pub id: String,
}

/// The configuration of a call, from the room and the meeting token.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CallConfig {
    pub room_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_user_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    pub is_owner: bool,
    pub initial_camera_enabled: bool,
    pub initial_microphone_enabled: bool,
    pub recording_mode: RecordingMode,
    /// When the room expires, in seconds since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_expiration: Option<i64>,
    /// When the meeting token expires, in seconds since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_expiration: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_not_before: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_not_before: Option<i64>,
    pub eject_at_room_expiration: bool,
    pub eject_at_token_expiration: bool,
    pub permissions_on_join: ParticipantPermissions,
    #[serde(default)]
    pub default_streaming_endpoints: Vec<StreamingEndpoint>,
    pub terse_logging_enabled: bool,
}

/// How the room records calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum RecordingMode {
    Cloud,
    CloudAudioOnly,
    RawTracks,
    Local,
    Off,
    /// A mode this version doesn't know.
    #[serde(other)]
    Unknown,
}

/// A live streaming endpoint configured for the room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct StreamingEndpoint {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: StreamingEndpointKind,
    pub config: u32,
}

/// The kind of a [`StreamingEndpoint`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum StreamingEndpointKind {
    Hls,
    Rtmp,
    /// A kind this version doesn't know.
    #[serde(other)]
    Unknown,
}
