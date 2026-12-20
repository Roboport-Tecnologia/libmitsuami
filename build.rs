//! Names the library as C build systems expect (`libmitsuami.so.<major>`,
//! `@rpath/libmitsuami.<major>.dylib`), so an app finds it next to it or on
//! its rpath wherever it's installed. The packaging renames the file to
//! match. The major version is the ABI's: every 0.x is 0, and from 1.0 on a
//! breaking release is a new major, so apps built against an older ABI
//! never load the new one.
//!
//! Nothing else: the headers, registry and wrappers are libmitsuami-files'
//! (`files/`), whose build script runs again for each target folder. Here
//! that would relink the library each time, as Cargo rebuilds a crate whose
//! build script ran.

use std::env;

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
    // Only this file: without a rerun-if line, Cargo reruns a script when any
    // of its package's files changes (an example built in the checkout), and
    // that relinks the library.
    println!("cargo:rerun-if-changed=build.rs");
}
