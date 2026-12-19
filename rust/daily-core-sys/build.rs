//! Finds the Daily Core library and tells Cargo how to link it.
//!
//! With the `download` feature (the default), the SDK for the target platform
//! is downloaded from the GitHub release of `SDK_VERSION`, checked against its
//! SHA-256 and unpacked in `OUT_DIR`. To use an SDK that's already on disk
//! instead (e.g. for offline builds), set `DAILY_CORE_SDK_DIR` to the unpacked
//! SDK folder, the one with `include/` and `lib/`. Without the feature,
//! `DAILY_CORE_SDK_DIR` is required.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// The Daily Core SDK release this crate's bindings were generated from.
/// update-sdk.sh updates it, with `SDK_CHECKSUMS`.
const SDK_VERSION: &str = "0.28.0";

/// SHA-256 of each platform's SDK archive in the `SDK_VERSION` release.
#[cfg_attr(not(feature = "download"), allow(dead_code))]
const SDK_CHECKSUMS: &[(&str, &str)] = &[
    (
        "linux-arm64",
        "f44fa794d268bd6bb48af0dbe0509044b01319cebd5720b784470d9b882361d6",
    ),
    (
        "linux-x86_64",
        "d26fdc0491eabb37ee3d0b2b2b425fca6e13dfd812351058287f690c6cd88cfa",
    ),
    (
        "macos-arm64",
        "73dbb20ce2fa7c4abf4393fc164250fe747ad1f54368283287269fb042f8b0ae",
    ),
    (
        "macos-x86_64",
        "6bb0e6bebeaf2205f7bd6400ab55545f275df888c62107460efaffc17f73bdda",
    ),
    (
        "windows-x86_64",
        "32c6be7ab74634f36d0330964f683a87690c7019b8e5a1b78d1538911e219005",
    ),
];

const RELEASES_URL: &str = "https://github.com/daily-co/daily-core-sdk/releases/download";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=DAILY_CORE_SDK_DIR");
    println!("cargo:rerun-if-env-changed=DOCS_RS");
    println!("cargo:rustc-env=DAILY_CORE_SDK_VERSION={SDK_VERSION}");

    // docs.rs has no network access and doesn't need to link anything.
    if env::var_os("DOCS_RS").is_some() {
        return;
    }

    // Fails early on unsupported targets.
    let platform = platform();
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    let sdk_dir = match env::var_os("DAILY_CORE_SDK_DIR") {
        Some(dir) => {
            let dir = PathBuf::from(dir);
            check_sdk_version(&dir);
            // Cargo only finds the library for `cargo run` and `cargo test`
            // if it's in the target directory.
            copy_library(&dir, &out_dir.join("daily-core-sdk"), &target_os)
        }
        None => downloaded_sdk(&platform, &out_dir, &target_os),
    };

    let lib_dir = sdk_dir.join("lib");
    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    if target_os == "windows" {
        // The DLL is in bin/. Cargo adds link search paths inside the target
        // directory to PATH for `cargo run` and `cargo test`.
        println!(
            "cargo:rustc-link-search=native={}",
            sdk_dir.join("bin").display()
        );
        // The import library is daily_core.dll.lib.
        println!("cargo:rustc-link-lib=dylib=daily_core.dll");
    } else {
        println!("cargo:rustc-link-lib=dylib=daily_core");
    }

    // A folder with the library in lib/ (and bin/ on Windows), available to
    // the build scripts of dependent crates as DEP_DAILY_CORE_ROOT, e.g. to
    // copy the library next to an app.
    println!("cargo:root={}", sdk_dir.display());
}

