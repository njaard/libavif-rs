//! Builds and statically links the [SVT-AV1](https://gitlab.com/AOMediaCodec/SVT-AV1) encoder.
//! Part of libavif-sys.
//!
//! This crate exposes no Rust API; it only emits the `DEP_SVTAV1ENC_*` metadata
//! (`include`, `pkgconfig`, `staticlib`) that libavif-sys consumes.
