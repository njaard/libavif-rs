#[cfg(feature = "codec-aom")]
extern crate libaom_sys; // mark it as used

#[cfg(feature = "codec-dav1d")]
extern crate libdav1d_sys; // mark it as used

#[cfg(feature = "codec-rav1e")]
pub use rav1e::capi::*;

#[cfg(feature = "codec-svt")]
extern crate libsvtav1_sys; // mark it as used

#[cfg(feature = "yuv")]
extern crate libyuv_sys; // mark it as used

#[allow(non_camel_case_types)]
#[allow(non_snake_case)]
mod ffi;
pub use ffi::*;
