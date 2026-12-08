use std::env;

#[path = "../build-support/cross.rs"]
mod cross;

fn main() {
    if env::var_os("DOCS_RS").is_some() {
        return;
    }

    if env::var("CARGO_CFG_TARGET_POINTER_WIDTH").as_deref() == Ok("32") {
        panic!(
            "SVT-AV1 only supports 64-bit targets; disable the codec-svt feature for {}",
            env::var("TARGET").unwrap_or_default()
        );
    }

    // Check if the user passed explicit manual overrides via environment variables
    if let Ok((libsvt_path, libsvt_include_path, libsvt_pkgconfig_path)) =
        env::var("LIB_SVT_STATIC_LIB_PATH").and_then(|path| {
            env::var("LIB_SVT_INCLUDE_PATH").and_then(|inc| {
                env::var("LIB_SVT_PKG_CONFIG_PATH").map(|pkg| (path, inc, pkg))
            })
        })
    {
        println!("cargo:include={}", libsvt_include_path);
        println!("cargo:pkgconfig={}", libsvt_pkgconfig_path);
        println!("cargo:rustc-link-search=native={}", libsvt_path);
    } else {
        let mut svt = cmake::Config::new("vendor");
        svt.profile(if env::var("PROFILE").expect("PROFILE") == "release" {
            "Release"
        } else {
            "Debug"
        })
        .define("BUILD_APPS", "OFF")        // Don't build the standalone CLI tools
        .define("BUILD_DEC", "OFF")         // Only build the Encoder to save time
        .define("BUILD_SHARED_LIBS", "OFF") // Ensure static linking
        .define("CMAKE_INSTALL_LIBDIR", "lib")
        // SVT-AV1 writes its binaries into the source tree (vendor/Bin) by default,
        // so builds for different targets would overwrite each other's library.
        .define(
            "CMAKE_OUTPUT_DIRECTORY",
            std::path::Path::new(&env::var("OUT_DIR").expect("OUT_DIR")).join("bin"),
        );

        let target = env::var("TARGET").expect("TARGET");
        if target.contains("android") {
            cross::configure_cmake_android(&mut svt, &target);
        } else if target.contains("apple-ios") {
            cross::configure_cmake_ios(&mut svt, &target);
        }

        if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            svt.define("CMAKE_POLICY_DEFAULT_CMP0091", "NEW")
                .define("CMAKE_MSVC_RUNTIME_LIBRARY", "MultiThreaded");
        }

        let dst = svt.build();

        // Export metadata variables for the downstream 'avif' crate
        println!("cargo:include={}", dst.join("include").display());
        println!(
            "cargo:pkgconfig={}",
            dst.join("lib").join("pkgconfig").display()
        );
        let lib = if target.contains("msvc") { "SvtAv1Enc.lib" } else { "libSvtAv1Enc.a" };
        println!("cargo:staticlib={}", dst.join("lib").join(lib).display());
        println!("cargo:rustc-link-search=native={}", dst.join("lib").display());
    }

    // Watch these variables for changes to trigger automatic rebuilds
    for var in [
        "LIB_SVT_STATIC_LIB_PATH",
        "LIB_SVT_INCLUDE_PATH",
        "LIB_SVT_PKG_CONFIG_PATH",
    ] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    cross::print_rerun_env();


    // Link the static SVT encoder library
    println!("cargo:rustc-link-lib=static=SvtAv1Enc");
}