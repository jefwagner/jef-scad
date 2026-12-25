//! Crossings of 2D cross-sections of ruled walls.
//!
//! Two ruled surfaces with a common (parallel) ruling direction — extrusion
//! walls of any profile, cylinders, and planes containing that direction —
//! meet only in rulings: straight lines along the direction, one through each
//! transversal crossing of their cross-sections in a plane perpendicular to
//! it. This module finds those crossings in 2D. The boolean lifts each one to
//! a ruling and clips it to both faces (`boolean::parallel_ruled_cuts`).
//!
//! A cross-section is an infinite line (a plane), a conic given by conjugate
//! semi-diameters (a cylinder, or an extrusion of a circular or elliptical arc,
//! taken whole: the face clip keeps the part on the face), or a Bézier curve of
//! degree 1–3 (an extrusion of a line, quadratic or cubic profile segment). The
//! projection along the direction is affine, so a Bézier stays a Bézier of the
//! same degree and a conic stays a conic.
//!
//! Method: when either section has an implicit form (line, conic), the other
//! is sampled along its parameter and the sign changes of the implicit
//! function are bisected, as `parallel_wall_rulings` does for two conics. Two
//! Béziers are intersected by convex-hull subdivision and Newton refinement.
//! A tangent contact (an even-order root) is not a crossing: the walls touch
//! along a ruling, which is not a cut. Sections that overlap along a stretch
//! (coincident walls) are reported as an error rather than guessed at.

use crate::linalg::Point2;

/// A 2D cross-section of a ruled wall.
#[derive(Clone, Debug, PartialEq)]
pub enum Section {
    /// The infinite line `p + s·d`.
    Line { p: Point2, d: Point2 },
    /// The whole conic `c + a·cos θ + b·sin θ` (`a`, `b` conjugate
    /// semi-diameters, not necessarily orthogonal).
    Conic { c: Point2, a: Point2, b: Point2 },
    /// A Bézier curve on `s ∈ [0, 1]` with 2–4 control points.
    Bezier(Vec<Point2>),
}

/// The sections overlap along a stretch: coincident walls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overlap;

/// Samples per section for the implicit sign scan. A Bézier glyph segment
/// turns through well under a half-turn, a conic through a full turn.
const BEZIER_SAMPLES: usize = 256;
const CONIC_SAMPLES: usize = 720;

impl Section {
    fn implicit(&self) -> Option<Box<dyn Fn(Point2) -> f64 + '_>> {
        match self {
            Section::Line { p, d } => {
                let n = d.normalize()?;
                let p = *p;
                Some(Box::new(move |q: Point2| n.cross(q - p)))
            }
            Section::Conic { c, a, b } => {
                // q - c = a cos θ + b sin θ  =>  (cos θ, sin θ) = M⁻¹ (q - c).
                let det = a.cross(*b);
                if det == 0.0 {
                    return None;
                }
                let (c, a, b) = (*c, *a, *b);
                Some(Box::new(move |q: Point2| {
                    let r = q - c;
                    let x = r.cross(b) / det;
                    let y = a.cross(r) / det;
                    x * x + y * y - 1.0
                }))
            }
            Section::Bezier(_) => None,
        }
    }

    /// Parameter domain and sample count, for a section that can be sampled.
    fn sampling(&self) -> Option<(f64, f64, usize)> {
        match self {
            Section::Line { .. } => None,
            Section::Conic { .. } => Some((0.0, std::f64::consts::TAU, CONIC_SAMPLES)),
            Section::Bezier(_) => Some((0.0, 1.0, BEZIER_SAMPLES)),
        }
    }

    /// Point at parameter `t`.
    pub fn eval(&self, t: f64) -> Point2 {
        match self {
            Section::Line { p, d } => *p + *d * t,
            Section::Conic { c, a, b } => *c + *a * t.cos() + *b * t.sin(),
            Section::Bezier(cp) => de_casteljau(cp, t),
        }
    }

    /// Tangent at parameter `t`.
    pub fn tangent(&self, t: f64) -> Point2 {
        match self {
            Section::Line { d, .. } => *d,
            Section::Conic { a, b, .. } => *b * t.cos() - *a * t.sin(),
            Section::Bezier(cp) => {
                let n = cp.len() - 1;
                let d: Vec<Point2> = cp.windows(2).map(|w| (w[1] - w[0]) * n as f64).collect();
                if d.len() == 1 {
                    d[0]
                } else {
                    de_casteljau(&d, t)
                }
            }
        }
    }

    /// A length scale of the section: its size, or 0 for a line.
    fn extent(&self) -> f64 {
        match self {
            Section::Line { .. } => 0.0,
            Section::Conic { a, b, .. } => a.length().max(b.length()),
            Section::Bezier(cp) => {
                let (lo, hi) = hull_box(cp);
                lo.distance(hi)
            }
        }
    }
}

