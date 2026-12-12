//! Names the library as C build systems expect (`libmitsuami.so.<major>`,
//! `@rpath/libmitsuami.<major>.dylib`), so an app finds it next to it or on
//! its rpath wherever it's installed. The packaging renames the file to
//! match. The major version is the ABI's: every 0.x is 0, and from 1.0 on a
//! breaking release is a new major, so apps built against an older ABI
//! never load the new one.
//!
//! Also copies the headers next to the library, into
//! `target/<profile>/include/mitsuami/`, and the registry (`mimi.xml` and
//! the extensions' fragments) into `target/<profile>/share/mitsuami/registry/`,
//! so every build system finds the library and its files in one place.
//! They come from the FFI crates' `links` metadata, so they're always the
//! ones the library was built from.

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

    // The headers and registries of the crates this library is made of:
    // the core's, the platform extensions' and, with the feature, extras'.
    // Every platform's headers are there, as Vulkan's are: they need no
    // platform headers, and which extensions a library has is asked at run
    // time (`mimiEnumerateInstanceExtensionProperties`).
    let mut crates = vec![
        ("mitsuami-ffi", "MITSUAMI"),
        ("mitsuami-ffi-platform", "MITSUAMI_PLATFORM"),
    ];
    if env::var_os("CARGO_FEATURE_EXTRAS").is_some() {
        crates.push(("mitsuami-extras-ffi", "MITSUAMI_EXTRAS"));
    }
    let profile = profile_dir();
    let include = profile.join("include").join("mitsuami");
    let registry = profile.join("share").join("mitsuami").join("registry");
    let mut headers = Vec::new();
    let mut fragments = Vec::new();
    for (krate, key) in crates {
        let dir = |what: &str| {
            let var = format!("DEP_{key}_{what}");
            println!("cargo:rerun-if-env-changed={var}");
            PathBuf::from(
                env::var(&var).unwrap_or_else(|_| panic!("{krate} publishes {var} (links)")),
            )
        };
        headers.extend(files(&dir("INCLUDE").join("mitsuami"), "h"));
        fragments.extend(files(&dir("REGISTRY"), "xml"));
    }
    copy_all(&headers, &include);
    copy_all(&fragments, &registry);

    println!("cargo:rerun-if-changed=build.rs");
    // A run is cached by build folder, which `build.build-dir` can share
    // between target folders: a new one needs its own copies.
    println!("cargo:rerun-if-env-changed=CARGO_TARGET_DIR");
}

/// The files in `dir` with the extension `ext`, sorted.
fn files(dir: &Path, ext: &str) -> Vec<PathBuf> {
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .map(|entry| entry.expect("a folder entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == ext))
        .collect();
    files.sort();
    files
}

/// Makes `dest` hold copies of `files` and nothing else: a file left from
/// another feature set (extras' header after an extras build) goes. The
/// folder is watched, so a copy that's removed, edited or left over is put
/// right on the next build.
fn copy_all(files: &[PathBuf], dest: &Path) {
    fs::create_dir_all(dest).unwrap_or_else(|e| panic!("create {}: {e}", dest.display()));
    let mut changed = false;
    for src in files {
        changed |= copy(src, &dest.join(src.file_name().expect("a file name")));
    }
    for entry in fs::read_dir(dest).unwrap_or_else(|e| panic!("read {}: {e}", dest.display())) {
        let path = entry.expect("a folder entry").path();
        if !files.iter().any(|src| src.file_name() == path.file_name()) {
            fs::remove_file(&path).unwrap_or_else(|e| panic!("remove {}: {e}", path.display()));
            changed = true;
        }
    }
    // Adding or removing a file dates the folder now, which would run this
    // once more: it takes its newest file's date instead.
    if changed {
        let newest = files
            .iter()
            .filter_map(|f| fs::metadata(f).and_then(|m| m.modified()).ok())
            .max();
        if let Some(newest) = newest {
            fs::File::open(dest)
                .and_then(|f| f.set_modified(newest))
                .unwrap_or_else(|e| panic!("date {}: {e}", dest.display()));
        }
    }
    println!("cargo:rerun-if-changed={}", dest.display());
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

/// Copies `src` to `to` unless it's there already, with the source's
/// mtime: Cargo dates a run from its start, so a copy dated now would look
/// changed and run the script once more. Says whether it copied.
fn copy(src: &Path, to: &Path) -> bool {
    let text = fs::read(src).unwrap_or_else(|e| panic!("read {}: {e}", src.display()));
    if fs::read(to).ok().as_deref() == Some(text.as_slice()) {
        return false;
    }
    fs::write(to, text).unwrap_or_else(|e| panic!("write {}: {e}", to.display()));
    let modified = fs::metadata(src)
        .and_then(|m| m.modified())
        .expect("the source's mtime");
    fs::File::options()
        .write(true)
        .open(to)
        .and_then(|f| f.set_modified(modified))
        .unwrap_or_else(|e| panic!("date {}: {e}", to.display()));
    true
}