/// The release archive suffix for the target, e.g. `linux-x86_64`.
fn platform() -> String {
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    let platform = match (os.as_str(), arch.as_str(), target_env.as_str()) {
        ("linux", "x86_64", "gnu") => "linux-x86_64",
        ("linux", "aarch64", "gnu") => "linux-arm64",
        ("macos", "x86_64", _) => "macos-x86_64",
        ("macos", "aarch64", _) => "macos-arm64",
        ("windows", "x86_64", "msvc") => "windows-x86_64",
        _ => panic!(
            "Daily Core doesn't support the {} target. Supported targets are \
             x86_64 and aarch64 Linux (glibc), x86_64 and aarch64 macOS, and \
             x86_64 Windows (MSVC).",
            env::var("TARGET").unwrap()
        ),
    };
    platform.to_string()
}

/// The library files of the SDK, relative to the SDK folder.
fn library_files(target_os: &str) -> &'static [&'static str] {
    match target_os {
        "linux" => &["lib/libdaily_core.so"],
        "macos" => &["lib/libdaily_core.dylib"],
        "windows" => &["lib/daily_core.dll.lib", "bin/daily_core.dll"],
        _ => unreachable!("platform() only accepts supported targets"),
    }
}

/// Copies the library files of the SDK in `sdk_dir` to `dest_dir`, which
/// becomes an SDK folder with only the library. Returns `dest_dir`.
fn copy_library(sdk_dir: &Path, dest_dir: &Path, target_os: &str) -> PathBuf {
    for file in library_files(target_os) {
        let src = sdk_dir.join(file);
        let dest = dest_dir.join(file);
        println!("cargo:rerun-if-changed={}", src.display());
        if !src.exists() {
            panic!(
                "{} not found. DAILY_CORE_SDK_DIR must be an unpacked Daily Core SDK, \
                 the folder with include/ and lib/.",
                src.display()
            );
        }
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::copy(&src, &dest).unwrap_or_else(|err| {
            panic!(
                "unable to copy {} to {}: {err}",
                src.display(),
                dest.display()
            )
        });
    }
    dest_dir.to_path_buf()
}

/// The SDK folder, downloaded and unpacked in `out_dir`.
#[cfg(feature = "download")]
fn downloaded_sdk(platform: &str, out_dir: &Path, target_os: &str) -> PathBuf {
    let dir = download::download_sdk(platform, out_dir);
    for file in library_files(target_os) {
        if !dir.join(file).exists() {
            panic!("the downloaded SDK in {} has no {file}", dir.display());
        }
    }
    dir
}

#[cfg(not(feature = "download"))]
fn downloaded_sdk(platform: &str, _out_dir: &Path, _target_os: &str) -> PathBuf {
    panic!(
        "daily-core-sys is built without the `download` feature, so \
         DAILY_CORE_SDK_DIR must be set to an unpacked Daily Core SDK \
         {SDK_VERSION} for {platform}, the folder with include/ and lib/. \
         Download it from {RELEASES_URL}/v{SDK_VERSION}/daily-core-sdk-{SDK_VERSION}-{platform}.zip"
    );
}

#[cfg(feature = "download")]
mod download {
    use std::fs::{self, File};
    use std::io::{self, Read, Write};
    use std::path::{Path, PathBuf};

    use sha2::{Digest, Sha256};

    use super::{RELEASES_URL, SDK_CHECKSUMS, SDK_VERSION};

    /// Downloads and unpacks the SDK in `out_dir`, unless a previous build already
    /// did. Returns the SDK folder.
    pub(super) fn download_sdk(platform: &str, out_dir: &Path) -> PathBuf {
        let name = format!("daily-core-sdk-{SDK_VERSION}-{platform}");
        let sdk_dir = out_dir.join(&name);
        let complete_marker = sdk_dir.join(".complete");

        if complete_marker.exists() {
            return sdk_dir;
        }

        let checksum = SDK_CHECKSUMS
            .iter()
            .find(|(p, _)| *p == platform)
            .map(|(_, sum)| *sum)
            .unwrap_or_else(|| panic!("no checksum for the {platform} SDK"));

        let url = format!("{RELEASES_URL}/v{SDK_VERSION}/{name}.zip");
        let archive_path = out_dir.join(format!("{name}.zip"));

        if let Err(err) = download(&url, &archive_path, checksum) {
            let _ = fs::remove_file(&archive_path);
            panic!(
                "unable to download the Daily Core SDK from {url}: {err}\n\
                 To build without downloading, set DAILY_CORE_SDK_DIR to an \
                 unpacked SDK {SDK_VERSION} for {platform}."
            );
        }

        if sdk_dir.exists() {
            fs::remove_dir_all(&sdk_dir).unwrap();
        }
        unpack(&archive_path, out_dir, &name)
            .unwrap_or_else(|err| panic!("unable to unpack {}: {err}", archive_path.display()));
        fs::remove_file(&archive_path).unwrap();
        File::create(&complete_marker).unwrap();

        sdk_dir
    }