fn de_casteljau(cp: &[Point2], t: f64) -> Point2 {
    let mut pts = cp.to_vec();
    let n = pts.len();
    for k in 1..n {
        for i in 0..n - k {
            pts[i] = pts[i].lerp(pts[i + 1], t);
        }
    }
    pts[0]
}

fn split_bezier(cp: &[Point2], t: f64) -> (Vec<Point2>, Vec<Point2>) {
    let n = cp.len();
    let mut pts = cp.to_vec();
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    left.push(pts[0]);
    right.push(pts[n - 1]);
    for k in 1..n {
        for i in 0..n - k {
            pts[i] = pts[i].lerp(pts[i + 1], t);
        }
        left.push(pts[0]);
        right.push(pts[n - 1 - k]);
    }
    right.reverse();
    (left, right)
}

fn hull_box(cp: &[Point2]) -> (Point2, Point2) {
    let mut lo = cp[0];
    let mut hi = cp[0];
    for p in &cp[1..] {
        lo = Point2::new(lo.u.min(p.u), lo.v.min(p.v));
        hi = Point2::new(hi.u.max(p.u), hi.v.max(p.v));
    }
    (lo, hi)
}

/// The transversal crossings of two sections, as points. `scale` is the
/// length scale of the scene (positions are compared relative to it).
pub fn crossings(a: &Section, b: &Section, scale: f64) -> Result<Vec<Point2>, Overlap> {
    let scale = scale
        .max(a.extent())
        .max(b.extent())
        .max(crate::tolerance::MIN_SCALE);
    match (a, b) {
        (Section::Line { p: p0, d: d0 }, Section::Line { p: p1, d: d1 }) => {
            let den = d0.cross(*d1);
            if den.abs() <= 1e-12 * d0.length() * d1.length() {
                return Ok(Vec::new());
            }
            let s = (*p1 - *p0).cross(*d1) / den;
            Ok(vec![*p0 + *d0 * s])
        }
        (Section::Bezier(ca), Section::Bezier(cb)) => bezier_bezier(ca, cb, scale),
        _ => {
            // Sample one section against the other's implicit form; a Bézier is
            // always the sampled one (it has no implicit form here).
            let scan = if let (Some(_), Some(f)) = (a.sampling(), b.implicit()) {
                implicit_scan(a, f.as_ref(), scale)
            } else if let (Some(_), Some(f)) = (b.sampling(), a.implicit()) {
                implicit_scan(b, f.as_ref(), scale)
            } else {
                return Ok(Vec::new());
            };
            // A wall lying in the other (a straight Bézier on a line, equal
            // conics) flips sign at roundoff all along: an overlap.
            if scan.len() > 8 {
                return Err(Overlap);
            }
            Ok(scan)
        }
    }
}

