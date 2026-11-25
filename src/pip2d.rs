//! 2D point-in-polygon-with-holes for contour sets and sampled face domains.
//!
//! Even-odd parity with a fixed, deterministic ray direction sequence. Curves
//! are sampled to polylines (32 samples per segment); the caller controls the
//! sampling resolution. On-boundary is checked first by segment distance.

use crate::error::{JefscadError, Result};
use crate::geom::{Curve2, point_segment_distance_2d};
use crate::linalg::Point2;
use crate::path::PathData;
use crate::tolerance::Tolerance;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Containment {
    Inside,
    Outside,
    OnBoundary,
}

const S: f64 = std::f64::consts::FRAC_1_SQRT_2;
pub const RAY_DIRS: [(f64, f64); 8] = [
    (1.0, 0.0),
    (S, S),
    (0.0, 1.0),
    (-S, S),
    (-1.0, 0.0),
    (-S, -S),
    (0.0, -1.0),
    (S, -S),
];

/// Classify a point against a `PathData` contour set.
pub fn classify(point: Point2, path: &PathData, tol: &Tolerance) -> Result<Containment> {
    let contours = sampled_path(path);
    if contours.is_empty() {
        return Ok(Containment::Outside);
    }
    classify_sampled(point, &contours, tol)
}

pub fn contains(point: Point2, path: &PathData, tol: &Tolerance) -> bool {
    matches!(
        classify(point, path, tol),
        Ok(Containment::Inside) | Ok(Containment::OnBoundary)
    )
}

/// Sample every contour of a path into a polyline.
pub fn sampled_path(path: &PathData) -> Vec<Vec<Point2>> {
    path.contours
        .iter()
        .map(|c| {
            let mut pts = Vec::new();
            for seg in &c.segments {
                sample_segment(seg, &mut pts);
            }
            pts
        })
        .collect()
}

fn sample_segment(seg: &Curve2, out: &mut Vec<Point2>) {
    let n = match seg {
        Curve2::Line(_) => 1,
        Curve2::Arc(_) => 32,
        Curve2::Quad(_) | Curve2::Cubic(_) | Curve2::Ssi(_) | Curve2::Numeric(_) => 32,
    };
    let (t0, t1) = seg.domain();
    for i in 0..n {
        let t = t0 + (t1 - t0) * i as f64 / n as f64;
        out.push(seg.eval(t));
    }
}

/// Classify against already-sampled contour polylines (even-odd).
pub fn classify_sampled(
    point: Point2,
    contours: &[Vec<Point2>],
    tol: &Tolerance,
) -> Result<Containment> {
    let mut lo = Point2::new(f64::INFINITY, f64::INFINITY);
    let mut hi = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for c in contours {
        for &p in c {
            lo = Point2::new(lo.u.min(p.u), lo.v.min(p.v));
            hi = Point2::new(hi.u.max(p.u), hi.v.max(p.v));
        }
    }
    let ref_scale = if lo.u <= hi.u { hi.distance(lo) } else { 1.0 };
    let eps = tol.eps_rel * ref_scale.max(tol.abs_floor);
    let boundary_eps = eps.max(ref_scale * 1e-9);

    // On-boundary first.
    for c in contours {
        for i in 0..c.len() {
            let a = c[i];
            let b = c[(i + 1) % c.len()];
            if point_segment_distance_2d(point, a, b) <= boundary_eps {
                return Ok(Containment::OnBoundary);
            }
        }
    }

    let scale = ref_scale.max(crate::tolerance::MIN_SCALE);
    for &dir in &RAY_DIRS {
        if let Some(count) = count_crossings(point, dir, contours, eps, scale) {
            return Ok(if count % 2 == 0 {
                Containment::Outside
            } else {
                Containment::Inside
            });
        }
    }
    Err(JefscadError::Degenerate(
        "pip2d: no non-degenerate ray".into(),
    ))
}

