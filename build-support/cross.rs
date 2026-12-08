//! Cross-compilation helpers shared by the codec build scripts.
//!
//! Each build script pulls this in with
//! `#[path = "../build-support/cross.rs"] mod cross;`.
//!
//! Android: the NDK is located from `ANDROID_NDK_HOME`, `ANDROID_NDK_ROOT` or
//! `ANDROID_NDK`, or else derived from the `CC_<target>` compiler that cargo-ndk,
//! native_toolchain_rust and similar tools export. `ANDROID_PLATFORM` (e.g.
//! `android-26`) overrides the default minimum API level.
//!
//! iOS: `IPHONEOS_DEPLOYMENT_TARGET` sets the minimum iOS version.
#![allow(dead_code)]

use std::env;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const DEFAULT_ANDROID_API: u32 = 24;
pub const DEFAULT_IOS_VERSION: &str = "12.0";

pub const RERUN_ENV: &[&str] = &[
    "ANDROID_NDK_HOME",
    "ANDROID_NDK_ROOT",
    "ANDROID_NDK",
    "ANDROID_PLATFORM",
    "IPHONEOS_DEPLOYMENT_TARGET",
    "MACOSX_DEPLOYMENT_TARGET",
];

pub fn print_rerun_env() {
    for var in RERUN_ENV {
        println!("cargo:rerun-if-env-changed={var}");
    }
}

/// Reads a cc-rs style per-target variable such as `CC_aarch64_linux_android`.
pub fn target_tool_var(prefix: &str, target: &str) -> Option<String> {
    let underscored = target.replace('-', "_");
    [
        format!("{prefix}_{target}"),
        format!("{prefix}_{underscored}"),
        format!("TARGET_{prefix}"),
    ]
    .iter()
    .find_map(|name| env::var(name).ok())
    .filter(|value| !value.is_empty())
}

pub fn android_abi(target: &str) -> &'static str {
    match target {
        "aarch64-linux-android" => "arm64-v8a",
        "armv7-linux-androideabi" | "arm-linux-androideabi" | "thumbv7neon-linux-androideabi" => {
            "armeabi-v7a"
        }
        "i686-linux-android" => "x86",
        "x86_64-linux-android" => "x86_64",
        other => panic!("unsupported Android target {other}"),
    }
}

/// Minimum Android API level, from `ANDROID_PLATFORM` (`android-26` or `26`).
pub fn android_api() -> u32 {
    env::var("ANDROID_PLATFORM")
        .ok()
        .and_then(|v| v.trim_start_matches("android-").parse().ok())
        .unwrap_or(DEFAULT_ANDROID_API)
}

pub fn android_ndk(target: &str) -> Option<PathBuf> {
    if let Some(ndk) = ["ANDROID_NDK_HOME", "ANDROID_NDK_ROOT", "ANDROID_NDK"]
        .iter()
        .find_map(|var| env::var_os(var))
    {
        return Some(PathBuf::from(ndk));
    }

    // <ndk>/toolchains/llvm/prebuilt/<host>/bin/<clang>
    let cc = PathBuf::from(target_tool_var("CC", target)?);
    let ndk = cc.ancestors().nth(6)?;
    ndk.join("build/cmake/android.toolchain.cmake")
        .exists()
        .then(|| ndk.to_path_buf())
}

fn android_ndk_bin(ndk: &Path) -> PathBuf {
    let prebuilt = ndk.join("toolchains/llvm/prebuilt");
    std::fs::read_dir(&prebuilt)
        .ok()
        .and_then(|mut dirs| dirs.find_map(|d| d.ok()))
        .map(|d| d.path().join("bin"))
        .unwrap_or_else(|| panic!("no LLVM toolchain in {}", prebuilt.display()))
}

/// Directory holding the NDK's static C++ runtime (`libc++_static.a`) for `target`.
pub fn android_cxx_lib_dir(target: &str) -> Option<PathBuf> {
    let triple = match target {
        "armv7-linux-androideabi" | "thumbv7neon-linux-androideabi" => "arm-linux-androideabi",
        other => other,
    };
    let bin = android_ndk_bin(&android_ndk(target)?);
    let dir = bin.parent()?.join("sysroot/usr/lib").join(triple);
    dir.join("libc++_static.a").exists().then_some(dir)
}

