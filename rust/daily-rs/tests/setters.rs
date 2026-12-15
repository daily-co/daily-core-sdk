//! The `with_*` setters build the same settings as struct literals.

use daily::types::{
    CameraInput, CameraSettings, ClientSettings, InputSettings, MicrophoneInput, SubscriptionState,
    VideoQuality, VideoReceiveSettings, VideoSendSettings, VideoSubscription,
};
use serde_json::json;

#[test]
fn setters_match_struct_literals() {
    let literal = ClientSettings {
        inputs: Some(InputSettings {
            camera: Some(CameraInput {
                is_enabled: Some(true),
                settings: Some(CameraSettings {
                    device_id: Some("cam".into()),
                    width: Some(640),
                    ..Default::default()
                }),
            }),
            microphone: Some(MicrophoneInput::enabled(false)),
            ..Default::default()
        }),
        ..Default::default()
    };
    let built = ClientSettings::default().with_inputs(
        InputSettings::default()
            .with_camera(
                CameraInput::default().with_is_enabled(true).with_settings(
                    CameraSettings::default()
                        .with_device_id("cam")
                        .with_width(640),
                ),
            )
            .with_microphone(MicrophoneInput::enabled(false)),
    );
    assert_eq!(built, literal);
    assert_eq!(
        serde_json::to_value(&built).unwrap(),
        json!({
            "inputs": {
                "camera": {"isEnabled": true, "settings": {"deviceId": "cam", "width": 640}},
                "microphone": {"isEnabled": false},
            }
        })
    );
}

#[test]
fn adaptive_layer_max_bitrate_can_be_removed() {
    // `None` removes the cap: it's sent as `null`, unlike a field left unset.
    let settings = VideoSendSettings::default().with_adaptive_layer_max_bitrate(None);
    assert_eq!(
        serde_json::to_value(&settings).unwrap(),
        json!({"adaptiveLayerMaxBitrate": null})
    );
    let settings = VideoSendSettings::default().with_adaptive_layer_max_bitrate(Some(500_000));
    assert_eq!(
        serde_json::to_value(&settings).unwrap(),
        json!({"adaptiveLayerMaxBitrate": 500000})
    );
}

#[test]
fn video_subscription_with_max_quality() {
    let subscription =
        VideoSubscription::new(SubscriptionState::Subscribed).with_max_quality(VideoQuality::Low);
    assert_eq!(
        subscription,
        VideoSubscription::default()
            .with_subscription_state(SubscriptionState::Subscribed)
            .with_receive_settings(
                VideoReceiveSettings::default().with_max_quality(VideoQuality::Low)
            )
    );
    assert_eq!(
        serde_json::to_value(&subscription).unwrap(),
        json!({"subscriptionState": "subscribed", "receiveSettings": {"maxQuality": "low"}})
    );
}
