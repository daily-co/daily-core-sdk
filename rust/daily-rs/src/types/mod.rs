//! Settings, participants and other data of a call, with the same JSON
//! fields as in [daily-js](https://docs.daily.co/reference/daily-js).
//!
//! Settings you send are plain structs where fields left `None` keep their
//! current value. Build them from `default()` with the `with_*` setters, which
//! set a field to `Some(value)`:
//!
//! ```
//! use daily::types::{CameraInput, ClientSettings, InputSettings, MicrophoneInput};
//!
//! let settings = ClientSettings::default().with_inputs(
//!     InputSettings::default()
//!         .with_camera(CameraInput::enabled(false))
//!         .with_microphone(MicrophoneInput::enabled(false)),
//! );
//! ```
//!
//! The fields are public too. If you set them in a struct literal, end it
//! with `..Default::default()`, so that new fields don't break your code.
//!
//! Data Daily sends, like a [`Participant`], is `#[non_exhaustive]`: new
//! fields can be added without breaking your code. Fields this version
//! doesn't know are ignored, and enums have an `Unknown` variant for values
//! it doesn't know.

/// Adds a `with_*` setter for each field of a settings struct, and fails to
/// compile if a field has no setter.
///
/// ```ignore
/// setters!(CameraSettings {
///     with_device_id(device_id: impl Into<String>), // device_id = Some(value.into())
///     with_width(width: u32),                       // width = Some(value)
///     with_ice_servers(ice_servers = Vec<IceServer>), // ice_servers = value
///     session_id,                                   // no setter: set by new()
/// });
/// ```
macro_rules! setters {
    ($name:ident { $($body:tt)* }) => {
        impl $name {
            setters!(@items [] $($body)*);
        }
    };
    // Every field is listed: a new field without a setter doesn't compile.
    (@items [$($field:ident)*] $(,)?) => {
        #[allow(dead_code)]
        fn _every_field_has_a_setter(self) {
            let Self { $($field: _),* } = self;
        }
    };
    (@items [$($fields:ident)*] $setter:ident($field:ident: $ty:ty) $(, $($rest:tt)*)?) => {
        #[doc = concat!("Sets [`", stringify!($field), "`](Self::", stringify!($field), ").")]
        pub fn $setter(mut self, value: $ty) -> Self {
            self.$field = Some(value.into());
            self
        }
        setters!(@items [$($fields)* $field] $($($rest)*)?);
    };
    (@items [$($fields:ident)*] $setter:ident($field:ident = $ty:ty) $(, $($rest:tt)*)?) => {
        #[doc = concat!("Sets [`", stringify!($field), "`](Self::", stringify!($field), ").")]
        pub fn $setter(mut self, value: $ty) -> Self {
            self.$field = value.into();
            self
        }
        setters!(@items [$($fields)* $field] $($($rest)*)?);
    };
    (@items [$($fields:ident)*] $field:ident $(, $($rest:tt)*)?) => {
        setters!(@items [$($fields)* $field] $($($rest)*)?);
    };
}

mod call;
mod participant;
mod settings;
mod sip;
mod stats;
mod streaming;
mod subscription;

pub use call::*;
pub use participant::*;
pub use settings::*;
pub use sip::*;
pub use stats::*;
pub use streaming::*;
pub use subscription::*;
