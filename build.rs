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
use std::time::SystemTime;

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
    // the core's and the platform extensions'. Every platform's headers
    // are there, as Vulkan's are: they need no platform headers, and which
    // extensions a library has is asked at run time
    // (`mimiEnumerateInstanceExtensionProperties`).
    let crates = [
        ("mitsuami-ffi", "MITSUAMI"),
        ("mitsuami-ffi-platform", "MITSUAMI_PLATFORM"),
    ];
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
    // With the feature, extras' too: a plug-in, built beside the library
    // (`cargo build -p mitsuami-extras-ffi`) and not linked into it, so
    // Cargo passes this script nothing of it. Its folder has them.
    if env::var_os("CARGO_FEATURE_EXTRAS").is_some() {
        let extras = package_dir("mitsuami-extras-ffi");
        headers.extend(files(&extras.join("include").join("mitsuami"), "h"));
        fragments.extend(files(&extras.join("registry"), "xml"));
    }
    // The wrappers, from the registry alone (mitsuami-ffi's DESIGN.md §12b),
    // by libmitsuami-gen, which any library's build script can use too.
    let core = fragments
        .iter()
        .find(|f| f.ends_with("mimi.xml"))
        .expect("mitsuami-ffi's mimi.xml");
    let mut read: Vec<&Path> = vec![core];
    read.extend(
        fragments
            .iter()
            .filter(|f| *f != core)
            .map(PathBuf::as_path),
    );
    // Dated by what they're made of: the registry and the generator (whose
    // changes Cargo sees, as it's a dependency).
    let made = newest(&fragments).max(libmitsuami_gen::modified());
    let wrappers: Vec<(String, String)> = libmitsuami_gen::generate(&read)
        .into_iter()
        .map(|g| (g.name, g.text))
        .collect();

    sync(&include, &headers, &wrappers, made);
    sync(&registry, &fragments, &[], made);

    println!("cargo:rerun-if-changed=build.rs");
    // The wrappers are laid out by it where it's installed.
    println!("cargo:rerun-if-env-changed=CLANG_FORMAT");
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

/// The newest of `files`' mtimes.
fn newest(files: &[PathBuf]) -> SystemTime {
    files
        .iter()
        .map(|f| {
            fs::metadata(f)
                .and_then(|m| m.modified())
                .unwrap_or_else(|e| panic!("date {}: {e}", f.display()))
        })
        .max()
        .expect("files to date")
}

/// Makes `dest` hold copies of `files`, the `generated` files dated `made`,
/// and nothing else: a file left from another feature set (extras' header
/// after an extras build) goes. The folder is watched, so a file that's
/// removed, edited or left over is put right on the next build.
fn sync(dest: &Path, files: &[PathBuf], generated: &[(String, String)], made: SystemTime) {
    fs::create_dir_all(dest).unwrap_or_else(|e| panic!("create {}: {e}", dest.display()));
    let mut changed = false;
    for src in files {
        let modified = fs::metadata(src)
            .and_then(|m| m.modified())
            .expect("the source's mtime");
        let text = fs::read(src).unwrap_or_else(|e| panic!("read {}: {e}", src.display()));
        changed |= write(
            &dest.join(src.file_name().expect("a file name")),
            &text,
            modified,
        );
    }
    for (name, text) in generated {
        changed |= write(&dest.join(name), text.as_bytes(), made);
    }
    let keep = |path: &Path| {
        files.iter().any(|src| src.file_name() == path.file_name())
            || generated
                .iter()
                .any(|(name, _)| path.file_name() == Some(name.as_ref()))
    };
    for entry in fs::read_dir(dest).unwrap_or_else(|e| panic!("read {}: {e}", dest.display())) {
        let path = entry.expect("a folder entry").path();
        if !keep(&path) {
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
            .chain(generated.first().map(|_| made))
            .max();
        if let Some(newest) = newest {
            open_folder(dest)
                .and_then(|f| f.set_modified(newest))
                .unwrap_or_else(|e| panic!("date {}: {e}", dest.display()));
        }
    }
    println!("cargo:rerun-if-changed={}", dest.display());
}

/// Opens a folder to date it. Windows opens a folder only with
/// `FILE_FLAG_BACKUP_SEMANTICS`, and dates a file only when it was opened
/// with `FILE_WRITE_ATTRIBUTES`.
#[cfg(windows)]
fn open_folder(dir: &Path) -> std::io::Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    fs::File::options()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(dir)
}

#[cfg(not(windows))]
fn open_folder(dir: &Path) -> std::io::Result<fs::File> {
    fs::File::open(dir)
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

/// The folder of `package`, one of this crate's dependencies: its
/// `Cargo.toml`'s, from `cargo metadata`.
fn package_dir(package: &str) -> PathBuf {
    // The packages of the platform being built for, which the build has
    // already fetched: unfiltered, Cargo wants every platform's, and
    // offline it fails on any it never downloaded (GTK's, on a Mac).
    let target = env::var("TARGET").expect("TARGET");
    let json = metadata(&["--filter-platform", &target]);
    // A package starts with its name and version; a dependency on it has
    // its name too, then where it's from.
    let named = format!("\"name\":\"{package}\",\"version\":");
    let at = json
        .find(&named)
        .unwrap_or_else(|| panic!("{package} in cargo metadata"));
    // A package's fields come in one order: its name, then its manifest.
    let key = "\"manifest_path\":\"";
    let start = at + json[at..].find(key).expect("its manifest_path") + key.len();
    let end = start + json[start..].find('"').expect("the string's end");
    // JSON doubles Windows' backslashes.
    let manifest = PathBuf::from(json[start..end].replace("\\\\", "\\"));
    manifest
        .parent()
        .expect("a manifest's folder")
        .to_path_buf()
}

fn target_dir() -> PathBuf {
    let json = metadata(&["--no-deps"]);
    // Its JSON has one "target_directory" string; reading it by hand keeps
    // the build script free of dependencies.
    let key = "\"target_directory\":\"";
    let start = json.find(key).expect("target_directory in cargo metadata") + key.len();
    let end = start
        + json[start..]
            .find('"')
            .expect("the end of target_directory");
    PathBuf::from(json[start..end].replace("\\\\", "\\"))
}

/// Writes `text` to `to` unless it's there already, dated `modified` (a
/// copy's source's date, a generated file's newest input's): Cargo dates a
/// run from its start, so a file dated now would look changed and run the
/// script once more. Says whether it wrote.
fn write(to: &Path, text: &[u8], modified: SystemTime) -> bool {
    if fs::read(to).ok().as_deref() == Some(text) {
        return false;
    }
    fs::write(to, text).unwrap_or_else(|e| panic!("write {}: {e}", to.display()));
    fs::File::options()
        .write(true)
        .open(to)
        .and_then(|f| f.set_modified(modified))
        .unwrap_or_else(|e| panic!("date {}: {e}", to.display()));
    true
}

/// `cargo metadata`'s JSON for this crate, with `args`.
fn metadata(args: &[&str]) -> String {
    let cargo = env::var("CARGO").expect("CARGO");
    let manifest =
        Path::new(&env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let output = std::process::Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--offline"])
        .args(args)
        .arg("--manifest-path")
        .arg(&manifest)
        .output()
        .expect("run cargo metadata");
    assert!(
        output.status.success(),
        "cargo metadata: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("UTF-8 metadata")
}
