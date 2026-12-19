//! The process-wide Daily Core context.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr;
use std::sync::OnceLock;

use daily_core_sys as sys;

use crate::error::{Error, Result};

/// The level of the logs Daily Core prints.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum LogLevel {
    /// No logs.
    #[default]
    Off,
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl From<LogLevel> for sys::DailyLogLevel {
    fn from(level: LogLevel) -> Self {
        match level {
            LogLevel::Off => sys::DailyLogLevel::DailyLogLevel_Off,
            LogLevel::Error => sys::DailyLogLevel::DailyLogLevel_Error,
            LogLevel::Warn => sys::DailyLogLevel::DailyLogLevel_Warn,
            LogLevel::Info => sys::DailyLogLevel::DailyLogLevel_Info,
            LogLevel::Debug => sys::DailyLogLevel::DailyLogLevel_Debug,
            LogLevel::Trace => sys::DailyLogLevel::DailyLogLevel_Trace,
        }
    }
}

/// Options for [`init()`].
#[derive(Debug, Clone)]
pub struct InitOptions {
    worker_threads: usize,
    log_level: LogLevel,
}

impl Default for InitOptions {
    fn default() -> Self {
        Self {
            worker_threads: 2,
            log_level: LogLevel::Off,
        }
    }
}

impl InitOptions {
    /// The number of Daily Core worker threads. The default is 2.
    pub fn worker_threads(mut self, worker_threads: usize) -> Self {
        self.worker_threads = worker_threads;
        self
    }

    /// The initial log level. The default is [`LogLevel::Off`].
    pub fn log_level(mut self, log_level: LogLevel) -> Self {
        self.log_level = log_level;
        self
    }
}

/// Initializes Daily with custom options.
///
/// You only need this to change the defaults: Daily is initialized with
/// [`InitOptions::default()`] when the first [`CallClient`](crate::CallClient)
/// or custom media source is created. Daily stays initialized until the
/// process exits.
///
/// Returns [`Error::AlreadyInitialized`] if Daily is already initialized.
pub fn init(options: InitOptions) -> Result<()> {
    let mut initialized = false;
    CONTEXT.get_or_init(|| {
        initialized = true;
        create_context(&options)
    });
    if initialized {
        Ok(())
    } else {
        Err(Error::AlreadyInitialized)
    }
}

/// Sets the level of the logs Daily Core prints. Can be called at any time.
pub fn set_log_level(log_level: LogLevel) {
    unsafe { sys::daily_core_set_log_level(log_level.into()) };
}

/// Set once the Daily Core context is created. There's one per process, and
/// it's never destroyed: destroying it while a call client exists would crash.
static CONTEXT: OnceLock<DeviceManager> = OnceLock::new();

/// Daily Core's device manager, which handles getUserMedia() and the virtual
/// devices. It lives as long as the context.
struct DeviceManager(*mut sys::DailyDeviceManager);

// Daily Core's device manager locks internally.
unsafe impl Send for DeviceManager {}
unsafe impl Sync for DeviceManager {}

/// Initializes Daily with the default options, unless it already is.
pub(crate) fn ensure_initialized() {
    device_manager();
}

/// Daily Core's device manager, initializing Daily if needed.
pub(crate) fn device_manager() -> *mut sys::DailyDeviceManager {
    CONTEXT
        .get_or_init(|| create_context(&InitOptions::default()))
        .0
}

