//! Joins a Daily room and sends a 440 Hz tone as the microphone. Press Ctrl-C
//! to leave.
//!
//! ```bash
//! cargo run --example send_audio -- https://YOUR_DOMAIN.daily.co/ROOM [TOKEN]
//! ```

use std::f32::consts::TAU;

use daily::types::{CameraInput, ClientSettings, InputSettings, MicrophoneInput};
use daily::{CallClient, CustomAudioSource, CustomAudioTrack};

const SAMPLE_RATE: u32 = 16000;
const CHANNELS: usize = 1;

#[tokio::main]
async fn main() -> daily::Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(url) = args.next() else {
        eprintln!("Usage: send_audio ROOM_URL [TOKEN]");
        std::process::exit(1);
    };
    let token = args.next();

    let source = CustomAudioSource::new();
    let track = CustomAudioTrack::new(&source);

    let (client, _events) = CallClient::new()?;

    let settings = ClientSettings::default().with_inputs(
        InputSettings::default()
            .with_camera(CameraInput::enabled(false))
            .with_microphone(MicrophoneInput::custom_track(track.id())),
    );
    client.join(&url, token.as_deref(), Some(&settings)).await?;
    println!("Joined {url}, sending a tone. Press Ctrl-C to leave.");

    // 20ms chunks. Awaiting each write paces the loop in real time.
    let chunk_frames = SAMPLE_RATE as usize / 50;
    let mut phase = 0f32;
    let mut chunk = vec![0i16; chunk_frames * CHANNELS];

    // Created once, so a Ctrl-C while the loop is busy elsewhere isn't lost.
    let ctrl_c = tokio::signal::ctrl_c();
    tokio::pin!(ctrl_c);

    loop {
        for sample in chunk.iter_mut() {
            *sample = (phase.sin() * 0.2 * f32::from(i16::MAX)) as i16;
            phase = (phase + TAU * 440.0 / SAMPLE_RATE as f32) % TAU;
        }
        tokio::select! {
            _ = &mut ctrl_c => break,
            _ = source.write_frames(&chunk, SAMPLE_RATE, CHANNELS)? => {}
        }
    }

    println!("Leaving...");
    client.leave().await?;
    Ok(())
}
