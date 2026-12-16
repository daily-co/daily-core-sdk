use std::collections::HashMap;
use std::ffi::{CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::{self, NonNull};
use std::slice;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use daily_core_sys as sys;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};

use crate::context::ensure_initialized;
use crate::error::{Error, Result};
use crate::event::{Event, Events};
use crate::media::{
    self, AudioFrame, AudioSource, ColorFormat, CustomAudioTrack, CustomVideoTrack, Renderers,
    VideoFrame, VideoSource, chunks_of_10ms, collect_audio, cstring, take_string,
};
use crate::request::{Completion, Request, completion_result, typed, unit};
use crate::types::{
    AvailableDevices, CallConfig, CallState, ClientSettings, DialoutSettings, IceConfig,
    InputSettings, JoinData, LiveStreamEndpoints, LiveStreamProperties, NetworkStats, Participant,
    ParticipantCounts, PermissionsUpdate, PublishingSettings, RecordingProperties,
    RemoteParticipantUpdate, SendDtmfSettings, SipCallTransferSettings, SipHeaders,
    StopDialinSettings, StreamingUpdateSettings, SubscriptionMediaSettings, SubscriptionSettings,
    TranscriptionSettings,
};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the Daily Core delegate callbacks need. Daily Core gets a pointer to
/// it, which stays valid until the client is destroyed.
pub(crate) struct Shared {
    next_request_id: AtomicU64,
    pending: Mutex<HashMap<u64, Completion>>,
    events: Mutex<Option<mpsc::UnboundedSender<Event>>>,
    pub(crate) renderers: Renderers,
}

impl Shared {
    fn register(&self) -> (u64, oneshot::Receiver<Result<Value>>) {
        let id = self.next_request_id.fetch_add(1, Ordering::Relaxed);
        let (sender, receiver) = oneshot::channel();
        lock(&self.pending).insert(id, sender);
        (id, receiver)
    }

    fn unregister(&self, id: u64) {
        lock(&self.pending).remove(&id);
    }

    fn handle_event(&self, json: &[u8]) {
        tracing::trace!(target: "daily::event", "{}", String::from_utf8_lossy(json));
        let mut data = match serde_json::from_slice::<Value>(json) {
            Ok(Value::Object(data)) => data,
            Ok(other) => {
                tracing::warn!("ignoring an event that isn't a JSON object: {other}");
                return;
            }
            Err(err) => {
                tracing::warn!("ignoring an event that isn't valid JSON: {err}");
                return;
            }
        };
        let Some(Value::String(action)) = data.remove("action") else {
            tracing::warn!("ignoring an event without an action");
            return;
        };

        if action == "request-completed" {
            let id = data
                .get("requestId")
                .and_then(|r| r.get("id"))
                .and_then(Value::as_u64);
            let completion = id.and_then(|id| lock(&self.pending).remove(&id));
            if let Some(completion) = completion {
                let _ = completion.send(completion_result(&mut data));
            }
            return;
        }

        if let Some(events) = lock(&self.events).as_ref() {
            let _ = events.send(Event::from_json(action, data));
        }
    }

    /// Fails the requests that are still waiting, and ends the events.
    fn close(&self) {
        lock(&self.events).take();
        for (_, completion) in lock(&self.pending).drain() {
            let _ = completion.send(Err(Error::Released));
        }
        self.renderers.clear();
    }
}

unsafe extern "C" fn on_event(
    delegate: *mut sys::DailyRawCallClientDelegate,
    json: *const c_char,
    json_len: isize,
) {
    if delegate.is_null() || json.is_null() {
        return;
    }
    let shared = unsafe { &*(delegate as *const Shared) };
    let json = if json_len >= 0 {
        unsafe { slice::from_raw_parts(json.cast::<u8>(), json_len as usize) }
    } else {
        unsafe { std::ffi::CStr::from_ptr(json) }.to_bytes()
    };
    // Unwinding into Daily Core would abort the process.
    if catch_unwind(AssertUnwindSafe(|| shared.handle_event(json))).is_err() {
        tracing::error!("panicked while handling a Daily Core event");
    }
}

