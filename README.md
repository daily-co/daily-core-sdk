# Daily Core SDK

`daily-core-sdk` is an SDK to build native client applications for the
[Daily](https://daily.co) platform in C, C++ and Rust.

For C and C++, download the SDK from the
[releases](https://github.com/daily-co/daily-core-sdk/releases). For Rust, use
the [`daily-rs`](#-rust) crate, which downloads the SDK for you.

It supports Linux (`x86_64` and `aarch64`), macOS (`x86_64` and `aarch64`) and
Windows (`x86_64`).

## 🧰 Requirements

- On Linux, glibc 2.28 or newer.
- On Windows, Windows 10 or newer.

For C and C++:

- A C or C++ compiler: GCC, Clang, Apple Clang or MSVC.
- CMake 3.16 or newer, if you build with CMake.

For Rust:

- Rust 1.89 or newer.
- Network access when building, to download the SDK, or `DAILY_CORE_SDK_DIR`
  set to an SDK you already unpacked.

## ⚙️ C and C++

### What's in the SDK

Download the SDK for your platform from the
[releases](https://github.com/daily-co/daily-core-sdk/releases) and unpack it.
It has:

- `include/daily_core.h`: the C API.
- `include/daily_core_version.h`: the SDK version, e.g. `DAILY_CORE_VERSION`
  (`"0.27.0"`).
- The library: `lib/libdaily_core.so` on Linux, `lib/libdaily_core.dylib` on
  macOS, and `bin/daily_core.dll` on Windows, which you link with
  `lib/daily_core.dll.lib`.
- `cmake/`: the CMake package.
- `examples/`: example apps.

The library has a C API, so you can use it from C or C++ with any compiler,
and it's the only library you link.

### Using the SDK with CMake

Find the package and link to `DailyCore::DailyCore`:

```cmake
find_package(DailyCore 0.27 REQUIRED)
target_link_libraries(my_app PRIVATE DailyCore::DailyCore)
```

Then point `CMAKE_PREFIX_PATH` (or `DailyCore_ROOT`) to the SDK when you
configure your project:

```bash
cmake -S . -B build -DCMAKE_PREFIX_PATH=/path/to/daily-core-sdk
```

The version in `find_package()` is the oldest SDK you need. Newer SDKs with the
same major version are accepted too. You can also check the version in your
code:

```c
#include <daily_core_version.h>

printf("Daily Core %s\n", DAILY_CORE_VERSION);
```

#### Shipping the library

- **Linux and macOS:** CMake adds the SDK's `lib/` to your app's rpath, so it
  runs from your build folder. When you install or package your app, ship the
  library with it and set the rpath, e.g. to `$ORIGIN/../lib` on Linux or
  `@executable_path/../Frameworks` on macOS.
- **Windows:** put `daily_core.dll` next to your app's `.exe`. It doesn't need
  the Visual C++ Redistributable. For example, copy it there after building:

  ```cmake
  add_custom_command(TARGET my_app POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different
      $<TARGET_FILE:DailyCore::DailyCore> $<TARGET_FILE_DIR:my_app>
  )
  ```

#### Migrating from `FindDailyCore.cmake`

If your project copied `cmake/FindDailyCore.cmake` and sets `DAILY_CORE_PATH`,
it keeps working: `DAILY_CORE_LIBRARIES` is now the shared library, which you
ship with your app (see above). To use the package instead:

1. Remove your copy of `FindDailyCore.cmake` and the `DAILY_CORE_PATH` check.
2. Link to `DailyCore::DailyCore` instead of using `DAILY_CORE_INCLUDE_DIRS`
   and `DAILY_CORE_LIBRARIES`.
3. Remove the system libraries, frameworks and `_ITERATOR_DEBUG_LEVEL` you
   added for Daily Core.

### Other build systems

Add `include/` to your include path, and link the library:
`libdaily_core.so` or `libdaily_core.dylib` with an rpath to find it, or
`daily_core.dll.lib` on Windows. For example, on Linux:

```bash
gcc main.c -I/path/to/daily-core-sdk/include \
  -L/path/to/daily-core-sdk/lib -ldaily_core \
  -Wl,-rpath,/path/to/daily-core-sdk/lib
```

## 🦀 Rust

The [`daily-rs`](./rust/daily-rs) crate is a Rust client built on this SDK,
and [`daily-core-sys`](./rust/daily-core-sys) has the raw bindings. They
download the SDK for you:

```toml
[dependencies]
daily-rs = "0.1"
```

See the [`daily-rs` README](./rust/daily-rs) to get started, and the
[`daily-core-sys` README](./rust/daily-core-sys) to build offline or ship the
library with your app.

To test the crates, from `rust/`:

```bash
DAILY_ROOM_URL=https://YOUR_DOMAIN.daily.co/ROOM cargo test -- --include-ignored
```

Without `DAILY_ROOM_URL`, the tests that need a Daily room are skipped. With
it, they join two clients, send audio and video between them, and check that
every event Daily Core sends reads into the daily-rs types without losing a
field.

## 🧪 Examples

C++:

- [c++-audio-mirror](./examples/c++-audio-mirror): joins a room and sends the
  audio of the first participant who joins back to the room.
- [c++-custom-tracks](./examples/c++-custom-tracks): sends and receives custom
  audio tracks.

The examples find the SDK they're in, so you can build them right away:

```bash
cd examples/c++-audio-mirror
cmake . -G Ninja -Bbuild -DCMAKE_BUILD_TYPE=Release
ninja -C build
```

See each example's README for Windows, cross-compiling and how to run it.

Rust:

- [join](./rust/daily-rs/examples/join.rs): joins a room, prints the call's
  events and the audio level of each remote participant, and answers `ping` in
  the chat with `pong`.
- [play_wav](./rust/daily-rs/examples/play_wav.rs): plays a WAV file into a
  room as the microphone.
- [record_wav](./rust/daily-rs/examples/record_wav.rs): records each
  participant to a WAV file.
- [send_video](./rust/daily-rs/examples/send_video.rs): sends an animated test
  pattern as the camera.
- [mirror](./rust/daily-rs/examples/mirror.rs): a bot that sends back what it
  hears, with a virtual speaker and a virtual microphone, and prints when
  someone talks, with a VAD.

```bash
cd rust/daily-rs
cargo run --example join -- https://YOUR_DOMAIN.daily.co/ROOM
```
