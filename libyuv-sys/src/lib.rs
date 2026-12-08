//! Builds and statically links [libyuv](https://chromium.googlesource.com/libyuv/libyuv).
//! Part of libavif-sys, which uses it for fast RGB <-> YUV conversion.
//!
//! This crate exposes no Rust API; it only emits the `DEP_YUV_*` metadata
//! (`include`, `pkgconfig`, `staticlib`) that libavif-sys consumes.
