//! Receiving and sending audio and video.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::Pin;
use std::ptr::NonNull;
use std::slice;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};
use std::time::Duration;

use daily_core_sys as sys;
use tokio::sync::oneshot;

use crate::client::Shared;
use crate::context::ensure_initialized;
use crate::error::{Error, Result};

/// A participant's audio source to render.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AudioSource {
    Microphone,
    ScreenAudio,
    /// A custom audio track, by name.
    Custom(String),
}

impl AudioSource {
    pub(crate) fn as_str(&self) -> &str {
        match self {
            Self::Microphone => "microphone",
            Self::ScreenAudio => "screenAudio",
            Self::Custom(name) => name,
        }
    }
}

/// A participant's video source to render.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum VideoSource {
    Camera,
    ScreenVideo,
    /// A custom video track, by name.
    Custom(String),
}

impl VideoSource {
    pub(crate) fn as_str(&self) -> &str {
        match self {
            Self::Camera => "camera",
            Self::ScreenVideo => "screenVideo",
            Self::Custom(name) => name,
        }
    }
}

/// The pixel format of video frames.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ColorFormat {
    Abgr,
    Argb,
    Bgra,
    #[default]
    Rgba,
    Rgb,
    I420,
}

impl ColorFormat {
    /// The bytes of a `width` x `height` frame in this format.
    pub fn frame_size(self, width: u32, height: u32) -> usize {
        let (width, height) = (width as usize, height as usize);
        match self {
            Self::Abgr | Self::Argb | Self::Bgra | Self::Rgba => width * height * 4,
            Self::Rgb => width * height * 3,
            // Full-resolution Y, then quarter-resolution U and V.
            Self::I420 => width * height + 2 * width.div_ceil(2) * height.div_ceil(2),
        }
    }

    /// Fails unless `buffer` holds a whole frame: Daily Core reads a whole
    /// frame from it.
    pub(crate) fn check_frame(self, buffer: &[u8], width: u32, height: u32) -> Result<()> {
        let size = self.frame_size(width, height);
        if buffer.len() < size {
            return Err(Error::InvalidArgument(format!(
                "a {width}x{height} {self:?} frame is {size} bytes, not {}",
                buffer.len()
            )));
        }
        Ok(())
    }

    pub(crate) fn as_cstr(self) -> &'static CStr {
        match self {
            Self::Abgr => c"ABGR",
            Self::Argb => c"ARGB",
            Self::Bgra => c"BGRA",
            Self::Rgba => c"RGBA",
            Self::Rgb => c"RGB",
            Self::I420 => c"I420",
        }
    }
}

/// Audio from a participant: a renderer's interval of 16-bit samples.
///
/// The samples are borrowed for the length of the renderer callback: from
/// Daily Core, or for longer intervals, from where daily-rs collects them.
/// Copy them if you need them afterwards.
#[derive(Debug, Clone, Copy)]
pub struct AudioFrame<'a> {
    participant_id: &'a str,
    samples: &'a [i16],
    sample_rate: u32,
    channels: usize,
}

impl<'a> AudioFrame<'a> {
    /// The participant this audio is from.
    pub fn participant_id(&self) -> &'a str {
        self.participant_id
    }

    /// The samples, interleaved if there's more than one channel.
    pub fn samples(&self) -> &'a [i16] {
        self.samples
    }

    /// The sample rate, in Hz.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// The number of interleaved channels.
    pub fn channels(&self) -> usize {
        self.channels
    }

    /// The number of samples per channel.
    pub fn num_frames(&self) -> usize {
        self.samples.len() / self.channels.max(1)
    }
}

/// A video frame from a participant.
///
/// The pixels are borrowed from Daily Core for the length of the renderer
/// callback. Copy them if you need them afterwards.
#[derive(Debug, Clone, Copy)]
pub struct VideoFrame<'a> {
    participant_id: &'a str,
    buffer: &'a [u8],
    width: u32,
    height: u32,
    timestamp_us: i64,
    color_format: &'a str,
}

impl<'a> VideoFrame<'a> {
    /// The participant this frame is from.
    pub fn participant_id(&self) -> &'a str {
        self.participant_id
    }

    /// The pixels, in [`color_format()`](VideoFrame::color_format).
    pub fn buffer(&self) -> &'a [u8] {
        self.buffer
    }

    /// The frame width, in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// The frame height, in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The capture time, in microseconds.
    pub fn timestamp_us(&self) -> i64 {
        self.timestamp_us
    }

    /// The pixel format, e.g. `"RGBA"`.
    pub fn color_format(&self) -> &'a str {
        self.color_format
    }
}

