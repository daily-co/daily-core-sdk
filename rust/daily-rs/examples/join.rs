//! Joins a Daily room, prints the call's events, and prints the audio level of
//! each remote participant every second. Press Ctrl-C to leave.
//!
//! ```bash
//! cargo run --example join -- https://YOUR_DOMAIN.daily.co/ROOM [TOKEN]
//! ```

use daily::types::{CameraInput, ClientSettings, InputSettings, MicrophoneInput};
use daily::{AudioSource, CallClient, Event};

#[tokio::main]
async fn main() -> daily::Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(url) = args.next() else {
        eprintln!("Usage: join ROOM_URL [TOKEN]");
        std::process::exit(1);
    };
    let token = args.next();

    let (client, mut events) = CallClient::new()?;

    client.set_user_name("daily-rs").await?;

    let settings = ClientSettings::default().with_inputs(
        InputSettings::default()
            .with_camera(CameraInput::enabled(false))
            .with_microphone(MicrophoneInput::enabled(false)),
    );
    client.join(&url, token.as_deref(), Some(&settings)).await?;
    println!("Joined {url}. Press Ctrl-C to leave.");

    // Created once, so a Ctrl-C while the loop is busy elsewhere isn't lost.
    let ctrl_c = tokio::signal::ctrl_c();
    tokio::pin!(ctrl_c);

    loop {
        tokio::select! {
            _ = &mut ctrl_c => break,
            event = events.recv() => match event {
                Some(Event::ParticipantJoined { participant }) => {
                    println!("Participant joined: {}", participant.id);
                    print_audio_level(&client, &participant.id).await?;
                }
                Some(Event::ParticipantLeft { participant, reason }) => {
                    println!("Participant left: {} ({reason:?})", participant.id);
                }
                Some(Event::Error { message }) => eprintln!("Error: {message}"),
                Some(event) => println!("{event:?}"),
                None => break,
            }
        }
    }

    println!("Leaving...");
    client.leave().await?;
    Ok(())
}

/// Prints the participant's peak audio level once per second (100 frames).
async fn print_audio_level(client: &CallClient, participant_id: &str) -> daily::Result<()> {
    let mut frames = 0;
    let mut peak = 0i16;
    client
        .set_audio_renderer(
            participant_id,
            AudioSource::Microphone,
            16000,
            move |frame| {
                peak = frame
                    .samples()
                    .iter()
                    .fold(peak, |peak, s| peak.max(s.saturating_abs()));
                frames += 1;
                if frames == 100 {
                    let level = f32::from(peak) / f32::from(i16::MAX);
                    println!("{}: peak {level:.2}", frame.participant_id());
                    frames = 0;
                    peak = 0;
                }
            },
        )
        .await
}
