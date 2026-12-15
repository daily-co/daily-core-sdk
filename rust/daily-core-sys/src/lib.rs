//! Raw FFI bindings to Daily Core, the native library of the
//! [Daily C/C++ SDK](https://github.com/daily-co/daily-core-sdk).
//!
//! These are the declarations of `daily_core.h`, generated with bindgen. For a
//! safe API, use the [`daily-rs`](https://crates.io/crates/daily-rs) crate.
//!
//! # Linking
//!
//! The build script downloads the SDK for the target platform from the GitHub
//! release of [`DAILY_CORE_SDK_VERSION`], checks its SHA-256 and links the
//! shared library. To use an SDK you already have, set `DAILY_CORE_SDK_DIR`
//! to an unpacked SDK, the folder with `include/` and `lib/`.
//!
//! The download is the `download` feature, on by default. Without it, the
//! build script has no network dependencies and `DAILY_CORE_SDK_DIR` is
//! required.
//!
//! `cargo run` and `cargo test` find the library on their own. When you ship
//! an app, ship the library with it: `libdaily_core.so` on Linux,
//! `libdaily_core.dylib` on macOS, and `daily_core.dll` on Windows. A build
//! script can find it in the `lib/` (and `bin/` on Windows) folder of the
//! `DEP_DAILY_CORE_ROOT` environment variable.

#![no_std]
#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]
#![allow(clippy::all)]
// The docs come from the C header's comments.
#![allow(
    rustdoc::bare_urls,
    rustdoc::broken_intra_doc_links,
    rustdoc::invalid_html_tags
)]

#[rustfmt::skip]
mod bindings;

pub use bindings::*;

/// The Daily Core SDK release these bindings were generated from, and that
/// the build script downloads.
pub const DAILY_CORE_SDK_VERSION: &str = env!("DAILY_CORE_SDK_VERSION");