/// Configures a CMake build to use the NDK's own toolchain file.
pub fn configure_cmake_android(config: &mut cmake::Config, target: &str) {
    let ndk = android_ndk(target).expect(
        "Android NDK not found: set ANDROID_NDK_HOME or CC_<target> to an NDK clang",
    );
    config
        .define(
            "CMAKE_TOOLCHAIN_FILE",
            ndk.join("build/cmake/android.toolchain.cmake"),
        )
        .define("ANDROID_ABI", android_abi(target))
        .define("ANDROID_PLATFORM", format!("android-{}", android_api()))
        .define("ANDROID_STL", "c++_static")
        // Google Play requires 16 KiB page alignment.
        .define("ANDROID_SUPPORT_FLEXIBLE_PAGE_SIZES", "ON")
        .define("CMAKE_SHARED_LINKER_FLAGS", "-Wl,-z,max-page-size=16384");
}

/// Minimum iOS version, from `IPHONEOS_DEPLOYMENT_TARGET`.
pub fn ios_version() -> String {
    env::var("IPHONEOS_DEPLOYMENT_TARGET").unwrap_or_else(|_| DEFAULT_IOS_VERSION.to_owned())
}

pub fn is_ios_simulator(target: &str) -> bool {
    target.ends_with("-sim") || target == "x86_64-apple-ios"
}

/// clang `-target` triple for an iOS Rust target.
pub fn ios_clang_target(target: &str) -> String {
    let arch = if target.starts_with("aarch64") { "arm64" } else { "x86_64" };
    let suffix = if is_ios_simulator(target) { "-simulator" } else { "" };
    format!("{arch}-apple-ios{}{suffix}", ios_version())
}

