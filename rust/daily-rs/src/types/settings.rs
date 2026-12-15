use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

/// The settings to join a call with.
///
/// Fields left `None` keep their defaults. Build settings from `default()`
/// with the `with_*` setters.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inputs: Option<InputSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publishing: Option<PublishingSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection: Option<ConnectionSettings>,
}

setters!(ClientSettings {
    with_inputs(inputs: InputSettings),
    with_publishing(publishing: PublishingSettings),
    with_connection(connection: ConnectionSettings),
});

/// Connection settings, for [`ClientSettings`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionSettings {
    /// Your expected download bandwidth, in bits per second, between 30000
    /// and 4294967295: the SFU starts its estimate of what it can send you
    /// from it. Defaults to 1000000. Applied when joining and reconnecting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_receive_bitrate: Option<u32>,
}

setters!(ConnectionSettings {
    with_initial_receive_bitrate(initial_receive_bitrate: u32),
});

// Inputs

/// The input settings: where the audio and video this client sends come
/// from.
///
/// [`inputs()`](crate::CallClient::inputs) returns all of them. To change
/// some, set only those: fields left `None` don't change.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<CameraInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub microphone: Option<MicrophoneInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_video: Option<CustomTrackInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_audio: Option<CustomTrackInput>,
    /// Custom video tracks, by name. Add them with
    /// [`add_custom_video_track()`](crate::CallClient::add_custom_video_track).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_video: Option<HashMap<String, CustomTrackInput>>,
    /// Custom audio tracks, by name. Add them with
    /// [`add_custom_audio_track()`](crate::CallClient::add_custom_audio_track).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_audio: Option<HashMap<String, CustomTrackInput>>,
}

setters!(InputSettings {
    with_camera(camera: CameraInput),
    with_microphone(microphone: MicrophoneInput),
    with_screen_video(screen_video: CustomTrackInput),
    with_screen_audio(screen_audio: CustomTrackInput),
    with_custom_video(custom_video: HashMap<String, CustomTrackInput>),
    with_custom_audio(custom_audio: HashMap<String, CustomTrackInput>),
});

/// The camera input: whether it's on, and its settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<CameraSettings>,
}

setters!(CameraInput {
    with_is_enabled(is_enabled: bool),
    with_settings(settings: CameraSettings),
});

impl CameraInput {
    /// Turns the camera on or off.
    pub fn enabled(is_enabled: bool) -> Self {
        Self {
            is_enabled: Some(is_enabled),
            settings: None,
        }
    }

    /// Sends a custom video track as the camera, e.g. a
    /// [`CustomVideoTrack`](crate::CustomVideoTrack).
    pub fn custom_track(track_id: impl Into<String>) -> Self {
        Self::enabled(true)
            .with_settings(CameraSettings::default().with_custom_track(CustomTrack::new(track_id)))
    }

    /// Sends a camera device, e.g. a
    /// [`VirtualCameraDevice`](crate::VirtualCameraDevice), as the camera.
    pub fn device(device_id: impl Into<String>) -> Self {
        Self::enabled(true).with_settings(CameraSettings::default().with_device_id(device_id))
    }
}

/// The camera settings: a camera device, or a custom track.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_rate: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facing_mode: Option<FacingMode>,
    /// [`MediaTrackConstraints`](https://developer.mozilla.org/en-US/docs/Web/API/MediaTrackConstraints)
    /// for the device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_constraints: Option<Map<String, Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub torch: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub processor: Option<VideoProcessor>,
    /// Sends this custom track instead of a device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_track: Option<CustomTrack>,
}

setters!(CameraSettings {
    with_device_id(device_id: impl Into<String>),
    with_width(width: u32),
    with_height(height: u32),
    with_frame_rate(frame_rate: u32),
    with_facing_mode(facing_mode: FacingMode),
    with_custom_constraints(custom_constraints: Map<String, Value>),
    with_torch(torch: bool),
    with_zoom(zoom: f64),
    with_processor(processor: VideoProcessor),
    with_custom_track(custom_track: CustomTrack),
});

/// Which way a camera faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FacingMode {
    User,
    Environment,
    Left,
    Right,
}

/// Processing applied to the camera video.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "processor", rename_all = "kebab-case")]
pub enum VideoProcessor {
    None,
    BackgroundImage { path: String },
    BackgroundBlur { strength: f64 },
}

/// The microphone input: whether it's on, and its settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MicrophoneInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<MicrophoneSettings>,
}

setters!(MicrophoneInput {
    with_is_enabled(is_enabled: bool),
    with_settings(settings: MicrophoneSettings),
});

impl MicrophoneInput {
    /// Turns the microphone on or off.
    pub fn enabled(is_enabled: bool) -> Self {
        Self {
            is_enabled: Some(is_enabled),
            settings: None,
        }
    }

    /// Sends a custom audio track as the microphone, e.g. a
    /// [`CustomAudioTrack`](crate::CustomAudioTrack).
    pub fn custom_track(track_id: impl Into<String>) -> Self {
        Self::enabled(true).with_settings(
            MicrophoneSettings::default().with_custom_track(CustomTrack::new(track_id)),
        )
    }

