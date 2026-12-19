# daily-core-sys

Raw FFI bindings to Daily Core, the native library of the
[Daily Core SDK](https://github.com/daily-co/daily-core-sdk). For a safe Rust
API, use [`daily-rs`](https://crates.io/crates/daily-rs).

This crate has the same version as the Daily Core SDK. For its changes, see the
[Daily Core SDK CHANGELOG](https://github.com/daily-co/daily-core-sdk/blob/main/CHANGELOG.md).

## The library

Daily Core is a closed-source shared library, so it isn't built from source.
The build script downloads the SDK for your platform from the
[GitHub release](https://github.com/daily-co/daily-core-sdk/releases) of this
crate's version, checks it against a SHA-256 in `build.rs`, and links it.

Supported targets: `x86_64` and `aarch64` Linux (glibc 2.28 or newer),
`x86_64` and `aarch64` macOS, and `x86_64` Windows (MSVC).

To use an SDK you already have, e.g. offline, set `DAILY_CORE_SDK_DIR` to an
unpacked SDK, the folder with `include/` and `lib/`:

```bash
DAILY_CORE_SDK_DIR=/path/to/daily-core-sdk-0.28.0-linux-x86_64 cargo build
```

The download is the `download` feature, on by default. Without it, the build
script has no network dependencies and `DAILY_CORE_SDK_DIR` is required:

```toml
[dependencies]
daily-core-sys = { version = "0.28.0", default-features = false }
```

## Shipping the library

`cargo run` and `cargo test` find the library on their own. When you install or
package your app, ship the library with it and make sure the app finds it:

- **Linux:** `libdaily_core.so`, e.g. next to the app with an rpath of
  `$ORIGIN`, or in `$ORIGIN/../lib`.
- **macOS:** `libdaily_core.dylib`, e.g. in `@executable_path/../Frameworks`.
- **Windows:** `daily_core.dll`, next to the app's `.exe`.

A build script of your own can find the library in the `lib/` (and `bin/` on
Windows) folder of the `DEP_DAILY_CORE_ROOT` environment variable.

## Updating to a new SDK release

When a release is published, the `rust-release` workflow runs `update-sdk.sh`,
tests the crates and opens a pull request. Bump the daily-rs version in that
pull request, since a new daily-core-sys is a breaking change for it, and add
the new version to daily-rs's `CHANGELOG.md`. After it's merged, publish
daily-core-sys and then daily-rs.

To run the update by hand, after the release is published and from a checkout
of its headers:

```bash
rust/daily-core-sys/update-sdk.sh 0.28.0
```

It regenerates `src/bindings.rs` (it needs `cargo install bindgen-cli`), sets
the crate version, the SDK version and the archive checksums (from the
release, with `gh`), and makes daily-rs depend on the new version.

## License

BSD 2-Clause License. See
[LICENSE](https://github.com/daily-co/daily-core-sdk/blob/main/rust/daily-core-sys/LICENSE).
