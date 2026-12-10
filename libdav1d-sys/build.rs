use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "../build-support/cross.rs"]
mod cross;

fn main() {
    if env::var_os("DOCS_RS").is_some() {
        return;
    }

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let install_dir = out_dir.join("install");
    // Kept separate from OUT_DIR so `--wipe` cannot delete the cross file.
    let build_dir = out_dir.join("build");
    let source_dir = source_dir(&out_dir);
    let mut meson = Command::new("meson");

    meson.env("DESTDIR", &install_dir);
    meson.arg("setup");
    // A configured build directory makes `meson setup` a no-op that keeps the
    // old options (including the cross file), so start from scratch.
    if build_dir.join("meson-private").exists() {
        meson.arg("--wipe");
    }

    let target = env::var("TARGET").expect("TARGET");
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap();

    // Meson only sets up Visual Studio by itself when no other C compiler is
    // on PATH, which a GCC from MSYS2 or Strawberry Perl breaks, and a build
    // started from MSBuild (as Flutter's is) can hand it a cl.exe it can't
    // compile with. Run meson and ninja with the Visual Studio environment cc
    // finds, as cc and cmake builds do.
    let msvc_env = if target_env == "msvc" {
        // `get_envs` replaced `env` only in cc 1.13.
        #[allow(deprecated)]
        cc::windows_registry::find_tool(&target, "cl.exe")
            .map(|cl| cl.env().to_vec())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    meson.envs(msvc_env.iter().map(|(k, v)| (k, v)));

    if target == "i686-pc-windows-msvc" {
        meson.arg("--cross-file").arg("i686-win-msvc.meson");
    } else if target_env == "msvc" && msvc_env.is_empty() {
        meson.arg("--vsenv");
    }
    if target == "x86_64-pc-windows-gnu" {
        meson.arg("--cross-file").arg("x86_64-w64-mingw32.meson");
    }
    if target == "aarch64-unknown-linux-gnu" {
        meson
            .arg("--cross-file")
            .arg("aarch64-unknown-linux-gnu.meson");
    }
    if target == "wasm32-unknown-emscripten" {
        meson
            .arg("--cross-file")
            .arg("wasm32-unknown-emscripten.meson");
    }
    if let Some(cross_file) = cross::meson_cross_file(&target, &out_dir) {
        meson.arg("--cross-file").arg(cross_file);
    }
    cross::print_rerun_env();

    let s = meson
        .arg("--default-library=static")
        // Only the library: the CLI tools are not needed and the tests fetch the
        // checkasm subproject over the network into the source tree.
        .arg("-Denable_tools=false")
        .arg("-Denable_tests=false")
        .arg("--buildtype")
        .arg(if env::var("PROFILE").expect("PROFILE") == "release" {
            "release"
        } else {
            "debug"
        })
        .arg(format!(
            "--prefix={}",
            if target_os == "windows" && target != "x86_64-pc-windows-gnu" {
                "C:\\"
            } else {
                "/"
            }
        ))
        .arg("--libdir=lib")
        .arg(&build_dir)
        .arg(&source_dir)
        .status();
    match s {
        Ok(s) => {
            if !s.success() {
                println!("cargo:warning=Meson build failed. See error log for details");
                // The log is in the build directory, which CI machines throw away.
                let log = build_dir.join("meson-logs").join("meson-log.txt");
                if let Ok(log) = std::fs::read_to_string(log) {
                    eprintln!("{log}");
                }
                std::process::exit(1);
            }
        }
        Err(err) => {
            println!("cargo:warning=This crate requires meson (and ninja) to be installed: https://mesonbuild.com/");
            println!("cargo:warning=meson: {err}");
            std::process::exit(2);
        }
    }

    eprintln!("Installing dav1d into {:?}", install_dir);
    let s = Command::new("ninja")
        .envs(msvc_env.iter().map(|(k, v)| (k, v)))
        .env("DESTDIR", &install_dir)
        .current_dir(&build_dir)
        .arg("install")
        .status();
    match s {
        Ok(s) => {
            if !s.success() {
                println!("cargo:warning=ninja build failed. See error log for details");
                std::process::exit(1);
            }
        }
        Err(err) => {
            println!(
                "cargo:warning=This crate requires ninja to be installed: https://ninja-build.org/"
            );
            println!("cargo:warning=ninja: {err}");
            std::process::exit(2);
        }
    }

    let mut unix_path = install_dir.join("lib").join("libdav1d.a");
    if !unix_path.exists() {
        unix_path = std::fs::read_dir(install_dir.join("lib"))
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| !e.file_name().to_str().is_some_and(|n| n.starts_with('.')))
            .map(|e| e.path().join("libdav1d.a"))
            .find(|p| p.exists())
            .expect("can't find libdav1d.a in install dir");
    }
    let staticlib_path = if target_os == "windows" && target_env == "msvc" {
        let win_path = install_dir.join("lib").join("dav1d.lib");
        if !win_path.exists() {
            std::fs::rename(&unix_path, &win_path).unwrap();
        }
        win_path
    } else {
        assert!(unix_path.exists(), "ninja didn't install the library");
        unix_path
    };
    println!(
        "cargo:rustc-link-search=native={}",
        staticlib_path.parent().unwrap().display()
    );
    println!("cargo:rustc-link-lib=static=dav1d");

    // DEP_DAV1D_PRODUCTS variable to set as cmake include path
    println!("cargo:products={}", install_dir.display());
    // DEP_DAV1D_PKGCONFIG variable to add to pkg-config's search path
    println!(
        "cargo:pkgconfig={}",
        install_dir.join("lib").join("pkgconfig").display()
    );
    // DEP_DAV1D_STATICLIB with actual path to the library
    println!("cargo:staticlib={}", staticlib_path.display());
    // DEP_DAV1D_INCLUDE with header include path
    println!("cargo:include={}", install_dir.join("include").display());

    #[cfg(target_os = "windows")]
    println!("cargo:rustc-link-arg=-NODEFAULTLIB:msvcrtd");

    #[cfg(feature = "generate")]
    generate_bindings();
}

