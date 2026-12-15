//! Settings, participants and other data of a call, with the same JSON
//! fields as in [daily-js](https://docs.daily.co/reference/daily-js).
//!
//! Settings you send are plain structs where fields left `None` keep their
//! current value. Build them with `..Default::default()`, so that new fields
//! don't break your code.
//!
//! Data Daily sends, like a [`Participant`], is `#[non_exhaustive]`: new
//! fields can be added without breaking your code. Fields this version
//! doesn't know are ignored, and enums have an `Unknown` variant for values
//! it doesn't know.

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
