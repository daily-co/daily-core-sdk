use std::pin::Pin;
use std::task::{Context, Poll};

use serde_json::{Map, Value};
use tokio::sync::mpsc;

/// The state of a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CallState {
    Initialized,
    Joining,
    Joined,
    Leaving,
    Left,
}

impl CallState {
    fn from_str(state: &str) -> Option<Self> {
        Some(match state {
            "initialized" => Self::Initialized,
            "joining" => Self::Joining,
            "joined" => Self::Joined,
            "leaving" => Self::Leaving,
            "left" => Self::Left,
            _ => return None,
        })
    }
}

/// An event from a call.
///
/// Participants, settings and most payloads are the JSON Daily Core sends,
/// with the same fields as in
/// [daily-js](https://docs.daily.co/reference/daily-js/events).
///
/// Events this version doesn't know, or that don't have the fields it
/// expects, are [`Event::Other`], so a new Daily Core event never breaks your
/// app.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Event {
    ActiveSpeakerChanged {
        participant: Value,
    },
    AppMessage {
        message: Value,
        from: String,
    },
    AvailableDevicesUpdated {
        devices: Value,
    },
    CallStateUpdated {
        state: CallState,
    },
    DialinConnected(Value),
    DialinReady(Value),
    DialinError(Value),
    DialinStopped(Value),
    DialinWarning(Value),
    DialoutConnected(Value),
    DialoutAnswered(Value),
    DialoutError(Value),
    DialoutStopped(Value),
    DialoutWarning(Value),
    DtmfEvent(Value),
    Error {
        message: String,
    },
    InputsUpdated {
        inputs: Value,
    },
    LiveStreamError {
        stream_id: String,
        message: String,
    },
    LiveStreamStarted {
        status: Value,
    },
    LiveStreamStopped {
        stream_id: String,
    },
    LiveStreamUpdated {
        update: Value,
    },
    LiveStreamWarning {
        stream_id: String,
        message: String,
    },
    NetworkConnectionStatusUpdated(Value),
    NetworkStatsUpdated(Value),
    ParticipantCountsUpdated(Value),
    ParticipantJoined {
        participant: Value,
    },
    ParticipantLeft {
        participant: Value,
        reason: String,
    },
    ParticipantUpdated {
        participant: Value,
    },
    PublishingUpdated {
        publishing: Value,
    },
    RecordingError {
        stream_id: String,
        message: String,
    },
    RecordingStarted {
        status: Value,
    },
    RecordingStopped {
        stream_id: String,
    },
    SubscriptionProfilesUpdated {
        profiles: Value,
    },
    SubscriptionsUpdated {
        subscriptions: Value,
    },
    TranscriptionError {
        message: String,
    },
    TranscriptionMessage(Value),
    TranscriptionStarted {
        status: Value,
    },
    /// `updated_by` is the participant who stopped the transcription, if it
    /// wasn't stopped by an error.
    TranscriptionStopped {
        updated_by: Option<String>,
        stopped_by_error: bool,
    },
    TranscriptionUpdated {
        update: Value,
    },
    /// An event this version doesn't know, with its JSON (without `action`).
    Other {
        action: String,
        data: Value,
    },
}

impl Event {
    /// Builds the event for `action` from its JSON fields.
    pub(crate) fn from_json(action: String, data: Map<String, Value>) -> Self {
        match parse(&action, &data) {
            Some(event) => event,
            None => Event::Other {
                action,
                data: Value::Object(data),
            },
        }
    }
}