pub(crate) type AudioCallback = dyn FnMut(AudioFrame<'_>) + Send;
pub(crate) type VideoCallback = dyn FnMut(VideoFrame<'_>) + Send;

/// The renderer callbacks of a call client, by renderer ID.
pub(crate) struct Renderers {
    next_id: AtomicU64,
    audio: Mutex<RendererMap<AudioCallback>>,
    video: Mutex<RendererMap<VideoCallback>>,
}

struct RendererMap<F: ?Sized> {
    by_id: HashMap<u64, Arc<Mutex<Box<F>>>>,
    /// The renderer ID of each participant and source. Daily Core replaces a
    /// participant's renderer when a new one is set for the same source.
    by_key: HashMap<(String, String), u64>,
}

impl<F: ?Sized> Default for RendererMap<F> {
    fn default() -> Self {
        Self {
            by_id: HashMap::new(),
            by_key: HashMap::new(),
        }
    }
}

impl<F: ?Sized> RendererMap<F> {
    fn insert(&mut self, id: u64, participant_id: &str, source: &str, callback: Box<F>) {
        let key = (participant_id.to_string(), source.to_string());
        if let Some(replaced) = self.by_key.insert(key, id) {
            self.by_id.remove(&replaced);
        }
        self.by_id.insert(id, Arc::new(Mutex::new(callback)));
    }

    fn remove(&mut self, id: u64) {
        self.by_id.remove(&id);
        self.by_key.retain(|_, v| *v != id);
    }

    fn clear(&mut self) {
        self.by_id.clear();
        self.by_key.clear();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Renderer callbacks run with catch_unwind, so a poisoned lock only means
    // a callback panicked: the data is still consistent.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Renderers {
    pub(crate) fn new() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            audio: Mutex::default(),
            video: Mutex::default(),
        }
    }

    pub(crate) fn add_audio(
        &self,
        participant_id: &str,
        source: &str,
        callback: Box<AudioCallback>,
    ) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        lock(&self.audio).insert(id, participant_id, source, callback);
        id
    }

    pub(crate) fn add_video(
        &self,
        participant_id: &str,
        source: &str,
        callback: Box<VideoCallback>,
    ) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        lock(&self.video).insert(id, participant_id, source, callback);
        id
    }

    pub(crate) fn clear(&self) {
        lock(&self.audio).clear();
        lock(&self.video).clear();
    }
}

/// The 10ms chunks of audio in an audio renderer's `interval`.
pub(crate) fn chunks_of_10ms(interval: Duration) -> Result<usize> {
    let chunk = Duration::from_millis(10);
    if interval.is_zero() || !interval.as_nanos().is_multiple_of(chunk.as_nanos()) {
        return Err(Error::InvalidArgument(format!(
            "audio renderer interval {interval:?} isn't a positive multiple of 10ms"
        )));
    }
    Ok((interval.as_nanos() / chunk.as_nanos()) as usize)
}

/// Wraps an audio renderer callback to call it with `chunks` of Daily Core's
/// 10ms frames at a time. One chunk needs no copy.
pub(crate) fn collect_audio<F>(chunks: usize, mut callback: F) -> Box<AudioCallback>
where
    F: FnMut(AudioFrame<'_>) + Send + 'static,
{
    if chunks == 1 {
        return Box::new(callback);
    }
    let mut samples = Vec::new();
    let mut collected = 0;
    Box::new(move |frame: AudioFrame<'_>| {
        samples.extend_from_slice(frame.samples);
        collected += 1;
        if collected == chunks {
            callback(AudioFrame {
                samples: &samples,
                ..frame
            });
            samples.clear();
            collected = 0;
        }
    })
}

/// Calls a renderer callback. A callback that panics is removed, so it isn't
/// called again.
fn render<F: ?Sized, T>(
    map: &Mutex<RendererMap<F>>,
    renderer_id: u64,
    kind: &str,
    frame: T,
    call: impl FnOnce(&mut Box<F>, T),
) {
    let Some(callback) = lock(map).by_id.get(&renderer_id).cloned() else {
        return;
    };
    let result = catch_unwind(AssertUnwindSafe(|| call(&mut lock(&callback), frame)));
    if result.is_err() {
        tracing::error!("{kind} renderer {renderer_id} panicked, it won't be called again");
        lock(map).remove(renderer_id);
    }
}

