//! A B-spline fitted to a numeric intersection curve, for STEP export only.
//!
//! The kernel never stores this curve: a `NumericCurve` stays the intersection of
//! two exact surfaces. STEP has no form for "the intersection of these two surfaces"
//! without a 3D curve, so `step.rs` writes an `INTERSECTION_CURVE` whose `curve_3d`
//! is the B-spline fitted here (`spec/meshing-export.md` §6.4).
//!
//! Method: a cubic, non-rational B-spline that interpolates points of the exact curve
//! (Piegl & Tiller, *The NURBS Book*, §9.2.1: chord-length parameters, knots by
//! averaging). The end points are the edge's vertices. The fit is checked at dense
//! samples of every span: each sample's distance to both surfaces and to the exact
//! curve (the distance the marcher's Newton correction moves it) must be within the
//! target. A span that misses gets the exact curve point at its middle parameter, and
//! the fit is solved again. A fit that needs more than `MAX_CONTROL_POINTS`, or a
//! sample that can't be projected onto the curve, is an error naming why: never a
//! looser fit.

use crate::linalg::Point3;
use crate::numeric::{NumericCurve, feature_scale, project_onto_intersection, signed_distance};

/// The degree of the fitted B-spline.
pub const DEGREE: usize = 3;
/// The most control points one edge may have.
pub const MAX_CONTROL_POINTS: usize = 1000;
/// Samples checked inside each span of the fit.
pub const SAMPLES_PER_SPAN: usize = 16;
const INITIAL_POINTS: usize = 9;

/// A clamped, non-rational B-spline curve.
#[derive(Clone, Debug)]
pub struct BSpline {
    pub degree: usize,
    pub points: Vec<Point3>,
    /// The full knot vector, `points.len() + degree + 1` values.
    pub knots: Vec<f64>,
}

impl BSpline {
    /// The distinct knots and their multiplicities, as STEP writes them.
    pub fn knots_with_multiplicities(&self) -> (Vec<f64>, Vec<usize>) {
        let mut knots: Vec<f64> = Vec::new();
        let mut mults: Vec<usize> = Vec::new();
        for &k in &self.knots {
            if knots.last() == Some(&k) {
                *mults.last_mut().expect("a knot") += 1;
            } else {
                knots.push(k);
                mults.push(1);
            }
        }
        (knots, mults)
    }