fn create_context(options: &InitOptions) -> DeviceManager {
    set_log_level(options.log_level);

    // The device manager handles getUserMedia() and device enumeration.
    // It lives as long as the context, i.e. until the process exits.
    let device_manager = unsafe { sys::daily_core_context_create_device_manager() };

    let webrtc_delegate = sys::DailyWebRtcContextDelegate {
        // The callbacks get the device manager as their delegate.
        ptr: device_manager.cast(),
        fns: sys::DailyWebRtcContextDelegateFns {
            get_user_media: Some(get_user_media),
            get_display_media: None,
            get_enumerated_devices: Some(get_enumerated_devices),
            create_audio_device_module: Some(create_audio_device_module),
            create_video_decoder_factory: None,
            create_video_encoder_factory: None,
            create_audio_decoder_factory: None,
            create_audio_encoder_factory: None,
            get_audio_device: Some(get_audio_device),
            set_audio_device: Some(set_audio_device),
            get_ignored_network_devices: None,
        },
    };

    // Daily Core copies these.
    let version = CString::new(env!("CARGO_PKG_VERSION")).unwrap();
    let operating_system = CString::new(std::env::consts::OS).unwrap();
    let about_client = sys::DailyAboutClient {
        library: c"daily-rs".as_ptr(),
        version: version.as_ptr(),
        operating_system: operating_system.as_ptr(),
        operating_system_version: ptr::null(),
        app_package_name: ptr::null(),
    };

    let context_delegate = sys::DailyContextDelegate {
        ptr: ptr::null_mut(),
    };

    unsafe {
        sys::daily_core_context_create_with_threads(
            context_delegate,
            webrtc_delegate,
            about_client,
            options.worker_threads,
        );
    }

    tracing::debug!("initialized Daily Core {}", sys::DAILY_CORE_SDK_VERSION);
    DeviceManager(device_manager)
}

unsafe extern "C" fn get_user_media(
    delegate: *mut sys::DailyRawWebRtcContextDelegate,
    peer_connection_factory: *mut sys::WebrtcPeerConnectionFactory,
    signaling_thread: *mut sys::WebrtcThread,
    worker_thread: *mut sys::WebrtcThread,
    network_thread: *mut sys::WebrtcThread,
    constraints: *const c_char,
) -> *mut c_void {
    unsafe {
        sys::daily_core_context_device_manager_get_user_media(
            delegate.cast(),
            peer_connection_factory,
            signaling_thread,
            worker_thread,
            network_thread,
            constraints,
        )
        .cast()
    }
}

thread_local! {
    /// The last device list returned to Daily Core by this thread. Daily Core
    /// borrows it: it reads it right away and doesn't free it.
    static ENUMERATED_DEVICES: RefCell<CString> = RefCell::new(CString::default());
}

unsafe extern "C" fn get_enumerated_devices(
    delegate: *mut sys::DailyRawWebRtcContextDelegate,
) -> *mut c_char {
    let devices =
        unsafe { sys::daily_core_context_device_manager_enumerated_devices(delegate.cast()) };
    let devices = if devices.is_null() {
        c"[]".to_owned()
    } else {
        let owned = unsafe { CStr::from_ptr(devices) }.to_owned();
        unsafe { sys::daily_core_string_free(devices) };
        owned
    };
    ENUMERATED_DEVICES.with(|cell| {
        *cell.borrow_mut() = devices;
        cell.borrow().as_ptr().cast_mut()
    })
}

unsafe extern "C" fn create_audio_device_module(
    delegate: *mut sys::DailyRawWebRtcContextDelegate,
    task_queue_factory: *mut sys::WebrtcTaskQueueFactory,
) -> *mut sys::WebrtcAudioDeviceModule {
    unsafe {
        sys::daily_core_context_create_audio_device_module(delegate.cast(), task_queue_factory)
    }
}

thread_local! {
    /// The last microphone name returned to Daily Core by this thread. Daily
    /// Core borrows it: it copies it right away.
    static AUDIO_DEVICE: RefCell<CString> = RefCell::new(CString::default());
}

/// The name of the selected microphone: a virtual microphone, or `""` if none
/// is selected.
unsafe extern "C" fn get_audio_device(
    delegate: *mut sys::DailyRawWebRtcContextDelegate,
) -> *const c_char {
    let name = unsafe { sys::daily_core_context_get_selected_microphone_name(delegate.cast()) };
    let name = if name.is_null() {
        CString::default()
    } else {
        let owned = unsafe { CStr::from_ptr(name) }.to_owned();
        unsafe { sys::daily_core_string_free(name) };
        owned
    };
    AUDIO_DEVICE.with(|cell| {
        *cell.borrow_mut() = name;
        cell.borrow().as_ptr()
    })
}

unsafe extern "C" fn set_audio_device(
    _delegate: *mut sys::DailyRawWebRtcContextDelegate,
    _device_id: *const c_char,
) {
}
