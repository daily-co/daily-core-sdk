//! Tests against the real Daily Core library. They don't need a Daily room;
//! the ones marked `#[ignore]` need network access:
//!
//! ```bash
//! cargo test -p daily-rs -- --include-ignored
//! ```

use std::time::Duration;

use daily::{
    AudioSource, CallClient, CallState, ColorFormat, CustomAudioSource, CustomAudioTrack,
    CustomVideoSource, CustomVideoTrack, Error, Event, Vad, VirtualCameraDevice,
    VirtualMicrophoneDevice, VirtualSpeakerDevice,
};

#[test]
fn new_client_is_initialized() {
    let (client, _events) = CallClient::new().unwrap();
    assert_eq!(client.call_state(), Ok(CallState::Initialized));
    assert!(client.participants().unwrap().contains_key("local"));
    assert!(client.inputs().unwrap().camera.is_some());
}

#[test]
fn released_client_fails_requests_and_ends_events() {
    let (client, mut events) = CallClient::new().unwrap();
    client.release();

    assert_eq!(client.call_state(), Err(Error::Released));
    assert_eq!(client.leave().wait(), Err(Error::Released));
    assert_eq!(events.blocking_recv(), None);

    // Releasing again does nothing.
    client.release();
}

#[test]
fn participant_id_lists() {
    let (client, _events) = CallClient::new().unwrap();
    client.release();

    // Participant IDs arrive as Strings.
    let ids = vec!["a".to_string(), "b".to_string()];
    assert_eq!(
        client.eject_remote_participants(&ids).wait(),
        Err(Error::Released)
    );
    assert_eq!(
        client.update_transcription(Some(&ids), None).wait(),
        Err(Error::Released)
    );
    assert_eq!(
        client.update_transcription(None, None).wait(),
        Err(Error::Released)
    );
}

#[test]
fn invalid_argument_fails_without_sending() {
    let (client, _events) = CallClient::new().unwrap();
    assert!(matches!(
        client.set_user_name("bad\0name").wait(),
        Err(Error::InvalidArgument(_))
    ));
    // Daily Core would turn an interval of 0 into its default.
    for interval in [Duration::ZERO, Duration::from_micros(999)] {
        assert!(matches!(
            client.start_local_audio_level_observer(interval).wait(),
            Err(Error::InvalidArgument(_))
        ));
        assert!(matches!(
            client
                .start_remote_participants_audio_level_observer(interval)
                .wait(),
            Err(Error::InvalidArgument(_))
        ));
    }
    let renderer = client.set_audio_renderer(
        "someone",
        AudioSource::Microphone,
        16000,
        Some(Duration::from_millis(15)),
        |_| {},
    );
    assert!(matches!(renderer.wait(), Err(Error::InvalidArgument(_))));
}

#[test]
fn request_completes() {
    let (client, _events) = CallClient::new().unwrap();
    assert_eq!(client.set_user_name("daily-rs test").wait(), Ok(()));
}

#[tokio::test]
async fn requests_complete_in_async_code() {
    let (client, _events) = CallClient::new().unwrap();
    let result = tokio::time::timeout(
        Duration::from_secs(10),
        client.set_user_name("daily-rs test"),
    )
    .await;
    assert_eq!(result, Ok(Ok(())));
}

#[test]
fn many_concurrent_requests_complete() {
    let (client, _events) = CallClient::new().unwrap();
    let requests: Vec<_> = (0..100)
        .map(|i| client.set_user_name(&format!("user {i}")))
        .collect();
    for request in requests {
        assert_eq!(request.wait(), Ok(()));
    }
}

#[test]
fn custom_audio_track_has_an_id() {
    let source = CustomAudioSource::new(16000, 1).unwrap();
    let track = CustomAudioTrack::new(&source);
    assert!(!track.id().is_empty());
}

#[test]
fn custom_video_track_has_an_id() {
    let source = CustomVideoSource::new();
    let track = CustomVideoTrack::new(&source);
    assert!(!track.id().is_empty());
}

#[test]
fn custom_audio_source_format() {
    let source = CustomAudioSource::new(48000, 2).unwrap();
    assert_eq!((source.sample_rate(), source.channels()), (48000, 2));
    // Writes are whole frames of the source's channels.
    assert!(matches!(
        source.write_frames(&[0; 3]),
        Err(Error::InvalidArgument(_))
    ));

    for (sample_rate, channels) in [(16000, 0), (0, 1), (u32::MAX, 1)] {
        assert!(matches!(
            CustomAudioSource::new(sample_rate, channels),
            Err(Error::InvalidArgument(_))
        ));
    }
}

#[tokio::test]
async fn write_frames_completes() {
    let source = CustomAudioSource::new(16000, 1).unwrap();
    let _track = CustomAudioTrack::new(&source);
    let frames = vec![0i16; 160];
    let written = tokio::time::timeout(
        Duration::from_secs(10),
        source.write_frames(&frames).unwrap(),
    )
    .await
    .expect("write_frames didn't complete");
    assert!(written <= 160);
}