unsafe fn participant_id<'a>(peer_id: *const c_char) -> &'a str {
    if peer_id.is_null() {
        return "";
    }
    unsafe { CStr::from_ptr(peer_id) }.to_str().unwrap_or("")
}

pub(crate) unsafe extern "C" fn on_audio_data(
    delegate: *mut sys::DailyRawCallClientDelegate,
    renderer_id: u64,
    peer_id: *const c_char,
    audio_data: *const sys::DailyAudioData,
) {
    if delegate.is_null() || audio_data.is_null() {
        return;
    }
    // The delegate is the client's `Shared`, kept alive until the client is
    // destroyed.
    let shared = unsafe { &*(delegate as *const Shared) };
    let data = unsafe { &*audio_data };

    let num_samples = data.num_audio_frames * data.num_channels;
    let samples: &[i16] = if num_samples == 0 {
        &[]
    } else if data.bits_per_sample != 16
        || data.audio_frames.is_null()
        || !data.audio_frames.cast::<i16>().is_aligned()
    {
        tracing::warn!(
            "audio renderer {renderer_id}: unsupported audio data ({} bits per sample)",
            data.bits_per_sample
        );
        return;
    } else {
        unsafe { slice::from_raw_parts(data.audio_frames.cast(), num_samples) }
    };

    let frame = AudioFrame {
        participant_id: unsafe { participant_id(peer_id) },
        samples,
        sample_rate: data.sample_rate,
        channels: data.num_channels,
    };
    render(
        &shared.renderers.audio,
        renderer_id,
        "audio",
        frame,
        |callback, frame| callback(frame),
    );
}

pub(crate) unsafe extern "C" fn on_video_frame(
    delegate: *mut sys::DailyRawCallClientDelegate,
    renderer_id: u64,
    peer_id: *const c_char,
    video_frame: *const sys::DailyVideoFrame,
) {
    if delegate.is_null() || video_frame.is_null() {
        return;
    }
    // The delegate is the client's `Shared`, kept alive until the client is
    // destroyed.
    let shared = unsafe { &*(delegate as *const Shared) };
    let data = unsafe { &*video_frame };

    let buffer: &[u8] = if data.buffer.is_null() || data.buffer_size == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(data.buffer, data.buffer_size) }
    };
    let color_format = if data.color_format.is_null() {
        ""
    } else {
        unsafe { CStr::from_ptr(data.color_format) }
            .to_str()
            .unwrap_or("")
    };

    let frame = VideoFrame {
        participant_id: unsafe { participant_id(peer_id) },
        buffer,
        width: data.width.max(0) as u32,
        height: data.height.max(0) as u32,
        timestamp_us: data.timestamp_us,
        color_format,
    };
    render(
        &shared.renderers.video,
        renderer_id,
        "video",
        frame,
        |callback, frame| callback(frame),
    );
}

/// Takes a string Daily Core allocated, and frees it.
pub(crate) unsafe fn take_string(string: *const c_char) -> Option<String> {
    if string.is_null() {
        return None;
    }
    let owned = unsafe { CStr::from_ptr(string) }
        .to_string_lossy()
        .into_owned();
    unsafe { sys::daily_core_string_free(string) };
    Some(owned)
}

/// A source of audio to send to a call, e.g. as the microphone or a custom
/// audio track. Write to it with [`write_frames()`](Self::write_frames).
///
/// Its sample rate and channels are set when it's created: Daily Core sends
/// everything written to it in that format.
///
/// Tracks keep their own reference to it, so it can be dropped while a track
/// still uses it.
#[derive(Debug)]
pub struct CustomAudioSource {
    ptr: NonNull<sys::DailyAudioSource>,
    sample_rate: u32,
    channels: usize,
}

// Daily Core's audio sources lock internally.
unsafe impl Send for CustomAudioSource {}
unsafe impl Sync for CustomAudioSource {}

