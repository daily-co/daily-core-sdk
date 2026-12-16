//! Joins a Daily room and records each remote participant's microphone to a
//! WAV file named after their session ID, until they leave or you press
//! Ctrl-C.
//!
//! ```bash
//! cargo run --example record_wav -- https://YOUR_DOMAIN.daily.co/ROOM [TOKEN]
//! ```

use std::collections::HashMap;
use std::error::Error;
use std::fs::File;
use std::io::BufWriter;
use std::time::Duration;

use daily::types::{CameraInput, ClientSettings, InputSettings, MicrophoneInput};
use daily::{AudioSource, CallClient, Event};
use hound::{SampleFormat, WavSpec, WavWriter};
use tokio::sync::mpsc;

const SAMPLE_RATE: u32 = 16000;

/// Audio copied out of a renderer.
struct Audio {
    participant_id: String,
    samples: Vec<i16>,
    channels: usize,
}

type Writer = WavWriter<BufWriter<File>>;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let Some(url) = args.next() else {
        eprintln!("Usage: record_wav ROOM_URL [TOKEN]");
        std::process::exit(1);
    };
    let token = args.next();

    let (client, mut events) = CallClient::new()?;
    client.set_user_name("wav-recorder").await?;
    // Joins without camera or microphone: it only listens.
    let settings = ClientSettings::default().with_inputs(
        InputSettings::default()
            .with_camera(CameraInput::enabled(false))
            .with_microphone(MicrophoneInput::enabled(false)),
    );
    client.join(&url, token.as_deref(), Some(&settings)).await?;
    println!("Joined {url}, recording. Press Ctrl-C to stop.");

    // The renderers run on Daily Core threads. They copy the audio and send it
    // here, where it's written to the files.
    let (audio_sender, mut audio) = mpsc::unbounded_channel();

    // Who's in the call already, and then who joins.
    for participant in client.participants()?.values() {
        if !participant.info.is_local {
            record(&client, &participant.id, audio_sender.clone()).await?;
        }
    }

    // A participant's writer is None once they've left.
    let mut writers: HashMap<String, Option<Writer>> = HashMap::new();

    // Created once, so a Ctrl-C while the loop is busy elsewhere isn't lost.
    let ctrl_c = tokio::signal::ctrl_c();
    tokio::pin!(ctrl_c);

    loop {
        tokio::select! {
            _ = &mut ctrl_c => break,
            event = events.recv() => match event {
                Some(Event::ParticipantJoined { participant }) => {
                    record(&client, &participant.id, audio_sender.clone()).await?;
                }
                // Finishes their file. Audio still on its way is dropped.
                Some(Event::ParticipantLeft { participant, .. }) => {
                    if let Some(Some(writer)) = writers.insert(participant.id, None) {
                        writer.finalize()?;
                    }
                }
                Some(_) => {}
                None => break,
            },
            // A participant's first audio creates their file, and the rest is
            // added to it.
            Some(audio) = audio.recv() => {
                let writer = match writers.get_mut(&audio.participant_id) {
                    Some(writer) => writer,
                    None => {
                        let path = format!("{}.wav", audio.participant_id);
                        println!("Recording {path}");
                        let spec = WavSpec {
                            channels: audio.channels as u16,
                            sample_rate: SAMPLE_RATE,
                            bits_per_sample: 16,
                            sample_format: SampleFormat::Int,
                        };
                        writers
                            .entry(audio.participant_id)
                            .or_insert(Some(WavWriter::create(&path, spec)?))
                    }
                };
                if let Some(writer) = writer {
                    for sample in audio.samples {
                        writer.write_sample(sample)?;
                    }
                }
            }
        }
    }

    // Finishes the files of who's still in the call.
    for writer in writers.into_values().flatten() {
        writer.finalize()?;
    }
    println!("Leaving...");
    client.leave().await?;
    Ok(())
}

/// Sends a participant's microphone audio to `audio`.
async fn record(
    client: &CallClient,
    participant_id: &str,
    audio: mpsc::UnboundedSender<Audio>,
) -> daily::Result<()> {
    let participant_id = participant_id.to_owned();
    client
        .set_audio_renderer(
            &participant_id.clone(),
            AudioSource::Microphone,
            SAMPLE_RATE,
            // 100ms at a time, so fewer messages go through the channel.
            Some(Duration::from_millis(100)),
            // The samples are only borrowed for the call, so they're copied.
            move |frame| {
                let _ = audio.send(Audio {
                    participant_id: participant_id.clone(),
                    samples: frame.samples().to_vec(),
                    channels: frame.channels(),
                });
            },
        )
        .await
}
