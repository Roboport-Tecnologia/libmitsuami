//! Names the library as C build systems expect (`libmitsuami.so.<major>`,
//! `@rpath/libmitsuami.<major>.dylib`), so an app finds it next to it or on
//! its rpath wherever it's installed. The packaging renames the file to
//! match. The major version is the ABI's: every 0.x is 0, and from 1.0 on a
//! breaking release is a new major, so apps built against an older ABI
//! never load the new one.
//!
//! Also copies the headers next to the library, into
//! `target/<profile>/include/mitsuami/`, so every build system finds the
//! library and its headers in one place. They come from the FFI crates'
//! `links` metadata, so they're always the ones the library was built from.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let major = env::var("CARGO_PKG_VERSION_MAJOR").expect("CARGO_PKG_VERSION_MAJOR");
    let minor = env::var("CARGO_PKG_VERSION_MINOR").expect("CARGO_PKG_VERSION_MINOR");
    let patch = env::var("CARGO_PKG_VERSION_PATCH").expect("CARGO_PKG_VERSION_PATCH");
    match env::var("CARGO_CFG_TARGET_OS").unwrap_or_default().as_str() {
        "macos" => {
            let arg = "cargo:rustc-cdylib-link-arg=-Wl";
            println!("{arg},-install_name,@rpath/libmitsuami.{major}.dylib");
            // The loader refuses a library older than the one an app was
            // built against: new functions come with a new minor.
            println!("{arg},-compatibility_version,{major}.{minor}.0");
            println!("{arg},-current_version,{major}.{minor}.{patch}");
        }
        "linux" | "freebsd" | "openbsd" | "netbsd" => {
            println!("cargo:rustc-cdylib-link-arg=-Wl,-soname,libmitsuami.so.{major}")
        }
        _ => {}
    }

    let dest = profile_dir().join("include").join("mitsuami");
    fs::create_dir_all(&dest).expect("create the include folder");

    let core = env::var("DEP_MITSUAMI_INCLUDE")
        .expect("mitsuami-ffi publishes its include folder (links = \"mitsuami\")");
    copy_header(Path::new(&core), &dest, "mitsuami.h");

    let extras_header = dest.join("mitsuami_extras.h");
    if env::var_os("CARGO_FEATURE_EXTRAS").is_some() {
        let extras = env::var("DEP_MITSUAMI_EXTRAS_INCLUDE").expect(
            "mitsuami-extras-ffi publishes its include folder (links = \"mitsuami-extras\")",
        );
        copy_header(Path::new(&extras), &dest, "mitsuami_extras.h");
    } else {
        // Left over from an extras build: the header is there only with the
        // feature. Each feature set's run is cached, so after an extras
        // build this one wouldn't run again to remove it: watching the
        // folder makes it.
        let _ = fs::remove_file(&extras_header);
        println!("cargo:rerun-if-changed={}", dest.display());
    }

    println!("cargo:rerun-if-changed=build.rs");
    // A run is cached by build folder, which `build.build-dir` can share
    // between target folders: a new one needs its own copies.
    println!("cargo:rerun-if-env-changed=CARGO_TARGET_DIR");
    println!("cargo:rerun-if-env-changed=DEP_MITSUAMI_INCLUDE");
    println!("cargo:rerun-if-env-changed=DEP_MITSUAMI_EXTRAS_INCLUDE");
}

/// `target/<profile>` (or `target/<triple>/<profile>`), where Cargo puts the
/// library. OUT_DIR is `<build-dir>[/<triple>]/<profile>/build/<crate>/out`,
/// but `build.build-dir` can put that outside the target folder, so only
/// the profile (and triple) come from it; the target folder comes from
/// `cargo metadata`, which knows every setting that moves it.
fn profile_dir() -> PathBuf {
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let profile_out = out
        .ancestors()
        .nth(3)
        .expect("OUT_DIR is <profile>/build/<crate>/out");
    let profile = profile_out.file_name().expect("a profile folder");
    let triple = env::var("TARGET").expect("TARGET");
    let cross = profile_out.parent().and_then(Path::file_name) == Some(triple.as_ref());

    let mut dir = target_dir();
    if cross {
        dir.push(&triple);
    }
    dir.push(profile);
    dir
}

fn target_dir() -> PathBuf {
    let cargo = env::var("CARGO").expect("CARGO");
    let manifest =
        Path::new(&env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let output = std::process::Command::new(cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
            "--manifest-path",
        ])
        .arg(&manifest)
        .output()
        .expect("run cargo metadata");
    assert!(
        output.status.success(),
        "cargo metadata: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    // Its JSON has one "target_directory" string; reading it by hand keeps
    // the build script free of dependencies.
    let json = String::from_utf8(output.stdout).expect("UTF-8 metadata");
    let key = "\"target_directory\":\"";
    let start = json.find(key).expect("target_directory in cargo metadata") + key.len();
    let end = start
        + json[start..]
            .find('"')
            .expect("the end of target_directory");
    PathBuf::from(json[start..end].replace("\\\\", "\\"))
}

fn copy_header(src_dir: &Path, dest: &Path, name: &str) {
    let src = src_dir.join("mitsuami").join(name);
    let to = dest.join(name);
    println!("cargo:rerun-if-changed={}", src.display());
    // Watched too, so a copy that's removed or edited is put back.
    println!("cargo:rerun-if-changed={}", to.display());
    let text = fs::read(&src).unwrap_or_else(|e| panic!("read {}: {e}", src.display()));
    if fs::read(&to).ok().as_deref() == Some(text.as_slice()) {
        return;
    }
    fs::write(&to, text).unwrap_or_else(|e| panic!("write {}: {e}", to.display()));
    // With the source's mtime: Cargo dates this run from its start, so a
    // copy dated now would look changed and run it once more.
    let modified = fs::metadata(&src)
        .and_then(|m| m.modified())
        .expect("the header's mtime");
    fs::File::options()
        .write(true)
        .open(&to)
        .and_then(|f| f.set_modified(modified))
        .unwrap_or_else(|e| panic!("date {}: {e}", to.display()));
}