struct RawClient {
    ptr: NonNull<sys::DailyRawCallClient>,
    /// From `Arc::into_raw()`: Daily Core's reference to `Shared`.
    delegate: *const Shared,
}

// Daily Core call clients post every call to their own event loop, so they can
// be used from any thread. `CallClient` also serializes the calls.
unsafe impl Send for RawClient {}

/// A client for a Daily call.
///
/// Requests, like [`join()`](Self::join), are sent when the method is called
/// and return a [`Request`] to await for the result. Events arrive on the
/// [`Events`] returned by [`new()`](Self::new).
///
/// `CallClient` is `Send` and `Sync`: share it between tasks or threads with
/// an `Arc`.
///
/// Dropping it, or calling [`release()`](Self::release), destroys the client.
/// Leave the call first. Destroying it blocks until Daily Core has stopped
/// the client, so in async code, dropping the last `CallClient` blocks that
/// runtime thread meanwhile: drop it, or call `release()`, from
/// [`spawn_blocking()`](https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html)
/// if that matters.
pub struct CallClient {
    raw: Mutex<Option<RawClient>>,
    shared: Arc<Shared>,
}

macro_rules! args {
    ($($arg:expr),+ $(,)?) => {
        match (|| -> Result<_> { Ok(($($arg?,)+)) })() {
            Ok(args) => args,
            Err(err) => return Request::ready(Err(err), |_| unreachable!()),
        }
    };
}

/// An audio level observer's interval, in the whole milliseconds Daily Core
/// takes. Daily Core turns 0 into its default, so it's rejected here.
fn observer_interval_ms(interval: Duration) -> Result<u64> {
    match u64::try_from(interval.as_millis()) {
        Ok(0) => Err(Error::InvalidArgument(format!(
            "audio level observer interval {interval:?} is under 1ms"
        ))),
        Ok(ms) => Ok(ms),
        Err(_) => Ok(u64::MAX),
    }
}

fn opt_cstring(value: Option<&str>) -> Result<Option<CString>> {
    value.map(cstring).transpose()
}

fn json<T: Serialize + ?Sized>(value: &T) -> Result<CString> {
    let json =
        serde_json::to_string(value).map_err(|err| Error::InvalidArgument(err.to_string()))?;
    cstring(&json)
}

fn opt_json<T: Serialize + ?Sized>(value: Option<&T>) -> Result<Option<CString>> {
    value.map(json).transpose()
}

fn opt_ptr(value: &Option<CString>) -> *const c_char {
    value.as_ref().map_or(ptr::null(), |v| v.as_ptr())
}

fn parse_json<T: DeserializeOwned>(json: Option<String>) -> Result<T> {
    let json = json.ok_or_else(|| Error::InvalidResponse("no data".into()))?;
    serde_json::from_str(&json).map_err(|err| Error::InvalidResponse(err.to_string()))
}

impl CallClient {
    /// Creates a call client, and the events it sends.
    ///
    /// Initializes Daily with the default options, unless
    /// [`init()`](crate::init) was called before.
    pub fn new() -> Result<(CallClient, Events)> {
        ensure_initialized();

        let ptr = unsafe { sys::daily_core_call_client_create() };
        let ptr =
            NonNull::new(ptr).ok_or_else(|| Error::InvalidResponse("no call client".into()))?;

        let (sender, receiver) = mpsc::unbounded_channel();
        let shared = Arc::new(Shared {
            // Daily Core events with no request ID say 0.
            next_request_id: AtomicU64::new(1),
            pending: Mutex::default(),
            events: Mutex::new(Some(sender)),
            renderers: Renderers::new(),
        });

        let delegate = Arc::into_raw(shared.clone());
        unsafe {
            sys::daily_core_call_client_set_delegate(
                ptr.as_ptr(),
                sys::DailyCallClientDelegate {
                    ptr: delegate.cast_mut().cast(),
                    fns: sys::DailyCallClientDelegateFns {
                        on_event: Some(on_event),
                        on_audio_data: Some(media::on_audio_data),
                        on_video_frame: Some(media::on_video_frame),
                    },
                },
            );
        }

        let client = CallClient {
            raw: Mutex::new(Some(RawClient { ptr, delegate })),
            shared,
        };
        Ok((client, Events::new(receiver)))
    }