impl CustomAudioSource {
    /// Creates an audio source for 16-bit audio at `sample_rate` with
    /// `channels` interleaved channels, that only sends what you write.
    pub fn new(sample_rate: u32, channels: usize) -> Result<Self> {
        let rate = c_sample_rate(sample_rate, channels)?;
        ensure_initialized();
        let ptr = unsafe { sys::daily_core_context_create_custom_audio_source() };
        Self::from_ptr(ptr, rate, channels)
    }

    /// Creates an audio source for 16-bit audio at `sample_rate` with
    /// `channels` interleaved channels, that sends silence while you aren't
    /// writing.
    pub fn with_silence(sample_rate: u32, channels: usize) -> Result<Self> {
        let rate = c_sample_rate(sample_rate, channels)?;
        ensure_initialized();
        let ptr = unsafe {
            sys::daily_core_context_create_custom_audio_source_with_silence(rate, channels)
        };
        Self::from_ptr(ptr, rate, channels)
    }

    fn from_ptr(ptr: *mut sys::DailyAudioSource, rate: i32, channels: usize) -> Result<Self> {
        let ptr = NonNull::new(ptr)
            .ok_or_else(|| Error::InvalidResponse("Daily Core returned no audio source".into()))?;
        Ok(Self {
            ptr,
            sample_rate: rate as u32,
            channels,
        })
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
    /// resolves, with the number of frames written, once they've been sent,
    /// which paces the writes in real time. Drop it if you don't need to
    /// wait.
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
            sys::daily_core_context_custom_audio_source_write_frames_async(
                self.ptr.as_ptr(),
                samples.as_ptr().cast(),
                16,
                self.sample_rate as i32,
                self.channels,
                num_frames,
                0,
                Some(on_frames_written),
                target.cast(),
            );
        }
        Ok(WriteFrames { receiver })
    }

    /// Writes 16-bit samples, interleaved if there's more than one channel,
    /// and blocks until they've been sent. Returns the number of frames
    /// written.
    ///
    /// If the samples don't end on a whole 10ms, Daily Core pads them with
    /// silence.
    pub fn write_frames_blocking(&self, samples: &[i16]) -> Result<usize> {
        let num_frames = frames_in(samples, self.channels)?;
        let written = unsafe {
            sys::daily_core_context_custom_audio_source_write_frames_sync(
                self.ptr.as_ptr(),
                samples.as_ptr().cast(),
                16,
                self.sample_rate as i32,
                self.channels,
                num_frames,
            )
        };
        Ok(written.max(0) as usize)
    }
}

/// Checks the format of a custom audio source: Daily Core takes the sample
/// rate as an `int`.
fn c_sample_rate(sample_rate: u32, channels: usize) -> Result<i32> {
    if channels == 0 {
        return Err(Error::InvalidArgument("0 channels".into()));
    }
    i32::try_from(sample_rate)
        .ok()
        .filter(|&rate| rate > 0)
        .ok_or_else(|| Error::InvalidArgument(format!("sample rate {sample_rate}")))
}

/// Pads `samples` with silence to a whole number of 10ms chunks, as Daily
/// Core's blocking writes do.
pub(crate) fn pad_to_10ms(samples: &[i16], sample_rate: u32, channels: usize) -> Cow<'_, [i16]> {
    let chunk = sample_rate as usize / 100 * channels;
    if chunk == 0 || samples.len().is_multiple_of(chunk) {
        return Cow::Borrowed(samples);
    }
    let mut padded = samples.to_vec();
    padded.resize(samples.len().next_multiple_of(chunk), 0);
    Cow::Owned(padded)
}

pub(crate) fn frames_in(samples: &[i16], channels: usize) -> Result<usize> {
    if channels == 0 || !samples.len().is_multiple_of(channels) {
        return Err(Error::InvalidArgument(format!(
            "{} samples isn't a whole number of frames of {channels} channel(s)",
            samples.len()
        )));
    }
    Ok(samples.len() / channels)
}

pub(crate) unsafe extern "C" fn on_frames_written(
    target: *mut sys::DailyRawAudioSenderDelegate,
    _request_id: u64,
    num_frames: usize,
) {
    let sender = unsafe { Box::from_raw(target as *mut oneshot::Sender<usize>) };
    let _ = sender.send(num_frames);
}

