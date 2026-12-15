//! Tests in a real Daily room, with two clients in this process. They run when
//! `DAILY_ROOM_URL` is set, with `DAILY_ROOM_TOKEN` if the room needs one:
//!
//! ```bash
//! DAILY_ROOM_URL=https://YOUR_DOMAIN.daily.co/ROOM cargo test -p daily-rs --test room -- --include-ignored --nocapture
//! ```
//!
//! Every event Daily Core sends during the test must read into the daily-rs
//! types without losing a field.

use std::collections::HashMap;
use std::f32::consts::TAU;
use std::fmt::Debug;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use daily::types::{
    CameraInput, ClientSettings, InputSettings, MicrophoneInput, SubscriptionMediaSettings,
    SubscriptionSettings, SubscriptionState, VideoPublishing, VideoQuality, VideoSendSettings,
    VideoSubscription,
};
use daily::{
    AudioSource, CallClient, CallState, ColorFormat, CustomAudioSource, CustomAudioTrack,
    CustomVideoSource, CustomVideoTrack, Event, Events, VideoSource, VirtualMicrophoneDevice,
    VirtualSpeakerDevice,
};
use serde_json::{Value, json};
use tokio::time::{sleep, timeout};
use tracing::field::{Field, Visit};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::{Layer, Registry};

mod common;

const SAMPLE_RATE: u32 = 16000;
const WIDTH: u32 = 320;
const HEIGHT: u32 = 240;

/// Collects the JSON of every event Daily Core sends, from daily-rs's
/// `daily::event` trace logs.
struct RawEvents(Arc<Mutex<Vec<String>>>);

impl<S: tracing::Subscriber> Layer<S> for RawEvents {
    fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
        if event.metadata().target() != "daily::event" {
            return;
        }
        struct Message(String);
        impl Visit for Message {
            fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
                if field.name() == "message" {
                    self.0 = format!("{value:?}");
                }
            }
        }
        let mut message = Message(String::new());
        event.record(&mut message);
        self.0.lock().unwrap().push(message.0);
    }
}

/// 10ms chunks of a 440 Hz tone.
struct Tone {
    phase: f32,
}

impl Tone {
    fn next_chunk(&mut self) -> Vec<i16> {
        (0..SAMPLE_RATE / 100)
            .map(|_| {
                let sample = (self.phase.sin() * 0.3 * f32::from(i16::MAX)) as i16;
                self.phase = (self.phase + TAU * 440.0 / SAMPLE_RATE as f32) % TAU;
                sample
            })
            .collect()
    }
}

fn peak(samples: &[i16]) -> i16 {
    samples
        .iter()
        .map(|s| s.saturating_abs())
        .max()
        .unwrap_or(0)
}

/// Waits for the first event that `matches` returns something for.
async fn wait_for<T>(events: &mut Events, mut matches: impl FnMut(&Event) -> Option<T>) -> T {
    timeout(Duration::from_secs(30), async {
        loop {
            let event = events.recv().await.expect("events ended");
            if let Some(found) = matches(&event) {
                return found;
            }
        }
    })
    .await
    .expect("timed out waiting for an event")
}

