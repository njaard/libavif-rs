use std::env;

fn main() {
    if env::var_os("DOCS_RS").is_some() {
        return;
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
        .define("CMAKE_INSTALL_LIBDIR", "lib");

        // Handle target matching for cross-compiling (similar to your aom setup)
        let host = env::var("HOST").expect("HOST");
        let target = env::var("TARGET").expect("TARGET");
        if host != target {
            let target_arch = env::var("CARGO_CFG_TARGET_ARCH").expect("CARGO_CFG_TARGET_ARCH");
            // SVT-AV1 uses standard CMake architecture matching
            svt.define("CMAKE_SYSTEM_PROCESSOR", target_arch);
        }

        let dst = svt.build();
        println!("dst: {}", dst.display());

        // Export metadata variables for the downstream 'avif' crate
        println!("cargo:include={}", dst.join("include").display());
        println!(
            "cargo:pkgconfig={}",
            dst.join("lib").join("pkgconfig").display()
        );
        println!("cargo:staticlib={}", dst.join("lib").join("libSvtAv1Enc.a").display());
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
    
    // Link the static SVT encoder library
    println!("cargo:rustc-link-lib=static=SvtAv1Enc");
}