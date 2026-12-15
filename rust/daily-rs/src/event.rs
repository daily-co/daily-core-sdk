use std::collections::HashMap;
use std::pin::Pin;
use std::task::{Context, Poll};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tokio::sync::mpsc;

use crate::types::{
    AvailableDevices, CallConfig, CallState, DialinConnected, DialinError, DialinReady,
    DialinStopped, DialinWarning, Dialout, DialoutError, DialoutStopped, DialoutWarning, Dtmf,
    InputSettings, LeftParticipant, LiveStreamStatus, LiveStreamUpdate, NetworkConnectionStatus,
    NetworkStats, NetworkThreshold, Participant, ParticipantCounts, ParticipantLeftReason,
    PublishingSettings, RecordingStatus, SubscriptionMediaSettings, SubscriptionSettings,
    TranscriptionMessage, TranscriptionStatus, TranscriptionUpdated,
};

/// An event from a call.
///
/// Events this version doesn't know, or that it can't read, are
/// [`Event::Other`] with their JSON, so a new Daily Core never breaks your
/// app. An event it knows but can't read is logged with
/// [`tracing`](https://docs.rs/tracing) at `warn`: you won't see it as the
/// variant you match on.
///
/// Events serialize to and from the JSON Daily Core sends, where the
/// `action` field is the event name, e.g. `"participant-joined"`.
/// [`Event::Other`] doesn't serialize.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "action",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
#[non_exhaustive]
pub enum Event {
    /// The loudest participant changed: `None` when nobody is speaking.
    ActiveSpeakerChanged {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        participant: Option<Participant>,
    },
    /// A message from [`send_app_message()`](crate::CallClient::send_app_message)
    /// or Daily's REST API.
    AppMessage {
        #[serde(rename = "msgData")]
        message: Value,
        /// The sender's session ID, or `"api"` for Daily's REST API.
        from: String,
    },
    /// The devices changed, e.g. a virtual device was created. See
    /// [`available_devices()`](crate::CallClient::available_devices).
    AvailableDevicesUpdated { available_devices: AvailableDevices },
    /// The call is joining, joined, leaving or left. See
    /// [`call_state()`](crate::CallClient::call_state).
    CallStateUpdated {
        state: CallState,
        /// The call configuration, once joined.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        call_configuration: Option<CallConfig>,
        /// Why the client is leaving or left, if it was an error.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<CallStateError>,
    },
    /// A phone or SIP caller dialed in and joined the call.
    DialinConnected(DialinConnected),
    /// A dial-in failed.
    DialinError(DialinError),
    /// The room's SIP endpoint is ready to receive dial-in calls.
    DialinReady(DialinReady),
    /// A dial-in call ended.
    DialinStopped(DialinStopped),
    /// A dial-in call had a problem, but goes on.
    DialinWarning(DialinWarning),
    /// The callee of a [`start_dialout()`](crate::CallClient::start_dialout)
    /// answered.
    DialoutAnswered(Dialout),
    /// A dial-out connected to the phone or SIP network.
    DialoutConnected(Dialout),
    /// A dial-out failed.
    DialoutError(DialoutError),
    /// A dial-out call ended.
    DialoutStopped(DialoutStopped),
    /// A dial-out call had a problem, but goes on.
    DialoutWarning(DialoutWarning),
    /// A DTMF tone from a SIP participant.
    DtmfEvent(Dtmf),
    /// An error that isn't the result of a request.
    Error {
        /// What went wrong, from Daily Core.
        message: String,
    },
    /// The input settings changed, e.g. after
    /// [`update_inputs()`](crate::CallClient::update_inputs).
    InputsUpdated {
        /// All the input settings.
        inputs: InputSettings,
    },
    /// A live stream failed.
    LiveStreamError {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stream_id: Option<String>,
        message: String,
    },
    /// A live stream started, e.g. after
    /// [`start_live_stream()`](crate::CallClient::start_live_stream).
    LiveStreamStarted { status: LiveStreamStatus },
    /// A live stream stopped.
    LiveStreamStopped { stream_id: String },
    /// A live stream's state changed.
    LiveStreamUpdated { update: LiveStreamUpdate },
    /// A live stream had a problem, but goes on.
    LiveStreamWarning {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stream_id: Option<String>,
        message: String,
    },
    /// The level of the audio this client sends, from 0 to 1, after
    /// [`start_local_audio_level_observer()`](crate::CallClient::start_local_audio_level_observer).
    LocalAudioLevel { audio_level: f64 },
    /// A connection to Daily's servers was interrupted or came back.
    NetworkConnectionStatusUpdated(NetworkConnectionStatus),
    /// The network quality crossed a threshold.
    #[serde(rename = "network-quality-change")]
    NetworkQualityChanged {
        threshold: NetworkThreshold,
        /// From 0 (worst) to 100 (best).
        quality: u32,
    },
    /// New network stats, regularly while in a call. See
    /// [`network_stats()`](crate::CallClient::network_stats).
    NetworkStatsUpdated(NetworkStats),
    /// The number of participants changed.
    ParticipantCountsUpdated(ParticipantCounts),
    /// A remote participant joined. There's no event for this client: see
    /// the result of [`join()`](crate::CallClient::join).
    ParticipantJoined { participant: Participant },
    /// A remote participant left.
    ParticipantLeft {
        participant: LeftParticipant,
        #[serde(rename = "leftReason")]
        reason: ParticipantLeftReason,
    },
    /// A participant, remote or this client, changed: e.g. their user name,
    /// permissions, or the state of a track.
    ParticipantUpdated { participant: Participant },
    /// The publishing settings changed, e.g. after
    /// [`update_publishing()`](crate::CallClient::update_publishing).
    PublishingUpdated {
        /// All the publishing settings.
        publishing: PublishingSettings,
    },
    /// A recording failed.
    RecordingError {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stream_id: Option<String>,
        message: String,
    },
    /// A recording started, e.g. after
    /// [`start_recording()`](crate::CallClient::start_recording).
    RecordingStarted { status: RecordingStatus },
    /// A recording stopped.
    RecordingStopped { stream_id: String },
    /// The audio levels of remote participants, by session ID, from 0 to 1,
    /// after
    /// [`start_remote_participants_audio_level_observer()`](crate::CallClient::start_remote_participants_audio_level_observer).
    RemoteParticipantsAudioLevel {
        participants_audio_level: HashMap<String, f64>,
    },
    /// The subscription profiles changed, e.g. after
    /// [`update_subscription_profiles()`](crate::CallClient::update_subscription_profiles).
    SubscriptionProfilesUpdated {
        /// All the profiles, by name.
        profiles: HashMap<String, SubscriptionMediaSettings>,
    },
    /// The subscriptions changed, e.g. after
    /// [`update_subscriptions()`](crate::CallClient::update_subscriptions).
    SubscriptionsUpdated {
        /// By participant session ID.
        subscriptions: HashMap<String, SubscriptionSettings>,
    },
    /// The transcription failed.
    TranscriptionError { message: String },
    /// Text transcribed from a participant.
    TranscriptionMessage(TranscriptionMessage),
    /// The transcription started, e.g. after
    /// [`start_transcription()`](crate::CallClient::start_transcription).
    TranscriptionStarted { status: TranscriptionStatus },
    /// The transcription stopped.
    TranscriptionStopped {
        /// Who stopped the transcription, unless it stopped because of an
        /// error.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        updated_by: Option<String>,
        #[serde(default)]
        stopped_by_error: bool,
    },
    /// The transcribed participants changed, e.g. after
    /// [`update_transcription()`](crate::CallClient::update_transcription).
    TranscriptionUpdated { update: TranscriptionUpdated },
    /// An event this version doesn't know, or can't read, with its JSON
    /// (without `action`).
    #[serde(skip)]
    Other {
        action: String,
        data: Map<String, Value>,
    },
}

