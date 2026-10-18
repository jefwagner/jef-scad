//! jefscad2 — an analytic boundary-representation CSG kernel.
//!
//! The crate is compiled both as an `rlib` (for `cargo test`) and as the
//! `_jefscad` extension module (for the Python package). `pyo3` is optional so
//! that unit tests never need to link Python.

pub mod boolean;
pub mod brep;
pub mod compiler;
pub mod error;
pub mod export;
pub mod font;
pub mod geom;
pub mod linalg;
pub mod mesher;
pub mod path;
pub mod pip2d;
pub mod pis;
pub mod predicates;
pub mod raycast;
pub mod tolerance;

#[cfg(feature = "extension-module")]
pub mod py;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Smoke check used by the M0 harness: the crate version is non-empty.
pub fn version() -> &'static str {
    VERSION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_present() {
        assert!(!version().is_empty());
    }
}
