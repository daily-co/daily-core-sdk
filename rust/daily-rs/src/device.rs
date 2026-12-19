//! Virtual devices and voice activity detection.
//!
//! Virtual devices look like real devices to Daily: select a virtual camera
//! or microphone in the input settings by its name, and a virtual speaker
//! with [`VirtualSpeakerDevice::select()`].
//!
//! Dropping a virtual device removes it: it's no longer listed or selectable,
//! and a speaker or microphone is stopped, which ends its pending reads or
//! writes. If it was the selected speaker or microphone, none is selected
//! afterwards. Keep a device for as long as you use it, even if you only
//! select it by name.

use std::future::Future;
use std::pin::Pin;
use std::ptr::NonNull;
use std::slice;
use std::task::{Context, Poll};

use daily_core_sys as sys;
use tokio::sync::oneshot;

use crate::context::device_manager;
use crate::error::{Error, Result};
use crate::media::{ColorFormat, WriteFrames, cstring, frames_in, on_frames_written, pad_to_10ms};

fn create<T>(ptr: *mut T, what: &str) -> Result<NonNull<T>> {
    NonNull::new(ptr)
        .ok_or_else(|| Error::InvalidResponse(format!("Daily Core returned no {what}")))
}

/// A camera that sends the frames you write. Select it in the input settings
/// with [`CameraInput::device()`](crate::types::CameraInput::device) and its
/// name.
///
/// Dropping it removes the camera: tracks already using it get no new frames.
#[derive(Debug)]
pub struct VirtualCameraDevice {
    ptr: NonNull<sys::DailyVirtualCameraDevice>,
    name: String,
    width: u32,
    height: u32,
    color_format: ColorFormat,
}

// Daily Core's virtual devices lock internally.
unsafe impl Send for VirtualCameraDevice {}
unsafe impl Sync for VirtualCameraDevice {}

impl VirtualCameraDevice {
    /// Creates a camera called `name`, for frames of `width` x `height` in
    /// `color_format`.
    pub fn new(name: &str, width: u32, height: u32, color_format: ColorFormat) -> Result<Self> {
        let c_name = cstring(name)?;
        let ptr = unsafe {
            sys::daily_core_context_create_virtual_camera_device(
                device_manager(),
                c_name.as_ptr(),
                width,
                height,
                color_format.as_cstr().as_ptr(),
            )
        };
        Ok(Self {
            ptr: create(ptr, "virtual camera")?,
            name: name.to_string(),
            width,
            height,
            color_format,
        })
    }

    /// The name to select the camera with.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The frame width, in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// The frame height, in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The pixel format of the frames.
    pub fn color_format(&self) -> ColorFormat {
        self.color_format
    }

    /// Writes a frame of [`width()`](Self::width) x
    /// [`height()`](Self::height) in [`color_format()`](Self::color_format).
    /// The pixels are copied before this returns.
    ///
    /// Fails if `frame` is smaller than that: see
    /// [`ColorFormat::frame_size()`].
    pub fn write_frame(&self, frame: &[u8]) -> Result<()> {
        self.color_format
            .check_frame(frame, self.width, self.height)?;
        unsafe {
            sys::daily_core_context_virtual_camera_device_write_frame(
                self.ptr.as_ptr(),
                frame.as_ptr(),
                frame.len(),
            );
        }
        Ok(())
    }
}

impl Drop for VirtualCameraDevice {
    fn drop(&mut self) {
        unsafe {
            sys::daily_core_context_destroy_virtual_camera_device(
                device_manager(),
                self.ptr.as_ptr(),
            );
        }
    }
}

/// A microphone that sends the audio you write. Select it in the input
/// settings with
/// [`MicrophoneInput::device()`](crate::types::MicrophoneInput::device) and
/// its name.
///
/// Writes return as soon as the samples are copied: await the returned
/// [`WriteFrames`] to pace writes in real time.
///
/// Dropping it removes the microphone and stops it, which waits for its
/// pending writes to end.
#[derive(Debug)]
pub struct VirtualMicrophoneDevice {
    ptr: NonNull<sys::DailyVirtualMicrophoneDevice>,
    name: String,
    sample_rate: u32,
    channels: usize,
}

unsafe impl Send for VirtualMicrophoneDevice {}
unsafe impl Sync for VirtualMicrophoneDevice {}

impl VirtualMicrophoneDevice {
    /// Creates a microphone called `name`, for 16-bit audio at `sample_rate`
    /// with `channels` interleaved channels, from 1 to 255.
    pub fn new(name: &str, sample_rate: u32, channels: usize) -> Result<Self> {
        let c_name = cstring(name)?;
        let c_channels = c_channels(channels)?;
        let ptr = unsafe {
            sys::daily_core_context_create_virtual_microphone_device(
                device_manager(),
                c_name.as_ptr(),
                sample_rate,
                c_channels,
                // Writes return once the samples are copied, and complete
                // through the callback.
                true,
            )
        };
        Ok(Self {
            ptr: create(ptr, "virtual microphone")?,
            name: name.to_string(),
            sample_rate,
            channels,
        })
    }