pub fn ios_sdk_path(target: &str) -> String {
    let sdk = if is_ios_simulator(target) { "iphonesimulator" } else { "iphoneos" };
    let out = Command::new("xcrun")
        .args(["--sdk", sdk, "--show-sdk-path"])
        .output()
        .expect("xcrun not found; building for iOS requires Xcode");
    assert!(out.status.success(), "xcrun --sdk {sdk} --show-sdk-path failed");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// Configures a CMake build for iOS through a generated toolchain file.
///
/// Passing these as `-D` options is not enough: CMake resets
/// `CMAKE_SYSTEM_PROCESSOR` for iOS, and projects such as libyuv pick their
/// SIMD sources from it.
pub fn configure_cmake_ios(config: &mut cmake::Config, target: &str) {
    let arch = if target.starts_with("aarch64") { "arm64" } else { "x86_64" };
    let processor = if arch == "arm64" { "aarch64" } else { "x86_64" };
    let toolchain = format!(
        "set(CMAKE_SYSTEM_NAME iOS)\n\
         set(CMAKE_SYSTEM_PROCESSOR {processor})\n\
         set(CMAKE_OSX_ARCHITECTURES {arch})\n\
         set(CMAKE_OSX_DEPLOYMENT_TARGET {version})\n\
         set(CMAKE_OSX_SYSROOT \"{sysroot}\")\n\
         set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)\n",
        version = ios_version(),
        sysroot = ios_sdk_path(target),
    );
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let path = out_dir.join(format!("{target}.toolchain.cmake"));
    std::fs::write(&path, toolchain).expect("write iOS toolchain file");
    config.define("CMAKE_TOOLCHAIN_FILE", path);
}

fn same_arch_as_host(target: &str) -> bool {
    let host = env::var("HOST").unwrap_or_default();
    host.split('-').next() == target.split('-').next()
}

fn meson_cpu_family(target: &str) -> (&'static str, &'static str) {
    let arch = target.split('-').next().unwrap();
    match arch {
        "aarch64" => ("aarch64", "aarch64"),
        "armv7" | "arm" | "thumbv7neon" => ("arm", "armv7"),
        "i686" => ("x86", "i686"),
        "x86_64" => ("x86_64", "x86_64"),
        other => panic!("unsupported architecture {other}"),
    }
}

fn meson_str(value: &str) -> String {
    format!("'{}'", value.replace('\\', "\\\\").replace('\'', "\\'"))
}

fn meson_list(values: &[String]) -> String {
    let items: Vec<_> = values.iter().map(|v| meson_str(v)).collect();
    format!("[{}]", items.join(", "))
}

/// Writes a meson cross file for Android and iOS targets, using the same
/// compilers cargo uses. Returns `None` for other targets.
pub fn meson_cross_file(target: &str, out_dir: &Path) -> Option<PathBuf> {
    let (cpu_family, cpu) = meson_cpu_family(target);
    let mut file = String::new();

    if target.contains("android") {
        let api = android_api();
        let ndk = android_ndk(target);
        let ndk_bin = ndk.as_deref().map(android_ndk_bin);
        let ndk_triple = match target {
            "armv7-linux-androideabi" | "thumbv7neon-linux-androideabi" => {
                "armv7a-linux-androideabi"
            }
            other => other,
        };
        let tool = |var: &str, ndk_name: &str| {
            target_tool_var(var, target).unwrap_or_else(|| {
                ndk_bin
                    .as_ref()
                    .expect("Android NDK not found: set ANDROID_NDK_HOME or CC_<target>")
                    .join(ndk_name)
                    .display()
                    .to_string()
            })
        };
        let cc = tool("CC", &format!("{ndk_triple}{api}-clang"));
        let cxx = tool("CXX", &format!("{ndk_triple}{api}-clang++"));
        let ar = tool("AR", "llvm-ar");
        let strip = Path::new(&ar).with_file_name("llvm-strip");
        // The wrapper may target a newer API than we want; pin the minimum.
        let args = vec![format!("--target={ndk_triple}{api}")];

        writeln!(file, "[binaries]").unwrap();
        writeln!(file, "c = {}", meson_str(&cc)).unwrap();
        writeln!(file, "cpp = {}", meson_str(&cxx)).unwrap();
        writeln!(file, "ar = {}", meson_str(&ar)).unwrap();
        writeln!(file, "strip = {}", meson_str(&strip.display().to_string())).unwrap();
        writeln!(file, "\n[built-in options]").unwrap();
        writeln!(file, "c_args = {}", meson_list(&args)).unwrap();
        writeln!(file, "cpp_args = {}", meson_list(&args)).unwrap();
        writeln!(file, "c_link_args = {}", meson_list(&args)).unwrap();
        writeln!(file, "cpp_link_args = {}", meson_list(&args)).unwrap();
        writeln!(file, "\n[properties]\nneeds_exe_wrapper = true").unwrap();
        writeln!(file, "\n[host_machine]\nsystem = 'android'").unwrap();
    } else if target.contains("apple-ios") {
        let args = vec![
            "-target".to_owned(),
            ios_clang_target(target),
            "-isysroot".to_owned(),
            ios_sdk_path(target),
        ];
        writeln!(file, "[binaries]").unwrap();
        writeln!(file, "c = 'clang'\ncpp = 'clang++'\nobjc = 'clang'").unwrap();
        writeln!(file, "ar = 'ar'\nstrip = 'strip'").unwrap();
        writeln!(file, "\n[built-in options]").unwrap();
        for key in ["c_args", "cpp_args", "objc_args", "c_link_args", "cpp_link_args"] {
            writeln!(file, "{key} = {}", meson_list(&args)).unwrap();
        }
        writeln!(file, "\n[properties]\nneeds_exe_wrapper = true").unwrap();
        writeln!(file, "\n[host_machine]\nsystem = 'darwin'\nsubsystem = '{}'",
            if is_ios_simulator(target) { "ios-simulator" } else { "ios" }).unwrap();
    } else if target.contains("apple-darwin") && !same_arch_as_host(target) {
        let arch = if target.starts_with("aarch64") { "arm64" } else { "x86_64" };
        let version = env::var("MACOSX_DEPLOYMENT_TARGET").unwrap_or_else(|_| {
            if arch == "arm64" { "11.0" } else { "10.12" }.to_owned()
        });
        let args = vec!["-target".to_owned(), format!("{arch}-apple-macos{version}")];
        writeln!(file, "[binaries]").unwrap();
        writeln!(file, "c = 'clang'\ncpp = 'clang++'\nobjc = 'clang'").unwrap();
        writeln!(file, "ar = 'ar'\nstrip = 'strip'\nnasm = 'nasm'").unwrap();
        writeln!(file, "\n[built-in options]").unwrap();
        for key in ["c_args", "cpp_args", "objc_args", "c_link_args", "cpp_link_args"] {
            writeln!(file, "{key} = {}", meson_list(&args)).unwrap();
        }
        writeln!(file, "\n[properties]\nneeds_exe_wrapper = true").unwrap();
        writeln!(file, "\n[host_machine]\nsystem = 'darwin'").unwrap();
    } else {
        return None;
    }

    writeln!(file, "cpu_family = '{cpu_family}'\ncpu = '{cpu}'\nendian = 'little'").unwrap();

    let path = out_dir.join(format!("{target}.meson"));
    std::fs::write(&path, file).expect("write meson cross file");
    Some(path)
}
