//! jef-scad — an analytic boundary-representation CSG kernel.
//!
//! The crate is compiled both as an `rlib` (for `cargo test`) and as the
//! `_jef_scad` extension module (for the Python package). `pyo3` is optional so
//! that unit tests never need to link Python.

// Style lints deliberately not chased in this run: domain guards are written as
// `!(x > 0.0)` so that NaN takes the reject path, and a few topology builders
// legitimately take many parameters. Keeping these explicit beats churning
// behaviour-preserving rewrites.
#![allow(clippy::neg_cmp_op_on_partial_ord)]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::needless_range_loop)]
#![allow(clippy::ptr_arg)]

pub mod boolean;
pub mod brep;
pub mod color;
pub mod compiler;
pub mod coplanar;
pub mod curvefit;
pub mod dcel;
pub mod error;
pub mod export;
pub mod font;
pub mod geom;
pub mod hull;
pub mod linalg;
pub mod mesh;
pub mod mesher;
pub mod numeric;
pub mod nurbs;
pub mod patch;
pub mod path;
pub mod pip2d;
pub mod pis;
pub mod predicates;
pub mod quality;
pub mod raycast;
pub mod refine;
pub mod revolve;
pub mod section2d;
pub mod solver;
pub mod step;
pub mod step_pcurve;
pub mod tolerance;
pub mod transform;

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
