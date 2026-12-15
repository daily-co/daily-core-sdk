//! Joins a Daily room and sends an animated test pattern as the camera, at 30
//! frames per second. Press Ctrl-C to leave.
//!
//! ```bash
//! cargo run --example send_video -- https://YOUR_DOMAIN.daily.co/ROOM [TOKEN]
//! ```

use std::time::Duration;

use daily::types::{CameraInput, ClientSettings, InputSettings, MicrophoneInput};
use daily::{CallClient, ColorFormat, CustomVideoSource, CustomVideoTrack};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const FPS: u32 = 30;

#[tokio::main]
async fn main() -> daily::Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(url) = args.next() else {
        eprintln!("Usage: send_video ROOM_URL [TOKEN]");
        std::process::exit(1);
    };
    let token = args.next();

    // The track sends the frames written to the source, as the camera.
    let source = CustomVideoSource::new();
    let track = CustomVideoTrack::new(&source);

    let (client, _events) = CallClient::new()?;
    client.set_user_name("test-pattern").await?;
    let settings = ClientSettings::default().with_inputs(
        InputSettings::default()
            .with_camera(CameraInput::custom_track(track.id()))
            .with_microphone(MicrophoneInput::enabled(false)),
    );
    client.join(&url, token.as_deref(), Some(&settings)).await?;
    println!("Joined {url}, sending video. Press Ctrl-C to leave.");

    // One RGBA frame, drawn again and sent on every tick.
    let mut frame = vec![0; ColorFormat::Rgba.frame_size(WIDTH, HEIGHT)];
    let mut interval = tokio::time::interval(Duration::from_secs(1) / FPS);

    // Created once, so a Ctrl-C while the loop is busy elsewhere isn't lost.
    let ctrl_c = tokio::signal::ctrl_c();
    tokio::pin!(ctrl_c);

    for n in 0.. {
        tokio::select! {
            _ = &mut ctrl_c => break,
            _ = interval.tick() => {}
        }
        draw(&mut frame, n);
        // Copied before it returns, so the buffer can be drawn on again.
        source.write_frame(&frame, WIDTH, HEIGHT, ColorFormat::Rgba)?;
    }

    println!("Leaving...");
    client.leave().await?;
    Ok(())
}

/// Draws frame `n`: a scrolling color gradient, with a white bar sweeping
/// across it.
fn draw(frame: &mut [u8], n: u32) {
    let bar = n * 8 % WIDTH;
    for (i, pixel) in frame.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i as u32 % WIDTH, i as u32 / WIDTH);
        *pixel = if x.abs_diff(bar) < 8 {
            [255, 255, 255, 255]
        } else {
            [(x + 2 * n) as u8, (y + n) as u8, 160, 255]
        };
    }
}