    /// Destroys the client: requests still waiting fail with
    /// [`Error::Released`], renderers stop, events end and later calls fail
    /// with [`Error::Released`]. Does nothing if the client is already
    /// released.
    ///
    /// Blocks until Daily Core has stopped the client, so in async code it
    /// blocks the runtime thread meanwhile. Leave the call first:
    /// `client.leave().await`.
    pub fn release(&self) {
        let Some(raw) = lock(&self.raw).take() else {
            return;
        };
        // Stop calling renderers before destroying, like daily-python does.
        self.shared.renderers.clear();
        unsafe { sys::daily_core_call_client_destroy(raw.ptr.as_ptr()) };
        // Daily Core won't use the delegate anymore.
        drop(unsafe { Arc::from_raw(raw.delegate) });
        self.shared.close();
    }

    /// Calls `f` with the client pointer, unless the client is released.
    fn with_raw<R>(&self, f: impl FnOnce(*mut sys::DailyRawCallClient) -> R) -> Result<R> {
        let raw = lock(&self.raw);
        let raw = raw.as_ref().ok_or(Error::Released)?;
        Ok(f(raw.ptr.as_ptr()))
    }

    /// Sends a request: `send` calls Daily Core with the client and the
    /// request ID.
    fn request<T>(
        &self,
        map: fn(Value) -> Result<T>,
        send: impl FnOnce(*mut sys::DailyRawCallClient, u64),
    ) -> Request<T> {
        // Register first: Daily Core can complete the request before it
        // returns.
        let (id, receiver) = self.shared.register();
        match self.with_raw(|raw| send(raw, id)) {
            Ok(()) => Request::pending(receiver, map),
            Err(err) => {
                self.shared.unregister(id);
                Request::ready(Err(err), map)
            }
        }
    }

    /// Calls a Daily Core getter that returns JSON.
    fn get_json<T: DeserializeOwned>(
        &self,
        get: unsafe extern "C" fn(*mut sys::DailyRawCallClient) -> *const c_char,
    ) -> Result<T> {
        let json = self.with_raw(|raw| unsafe { take_string(get(raw)) })?;
        parse_json(json)
    }

    // Connection

    /// Joins the meeting at `url`, with a meeting token if the room needs
    /// one, and the inputs, publishing and connection settings to join with.
    pub fn join(
        &self,
        url: &str,
        token: Option<&str>,
        settings: Option<&ClientSettings>,
    ) -> Request<JoinData> {
        let (url, token, settings) = args!(cstring(url), opt_cstring(token), opt_json(settings));
        self.request(typed, |raw, id| unsafe {
            sys::daily_core_call_client_join(
                raw,
                id,
                url.as_ptr(),
                opt_ptr(&token),
                opt_ptr(&settings),
            )
        })
    }