/// Resolves, with the number of frames written, once the frames of a
/// [`CustomAudioSource::write_frames()`] or
/// [`VirtualMicrophoneDevice::write_frames()`](crate::VirtualMicrophoneDevice::write_frames)
/// call have been sent.
#[derive(Debug)]
#[must_use = "the frames are sent even if this is dropped; await it to pace writes"]
pub struct WriteFrames {
    pub(crate) receiver: oneshot::Receiver<usize>,
}

impl WriteFrames {
    /// Blocks the current thread until the frames have been sent.
    ///
    /// # Panics
    ///
    /// Panics if called from inside an async runtime. Await it there.
    pub fn wait(self) -> usize {
        self.receiver.blocking_recv().unwrap_or(0)
    }
}

impl Future for WriteFrames {
    type Output = usize;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<usize> {
        Pin::new(&mut self.receiver)
            .poll(cx)
            .map(|result| result.unwrap_or(0))
    }
}

impl Drop for CustomAudioSource {
    fn drop(&mut self) {
        unsafe { sys::daily_core_context_destroy_custom_audio_source(self.ptr.as_ptr()) };
    }
}

/// An audio track that sends what's written to a [`CustomAudioSource`]. Add
/// it to a call with [`CallClient::add_custom_audio_track()`](crate::CallClient::add_custom_audio_track),
/// or use its [`id()`](Self::id) as the microphone's `customTrack` in the
/// inputs.
#[derive(Debug)]
pub struct CustomAudioTrack {
    ptr: NonNull<sys::DailyAudioTrack>,
}

unsafe impl Send for CustomAudioTrack {}
unsafe impl Sync for CustomAudioTrack {}

impl CustomAudioTrack {
    /// Creates a track that sends what's written to `source`.
    pub fn new(source: &CustomAudioSource) -> Self {
        let ptr = unsafe { sys::daily_core_context_create_custom_audio_track(source.ptr.as_ptr()) };
        Self {
            ptr: NonNull::new(ptr.cast_mut()).expect("Daily Core returned no audio track"),
        }
    }

    /// The track ID, for the inputs settings.
    pub fn id(&self) -> String {
        unsafe {
            take_string(sys::daily_core_context_custom_audio_track_id(
                self.ptr.as_ptr(),
            ))
        }
        .unwrap_or_default()
    }

    pub(crate) fn as_ptr(&self) -> *const c_void {
        self.ptr.as_ptr().cast_const()
    }
}

impl Drop for CustomAudioTrack {
    fn drop(&mut self) {
        unsafe { sys::daily_core_context_destroy_custom_audio_track(self.ptr.as_ptr()) };
    }
}

/// A source of video to send to a call, as a custom video track. Write to it
/// with [`write_frame()`](Self::write_frame).
///
/// Tracks keep their own reference to it, so it can be dropped while a track
/// still uses it.
#[derive(Debug)]
pub struct CustomVideoSource {
    ptr: NonNull<sys::DailyVideoSource>,
}

unsafe impl Send for CustomVideoSource {}
unsafe impl Sync for CustomVideoSource {}

impl CustomVideoSource {
    /// Creates a video source.
    pub fn new() -> Self {
        ensure_initialized();
        let ptr = unsafe { sys::daily_core_context_create_custom_video_source() };
        Self {
            ptr: NonNull::new(ptr).expect("Daily Core returned no video source"),
        }
    }

    /// Writes a frame. The pixels are copied before this returns.
    ///
    /// Fails if `buffer` is smaller than a `width` x `height` frame in
    /// `color_format`: see [`ColorFormat::frame_size()`].
    pub fn write_frame(
        &self,
        buffer: &[u8],
        width: u32,
        height: u32,
        color_format: ColorFormat,
    ) -> Result<()> {
        color_format.check_frame(buffer, width, height)?;
        unsafe {
            sys::daily_core_context_custom_video_source_write_frame(
                self.ptr.as_ptr(),
                buffer.as_ptr(),
                buffer.len(),
                width as i32,
                height as i32,
                color_format.as_cstr().as_ptr(),
            );
        }
        Ok(())
    }
}

