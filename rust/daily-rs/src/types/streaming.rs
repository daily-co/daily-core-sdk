use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// How a recording or live stream looks and sounds.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamingSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<StreamingVideoSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<StreamingAudioSettings>,
    /// In seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_duration: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<StreamingLayout>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamingVideoSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps: Option<u32>,
    /// `#rrggbb` or `#aarrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<String>,
    /// In kilobits per second.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bitrate: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamingAudioSettings {
    /// In kilobits per second.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bitrate: Option<u32>,
}

/// The layout of a recording or live stream. See
/// [Daily's layout options](https://docs.daily.co/reference/daily-js/instance-methods/start-recording#control-cloud-recording-layouts).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "preset",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
#[non_exhaustive]
pub enum StreamingLayout {
    Default {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_cam_streams: Option<u32>,
    },
    AudioOnly,
    RawTracksAudioOnly,
    SingleParticipant {
        session_id: String,
    },
    ActiveParticipant,
    Portrait {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        variant: Option<PortraitVariant>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_cam_streams: Option<u32>,
    },
    Custom {
        composition_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        composition_params: Option<Map<String, Value>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session_assets: Option<HashMap<String, String>>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PortraitVariant {
    Vertical,
    Inset,
}

/// A change to a recording or live stream.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamingUpdateSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<StreamingLayout>,
}

// Recording

/// For [`start_recording()`](crate::CallClient::start_recording).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingProperties {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub streaming_settings: Option<StreamingSettings>,
    /// A UUID for this recording, to run several at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    /// Starts a new recording, even if one is running.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub force_new: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RecordingStatus {
    pub stream_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recording_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<StreamingLayout>,
}

// Live streaming

/// For [`start_live_stream()`](crate::CallClient::start_live_stream).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveStreamProperties {
    pub endpoints: LiveStreamEndpoints,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub streaming_settings: Option<StreamingSettings>,
    /// A UUID for this live stream, to run several at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_id: Option<String>,
    /// Starts a new live stream, even if one is running.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub force_new: Option<bool>,
}

impl LiveStreamProperties {
    pub fn new(endpoints: LiveStreamEndpoints) -> Self {
        Self {
            endpoints,
            streaming_settings: None,
            stream_id: None,
            force_new: None,
        }
    }
}

/// Where a live stream goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "preset")]
pub enum LiveStreamEndpoints {
    /// Endpoints configured for the domain or room, by name.
    #[serde(rename = "preconfigured")]
    Preconfigured {
        #[serde(rename = "preConfiguredEndpoints")]
        names: Vec<String>,
    },
    #[serde(rename = "rtmpUrls")]
    RtmpUrls {
        #[serde(rename = "rtmpUrls")]
        urls: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct LiveStreamStatus {
    pub stream_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<StreamingLayout>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct LiveStreamUpdate {
    pub stream_id: String,
    pub state: LiveStreamState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum LiveStreamState {
    Connected,
    Interrupted,
    /// A state this version doesn't know.
    #[serde(other)]
    Unknown,
}

// Transcription

/// For [`start_transcription()`](crate::CallClient::start_transcription).
/// Transcription uses [Deepgram](https://developers.deepgram.com/docs).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TranscriptionSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Deprecated: use [`model`](Self::model).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profanity_filter: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redact: Option<TranscriptionRedact>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub punctuate: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpointing: Option<TranscriptionEndpointing>,
    /// More Deepgram settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra: Option<Map<String, Value>>,
    /// Adds Deepgram's response to every transcription message.
    #[serde(
        default,
        rename = "includeRawResponse",
        skip_serializing_if = "Option::is_none"
    )]
    pub include_raw_response: Option<bool>,
    /// The session IDs of the participants to transcribe: everyone if `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub participants: Option<Vec<String>>,
    /// A UUID for this transcription, to run several at once.
    #[serde(
        default,
        rename = "instanceId",
        skip_serializing_if = "Option::is_none"
    )]
    pub instance_id: Option<String>,
}

/// What to redact: see Deepgram's
/// [redaction](https://developers.deepgram.com/docs/redaction).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TranscriptionRedact {
    Enabled(bool),
    Types(Vec<String>),
}

/// See Deepgram's [endpointing](https://developers.deepgram.com/docs/endpointing).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TranscriptionEndpointing {
    Enabled(bool),
    /// Milliseconds of silence.
    Milliseconds(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TranscriptionStatus {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transcript_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TranscriptionUpdated {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    /// The session IDs of the participants transcribed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub participants: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TranscriptionMessage {
    pub participant_id: String,
    pub text: String,
    /// ISO 8601.
    pub timestamp: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_type: Option<String>,
    /// Deepgram's response, with
    /// [`include_raw_response`](TranscriptionSettings::include_raw_response).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_response: Option<Value>,
}