    /// Sends a microphone device, e.g. a
    /// [`VirtualMicrophoneDevice`](crate::VirtualMicrophoneDevice), as the
    /// microphone.
    pub fn device(device_id: impl Into<String>) -> Self {
        Self::enabled(true).with_settings(MicrophoneSettings::default().with_device_id(device_id))
    }
}

/// The microphone settings: a microphone device, or a custom track.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MicrophoneSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    /// [`MediaTrackConstraints`](https://developer.mozilla.org/en-US/docs/Web/API/MediaTrackConstraints)
    /// for the device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_constraints: Option<Map<String, Value>>,
    /// Sends this custom track instead of a device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_track: Option<CustomTrack>,
}

setters!(MicrophoneSettings {
    with_device_id(device_id: impl Into<String>),
    with_custom_constraints(custom_constraints: Map<String, Value>),
    with_custom_track(custom_track: CustomTrack),
});

/// An input that can only be a custom track: screen video and audio, and
/// custom tracks.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTrackInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<CustomTrackSettings>,
}

setters!(CustomTrackInput {
    with_is_enabled(is_enabled: bool),
    with_settings(settings: CustomTrackSettings),
});

impl CustomTrackInput {
    /// Sends a custom track.
    pub fn custom_track(track_id: impl Into<String>) -> Self {
        Self {
            is_enabled: Some(true),
            settings: Some(CustomTrackSettings {
                custom_track: Some(CustomTrack::new(track_id)),
            }),
        }
    }
}

/// The settings of a screen share or custom track input.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTrackSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_track: Option<CustomTrack>,
}

setters!(CustomTrackSettings {
    with_custom_track(custom_track: CustomTrack),
});

/// A custom track, by ID.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CustomTrack {
    pub id: String,
}

impl CustomTrack {
    /// A custom track, by the ID of e.g. a
    /// [`CustomAudioTrack`](crate::CustomAudioTrack) or
    /// [`CustomVideoTrack`](crate::CustomVideoTrack).
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

// Publishing

/// The publishing settings: what this client sends, and how.
///
/// [`publishing()`](crate::CallClient::publishing) returns all of them. To
/// change some, set only those: fields left `None` don't change.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishingSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<VideoPublishing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub microphone: Option<AudioPublishing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_video: Option<VideoPublishing>,
    /// Custom video tracks, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_video: Option<HashMap<String, VideoPublishing>>,
    /// Custom audio tracks, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_audio: Option<HashMap<String, AudioPublishing>>,
}

setters!(PublishingSettings {
    with_camera(camera: VideoPublishing),
    with_microphone(microphone: AudioPublishing),
    with_screen_video(screen_video: VideoPublishing),
    with_custom_video(custom_video: HashMap<String, VideoPublishing>),
    with_custom_audio(custom_audio: HashMap<String, AudioPublishing>),
});

/// Whether a video track is sent, and how.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoPublishing {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_publishing: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_settings: Option<VideoSendSettings>,
}

setters!(VideoPublishing {
    with_is_publishing(is_publishing: bool),
    with_send_settings(send_settings: VideoSendSettings),
});

impl VideoPublishing {
    /// Starts or stops sending.
    pub fn publishing(is_publishing: bool) -> Self {
        Self {
            is_publishing: Some(is_publishing),
            send_settings: None,
        }
    }
}

/// How video is encoded and sent.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoSendSettings {
    /// The highest quality layer sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_quality: Option<VideoQuality>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_codec: Option<VideoCodec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encodings: Option<VideoEncodings>,
    /// Camera only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_adaptive_layers: Option<bool>,
    /// The bits per second the encoder starts at, before bandwidth estimation
    /// adapts it: at least 1000. Defaults to 1000000.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_bitrate: Option<u32>,
    /// Caps the bits per second adaptive layers ramp up to: `Some(None)`
    /// removes a cap set before. Camera only.
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub adaptive_layer_max_bitrate: Option<Option<u32>>,
}

setters!(VideoSendSettings {
    with_max_quality(max_quality: VideoQuality),
    with_preferred_codec(preferred_codec: VideoCodec),
    with_encodings(encodings: VideoEncodings),
    with_allow_adaptive_layers(allow_adaptive_layers: bool),
    with_start_bitrate(start_bitrate: u32),
    with_adaptive_layer_max_bitrate(adaptive_layer_max_bitrate: Option<u32>),
});

/// A video quality layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VideoQuality {
    Low,
    Medium,
    High,
}

/// A video codec.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum VideoCodec {
    Vp8,
    Vp9,
    H264,
    H265,
}

