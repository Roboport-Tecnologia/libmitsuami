//! mitsuami's C and C++ wrappers, generated from the registry alone, for
//! any library of the C API (mitsuami-ffi's `DESIGN.md` §12b): libmitsuami's
//! build script calls it, and so can any crate that builds a library with
//! extensions of its own (`mitsuami_ffi::extensions!`).
//!
//! Give it `mimi.xml` first, then the fragment of each extension the library
//! holds, as their crates publish them (`DEP_<LINKS>_REGISTRY`):
//!
//! ```ignore
//! let registry = [core.join("mimi.xml"), mine.join("mimi_acme_charts.xml")];
//! let paths: Vec<&Path> = registry.iter().map(PathBuf::as_path).collect();
//! let files = libmitsuami_gen::generate(&paths);
//! let date = libmitsuami_gen::newest(&registry).unwrap().max(libmitsuami_gen::modified());
//! libmitsuami_gen::write(&files, &include.join("mitsuami"), date)?;
//! ```
//!
//! It writes:
//!
//! - `mitsuami_helpers.h`: the C helpers over the core, without state.
//! - `mitsuami.hpp`: the C++ wrapper over the core, header-only; its enums
//!   hold the extensions' values too.
//! - For each extension that makes nodes or sends events,
//!   `mitsuami_<extension>_helpers.h` (its constructors and event casts),
//!   and for each with nodes, events or enums of its own,
//!   `mitsuami_<extension>.hpp` (its enums, event aliases, and a class per
//!   node it makes, with its methods, requests and handlers), beside the
//!   extension's own `mitsuami_<extension>.h`, which they include.
//!
//! Where clang-format is installed (`CLANG_FORMAT`, or on PATH), every file
//! comes out laid out in Google's style; without it, as generated, which
//! compiles the same. Nothing in the core's files names an extension: an
//! extension's classes are made with `add<T>`.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

mod helpers;
mod hpp;
pub mod registry;

/// A generated file: its name in the `mitsuami/` include folder, and its
/// text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Generated {
    pub name: String,
    pub text: String,
}

/// The wrappers for a library of `registry`: `mimi.xml` first, then its
/// extensions' fragments, laid out by clang-format (Google's style) where
/// it's installed, as people read them. Panics, saying why, if the registry
/// can't make them (a name that would shadow the API's, a fact it lacks).
pub fn generate(registry: &[&Path]) -> Vec<Generated> {
    let model = registry::Registry::read(registry);
    let mut files = helpers::generate_all(&model);
    files.extend(hpp::generate_all(&model));
    files
        .into_iter()
        .map(|(name, text)| {
            let text = format(&name, text);
            Generated { name, text }
        })
        .collect()
}

/// `text` laid out by clang-format in Google's style, the one libmitsuami's
/// own C and C++ are in: `CLANG_FORMAT`, or `clang-format` on PATH. Where
/// there's none, or it fails, `text` as generated, which compiles the same.
/// The style is given, not read from a `.clang-format`, so a library's own
/// doesn't change it.
pub fn format(name: &str, text: String) -> String {
    let program = std::env::var_os("CLANG_FORMAT").unwrap_or_else(|| "clang-format".into());
    let child = Command::new(program)
        .args(["--style=Google", &format!("--assume-filename={name}")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else { return text };
    let wrote = child
        .stdin
        .take()
        .is_some_and(|mut stdin| stdin.write_all(text.as_bytes()).is_ok());
    match child.wait_with_output() {
        Ok(out) if wrote && out.status.success() && !out.stdout.is_empty() => {
            String::from_utf8(out.stdout).unwrap_or(text)
        }
        _ => text,
    }
}

/// When this generator last changed: the newest of its own sources, so a
/// file it writes differently is dated after what was built from the old
/// one.
pub fn modified() -> SystemTime {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let sources: Vec<PathBuf> = [
        "Cargo.toml",
        "src/lib.rs",
        "src/registry.rs",
        "src/helpers.rs",
        "src/hpp.rs",
    ]
    .iter()
    .map(|f| dir.join(f))
    .collect();
    newest(&sources).unwrap_or(SystemTime::UNIX_EPOCH)
}

/// The newest of `files`' mtimes, with the generator's: what generated
/// files are dated by.
pub fn newest(files: &[PathBuf]) -> Option<SystemTime> {
    files
        .iter()
        .filter_map(|f| fs::metadata(f).and_then(|m| m.modified()).ok())
        .max()
}

/// Writes `files` into `dir`, each only if its text changed, dated `date`
/// (give the newest of the registry's files and [`modified`]): a build
/// script that writes a file dated now would look changed to Cargo and run
/// again, and one that rewrites what didn't change makes everything that
/// includes it rebuild. Says whether it wrote any. Other files in `dir` are
/// left alone.
pub fn write(files: &[Generated], dir: &Path, date: SystemTime) -> io::Result<bool> {
    fs::create_dir_all(dir)?;
    let mut wrote = false;
    for file in files {
        let path = dir.join(&file.name);
        if fs::read(&path).ok().as_deref() == Some(file.text.as_bytes()) {
            continue;
        }
        fs::write(&path, &file.text)?;
        fs::File::options()
            .write(true)
            .open(&path)?
            .set_modified(date)?;
        wrote = true;
    }
    Ok(wrote)
}