fn parse(action: &str, data: &Map<String, Value>) -> Option<Event> {
    let value = |key: &str| data.get(key).cloned();
    let string = |key: &str| data.get(key)?.as_str().map(String::from);
    let object = || Value::Object(data.clone());

    Some(match action {
        "active-speaker-changed" => Event::ActiveSpeakerChanged {
            participant: value("participant")?,
        },
        "app-message" => Event::AppMessage {
            message: value("msgData")?,
            from: string("from")?,
        },
        "available-devices-updated" => Event::AvailableDevicesUpdated {
            devices: value("availableDevices")?,
        },
        "call-state-updated" => Event::CallStateUpdated {
            state: CallState::from_str(data.get("state")?.as_str()?)?,
        },
        "dialin-connected" => Event::DialinConnected(object()),
        "dialin-ready" => Event::DialinReady(object()),
        "dialin-error" => Event::DialinError(object()),
        "dialin-stopped" => Event::DialinStopped(object()),
        "dialin-warning" => Event::DialinWarning(object()),
        "dialout-connected" => Event::DialoutConnected(object()),
        "dialout-answered" => Event::DialoutAnswered(object()),
        "dialout-error" => Event::DialoutError(object()),
        "dialout-stopped" => Event::DialoutStopped(object()),
        "dialout-warning" => Event::DialoutWarning(object()),
        "dtmf-event" => Event::DtmfEvent(object()),
        "error" => Event::Error {
            message: string("message")?,
        },
        "inputs-updated" => Event::InputsUpdated {
            inputs: value("inputs")?,
        },
        "live-stream-error" => Event::LiveStreamError {
            stream_id: string("streamId")?,
            message: string("message")?,
        },
        "live-stream-started" => Event::LiveStreamStarted {
            status: value("status")?,
        },
        "live-stream-stopped" => Event::LiveStreamStopped {
            stream_id: string("streamId")?,
        },
        "live-stream-updated" => Event::LiveStreamUpdated {
            update: value("update")?,
        },
        "live-stream-warning" => Event::LiveStreamWarning {
            stream_id: string("streamId")?,
            message: string("message")?,
        },
        "network-connection-status-updated" => Event::NetworkConnectionStatusUpdated(object()),
        "network-stats-updated" => Event::NetworkStatsUpdated(object()),
        "participant-counts-updated" => Event::ParticipantCountsUpdated(object()),
        "participant-joined" => Event::ParticipantJoined {
            participant: value("participant")?,
        },
        "participant-left" => Event::ParticipantLeft {
            participant: value("participant")?,
            reason: string("leftReason")?,
        },
        "participant-updated" => Event::ParticipantUpdated {
            participant: value("participant")?,
        },
        "publishing-updated" => Event::PublishingUpdated {
            publishing: value("publishing")?,
        },
        "recording-error" => Event::RecordingError {
            stream_id: string("streamId")?,
            message: string("message")?,
        },
        "recording-started" => Event::RecordingStarted {
            status: value("status")?,
        },
        "recording-stopped" => Event::RecordingStopped {
            stream_id: string("streamId")?,
        },
        "subscription-profiles-updated" => Event::SubscriptionProfilesUpdated {
            profiles: value("profiles")?,
        },
        "subscriptions-updated" => Event::SubscriptionsUpdated {
            subscriptions: value("subscriptions")?,
        },
        "transcription-error" => Event::TranscriptionError {
            message: string("message")?,
        },
        "transcription-message" => Event::TranscriptionMessage(object()),
        "transcription-started" => Event::TranscriptionStarted {
            status: value("status")?,
        },
        "transcription-stopped" => match string("updatedBy") {
            Some(updated_by) => Event::TranscriptionStopped {
                updated_by: Some(updated_by),
                stopped_by_error: false,
            },
            None => Event::TranscriptionStopped {
                updated_by: None,
                stopped_by_error: data.get("stoppedByError")?.as_bool()?,
            },
        },
        "transcription-updated" => Event::TranscriptionUpdated {
            update: value("update")?,
        },
        _ => return None,
    })
}

/// The events of a [`CallClient`](crate::CallClient), in the order Daily
/// Core sends them.
///
/// Read them with [`recv()`](Events::recv) in async code,
/// [`blocking_recv()`](Events::blocking_recv) from a thread, or as a
/// [`Stream`](futures_core::Stream). Events are buffered until you read them.
/// They end, with `None`, when the client is released.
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
        let participant = json!({"id": "abc", "info": {"userName": "bot"}});
        assert_eq!(
            event(
                json!({"action": "participant-left", "participant": participant, "leftReason": "leftCall"})
            ),
            Event::ParticipantLeft {
                participant,
                reason: "leftCall".into()
            }
        );
    }

    #[test]
    fn call_state() {
        assert_eq!(
            event(json!({"action": "call-state-updated", "state": "joined"})),
            Event::CallStateUpdated {
                state: CallState::Joined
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
    fn whole_object_events_drop_action() {
        assert_eq!(
            event(json!({"action": "dialout-answered", "sessionId": "s1"})),
            Event::DialoutAnswered(json!({"sessionId": "s1"}))
        );
    }

    #[test]
    fn transcription_stopped() {
        assert_eq!(
            event(json!({"action": "transcription-stopped", "updatedBy": "abc"})),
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
    fn unknown_action_is_other() {
        assert_eq!(
            event(json!({"action": "something-new", "x": 1})),
            Event::Other {
                action: "something-new".into(),
                data: json!({"x": 1})
            }
        );
    }

    #[test]
    fn missing_fields_is_other() {
        assert_eq!(
            event(json!({"action": "participant-joined"})),
            Event::Other {
                action: "participant-joined".into(),
                data: json!({})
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
}
