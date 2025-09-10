use std::env;

fn main() {
    if env::var_os("DOCS_RS").is_some() {
        return;
    }

    if let Ok((libyuv_path, libyuv_include_path, libyuv_pkgconfig_path)) =
        env::var("LIB_YUV_STATIC_LIB_PATH").and_then(|libyuv_path| {
            env::var("LIB_YUV_INCLUDE_PATH").and_then(|libyuv_include_path| {
                env::var("LIB_YUV_PKG_CONFIG_PATH").map(|libyuv_pkgconfig_path| {
                    (libyuv_path, libyuv_include_path, libyuv_pkgconfig_path)
                })
            })
        })
    {
        // DEP_YUV_INCLUDE, DEP_YUV_PKGCONFIG variables
        println!("cargo:include={}", libyuv_include_path);
        println!("cargo:pkgconfig={}", libyuv_pkgconfig_path);

        println!("cargo:rustc-link-search=native={}", libyuv_path);
    } else {
        let mut yuv = cmake::Config::new("vendor");
        yuv.profile(if env::var("PROFILE").expect("PROFILE") == "release" {
            "Release"
        } else {
            "Debug"
        })
        .define("BUILD_SHARED_LIBS", "OFF")
        .define("BUILD_STATIC_LIBS", "ON")
        .define("CMAKE_INSTALL_LIBDIR", "lib");

        let target = env::var("TARGET").expect("TARGET");

        if target.contains("android") {
            let android_abi = if target == "aarch64-linux-android" {
                "arm64-v8a"
            } else if target == "arm-linux-androideabi" || target == "armv7-linux-androideabi" {
                "armeabi-v7a"
            } else if target == "i686-linux-android" {
                "x86"
            } else if target == "x86_64-linux-android" {
                "x86_64"
            } else {
                "unknown"
            };

            yuv.define("ANDROID_PLATFORM", "android-24");
            yuv.define("ANDROID_ABI", android_abi);
            yuv.define("CMAKE_ANDROID_ARCH_ABI", android_abi);
            yuv.define("CMAKE_SHARED_LINKER_FLAGS", "-Wl,-z,max-page-size=16384");
            yuv.define("CMAKE_SYSTEM_NAME", "Generic");
            yuv.define("CMAKE_ANDROID_STL_TYPE", "c++_shared");
            yuv.define("CMAKE_SYSTEM_NAME", "Android");
            yuv.define("LIBYUV_DISABLE_SME", "1");
            yuv.define("CMAKE_THREAD_PREFER_PTHREAD", "TRUE");
            yuv.define("THREADS_PREFER_PTHREAD_FLAG", "TRUE");
        }

        let dst = yuv.build();

        // DEP_YUV_INCLUDE, DEP_YUV_PKGCONFIG variables
        println!("cargo:include={}", dst.join("include").display());
        println!(
            "cargo:pkgconfig={}",
            dst.join("lib").join("pkgconfig").display()
        );

        println!(
            "cargo:rustc-link-search=native={}",
            dst.join("lib").display()
        );
    }

    // print at the end, because this adds noise before build errors displayed by cargo (failed builds will rerun anyway)
    for var in [
        "LIB_YUV_INCLUDE_PATH",
        "LIB_YUV_PKG_CONFIG_PATH",
        "LIB_YUV_STATIC_LIB_PATH",
    ] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    println!("cargo:rustc-link-lib=static=yuv");
}
