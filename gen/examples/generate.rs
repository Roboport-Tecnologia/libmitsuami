//! Writes the wrappers for a library's registry into a folder:
//!
//!     cargo run -p libmitsuami-gen --example generate -- <out> <mimi.xml> [<fragment.xml>...]
//!
//! As a build script would, through `libmitsuami_gen::generate` and `write`.

use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let Some((out, registry)) = args.split_first().filter(|(_, r)| !r.is_empty()) else {
        eprintln!("usage: generate <out> <mimi.xml> [<fragment.xml>...]");
        std::process::exit(2);
    };
    let registry: Vec<&Path> = registry.iter().map(PathBuf::as_path).collect();
    let files = libmitsuami_gen::generate(&registry);
    let inputs: Vec<PathBuf> = registry.iter().map(|p| p.to_path_buf()).collect();
    let date = libmitsuami_gen::newest(&inputs)
        .unwrap_or(std::time::SystemTime::UNIX_EPOCH)
        .max(libmitsuami_gen::modified());
    libmitsuami_gen::write(&files, out, date).expect("write the wrappers");
    for f in &files {
        println!("{}", out.join(&f.name).display());
    }
}
