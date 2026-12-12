//! mitsuami's C API as one shared library: the core (mitsuami-ffi), this
//! platform's extensions (mitsuami-ffi-platform) and, with the `extras`
//! feature, `MIMI_ROP_extras`. The functions are theirs; this crate links
//! them in, so the library exports them, and lists the extensions, which
//! `mimiEnumerateInstanceExtensionProperties` gives.

pub use mitsuami_ffi;
pub use mitsuami_ffi_platform;

#[cfg(feature = "extras")]
pub use mitsuami_extras_ffi;

#[cfg(feature = "extras")]
mitsuami_ffi::extensions![mitsuami_extras_ffi; mitsuami_ffi_platform::EXTENSIONS];
#[cfg(not(feature = "extras"))]
mitsuami_ffi::extensions![; mitsuami_ffi_platform::EXTENSIONS];
