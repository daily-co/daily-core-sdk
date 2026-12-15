use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{CanReceiveUpdate, PortraitVariant};

/// SIP headers: `User-to-User` or `X-*` header names to values.
pub type SipHeaders = HashMap<String, String>;

/// For [`start_dialout()`](crate::CallClient::start_dialout): a phone
/// number or a SIP URI to call.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DialoutSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    /// The phone number to call from. Phone only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caller_id: Option<String>,
    /// SIP only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caller_name: Option<String>,
    /// Sends video. SIP only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_settings: Option<SipVideoSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codecs: Option<DialoutCodecs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permissions: Option<DialoutPermissions>,
    /// Digits to dial once the call is answered. Phone only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait_before_extension_dial_sec: Option<u32>,
    /// The telephony provider, e.g. `"daily"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
}

setters!(DialoutSettings {
    with_phone_number(phone_number: impl Into<String>),
    with_sip_uri(sip_uri: impl Into<String>),
    with_display_name(display_name: impl Into<String>),
    with_user_id(user_id: impl Into<String>),
    with_caller_id(caller_id: impl Into<String>),
    with_caller_name(caller_name: impl Into<String>),
    with_video(video: bool),
    with_video_settings(video_settings: SipVideoSettings),
    with_codecs(codecs: DialoutCodecs),
    with_permissions(permissions: DialoutPermissions),
    with_extension(extension: impl Into<String>),
    with_wait_before_extension_dial_sec(wait_before_extension_dial_sec: u32),
    with_provider(provider: impl Into<String>),
});

impl DialoutSettings {
    /// Calls a phone number, e.g. `"+15551234567"`.
    pub fn phone_number(phone_number: impl Into<String>) -> Self {
        Self::default().with_phone_number(phone_number)
    }

    /// Calls a SIP URI, e.g. `"sip:user@example.com"`.
    pub fn sip_uri(sip_uri: impl Into<String>) -> Self {
        Self::default().with_sip_uri(sip_uri)
    }
}

/// The codecs a dial-out may use.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DialoutCodecs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<Vec<SipAudioCodec>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<Vec<SipVideoCodec>>,
}

setters!(DialoutCodecs {
    with_audio(audio: Vec<SipAudioCodec>),
    with_video(video: Vec<SipVideoCodec>),
});

/// An audio codec for SIP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SipAudioCodec {
    Pcmu,
    Opus,
    G722,
    Pcma,
}

/// A video codec for SIP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SipVideoCodec {
    H264,
    Vp8,
}

/// What a dial-out participant can receive.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DialoutPermissions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_receive: Option<CanReceiveUpdate>,
}

setters!(DialoutPermissions {
    with_can_receive(can_receive: CanReceiveUpdate),
});

/// The video sent to a SIP participant.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SipVideoSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_bitrate: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<SipVideoLayout>,
}

setters!(SipVideoSettings {
    with_width(width: u32),
    with_height(height: u32),
    with_fps(fps: u32),
    with_video_bitrate(video_bitrate: u32),
    with_layout(layout: SipVideoLayout),
});

/// What a SIP participant sees and hears. Participants are a user ID or a
/// session ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "preset",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum SipVideoLayout {
    SipActive {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_cam_streams: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        participants: Option<SipLayoutParticipants>,
    },
    SipGrid {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_cam_streams: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        participants: Option<SipLayoutParticipants>,
    },
    SipSingle {
        video_participant: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        audio_participant: Option<String>,
    },
    SipPortrait {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        variant: Option<PortraitVariant>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_cam_streams: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        participants: Option<SipLayoutParticipants>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        main_participant: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        inset_participant: Option<String>,
    },
}

/// Up to 50 each: `"*"` (everyone), `"owners"` or a participant.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SipLayoutParticipants {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<Vec<String>>,
}

setters!(SipLayoutParticipants {
    with_video(video: Vec<String>),
    with_audio(audio: Vec<String>),
});

/// For [`send_dtmf()`](crate::CallClient::send_dtmf).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendDtmfSettings {
    /// The dial-out participant.
    pub session_id: String,
    /// The tones: `0`-`9`, `*`, `#` and `A`-`D`.
    pub tones: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<DtmfMethod>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digit_duration_ms: Option<u32>,
}

setters!(SendDtmfSettings {
    session_id,
    tones,
    with_method(method: DtmfMethod),
    with_digit_duration_ms(digit_duration_ms: u32),
});