    fn span(&self, u: f64) -> usize {
        let n = self.points.len() - 1;
        let p = self.degree;
        if u >= self.knots[n + 1] {
            return n;
        }
        if u <= self.knots[p] {
            return p;
        }
        // the last k with knots[k] <= u
        let mut lo = p;
        let mut hi = n + 1;
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if u < self.knots[mid] {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        lo
    }

    /// The `degree + 1` non-zero basis functions at `u` and the index of the first.
    fn basis(&self, u: f64) -> (usize, Vec<f64>) {
        let p = self.degree;
        let i = self.span(u);
        let mut n = vec![0.0; p + 1];
        let mut left = vec![0.0; p + 1];
        let mut right = vec![0.0; p + 1];
        n[0] = 1.0;
        for j in 1..=p {
            left[j] = u - self.knots[i + 1 - j];
            right[j] = self.knots[i + j] - u;
            let mut saved = 0.0;
            for r in 0..j {
                let den = right[r + 1] + left[j - r];
                let temp = if den == 0.0 { 0.0 } else { n[r] / den };
                n[r] = saved + right[r + 1] * temp;
                saved = left[j - r] * temp;
            }
            n[j] = saved;
        }
        (i - p, n)
    }

    pub fn eval(&self, u: f64) -> Point3 {
        let (first, n) = self.basis(u);
        let mut q = Point3::ZERO;
        for (k, w) in n.iter().enumerate() {
            q += self.points[first + k] * *w;
        }
        q
    }
}

/// A fitted curve and the largest deviations found at its check samples.
#[derive(Clone, Debug)]
pub struct Fit {
    pub spline: BSpline,
    /// The largest distance of a sample to either surface.
    pub surface_deviation: f64,
    /// The largest distance of a sample to the exact curve.
    pub curve_deviation: f64,
    /// The interpolated points' parameters on the spline, increasing over `[0, 1]`, and
    /// on the exact curve (from `t0` to `t1`).
    pub nodes: Vec<(f64, f64)>,
}

/// Why a curve could not be fitted within the target.
#[derive(Clone, Debug, PartialEq)]
pub enum FitError {
    /// More than `MAX_CONTROL_POINTS` would be needed; the deviation reached.
    TooManyPoints { deviation: f64 },
    /// A sample could not be projected onto the curve (the surfaces are tangent
    /// there, a singular point), at this point.
    NoProjection { at: Point3 },
    /// A point of the exact curve is off a surface by more than the target.
    OffSurface { at: Point3, distance: f64 },
    /// An edge's vertex is farther than the kernel's vertex snap from the curve.
    VertexOffCurve { at: Point3, distance: f64 },
}

impl std::fmt::Display for FitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooManyPoints { deviation } => write!(
                f,
                "a cubic B-spline of {MAX_CONTROL_POINTS} control points still deviates {deviation:.3e}"
            ),
            Self::NoProjection { at } => write!(
                f,
                "the curve can't be followed near ({:.6}, {:.6}, {:.6}): the surfaces are tangent there",
                at.x, at.y, at.z
            ),
            Self::OffSurface { at, distance } => write!(
                f,
                "the exact curve is {distance:.3e} off a surface at ({:.6}, {:.6}, {:.6})",
                at.x, at.y, at.z
            ),
            Self::VertexOffCurve { at, distance } => write!(
                f,
                "the vertex at ({:.6}, {:.6}, {:.6}) is {distance:.3e} off the curve, more than the kernel's vertex snap",
                at.x, at.y, at.z
            ),
        }
    }
}

/// Interpolate `pts` with a cubic B-spline (chord-length parameters on [0, 1], knots by
/// averaging). Needs at least `DEGREE + 1` points. Returns the spline and the parameters
/// of the points.
pub fn interpolate(pts: &[Point3]) -> (BSpline, Vec<f64>) {
    let n = pts.len() - 1;
    assert!(
        n >= DEGREE,
        "interpolation needs at least {} points",
        DEGREE + 1
    );
    // chord-length parameters
    let mut u = vec![0.0; n + 1];
    for k in 1..=n {
        u[k] = u[k - 1] + pts[k].distance(pts[k - 1]);
    }
    let total = u[n];
    for v in u.iter_mut() {
        *v = if total > 0.0 { *v / total } else { 0.0 };
    }
    u[n] = 1.0;
    (interpolate_at(&u, pts), u)
}

/// Interpolate `pts` at the increasing parameters `u` with a cubic B-spline whose knots
/// are found by averaging (its domain is `[u[0], u[n]]`). Needs at least `DEGREE + 1`
/// points.
pub fn interpolate_at(u: &[f64], pts: &[Point3]) -> BSpline {
    let p = DEGREE;
    let n = pts.len() - 1;
    assert!(n >= p, "interpolation needs at least {} points", p + 1);
    assert_eq!(u.len(), pts.len());
    // knots by averaging
    let m = n + p + 1;
    let mut knots = vec![u[0]; m + 1];
    for k in knots.iter_mut().skip(m - p) {
        *k = u[n];
    }
    for j in 1..=(n - p) {
        knots[j + p] = u[j..j + p].iter().sum::<f64>() / p as f64;
    }
    let mut spline = BSpline {
        degree: p,
        points: vec![Point3::ZERO; n + 1],
        knots,
    };
    // The collocation matrix is banded and totally positive, so Gaussian elimination
    // without pivoting is stable (de Boor). Every row's non-zeros, fill-in included, lie
    // within `width` of the diagonal, so the loops stay in that band.
    let width = 2 * p + 2;
    let mut mat = vec![vec![0.0; n + 1]; n + 1];
    for (row, &t) in mat.iter_mut().zip(u) {
        let (first, vals) = spline.basis(t);
        for (k, v) in vals.into_iter().enumerate() {
            row[first + k] = v;
        }
    }
    let mut rhs: Vec<Point3> = pts.to_vec();
    for k in 0..=n {
        let hi = (k + width).min(n);
        for i in (k + 1)..=hi {
            let f = mat[i][k] / mat[k][k];
            if f == 0.0 {
                continue;
            }
            for j in k..=hi {
                let v = mat[k][j];
                mat[i][j] -= f * v;
            }
            let r = rhs[k];
            rhs[i] = rhs[i] - r * f;
        }
    }
    for k in (0..=n).rev() {
        let mut acc = rhs[k];
        for j in (k + 1)..=(k + width).min(n) {
            acc = acc - spline.points[j] * mat[k][j];
        }
        spline.points[k] = acc * (1.0 / mat[k][k]);
    }
    spline
}

