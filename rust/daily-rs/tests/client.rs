//! Tests against the real Daily Core library. They don't need a Daily room;
//! the ones marked `#[ignore]` need network access:
//!
//! ```bash
//! cargo test -p daily-rs -- --include-ignored
//! ```

use std::time::Duration;

use daily::{CallClient, CallState, CustomAudioSource, CustomAudioTrack, Error, Event};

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
fn invalid_argument_fails_without_sending() {
    let (client, _events) = CallClient::new().unwrap();
    assert!(matches!(
        client.set_user_name("bad\0name").wait(),
        Err(Error::InvalidArgument(_))
    ));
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
    let source = CustomAudioSource::new();
    let track = CustomAudioTrack::new(&source);
    assert!(!track.id().is_empty());
}

#[tokio::test]
async fn write_frames_completes() {
    let source = CustomAudioSource::new();
    let _track = CustomAudioTrack::new(&source);
    let frames = vec![0i16; 160];
    let written = tokio::time::timeout(
        Duration::from_secs(10),
        source.write_frames(&frames, 16000, 1).unwrap(),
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
