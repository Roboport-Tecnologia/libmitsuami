//! mitsuami's C ABI (mitsuami-ffi), and with the `extras` feature
//! mitsuami-extras', as one shared library. The functions are theirs; this
//! crate only links them in, so the library exports them.

pub use mitsuami_ffi;

#[cfg(feature = "extras")]
pub use mitsuami_extras_ffi;