    /// The name to select the microphone with.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The sample rate, in Hz.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// The number of interleaved channels.
    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Writes 16-bit samples, interleaved if there's more than one channel.
    ///
    /// The samples are copied before this returns. The returned future
    /// resolves, with the number of frames written, once they've been sent:
    /// at once, with 0, if the microphone isn't in use.
    ///
    /// Write whole 10ms chunks: Daily Core keeps a partial last chunk until
    /// the next write fills it, and then resolves the future at once, before
    /// any of the samples are sent. A Daily Core fix will send them first.
    pub fn write_frames(&self, samples: &[i16]) -> Result<WriteFrames> {
        let num_frames = frames_in(samples, self.channels)?;
        let (sender, receiver) = oneshot::channel::<usize>();
        // Daily Core calls on_frames_written exactly once, which frees this.
        let target = Box::into_raw(Box::new(sender));
        unsafe {
            sys::daily_core_context_virtual_microphone_device_write_frames(
                self.ptr.as_ptr(),
                samples.as_ptr(),
                num_frames,
                0,
                Some(on_frames_written),
                target.cast(),
            );
        }
        Ok(WriteFrames { receiver })
    }

    /// Writes 16-bit samples, and blocks until they've been sent. Returns the
    /// number of frames written.
    ///
    /// If the samples don't end on a whole 10ms, they're padded with silence,
    /// as Daily Core does for a custom audio source's blocking writes.
    ///
    /// # Panics
    ///
    /// Panics if called from inside an async runtime. Use
    /// [`write_frames()`](Self::write_frames) there.
    pub fn write_frames_blocking(&self, samples: &[i16]) -> Result<usize> {
        let requested = frames_in(samples, self.channels)?;
        let padded = pad_to_10ms(samples, self.sample_rate, self.channels);
        Ok(self.write_frames(&padded)?.wait().min(requested))
    }
}

impl Drop for VirtualMicrophoneDevice {
    fn drop(&mut self) {
        unsafe {
            sys::daily_core_context_destroy_virtual_microphone_device(
                device_manager(),
                self.ptr.as_ptr(),
            );
        }
    }
}

/// A speaker that gives you the call's audio: the remote participants,
/// mixed. Select it with [`select()`](Self::select).
///
/// Dropping it removes the speaker and stops it, which waits for its pending
/// reads to end.
#[derive(Debug)]
pub struct VirtualSpeakerDevice {
    ptr: NonNull<sys::DailyVirtualSpeakerDevice>,
    name: String,
    sample_rate: u32,
    channels: usize,
}

unsafe impl Send for VirtualSpeakerDevice {}
unsafe impl Sync for VirtualSpeakerDevice {}

impl VirtualSpeakerDevice {
    /// Creates a speaker called `name`, for 16-bit audio at `sample_rate`
    /// with `channels` interleaved channels, from 1 to 255.
    pub fn new(name: &str, sample_rate: u32, channels: usize) -> Result<Self> {
        let c_name = cstring(name)?;
        let c_channels = c_channels(channels)?;
        let ptr = unsafe {
            sys::daily_core_context_create_virtual_speaker_device(
                device_manager(),
                c_name.as_ptr(),
                sample_rate,
                c_channels,
                // Reads return at once, and complete through the callback.
                true,
            )
        };
        Ok(Self {
            ptr: create(ptr, "virtual speaker")?,
            name: name.to_string(),
            sample_rate,
            channels,
        })
    }

    /// The speaker's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The sample rate, in Hz.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// The number of interleaved channels.
    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Makes this the speaker of every call.
    pub fn select(&self) -> Result<()> {
        let name = cstring(&self.name)?;
        let selected = unsafe {
            sys::daily_core_context_select_speaker_device(device_manager(), name.as_ptr())
        };
        if selected {
            Ok(())
        } else {
            Err(Error::InvalidArgument(format!(
                "can't select speaker {}",
                self.name
            )))
        }
    }

    /// Reads `num_frames` frames of 16-bit samples, interleaved if there's
    /// more than one channel.
    ///
    /// The returned future resolves once they've been played, which paces
    /// reads in real time: empty, at once, if the speaker isn't in use, e.g.
    /// before joining a call.
    pub fn read_frames(&self, num_frames: usize) -> ReadFrames {
        let (sender, receiver) = oneshot::channel::<Vec<i16>>();
        // Daily Core calls on_frames_read exactly once, which frees this.
        let target = Box::into_raw(Box::new(ReadTarget {
            sender,
            channels: self.channels,
        }));
        unsafe {
            sys::daily_core_context_virtual_speaker_device_read_frames(
                self.ptr.as_ptr(),
                // Daily Core reads into its own buffer when non-blocking.
                std::ptr::null_mut(),
                num_frames,
                0,
                Some(on_frames_read),
                target.cast(),
            );
        }
        ReadFrames { receiver }
    }

