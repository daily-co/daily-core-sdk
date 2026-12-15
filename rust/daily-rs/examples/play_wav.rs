//! Joins a Daily room, waits for someone else to be there, plays a WAV file as
//! the microphone and leaves. Press Ctrl-C to stop early.
//!
//! ```bash
//! cargo run --example play_wav -- https://YOUR_DOMAIN.daily.co/ROOM FILE.wav [TOKEN]
//! ```

use std::error::Error;
use std::time::Duration;

use daily::types::{CameraInput, ClientSettings, InputSettings, MicrophoneInput};
use daily::{CallClient, CustomAudioSource, CustomAudioTrack, Event};
use hound::{SampleFormat, WavReader};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(url), Some(path)) = (args.next(), args.next()) else {
        eprintln!("Usage: play_wav ROOM_URL FILE.wav [TOKEN]");
        std::process::exit(1);
    };
    let token = args.next();

    let (mut samples, sample_rate, channels) = read_wav(&path)?;
    // Pads the audio with silence to a whole number of 10ms, which Daily Core
    // sends audio in: the write only resolves once the last 10ms is sent.
    let samples_10ms = sample_rate as usize / 100 * channels;
    samples.resize(samples.len().next_multiple_of(samples_10ms), 0);
    // The source sends audio in the file's format.
    let source = CustomAudioSource::new(sample_rate, channels)?;
    // The track sends what's written to the source, as the microphone.
    let track = CustomAudioTrack::new(&source);

    let (client, mut events) = CallClient::new()?;
    client.set_user_name("wav-player").await?;
    // Joins with the track as its microphone, and no camera.
    let settings = ClientSettings::default().with_inputs(
        InputSettings::default()
            .with_camera(CameraInput::enabled(false))
            .with_microphone(MicrophoneInput::custom_track(track.id())),
    );
    client.join(&url, token.as_deref(), Some(&settings)).await?;
    println!("Joined {url}.");

    // Created once, so a Ctrl-C while the loop is busy elsewhere isn't lost.
    let ctrl_c = tokio::signal::ctrl_c();
    tokio::pin!(ctrl_c);

    // Waits for someone to play the file to.
    let mut someone_here = client.participants()?.values().any(|p| !p.info.is_local);
    if !someone_here {
        println!("Waiting for someone to join...");
    }
    while !someone_here {
        tokio::select! {
            _ = &mut ctrl_c => break,
            event = events.recv() => match event {
                Some(Event::ParticipantJoined { .. }) => someone_here = true,
                Some(_) => {}
                None => break,
            }
        }
    }

    if someone_here {
        // Gives them a moment to subscribe to the audio.
        tokio::time::sleep(Duration::from_secs(1)).await;
        let seconds = samples.len() as f64 / channels as f64 / f64::from(sample_rate);
        println!("Playing {path} ({seconds:.1}s)...");
        // The write resolves once the whole file has been sent, in real time.
        tokio::select! {
            _ = &mut ctrl_c => {}
            _ = source.write_frames(&samples)? => {}
        }
    }

    println!("Leaving...");
    client.leave().await?;
    Ok(())
}

/// Reads a WAV file as 16-bit samples, with its sample rate and channels.
fn read_wav(path: &str) -> Result<(Vec<i16>, u32, usize), hound::Error> {
    let mut reader = WavReader::open(path)?;
    let spec = reader.spec();
    let bits = u32::from(spec.bits_per_sample);
    let samples = match spec.sample_format {
        SampleFormat::Int if bits == 16 => reader.samples::<i16>().collect::<Result<_, _>>()?,
        // Other integer sizes are scaled to 16 bits.
        SampleFormat::Int => reader
            .samples::<i32>()
            .map(|sample| {
                sample.map(|s| if bits > 16 { s >> (bits - 16) } else { s << (16 - bits) } as i16)
            })
            .collect::<Result<_, _>>()?,
        // Floats are from -1 to 1.
        SampleFormat::Float => reader
            .samples::<f32>()
            .map(|sample| sample.map(|s| (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16))
            .collect::<Result<_, _>>()?,
    };
    Ok((samples, spec.sample_rate, usize::from(spec.channels)))
}