/// Why a call is leaving or left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CallStateError {
    /// What went wrong, from Daily Core.
    pub message: String,
}

impl Event {
    /// Reads the event `action`, from its JSON fields.
    pub(crate) fn from_json(action: String, mut data: Map<String, Value>) -> Self {
        data.insert("action".into(), Value::String(action));
        let json = Value::Object(data);
        match Event::deserialize(&json) {
            Ok(event) => event,
            Err(err) => {
                let Value::Object(mut data) = json else {
                    unreachable!()
                };
                let Some(Value::String(action)) = data.remove("action") else {
                    unreachable!()
                };
                if is_known_action(&action) {
                    // A newer Daily Core changed an event this version knows:
                    // the app won't see it as the variant it matches on.
                    tracing::warn!("can't read the {action} event, it's Event::Other: {err}");
                } else {
                    tracing::debug!("unknown {action} event, it's Event::Other");
                }
                Event::Other { action, data }
            }
        }
    }
}

/// Whether `action` is one of the [`Event`] variants. Reading an object with
/// only the action fails with "unknown variant" only if it isn't.
fn is_known_action(action: &str) -> bool {
    let json = serde_json::json!({ "action": action });
    match Event::deserialize(&json) {
        Ok(_) => true,
        Err(err) => !err.to_string().starts_with("unknown variant"),
    }
}

/// The events of a [`CallClient`](crate::CallClient), in the order Daily
/// Core sends them.
///
/// Read them with [`recv()`](Events::recv) in async code,
/// [`blocking_recv()`](Events::blocking_recv) from a thread, or as a
/// [`Stream`](futures_core::Stream). They end, with `None`, when the client
/// is released.
///
/// Events are buffered until you read them, with no limit: keep reading
/// them, or drop the `Events` if you don't need them. An app that keeps it
/// but stops reading grows its memory with every event, e.g. the audio
/// levels and network stats Daily Core sends regularly.
#[derive(Debug)]
pub struct Events {
    receiver: mpsc::UnboundedReceiver<Event>,
}