    /// Reads `num_frames` frames, and blocks until they've been played.
    ///
    /// # Panics
    ///
    /// Panics if called from inside an async runtime. Use
    /// [`read_frames()`](Self::read_frames) there.
    pub fn read_frames_blocking(&self, num_frames: usize) -> Vec<i16> {
        self.read_frames(num_frames).wait()
    }
}

impl Drop for VirtualSpeakerDevice {
    fn drop(&mut self) {
        unsafe {
            sys::daily_core_context_destroy_virtual_speaker_device(
                device_manager(),
                self.ptr.as_ptr(),
            );
        }
    }
}

struct ReadTarget {
    sender: oneshot::Sender<Vec<i16>>,
    channels: usize,
}

unsafe extern "C" fn on_frames_read(
    target: *mut sys::DailyRawVirtualSpeakerDeviceDelegate,
    _request_id: u64,
    frames: *mut i16,
    num_frames: usize,
) {
    let target = unsafe { Box::from_raw(target as *mut ReadTarget) };
    let samples = if frames.is_null() || num_frames == 0 {
        Vec::new()
    } else {
        // Daily Core's buffer is only valid during this call.
        unsafe { slice::from_raw_parts(frames, num_frames * target.channels) }.to_vec()
    };
    let _ = target.sender.send(samples);
}

/// Resolves, with the samples, once the frames of a
/// [`VirtualSpeakerDevice::read_frames()`] call have been played.
#[derive(Debug)]
#[must_use = "futures do nothing unless awaited"]
pub struct ReadFrames {
    receiver: oneshot::Receiver<Vec<i16>>,
}

impl ReadFrames {
    /// Blocks the current thread until the frames have been read.
    ///
    /// # Panics
    ///
    /// Panics if called from inside an async runtime. Await it there.
    pub fn wait(self) -> Vec<i16> {
        self.receiver.blocking_recv().unwrap_or_default()
    }
}

impl Future for ReadFrames {
    type Output = Vec<i16>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Vec<i16>> {
        Pin::new(&mut self.receiver)
            .poll(cx)
            .map(|result| result.unwrap_or_default())
    }
}

/// Voice activity detection, with WebRTC's VAD.
#[derive(Debug)]
pub struct Vad {
    ptr: NonNull<sys::DailyVad>,
    reset_period_ms: u32,
    sample_rate: u32,
    channels: usize,
}

// A VAD can move between threads, but analyzes one buffer at a time.
unsafe impl Send for Vad {}

impl Vad {
    /// Creates a VAD for 16-bit audio at `sample_rate` with `channels`
    /// interleaved channels, from 1 to 255. It forgets what it heard every
    /// `reset_period_ms`.
    pub fn new(reset_period_ms: u32, sample_rate: u32, channels: usize) -> Result<Self> {
        crate::context::ensure_initialized();
        let c_channels = c_channels(channels)?;
        let ptr =
            unsafe { sys::daily_core_context_create_vad(reset_period_ms, sample_rate, c_channels) };
        Ok(Self {
            ptr: create(ptr, "VAD")?,
            reset_period_ms,
            sample_rate,
            channels,
        })
    }

    /// How often, in milliseconds, the VAD forgets what it heard.
    pub fn reset_period_ms(&self) -> u32 {
        self.reset_period_ms
    }

    /// The sample rate, in Hz.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// The number of interleaved channels.
    pub fn channels(&self) -> usize {
        self.channels
    }

    /// How likely it is that `samples` are speech, from 0 to 1. Analyze 10ms
    /// at a time.
    pub fn analyze(&mut self, samples: &[i16]) -> Result<f32> {
        let num_frames = frames_in(samples, self.channels)?;
        Ok(unsafe {
            sys::daily_core_context_vad_analyze(self.ptr.as_ptr(), samples.as_ptr(), num_frames)
        })
    }
}

impl Drop for Vad {
    fn drop(&mut self) {
        unsafe { sys::daily_core_context_destroy_vad(self.ptr.as_ptr()) };
    }
}

/// The channel count for Daily Core, which takes 1 to 255.
fn c_channels(channels: usize) -> Result<u8> {
    u8::try_from(channels)
        .ok()
        .filter(|&channels| channels > 0)
        .ok_or_else(|| {
            Error::InvalidArgument(format!("{channels} channels: Daily Core takes 1 to 255"))
        })
}
