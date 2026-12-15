use std::collections::HashMap;

use serde::{Deserialize, Deserializer, Serialize};

use super::{SubscriptionState, VideoQuality};

/// The subscription settings of a participant, or the overrides for the
/// participants of a profile.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionSettings {
    /// The subscription profile, e.g. `"base"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<SubscriptionMediaSettings>,
}

/// Which of a participant's tracks to receive, and how.
///
/// Fields left `None` don't change.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionMediaSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<VideoSubscription>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub microphone: Option<AudioSubscription>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_video: Option<VideoSubscription>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_audio: Option<AudioSubscription>,
    /// Custom video tracks, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_video: Option<HashMap<String, VideoSubscription>>,
    /// Custom audio tracks, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_audio: Option<HashMap<String, AudioSubscription>>,
}

/// Whether to receive a video track, and at which quality.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoSubscription {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription_state: Option<SubscriptionState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receive_settings: Option<VideoReceiveSettings>,
}

impl VideoSubscription {
    pub fn new(state: SubscriptionState) -> Self {
        Self {
            subscription_state: Some(state),
            receive_settings: None,
        }
    }

    /// Receives the track, up to `max_quality`.
    pub fn with_max_quality(state: SubscriptionState, max_quality: VideoQuality) -> Self {
        Self {
            subscription_state: Some(state),
            receive_settings: Some(VideoReceiveSettings {
                max_quality: Some(max_quality),
            }),
        }
    }
}

impl From<SubscriptionState> for VideoSubscription {
    fn from(state: SubscriptionState) -> Self {
        Self::new(state)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoReceiveSettings {
    /// The highest quality layer to receive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_quality: Option<VideoQuality>,
}

/// Whether to receive an audio track.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioSubscription {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription_state: Option<SubscriptionState>,
}

impl AudioSubscription {
    pub fn new(state: SubscriptionState) -> Self {
        Self {
            subscription_state: Some(state),
        }
    }
}

impl From<SubscriptionState> for AudioSubscription {
    fn from(state: SubscriptionState) -> Self {
        Self::new(state)
    }
}

// Daily Core accepts a bare state for a subscription, e.g. `"subscribed"`.

#[derive(Deserialize)]
#[serde(untagged)]
enum SubscriptionRepr<T> {
    State(SubscriptionState),
    Settings(T),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VideoSubscriptionFields {
    #[serde(default)]
    subscription_state: Option<SubscriptionState>,
    #[serde(default)]
    receive_settings: Option<VideoReceiveSettings>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AudioSubscriptionFields {
    #[serde(default)]
    subscription_state: Option<SubscriptionState>,
}

impl<'de> Deserialize<'de> for VideoSubscription {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(
            match SubscriptionRepr::<VideoSubscriptionFields>::deserialize(deserializer)? {
                SubscriptionRepr::State(state) => Self::new(state),
                SubscriptionRepr::Settings(fields) => Self {
                    subscription_state: fields.subscription_state,
                    receive_settings: fields.receive_settings,
                },
            },
        )
    }
}

impl<'de> Deserialize<'de> for AudioSubscription {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(
            match SubscriptionRepr::<AudioSubscriptionFields>::deserialize(deserializer)? {
                SubscriptionRepr::State(state) => Self::new(state),
                SubscriptionRepr::Settings(fields) => Self {
                    subscription_state: fields.subscription_state,
                },
            },
        )
    }
}