/// The video layers to send.
#[derive(Debug, Clone, PartialEq)]
pub enum VideoEncodings {
    /// Adaptive HEVC (H.265) layers.
    AdaptiveHevc,
    /// The parameters of each layer.
    Custom(BTreeMap<VideoQuality, EncodingParameters>),
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum VideoEncodingsRepr {
    Mode(EncodingsMode),
    Custom(BTreeMap<VideoQuality, EncodingParameters>),
}

#[derive(Serialize, Deserialize)]
enum EncodingsMode {
    #[serde(rename = "adaptiveHEVC")]
    AdaptiveHevc,
}

impl Serialize for VideoEncodings {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::AdaptiveHevc => VideoEncodingsRepr::Mode(EncodingsMode::AdaptiveHevc),
            Self::Custom(layers) => VideoEncodingsRepr::Custom(layers.clone()),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for VideoEncodings {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match VideoEncodingsRepr::deserialize(deserializer)? {
            VideoEncodingsRepr::Mode(EncodingsMode::AdaptiveHevc) => Self::AdaptiveHevc,
            VideoEncodingsRepr::Custom(layers) => Self::Custom(layers),
        })
    }
}

/// The parameters of a video layer, from WebRTC's
/// [`RTCRtpEncodingParameters`](https://developer.mozilla.org/en-US/docs/Web/API/RTCRtpEncodingParameters).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncodingParameters {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_bitrate: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_framerate: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale_resolution_down_by: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scalability_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<EncodingPriority>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network_priority: Option<EncodingPriority>,
}

setters!(EncodingParameters {
    with_active(active: bool),
    with_max_bitrate(max_bitrate: u32),
    with_max_framerate(max_framerate: f32),
    with_scale_resolution_down_by(scale_resolution_down_by: f32),
    with_scalability_mode(scalability_mode: impl Into<String>),
    with_priority(priority: EncodingPriority),
    with_network_priority(network_priority: EncodingPriority),
});

/// The priority of an encoding, as in WebRTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EncodingPriority {
    VeryLow,
    Low,
    Medium,
    High,
}

/// Whether an audio track is sent, and how.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioPublishing {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_publishing: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_settings: Option<AudioSendSettings>,
}

setters!(AudioPublishing {
    with_is_publishing(is_publishing: bool),
    with_send_settings(send_settings: AudioSendSettings),
});

impl AudioPublishing {
    /// Starts or stops sending.
    pub fn publishing(is_publishing: bool) -> Self {
        Self {
            is_publishing: Some(is_publishing),
            send_settings: None,
        }
    }
}

/// How audio is encoded: a preset, or custom settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioSendSettings {
    /// Tuned for voice. The default.
    Speech,
    /// Tuned for music: stereo, at a higher bitrate.
    Music,
    Custom {
        channel_config: Option<ChannelConfig>,
        /// Bits per second.
        bitrate: Option<u32>,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum AudioSendSettingsRepr {
    Preset(AudioPreset),
    Custom(AudioSendConfig),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum AudioPreset {
    Speech,
    Music,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AudioSendConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    channel_config: Option<ChannelConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bitrate: Option<u32>,
}

impl Serialize for AudioSendSettings {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match *self {
            Self::Speech => AudioSendSettingsRepr::Preset(AudioPreset::Speech),
            Self::Music => AudioSendSettingsRepr::Preset(AudioPreset::Music),
            Self::Custom {
                channel_config,
                bitrate,
            } => AudioSendSettingsRepr::Custom(AudioSendConfig {
                channel_config,
                bitrate,
            }),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for AudioSendSettings {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match AudioSendSettingsRepr::deserialize(deserializer)? {
            AudioSendSettingsRepr::Preset(AudioPreset::Speech) => Self::Speech,
            AudioSendSettingsRepr::Preset(AudioPreset::Music) => Self::Music,
            AudioSendSettingsRepr::Custom(config) => Self::Custom {
                channel_config: config.channel_config,
                bitrate: config.bitrate,
            },
        })
    }
}

/// Mono or stereo audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChannelConfig {
    Mono,
    Stereo,
}

// Connection

/// Custom ICE servers, for [`set_ice_config()`](crate::CallClient::set_ice_config).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IceConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<IcePlacement>,
    pub ice_servers: Vec<IceServer>,
}

setters!(IceConfig {
    with_placement(placement: IcePlacement),
    with_ice_servers(ice_servers = Vec<IceServer>),
});

/// Where the ICE servers go, relative to Daily's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IcePlacement {
    /// Only these servers are used.
    Replace,
    /// After Daily's servers.
    Back,
    /// Before Daily's servers. The default.
    Front,
}

/// A STUN or TURN server.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IceServer {
    pub urls: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential: Option<String>,
}

setters!(IceServer {
    with_urls(urls = Vec<String>),
    with_username(username: impl Into<String>),
    with_credential(credential: impl Into<String>),
});

// Devices

/// The devices Daily sees, including virtual devices.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AvailableDevices {
    #[serde(default)]
    pub camera: Vec<MediaDeviceInfo>,
    #[serde(default)]
    pub microphone: Vec<MediaDeviceInfo>,
    #[serde(default)]
    pub speaker: Vec<MediaDeviceInfo>,
    #[serde(default)]
    pub audio: Vec<MediaDeviceInfo>,
}

/// A device Daily sees.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct MediaDeviceInfo {
    pub device_id: String,
    pub group_id: String,
    /// `"videoinput"`, `"audioinput"` or `"audiooutput"`.
    pub kind: String,
    pub label: String,
}

/// `null` is `Some(None)`, and a missing field is `None`.
pub(crate) fn double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}
