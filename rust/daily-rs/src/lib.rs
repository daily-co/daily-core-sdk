//! A Rust client for [Daily](https://daily.co) built on top of the
//! [Daily Core SDK](https://github.com/daily-co/daily-core-sdk). Use it to
//! build apps that join Daily calls, such as bots and media pipelines.
//!
//! - Join calls, and manage participants, permissions and subscriptions.
//! - Receive each participant's audio and video as raw frames, without copies.
//! - Send audio and video from your own code, with custom tracks or virtual
//!   microphone and camera devices.
//! - Get the call's mixed audio with a virtual speaker, and detect speech with
//!   the built-in VAD.
//! - Send and receive app messages, and observe audio levels and network
//!   stats.
//! - Start recordings, live streams and transcriptions, and dial out or
//!   transfer SIP calls.
//!
//! The [`daily-core-sys`](daily_core_sys) crate downloads and links the SDK.
//! See its documentation for the supported platforms and for shipping the
//! library with your app.
//!
//! # Example
//!
//! ```no_run
//! use daily::{CallClient, Event};
//!
//! # async fn run() -> daily::Result<()> {
//! let (client, mut events) = CallClient::new()?;
//!
//! client.join("https://example.daily.co/room", None, None).await?;
//!
//! while let Some(event) = events.recv().await {
//!     match event {
//!         Event::ParticipantJoined { participant } => println!("joined: {}", participant.id),
//!         Event::ParticipantLeft { participant, .. } => println!("left: {}", participant.id),
//!         _ => {}
//!     }
//! }
//! # Ok(())
//! # }
//! ```
//!
//! # Requests
//!
//! Methods that change the call, like [`join()`](CallClient::join), send the
//! request to Daily Core right away and return a [`Request`]: await it to get
//! the result, or drop it if you don't need it. It works with any async
//! runtime, and [`Request::wait()`] blocks for code that isn't async.
//!
//! # Events
//!
//! Events arrive, in order, on the [`Events`] returned with the client.
//!
//! # Audio and video
//!
//! [`CallClient::set_audio_renderer()`] and
//! [`CallClient::set_video_renderer()`] call a function with each audio or
//! video frame, borrowed for the length of the call. Video frames, and audio
//! at Daily Core's 10ms, come from Daily Core without a copy; audio at a
//! longer interval is collected first.
//!
//! To send audio and video, write to a [`CustomAudioSource`] or
//! [`CustomVideoSource`], and add a track for it to the call.
//!
//! Virtual devices look like real devices to Daily: a
//! [`VirtualMicrophoneDevice`] or [`VirtualCameraDevice`] sends what you
//! write, and a [`VirtualSpeakerDevice`] gives you the call's mixed audio.
//! [`Vad`] detects speech.
//!
//! # Settings
//!
//! Settings, participants and event payloads are in [`types`], with the same
//! JSON fields as in [daily-js](https://docs.daily.co/reference/daily-js).
//! Settings you send have every field optional: build them from `default()`
//! with the `with_*` setters.

mod client;
mod context;
mod device;
mod error;
mod event;
mod media;
mod request;
pub mod types;

pub use client::CallClient;
pub use context::{InitOptions, LogLevel, init, set_log_level};
pub use device::{
    ReadFrames, Vad, VirtualCameraDevice, VirtualMicrophoneDevice, VirtualSpeakerDevice,
};
pub use error::{Error, Result};
pub use event::{CallStateError, Event, Events};
pub use media::{
    AudioFrame, AudioSource, ColorFormat, CustomAudioSource, CustomAudioTrack, CustomVideoSource,
    CustomVideoTrack, VideoFrame, VideoSource, WriteFrames,
};
pub use request::Request;
pub use types::CallState;

pub use daily_core_sys;
pub use serde_json;