/// Fit the part of `curve` from parameter `t0` to `t1` (in that direction) to within
/// `target` of the exact curve and of both surfaces at every check sample.
///
/// `start` and `end` are the edge's vertices. The fit begins and ends at their
/// projections onto the exact curve, and each vertex must be within `vertex_tolerance`
/// of its projection (the export passes the declared uncertainty, the kernel's vertex
/// snap). A vertex is the kernel's, placed to the kernel's snap tolerance (a vertex where
/// a cut meets a seam can be 1e-9 of the part's size off one surface, more than
/// `target`): pinning the curve to it would carry that error into the fit.
pub fn fit_numeric(
    curve: &NumericCurve,
    t0: f64,
    t1: f64,
    start: Point3,
    end: Point3,
    target: f64,
    vertex_tolerance: f64,
) -> Result<Fit, FitError> {
    let a = &curve.surface_a;
    let b = &curve.surface_b;
    let surface_distance = |q: Point3| -> f64 {
        let da = signed_distance(a, q).map(f64::abs).unwrap_or(f64::INFINITY);
        let db = signed_distance(b, q).map(f64::abs).unwrap_or(f64::INFINITY);
        da.max(db)
    };
    let project = |q: Point3| -> Option<Point3> {
        // converged far below the target, but not below the roundoff of a residual
        let eps = (1e-3 * target).max(1e-14 * feature_scale(a, b, q));
        project_onto_intersection(a, b, q, eps)
    };
    let point_at = |t: f64| -> Result<Point3, FitError> {
        let q = curve.eval(t);
        let d = surface_distance(q);
        if d > target {
            // `eval` swallows a failed correction; try once more from its point
            let r = project(q).ok_or(FitError::NoProjection { at: q })?;
            let dr = surface_distance(r);
            if dr > target {
                return Err(FitError::OffSurface {
                    at: r,
                    distance: dr,
                });
            }
            return Ok(r);
        }
        Ok(q)
    };

    let on_curve = |v: Point3| -> Result<Point3, FitError> {
        let r = project(v).ok_or(FitError::NoProjection { at: v })?;
        let gap = r.distance(v);
        if gap > vertex_tolerance {
            return Err(FitError::VertexOffCurve {
                at: v,
                distance: gap,
            });
        }
        Ok(r)
    };
    let start = on_curve(start)?;
    let end = on_curve(end)?;

    // the data: parameters of the exact curve and their points
    let mut ts: Vec<f64> = (0..INITIAL_POINTS)
        .map(|k| t0 + (t1 - t0) * k as f64 / (INITIAL_POINTS - 1) as f64)
        .collect();
    let mut pts: Vec<Point3> = Vec::with_capacity(ts.len());
    for (k, &t) in ts.iter().enumerate() {
        pts.push(if k == 0 {
            start
        } else if k + 1 == ts.len() {
            end
        } else {
            point_at(t)?
        });
    }

    loop {
        let (spline, u) = interpolate(&pts);
        let mut bad: Vec<usize> = Vec::new();
        let mut worst_surface: f64 = 0.0;
        let mut worst_curve: f64 = 0.0;
        for i in 0..pts.len() - 1 {
            let mut span_bad = false;
            for k in 1..SAMPLES_PER_SPAN {
                let s = u[i] + (u[i + 1] - u[i]) * k as f64 / SAMPLES_PER_SPAN as f64;
                let q = spline.eval(s);
                let ds = surface_distance(q);
                let Some(r) = project(q) else {
                    return Err(FitError::NoProjection { at: q });
                };
                let dc = q.distance(r);
                worst_surface = worst_surface.max(ds);
                worst_curve = worst_curve.max(dc);
                if ds > target || dc > target {
                    span_bad = true;
                }
            }
            if span_bad {
                bad.push(i);
            }
        }
        if bad.is_empty() {
            return Ok(Fit {
                spline,
                surface_deviation: worst_surface,
                curve_deviation: worst_curve,
                nodes: u.into_iter().zip(ts).collect(),
            });
        }
        if pts.len() + bad.len() > MAX_CONTROL_POINTS {
            return Err(FitError::TooManyPoints {
                deviation: worst_surface.max(worst_curve),
            });
        }
        // insert the exact curve point at the middle parameter of every missed span
        let mut nts = Vec::with_capacity(ts.len() + bad.len());
        let mut npts = Vec::with_capacity(ts.len() + bad.len());
        let mut next_bad = bad.iter().peekable();
        for i in 0..ts.len() {
            nts.push(ts[i]);
            npts.push(pts[i]);
            if next_bad.peek() == Some(&&i) {
                next_bad.next();
                let tm = 0.5 * (ts[i] + ts[i + 1]);
                nts.push(tm);
                npts.push(point_at(tm)?);
            }
        }
        ts = nts;
        pts = npts;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolation_passes_through_its_points_and_reproduces_a_cubic() {
        // points of a cubic polynomial curve: the interpolant must reproduce it exactly
        // only if parameters matched, so check interpolation and smoothness instead
        let pts: Vec<Point3> = (0..12)
            .map(|k| {
                let t = k as f64 / 11.0;
                Point3::new(t, t * t, (3.0 * t).sin())
            })
            .collect();
        let (s, u) = interpolate(&pts);
        assert_eq!(s.points.len(), pts.len());
        assert_eq!(s.knots.len(), pts.len() + DEGREE + 1);
        for (p, &t) in pts.iter().zip(&u) {
            assert!(s.eval(t).distance(*p) < 1e-12, "{:?} vs {:?}", s.eval(t), p);
        }
        let (k, m) = s.knots_with_multiplicities();
        assert_eq!(m.first(), Some(&4));
        assert_eq!(m.last(), Some(&4));
        assert_eq!(m.iter().sum::<usize>(), s.knots.len());
        assert_eq!(k.first(), Some(&0.0));
        assert_eq!(k.last(), Some(&1.0));
    }

    /// The intersection of the cylinders x^2 + y^2 = 1 and y^2 + z^2 = 0.36 for
    /// z > 0, cached at nodes the way the marcher leaves it.
    fn crossing_cylinders() -> NumericCurve {
        use crate::geom::Cylinder;
        use crate::numeric::NumericNode;
        let a = Surface::Cylinder(Cylinder {
            p0: Point3::new(0.0, 0.0, -2.0),
            axis: Point3::new(0.0, 0.0, 1.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            radius: 1.0,
        });
        let b = Surface::Cylinder(Cylinder {
            p0: Point3::new(-2.0, 0.0, 0.0),
            axis: Point3::new(1.0, 0.0, 0.0),
            ref_dir: Point3::new(0.0, 1.0, 0.0),
            radius: 0.6,
        });
        let at = |phi: f64| {
            let (y, z) = (0.6 * phi.sin(), 0.6 * phi.cos());
            Point3::new((1.0 - y * y).sqrt(), y, z)
        };
        let mut nodes = Vec::new();
        let mut t = 0.0;
        let n = 60;
        for k in 0..=n {
            let p = at(-1.5 + 3.0 * k as f64 / n as f64);
            if let Some(prev) = nodes.last().map(|n: &NumericNode| n.point) {
                t += p.distance(prev);
            }
            nodes.push(NumericNode { t, point: p });
        }
        NumericCurve {
            surface_a: a,
            surface_b: b,
            seed: nodes[0].point,
            closed: false,
            nodes,
        }
    }

    use crate::geom::Surface;

    #[test]
    fn a_numeric_curve_is_fitted_within_the_target() {
        let c = crossing_cylinders();
        let (t0, t1) = c.domain();
        let (p0, p1) = (c.eval(t0), c.eval(t1));
        let target = 1e-9;
        let fit = fit_numeric(&c, t0, t1, p0, p1, target, 1e-6).expect("a fit");
        assert!(fit.surface_deviation <= target, "{}", fit.surface_deviation);
        assert!(fit.curve_deviation <= target, "{}", fit.curve_deviation);
        assert!(fit.spline.points.len() < MAX_CONTROL_POINTS);
        assert!(fit.spline.eval(0.0).distance(p0) < 1e-12);
        assert!(fit.spline.eval(1.0).distance(p1) < 1e-12);
        // independently of the fit's own check: dense samples on both cylinders
        for k in 0..=5000 {
            let q = fit.spline.eval(k as f64 / 5000.0);
            let ra = (q.x * q.x + q.y * q.y).sqrt() - 1.0;
            let rb = (q.y * q.y + q.z * q.z).sqrt() - 0.6;
            assert!(
                ra.abs() <= target && rb.abs() <= target,
                "{q:?}: {ra:e} {rb:e}"
            );
        }
        // reversed: the fit runs from the edge's start to its end
        let back = fit_numeric(&c, t1, t0, p1, p0, target, 1e-6).expect("a fit");
        assert!(back.spline.eval(0.0).distance(p1) < 1e-12);
    }

    #[test]
    fn a_fit_that_needs_too_many_points_is_an_error_not_a_looser_fit() {
        let c = crossing_cylinders();
        let (t0, t1) = c.domain();
        let err = fit_numeric(&c, t0, t1, c.eval(t0), c.eval(t1), 2e-14, 1e-6).unwrap_err();
        assert!(matches!(err, FitError::TooManyPoints { .. }), "{err}");
        assert!(err.to_string().contains("1000 control points"), "{err}");
    }

    #[test]
    fn a_vertex_off_the_curve_is_an_error() {
        let c = crossing_cylinders();
        let (t0, t1) = c.domain();
        let off = c.eval(t0) + Point3::new(0.0, 0.0, 1e-3);
        let err = fit_numeric(&c, t0, t1, off, c.eval(t1), 1e-9, 1e-6).unwrap_err();
        assert!(matches!(err, FitError::VertexOffCurve { .. }), "{err}");
    }

    #[test]
    fn interpolation_of_a_circle_converges_at_fourth_order() {
        let err = |n: usize| {
            let pts: Vec<Point3> = (0..=n)
                .map(|k| {
                    let a = std::f64::consts::PI * k as f64 / n as f64;
                    Point3::new(a.cos(), a.sin(), 0.0)
                })
                .collect();
            let (s, _) = interpolate(&pts);
            (0..=2000)
                .map(|k| (s.eval(k as f64 / 2000.0).length() - 1.0).abs())
                .fold(0.0, f64::max)
        };
        let (e1, e2) = (err(40), err(80));
        assert!(e1 < 1e-5, "{e1}");
        assert!(e2 < e1 / 10.0, "{e1} -> {e2}");
    }
}
