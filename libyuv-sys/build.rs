use std::env;
use std::path::PathBuf;

#[path = "../build-support/cross.rs"]
mod cross;

fn main() {
    if env::var_os("DOCS_RS").is_some() {
        return;
    }

    for var in [
        "LIB_YUV_INCLUDE_PATH",
        "LIB_YUV_PKG_CONFIG_PATH",
        "LIB_YUV_STATIC_LIB_PATH",
    ] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    cross::print_rerun_env();

    let target = env::var("TARGET").expect("TARGET");

    // A prebuilt libyuv can be supplied instead of building the vendored copy.
    if let (Ok(lib_dir), Ok(include_dir)) = (
        env::var("LIB_YUV_STATIC_LIB_PATH"),
        env::var("LIB_YUV_INCLUDE_PATH"),
    ) {
        let lib_dir = PathBuf::from(lib_dir);
        // DEP_YUV_INCLUDE, DEP_YUV_PKGCONFIG, DEP_YUV_STATICLIB
        println!("cargo:include={include_dir}");
        if let Ok(pc_dir) = env::var("LIB_YUV_PKG_CONFIG_PATH") {
            println!("cargo:pkgconfig={pc_dir}");
        }
        println!("cargo:staticlib={}", lib_dir.join(static_lib_name(&target)).display());
        println!("cargo:rustc-link-search=native={}", lib_dir.display());
    } else {
        let mut yuv = cmake::Config::new("vendor");
        yuv.profile(if env::var("PROFILE").expect("PROFILE") == "release" {
            "Release"
        } else {
            "Debug"
        })
        .define("CMAKE_INSTALL_LIBDIR", "lib")
        // libavif only needs the conversion routines.
        .define("LIBYUV_DISABLE_JPEG", "ON")
        .define("UNIT_TEST", "OFF")
        .define("CMAKE_POSITION_INDEPENDENT_CODE", "ON");

        if target.contains("android") {
            cross::configure_cmake_android(&mut yuv, &target);
            // libyuv's SME probe only compiles, never links, so it misses that the
            // NDK's compiler-rt lacks the SME ABI routines (__arm_get_current_vg).
            yuv.define("CAN_COMPILE_SME", "OFF");
        } else if target.contains("apple-ios") {
            cross::configure_cmake_ios(&mut yuv, &target);
        }

        if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            yuv.define("CMAKE_POLICY_DEFAULT_CMP0091", "NEW")
                .define("CMAKE_MSVC_RUNTIME_LIBRARY", "MultiThreaded");
        }

        // Only the static library: libyuv's tools and shared library are not
        // needed and its tools do not link on every target.
        yuv.build_target("yuv");
        let dst = yuv.build();
        // Multi-config generators (Visual Studio) add a per-profile directory.
        let lib_dir = ["", "Release", "Debug", "RelWithDebInfo"]
            .iter()
            .map(|config| dst.join("build").join(config))
            .find(|dir| dir.join(static_lib_name(&target)).exists())
            .expect("libyuv static library not found in the CMake build directory");
        let include_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
            .join("vendor")
            .join("include");

        println!("cargo:include={}", include_dir.display());
        println!("cargo:staticlib={}", lib_dir.join(static_lib_name(&target)).display());
        println!("cargo:rustc-link-search=native={}", lib_dir.display());
    }

    println!("cargo:rustc-link-lib=static=yuv");

    // libyuv is C++, so whoever links it needs the C++ runtime.
    if target.contains("android") {
        // Static, so apps don't have to ship libc++_shared.so.
        if let Some(dir) = cross::android_cxx_lib_dir(&target) {
            println!("cargo:rustc-link-search=native={}", dir.display());
        }
        println!("cargo:rustc-link-lib=c++_static");
        println!("cargo:rustc-link-lib=c++abi");
    } else if let Some(cxx) = cxx_runtime(&target) {
        println!("cargo:rustc-link-lib={cxx}");
    }
}

fn static_lib_name(target: &str) -> &'static str {
    if target.contains("msvc") {
        "yuv.lib"
    } else {
        "libyuv.a"
    }
}

fn cxx_runtime(target: &str) -> Option<&'static str> {
    if target.contains("msvc") {
        None
    } else if target.contains("apple") {
        Some("c++")
    } else {
        Some("stdc++")
    }
}