/// Waits until `done` is true.
async fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    timeout(Duration::from_secs(30), async {
        while !done() {
            sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for {what}"));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs DAILY_ROOM_URL and the network"]
async fn two_clients_in_a_room() {
    let Some(url) = std::env::var("DAILY_ROOM_URL")
        .ok()
        .filter(|url| !url.is_empty())
    else {
        eprintln!("DAILY_ROOM_URL isn't set: skipping");
        return;
    };
    let token = std::env::var("DAILY_ROOM_TOKEN")
        .ok()
        .filter(|token| !token.is_empty());
    let token = token.as_deref();

    let raw_events = Arc::new(Mutex::new(Vec::new()));
    let subscriber = Registry::default().with(
        RawEvents(raw_events.clone()).with_filter(
            tracing_subscriber::filter::Targets::new()
                .with_target("daily::event", tracing::Level::TRACE),
        ),
    );
    tracing::subscriber::set_global_default(subscriber).unwrap();

    // Alice sends a tone from a virtual microphone, and receives the call's
    // audio from a virtual speaker.
    let microphone = VirtualMicrophoneDevice::new("test-mic", SAMPLE_RATE, 1).unwrap();
    let speaker = VirtualSpeakerDevice::new("test-speaker", SAMPLE_RATE, 1).unwrap();
    speaker.select().unwrap();

    // Bob sends a tone from a custom audio track and frames from a custom
    // video track.
    let audio_source = CustomAudioSource::new();
    let audio_track = CustomAudioTrack::new(&audio_source);
    let video_source = Arc::new(CustomVideoSource::new());
    let video_track = CustomVideoTrack::new(&video_source);

    let (alice, mut alice_events) = CallClient::new().unwrap();
    let (bob, mut bob_events) = CallClient::new().unwrap();

    let config = alice.call_config_for(&url, token).await.unwrap();
    println!("room: {}", config.room_name);

    // Join.

    alice.set_user_name("alice").await.unwrap();
    let alice_settings = ClientSettings {
        inputs: Some(InputSettings {
            camera: Some(CameraInput::enabled(false)),
            microphone: Some(MicrophoneInput::device("test-mic")),
            ..Default::default()
        }),
        ..Default::default()
    };
    let joined = alice
        .join(&url, token, Some(&alice_settings))
        .await
        .unwrap();
    assert!(joined.participants["local"].info.is_local);
    assert_eq!(alice.call_state(), Ok(CallState::Joined));

    bob.set_user_name("bob").await.unwrap();
    let bob_settings = ClientSettings {
        inputs: Some(InputSettings {
            camera: Some(CameraInput::custom_track(video_track.id())),
            microphone: Some(MicrophoneInput::custom_track(audio_track.id())),
            ..Default::default()
        }),
        ..Default::default()
    };
    let joined = bob.join(&url, token, Some(&bob_settings)).await.unwrap();
    let bob_id = joined.participants["local"].id.clone();
    let alice_id = alice.participants().unwrap()["local"].id.clone();

    let joined = wait_for(&mut alice_events, |event| match event {
        Event::ParticipantJoined { participant } if participant.id == bob_id => {
            Some(participant.clone())
        }
        _ => None,
    })
    .await;
    assert_eq!(joined.info.user_name.as_deref(), Some("bob"));
    assert!(!joined.info.is_local);

    let participants = alice.participants().unwrap();
    assert!(participants.contains_key(&bob_id));
    assert!(alice.participant_counts().unwrap().present >= 2);

    // Send media in the background while the test runs.

    let sending = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let audio = {
        let sending = sending.clone();
        tokio::spawn(async move {
            let mut tone = Tone { phase: 0.0 };
            while sending.load(Ordering::Relaxed) {
                let chunk = tone.next_chunk();
                audio_source
                    .write_frames(&chunk, SAMPLE_RATE, 1)
                    .unwrap()
                    .await;
            }
        })
    };
    let virtual_audio = {
        let sending = sending.clone();
        tokio::spawn(async move {
            let mut tone = Tone { phase: 0.0 };
            while sending.load(Ordering::Relaxed) {
                let chunk = tone.next_chunk();
                // Returns at once while the microphone isn't in use.
                if microphone.write_frames(&chunk).unwrap().await == 0 {
                    sleep(Duration::from_millis(10)).await;
                }
            }
        })
    };
    let video = {
        let sending = sending.clone();
        let video_source = video_source.clone();
        tokio::spawn(async move {
            let mut frame = vec![0u8; ColorFormat::Rgba.frame_size(WIDTH, HEIGHT)];
            let mut n = 0u8;
            while sending.load(Ordering::Relaxed) {
                frame.fill(n);
                n = n.wrapping_add(4);
                video_source
                    .write_frame(&frame, WIDTH, HEIGHT, ColorFormat::Rgba)
                    .unwrap();
                sleep(Duration::from_millis(33)).await;
            }
        })
    };

    // Alice receives Bob's audio and video.

    let audio_peak = Arc::new(AtomicU32::new(0));
    alice
        .set_audio_renderer(&bob_id, AudioSource::Microphone, SAMPLE_RATE, {
            let audio_peak = audio_peak.clone();
            move |frame| {
                assert_eq!(frame.sample_rate(), SAMPLE_RATE);
                audio_peak.fetch_max(peak(frame.samples()) as u32, Ordering::Relaxed);
            }
        })
        .await
        .unwrap();
    let video_frames = Arc::new(AtomicUsize::new(0));
    alice
        .set_video_renderer(&bob_id, VideoSource::Camera, ColorFormat::Rgba, {
            let video_frames = video_frames.clone();
            move |frame| {
                assert_eq!(
                    frame.buffer().len(),
                    ColorFormat::Rgba.frame_size(frame.width(), frame.height())
                );
                video_frames.fetch_add(1, Ordering::Relaxed);
            }
        })
        .await
        .unwrap();
    wait_until("Bob's audio", || audio_peak.load(Ordering::Relaxed) > 1000).await;
    wait_until("Bob's video", || video_frames.load(Ordering::Relaxed) > 10).await;
    println!(
        "alice got bob's audio (peak {}) and {} video frames",
        audio_peak.load(Ordering::Relaxed),
        video_frames.load(Ordering::Relaxed)
    );

    // Bob receives Alice's virtual microphone.

    let mic_peak = Arc::new(AtomicU32::new(0));
    bob.set_audio_renderer(&alice_id, AudioSource::Microphone, SAMPLE_RATE, {
        let mic_peak = mic_peak.clone();
        move |frame| {
            mic_peak.fetch_max(peak(frame.samples()) as u32, Ordering::Relaxed);
        }
    })
    .await
    .unwrap();
    wait_until("Alice's virtual microphone", || {
        mic_peak.load(Ordering::Relaxed) > 1000
    })
    .await;
    println!(
        "bob got alice's virtual microphone (peak {})",
        mic_peak.load(Ordering::Relaxed)
    );

    // The virtual speaker plays the call's audio.

    let mut speaker_peak = 0;
    timeout(Duration::from_secs(30), async {
        while speaker_peak <= 1000 {
            let samples = speaker.read_frames(SAMPLE_RATE as usize / 100).await;
            if samples.is_empty() {
                sleep(Duration::from_millis(10)).await;
            }
            speaker_peak = speaker_peak.max(peak(&samples));
        }
    })
    .await
    .expect("timed out waiting for the virtual speaker");
    println!("the virtual speaker played the call (peak {speaker_peak})");

    // App messages.

    alice
        .send_app_message(&json!({"hello": "bob"}), Some(&bob_id))
        .await
        .unwrap();
    let (message, from) = wait_for(&mut bob_events, |event| match event {
        Event::AppMessage { message, from } => Some((message.clone(), from.clone())),
        _ => None,
    })
    .await;
    assert_eq!(message, json!({"hello": "bob"}));
    assert_eq!(from, alice_id);

    // Settings.

    alice
        .update_inputs(&InputSettings {
            microphone: Some(MicrophoneInput::enabled(false)),
            ..Default::default()
        })
        .await
        .unwrap();
    let inputs = wait_for(&mut alice_events, |event| match event {
        Event::InputsUpdated { inputs } => Some(inputs.clone()),
        _ => None,
    })
    .await;
    assert_eq!(inputs.microphone.unwrap().is_enabled, Some(false));
    assert_eq!(
        alice.inputs().unwrap().microphone.unwrap().is_enabled,
        Some(false)
    );

    bob.update_publishing(&daily::types::PublishingSettings {
        camera: Some(VideoPublishing {
            send_settings: Some(VideoSendSettings {
                max_quality: Some(VideoQuality::Low),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    })
    .await
    .unwrap();
    let publishing = bob.publishing().unwrap();
    assert_eq!(
        publishing
            .camera
            .unwrap()
            .send_settings
            .unwrap()
            .max_quality,
        Some(VideoQuality::Low)
    );

    let by_participant = HashMap::from([(
        bob_id.clone(),
        SubscriptionSettings {
            profile: None,
            media: Some(SubscriptionMediaSettings {
                screen_video: Some(SubscriptionState::Unsubscribed.into()),
                ..Default::default()
            }),
        },
    )]);
    alice
        .update_subscriptions(Some(&by_participant), None)
        .await
        .unwrap();
    let subscriptions = alice.subscriptions().unwrap();
    assert_eq!(
        subscriptions[&bob_id]
            .media
            .as_ref()
            .unwrap()
            .screen_video
            .as_ref()
            .unwrap()
            .subscription_state,
        Some(SubscriptionState::Unsubscribed)
    );

    let profiles = HashMap::from([(
        "small".to_string(),
        SubscriptionMediaSettings {
            camera: Some(VideoSubscription::with_max_quality(
                SubscriptionState::Subscribed,
                VideoQuality::Low,
            )),
            ..Default::default()
        },
    )]);
    alice.update_subscription_profiles(&profiles).await.unwrap();
    assert!(alice.subscription_profiles().unwrap().contains_key("small"));

    // Stats and devices.

    alice.start_local_audio_level_observer(200).await.unwrap();
    alice
        .start_remote_participants_audio_level_observer(200)
        .await
        .unwrap();
    let levels = wait_for(&mut alice_events, |event| match event {
        Event::RemoteParticipantsAudioLevel {
            participants_audio_level,
        } if participants_audio_level.contains_key(&bob_id) => {
            Some(participants_audio_level.clone())
        }
        _ => None,
    })
    .await;
    println!("bob's audio level: {}", levels[&bob_id]);

    let stats = alice.network_stats().unwrap();
    assert!(stats.quality <= 100);
    let devices = alice.available_devices().unwrap();
    assert!(devices.microphone.iter().any(|d| d.device_id == "test-mic"));
    assert!(
        devices
            .speaker
            .iter()
            .any(|d| d.device_id == "test-speaker")
    );

    // Leave.

    sending.store(false, Ordering::Relaxed);
    let _ = tokio::join!(audio, virtual_audio, video);

    bob.leave().await.unwrap();
    let (left, reason) = wait_for(&mut alice_events, |event| match event {
        Event::ParticipantLeft {
            participant,
            reason,
        } if participant.id == bob_id => Some((participant.id.clone(), *reason)),
        _ => None,
    })
    .await;
    assert_eq!(left, bob_id);
    println!("bob left: {reason:?}");
    alice.leave().await.unwrap();
    assert_eq!(alice.call_state(), Ok(CallState::Left));
    drop((alice, bob, alice_events, bob_events));

    // Every event must read without losing a field.

    let raw_events = raw_events.lock().unwrap();
    let mut actions = HashMap::<String, usize>::new();
    for json in raw_events.iter() {
        let json: Value = serde_json::from_str(json).unwrap();
        let action = json["action"].as_str().unwrap().to_string();
        *actions.entry(action.clone()).or_default() += 1;
        if action == "request-completed" {
            continue;
        }
        common::check::<Event>(&action, &json);
    }
    println!("checked {} events: {actions:?}", raw_events.len());
}
