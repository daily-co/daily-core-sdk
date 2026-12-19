# daily-rs

daily-rs is a Rust client for [Daily](https://daily.co) built on top of the
[Daily Core SDK](https://github.com/daily-co/daily-core-sdk). Use it to build
apps that join Daily calls, such as bots and media pipelines.

- Join calls, and manage participants, permissions and subscriptions.
- Receive each participant's audio and video as raw frames, without copies.
- Send audio and video from your own code, with custom tracks or virtual
  microphone and camera devices.
- Get the call's mixed audio with a virtual speaker, and detect speech with
  the built-in VAD.
- Send and receive app messages, and observe audio levels and network stats.
- Start recordings, live streams and transcriptions, and dial out or transfer
  SIP calls.

[API documentation](https://docs.rs/daily-rs) ·
[Examples](https://github.com/daily-co/daily-core-sdk/tree/main/rust/daily-rs/examples) ·
[Daily documentation](https://docs.daily.co)

## Installing

```toml
[dependencies]
daily-rs = "0.2"
```

The [`daily-core-sys`](https://crates.io/crates/daily-core-sys) crate downloads
the Daily Core SDK and links it for you. Supported targets: `x86_64` and
`aarch64` Linux (glibc 2.28 or newer), `x86_64` and `aarch64` macOS, and
`x86_64` Windows (MSVC).

## Example

```rust
use daily::types::{CameraInput, ClientSettings, InputSettings, MicrophoneInput};
use daily::{AudioSource, CallClient, Event};

#[tokio::main]
async fn main() -> daily::Result<()> {
    let (client, mut events) = CallClient::new()?;

    let settings = ClientSettings::default().with_inputs(
        InputSettings::default()
            .with_camera(CameraInput::enabled(false))
            .with_microphone(MicrophoneInput::enabled(false)),
    );
    client.join("https://YOUR_DOMAIN.daily.co/ROOM", None, Some(&settings)).await?;

    while let Some(event) = events.recv().await {
        if let Event::ParticipantJoined { participant } = event {
            client
                .set_audio_renderer(
                    &participant.id,
                    AudioSource::Microphone,
                    16000,
                    // Each 10ms, as Daily Core delivers it.
                    None,
                    |frame| {
                        // 10ms of 16-bit samples.
                        let _samples: &[i16] = frame.samples();
                    },
                )
                .await?;
        }
    }

    Ok(())
}
```

The [repository](https://github.com/daily-co/daily-core-sdk/tree/main/rust/daily-rs/examples)
has more examples:

- `join`: joins a room, prints the call's events and the audio level of each
  remote participant, and answers `ping` in the chat with `pong`.
- `play_wav`: plays a WAV file into a room as the microphone.
- `record_wav`: records each participant to a WAV file.
- `send_video`: sends an animated test pattern as the camera.
- `mirror`: a bot that sends back what it hears, with a virtual speaker and a
  virtual microphone, and prints when someone talks, with a VAD.

From a clone of the repository:

```bash
cd rust/daily-rs
cargo run --example mirror -- https://YOUR_DOMAIN.daily.co/ROOM
```

## Building offline

To use an SDK you already have, set `DAILY_CORE_SDK_DIR` to the unpacked SDK.
To build without network dependencies at all, turn off the default `download`
feature, and `DAILY_CORE_SDK_DIR` is then required:

```toml
[dependencies]
daily-rs = { version = "0.2", default-features = false }
```

## Shipping your app

`cargo run` and `cargo test` find the Daily Core library on their own. When you
install or package your app, ship the library with it:

- **Linux:** `libdaily_core.so`
- **macOS:** `libdaily_core.dylib`
- **Windows:** `daily_core.dll`, next to the app's `.exe`

On Linux and macOS, also give the app an rpath where it finds the library,
with a `build.rs` in your app:

```rust
fn main() {
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        // The library next to the app.
        Ok("linux") => println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN"),
        // The library in the app bundle's Frameworks folder.
        Ok("macos") => println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/../Frameworks"),
        _ => {}
    }
}
```

That build script can find the library in the `lib/` (and `bin/` on Windows)
folder of the `DEP_DAILY_CORE_ROOT` environment variable, if your app depends
on `daily-core-sys` too.

## License

BSD 2-Clause License. See
[LICENSE](https://github.com/daily-co/daily-core-sdk/blob/main/rust/daily-rs/LICENSE).