#[tokio::test]
#[ignore = "needs network access"]
async fn joining_a_room_that_does_not_exist_fails() {
    let (client, mut events) = CallClient::new().unwrap();
    let url = "https://daily-rs-test-does-not-exist.daily.co/no-room";

    let result = tokio::time::timeout(Duration::from_secs(30), client.join(url, None, None))
        .await
        .expect("join didn't complete");
    let Err(Error::Request(message)) = result else {
        panic!("expected a request error, got {result:?}");
    };
    println!("join error: {message}");

    // The call state events arrive on the events channel. A failed room
    // lookup goes straight to leaving and left.
    let mut states = Vec::new();
    while let Some(event) = events.try_recv() {
        if let Event::CallStateUpdated { state, .. } = event {
            states.push(state);
        }
    }
    assert_eq!(states.last(), Some(&CallState::Left), "{states:?}");
}

#[test]
fn frames_must_be_whole() {
    assert_eq!(ColorFormat::Rgba.frame_size(4, 2), 32);
    assert_eq!(ColorFormat::Rgb.frame_size(4, 2), 24);
    // Odd sizes round the U and V planes up.
    assert_eq!(ColorFormat::I420.frame_size(3, 3), 9 + 2 * 4);

    let source = CustomVideoSource::new();
    assert!(matches!(
        source.write_frame(&[0; 31], 4, 2, ColorFormat::Rgba),
        Err(Error::InvalidArgument(_))
    ));
    source
        .write_frame(&[0; 32], 4, 2, ColorFormat::Rgba)
        .unwrap();

    let camera = VirtualCameraDevice::new("test-camera", 4, 2, ColorFormat::Rgb).unwrap();
    assert_eq!(camera.name(), "test-camera");
    assert!(matches!(
        camera.write_frame(&[0; 23]),
        Err(Error::InvalidArgument(_))
    ));
    camera.write_frame(&[0; 24]).unwrap();
}

#[test]
fn devices_outside_a_call() {
    // Nothing uses them, so writes and reads complete at once.
    let microphone = VirtualMicrophoneDevice::new("idle-mic", 16000, 1).unwrap();
    assert_eq!(microphone.write_frames_blocking(&[0; 160]).unwrap(), 0);
    assert!(matches!(
        VirtualMicrophoneDevice::new("stereo-mic", 16000, 2)
            .unwrap()
            .write_frames(&[0; 3]),
        Err(Error::InvalidArgument(_))
    ));

    let speaker = VirtualSpeakerDevice::new("idle-speaker", 16000, 1).unwrap();
    speaker.select().unwrap();
    assert!(speaker.read_frames_blocking(160).is_empty());

    let (client, _events) = CallClient::new().unwrap();
    let devices = client.available_devices().unwrap();
    assert!(devices.microphone.iter().any(|d| d.device_id == "idle-mic"));
    assert!(
        devices
            .speaker
            .iter()
            .any(|d| d.device_id == "idle-speaker")
    );
}

#[test]
fn dropped_devices_are_removed() {
    let camera = VirtualCameraDevice::new("dropped-camera", 4, 2, ColorFormat::Rgb).unwrap();
    let microphone = VirtualMicrophoneDevice::new("dropped-mic", 16000, 1).unwrap();
    let speaker = VirtualSpeakerDevice::new("dropped-speaker", 16000, 1).unwrap();
    speaker.select().unwrap();

    let (client, _events) = CallClient::new().unwrap();
    let listed = |name: &str| {
        let devices = client.available_devices().unwrap();
        [devices.camera, devices.microphone, devices.speaker]
            .iter()
            .flatten()
            .any(|d| d.device_id == name)
    };
    for name in ["dropped-camera", "dropped-mic", "dropped-speaker"] {
        assert!(listed(name), "{name} isn't listed");
    }

    drop(camera);
    drop(microphone);
    drop(speaker);
    for name in ["dropped-camera", "dropped-mic", "dropped-speaker"] {
        assert!(!listed(name), "{name} is still listed");
    }
}

#[test]
fn tracks_outlive_their_sources() {
    let audio_source = CustomAudioSource::new(16000, 1).unwrap();
    let audio_track = CustomAudioTrack::new(&audio_source);
    let video_source = CustomVideoSource::new();
    let video_track = CustomVideoTrack::new(&video_source);

    drop(audio_source);
    drop(video_source);
    assert!(!audio_track.id().is_empty());
    assert!(!video_track.id().is_empty());
}

#[test]
fn vad_analyzes_10ms() {
    let mut vad = Vad::new(1000, 16000, 1).unwrap();
    let silence = vad.analyze(&[0; 160]).unwrap();
    assert!((0.0..=1.0).contains(&silence), "{silence}");

    let mut stereo = Vad::new(1000, 16000, 2).unwrap();
    assert!(matches!(
        stereo.analyze(&[0; 3]),
        Err(Error::InvalidArgument(_))
    ));
}

#[test]
fn channels_must_fit_daily_core() {
    for channels in [0, 256] {
        assert!(matches!(
            Vad::new(1000, 16000, channels),
            Err(Error::InvalidArgument(_))
        ));
        assert!(matches!(
            VirtualMicrophoneDevice::new("bad-mic", 16000, channels),
            Err(Error::InvalidArgument(_))
        ));
        assert!(matches!(
            VirtualSpeakerDevice::new("bad-speaker", 16000, channels),
            Err(Error::InvalidArgument(_))
        ));
    }
}