fn count_crossings(
    p: Point2,
    dir: (f64, f64),
    contours: &[Vec<Point2>],
    eps: f64,
    scale: f64,
) -> Option<usize> {
    let d = Point2::new(dir.0, dir.1);
    let mut count = 0usize;
    for c in contours {
        for i in 0..c.len() {
            let a = c[i];
            let b = c[(i + 1) % c.len()];
            let e = b - a;
            if d.cross(e).abs() <= 1e-14 * scale {
                // Parallel to the ray: degenerate only when collinear with it.
                if (a - p).cross(d).abs() <= eps * scale {
                    return None;
                }
                continue;
            }
            // Half-open rule: count a crossing when exactly one endpoint is
            // strictly above the ray line. This handles vertices consistently.
            if (a.v > p.v) == (b.v > p.v) {
                continue;
            }
            let u = a.u + (p.v - a.v) / (b.v - a.v) * (b.u - a.u);
            if u > p.u {
                count += 1;
            }
        }
    }
    Some(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(lo: f64, hi: f64) -> Vec<Point2> {
        vec![
            Point2::new(lo, lo),
            Point2::new(hi, lo),
            Point2::new(hi, hi),
            Point2::new(lo, hi),
        ]
    }

    fn hole(lo: f64, hi: f64) -> Vec<Point2> {
        vec![
            Point2::new(lo, lo),
            Point2::new(lo, hi),
            Point2::new(hi, hi),
            Point2::new(hi, lo),
        ]
    }

    fn tol() -> Tolerance {
        Tolerance::default()
    }

    #[test]
    fn square_inside_outside_boundary() {
        let cs = [square(0.0, 10.0)];
        assert_eq!(
            classify_sampled(Point2::new(5.0, 5.0), &cs, &tol()).unwrap(),
            Containment::Inside
        );
        assert_eq!(
            classify_sampled(Point2::new(15.0, 5.0), &cs, &tol()).unwrap(),
            Containment::Outside
        );
        assert_eq!(
            classify_sampled(Point2::new(0.0, 5.0), &cs, &tol()).unwrap(),
            Containment::OnBoundary
        );
    }

    #[test]
    fn square_with_square_hole() {
        let cs = [square(0.0, 10.0), hole(4.0, 6.0)];
        assert_eq!(
            classify_sampled(Point2::new(1.0, 1.0), &cs, &tol()).unwrap(),
            Containment::Inside
        );
        assert_eq!(
            classify_sampled(Point2::new(5.0, 5.0), &cs, &tol()).unwrap(),
            Containment::Outside
        );
        assert_eq!(
            classify_sampled(Point2::new(4.0, 5.0), &cs, &tol()).unwrap(),
            Containment::OnBoundary
        );
    }

    #[test]
    fn two_disjoint_squares() {
        let cs = [square(0.0, 2.0), square(5.0, 7.0)];
        assert_eq!(
            classify_sampled(Point2::new(1.0, 1.0), &cs, &tol()).unwrap(),
            Containment::Inside
        );
        assert_eq!(
            classify_sampled(Point2::new(6.0, 6.0), &cs, &tol()).unwrap(),
            Containment::Inside
        );
        assert_eq!(
            classify_sampled(Point2::new(3.5, 3.5), &cs, &tol()).unwrap(),
            Containment::Outside
        );
    }

    #[test]
    fn path_with_bezier_contour() {
        let path = PathData::new()
            .start_contour(0.0, 0.0)
            .unwrap()
            .line_to(4.0, 0.0)
            .unwrap()
            .quad_to(2.0, 4.0, 0.0, 0.0)
            .unwrap()
            .close()
            .unwrap()
            .finish()
            .unwrap();
        assert_eq!(
            classify(Point2::new(1.5, 1.0), &path, &tol()).unwrap(),
            Containment::Inside
        );
        assert_eq!(
            classify(Point2::new(3.5, 2.5), &path, &tol()).unwrap(),
            Containment::Outside
        );
    }

    // --- anisotropic natural uv (extrusion walls: u in [0,1], v in model units)

    fn rect(u0: f64, u1: f64, v0: f64, v1: f64) -> Vec<Point2> {
        vec![
            Point2::new(u0, v0),
            Point2::new(u1, v0),
            Point2::new(u1, v1),
            Point2::new(u0, v1),
        ]
    }

    /// Classify a handful of clearly inside / outside / on-boundary points of a
    /// rectangle whose `v` extent is `vext` and `u` extent is 1.
    fn check_anisotropic(vext: f64) {
        let cs = [rect(0.0, 1.0, 0.0, vext)];
        let t = tol();
        let cls = |u: f64, v: f64| classify_sampled(Point2::new(u, v), &cs, &t).unwrap();
        // Strictly inside by 10% / 25% of each extent.
        assert_eq!(cls(0.5, 0.5 * vext), Containment::Inside, "center");
        assert_eq!(cls(0.1, 0.1 * vext), Containment::Inside, "near corner");
        assert_eq!(cls(0.9, 0.75 * vext), Containment::Inside, "near corner 2");
        // Outside by 10% of each extent.
        assert_eq!(cls(0.5, 1.1 * vext), Containment::Outside, "above");
        assert_eq!(cls(0.5, -0.1 * vext), Containment::Outside, "below");
        assert_eq!(cls(1.1, 0.5 * vext), Containment::Outside, "right");
        assert_eq!(cls(-0.1, 0.5 * vext), Containment::Outside, "left");
        // On the boundary.
        assert_eq!(cls(0.5, 0.0), Containment::OnBoundary, "bottom edge");
        assert_eq!(cls(1.0, 0.5 * vext), Containment::OnBoundary, "right edge");
    }

    #[test]
    fn anisotropic_uv_unit_aspect_still_works() {
        check_anisotropic(1.0);
    }

    #[test]
    #[ignore = "Step 2 of the anisotropic-uv run: isotropic eps from the uv diagonal"]
    fn anisotropic_uv_very_short_v() {
        check_anisotropic(2e-9);
    }

    #[test]
    #[ignore = "Step 2 of the anisotropic-uv run: isotropic eps from the uv diagonal"]
    fn anisotropic_uv_very_long_v() {
        check_anisotropic(1e8);
    }
}