impl Events {
    pub(crate) fn new(receiver: mpsc::UnboundedReceiver<Event>) -> Self {
        Self { receiver }
    }

    /// Waits for the next event. Returns `None` once the client is released.
    pub async fn recv(&mut self) -> Option<Event> {
        self.receiver.recv().await
    }

    /// Blocks the current thread until the next event. Returns `None` once
    /// the client is released.
    ///
    /// # Panics
    ///
    /// Panics if called from inside an async runtime. Use
    /// [`recv()`](Events::recv) there.
    pub fn blocking_recv(&mut self) -> Option<Event> {
        self.receiver.blocking_recv()
    }

    /// Returns the next event if there's one, without waiting.
    pub fn try_recv(&mut self) -> Option<Event> {
        self.receiver.try_recv().ok()
    }
}

impl futures_core::Stream for Events {
    type Item = Event;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Event>> {
        self.receiver.poll_recv(cx)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::types::{CallState, ParticipantLeftReason};

    fn event(json: Value) -> Event {
        let Value::Object(mut data) = json else {
            unreachable!()
        };
        let Some(Value::String(action)) = data.remove("action") else {
            unreachable!()
        };
        Event::from_json(action, data)
    }

    #[test]
    fn participant_left() {
        let Event::ParticipantLeft {
            participant,
            reason,
        } = event(json!({
            "action": "participant-left",
            "leftReason": "leftCall",
            "participant": {
                "id": "abc",
                "info": {"isLocal": false, "isOwner": false, "joinedAt": 1, "userName": "bot"}
            }
        }))
        else {
            panic!("not participant-left");
        };
        assert_eq!(participant.id, "abc");
        assert_eq!(participant.info.user_name.as_deref(), Some("bot"));
        assert_eq!(reason, ParticipantLeftReason::LeftCall);
    }

    #[test]
    fn call_state() {
        assert_eq!(
            event(
                json!({"action": "call-state-updated", "state": "joined", "callConfiguration": null})
            ),
            Event::CallStateUpdated {
                state: CallState::Joined,
                call_configuration: None,
                error: None,
            }
        );
        assert_eq!(
            event(
                json!({"action": "call-state-updated", "state": "left", "error": {"message": "ejected"}})
            ),
            Event::CallStateUpdated {
                state: CallState::Left,
                call_configuration: None,
                error: Some(CallStateError {
                    message: "ejected".into()
                }),
            }
        );
    }

    #[test]
    fn app_message() {
        assert_eq!(
            event(json!({"action": "app-message", "msgData": {"hello": 1}, "from": "abc"})),
            Event::AppMessage {
                message: json!({"hello": 1}),
                from: "abc".into()
            }
        );
    }

    #[test]
    fn active_speaker_without_participant() {
        assert_eq!(
            event(json!({"action": "active-speaker-changed"})),
            Event::ActiveSpeakerChanged { participant: None }
        );
    }

    #[test]
    fn transcription_stopped() {
        assert_eq!(
            event(
                json!({"action": "transcription-stopped", "updatedBy": "abc", "stoppedByError": false})
            ),
            Event::TranscriptionStopped {
                updated_by: Some("abc".into()),
                stopped_by_error: false
            }
        );
        assert_eq!(
            event(json!({"action": "transcription-stopped", "stoppedByError": true})),
            Event::TranscriptionStopped {
                updated_by: None,
                stopped_by_error: true
            }
        );
    }

    #[test]
    fn unknown_fields_are_ignored() {
        assert_eq!(
            event(json!({"action": "error", "message": "oops", "somethingNew": 1})),
            Event::Error {
                message: "oops".into()
            }
        );
    }

    #[test]
    fn known_actions() {
        assert!(is_known_action("participant-joined"));
        assert!(is_known_action("call-state-updated"));
        assert!(is_known_action("network-quality-change"));
        assert!(!is_known_action("something-new"));
    }

    #[test]
    fn unknown_action_is_other() {
        assert_eq!(
            event(json!({"action": "something-new", "x": 1})),
            Event::Other {
                action: "something-new".into(),
                data: json!({"x": 1}).as_object().unwrap().clone()
            }
        );
    }

    #[test]
    fn missing_fields_is_other() {
        assert_eq!(
            event(json!({"action": "participant-joined"})),
            Event::Other {
                action: "participant-joined".into(),
                data: Map::new()
            }
        );
    }

    #[test]
    fn unknown_call_state_is_other() {
        assert!(matches!(
            event(json!({"action": "call-state-updated", "state": "teleporting"})),
            Event::Other { .. }
        ));
    }

    #[test]
    fn events_serialize_with_their_action() {
        let json = serde_json::to_value(Event::LocalAudioLevel { audio_level: 0.5 }).unwrap();
        assert_eq!(
            json,
            json!({"action": "local-audio-level", "audioLevel": 0.5})
        );
    }
}
