# libavif

[![crates.io](https://img.shields.io/crates/v/libavif.svg)](https://crates.io/crates/libavif)
[![Documentation](https://docs.rs/libavif/badge.svg)](https://docs.rs/libavif)
[![BSD-2-Clause licensed](https://img.shields.io/crates/l/libavif.svg)](LICENSE)
[![Rustc Version 1.63+](https://img.shields.io/badge/rustc-1.63+-lightgray.svg)](https://blog.rust-lang.org/2022/08/11/Rust-1.63.0.html)
[![CI](https://github.com/njaard/libavif-rs/workflows/CI/badge.svg)](https://github.com/njaard/libavif-rs/actions?query=workflow%3ACI)

Initial release of a high-level avif decoder.

This crate is generally too minimal for production use;
consider using [`libavif-image`](https://crates.io/crates/libavif-image)
which provides utility functions for [`image`](https://crates.io/crates/image)
(or the `avif` feature in `image`, which doesn't use this crate).

You can also use the unsafe API in [`libavif-sys`](https://crates.io/crates/libavif-sys).


## Codecs

`libavif-sys` builds libavif 1.4.2 and statically links the codecs picked with Cargo features:

| Feature | Library | Role | Build tools |
|---|---|---|---|
| `codec-dav1d` | dav1d 1.5.5 | decoder | meson, ninja; nasm on x86 |
| `codec-aom` | libaom 3.15.3 | encoder and decoder | cmake; nasm and perl on x86 |
| `codec-svt` | SVT-AV1 4.3.0 | encoder, 64-bit targets only | cmake; nasm on x86 |
| `codec-rav1e` | rav1e | encoder | nasm on x86 |
| `yuv` | libyuv 1990 | fast RGB/YUV conversion | cmake |

Several encoders can be enabled at once and chosen at runtime through
`avifEncoder::codecChoice`.

## Cross-compiling

Android, iOS and cross-architecture macOS builds are configured from the
environment that cargo-ndk, native_toolchain_rust and similar tools already set:

- **Android:** the NDK is found from `ANDROID_NDK_HOME`, `ANDROID_NDK_ROOT` or
  `ANDROID_NDK`, or else derived from the `CC_<target>` compiler.
  `ANDROID_PLATFORM` (for example `android-26`) sets the minimum API level,
  which defaults to 24. The C++ runtime is linked statically.
- **iOS:** `IPHONEOS_DEPLOYMENT_TARGET` sets the minimum version (default 12.0).
- **macOS:** set `MACOSX_DEPLOYMENT_TARGET`; otherwise the C libraries target
  the SDK version of the build machine.

The aom, SVT-AV1 and libyuv crates also accept a prebuilt library through
`LIB_<NAME>_STATIC_LIB_PATH` and `LIB_<NAME>_INCLUDE_PATH`, plus
`LIB_<NAME>_PKG_CONFIG_PATH` for `AOM` and `SVT`, which keeps CI builds fast.