    /// Downloads `url` to `path` and checks its SHA-256.
    fn download(
        url: &str,
        path: &Path,
        expected_sha256: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // ureq uses the process-wide rustls crypto provider. ring is deprecated
        // because it has no post-quantum key exchange, which a public download
        // checked against a SHA-256 doesn't need.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();

        let response = ureq::get(url).call()?;
        let mut reader = response.into_body().into_reader();
        let mut file = File::create(path)?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0; 64 * 1024];

        loop {
            let read = reader.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            file.write_all(&buffer[..read])?;
        }
        file.flush()?;

        let actual = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        if actual != expected_sha256 {
            return Err(
                format!("SHA-256 mismatch: expected {expected_sha256}, got {actual}").into(),
            );
        }

        Ok(())
    }

    /// Unpacks the `include/`, `lib/` and `bin/` folders of the SDK archive into
    /// `out_dir`. The archive has a single top-level folder, `name`.
    fn unpack(
        archive_path: &Path,
        out_dir: &Path,
        name: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut archive = zip::ZipArchive::new(File::open(archive_path)?)?;
        let wanted = ["include", "lib", "bin"].map(|dir| Path::new(name).join(dir));

        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            // enclosed_name() rejects absolute paths and `..`.
            let Some(relative) = entry.enclosed_name() else {
                continue;
            };
            if !wanted.iter().any(|dir| relative.starts_with(dir)) {
                continue;
            }

            let path = out_dir.join(&relative);
            if entry.is_dir() {
                fs::create_dir_all(&path)?;
                continue;
            }
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut file = File::create(&path)?;
            io::copy(&mut entry, &mut file)?;

            #[cfg(unix)]
            if let Some(mode) = entry.unix_mode() {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&path, fs::Permissions::from_mode(mode))?;
            }
        }

        Ok(())
    }
}

/// Warns if the SDK in `DAILY_CORE_SDK_DIR` isn't the version the bindings
/// were generated from.
fn check_sdk_version(sdk_dir: &Path) {
    let header = sdk_dir.join("include").join("daily_core_version.h");
    println!("cargo:rerun-if-changed={}", header.display());

    // The header defines DAILY_CORE_VERSION_MAJOR, _MINOR and _PATCH.
    let version = fs::read_to_string(&header).ok().and_then(|contents| {
        let part = |name: &str| {
            let prefix = format!("#define DAILY_CORE_VERSION_{name} ");
            contents.lines().find_map(|line| {
                let value = line.trim().strip_prefix(&prefix)?.trim();
                value.parse::<u32>().ok()
            })
        };
        Some(format!(
            "{}.{}.{}",
            part("MAJOR")?,
            part("MINOR")?,
            part("PATCH")?
        ))
    });

    match version {
        Some(version) if version == SDK_VERSION => {}
        Some(version) => println!(
            "cargo:warning=DAILY_CORE_SDK_DIR has Daily Core SDK {version}, but \
             daily-core-sys {SDK_VERSION} was generated from SDK {SDK_VERSION}"
        ),
        None => println!(
            "cargo:warning=unable to read the SDK version from {}",
            header.display()
        ),
    }
}
