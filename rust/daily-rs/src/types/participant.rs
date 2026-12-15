use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// A participant in the call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Participant {
    /// The participant's session ID, which identifies it in this call.
    pub id: String,
    pub info: ParticipantInfo,
    pub media: ParticipantMedia,
}

/// A participant who left the call: the media is gone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct LeftParticipant {
    pub id: String,
    pub info: ParticipantInfo,
}

/// Who a participant is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ParticipantInfo {
    pub is_local: bool,
    pub is_owner: bool,
    /// When the participant joined, in seconds since the Unix epoch.
    pub joined_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_name: Option<String>,
    /// Missing until the participant has fully joined.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permissions: Option<ParticipantPermissions>,
}

/// The state of a participant's tracks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ParticipantMedia {
    pub camera: MediaInfo,
    pub microphone: MediaInfo,
    pub screen_video: MediaInfo,
    pub screen_audio: MediaInfo,
    /// Custom video tracks, by name.
    #[serde(default)]
    pub custom_video: HashMap<String, MediaInfo>,
    /// Custom audio tracks, by name.
    #[serde(default)]
    pub custom_audio: HashMap<String, MediaInfo>,
}

/// The state of one of a participant's tracks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct MediaInfo {
    pub state: MediaState,
    /// Whether this client receives the track.
    pub subscribed: SubscriptionState,
    /// Why the track is off, when [`state`](Self::state) is
    /// [`MediaState::Off`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub off_reasons: Vec<MediaOffReason>,
    /// The track, for this client's own tracks while they're playable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<MediaTrack>,
}

/// A media track, by ID.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub struct MediaTrack {
    pub id: String,
}

/// The state of a track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum MediaState {
    Blocked,
    Off,
    Receivable,
    Loading,
    Playable,
    Interrupted,
    /// A state this version doesn't know.
    #[serde(other)]
    Unknown,
}

/// Why a track is off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum MediaOffReason {
    User,
    RemoteMute,
    Bandwidth,
    SendPermission,
    ReceivePermission,
    /// A reason this version doesn't know.
    #[serde(other)]
    Unknown,
}

/// Whether a track is received.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubscriptionState {
    Subscribed,
    /// Connected, but not received until subscribed: switching to it is
    /// faster than from unsubscribed.
    Staged,
    Unsubscribed,
}

/// Why a participant left the call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum ParticipantLeftReason {
    LeftCall,
    /// The participant is still in the call, but became hidden.
    Hidden,
    /// A reason this version doesn't know.
    #[serde(other)]
    Unknown,
}

/// How many participants are in the call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ParticipantCounts {
    /// Participants with presence, who other participants see.
    pub present: u32,
    /// Participants without presence, like recording bots.
    pub hidden: u32,
}

/// What a participant may do in the call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ParticipantPermissions {
    /// Whether other participants see this one.
    pub has_presence: bool,
    #[serde(default)]
    pub can_send: Vec<CanSend>,
    #[serde(default)]
    pub can_receive: CanReceive,
    #[serde(default)]
    pub can_admin: Vec<CanAdmin>,
}

/// A change to a participant's permissions: fields left `None` don't change.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionsUpdate {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_presence: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_send: Option<Vec<CanSend>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_receive: Option<CanReceiveUpdate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_admin: Option<Vec<CanAdmin>>,
}

setters!(PermissionsUpdate {
    with_has_presence(has_presence: bool),
    with_can_send(can_send: Vec<CanSend>),
    with_can_receive(can_receive: CanReceiveUpdate),
    with_can_admin(can_admin: Vec<CanAdmin>),
});

/// The kinds of tracks a participant may send.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CanSend {
    Camera,
    Microphone,
    ScreenVideo,
    ScreenAudio,
    CustomVideo,
    CustomAudio,
}

/// What a participant may administer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CanAdmin {
    Participants,
    Streaming,
    Transcription,
}

/// Which tracks a participant may receive: `base` for everyone, overridden
/// by user ID, then by participant ID.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanReceive {
    pub base: CanReceiveMedia,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_user_id: Option<HashMap<String, CanReceiveMedia>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_participant_id: Option<HashMap<String, CanReceiveMedia>>,
}

/// A change to [`CanReceive`]: fields left `None` don't change.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanReceiveUpdate {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<CanReceiveMedia>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_user_id: Option<HashMap<String, CanReceiveMedia>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_participant_id: Option<HashMap<String, CanReceiveMedia>>,
}

setters!(CanReceiveUpdate {
    with_base(base: CanReceiveMedia),
    with_by_user_id(by_user_id: HashMap<String, CanReceiveMedia>),
    with_by_participant_id(by_participant_id: HashMap<String, CanReceiveMedia>),
});

/// Which kinds of tracks may be received. Custom tracks are by name, where
/// `"*"` is every custom track.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanReceiveMedia {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub microphone: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_video: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_audio: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_video: Option<HashMap<String, bool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_audio: Option<HashMap<String, bool>>,
}

setters!(CanReceiveMedia {
    with_camera(camera: bool),
    with_microphone(microphone: bool),
    with_screen_video(screen_video: bool),
    with_screen_audio(screen_audio: bool),
    with_custom_video(custom_video: HashMap<String, bool>),
    with_custom_audio(custom_audio: HashMap<String, bool>),
});

impl CanReceiveMedia {
    /// Every track, or none.
    pub fn all(can_receive: bool) -> Self {
        let custom = || Some(HashMap::from([("*".to_string(), can_receive)]));
        Self {
            camera: Some(can_receive),
            microphone: Some(can_receive),
            screen_video: Some(can_receive),
            screen_audio: Some(can_receive),
            custom_video: custom(),
            custom_audio: custom(),
        }
    }
}

/// A change to a remote participant, made by a meeting owner or a
/// participant admin.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteParticipantUpdate {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permissions: Option<PermissionsUpdate>,
    /// Turns the participant's inputs off. Daily only allows `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inputs_enabled: Option<InputsEnabledUpdate>,
}

setters!(RemoteParticipantUpdate {
    with_permissions(permissions: PermissionsUpdate),
    with_inputs_enabled(inputs_enabled: InputsEnabledUpdate),
});

/// Turns a remote participant's inputs on or off, as a meeting owner.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputsEnabledUpdate {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub microphone: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_share: Option<bool>,
}

setters!(InputsEnabledUpdate {
    with_camera(camera: bool),
    with_microphone(microphone: bool),
    with_screen_share(screen_share: bool),
});
