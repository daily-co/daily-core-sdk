# Changelog

All notable changes to **daily-rs** will be documented in this file. For the
changes in Daily Core itself, see the
[Daily Core SDK CHANGELOG](https://github.com/daily-co/daily-core-sdk/blob/main/CHANGELOG.md).

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-18

### Changed

- Updated to the Daily Core SDK 0.28.0, through `daily-core-sys` 0.28.0.

- Dropping a `VirtualCameraDevice`, `VirtualMicrophoneDevice` or
  `VirtualSpeakerDevice` now removes the device. Before, dropping it did
  nothing, and the device lived until the process exited. A call stops getting
  video or audio from a device once it's dropped, even if the call selected it
  by name, so keep the device for as long as the call uses it.

### Fixed

- Dropping a `CustomAudioSource`, `CustomVideoSource`, `Vad` or virtual device
  now frees it. Before, they lived until the process exited. Tracks keep their
  own reference to their source, so a source can be dropped while a track still
  uses it.

- Dropping a `CustomAudioTrack` or `CustomVideoTrack` now frees it.

## [0.1.0] - 2026-12-15

### Added

- First release: a Rust client for Daily built on top of the Daily Core SDK
  0.27.0, through `daily-core-sys` 0.27.0.

- `CallClient` joins and leaves calls, and manages participants, permissions,
  inputs, publishing, subscriptions and subscription profiles. Requests return
  `Request` futures that work with any async runtime, or block with `wait()`.

- Events arrive in order on the `Events` channel returned with the client,
  typed as `Event`. Settings, participants and event payloads are typed in
  `daily::types`, with a `with_*` setter for each settings field.

- Audio and video renderers call back with each participant's frames. Audio
  renderers take an optional interval: Daily Core's 10ms frames, or a longer
  multiple of 10ms.

- Custom audio and video tracks, virtual microphone, camera and speaker
  devices, and a voice activity detector (`Vad`).

- App messages, Daily Prebuilt chat messages, audio level observers and
  network stats.

- Recording, live streaming, transcription, dial-in, dial-out, DTMF and SIP
  call transfers.

- The Daily Core SDK is downloaded by `daily-core-sys`, behind the default
  `download` feature, or found in `DAILY_CORE_SDK_DIR`.

- Examples: `join`, `play_wav`, `record_wav`, `send_video` and `mirror`.