    /// Leaves the meeting.
    pub fn leave(&self) -> Request<()> {
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_leave(raw, id)
        })
    }

    /// The call configuration for a meeting URL and token, without joining.
    pub fn call_config_for(&self, url: &str, token: Option<&str>) -> Request<CallConfig> {
        let (url, token) = args!(cstring(url), opt_cstring(token));
        self.request(typed, |raw, id| unsafe {
            sys::daily_core_call_client_call_config_for(raw, id, url.as_ptr(), opt_ptr(&token))
        })
    }

    /// Sends Daily's HTTPS and WebSocket connections through a proxy. `None`
    /// removes the proxy.
    pub fn set_proxy_url(&self, proxy_url: Option<&str>) -> Request<()> {
        let (proxy_url,) = args!(opt_cstring(proxy_url));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_set_proxy_url(raw, id, opt_ptr(&proxy_url))
        })
    }

    /// Sets custom ICE servers. `None` removes them.
    pub fn set_ice_config(&self, ice_config: Option<&IceConfig>) -> Request<()> {
        let (ice_config,) = args!(opt_json(ice_config));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_set_ice_config(raw, id, opt_ptr(&ice_config))
        })
    }

    /// The state of the call.
    pub fn call_state(&self) -> Result<CallState> {
        let state = self.with_raw(|raw| unsafe { sys::daily_core_call_client_call_state(raw) })?;
        Ok(match state {
            sys::DailyCallState::DailyCallState_Initialized => CallState::Initialized,
            sys::DailyCallState::DailyCallState_Joining => CallState::Joining,
            sys::DailyCallState::DailyCallState_Joined => CallState::Joined,
            sys::DailyCallState::DailyCallState_Leaving => CallState::Leaving,
            sys::DailyCallState::DailyCallState_Left => CallState::Left,
            other => {
                return Err(Error::InvalidResponse(format!(
                    "unknown call state {}",
                    other.0
                )));
            }
        })
    }

    // Participants

    /// The participants in the call, by session ID; this client is
    /// `"local"`.
    pub fn participants(&self) -> Result<HashMap<String, Participant>> {
        self.get_json(sys::daily_core_call_client_participants)
    }

    /// How many participants are in the call.
    pub fn participant_counts(&self) -> Result<ParticipantCounts> {
        self.get_json(sys::daily_core_call_client_participant_counts)
    }

    /// The loudest participant, if anyone is speaking.
    pub fn active_speaker(&self) -> Result<Option<Participant>> {
        self.get_json(sys::daily_core_call_client_active_speaker)
    }

    /// Sets this client's user name.
    pub fn set_user_name(&self, user_name: &str) -> Request<()> {
        let (user_name,) = args!(cstring(user_name));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_set_user_name(raw, id, user_name.as_ptr())
        })
    }

    /// Updates this client's permissions.
    pub fn update_permissions(&self, update: &PermissionsUpdate) -> Request<()> {
        let (update,) = args!(json(update));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_update_permissions(raw, id, update.as_ptr())
        })
    }

    /// Updates remote participants, by session ID, as a meeting owner or
    /// participant admin.
    pub fn update_remote_participants(
        &self,
        updates_by_id: &HashMap<String, RemoteParticipantUpdate>,
    ) -> Request<()> {
        let (updates,) = args!(json(updates_by_id));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_update_remote_participants(raw, id, updates.as_ptr())
        })
    }

    /// Ejects remote participants, by session ID, as a meeting owner.
    pub fn eject_remote_participants(&self, participant_ids: &[String]) -> Request<()> {
        let (ids,) = args!(json(participant_ids));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_eject_remote_participants(raw, id, ids.as_ptr())
        })
    }

    // Inputs, publishing and subscriptions

    /// The input settings.
    pub fn inputs(&self) -> Result<InputSettings> {
        self.get_json(sys::daily_core_call_client_inputs)
    }

    /// Updates the input settings that are set. An
    /// [`Event::InputsUpdated`] follows.
    pub fn update_inputs(&self, inputs: &InputSettings) -> Request<()> {
        let (inputs,) = args!(json(inputs));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_update_inputs(raw, id, inputs.as_ptr())
        })
    }

    /// The publishing settings.
    pub fn publishing(&self) -> Result<PublishingSettings> {
        self.get_json(sys::daily_core_call_client_publishing)
    }

    /// Updates the publishing settings that are set. An
    /// [`Event::PublishingUpdated`] follows.
    pub fn update_publishing(&self, publishing: &PublishingSettings) -> Request<()> {
        let (publishing,) = args!(json(publishing));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_update_publishing(raw, id, publishing.as_ptr())
        })
    }

    /// The subscription settings of each remote participant, by session ID.
    pub fn subscriptions(&self) -> Result<HashMap<String, SubscriptionSettings>> {
        self.get_json(sys::daily_core_call_client_subscriptions)
    }

    /// Updates the subscription settings of participants, by session ID, and
    /// of the participants of each profile, by profile name. An
    /// [`Event::SubscriptionsUpdated`] follows.
    pub fn update_subscriptions(
        &self,
        by_participant: Option<&HashMap<String, SubscriptionSettings>>,
        by_profile: Option<&HashMap<String, SubscriptionSettings>>,
    ) -> Request<()> {
        let (participants, profiles) = args!(opt_json(by_participant), opt_json(by_profile));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_update_subscriptions(
                raw,
                id,
                opt_ptr(&participants),
                opt_ptr(&profiles),
            )
        })
    }

    /// The subscription profiles, by name. Participants start in `"base"`.
    pub fn subscription_profiles(&self) -> Result<HashMap<String, SubscriptionMediaSettings>> {
        self.get_json(sys::daily_core_call_client_subscription_profiles)
    }

    /// Creates or updates subscription profiles, by name. An
    /// [`Event::SubscriptionProfilesUpdated`] follows.
    pub fn update_subscription_profiles(
        &self,
        profiles: &HashMap<String, SubscriptionMediaSettings>,
    ) -> Request<()> {
        let (profiles,) = args!(json(profiles));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_update_subscription_profiles(raw, id, profiles.as_ptr())
        })
    }

    // Custom tracks

    /// Adds a custom audio track to the call, as `name`.
    pub fn add_custom_audio_track(
        &self,
        name: &str,
        track: &CustomAudioTrack,
        ignore_audio_level: bool,
    ) -> Request<()> {
        let (name,) = args!(cstring(name));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_add_custom_audio_track(
                raw,
                id,
                name.as_ptr(),
                track.as_ptr(),
                ignore_audio_level as i32,
            )
        })
    }

    /// Replaces the custom audio track called `name`.
    pub fn update_custom_audio_track(
        &self,
        name: &str,
        track: &CustomAudioTrack,
        ignore_audio_level: bool,
    ) -> Request<()> {
        let (name,) = args!(cstring(name));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_update_custom_audio_track(
                raw,
                id,
                name.as_ptr(),
                track.as_ptr(),
                ignore_audio_level as i32,
            )
        })
    }

    /// Removes the custom audio track called `name`.
    pub fn remove_custom_audio_track(&self, name: &str) -> Request<()> {
        let (name,) = args!(cstring(name));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_remove_custom_audio_track(raw, id, name.as_ptr())
        })
    }

    /// Adds a custom video track to the call, as `name`.
    pub fn add_custom_video_track(&self, name: &str, track: &CustomVideoTrack) -> Request<()> {
        let (name,) = args!(cstring(name));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_add_custom_video_track(
                raw,
                id,
                name.as_ptr(),
                track.as_ptr(),
            )
        })
    }

    /// Replaces the custom video track called `name`.
    pub fn update_custom_video_track(&self, name: &str, track: &CustomVideoTrack) -> Request<()> {
        let (name,) = args!(cstring(name));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_update_custom_video_track(
                raw,
                id,
                name.as_ptr(),
                track.as_ptr(),
            )
        })
    }

    /// Removes the custom video track called `name`.
    pub fn remove_custom_video_track(&self, name: &str) -> Request<()> {
        let (name,) = args!(cstring(name));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_remove_custom_video_track(raw, id, name.as_ptr())
        })
    }

    // Renderers

    /// Calls `callback` with a participant's audio every `interval`, resampled
    /// to `sample_rate`. Replaces the participant's previous renderer for the
    /// same source.
    ///
    /// Daily Core delivers audio 10ms at a time, which `None` passes on as it
    /// comes, without a copy. Otherwise `interval` is a positive multiple of
    /// 10ms, and daily-rs collects the audio before calling back. Audio
    /// collected toward the next callback is dropped when the renderer is
    /// replaced or the client leaves.
    ///
    /// The callback runs on a Daily Core thread for this renderer, with audio
    /// borrowed for the length of the call: keep it short, and copy what you
    /// need to keep. A slow callback delays this renderer's audio. A callback
    /// that panics is removed.
    pub fn set_audio_renderer<F>(
        &self,
        participant_id: &str,
        source: AudioSource,
        sample_rate: u32,
        interval: Option<Duration>,
        callback: F,
    ) -> Request<()>
    where
        F: FnMut(AudioFrame<'_>) + Send + 'static,
    {
        let (participant, source_name, chunks) = args!(
            cstring(participant_id),
            cstring(source.as_str()),
            interval.map_or(Ok(1), chunks_of_10ms)
        );
        // Registered first, so the first frames find it.
        let renderer_id = self.shared.renderers.add_audio(
            participant_id,
            source.as_str(),
            collect_audio(chunks, callback),
        );
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_set_participant_audio_renderer(
                raw,
                id,
                renderer_id,
                participant.as_ptr(),
                source_name.as_ptr(),
                sample_rate,
            )
        })
    }

    /// Calls `callback` with each of a participant's video frames, in
    /// `color_format`. Replaces the participant's previous renderer for the
    /// same source.
    ///
    /// The callback runs on a Daily Core thread for this renderer, with the
    /// frame borrowed for the length of the call: keep it short, and copy
    /// what you need to keep. A slow callback delays this renderer's frames.
    /// A callback that panics is removed.
    pub fn set_video_renderer<F>(
        &self,
        participant_id: &str,
        source: VideoSource,
        color_format: ColorFormat,
        callback: F,
    ) -> Request<()>
    where
        F: FnMut(VideoFrame<'_>) + Send + 'static,
    {
        let (participant, source_name) = args!(cstring(participant_id), cstring(source.as_str()));
        let renderer_id =
            self.shared
                .renderers
                .add_video(participant_id, source.as_str(), Box::new(callback));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_set_participant_video_renderer(
                raw,
                id,
                renderer_id,
                participant.as_ptr(),
                source_name.as_ptr(),
                color_format.as_cstr().as_ptr(),
            )
        })
    }

    // Messages

    /// Sends an app message, any value that serializes to JSON, to a
    /// participant, or to everyone if `None`. It arrives as an
    /// [`Event::AppMessage`].
    pub fn send_app_message<T: Serialize + ?Sized>(
        &self,
        message: &T,
        participant_id: Option<&str>,
    ) -> Request<()> {
        let (message, participant) = args!(json(message), opt_cstring(participant_id));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_send_app_message(
                raw,
                id,
                message.as_ptr(),
                opt_ptr(&participant),
            )
        })
    }

    /// Sends a chat message to Daily Prebuilt.
    pub fn send_prebuilt_chat_message(
        &self,
        message: &str,
        user_name: Option<&str>,
        room: Option<&str>,
    ) -> Request<()> {
        let (message, user_name, room) =
            args!(cstring(message), opt_cstring(user_name), opt_cstring(room));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_send_prebuilt_chat_message(
                raw,
                id,
                message.as_ptr(),
                opt_ptr(&user_name),
                opt_ptr(&room),
            )
        })
    }

    // Audio levels

    /// Starts sending remote participants' audio levels every `interval`, in
    /// whole milliseconds. Fails if it's under 1ms.
    pub fn start_remote_participants_audio_level_observer(
        &self,
        interval: Duration,
    ) -> Request<()> {
        let (interval_ms,) = args!(observer_interval_ms(interval));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_start_remote_participants_audio_level_observer(
                raw,
                id,
                interval_ms,
            )
        })
    }

    /// Stops the audio levels from
    /// [`start_remote_participants_audio_level_observer()`](Self::start_remote_participants_audio_level_observer).
    pub fn stop_remote_participants_audio_level_observer(&self) -> Request<()> {
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_stop_remote_participants_audio_level_observer(raw, id)
        })
    }

    /// Starts sending the local audio level every `interval`, in whole
    /// milliseconds. Fails if it's under 1ms.
    pub fn start_local_audio_level_observer(&self, interval: Duration) -> Request<()> {
        let (interval_ms,) = args!(observer_interval_ms(interval));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_start_local_audio_level_observer(raw, id, interval_ms)
        })
    }

    /// Stops the audio level from
    /// [`start_local_audio_level_observer()`](Self::start_local_audio_level_observer).
    pub fn stop_local_audio_level_observer(&self) -> Request<()> {
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_stop_local_audio_level_observer(raw, id)
        })
    }

    // Recording

    /// Starts a cloud recording, as a meeting owner or streaming admin.
    pub fn start_recording(&self, properties: &RecordingProperties) -> Request<()> {
        let (properties,) = args!(json(properties));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_start_recording(raw, id, properties.as_ptr())
        })
    }

    /// Stops a recording: the only one if `None`.
    pub fn stop_recording(&self, stream_id: Option<&str>) -> Request<()> {
        let (stream_id,) = args!(opt_cstring(stream_id));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_stop_recording(raw, id, opt_ptr(&stream_id))
        })
    }

    /// Changes the layout of a recording: the only one if `None`.
    pub fn update_recording(
        &self,
        settings: &StreamingUpdateSettings,
        stream_id: Option<&str>,
    ) -> Request<()> {
        let (settings, stream_id) = args!(json(settings), opt_cstring(stream_id));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_update_recording(
                raw,
                id,
                settings.as_ptr(),
                opt_ptr(&stream_id),
            )
        })
    }

    // Live streaming

    /// Starts a live stream, as a meeting owner or streaming admin.
    pub fn start_live_stream(&self, properties: &LiveStreamProperties) -> Request<()> {
        let (properties,) = args!(json(properties));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_start_live_stream(raw, id, properties.as_ptr())
        })
    }

    /// Stops a live stream: the only one if `None`.
    pub fn stop_live_stream(&self, stream_id: Option<&str>) -> Request<()> {
        let (stream_id,) = args!(opt_cstring(stream_id));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_stop_live_stream(raw, id, opt_ptr(&stream_id))
        })
    }

    /// Changes the layout of a live stream: the only one if `None`.
    pub fn update_live_stream(
        &self,
        settings: &StreamingUpdateSettings,
        stream_id: Option<&str>,
    ) -> Request<()> {
        let (settings, stream_id) = args!(json(settings), opt_cstring(stream_id));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_update_live_stream(
                raw,
                id,
                settings.as_ptr(),
                opt_ptr(&stream_id),
            )
        })
    }

    /// Adds preconfigured endpoints to a live stream: the only one if `None`.
    pub fn add_live_streaming_endpoints(
        &self,
        endpoints: &LiveStreamEndpoints,
        stream_id: Option<&str>,
    ) -> Request<()> {
        let (endpoints, stream_id) = args!(json(endpoints), opt_cstring(stream_id));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_add_live_streaming_endpoints(
                raw,
                id,
                endpoints.as_ptr(),
                opt_ptr(&stream_id),
            )
        })
    }

    /// Removes preconfigured endpoints from a live stream: the only one if
    /// `None`.
    pub fn remove_live_streaming_endpoints(
        &self,
        endpoints: &LiveStreamEndpoints,
        stream_id: Option<&str>,
    ) -> Request<()> {
        let (endpoints, stream_id) = args!(json(endpoints), opt_cstring(stream_id));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_remove_live_streaming_endpoints(
                raw,
                id,
                endpoints.as_ptr(),
                opt_ptr(&stream_id),
            )
        })
    }

    // Transcription

    /// Starts transcribing the call, as a meeting owner or transcription
    /// admin. Messages arrive as [`Event::TranscriptionMessage`].
    pub fn start_transcription(&self, settings: Option<&TranscriptionSettings>) -> Request<()> {
        let (settings,) = args!(opt_json(settings));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_start_transcription(raw, id, opt_ptr(&settings))
        })
    }

    /// Stops transcribing the call.
    pub fn stop_transcription(&self) -> Request<()> {
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_stop_transcription(raw, id)
        })
    }

    /// Changes which participants are transcribed, by session ID: everyone
    /// if `None`.
    pub fn update_transcription(
        &self,
        participant_ids: Option<&[String]>,
        instance_id: Option<&str>,
    ) -> Request<()> {
        let (participants, instance_id) =
            args!(opt_json(participant_ids), opt_cstring(instance_id));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_update_transcription(
                raw,
                id,
                opt_ptr(&participants),
                opt_ptr(&instance_id),
            )
        })
    }

    // Dial-in and dial-out

    /// Calls a phone number or SIP URI, as a meeting owner. The callee joins
    /// as a participant.
    pub fn start_dialout(&self, properties: &DialoutSettings) -> Request<()> {
        let (properties,) = args!(json(properties));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_start_dialout(raw, id, properties.as_ptr())
        })
    }

    /// Hangs up a dial-out participant. The SIP headers are sent with the
    /// BYE.
    pub fn stop_dialout(
        &self,
        participant_id: &str,
        sip_headers: Option<&SipHeaders>,
    ) -> Request<()> {
        let (participant, sip_headers) = args!(cstring(participant_id), opt_json(sip_headers));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_stop_dialout_with_sip_headers(
                raw,
                id,
                participant.as_ptr(),
                opt_ptr(&sip_headers),
            )
        })
    }

    /// Sends DTMF tones to a dial-out participant.
    pub fn send_dtmf(&self, properties: &SendDtmfSettings) -> Request<()> {
        let (properties,) = args!(json(properties));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_send_dtmf(raw, id, properties.as_ptr())
        })
    }

    /// Transfers a SIP dial-in to another room, or a dial-out to another SIP
    /// URI or phone number.
    pub fn sip_call_transfer(&self, properties: &SipCallTransferSettings) -> Request<()> {
        let (properties,) = args!(json(properties));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_sip_call_transfer(raw, id, properties.as_ptr())
        })
    }

    /// Transfers a SIP dial-in to a SIP endpoint outside Daily.
    pub fn sip_refer(&self, properties: &SipCallTransferSettings) -> Request<()> {
        let (properties,) = args!(json(properties));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_sip_refer(raw, id, properties.as_ptr())
        })
    }

    /// Stops a dial-in.
    pub fn stop_dialin(&self, properties: &StopDialinSettings) -> Request<()> {
        let (properties,) = args!(json(properties));
        self.request(unit, |raw, id| unsafe {
            sys::daily_core_call_client_stop_dialin(raw, id, properties.as_ptr())
        })
    }

    // Stats

    /// The network stats of the call.
    pub fn network_stats(&self) -> Result<NetworkStats> {
        self.get_json(sys::daily_core_call_client_get_network_stats)
    }

    // Devices

    /// The devices Daily sees, including virtual devices.
    pub fn available_devices(&self) -> Result<AvailableDevices> {
        let json = self.with_raw(|raw| unsafe {
            take_string(sys::daily_core_call_client_available_devices(
                raw,
                ptr::null(),
            ))
        })?;
        parse_json(json)
    }

    /// Asks Daily to list the devices again, e.g. after creating a virtual
    /// device. An [`Event::AvailableDevicesUpdated`] follows if they changed.
    pub fn trigger_devices_changed(&self) -> Result<()> {
        self.with_raw(|raw| unsafe { sys::daily_core_call_client_trigger_devices_changed(raw) })
    }
}

impl Drop for CallClient {
    fn drop(&mut self) {
        self.release();
    }
}

impl std::fmt::Debug for CallClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let released = lock(&self.raw).is_none();
        f.debug_struct("CallClient")
            .field("released", &released)
            .finish_non_exhaustive()
    }
}