/// The dav1d source directory to build from.
///
/// Meson passes sources to the compiler relative to the build directory, and
/// cl.exe opens `<build dir>\<relative path>` without collapsing the `..`
/// components, so on Windows the path it opens is the build directory, a `..`
/// for each of its components, and then the source path from the root. With
/// the build directory deep in a Cargo target directory and the sources in a
/// Cargo git checkout, that passes the 260-character limit, and cl.exe can't
/// find the file. A copy of the sources next to the build directory keeps the
/// relative paths short.
fn source_dir(out_dir: &Path) -> PathBuf {
    let vendor = PathBuf::from("vendor");
    if !cfg!(windows) {
        return vendor;
    }
    let copy = out_dir.join("src");
    if copy.exists() {
        fs::remove_dir_all(&copy).expect("removing the old copy of the dav1d sources");
    }
    copy_dir(&vendor, &copy).expect("copying the dav1d sources");
    copy
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        // A submodule checkout has a `.git` file pointing at its repository.
        if entry.file_name() == ".git" {
            continue;
        }
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(feature = "generate")]
fn generate_bindings() {
    let out_path = PathBuf::from(env::var_os("OUT_DIR").unwrap());

    let bindings = bindgen::Builder::default()
        .header("vendor/include/dav1d/dav1d.h")
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
        .constified_enum_module("Dav1dInloopFilterType")
        .default_enum_style(bindgen::EnumVariation::Rust {
            non_exhaustive: true,
        })
        .layout_tests(false)
        .allowlist_item("^[Dd][aA][vV].*")
        .blocklist_item("^_.*")
        .clang_args(&[
            "-I",
            "vendor/include/dav1d/",
            "-I",
            out_path.join("install/include/dav1d/").to_str().unwrap(),
        ])
        .generate()
        .expect("Unable to generate bindings");

    // Write the bindings to the $OUT_DIR/bindings.rs file.
    bindings
        .write_to_file(out_path.join("bindings.rs"))
        .expect("Couldn't write bindings!");
}