impl Default for CustomVideoSource {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for CustomVideoSource {
    fn drop(&mut self) {
        unsafe { sys::daily_core_context_destroy_custom_video_source(self.ptr.as_ptr()) };
    }
}

/// A video track that sends what's written to a [`CustomVideoSource`]. Add it
/// to a call with [`CallClient::add_custom_video_track()`](crate::CallClient::add_custom_video_track).
#[derive(Debug)]
pub struct CustomVideoTrack {
    ptr: NonNull<sys::DailyVideoTrack>,
}

unsafe impl Send for CustomVideoTrack {}
unsafe impl Sync for CustomVideoTrack {}

impl CustomVideoTrack {
    /// Creates a track that sends what's written to `source`.
    pub fn new(source: &CustomVideoSource) -> Self {
        let ptr = unsafe { sys::daily_core_context_create_custom_video_track(source.ptr.as_ptr()) };
        Self {
            ptr: NonNull::new(ptr.cast_mut()).expect("Daily Core returned no video track"),
        }
    }

    /// The track ID, for the inputs settings.
    pub fn id(&self) -> String {
        unsafe {
            take_string(sys::daily_core_context_custom_video_track_id(
                self.ptr.as_ptr(),
            ))
        }
        .unwrap_or_default()
    }

    pub(crate) fn as_ptr(&self) -> *const c_void {
        self.ptr.as_ptr().cast_const()
    }
}

impl Drop for CustomVideoTrack {
    fn drop(&mut self) {
        unsafe { sys::daily_core_context_destroy_custom_video_track(self.ptr.as_ptr()) };
    }
}

/// Converts a string argument for Daily Core.
pub(crate) fn cstring(value: &str) -> Result<CString> {
    CString::new(value)
        .map_err(|_| Error::InvalidArgument(format!("{value:?} contains a NUL byte")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_is_collected_for_the_interval() {
        assert_eq!(chunks_of_10ms(Duration::from_millis(10)).unwrap(), 1);
        assert_eq!(chunks_of_10ms(Duration::from_secs(1)).unwrap(), 100);
        for interval in [Duration::ZERO, Duration::from_millis(15)] {
            assert!(matches!(
                chunks_of_10ms(interval),
                Err(Error::InvalidArgument(_))
            ));
        }

        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut callback = collect_audio(2, {
            let calls = calls.clone();
            move |frame| calls.lock().unwrap().push(frame.samples().to_vec())
        });
        for n in 1..=5 {
            callback(AudioFrame {
                participant_id: "p1",
                samples: &[n; 160],
                sample_rate: 16000,
                channels: 1,
            });
        }
        let calls = calls.lock().unwrap();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0], [[1; 160], [2; 160]].concat());
        assert_eq!(calls[1], [[3; 160], [4; 160]].concat());
    }

    #[test]
    fn writes_are_padded_to_10ms() {
        // 10ms of 16 kHz mono is 160 samples, and of 48 kHz stereo 960.
        assert!(matches!(pad_to_10ms(&[1; 320], 16000, 1), Cow::Borrowed(_)));
        assert_eq!(pad_to_10ms(&[1; 161], 16000, 1).len(), 320);
        let padded = pad_to_10ms(&[1; 1000], 48000, 2);
        assert_eq!(padded.len(), 1920);
        assert_eq!((padded[999], padded[1000], padded[1919]), (1, 0, 0));
        assert!(pad_to_10ms(&[], 16000, 1).is_empty());
    }

    #[test]
    fn replacing_a_renderer_drops_the_old_callback() {
        let mut map = RendererMap::<dyn FnMut() + Send>::default();
        map.insert(1, "p1", "microphone", Box::new(|| {}));
        map.insert(2, "p1", "microphone", Box::new(|| {}));
        map.insert(3, "p2", "microphone", Box::new(|| {}));
        assert!(!map.by_id.contains_key(&1));
        assert!(map.by_id.contains_key(&2));
        assert!(map.by_id.contains_key(&3));
    }

    #[test]
    fn panicking_renderer_is_removed() {
        let map = Mutex::new(RendererMap::<dyn FnMut(u32) + Send>::default());
        lock(&map).insert(1, "p1", "camera", Box::new(|_| panic!("boom")));
        render(&map, 1, "video", 0, |callback, frame| callback(frame));
        assert!(lock(&map).by_id.is_empty());
        assert!(lock(&map).by_key.is_empty());
    }

    #[test]
    fn frames_in_checks_channels() {
        assert_eq!(frames_in(&[0; 320], 2), Ok(160));
        assert!(frames_in(&[0; 3], 2).is_err());
        assert!(frames_in(&[0; 4], 0).is_err());
    }
}
