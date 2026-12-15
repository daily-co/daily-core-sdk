# daily-rs

daily-rs is a Rust client for [Daily](https://daily.co) built on top of the
[Daily C/C++ SDK](https://github.com/daily-co/daily-core-sdk). The
[`daily-core-sys`](https://crates.io/crates/daily-core-sys) crate downloads and
links the SDK for you.

Supported targets: `x86_64` and `aarch64` Linux (glibc 2.28 or newer),
`x86_64` and `aarch64` macOS, and `x86_64` Windows (MSVC).

```toml
[dependencies]
daily-rs = "0.1"
```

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
                .set_audio_renderer(&participant.id, AudioSource::Microphone, 16000, |frame| {
                    // 10ms of 16-bit samples, borrowed from Daily Core.
                    let _samples: &[i16] = frame.samples();
                })
                .await?;
        }
    }

    Ok(())
}
```

More in [`examples/`](examples):

```bash
cargo run --example join -- https://YOUR_DOMAIN.daily.co/ROOM
cargo run --example send_audio -- https://YOUR_DOMAIN.daily.co/ROOM
cargo run --example echo_bot -- https://YOUR_DOMAIN.daily.co/ROOM
```

## How it works

- **Requests**: methods like `join()` send the request right away and return a
  `Request`. Await it for the result, or drop it if you don't need the result.
  It works with any async runtime, and `Request::wait()` blocks for code that
  isn't async.
- **Events**: arrive in order on the `Events` returned by `CallClient::new()`.
  They're buffered until you read them, with no limit: keep reading them, or
  drop the `Events` if you don't need them.
- **Releasing the client**: dropping the `CallClient` (or calling
  `release()`) blocks until Daily Core has stopped it. Leave the call first.
- **Audio and video**: renderer callbacks get each frame borrowed from Daily
  Core, without a copy, on a Daily Core thread for that renderer. Keep them
  short and copy what you need to keep.
- **Virtual devices**: `VirtualMicrophoneDevice` and `VirtualCameraDevice` send
  what you write, as if they were real devices, and `VirtualSpeakerDevice`
  gives you the call's mixed audio. `Vad` detects speech.
- **Settings and events**: typed, in `daily::types`, with the same fields as in
  [daily-js](https://docs.daily.co/reference/daily-js). Settings you send have
  every field optional: build them from `default()` with the `with_*`
  setters.

## Testing

`cargo test` runs against the real Daily Core library. The tests that need a
Daily room run when `DAILY_ROOM_URL` is set:

```bash
DAILY_ROOM_URL=https://YOUR_DOMAIN.daily.co/ROOM cargo test -- --include-ignored
```

They join two clients, send audio and video between them, and check that every
event Daily Core sends reads into the daily-rs types without losing a field.

## Building offline

To use an SDK you already have, set `DAILY_CORE_SDK_DIR` to the unpacked SDK.
To build without network dependencies at all, turn off the default `download`
feature, and `DAILY_CORE_SDK_DIR` is then required:

```toml
[dependencies]
daily-rs = { version = "0.1", default-features = false }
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

BSD 2-Clause License. See [LICENSE](LICENSE).