impl SendDtmfSettings {
    /// Sends `tones` to the dial-out participant with `session_id`.
    pub fn new(session_id: impl Into<String>, tones: impl Into<String>) -> Self {
        Self {
            session_id: session_id.into(),
            tones: tones.into(),
            method: None,
            digit_duration_ms: None,
        }
    }
}

/// How DTMF tones are sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum DtmfMethod {
    SipInfo,
    TelephoneEvent,
    Auto,
    /// A method this version doesn't know.
    #[serde(other)]
    Unknown,
}

/// For [`sip_call_transfer()`](crate::CallClient::sip_call_transfer) and
/// [`sip_refer()`](crate::CallClient::sip_refer).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SipCallTransferSettings {
    /// The SIP participant to transfer.
    pub session_id: String,
    /// A SIP URI, a phone number or a Daily room URL.
    #[serde(rename = "toEndPoint")]
    pub to_endpoint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caller_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caller_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait_before_extension_dial_sec: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_headers: Option<SipHeaders>,
}

setters!(SipCallTransferSettings {
    session_id,
    to_endpoint,
    with_caller_id(caller_id: impl Into<String>),
    with_caller_name(caller_name: impl Into<String>),
    with_extension(extension: impl Into<String>),
    with_wait_before_extension_dial_sec(wait_before_extension_dial_sec: u32),
    with_sip_headers(sip_headers: SipHeaders),
});

impl SipCallTransferSettings {
    /// Transfers the call with `session_id` to `to_endpoint`.
    pub fn new(session_id: impl Into<String>, to_endpoint: impl Into<String>) -> Self {
        Self {
            session_id: session_id.into(),
            to_endpoint: to_endpoint.into(),
            caller_id: None,
            caller_name: None,
            extension: None,
            wait_before_extension_dial_sec: None,
            sip_headers: None,
        }
    }
}

/// For [`stop_dialin()`](crate::CallClient::stop_dialin).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StopDialinSettings {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<StopDialinScope>,
    /// Sent with the BYE.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_headers: Option<SipHeaders>,
}

setters!(StopDialinSettings {
    session_id,
    with_scope(scope: StopDialinScope),
    with_sip_headers(sip_headers: SipHeaders),
});

impl StopDialinSettings {
    /// Stops the dial-in with `session_id`.
    pub fn new(session_id: impl Into<String>) -> Self {
        Self {
            session_id: session_id.into(),
            scope: None,
            sip_headers: None,
        }
    }
}

/// What [`stop_dialin()`](crate::CallClient::stop_dialin) ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StopDialinScope {
    /// Ends the whole SIP call.
    Call,
    /// Only disconnects the endpoint.
    Endpoint,
}

// Events

/// A dial-in participant connected.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DialinConnected {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_trace_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_headers: Option<HashMap<String, Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
}

/// The room is ready to receive dial-in calls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DialinReady {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub sip_endpoint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
}

/// A dial-in call ended.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DialinStopped {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_trace_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_headers: Option<HashMap<String, Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_bye_headers: Option<HashMap<String, Value>>,
}

/// A dial-in failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DialinError {
    /// Missing when [`error_type`](Self::error_type) is `"start-failed"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_trace_id: Option<String>,
    pub error_msg: String,
    /// E.g. `"start-failed"`.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub error_type: Option<String>,
    pub details: DialinErrorDetails,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_call_id: Option<String>,
}

/// Details of a dial-in error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DialinErrorDetails {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_status_code: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_reason_phrase: Option<String>,
}

/// A dial-in call had a problem, but goes on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DialinWarning {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_trace_id: Option<String>,
    pub error_msg: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_call_id: Option<String>,
}

/// A dial-out was answered, or connected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Dialout {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_trace_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caller_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caller_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_call_id: Option<String>,
}

/// A dial-out call ended.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DialoutStopped {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_trace_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caller_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caller_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_status_code: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_reason_phrase: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_bye_headers: Option<HashMap<String, Value>>,
}

/// A dial-out failed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DialoutError {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_trace_id: Option<String>,
    pub error_msg: String,
    pub details: DialoutErrorDetails,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_call_id: Option<String>,
}

/// Details of a dial-out error.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DialoutErrorDetails {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_headers: Option<HashMap<String, Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_status_code: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_reason_phrase: Option<String>,
}

/// A dial-out call had a problem, but goes on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DialoutWarning {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_trace_id: Option<String>,
    pub error_msg: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caller_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caller_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_call_id: Option<String>,
}

/// A DTMF tone received from a SIP participant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Dtmf {
    pub session_id: String,
    pub tone: String,
    pub volume: u32,
    pub method: DtmfMethod,
}