/// Sign changes of `f` along `sampled`, bisected. An exact zero at a sample is
/// counted once, as a crossing only if the sign differs on its two sides.
fn implicit_scan(sampled: &Section, f: &dyn Fn(Point2) -> f64, scale: f64) -> Vec<Point2> {
    let (t0, t1, n) = sampled.sampling().expect("sampled section");
    let periodic = matches!(sampled, Section::Conic { .. });
    let at = |i: usize| t0 + (t1 - t0) * i as f64 / n as f64;
    let count = if periodic { n } else { n + 1 };
    let vals: Vec<f64> = (0..count).map(|i| f(sampled.eval(at(i)))).collect();
    let sign = |v: f64| v > 0.0;
    let mut out: Vec<Point2> = Vec::new();
    for i in 0..n {
        let j = if periodic { (i + 1) % n } else { i + 1 };
        let (f0, f1) = (vals[i], vals[j]);
        if sign(f0) == sign(f1) {
            continue;
        }
        let (mut lo, mut hi) = (at(i), at(i + 1));
        for _ in 0..80 {
            let mid = 0.5 * (lo + hi);
            if sign(f(sampled.eval(mid))) == sign(f0) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let p = sampled.eval(0.5 * (lo + hi));
        if !out.iter().any(|q| q.distance(p) <= 1e-12 * scale) {
            out.push(p);
        }
    }
    out
}

/// Bézier against Bézier: subdivide while the control hulls' boxes overlap,
/// then refine each candidate with Newton on `A(s) - B(t) = 0`.
fn bezier_bezier(a: &[Point2], b: &[Point2], scale: f64) -> Result<Vec<Point2>, Overlap> {
    let tol = 1e-12 * scale;
    let mut candidates: Vec<(f64, f64)> = Vec::new();
    // (control points, parameter range) pairs.
    let mut stack = vec![(a.to_vec(), (0.0, 1.0), b.to_vec(), (0.0, 1.0), 0usize)];
    while let Some((pa, ra, pb, rb, depth)) = stack.pop() {
        let (la, ha) = hull_box(&pa);
        let (lb, hb) = hull_box(&pb);
        let margin = 1e-9 * scale;
        if la.u > hb.u + margin
            || lb.u > ha.u + margin
            || la.v > hb.v + margin
            || lb.v > ha.v + margin
        {
            continue;
        }
        let size = la.distance(ha).max(lb.distance(hb));
        if size <= 1e-7 * scale || depth >= 48 {
            candidates.push((0.5 * (ra.0 + ra.1), 0.5 * (rb.0 + rb.1)));
            if candidates.len() > 4096 {
                return Err(Overlap);
            }
            continue;
        }
        // Split the larger of the two.
        if la.distance(ha) >= lb.distance(hb) {
            let (l, r) = split_bezier(&pa, 0.5);
            let m = 0.5 * (ra.0 + ra.1);
            stack.push((l, (ra.0, m), pb.clone(), rb, depth + 1));
            stack.push((r, (m, ra.1), pb, rb, depth + 1));
        } else {
            let (l, r) = split_bezier(&pb, 0.5);
            let m = 0.5 * (rb.0 + rb.1);
            stack.push((pa.clone(), ra, l, (rb.0, m), depth + 1));
            stack.push((pa, ra, r, (m, rb.1), depth + 1));
        }
    }
    let (sa, sb) = (Section::Bezier(a.to_vec()), Section::Bezier(b.to_vec()));
    let mut roots: Vec<(f64, f64, Point2)> = Vec::new();
    for (mut s, mut t) in candidates {
        let mut converged = false;
        for _ in 0..30 {
            let r = sa.eval(s) - sb.eval(t);
            let (da, db) = (sa.tangent(s), sb.tangent(t));
            // Solve [da, -db] (ds, dt) = -r.
            let det = da.cross(-db);
            if det.abs() <= 1e-300 {
                break;
            }
            let ds = (-r).cross(-db) / det;
            let dt = da.cross(-r) / det;
            s = (s + ds).clamp(-1e-9, 1.0 + 1e-9);
            t = (t + dt).clamp(-1e-9, 1.0 + 1e-9);
            if (sa.eval(s) - sb.eval(t)).length() <= tol {
                converged = true;
                break;
            }
        }
        if !converged {
            continue;
        }
        let p = sa.eval(s);
        if roots.iter().any(|&(s0, t0, q)| {
            q.distance(p) <= 1e-9 * scale || ((s0 - s).abs() < 1e-9 && (t0 - t).abs() < 1e-9)
        }) {
            continue;
        }
        roots.push((s, t, p));
    }
    // Overlapping stretches show up as many roots spread along both curves.
    if roots.len() > 9 {
        return Err(Overlap);
    }
    let mut out = Vec::new();
    for (s, t, p) in roots {
        let (da, db) = (sa.tangent(s), sb.tangent(t));
        let (la, lb) = (da.length(), db.length());
        if la <= 0.0 || lb <= 0.0 {
            continue;
        }
        // Tangent contact: not a crossing.
        if (da.cross(db) / (la * lb)).abs() <= 1e-9 {
            continue;
        }
        out.push(p);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(u: f64, v: f64) -> Point2 {
        Point2::new(u, v)
    }

    fn sorted(mut v: Vec<Point2>) -> Vec<Point2> {
        v.sort_by(|a, b| a.u.total_cmp(&b.u).then(a.v.total_cmp(&b.v)));
        v
    }

    #[test]
    fn line_against_parabola_has_two_exact_crossings() {
        // y = 4 s (1 - s) * 1 over x = 2s: the parabola y = x (2 - x), from
        // control points (0,0), (1,2), (2,0). Against y = 0.75: x = 0.5, 1.5.
        let quad = Section::Bezier(vec![p(0.0, 0.0), p(1.0, 2.0), p(2.0, 0.0)]);
        let line = Section::Line {
            p: p(-5.0, 0.75),
            d: p(1.0, 0.0),
        };
        for (a, b) in [(&quad, &line), (&line, &quad)] {
            let x = sorted(crossings(a, b, 2.0).unwrap());
            assert_eq!(x.len(), 2);
            assert!(x[0].distance(p(0.5, 0.75)) < 1e-12, "{x:?}");
            assert!(x[1].distance(p(1.5, 0.75)) < 1e-12, "{x:?}");
        }
        // Tangent at the apex (y = 1): contact, no crossing.
        let top = Section::Line {
            p: p(0.0, 1.0),
            d: p(1.0, 0.0),
        };
        assert!(crossings(&quad, &top, 2.0).unwrap().is_empty());
        // Clear of it: none.
        let above = Section::Line {
            p: p(0.0, 1.5),
            d: p(1.0, 0.0),
        };
        assert!(crossings(&quad, &above, 2.0).unwrap().is_empty());
    }

    #[test]
    fn two_quadratics_cross_where_their_parabolas_do() {
        // y = x(2 - x) and its mirror y = 1.5 - x(2 - x)... crossing where
        // x(2 - x) = 0.75: x = 0.5, 1.5.
        let a = Section::Bezier(vec![p(0.0, 0.0), p(1.0, 2.0), p(2.0, 0.0)]);
        let b = Section::Bezier(vec![p(0.0, 1.5), p(1.0, -0.5), p(2.0, 1.5)]);
        let x = sorted(crossings(&a, &b, 2.0).unwrap());
        assert_eq!(x.len(), 2, "{x:?}");
        assert!(x[0].distance(p(0.5, 0.75)) < 1e-12, "{x:?}");
        assert!(x[1].distance(p(1.5, 0.75)) < 1e-12, "{x:?}");
        // Shifted apart: no crossing.
        let c = Section::Bezier(vec![p(0.0, 3.5), p(1.0, 1.5), p(2.0, 3.5)]);
        assert!(crossings(&a, &c, 2.0).unwrap().is_empty());
    }

    #[test]
    fn cubic_against_circle_and_line() {
        // A cubic through the unit circle: x from -2 to 2, y = 0 (straight but
        // with uneven control spacing), crosses at (±1, 0).
        let cubic = Section::Bezier(vec![p(-2.0, 0.0), p(-1.5, 0.0), p(0.5, 0.0), p(2.0, 0.0)]);
        let circle = Section::Conic {
            c: p(0.0, 0.0),
            a: p(1.0, 0.0),
            b: p(0.0, 1.0),
        };
        for (a, b) in [(&cubic, &circle), (&circle, &cubic)] {
            let x = sorted(crossings(a, b, 4.0).unwrap());
            assert_eq!(x.len(), 2, "{x:?}");
            assert!(x[0].distance(p(-1.0, 0.0)) < 1e-12);
            assert!(x[1].distance(p(1.0, 0.0)) < 1e-12);
        }
    }

    #[test]
    fn crossings_are_scale_invariant() {
        for k in [1e-3, 1.0, 1e3] {
            let a = Section::Bezier(vec![p(0.0, 0.0), p(k, 2.0 * k), p(2.0 * k, 0.0)]);
            let b = Section::Bezier(vec![p(0.0, 1.5 * k), p(k, -0.5 * k), p(2.0 * k, 1.5 * k)]);
            let x = sorted(crossings(&a, &b, 2.0 * k).unwrap());
            assert_eq!(x.len(), 2, "{k}: {x:?}");
            assert!(x[0].distance(p(0.5 * k, 0.75 * k)) < 1e-12 * k);
            let l = Section::Line {
                p: p(0.0, 0.75 * k),
                d: p(1.0, 0.0),
            };
            assert_eq!(crossings(&a, &l, 2.0 * k).unwrap().len(), 2, "{k}");
        }
    }

    #[test]
    fn identical_curves_are_an_overlap() {
        let a = Section::Bezier(vec![p(0.0, 0.0), p(1.0, 2.0), p(2.0, 0.0)]);
        assert_eq!(crossings(&a, &a.clone(), 2.0), Err(Overlap));
    }

    #[test]
    fn split_reproduces_the_curve() {
        let cp = vec![p(0.0, 0.0), p(1.0, 3.0), p(2.0, -1.0), p(4.0, 1.0)];
        let (l, r) = split_bezier(&cp, 0.3);
        for i in 0..=10 {
            let t = i as f64 / 10.0;
            assert!(de_casteljau(&l, t).distance(de_casteljau(&cp, 0.3 * t)) < 1e-14);
            assert!(de_casteljau(&r, t).distance(de_casteljau(&cp, 0.3 + 0.7 * t)) < 1e-14);
        }
    }
}
