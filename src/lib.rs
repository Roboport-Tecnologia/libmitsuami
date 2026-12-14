//! mitsuami's C API as one shared library: the core (mitsuami-ffi) and
//! this platform's extensions (mitsuami-ffi-platform). The functions are
//! theirs; this crate links them in, so the library exports them, and
//! lists the extensions, which `mimiEnumerateInstanceExtensionProperties`
//! gives. Every other extension is a plug-in, a library of its own that
//! this one loads as the app runs (mitsuami-ffi's `DESIGN.md` §10):
//! `MIMI_ROP_extras` is one, built and installed beside this library with
//! the `extras` feature.

pub use mitsuami_ffi;
pub use mitsuami_ffi_platform;

mitsuami_ffi::extensions![; mitsuami_ffi_platform::EXTENSIONS];
