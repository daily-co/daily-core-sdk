//! A bot that mirrors the call: what it hears through a virtual speaker, it
//! sends right back through a virtual microphone. It also prints when someone
//! starts and stops talking, with a VAD. Press Ctrl-C to leave.
//!
//! ```bash
//! cargo run --example mirror -- https://YOUR_DOMAIN.daily.co/ROOM [TOKEN]
//! ```

use std::time::Duration;

use daily::types::{CameraInput, ClientSettings, InputSettings, MicrophoneInput};
use daily::{CallClient, Vad, VirtualMicrophoneDevice, VirtualSpeakerDevice};

const SAMPLE_RATE: u32 = 16000;
const CHANNELS: usize = 1;
/// The frames in 10ms, what the VAD analyzes at a time.
const FRAMES_10MS: usize = SAMPLE_RATE as usize / 100;
/// How sure the VAD must be that it hears speech, from 0 to 1.
const SPEECH_CONFIDENCE: f32 = 0.9;
/// How long without speech before someone has stopped talking. The VAD hears
/// no speech in the short gaps between words.
const SILENCE_MS: u32 = 500;

#[tokio::main]
async fn main() -> daily::Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(url) = args.next() else {
        eprintln!("Usage: mirror ROOM_URL [TOKEN]");
        std::process::exit(1);
    };
    let token = args.next();

    // The speaker gives the bot the call's audio, and it talks through the
    // microphone, which it joins with.
    let speaker = VirtualSpeakerDevice::new("mirror-speaker", SAMPLE_RATE, CHANNELS)?;
    speaker.select()?;
    let microphone = VirtualMicrophoneDevice::new("mirror-mic", SAMPLE_RATE, CHANNELS)?;
    // Tells how likely 10ms of audio is speech.
    let mut vad = Vad::new(1000, SAMPLE_RATE, CHANNELS)?;

    let (client, _events) = CallClient::new()?;
    client.set_user_name("mirror").await?;
    // Joins with the virtual microphone, and no camera.
    let settings = ClientSettings::default().with_inputs(
        InputSettings::default()
            .with_camera(CameraInput::enabled(false))
            .with_microphone(MicrophoneInput::device(microphone.name())),
    );
    client.join(&url, token.as_deref(), Some(&settings)).await?;
    println!("Joined {url}. Say something. Press Ctrl-C to leave.");

    let mut speaking = false;
    let mut silence_ms = 0;

    // Created once, so a Ctrl-C while the loop is busy elsewhere isn't lost.
    let ctrl_c = tokio::signal::ctrl_c();
    tokio::pin!(ctrl_c);

    loop {
        // Each read waits for 10ms of audio, so the loop runs in real time.
        let samples = tokio::select! {
            _ = &mut ctrl_c => break,
            samples = speaker.read_frames(FRAMES_10MS) => samples,
        };
        if samples.is_empty() {
            // The speaker isn't playing yet.
            tokio::time::sleep(Duration::from_millis(10)).await;
            continue;
        }

        // Sends it back. The frames are sent without waiting for them: the
        // reads already keep the pace.
        drop(microphone.write_frames(&samples)?);

        // Prints when speech starts, and when there's been none for a while.
        if vad.analyze(&samples)? >= SPEECH_CONFIDENCE {
            if !speaking {
                println!("Someone is talking");
                speaking = true;
            }
            silence_ms = 0;
        } else if speaking {
            silence_ms += 10;
            if silence_ms >= SILENCE_MS {
                println!("Silence");
                speaking = false;
            }
        }
    }

    println!("Leaving...");
    client.leave().await?;
    Ok(())
}
