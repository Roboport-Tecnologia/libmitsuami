//! mitsuami's C and C++ wrappers, generated from the registry alone, for
//! any library of the C API (mitsuami-ffi's `DESIGN.md` §12b): libmitsuami's
//! build script calls it, and so can any crate that builds a library with
//! extensions of its own (`mitsuami_ffi::extensions!`).
//!
//! Give it `mimi.xml` first, then the fragment of each extension the library
//! holds, as their crates publish them (`DEP_<LINKS>_REGISTRY`):
//!
//! ```ignore
//! let files = libmitsuami_gen::generate(&[&core.join("mimi.xml"), &mine.join("mimi_acme_charts.xml")]);
//! libmitsuami_gen::write(&files, &include.join("mitsuami"), libmitsuami_gen::newest(&inputs))?;
//! ```
//!
//! It writes:
//!
//! - `mitsuami_helpers.h`: the C helpers over the core, without state.
//! - `mitsuami.hpp`: the C++ wrapper over the core, header-only; its enums
//!   hold the extensions' values too.
//! - For each extension that makes nodes, sends events or answers requests,
//!   `mitsuami_<extension>_helpers.h` and `mitsuami_<extension>.hpp`, beside
//!   the extension's own `mitsuami_<extension>.h`, which they include.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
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
/// extensions' fragments. Panics, saying why, if the registry can't make
/// them (a name that would shadow the API's, a fact it lacks).
pub fn generate(registry: &[&Path]) -> Vec<Generated> {
    let model = registry::Registry::read(registry);
    let mut files = helpers::generate_all(&model);
    files.extend(hpp::generate_all(&model));
    files
        .into_iter()
        .map(|(name, text)| Generated { name, text })
        .collect()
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
