//! A bot that repeats what it hears. It listens to the call through a virtual
//! speaker, finds speech with a VAD, and when someone pauses, says what they
//! said back through a virtual microphone. Press Ctrl-C to leave.
//!
//! ```bash
//! cargo run --example echo_bot -- https://YOUR_DOMAIN.daily.co/ROOM [TOKEN]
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
/// How long a pause ends what someone said.
const PAUSE_MS: u32 = 700;
/// The longest the bot repeats.
const MAX_SPEECH_MS: u32 = 10_000;

#[tokio::main]
async fn main() -> daily::Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(url) = args.next() else {
        eprintln!("Usage: echo_bot ROOM_URL [TOKEN]");
        std::process::exit(1);
    };
    let token = args.next();

    // The speaker gives the bot the call's audio, and it talks through the
    // microphone, which it joins with.
    let speaker = VirtualSpeakerDevice::new("echo-speaker", SAMPLE_RATE, CHANNELS)?;
    speaker.select()?;
    let microphone = VirtualMicrophoneDevice::new("echo-mic", SAMPLE_RATE, CHANNELS)?;
    let mut vad = Vad::new(1000, SAMPLE_RATE, CHANNELS)?;

    let (client, _events) = CallClient::new()?;
    client.set_user_name("echo-bot").await?;
    let settings = ClientSettings::default().with_inputs(
        InputSettings::default()
            .with_camera(CameraInput::enabled(false))
            .with_microphone(MicrophoneInput::device(microphone.name())),
    );
    client.join(&url, token.as_deref(), Some(&settings)).await?;
    println!("Joined {url}. Say something and pause. Press Ctrl-C to leave.");

    let mut speech = Vec::new();
    let mut speech_ms = 0;
    let mut pause_ms = 0;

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

        let is_speech = vad.analyze(&samples)? >= SPEECH_CONFIDENCE;
        if !is_speech && speech.is_empty() {
            continue;
        }
        speech.extend_from_slice(&samples);
        speech_ms += 10;
        pause_ms = if is_speech { 0 } else { pause_ms + 10 };

        if pause_ms >= PAUSE_MS || speech_ms >= MAX_SPEECH_MS {
            println!("Repeating {:.1}s", f64::from(speech_ms) / 1000.0);
            // The write resolves once the audio has been sent, in real time:
            // the bot doesn't listen while it talks.
            tokio::select! {
                _ = &mut ctrl_c => break,
                _ = microphone.write_frames(&speech)? => {}
            }
            speech.clear();
            speech_ms = 0;
            pause_ms = 0;
        }
    }

    println!("Leaving...");
    client.leave().await?;
    Ok(())
}
