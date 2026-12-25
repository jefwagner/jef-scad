//! Global relative tolerance with an absolute floor.
//!
//! Tolerance answers closeness only; it is never used to derive a predicate.

use crate::linalg::Point3;

/// Maximum angle between adjacent tangents/normals for a smooth b-rep edge.
/// This is a continuity tolerance, not a display or mesh-quality threshold.
pub const TANGENT_ANGLE_EPS: f64 = 1e-7;

/// The distance a boolean snaps vertices together at, relative to its reference length
/// (the diagonal of its two operands' bounding box). A vertex a boolean places can be this
/// far from the exact point it stands for, so it is also what a STEP file declares as its
/// uncertainty (`Context::vertex_snap_length`, `meshing-export.md` §6.4).
pub const VERTEX_SNAP_REL: f64 = 1e-6;

/// Floor for a *length scale* used to build a relative tolerance.
///
/// It exists only to keep a degenerate (zero-extent) scale from collapsing a
/// tolerance to exactly zero. It is deliberately far below any physical length,
/// so that models authored in any units (millimetres, metres, or unit-sized)
/// get the same relative behaviour. Do not use `.max(1.0)` for this: that bakes
/// in the assumption that models are about one unit across.
pub const MIN_SCALE: f64 = 1e-30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tolerance {
    pub eps_rel: f64,
    pub abs_floor: f64,
}

impl Default for Tolerance {
    fn default() -> Self {
        Self {
            eps_rel: 1e-10,
            abs_floor: 1e-12,
        }
    }
}

impl Tolerance {
    /// Comparison distance for a given local reference scale.
    pub fn dist(&self, ref_scale: f64) -> f64 {
        self.eps_rel * ref_scale.max(self.abs_floor)
    }

    pub fn close(&self, a: f64, b: f64, ref_scale: f64) -> bool {
        (a - b).abs() <= self.dist(ref_scale)
    }
}

pub fn fuzzy_eq(a: f64, b: f64, ref_scale: f64, tol: &Tolerance) -> bool {
    (a - b).abs() <= tol.eps_rel * ref_scale.max(tol.abs_floor)
}

/// Well-conditioned angle between two 3D vectors, in radians.
/// Returns `None` when either vector is degenerate.
pub fn angle_between(u: Point3, v: Point3, tol: &Tolerance) -> Option<f64> {
    let lu = u.length();
    let lv = v.length();
    if lu <= tol.eps_rel * tol.abs_floor || lv <= tol.eps_rel * tol.abs_floor {
        return None;
    }
    Some((u.cross(v).length() / (lu * lv)).atan2(u.dot(v) / (lu * lv)))
}

/// True when both vectors are non-degenerate and their angle is within `eps_rel`
/// radians.
pub fn fuzzy_angle_eq(u: Point3, v: Point3, tol: &Tolerance) -> bool {
    match angle_between(u, v, tol) {
        Some(a) => a <= tol.eps_rel,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_and_floor_semantics() {
        let tol = Tolerance::default();
        assert!(fuzzy_eq(1.0, 1.0 + 1e-12, 1.0, &tol));
        assert!(!fuzzy_eq(1.0, 1.0 + 1e-6, 1.0, &tol));
        // The floor is a minimum reference scale.
        assert!(fuzzy_eq(0.0, 1e-23, 0.0, &tol));
        assert!(!fuzzy_eq(0.0, 1e-9, 0.0, &tol));
    }

    #[test]
    fn angle_is_well_conditioned() {
        let tol = Tolerance::default();
        let x = Point3::new(1.0, 0.0, 0.0);
        let y = Point3::new(0.0, 1.0, 0.0);
        let a = angle_between(x, y, &tol).unwrap();
        assert!((a - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert!(fuzzy_angle_eq(x, x, &tol));
        assert!(!fuzzy_angle_eq(Point3::ZERO, x, &tol));
    }
}
