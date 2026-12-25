//! Analytic curves and surfaces.
//!
//! Parameterizations and domains follow `spec/geometry.md`. Curves are
//! parameterized on their natural domain; an `Edge` stores a sub-range.

use crate::error::{JefScadError, Result, unsupported};
use crate::linalg::{Aabb, Mat4, Point2, Point3};
use crate::numeric::NumericCurve;
use std::sync::Arc;

// ---------------------------------------------------------------------------
// 2D curves
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line2 {
    pub p0: Point2,
    pub p1: Point2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc2 {
    pub center: Point2,
    pub radius: f64,
    pub t0: f64,
    pub t1: f64,
}

/// An elliptical arc, `center + R(rot) (rx cos t, ry sin t)` for `t` in `[t0, t1]`
/// (eccentric anomaly; `t1 < t0` sweeps clockwise). `rx == ry` is a circle but
/// circles are `Arc2`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ellipse2 {
    pub center: Point2,
    pub rx: f64,
    pub ry: f64,
    /// Direction of the `rx` semi-axis, radians from +u.
    pub rot: f64,
    pub t0: f64,
    pub t1: f64,
}

impl Ellipse2 {
    /// Unit vectors along the two semi-axes.
    pub fn axes(&self) -> (Point2, Point2) {
        let (s, c) = self.rot.sin_cos();
        (Point2::new(c, s), Point2::new(-s, c))
    }

    /// The ellipse `center + a cos t + b sin t` (conjugate semi-diameters `a`, `b`)
    /// over `[t0, t1]`, in principal-axis form: the parameter is shifted so that the
    /// two vectors are orthogonal. Needs `a` and `b` linearly independent.
    pub fn from_conjugate(center: Point2, a: Point2, b: Point2, t0: f64, t1: f64) -> Option<Self> {
        let (aa, bb, ab) = (a.dot(a), b.dot(b), a.dot(b));
        let phi = 0.5 * (-2.0 * ab).atan2(bb - aa);
        let (sp, cp) = phi.sin_cos();
        let a2 = a * cp + b * sp;
        let b2 = a * (-sp) + b * cp;
        let (rx, ry) = (a2.length(), b2.length());
        if !(rx > 0.0 && ry > 0.0) {
            return None;
        }
        // t = tau + phi
        Some(Self {
            center,
            rx,
            ry,
            rot: a2.v.atan2(a2.u),
            t0: t0 - phi,
            t1: t1 - phi,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuadBezier2 {
    pub p0: Point2,
    pub p1: Point2,
    pub p2: Point2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier2 {
    pub p0: Point2,
    pub p1: Point2,
    pub p2: Point2,
    pub p3: Point2,
}

/// Authored profile curves. These are the only kinds an extrusion profile can
/// contain, and they stay `Copy` so `Surface` remains a small value type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Profile2 {
    Line(Line2),
    Arc(Arc2),
    Ellipse(Ellipse2),
    Quad(QuadBezier2),
    Cubic(CubicBezier2),
}

impl Profile2 {
    pub fn from_curve2(curve: &Curve2) -> Option<Self> {
        Some(match curve {
            Curve2::Line(l) => Self::Line(*l),
            Curve2::Arc(a) => Self::Arc(*a),
            Curve2::Ellipse(e) => Self::Ellipse(*e),
            Curve2::Quad(q) => Self::Quad(*q),
            Curve2::Cubic(c) => Self::Cubic(*c),
            Curve2::Ssi(_) | Curve2::Numeric(_) => return None,
        })
    }

    pub fn as_curve2(&self) -> Curve2 {
        match *self {
            Self::Line(l) => Curve2::Line(l),
            Self::Arc(a) => Curve2::Arc(a),
            Self::Ellipse(e) => Curve2::Ellipse(e),
            Self::Quad(q) => Curve2::Quad(q),
            Self::Cubic(c) => Curve2::Cubic(c),
        }
    }

    pub fn domain(&self) -> (f64, f64) {
        self.as_curve2().domain()
    }

    pub fn eval(&self, t: f64) -> Point2 {
        self.as_curve2().eval(t)
    }

    pub fn dt(&self, t: f64) -> Point2 {
        self.as_curve2().dt(t)
    }

    pub fn closest_point(&self, p: Point2) -> (f64, f64) {
        self.as_curve2().closest_point(p)
    }

    pub fn bbox(&self) -> (Point2, Point2) {
        self.as_curve2().bbox()
    }

    /// The second derivative, for the polynomial and conic kinds.
    fn d2t(&self, t: f64) -> Point2 {
        match *self {
            Self::Line(_) => Point2::new(0.0, 0.0),
            Self::Arc(a) => {
                let (s, c) = t.sin_cos();
                Point2::new(-a.radius * c, -a.radius * s)
            }
            Self::Ellipse(e) => (self.eval(t) - e.center) * -1.0,
            Self::Quad(q) => (q.p0 - q.p1 * 2.0 + q.p2) * 2.0,
            Self::Cubic(c) => {
                let mt = 1.0 - t;
                (c.p2 - c.p1 * 2.0 + c.p0) * (6.0 * mt) + (c.p3 - c.p2 * 2.0 + c.p1) * (6.0 * t)
            }
        }
    }

    /// The point of the profile's *unbounded* curve closest to `q`: the whole
    /// line, circle or ellipse, and a Bézier's polynomial continued past its
    /// ends (searched over `[-1, 2]`). A curved extrusion wall is the sweep of
    /// that curve, so this is the wall's closest point in its cross-section.
    ///
    /// Returns `(t, foot, n, d)`: the parameter (an angle within pi of the
    /// middle of the profile's range for a conic), the foot point, the unit
    /// normal `(t'.v, -t'.u) / |t'|` (outward for a counter-clockwise circle),
    /// and the signed distance `(q - foot) . n`. `None` only where the normal
    /// is undefined (the centre of a circle, a cusp).
    pub fn closest_unbounded(&self, q: Point2) -> Option<(f64, Point2, Point2, f64)> {
        let tau = std::f64::consts::TAU;
        let (t0, t1) = self.domain();
        let mid = 0.5 * (t0 + t1);
        let wrap = |t: f64| t + tau * ((mid - t) / tau).round();
        let t = match *self {
            Self::Line(l) => {
                let d = l.p1 - l.p0;
                let len2 = d.dot(d);
                if len2 <= 0.0 {
                    return None;
                }
                (q - l.p0).dot(d) / len2
            }
            Self::Arc(a) => {
                let rel = q - a.center;
                if rel.u == 0.0 && rel.v == 0.0 {
                    return None;
                }
                wrap(rel.v.atan2(rel.u))
            }
            Self::Ellipse(_) | Self::Quad(_) | Self::Cubic(_) => {
                let (lo, hi, n) = match self {
                    Self::Ellipse(_) => (mid - 0.5 * tau, mid + 0.5 * tau, 32),
                    _ => (-1.0, 2.0, 48),
                };
                let mut best = (f64::INFINITY, lo);
                for i in 0..=n {
                    let t = lo + (hi - lo) * i as f64 / n as f64;
                    let d = self.eval(t).distance(q);
                    if d < best.0 {
                        best = (d, t);
                    }
                }
                // Newton on (B(t) - q) . B'(t) = 0, kept to the samples' bracket.
                let h = (hi - lo) / n as f64;
                let (blo, bhi) = (best.1 - h, best.1 + h);
                let mut t = best.1;
                for _ in 0..40 {
                    let (p, d1, d2) = (self.eval(t), self.dt(t), self.d2t(t));
                    let g = (p - q).dot(d1);
                    let dg = d1.dot(d1) + (p - q).dot(d2);
                    if dg <= 0.0 {
                        break;
                    }
                    let next = (t - g / dg).clamp(blo, bhi);
                    let done = (next - t).abs() <= 1e-15 * (1.0 + t.abs());
                    t = next;
                    if done {
                        break;
                    }
                }
                if matches!(self, Self::Ellipse(_)) {
                    wrap(t)
                } else {
                    t
                }
            }
        };
        let foot = self.eval(t);
        let d1 = self.dt(t);
        let len = d1.length();
        if !(len > 0.0) {
            return None;
        }
        let n = Point2::new(d1.v / len, -d1.u / len);
        Some((t, foot, n, (q - foot).dot(n)))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Curve2 {
    Line(Line2),
    Arc(Arc2),
    Ellipse(Ellipse2),
    Quad(QuadBezier2),
    Cubic(CubicBezier2),
    /// A pcurve obtained by projecting an exact SSI curve onto a surface.
    /// The 3D edge remains exact; this is only its image in the surface domain.
    Ssi(SsiPcurve2),
    /// A pcurve obtained by projecting a numeric curved-curved SSI curve.
    Numeric(NumericPcurve2),
}

impl Curve2 {
    pub fn line(p0: Point2, p1: Point2) -> Self {
        Self::Line(Line2 { p0, p1 })
    }

    /// Natural parameter domain.
    pub fn domain(&self) -> (f64, f64) {
        match self {
            Self::Line(_) | Self::Quad(_) | Self::Cubic(_) => (0.0, 1.0),
            Self::Arc(a) => (a.t0, a.t1),
            Self::Ellipse(e) => (e.t0, e.t1),
            Self::Ssi(s) => (s.curve.t0, s.curve.t1),
            Self::Numeric(s) => s.domain(),
        }
    }

    pub fn eval(&self, t: f64) -> Point2 {
        match self {
            Self::Line(l) => l.p0.lerp(l.p1, t),
            Self::Arc(a) => {
                let (s, c) = t.sin_cos();
                a.center + Point2::new(a.radius * c, a.radius * s)
            }
            Self::Ellipse(e) => {
                let (s, c) = t.sin_cos();
                let (ex, ey) = e.axes();
                e.center + ex * (e.rx * c) + ey * (e.ry * s)
            }
            Self::Quad(q) => {
                let mt = 1.0 - t;
                q.p0 * (mt * mt) + q.p1 * (2.0 * mt * t) + q.p2 * (t * t)
            }
            Self::Cubic(c) => {
                let mt = 1.0 - t;
                q4(c.p0, c.p1, c.p2, c.p3, mt, t)
            }
            Self::Ssi(s) => s.eval(t),
            Self::Numeric(s) => s.eval(t),
        }
    }

    pub fn dt(&self, t: f64) -> Point2 {
        match self {
            Self::Line(l) => l.p1 - l.p0,
            Self::Arc(a) => {
                let (s, c) = t.sin_cos();
                Point2::new(-a.radius * s, a.radius * c)
            }
            Self::Ellipse(e) => {
                let (s, c) = t.sin_cos();
                let (ex, ey) = e.axes();
                ex * (-e.rx * s) + ey * (e.ry * c)
            }
            Self::Quad(q) => {
                let mt = 1.0 - t;
                (q.p1 - q.p0) * (2.0 * mt) + (q.p2 - q.p1) * (2.0 * t)
            }
            Self::Cubic(c) => {
                let mt = 1.0 - t;
                let d0 = (c.p1 - c.p0) * (3.0 * mt * mt);
                let d1 = (c.p2 - c.p1) * (6.0 * mt * t);
                let d2 = (c.p3 - c.p2) * (3.0 * t * t);
                d0 + d1 + d2
            }
            Self::Ssi(s) => s.dt(t),
            Self::Numeric(s) => s.dt(t),
        }
    }

    pub fn bbox(&self) -> (Point2, Point2) {
        match self {
            Self::Line(l) => (min2(l.p0, l.p1), max2(l.p0, l.p1)),
            Self::Arc(a) => {
                let arc = Self::Arc(*a);
                let mut lo = min2(arc.eval(a.t0), arc.eval(a.t1));
                let mut hi = max2(arc.eval(a.t0), arc.eval(a.t1));
                // Include cardinal angles inside the sweep.
                for k in 0..8 {
                    let angle = k as f64 * std::f64::consts::FRAC_PI_4;
                    if angle_in_range(angle, a.t0, a.t1) {
                        let p = arc.eval(angle);
                        lo = min2(lo, p);
                        hi = max2(hi, p);
                    }
                }
                (lo, hi)
            }
            Self::Ellipse(e) => {
                let ell = Self::Ellipse(*e);
                let mut lo = min2(ell.eval(e.t0), ell.eval(e.t1));
                let mut hi = max2(ell.eval(e.t0), ell.eval(e.t1));
                // Stationary parameters of x(t) and y(t), and their opposites.
                let (cr, sr) = (e.rot.cos(), e.rot.sin());
                let tx = (-e.ry * sr).atan2(e.rx * cr);
                let ty = (e.ry * cr).atan2(e.rx * sr);
                for base in [tx, ty] {
                    for t in [base, base + std::f64::consts::PI] {
                        if angle_in_range(t, e.t0, e.t1) {
                            let p = ell.eval(t);
                            lo = min2(lo, p);
                            hi = max2(hi, p);
                        }
                    }
                }
                (lo, hi)
            }
            Self::Quad(q) => (min2(min2(q.p0, q.p1), q.p2), max2(max2(q.p0, q.p1), q.p2)),
            Self::Cubic(c) => (
                min2(min2(c.p0, c.p1), min2(c.p2, c.p3)),
                max2(max2(c.p0, c.p1), max2(c.p2, c.p3)),
            ),
            Self::Ssi(s) => s.bbox(),
            Self::Numeric(s) => s.bbox(),
        }
    }

    /// Coarse arc-length estimate used only for diagnostics.
    pub fn length_estimate(&self) -> f64 {
        let n = match self {
            Self::Line(_) => 1,
            Self::Arc(_) | Self::Ellipse(_) => 16,
            _ => 24,
        };
        let (t0, t1) = self.domain();
        let mut len = 0.0;
        let mut prev = self.eval(t0);
        for i in 1..=n {
            let t = t0 + (t1 - t0) * i as f64 / n as f64;
            let p = self.eval(t);
            len += p.distance(prev);
            prev = p;
        }
        len
    }

    /// Exact signed area contribution of this segment to the closed contour
    /// integral `1/2 ∮ (x dy - y dx)`.
    pub fn signed_area(&self) -> f64 {
        match self {
            Self::Line(l) => 0.5 * l.p0.cross(l.p1),
            Self::Quad(q) => {
                let (a_x, b_x, c_x) = quad_power(q.p0.u, q.p1.u, q.p2.u);
                let (a_y, b_y, c_y) = quad_power(q.p0.v, q.p1.v, q.p2.v);
                let x2 = a_y * b_x - a_x * b_y;
                let x1 = 2.0 * (a_y * c_x - a_x * c_y);
                let x0 = c_x * b_y - c_y * b_x;
                0.5 * (x2 / 3.0 + x1 / 2.0 + x0)
            }
            Self::Cubic(c) => {
                let px = cubic_power(c.p0.u, c.p1.u, c.p2.u, c.p3.u);
                let py = cubic_power(c.p0.v, c.p1.v, c.p2.v, c.p3.v);
                // x*y' - y*x' as a polynomial, integrated over [0,1].
                let dx = poly_derivative(&px);
                let dy = poly_derivative(&py);
                let a = poly_mul(&px, &dy);
                let b = poly_mul(&py, &dx);
                let mut integ = 0.0;
                for i in 0..a.len() {
                    integ += (a[i] - b[i]) / (i as f64 + 1.0);
                }
                0.5 * integ
            }
            Self::Arc(a) => {
                let (s0, c0) = a.t0.sin_cos();
                let (s1, c1) = a.t1.sin_cos();
                let r2 = a.radius * a.radius;
                let term = r2 * (a.t1 - a.t0)
                    + a.radius * (a.center.u * (s1 - s0) - a.center.v * (c1 - c0));
                0.5 * term
            }
            Self::Ellipse(e) => {
                // p(t) = c + A cos t + B sin t: x dy - y dx integrates to
                // c x A (cos t1 - cos t0) + c x B (sin t1 - sin t0) + (A x B)(t1 - t0).
                let (ex, ey) = e.axes();
                let (a, b) = (ex * e.rx, ey * e.ry);
                let (s0, c0) = e.t0.sin_cos();
                let (s1, c1) = e.t1.sin_cos();
                let term = e.center.cross(a) * (c1 - c0)
                    + e.center.cross(b) * (s1 - s0)
                    + a.cross(b) * (e.t1 - e.t0);
                0.5 * term
            }
            Self::Ssi(s) => s.signed_area(),
            Self::Numeric(s) => s.signed_area(),
        }
    }

    pub fn closest_point(&self, p: Point2) -> (f64, f64) {
        closest_point_2d(self, p)
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Line(_) => "line",
            Self::Arc(_) => "arc",
            Self::Ellipse(_) => "ellipse",
            Self::Quad(_) => "quad",
            Self::Cubic(_) => "cubic",
            Self::Ssi(_) => "ssi",
            Self::Numeric(_) => "numeric",
        }
    }

    /// Reverse the parameterization.
    pub fn reversed(&self) -> Curve2 {
        match self.clone() {
            Self::Line(l) => Curve2::line(l.p1, l.p0),
            Self::Arc(a) => Curve2::Arc(Arc2 {
                center: a.center,
                radius: a.radius,
                t0: a.t1,
                t1: a.t0,
            }),
            Self::Ellipse(e) => Curve2::Ellipse(Ellipse2 {
                t0: e.t1,
                t1: e.t0,
                ..e
            }),
            Self::Quad(q) => Curve2::Quad(QuadBezier2 {
                p0: q.p2,
                p1: q.p1,
                p2: q.p0,
            }),
            Self::Cubic(c) => Curve2::Cubic(CubicBezier2 {
                p0: c.p3,
                p1: c.p2,
                p2: c.p1,
                p3: c.p0,
            }),
            Self::Ssi(s) => Curve2::Ssi(s.reversed()),
            Self::Numeric(s) => Curve2::Numeric(s.reversed()),
        }
    }

    /// Restrict this curve to `[a, b]` (fractions of its domain), returning a
    /// curve parameterized on `[0, 1]` with the same geometry.
    pub fn subcurve(&self, a: f64, b: f64) -> Curve2 {
        let (t0, t1) = self.domain();
        let span = t1 - t0;
        let ta = t0 + span * a;
        let tb = t0 + span * b;
        match self.clone() {
            Self::Line(l) => Curve2::line(l.p0.lerp(l.p1, a), l.p0.lerp(l.p1, b)),
            Self::Arc(arc) => Curve2::Arc(Arc2 {
                center: arc.center,
                radius: arc.radius,
                t0: ta,
                t1: tb,
            }),
            Self::Ellipse(e) => Curve2::Ellipse(Ellipse2 {
                t0: ta,
                t1: tb,
                ..e
            }),
            Self::Quad(q) => {
                let (_, r) = split_quad(q, a);
                let u = if a < 1.0 { (b - a) / (1.0 - a) } else { 1.0 };
                let (left, _) = split_quad(r, u);
                Curve2::Quad(left)
            }
            Self::Cubic(c) => {
                let (_, r) = split_cubic(c, a);
                let u = if a < 1.0 { (b - a) / (1.0 - a) } else { 1.0 };
                let (left, _) = split_cubic(r, u);
                Curve2::Cubic(left)
            }
            Self::Ssi(s) => Curve2::Ssi(s.subcurve(a, b)),
            Self::Numeric(s) => Curve2::Numeric(s.subcurve(a, b)),
        }
    }
}

/// de Casteljau split of a quadratic at `u`.
fn split_quad(q: QuadBezier2, u: f64) -> (QuadBezier2, QuadBezier2) {
    let p01 = q.p0.lerp(q.p1, u);
    let p12 = q.p1.lerp(q.p2, u);
    let m = p01.lerp(p12, u);
    (
        QuadBezier2 {
            p0: q.p0,
            p1: p01,
            p2: m,
        },
        QuadBezier2 {
            p0: m,
            p1: p12,
            p2: q.p2,
        },
    )
}

fn split_cubic(c: CubicBezier2, u: f64) -> (CubicBezier2, CubicBezier2) {
    let p01 = c.p0.lerp(c.p1, u);
    let p12 = c.p1.lerp(c.p2, u);
    let p23 = c.p2.lerp(c.p3, u);
    let p012 = p01.lerp(p12, u);
    let p123 = p12.lerp(p23, u);
    let m = p012.lerp(p123, u);
    (
        CubicBezier2 {
            p0: c.p0,
            p1: p01,
            p2: p012,
            p3: m,
        },
        CubicBezier2 {
            p0: m,
            p1: p123,
            p2: p23,
            p3: c.p3,
        },
    )
}

fn quad_power(p0: f64, p1: f64, p2: f64) -> (f64, f64, f64) {
    (p0 - 2.0 * p1 + p2, 2.0 * (p1 - p0), p0)
}

/// Power-basis coefficients of a cubic Bézier, lowest power first
/// (`[c0, c1, c2, c3]` for `c0 + c1 t + c2 t² + c3 t³`), the order
/// `poly_derivative` and `poly_mul` use.
fn cubic_power(p0: f64, p1: f64, p2: f64, p3: f64) -> [f64; 4] {
    [
        p0,
        -3.0 * p0 + 3.0 * p1,
        3.0 * p0 - 6.0 * p1 + 3.0 * p2,
        -p0 + 3.0 * p1 - 3.0 * p2 + p3,
    ]
}

fn poly_derivative(p: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0; p.len().saturating_sub(1)];
    for i in 1..p.len() {
        out[i - 1] = p[i] * i as f64;
    }
    out
}

fn poly_mul(a: &[f64], b: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        for (j, &y) in b.iter().enumerate() {
            out[i + j] += x * y;
        }
    }
    out
}

fn q4(p0: Point2, p1: Point2, p2: Point2, p3: Point2, mt: f64, t: f64) -> Point2 {
    p0 * (mt * mt * mt) + p1 * (3.0 * mt * mt * t) + p2 * (3.0 * mt * t * t) + p3 * (t * t * t)
}

fn min2(a: Point2, b: Point2) -> Point2 {
    Point2::new(a.u.min(b.u), a.v.min(b.v))
}

fn max2(a: Point2, b: Point2) -> Point2 {
    Point2::new(a.u.max(b.u), a.v.max(b.v))
}

/// Whether `angle` (modulo 2π) lies in the sweep between `t0` and `t1`, in
/// either direction (an arc swept backwards has `t1 < t0`).
fn angle_in_range(angle: f64, t0: f64, t1: f64) -> bool {
    let (lo, hi) = if t0 <= t1 { (t0, t1) } else { (t1, t0) };
    lo + (angle - lo).rem_euclid(std::f64::consts::TAU) <= hi
}

// ---------------------------------------------------------------------------
// 3D curves
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line3 {
    pub p0: Point3,
    pub p1: Point3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc3 {
    pub center: Point3,
    pub ref_dir: Point3,
    pub axis: Point3,
    pub radius: f64,
    pub t0: f64,
    pub t1: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuadBezier3 {
    pub p0: Point3,
    pub p1: Point3,
    pub p2: Point3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier3 {
    pub p0: Point3,
    pub p1: Point3,
    pub p2: Point3,
    pub p3: Point3,
}

/// Exact analytic SSI curve. `t0..t1` is the sub-domain carried by an edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SsiCurve3 {
    pub kind: SsiKind,
    pub t0: f64,
    pub t1: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SsiKind {
    Line(Line3),
    Ellipse(Ellipse3),
}

/// A conic in 3D, parameterized by eccentric anomaly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ellipse3 {
    pub center: Point3,
    pub normal: Point3,
    pub ref_dir: Point3,
    pub a: f64,
    pub b: f64,
}

impl Ellipse3 {
    pub fn eval(&self, t: f64) -> Point3 {
        let (s, c) = t.sin_cos();
        self.center + self.ref_dir * (self.a * c) + self.normal.cross(self.ref_dir) * (self.b * s)
    }

    pub fn dt(&self, t: f64) -> Point3 {
        let (s, c) = t.sin_cos();
        self.ref_dir * (-self.a * s) + self.normal.cross(self.ref_dir) * (self.b * c)
    }
}

impl SsiCurve3 {
    pub fn eval(&self, t: f64) -> Point3 {
        match self.kind {
            SsiKind::Line(l) => l.p0.lerp(l.p1, t),
            SsiKind::Ellipse(e) => e.eval(t),
        }
    }

    pub fn dt(&self, t: f64) -> Point3 {
        match self.kind {
            SsiKind::Line(l) => l.p1 - l.p0,
            SsiKind::Ellipse(e) => e.dt(t),
        }
    }
}

/// The subset of surfaces on which an SSI pcurve can be projected. Keeping
/// this separate from `Surface` avoids a recursive `Curve2 -> Surface ->
/// Extrusion -> Curve2` type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProjectSurface {
    Plane(Plane),
    Cylinder(Cylinder),
    Cone(Cone),
    Sphere(Sphere),
    Torus(Torus),
    /// A straight-profile extrusion (a planar wall) in its *natural* uv: `u` is
    /// the normalized parameter along the profile segment, `v` the height.
    LineWall(LineWall),
    /// An arc-profile extrusion (part of a cylinder) in its natural uv: `u` is
    /// the profile's arc angle, `v` the height.
    ArcWall(ArcWall),
    /// An elliptical-arc extrusion wall in its natural uv: `u` the eccentric
    /// anomaly, `v` the height.
    EllipseWall(EllipseWall),
    /// A quadratic or cubic Bézier extrusion wall in its natural uv: `u` the
    /// Bézier parameter, `v` the height. A point beyond the profile's ends
    /// projects past `[0, 1]` (the polynomial continued), not onto an end.
    BezierWall(BezierWall),
    /// The image of a sphere, cone or torus, in the source's uv.
    Nurbs(crate::nurbs::NurbsSurface),
}

/// Flat description of a quadratic or cubic Bézier extrusion wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BezierWall {
    pub origin: Point3,
    pub u_dir: Point3,
    pub v_dir: Point3,
    pub dir: Point3,
    pub profile: Profile2,
}

/// Flat description of an elliptical-arc extrusion wall (see [`ArcWall`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EllipseWall {
    pub origin: Point3,
    pub u_dir: Point3,
    pub v_dir: Point3,
    pub dir: Point3,
    pub ellipse: Ellipse2,
    pub u_ref: f64,
}

/// Flat description of a circular-arc extrusion wall. `u_ref` is the middle of
/// the wall's angle range: a projected angle is returned within `pi` of it, so
/// the wall's whole range is one continuous branch and a point beyond the arc's
/// ends is not clamped onto the wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcWall {
    pub origin: Point3,
    pub u_dir: Point3,
    pub v_dir: Point3,
    pub dir: Point3,
    pub center: Point2,
    pub radius: f64,
    pub u_ref: f64,
}

impl ArcWall {
    /// The same wall as a (periodic) cylinder, for the plane section.
    pub fn cylinder(&self) -> Cylinder {
        Cylinder {
            p0: self.origin + self.u_dir * self.center.u + self.v_dir * self.center.v,
            axis: self.dir,
            ref_dir: self.u_dir,
            radius: self.radius,
        }
    }
}

/// Flat description of a single-segment extrusion, so that a pcurve can project
/// onto it without the recursive `Curve2 -> Surface -> Extrusion -> Curve2`
/// type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineWall {
    pub origin: Point3,
    pub u_dir: Point3,
    pub v_dir: Point3,
    pub dir: Point3,
    pub p0: Point2,
    pub p1: Point2,
}

impl ProjectSurface {
    pub fn from_surface(surface: &Surface) -> Option<Self> {
        match surface {
            Surface::Plane(p) => Some(Self::Plane(*p)),
            Surface::Cylinder(c) => Some(Self::Cylinder(*c)),
            Surface::Cone(c) => Some(Self::Cone(*c)),
            Surface::Sphere(s) => Some(Self::Sphere(*s)),
            Surface::Torus(t) => Some(Self::Torus(*t)),
            Surface::Nurbs(n) => Some(Self::Nurbs(*n)),
            Surface::Extrusion(e) => match e.profile {
                Profile2::Line(l) => Some(Self::LineWall(LineWall {
                    origin: e.origin,
                    u_dir: e.u_dir,
                    v_dir: e.v_dir,
                    dir: e.dir,
                    p0: l.p0,
                    p1: l.p1,
                })),
                Profile2::Arc(a) => Some(Self::ArcWall(ArcWall {
                    origin: e.origin,
                    u_dir: e.u_dir,
                    v_dir: e.v_dir,
                    dir: e.dir,
                    center: a.center,
                    radius: a.radius,
                    u_ref: 0.5 * (a.t0 + a.t1),
                })),
                Profile2::Ellipse(ell) => Some(Self::EllipseWall(EllipseWall {
                    origin: e.origin,
                    u_dir: e.u_dir,
                    v_dir: e.v_dir,
                    dir: e.dir,
                    ellipse: ell,
                    u_ref: 0.5 * (ell.t0 + ell.t1),
                })),
                Profile2::Quad(_) | Profile2::Cubic(_) => Some(Self::BezierWall(BezierWall {
                    origin: e.origin,
                    u_dir: e.u_dir,
                    v_dir: e.v_dir,
                    dir: e.dir,
                    profile: e.profile,
                })),
            },
        }
    }

    pub fn project_uv(&self, p: Point3) -> Option<Point2> {
        match self {
            Self::BezierWall(w) => {
                let rel = p - w.origin;
                let q = Point2::new(rel.dot(w.u_dir), rel.dot(w.v_dir));
                let (t, ..) = w.profile.closest_unbounded(q)?;
                Some(Point2::new(t, rel.dot(w.dir)))
            }
            Self::EllipseWall(w) => {
                let q = Point2::new((p - w.origin).dot(w.u_dir), (p - w.origin).dot(w.v_dir));
                let rel = q - w.ellipse.center;
                let (ex, ey) = w.ellipse.axes();
                let (a, b) = (rel.dot(ex) / w.ellipse.rx, rel.dot(ey) / w.ellipse.ry);
                if a == 0.0 && b == 0.0 {
                    return None;
                }
                let tau = std::f64::consts::TAU;
                let th = b.atan2(a);
                let th = th + tau * ((w.u_ref - th) / tau).round();
                Some(Point2::new(th, (p - w.origin).dot(w.dir)))
            }
            Self::ArcWall(w) => {
                let q = Point2::new((p - w.origin).dot(w.u_dir), (p - w.origin).dot(w.v_dir));
                let rel = q - w.center;
                if rel.u == 0.0 && rel.v == 0.0 {
                    return None;
                }
                let tau = std::f64::consts::TAU;
                let th = rel.v.atan2(rel.u);
                let th = th + tau * ((w.u_ref - th) / tau).round();
                Some(Point2::new(th, (p - w.origin).dot(w.dir)))
            }
            Self::LineWall(w) => {
                let q = Point2::new((p - w.origin).dot(w.u_dir), (p - w.origin).dot(w.v_dir));
                let d = w.p1 - w.p0;
                let len2 = d.dot(d);
                if len2 <= 0.0 {
                    return None;
                }
                Some(Point2::new(
                    (q - w.p0).dot(d) / len2,
                    (p - w.origin).dot(w.dir),
                ))
            }
            Self::Plane(pl) => Some(Point2::new(
                (p - pl.p0).dot(pl.u_dir),
                (p - pl.p0).dot(pl.v_dir),
            )),
            Self::Cylinder(c) => {
                let local = p - c.p0;
                let v = local.dot(c.axis);
                let radial = local - c.axis * v;
                let u = radial
                    .dot(c.axis.cross(c.ref_dir))
                    .atan2(radial.dot(c.ref_dir));
                Some(Point2::new(u.rem_euclid(std::f64::consts::TAU), v))
            }
            Self::Cone(c) => {
                let local = p - c.apex;
                let v = local.dot(c.axis);
                let radial = local - c.axis * v;
                let u = radial
                    .dot(c.axis.cross(c.ref_dir))
                    .atan2(radial.dot(c.ref_dir));
                Some(Point2::new(u.rem_euclid(std::f64::consts::TAU), v))
            }
            Self::Sphere(s) => {
                let local = p - s.center;
                let v = s.latitude(local);
                if v.cos().abs() < 1e-12 {
                    return Some(Point2::new(0.0, v));
                }
                let u = local
                    .dot(s.axis.cross(s.ref_dir))
                    .atan2(local.dot(s.ref_dir));
                Some(Point2::new(u.rem_euclid(std::f64::consts::TAU), v))
            }
            Self::Torus(t) => Surface::Torus(*t).project_uv(p),
            Self::Nurbs(n) => n.project_uv(p),
        }
    }
}

/// Pcurve obtained by projecting an exact SSI curve onto a surface's domain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SsiPcurve2 {
    pub surface: ProjectSurface,
    pub curve: SsiCurve3,
}

impl SsiPcurve2 {
    pub fn eval(&self, t: f64) -> Point2 {
        let Some(mut uv) = self.surface.project_uv(self.curve.eval(t)) else {
            return Point2::new(f64::NAN, f64::NAN);
        };
        // At a sphere's pole `u` is undefined (projection returns 0): take the
        // direction the curve arrives or leaves along, i.e. `u` a hair inside.
        if (matches!(self.surface, ProjectSurface::Sphere(_))
            || matches!(self.surface, ProjectSurface::Nurbs(n) if n.is_ellipsoid()))
            && (uv.v.abs() - std::f64::consts::FRAC_PI_2).abs() <= 1e-9
        {
            let span = self.curve.t1 - self.curve.t0;
            let inward = if (t - self.curve.t0).abs() <= (t - self.curve.t1).abs() {
                t + 1e-4 * span
            } else {
                t - 1e-4 * span
            };
            if let Some(near) = self.surface.project_uv(self.curve.eval(inward)) {
                uv.u = near.u;
            }
        }
        // A torus has two angles; keep both continuous along the curve.
        if matches!(self.surface, ProjectSurface::Torus(_))
            || matches!(self.surface, ProjectSurface::Nurbs(n) if n.is_torus())
        {
            let tm = 0.5 * (self.curve.t0 + self.curve.t1);
            if let Some(mid) = self.surface.project_uv(self.curve.eval(tm)) {
                let tau = std::f64::consts::TAU;
                uv.u += tau * ((mid.u - uv.u) / tau).round();
                uv.v += tau * ((mid.v - uv.v) / tau).round();
            }
        }
        // An angular `u` is only defined modulo 2*pi; `project_uv` returns it in
        // [0, 2*pi). Keep it continuous along the arc, referenced to the arc's
        // midpoint, so an arc that ends on the seam of a face spanning
        // [pi, 2*pi] ends at 2*pi (not 0).
        if matches!(
            self.surface,
            ProjectSurface::Cylinder(_)
                | ProjectSurface::Cone(_)
                | ProjectSurface::Sphere(_)
                | ProjectSurface::Nurbs(_)
                | ProjectSurface::ArcWall(_)
                | ProjectSurface::EllipseWall(_)
        ) {
            let tm = 0.5 * (self.curve.t0 + self.curve.t1);
            if let Some(mid) = self.surface.project_uv(self.curve.eval(tm)) {
                let tau = std::f64::consts::TAU;
                uv.u += tau * ((mid.u - uv.u) / tau).round();
            }
        }
        uv
    }

    pub fn dt(&self, t: f64) -> Point2 {
        let span = (self.curve.t1 - self.curve.t0).abs().max(1.0);
        let h = 1e-6 * span;
        // Stay inside the curve: just past a sphere pole the projection continues
        // to the other side (u jumps by pi) and the central difference at the
        // end of an arc would be dominated by that jump.
        let (lo, hi) = (
            self.curve.t0.min(self.curve.t1),
            self.curve.t0.max(self.curve.t1),
        );
        let a = (t - h).max(lo);
        let b = (t + h).min(hi);
        if b - a <= 0.0 {
            return Point2::new(0.0, 0.0);
        }
        (self.eval(b) - self.eval(a)) * (1.0 / (b - a))
    }

    pub fn bbox(&self) -> (Point2, Point2) {
        let n = 32;
        let mut lo = Point2::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for i in 0..=n {
            let t = self.curve.t0 + (self.curve.t1 - self.curve.t0) * i as f64 / n as f64;
            let p = self.eval(t);
            lo = min2(lo, p);
            hi = max2(hi, p);
        }
        (lo, hi)
    }

    pub fn signed_area(&self) -> f64 {
        let n = 64;
        let mut pts = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let t = self.curve.t0 + (self.curve.t1 - self.curve.t0) * i as f64 / n as f64;
            pts.push(self.eval(t));
        }
        let mut area = 0.0;
        for i in 0..pts.len() - 1 {
            area += 0.5 * pts[i].cross(pts[i + 1]);
        }
        area
    }

    pub fn reversed(&self) -> Self {
        Self {
            surface: self.surface,
            curve: SsiCurve3 {
                kind: self.curve.kind,
                t0: self.curve.t1,
                t1: self.curve.t0,
            },
        }
    }

    pub fn subcurve(&self, a: f64, b: f64) -> Self {
        let span = self.curve.t1 - self.curve.t0;
        Self {
            surface: self.surface,
            curve: SsiCurve3 {
                kind: self.curve.kind,
                t0: self.curve.t0 + span * a,
                t1: self.curve.t0 + span * b,
            },
        }
    }
}

/// Pcurve obtained by projecting a numeric SSI curve onto a surface's domain.
#[derive(Clone, Debug, PartialEq)]
pub struct NumericPcurve2 {
    pub surface: ProjectSurface,
    pub curve: Arc<NumericCurve>,
    /// Add 2*pi to a projected `u` below pi, selecting the right-hand seam
    /// branch for a face whose domain is `(pi, 2*pi)`.
    pub u_shift: f64,
}

impl NumericPcurve2 {
    pub fn domain(&self) -> (f64, f64) {
        self.curve.domain()
    }

    /// The uv point at `t`. A sphere's pole and a cone's apex have no angle of their own, so a
    /// curve that ends there has the angle it arrives at: the limit along the curve.
    pub fn eval(&self, t: f64) -> Point2 {
        let uv = self.project(t);
        let (t0, t1) = self.domain();
        let is_cap = |v: f64| (v.abs() - std::f64::consts::FRAC_PI_2).abs() <= 1e-6;
        let is_tip = |v: f64| !(v.abs() > 1e-6 * (t1 - t0).abs());
        let at_pole = match &self.surface {
            ProjectSurface::Sphere(_) => is_cap(uv.v),
            ProjectSurface::Cone(_) => is_tip(uv.v),
            ProjectSurface::Nurbs(n) if n.is_ellipsoid() => is_cap(uv.v),
            ProjectSurface::Nurbs(n) if n.is_cone() => is_tip(uv.v),
            _ => false,
        };
        if !at_pole {
            return uv;
        }
        let h = 1e-4 * (t1 - t0);
        let (end, h) = if (t - t0).abs() <= 0.1 * h.abs() {
            (t0, h)
        } else if (t1 - t).abs() <= 0.1 * h.abs() {
            (t1, -h)
        } else {
            return uv;
        };
        let (near, far) = (self.project(end + h), self.project(end + 2.0 * h));
        let tau = std::f64::consts::TAU;
        let bend = far.u - near.u;
        let u = near.u - (bend - tau * (bend / tau).round());
        Point2::new(u, if uv.v.is_nan() { 0.0 } else { uv.v })
    }

    fn project(&self, t: f64) -> Point2 {
        let Some(mut uv) = self.surface.project_uv(self.curve.eval(t)) else {
            return Point2::new(f64::NAN, f64::NAN);
        };
        // Seam handling only applies to an angular `u`. On a plane `u` is a
        // length: subtracting 2*pi from any x above 6.28 moved the pcurve 2*pi
        // away from its 3D curve for models larger than a few units.
        if matches!(
            self.surface,
            ProjectSurface::Plane(_) | ProjectSurface::LineWall(_) | ProjectSurface::BezierWall(_)
        ) {
            return uv;
        }
        if matches!(
            self.surface,
            ProjectSurface::ArcWall(_) | ProjectSurface::EllipseWall(_)
        ) {
            // a closed profile: keep `u` continuous along the curve (the profile parameter
            // is periodic), on the branch of the curve's middle
            let (t0, t1) = self.domain();
            if let Some(mid) = self.surface.project_uv(self.curve.eval(0.5 * (t0 + t1))) {
                let tau = std::f64::consts::TAU;
                uv.u += tau * ((mid.u - uv.u) / tau).round();
            }
            return uv;
        }
        let pi = std::f64::consts::PI;
        let tau = std::f64::consts::TAU;
        if self.u_shift > 0.0 {
            if uv.u < 1e-6 {
                uv.u += tau;
            }
        } else if uv.u > tau - 1e-6 {
            uv.u -= tau;
            if uv.u < 0.0 && uv.u > -1e-6 {
                uv.u = 0.0;
            }
        } else if uv.u > pi && uv.u < pi + 1e-6 {
            uv.u = pi;
        }
        uv
    }

    pub fn dt(&self, t: f64) -> Point2 {
        let (t0, t1) = self.domain();
        let h = 1e-6 * (t1 - t0).abs().max(1.0);
        (self.eval(t + h) - self.eval(t - h)) * (0.5 / h)
    }

    pub fn bbox(&self) -> (Point2, Point2) {
        let (t0, t1) = self.domain();
        let n = 64;
        let mut lo = Point2::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for i in 0..=n {
            let p = self.eval(t0 + (t1 - t0) * i as f64 / n as f64);
            lo = min2(lo, p);
            hi = max2(hi, p);
        }
        (lo, hi)
    }

    pub fn signed_area(&self) -> f64 {
        let (t0, t1) = self.domain();
        let n = 64;
        let mut pts = Vec::with_capacity(n + 1);
        for i in 0..=n {
            pts.push(self.eval(t0 + (t1 - t0) * i as f64 / n as f64));
        }
        let mut area = 0.0;
        for i in 0..pts.len() - 1 {
            area += 0.5 * pts[i].cross(pts[i + 1]);
        }
        area
    }

    pub fn reversed(&self) -> Self {
        Self {
            surface: self.surface,
            curve: Arc::new(self.curve.reversed()),
            u_shift: self.u_shift,
        }
    }

    pub fn subcurve(&self, a: f64, b: f64) -> Self {
        Self {
            surface: self.surface,
            curve: Arc::new(self.curve.subcurve(a, b)),
            u_shift: self.u_shift,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Curve3 {
    Line(Line3),
    Arc(Arc3),
    Quad(QuadBezier3),
    Cubic(CubicBezier3),
    Ssi(SsiCurve3),
    Numeric(Arc<NumericCurve>),
}

impl Curve3 {
    pub fn line(p0: Point3, p1: Point3) -> Self {
        Self::Line(Line3 { p0, p1 })
    }

    pub fn domain(&self) -> (f64, f64) {
        match self {
            Self::Line(_) | Self::Quad(_) | Self::Cubic(_) => (0.0, 1.0),
            Self::Arc(a) => (a.t0, a.t1),
            Self::Ssi(s) => (s.t0, s.t1),
            Self::Numeric(n) => n.domain(),
        }
    }

    pub fn eval(&self, t: f64) -> Point3 {
        match self {
            Self::Line(l) => l.p0.lerp(l.p1, t),
            Self::Arc(a) => {
                let (s, c) = t.sin_cos();
                let perp = a.axis.cross(a.ref_dir);
                a.center + (a.ref_dir * c + perp * s) * a.radius
            }
            Self::Quad(q) => {
                let mt = 1.0 - t;
                q.p0 * (mt * mt) + q.p1 * (2.0 * mt * t) + q.p2 * (t * t)
            }
            Self::Cubic(c) => {
                let mt = 1.0 - t;
                c.p0 * (mt * mt * mt)
                    + c.p1 * (3.0 * mt * mt * t)
                    + c.p2 * (3.0 * mt * t * t)
                    + c.p3 * (t * t * t)
            }
            Self::Ssi(s) => s.eval(t),
            Self::Numeric(n) => n.eval(t),
        }
    }

    pub fn dt(&self, t: f64) -> Point3 {
        match self {
            Self::Line(l) => l.p1 - l.p0,
            Self::Arc(a) => {
                let (s, c) = t.sin_cos();
                let perp = a.axis.cross(a.ref_dir);
                (-(a.ref_dir * s) + perp * c) * a.radius
            }
            Self::Quad(q) => {
                let mt = 1.0 - t;
                (q.p1 - q.p0) * (2.0 * mt) + (q.p2 - q.p1) * (2.0 * t)
            }
            Self::Cubic(c) => {
                let mt = 1.0 - t;
                (c.p1 - c.p0) * (3.0 * mt * mt)
                    + (c.p2 - c.p1) * (6.0 * mt * t)
                    + (c.p3 - c.p2) * (3.0 * t * t)
            }
            Self::Ssi(s) => s.dt(t),
            Self::Numeric(n) => {
                let (t0, t1) = n.domain();
                let h = 1e-6 * (t1 - t0).abs().max(1.0);
                (n.eval(t + h) - n.eval(t - h)) * (0.5 / h)
            }
        }
    }

    pub fn bbox(&self) -> Aabb {
        match self {
            Self::Line(l) => Aabb::from_points(&[l.p0, l.p1]),
            Self::Arc(a) => {
                let arc = Self::Arc(*a);
                let mut b = Aabb::empty();
                b.grow(arc.eval(a.t0));
                b.grow(arc.eval(a.t1));
                for k in 0..8 {
                    let angle = k as f64 * std::f64::consts::FRAC_PI_4;
                    if angle_in_range(angle, a.t0, a.t1) {
                        b.grow(arc.eval(angle));
                    }
                }
                b
            }
            Self::Quad(q) => Aabb::from_points(&[q.p0, q.p1, q.p2]),
            Self::Cubic(c) => Aabb::from_points(&[c.p0, c.p1, c.p2, c.p3]),
            Self::Ssi(s) => {
                let n = 32;
                let mut b = Aabb::empty();
                for i in 0..=n {
                    let t = s.t0 + (s.t1 - s.t0) * i as f64 / n as f64;
                    b.grow(s.eval(t));
                }
                b
            }
            Self::Numeric(n) => {
                let mut b = Aabb::empty();
                let (t0, t1) = n.domain();
                for i in 0..=64 {
                    b.grow(n.eval(t0 + (t1 - t0) * i as f64 / 64.0));
                }
                b
            }
        }
    }

    pub fn closest_point(&self, p: Point3) -> (f64, f64) {
        closest_point_3d(self, p)
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Line(_) => "line",
            Self::Arc(_) => "arc",
            Self::Quad(_) => "quad",
            Self::Cubic(_) => "cubic",
            Self::Ssi(_) => "ssi",
            Self::Numeric(_) => "numeric",
        }
    }
}

fn closest_point_2d(curve: &Curve2, p: Point2) -> (f64, f64) {
    let (t0, t1) = curve.domain();
    match curve {
        Curve2::Line(l) => {
            let d = l.p1 - l.p0;
            let len2 = d.dot(d);
            let t = if len2 > 0.0 {
                ((p - l.p0).dot(d) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (t, curve.eval(t).distance(p))
        }
        Curve2::Arc(a) => {
            let ang = (p - a.center).v.atan2((p - a.center).u);
            let mut best = None;
            for k in -2..=2 {
                let t = ang + k as f64 * std::f64::consts::TAU;
                // The sweep may run backwards (t1 < t0).
                if t >= t0.min(t1) && t <= t0.max(t1) {
                    best = Some(t);
                    break;
                }
            }
            let t = best.unwrap_or_else(|| {
                if (ang - t0).abs() <= (ang - t1).abs() {
                    t0
                } else {
                    t1
                }
            });
            (t, curve.eval(t).distance(p))
        }
        _ => {
            // Sample, then golden-section refine around the best sample.
            let n = 24;
            let mut best_t = t0;
            let mut best_d = f64::INFINITY;
            for i in 0..=n {
                let t = t0 + (t1 - t0) * i as f64 / n as f64;
                let d = curve.eval(t).distance(p);
                if d < best_d {
                    best_d = d;
                    best_t = t;
                }
            }
            let step = (t1 - t0) / n as f64;
            let mut lo = (best_t - step).max(t0);
            let mut hi = (best_t + step).min(t1);
            let phi = 0.618_033_988_749_894_9;
            for _ in 0..60 {
                let m1 = hi - phi * (hi - lo);
                let m2 = lo + phi * (hi - lo);
                if curve.eval(m1).distance(p) < curve.eval(m2).distance(p) {
                    hi = m2;
                } else {
                    lo = m1;
                }
            }
            let t = 0.5 * (lo + hi);
            (t, curve.eval(t).distance(p))
        }
    }
}

fn closest_point_3d(curve: &Curve3, p: Point3) -> (f64, f64) {
    let (t0, t1) = curve.domain();
    match curve {
        Curve3::Line(l) => {
            let d = l.p1 - l.p0;
            let len2 = d.dot(d);
            let t = if len2 > 0.0 {
                ((p - l.p0).dot(d) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (t, curve.eval(t).distance(p))
        }
        Curve3::Arc(a) => {
            let rel = p - a.center;
            let perp = a.axis.cross(a.ref_dir);
            let ang = rel.dot(perp).atan2(rel.dot(a.ref_dir));
            let mut best = None;
            for k in -2..=2 {
                let t = ang + k as f64 * std::f64::consts::TAU;
                // The sweep may run backwards (t1 < t0).
                if t >= t0.min(t1) && t <= t0.max(t1) {
                    best = Some(t);
                    break;
                }
            }
            let t = best.unwrap_or_else(|| {
                if (ang - t0).abs() <= (ang - t1).abs() {
                    t0
                } else {
                    t1
                }
            });
            (t, curve.eval(t).distance(p))
        }
        _ => {
            let n = 24;
            let mut best_t = t0;
            let mut best_d = f64::INFINITY;
            for i in 0..=n {
                let t = t0 + (t1 - t0) * i as f64 / n as f64;
                let d = curve.eval(t).distance(p);
                if d < best_d {
                    best_d = d;
                    best_t = t;
                }
            }
            let step = (t1 - t0) / n as f64;
            let mut lo = (best_t - step).max(t0);
            let mut hi = (best_t + step).min(t1);
            let phi = 0.618_033_988_749_894_9;
            for _ in 0..60 {
                let m1 = hi - phi * (hi - lo);
                let m2 = lo + phi * (hi - lo);
                if curve.eval(m1).distance(p) < curve.eval(m2).distance(p) {
                    hi = m2;
                } else {
                    lo = m1;
                }
            }
            let t = 0.5 * (lo + hi);
            (t, curve.eval(t).distance(p))
        }
    }
}

// ---------------------------------------------------------------------------
// Surfaces
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub p0: Point3,
    pub u_dir: Point3,
    pub v_dir: Point3,
}

impl Plane {
    pub fn normal(&self) -> Point3 {
        self.u_dir.cross(self.v_dir)
    }
}

/// Linear extrusion (ruled surface) of a 2D profile.
///
/// The profile is stored inline (rather than by arena id) so `geom` stays
/// independent of the b-rep arenas; the compiler also registers the profile in
/// the curve arena when it needs a pcurve identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extrusion {
    pub profile: Profile2,
    pub origin: Point3,
    pub u_dir: Point3,
    pub v_dir: Point3,
    pub dir: Point3,
    pub height: f64,
}

impl Extrusion {
    pub fn point2(&self, p: Point2) -> Point3 {
        self.origin + self.u_dir * p.u + self.v_dir * p.v
    }
}

/// Cylinder with axis `axis` through point `p0`.
/// `eval(u,v) = p0 + r(cos u·ref_dir + sin u·perp) + v·axis`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cylinder {
    pub p0: Point3,
    pub axis: Point3,
    pub ref_dir: Point3,
    pub radius: f64,
}

/// Cone with apex and axis pointing toward the base.
/// `eval(u,v) = apex + v·axis + v·k(cos u·ref_dir + sin u·perp)`, `k = tan(half_angle)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    pub apex: Point3,
    pub axis: Point3,
    pub ref_dir: Point3,
    pub half_angle: f64,
}

/// Sphere.
/// `eval(u,v) = center + r(cos v(cos u·ref_dir + sin u·perp) + sin v·axis)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sphere {
    pub center: Point3,
    pub axis: Point3,
    pub ref_dir: Point3,
    pub radius: f64,
}

impl Sphere {
    /// The latitude `v` of the point `center + local`. Near a pole `asin(z / r)` is only good
    /// to the square root of roundoff, too coarse to tell whether the point is the pole.
    pub fn latitude(&self, local: Point3) -> f64 {
        let z = local.dot(self.axis);
        z.atan2((local - self.axis * z).length())
    }
}

/// Torus (a ring: `major_radius > minor_radius`).
/// `eval(u,v) = center + (R + r cos v)(cos u·ref_dir + sin u·perp) + r sin v·axis`;
/// `u` is the angle about the axis, `v` the angle about the tube from the outward radial.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Torus {
    pub center: Point3,
    pub axis: Point3,
    pub ref_dir: Point3,
    pub major_radius: f64,
    pub minor_radius: f64,
    /// Centre of the tube-angle range the surface is used over: `project_uv` returns
    /// `v` within `pi` of it, so a face's whole `v` range is one continuous branch.
    pub v_mid: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(clippy::large_enum_variant)] // Surface is a Copy value; boxing Extrusion breaks that contract.
pub enum Surface {
    Plane(Plane),
    Extrusion(Extrusion),
    Cylinder(Cylinder),
    Cone(Cone),
    Sphere(Sphere),
    Torus(Torus),
    /// The constrained rational NURBS surface: the affine image of a sphere, a cone or a
    /// ring torus (an ellipsoid, an elliptic cone or torus), in the source's uv
    /// (`crate::nurbs`, §5 "NURBS fallback").
    Nurbs(crate::nurbs::NurbsSurface),
}

impl Surface {
    pub fn plane(p0: Point3, u_dir: Point3, v_dir: Point3) -> Self {
        Self::Plane(Plane { p0, u_dir, v_dir })
    }

    /// Natural parameter domain; periodic directions use [0,2π).
    pub fn domain(&self) -> ((f64, f64), (f64, f64)) {
        match self {
            Self::Plane(_) => (
                (f64::NEG_INFINITY, f64::INFINITY),
                (f64::NEG_INFINITY, f64::INFINITY),
            ),
            Self::Extrusion(e) => (e.profile.domain(), (0.0, e.height)),
            Self::Cylinder(_) => (
                (0.0, 2.0 * std::f64::consts::PI),
                (f64::NEG_INFINITY, f64::INFINITY),
            ),
            Self::Cone(_) => ((0.0, 2.0 * std::f64::consts::PI), (0.0, f64::INFINITY)),
            Self::Sphere(_) => (
                (0.0, 2.0 * std::f64::consts::PI),
                (-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2),
            ),
            Self::Torus(_) => (
                (0.0, 2.0 * std::f64::consts::PI),
                (0.0, 2.0 * std::f64::consts::PI),
            ),
            Self::Nurbs(n) => n.domain(),
        }
    }

    pub fn eval(&self, u: f64, v: f64) -> Point3 {
        match self {
            Self::Plane(p) => p.p0 + p.u_dir * u + p.v_dir * v,
            Self::Extrusion(e) => e.point2(e.profile.eval(u)) + e.dir * v,
            Self::Cylinder(c) => {
                let perp = c.axis.cross(c.ref_dir);
                c.p0 + c.ref_dir * (c.radius * u.cos()) + perp * (c.radius * u.sin()) + c.axis * v
            }
            Self::Cone(c) => {
                let perp = c.axis.cross(c.ref_dir);
                let k = c.half_angle.tan();
                c.apex + c.axis * v + (c.ref_dir * (v * k * u.cos()) + perp * (v * k * u.sin()))
            }
            Self::Sphere(s) => {
                let perp = s.axis.cross(s.ref_dir);
                s.center
                    + s.ref_dir * (s.radius * v.cos() * u.cos())
                    + perp * (s.radius * v.cos() * u.sin())
                    + s.axis * (s.radius * v.sin())
            }
            Self::Torus(t) => {
                let perp = t.axis.cross(t.ref_dir);
                let rho = t.major_radius + t.minor_radius * v.cos();
                t.center
                    + t.ref_dir * (rho * u.cos())
                    + perp * (rho * u.sin())
                    + t.axis * (t.minor_radius * v.sin())
            }
            Self::Nurbs(n) => n.eval(u, v),
        }
    }

    pub fn du(&self, u: f64, v: f64) -> Point3 {
        match self {
            Self::Plane(p) => p.u_dir,
            Self::Extrusion(e) => {
                let d = e.profile.dt(u);
                e.u_dir * d.u + e.v_dir * d.v
            }
            Self::Cylinder(c) => {
                let perp = c.axis.cross(c.ref_dir);
                -c.ref_dir * (c.radius * u.sin()) + perp * (c.radius * u.cos())
            }
            Self::Cone(c) => {
                let perp = c.axis.cross(c.ref_dir);
                let k = c.half_angle.tan();
                -c.ref_dir * (v * k * u.sin()) + perp * (v * k * u.cos())
            }
            Self::Sphere(s) => {
                let perp = s.axis.cross(s.ref_dir);
                -s.ref_dir * (s.radius * v.cos() * u.sin()) + perp * (s.radius * v.cos() * u.cos())
            }
            Self::Torus(t) => {
                let perp = t.axis.cross(t.ref_dir);
                let rho = t.major_radius + t.minor_radius * v.cos();
                -t.ref_dir * (rho * u.sin()) + perp * (rho * u.cos())
            }
            Self::Nurbs(n) => n.du(u, v),
        }
    }

    pub fn dv(&self, _u: f64, v: f64) -> Point3 {
        match self {
            Self::Plane(p) => p.v_dir,
            Self::Extrusion(e) => e.dir,
            Self::Cylinder(c) => c.axis,
            Self::Cone(c) => {
                let k = c.half_angle.tan();
                let perp = c.axis.cross(c.ref_dir);
                c.axis + c.ref_dir * (k * _u.cos()) + perp * (k * _u.sin())
            }
            Self::Sphere(s) => {
                let perp = s.axis.cross(s.ref_dir);
                -s.ref_dir * (s.radius * v.sin() * _u.cos())
                    - perp * (s.radius * v.sin() * _u.sin())
                    + s.axis * (s.radius * v.cos())
            }
            Self::Torus(t) => {
                let perp = t.axis.cross(t.ref_dir);
                let radial = t.ref_dir * _u.cos() + perp * _u.sin();
                -radial * (t.minor_radius * v.sin()) + t.axis * (t.minor_radius * v.cos())
            }
            Self::Nurbs(n) => n.dv(_u, v),
        }
    }

    /// Project a point into this surface's natural parameter domain. Periodic
    /// directions are returned in `[0, 2*pi)`. Returns `None` only for a
    /// genuinely undefined parameter (e.g. the axis of a cylinder).
    pub fn project_uv(&self, p: Point3) -> Option<Point2> {
        match self {
            Self::Plane(pl) => Some(Point2::new(
                (p - pl.p0).dot(pl.u_dir),
                (p - pl.p0).dot(pl.v_dir),
            )),
            Self::Extrusion(e) => {
                let q = Point2::new((p - e.origin).dot(e.u_dir), (p - e.origin).dot(e.v_dir));
                let s = match e.profile {
                    Profile2::Line(l) => {
                        let d = l.p1 - l.p0;
                        let len2 = d.dot(d);
                        if len2 <= 0.0 {
                            return None;
                        }
                        (q - l.p0).dot(d) / len2
                    }
                    _ => e.profile.closest_point(q).0,
                };
                Some(Point2::new(s, (p - e.origin).dot(e.dir)))
            }
            Self::Cylinder(c) => {
                let local = p - c.p0;
                let v = local.dot(c.axis);
                let radial = local - c.axis * v;
                let u = radial
                    .dot(c.axis.cross(c.ref_dir))
                    .atan2(radial.dot(c.ref_dir));
                Some(Point2::new(u.rem_euclid(std::f64::consts::TAU), v))
            }
            Self::Cone(c) => {
                let local = p - c.apex;
                let v = local.dot(c.axis);
                let radial = local - c.axis * v;
                let u = radial
                    .dot(c.axis.cross(c.ref_dir))
                    .atan2(radial.dot(c.ref_dir));
                Some(Point2::new(u.rem_euclid(std::f64::consts::TAU), v))
            }
            Self::Sphere(s) => {
                let local = p - s.center;
                let v = s.latitude(local);
                if v.cos().abs() < 1e-12 {
                    return Some(Point2::new(0.0, v));
                }
                let u = local
                    .dot(s.axis.cross(s.ref_dir))
                    .atan2(local.dot(s.ref_dir));
                Some(Point2::new(u.rem_euclid(std::f64::consts::TAU), v))
            }
            Self::Torus(t) => {
                let local = p - t.center;
                let h = local.dot(t.axis);
                let radial = local - t.axis * h;
                let rho = radial.length();
                let u = if rho > 1e-12 * t.major_radius {
                    radial
                        .dot(t.axis.cross(t.ref_dir))
                        .atan2(radial.dot(t.ref_dir))
                } else {
                    0.0
                };
                let v = h.atan2(rho - t.major_radius);
                let tau = std::f64::consts::TAU;
                let v = v + tau * ((t.v_mid - v) / tau).round();
                Some(Point2::new(u.rem_euclid(tau), v))
            }
            Self::Nurbs(n) => n.project_uv(p),
        }
    }

    pub fn normal(&self, u: f64, v: f64) -> Option<Point3> {
        self.du(u, v).cross(self.dv(u, v)).normalize()
    }

    /// The apex of a cone, a circular or an elliptic one.
    pub fn cone_apex(&self) -> Option<Point3> {
        match self {
            Self::Cone(c) => Some(c.apex),
            Self::Nurbs(n) if n.is_cone() => Some(n.center),
            _ => None,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Plane(_) => "plane",
            Self::Extrusion(_) => "extrusion",
            Self::Cylinder(_) => "cylinder",
            Self::Cone(_) => "cone",
            Self::Sphere(_) => "sphere",
            Self::Torus(_) => "torus",
            Self::Nurbs(n) => n.kind_name(),
        }
    }
}

// ---------------------------------------------------------------------------
// Root finding
// ---------------------------------------------------------------------------

/// Real roots of `a t^2 + b t + c`, deduplicated within `scale * 1e-12`.
pub fn roots_quadratic(a: f64, b: f64, c: f64) -> Vec<f64> {
    // The coefficients carry different units (for a ray: a is dimensionless, b
    // a length, c a length squared), so no single "scale" can normalise them;
    // the old `max(|a|,|b|,|c|).max(1.0)` treated a genuine quadratic as linear
    // once c reached 1e14 (models ~1e6 across) and had an absolute floor for
    // models below 1. The invariant combinations are b^2 and 4ac.
    let mag = (b * b).max((4.0 * a * c).abs());
    if a == 0.0 {
        return if b == 0.0 { Vec::new() } else { vec![-c / b] };
    }
    // (When 4ac is negligible next to b^2 the stable form below still returns
    // both roots, -b/a and -c/b. Either a or c may be the small one: a ray that
    // starts on the surface has c = 0 and still has its far root -b/a.)
    let disc = b * b - 4.0 * a * c;
    let disc_tol = 1e-14 * mag;
    if disc < -disc_tol {
        return Vec::new();
    }
    let disc = disc.max(0.0);
    let sq = disc.sqrt();
    let q = -0.5 * (b + b.signum() * sq);
    let mut out = Vec::new();
    if q.abs() > 0.0 {
        out.push(q / a);
        out.push(c / q);
    } else {
        out.push((-b) / (2.0 * a));
    }
    let root_scale = out
        .iter()
        .fold(crate::tolerance::MIN_SCALE, |m, r| m.max(r.abs()));
    dedupe_roots(&mut out, root_scale);
    out
}

/// Real roots of `a t^4 + b t^3 + c t^2 + d t + e` (simple roots: the interval between
/// consecutive critical points is bracketed and bisected; a double root may be missed).
pub fn roots_quartic(a: f64, b: f64, c: f64, d: f64, e: f64) -> Vec<f64> {
    let scale = a.abs().max(b.abs()).max(c.abs()).max(d.abs()).max(e.abs());
    if scale == 0.0 {
        return Vec::new();
    }
    if a.abs() <= 1e-14 * scale {
        return roots_cubic(b, c, d, e);
    }
    let f = |t: f64| (((a * t + b) * t + c) * t + d) * t + e;
    // Cauchy bound.
    let bound = 1.0
        + [b, c, d, e]
            .iter()
            .map(|x| (x / a).abs())
            .fold(0.0_f64, f64::max);
    let mut pts = roots_cubic(4.0 * a, 3.0 * b, 2.0 * c, d);
    pts.retain(|t| t.abs() < bound);
    pts.sort_by(|x, y| x.partial_cmp(y).unwrap());
    let mut knots = vec![-bound];
    knots.extend(pts);
    knots.push(bound);
    let mut out = Vec::new();
    for w in knots.windows(2) {
        let (mut lo, mut hi) = (w[0], w[1]);
        let (flo, fhi) = (f(lo), f(hi));
        if flo == 0.0 {
            out.push(lo);
            continue;
        }
        if flo * fhi > 0.0 {
            continue;
        }
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            let fm = f(mid);
            if fm == 0.0 {
                lo = mid;
                hi = mid;
                break;
            }
            if (fm < 0.0) == (flo < 0.0) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        out.push(0.5 * (lo + hi));
    }
    out.dedup_by(|x, y| (*x - *y).abs() <= 1e-12 * bound);
    out
}

/// Real roots of `a t^3 + b t^2 + c t + d`.
pub fn roots_cubic(a: f64, b: f64, c: f64, d: f64) -> Vec<f64> {
    let scale = a.abs().max(b.abs()).max(c.abs()).max(d.abs()).max(1.0);
    if a.abs() <= 1e-14 * scale {
        return roots_quadratic(b, c, d);
    }
    // Depress: t = y - b/(3a)  =>  y^3 + p y + q = 0.
    let p = (3.0 * a * c - b * b) / (3.0 * a * a);
    let q = (2.0 * b * b * b - 9.0 * a * b * c + 27.0 * a * a * d) / (27.0 * a * a * a);
    let shift = -b / (3.0 * a);
    let disc = (q / 2.0).powi(2) + (p / 3.0).powi(3);
    let tol = 1e-14 * (q * q).max(p.abs().powi(3)).max(1.0);
    let mut ys = Vec::new();
    if disc > tol {
        // One real root (Cardano).
        let sq = disc.sqrt();
        let u = (-q / 2.0 + sq).cbrt();
        let v = (-q / 2.0 - sq).cbrt();
        ys.push(u + v);
    } else if disc < -tol {
        // Three real roots (trigonometric form).
        let r = (2.0 * (-p / 3.0).sqrt()).max(0.0);
        if r > 0.0 {
            let arg = (3.0 * q / (p * r)).clamp(-1.0, 1.0);
            let theta = arg.acos() / 3.0;
            for k in 0..3 {
                ys.push(r * (theta - 2.0 * std::f64::consts::PI * k as f64 / 3.0).cos());
            }
        } else {
            ys.push(0.0);
        }
    } else {
        // Repeated roots.
        let u = (-q / 2.0).cbrt();
        ys.push(2.0 * u);
        ys.push(-u);
    }
    let mut out: Vec<f64> = ys.into_iter().map(|y| y + shift).collect();
    dedupe_roots(&mut out, scale);
    out
}

fn dedupe_roots(roots: &mut Vec<f64>, scale: f64) {
    roots.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    roots.dedup_by(|a, b| (*a - *b).abs() <= 1e-12 * scale);
}

/// Distance from a point to a closed 2D segment.
pub fn point_segment_distance_2d(p: Point2, a: Point2, b: Point2) -> f64 {
    let d = b - a;
    let len2 = d.dot(d);
    if len2 <= 0.0 {
        return p.distance(a);
    }
    let t = ((p - a).dot(d) / len2).clamp(0.0, 1.0);
    p.distance(a + d * t)
}

// ---------------------------------------------------------------------------
// Affine maps: the transform rule table (spec/geometry.md section 5)
// ---------------------------------------------------------------------------
//
// One place that says how every geometric entity maps under an affine `M`. The b-rep
// transform (`Context::transform_set`) uses it face by face and edge by edge; STEP export
// and a NURBS fallback are meant to use it too. Contract for each rule:
//
//  * `Surface::transformed(M) -> (S', R)` with `S'(R(u, v)) = M S(u, v)`; `R` is an affine
//    map of the natural uv (a length-valued parameter scales with the map, an angle does not,
//    a reflection reverses an angle).
//  * `Curve3::transformed(M)` keeps the parameter: `C'(t) = M C(t)`.
//  * `Curve2::transformed(M, R, S')` keeps the parameter: `c'(t) = R(c(t))`.
//  * A face's sense flips exactly when `det(M) * det(R) < 0` (`R`'s linear part).
//
// Anything a rule cannot represent returns `Unsupported` naming the entity.

/// The linear part of an affine map and the facts the rules need about it.
#[derive(Clone, Copy, Debug)]
pub struct AffineInfo {
    /// Images of the three coordinate axes.
    pub cols: [Point3; 3],
    pub det: f64,
    /// `Some(s)` when the linear part is `s` times an orthogonal matrix (rotations,
    /// reflections, uniform scale): `s` is the length scale.
    pub similarity: Option<f64>,
}

impl AffineInfo {
    pub fn of(m: &Mat4) -> Self {
        let cols = [m.axis_x(), m.axis_y(), m.axis_z()];
        let det = cols[0].dot(cols[1].cross(cols[2]));
        let s = (cols[0].length() + cols[1].length() + cols[2].length()) / 3.0;
        let tol = 1e-9 * s;
        let similarity = (s > 0.0
            && cols.iter().all(|c| (c.length() - s).abs() <= tol)
            && cols[0].dot(cols[1]).abs() <= tol * s
            && cols[0].dot(cols[2]).abs() <= tol * s
            && cols[1].dot(cols[2]).abs() <= tol * s)
            .then_some(s);
        Self {
            cols,
            det,
            similarity,
        }
    }

    /// Image of a vector under the linear part.
    pub fn vector(&self, v: Point3) -> Point3 {
        self.cols[0] * v.x + self.cols[1] * v.y + self.cols[2] * v.z
    }

    pub fn reflects(&self) -> bool {
        self.det < 0.0
    }
}

/// An affine map of the natural uv plane: `u' = a u + b v + e`, `v' = c u + d v + f`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UvRemap {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl UvRemap {
    pub const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    pub fn diagonal(su: f64, sv: f64) -> Self {
        Self {
            a: su,
            d: sv,
            ..Self::IDENTITY
        }
    }

    pub fn apply(&self, p: Point2) -> Point2 {
        Point2::new(
            self.a * p.u + self.b * p.v + self.e,
            self.c * p.u + self.d * p.v + self.f,
        )
    }

    /// Determinant of the linear part.
    pub fn det(&self) -> f64 {
        self.a * self.d - self.b * self.c
    }

    /// `Some(s)` when the map is `uv -> s uv + offset` with `s > 0` (an arc stays an arc).
    pub fn uniform_scale(&self) -> Option<f64> {
        let ok = self.a > 0.0
            && self.b.abs() <= 1e-12 * self.a
            && self.c.abs() <= 1e-12 * self.a
            && (self.a - self.d).abs() <= 1e-12 * self.a;
        ok.then_some(self.a)
    }
}

/// True when a face's sense flips under the map: the new surface normal points against the
/// image of the old one.
pub fn sense_flips(info: &AffineInfo, remap: &UvRemap) -> bool {
    info.det * remap.det() < 0.0
}

/// Conjugate semi-diameters `(a, b)` of `c + a cos t + b sin t` in principal-axis form:
/// `(a', b', shift)` with `a' . b' = 0` and `a cos t + b sin t = a' cos(t + shift) + b' sin(t + shift)`
/// ... that is `a'`/`b'` are the principal semi-axes and the principal parameter is `t + shift`.
/// An already orthogonal pair is returned unchanged with shift 0.
pub fn principal_axes3(a: Point3, b: Point3) -> (Point3, Point3, f64) {
    let (aa, bb, ab) = (a.dot(a), b.dot(b), a.dot(b));
    if ab.abs() <= 1e-12 * (aa * bb).sqrt() {
        return (a, b, 0.0);
    }
    let phi = 0.5 * (-2.0 * ab).atan2(bb - aa);
    let (sp, cp) = phi.sin_cos();
    (a * cp + b * sp, a * (-sp) + b * cp, -phi)
}

/// `principal_axes3` in a plane.
pub fn principal_axes2(a: Point2, b: Point2) -> (Point2, Point2, f64) {
    let (aa, bb, ab) = (a.dot(a), b.dot(b), a.dot(b));
    if ab.abs() <= 1e-12 * (aa * bb).sqrt() {
        return (a, b, 0.0);
    }
    let phi = 0.5 * (-2.0 * ab).atan2(bb - aa);
    let (sp, cp) = phi.sin_cos();
    (a * cp + b * sp, a * (-sp) + b * cp, -phi)
}

fn map_dir(info: &AffineInfo, v: Point3, s: f64) -> Point3 {
    info.vector(v) / s
}

impl Surface {
    /// The surface mapped by `m` and the uv map relating the new natural parameters to the
    /// old ones: `S'(R(u, v)) = M S(u, v)`.
    pub fn transformed(&self, m: &Mat4) -> Result<(Surface, UvRemap)> {
        self.transformed_in(m, None)
    }

    /// `transformed`, given the range of `v` the faces on this surface use. A cylinder
    /// stretched into an elliptic cylinder becomes a finite `Extrusion`, which needs it.
    pub fn transformed_in(
        &self,
        m: &Mat4,
        v_range: Option<(f64, f64)>,
    ) -> Result<(Surface, UvRemap)> {
        let info = AffineInfo::of(m);
        if !info.det.is_finite() || info.det == 0.0 {
            return unsupported("a singular map has no image surface");
        }
        let tau = std::f64::consts::TAU;
        let flip_u = if info.reflects() {
            // perp' = axis' x ref' reverses: the new angle runs the other way round
            (-1.0, tau)
        } else {
            (1.0, 0.0)
        };
        match self {
            Self::Plane(p) => {
                let lu = info.vector(p.u_dir);
                let lv = info.vector(p.v_dir);
                let su = lu.length();
                let u = lu.normalize().ok_or_else(|| {
                    JefScadError::Unsupported("a map collapses a plane direction".into())
                })?;
                let mut along = lv.dot(u);
                if along.abs() <= 1e-13 * lv.length() {
                    along = 0.0;
                }
                let w = lv - u * along;
                let sv = w.length();
                let v = w
                    .normalize()
                    .ok_or_else(|| JefScadError::Unsupported("a map collapses a plane".into()))?;
                let remap = UvRemap {
                    a: su,
                    b: along,
                    c: 0.0,
                    d: sv,
                    e: 0.0,
                    f: 0.0,
                };
                Ok((
                    Self::Plane(Plane {
                        p0: m.transform_point(p.p0),
                        u_dir: u,
                        v_dir: v,
                    }),
                    remap,
                ))
            }
            Self::Extrusion(e) => {
                let (lu, lv, ld) = (
                    info.vector(e.u_dir),
                    info.vector(e.v_dir),
                    info.vector(e.dir),
                );
                let (nu, nd) = (lu.length(), ld.length());
                if !(nu > 0.0 && nd > 0.0)
                    || ld.dot(lu).abs() > 1e-9 * nd * nu
                    || ld.dot(lv).abs() > 1e-9 * nd * lv.length()
                {
                    return unsupported(
                        "a map that makes an extrusion oblique (its direction no longer perpendicular \
                         to the profile plane)",
                    );
                }
                let u = lu / nu;
                let a12 = lv.dot(u);
                let w = lv - u * a12;
                let a22 = w.length();
                if !(a22 > 1e-12 * nu) {
                    return unsupported("a map collapses the profile plane of an extrusion");
                }
                let a12 = if a12.abs() <= 1e-12 * nu { 0.0 } else { a12 };
                let (profile, shift) = e.profile.mapped(nu, a12, a22)?;
                Ok((
                    Self::Extrusion(Extrusion {
                        profile,
                        origin: m.transform_point(e.origin),
                        u_dir: u,
                        v_dir: w / a22,
                        dir: ld / nd,
                        height: e.height * nd,
                    }),
                    UvRemap {
                        e: shift,
                        ..UvRemap::diagonal(1.0, nd)
                    },
                ))
            }
            Self::Cylinder(c) => {
                let perp = c.axis.cross(c.ref_dir);
                let (lr, lp, la) = (
                    info.vector(c.ref_dir),
                    info.vector(perp),
                    info.vector(c.axis),
                );
                let (nr, np, na) = (lr.length(), lp.length(), la.length());
                if !(nr > 0.0 && np > 0.0 && na > 0.0)
                    || la.dot(lr).abs() > 1e-9 * na * nr
                    || la.dot(lp).abs() > 1e-9 * na * np
                {
                    return unsupported(
                        "non-uniform scale of a cylinder (the map shears its axis against its cross-section)",
                    );
                }
                let axis = la / na;
                // the cross-section's conjugate semi-diameters and its principal axes
                let (pa, pb, shift) = principal_axes3(lr * c.radius, lp * c.radius);
                let (ra, rb) = (pa.length(), pb.length());
                if (ra - rb).abs() <= 1e-9 * ra {
                    let ref_dir = pa / ra;
                    let flip = if axis.cross(ref_dir).dot(pb) < 0.0 {
                        (-1.0, tau)
                    } else {
                        (1.0, 0.0)
                    };
                    return Ok((
                        Self::Cylinder(Cylinder {
                            p0: m.transform_point(c.p0),
                            axis,
                            ref_dir,
                            radius: ra,
                        }),
                        UvRemap {
                            a: flip.0,
                            e: flip.1,
                            d: na,
                            ..UvRemap::IDENTITY
                        },
                    ));
                }
                // an elliptic cylinder: a finite extrusion over the range of `v` in use
                let Some((v0, v1)) = v_range else {
                    return unsupported(
                        "non-uniform scale of a cylinder (the height range is unknown)",
                    );
                };
                let ellipse = Ellipse2 {
                    center: Point2::new(0.0, 0.0),
                    rx: ra,
                    ry: rb,
                    rot: 0.0,
                    t0: shift,
                    t1: tau + shift,
                };
                Ok((
                    Self::Extrusion(Extrusion {
                        profile: Profile2::Ellipse(ellipse),
                        origin: m.transform_point(c.p0) + axis * (na * v0),
                        // the principal axes of the section: the angle becomes the
                        // eccentric anomaly of the profile, shifted
                        u_dir: pa / ra,
                        v_dir: pb / rb,
                        dir: axis,
                        height: na * (v1 - v0),
                    }),
                    UvRemap {
                        e: shift,
                        d: na,
                        f: -na * v0,
                        ..UvRemap::IDENTITY
                    },
                ))
            }
            Self::Cone(c) => {
                let circular = AxisFrame::of(&info, c.axis, c.ref_dir, "cone")
                    .ok()
                    .filter(|f| f.circular());
                let Some(f) = circular else {
                    // Any other affine map makes an elliptic cone (gap 4 run 2): the
                    // rational NURBS surface in the cone's uv, `v` unchanged, so every
                    // pcurve carries over (the angle reverses under a reflection).
                    let perp = c.axis.cross(c.ref_dir);
                    let k = c.half_angle.tan();
                    let range = v_range
                        .filter(|r| r.0.is_finite() && r.1.is_finite() && r.1 > r.0)
                        .ok_or_else(|| {
                            JefScadError::Unsupported(
                                "non-uniform scale of a cone (the range of its faces is unknown)"
                                    .into(),
                            )
                        })?;
                    let source = crate::nurbs::NurbsSurface::cone(
                        c.apex,
                        [c.ref_dir * k, perp * k, c.axis],
                        range,
                    );
                    let (image, flip) =
                        source.mapped(m.transform_point(c.apex), |v| info.vector(v));
                    debug_assert_eq!(flip, info.reflects());
                    return Ok((
                        Self::Nurbs(image),
                        UvRemap {
                            a: flip_u.0,
                            e: flip_u.1,
                            ..UvRemap::IDENTITY
                        },
                    ));
                };
                let flip = if f.reversed { (-1.0, tau) } else { (1.0, 0.0) };
                Ok((
                    Self::Cone(Cone {
                        apex: m.transform_point(c.apex),
                        axis: f.axis,
                        ref_dir: f.ref_dir,
                        half_angle: (c.half_angle.tan() * f.nr / f.na).atan(),
                    }),
                    UvRemap {
                        a: flip.0,
                        e: flip.1,
                        d: f.na,
                        ..UvRemap::IDENTITY
                    },
                ))
            }
            Self::Sphere(sp) if info.similarity.is_none() => {
                // Any other affine map makes an ellipsoid: the rational NURBS surface in
                // the sphere's uv, so every pcurve carries over (the longitude reverses
                // under a reflection, as below).
                let perp = sp.axis.cross(sp.ref_dir);
                let source = crate::nurbs::NurbsSurface::ellipsoid(
                    sp.center,
                    [
                        sp.ref_dir * sp.radius,
                        perp * sp.radius,
                        sp.axis * sp.radius,
                    ],
                );
                let (image, flip) = source.mapped(m.transform_point(sp.center), |v| info.vector(v));
                debug_assert_eq!(flip, info.reflects());
                Ok((
                    Self::Nurbs(image),
                    UvRemap {
                        a: flip_u.0,
                        e: flip_u.1,
                        ..UvRemap::IDENTITY
                    },
                ))
            }
            Self::Nurbs(n) => {
                let (image, flip) = n.mapped(m.transform_point(n.center), |v| info.vector(v));
                debug_assert_eq!(flip, info.reflects());
                Ok((
                    Self::Nurbs(image),
                    UvRemap {
                        a: flip_u.0,
                        e: flip_u.1,
                        ..UvRemap::IDENTITY
                    },
                ))
            }
            Self::Sphere(sp) => {
                let s = similarity_or_err(&info, "sphere")?;
                Ok((
                    Self::Sphere(Sphere {
                        center: m.transform_point(sp.center),
                        axis: map_dir(&info, sp.axis, s),
                        ref_dir: map_dir(&info, sp.ref_dir, s),
                        radius: sp.radius * s,
                    }),
                    UvRemap {
                        a: flip_u.0,
                        e: flip_u.1,
                        ..UvRemap::IDENTITY
                    },
                ))
            }
            Self::Torus(t) if info.similarity.is_none() => {
                // Any other affine map makes an elliptic torus (gap 4 run 2): the rational
                // NURBS surface in the torus's uv.
                if !(t.minor_radius > 0.0 && t.minor_radius < t.major_radius) {
                    return unsupported(
                        "non-uniform scale of a horn or spindle torus is not supported",
                    );
                }
                let perp = t.axis.cross(t.ref_dir);
                let r = t.major_radius;
                let source = crate::nurbs::NurbsSurface::torus(
                    t.center,
                    [t.ref_dir * r, perp * r, t.axis * r],
                    t.minor_radius / r,
                    t.v_mid,
                );
                let (image, flip) = source.mapped(m.transform_point(t.center), |v| info.vector(v));
                debug_assert_eq!(flip, info.reflects());
                Ok((
                    Self::Nurbs(image),
                    UvRemap {
                        a: flip_u.0,
                        e: flip_u.1,
                        ..UvRemap::IDENTITY
                    },
                ))
            }
            Self::Torus(t) => {
                let s = similarity_or_err(&info, "torus")?;
                Ok((
                    Self::Torus(Torus {
                        center: m.transform_point(t.center),
                        axis: map_dir(&info, t.axis, s),
                        ref_dir: map_dir(&info, t.ref_dir, s),
                        major_radius: t.major_radius * s,
                        minor_radius: t.minor_radius * s,
                        v_mid: t.v_mid,
                    }),
                    UvRemap {
                        a: flip_u.0,
                        e: flip_u.1,
                        ..UvRemap::IDENTITY
                    },
                ))
            }
        }
    }
}

/// The images of a revolution surface's frame (`ref_dir`, `perp = axis x ref_dir`, `axis`)
/// when they stay mutually orthogonal (a map that is diagonal in that frame).
struct AxisFrame {
    ref_dir: Point3,
    axis: Point3,
    nr: f64,
    np: f64,
    na: f64,
    /// `axis' x ref_dir'` points against the image of `perp`: the angle runs backwards.
    reversed: bool,
}

impl AxisFrame {
    fn of(info: &AffineInfo, axis: Point3, ref_dir: Point3, what: &str) -> Result<Self> {
        let perp = axis.cross(ref_dir);
        let (lr, lp, la) = (info.vector(ref_dir), info.vector(perp), info.vector(axis));
        let (nr, np, na) = (lr.length(), lp.length(), la.length());
        let orth = |a: Point3, b: Point3, na: f64, nb: f64| a.dot(b).abs() <= 1e-9 * na * nb;
        if !(nr > 0.0 && np > 0.0 && na > 0.0)
            || !orth(lr, lp, nr, np)
            || !orth(lr, la, nr, na)
            || !orth(lp, la, np, na)
        {
            return unsupported(format!(
                "non-uniform scale of a {what} (the map is not diagonal in its frame: it shears it)"
            ));
        }
        let (ref_dir, perp, axis) = (lr / nr, lp / np, la / na);
        Ok(Self {
            reversed: axis.cross(ref_dir).dot(perp) < 0.0,
            ref_dir,
            axis,
            nr,
            np,
            na,
        })
    }

    /// The radial scale is the same in every direction: a cylinder stays a cylinder.
    fn circular(&self) -> bool {
        (self.nr - self.np).abs() <= 1e-9 * self.nr
    }
}

impl Profile2 {
    /// The profile mapped by `p -> (a11 p.u + a12 p.v, a22 p.v)` (with `a11, a22 > 0`) and the
    /// shift of its parameter: `P'(t + shift) = A P(t)`. A circle or ellipse whose conjugate
    /// images are not orthogonal has its principal axes elsewhere, which shifts the parameter.
    pub fn mapped(&self, a11: f64, a12: f64, a22: f64) -> Result<(Profile2, f64)> {
        let lin = |v: Point2| Point2::new(a11 * v.u + a12 * v.v, a22 * v.v);
        let pt = lin;
        let conformal = a12 == 0.0 && (a11 - a22).abs() <= 1e-12 * a11;
        let conic = |center: Point2, a: Point2, b: Point2, t0: f64, t1: f64| {
            let (pa, pb, shift) = principal_axes2(lin(a), lin(b));
            (
                Profile2::Ellipse(Ellipse2 {
                    center: pt(center),
                    rx: pa.length(),
                    ry: pb.length(),
                    rot: pa.v.atan2(pa.u),
                    t0: t0 + shift,
                    t1: t1 + shift,
                }),
                shift,
            )
        };
        Ok(match *self {
            Self::Line(l) => (
                Self::Line(Line2 {
                    p0: pt(l.p0),
                    p1: pt(l.p1),
                }),
                0.0,
            ),
            Self::Quad(q) => (
                Self::Quad(QuadBezier2 {
                    p0: pt(q.p0),
                    p1: pt(q.p1),
                    p2: pt(q.p2),
                }),
                0.0,
            ),
            Self::Cubic(c) => (
                Self::Cubic(CubicBezier2 {
                    p0: pt(c.p0),
                    p1: pt(c.p1),
                    p2: pt(c.p2),
                    p3: pt(c.p3),
                }),
                0.0,
            ),
            Self::Arc(a) if conformal => (
                Self::Arc(Arc2 {
                    center: pt(a.center),
                    radius: a.radius * a11,
                    ..a
                }),
                0.0,
            ),
            Self::Arc(a) => conic(
                a.center,
                Point2::new(a.radius, 0.0),
                Point2::new(0.0, a.radius),
                a.t0,
                a.t1,
            ),
            Self::Ellipse(e) if conformal => (
                Self::Ellipse(Ellipse2 {
                    center: pt(e.center),
                    rx: e.rx * a11,
                    ry: e.ry * a11,
                    ..e
                }),
                0.0,
            ),
            Self::Ellipse(e) => {
                let (ax, ay) = e.axes();
                conic(e.center, ax * e.rx, ay * e.ry, e.t0, e.t1)
            }
        })
    }
}

fn similarity_or_err(info: &AffineInfo, what: &str) -> Result<f64> {
    info.similarity
        .ok_or_else(|| JefScadError::Unsupported(format!("non-uniform scale of a {what}")))
}

impl Profile2 {
    /// The profile scaled by `s` about the origin of its plane.
    pub fn scaled(&self, s: f64) -> Profile2 {
        match *self {
            Self::Line(l) => Self::Line(Line2 {
                p0: l.p0 * s,
                p1: l.p1 * s,
            }),
            Self::Arc(a) => Self::Arc(Arc2 {
                center: a.center * s,
                radius: a.radius * s,
                ..a
            }),
            Self::Ellipse(e) => Self::Ellipse(Ellipse2 {
                center: e.center * s,
                rx: e.rx * s,
                ry: e.ry * s,
                ..e
            }),
            Self::Quad(q) => Self::Quad(QuadBezier2 {
                p0: q.p0 * s,
                p1: q.p1 * s,
                p2: q.p2 * s,
            }),
            Self::Cubic(c) => Self::Cubic(CubicBezier2 {
                p0: c.p0 * s,
                p1: c.p1 * s,
                p2: c.p2 * s,
                p3: c.p3 * s,
            }),
        }
    }
}

impl Ellipse3 {
    /// The ellipse mapped by `m` and the shift of its parameter: `C'(t + shift) = M C(t)`.
    /// The images of the two semi-axes are conjugate semi-diameters; when they are not
    /// orthogonal the principal axes are found and the parameter shifts.
    pub fn transformed_shifted(&self, m: &Mat4) -> Result<(Ellipse3, f64)> {
        let info = AffineInfo::of(m);
        let second = self.normal.cross(self.ref_dir);
        let a = info.vector(self.ref_dir) * self.a;
        let b = info.vector(second) * self.b;
        if !(a.length() > 0.0 && b.length() > 0.0) {
            return unsupported("a map collapses an ellipse");
        }
        let (pa, pb, shift) = principal_axes3(a, b);
        let (la, lb) = (pa.length(), pb.length());
        let ref_dir = pa / la;
        let second_dir = pb / lb;
        Ok((
            Ellipse3 {
                center: m.transform_point(self.center),
                normal: ref_dir.cross(second_dir),
                ref_dir,
                a: la,
                b: lb,
            },
            shift,
        ))
    }

    /// The ellipse mapped by `m`, with the same parameter (an error if that needs a shift).
    pub fn transformed(&self, m: &Mat4) -> Result<Ellipse3> {
        let (e, shift) = self.transformed_shifted(m)?;
        if shift != 0.0 {
            return unsupported(
                "a non-uniform map turns a conic's axes oblique (a parameter shift is needed)",
            );
        }
        Ok(e)
    }
}

impl SsiCurve3 {
    /// The curve mapped by `m` and the shift of its parameter (`t0`, `t1` move with it).
    pub fn transformed_shifted(&self, m: &Mat4) -> Result<(SsiCurve3, f64)> {
        let (kind, shift) = match self.kind {
            SsiKind::Line(l) => (
                SsiKind::Line(Line3 {
                    p0: m.transform_point(l.p0),
                    p1: m.transform_point(l.p1),
                }),
                0.0,
            ),
            SsiKind::Ellipse(e) => {
                let (e2, shift) = e.transformed_shifted(m)?;
                (SsiKind::Ellipse(e2), shift)
            }
        };
        Ok((
            SsiCurve3 {
                kind,
                t0: self.t0 + shift,
                t1: self.t1 + shift,
            },
            shift,
        ))
    }

    pub fn transformed(&self, m: &Mat4) -> Result<SsiCurve3> {
        let (c, shift) = self.transformed_shifted(m)?;
        if shift != 0.0 {
            return unsupported(
                "a non-uniform map turns a conic's axes oblique (a parameter shift is needed)",
            );
        }
        Ok(c)
    }
}

impl NumericCurve {
    /// One of the curve's two surfaces mapped by `m` (the curve corrects its points
    /// against them). A cylinder stretched into an elliptic one is a finite extrusion over
    /// the heights the curve's nodes reach, with a margin.
    fn surface_copy_transformed(&self, surface: &Surface, m: &Mat4) -> Result<Surface> {
        let range = match surface {
            Surface::Cylinder(c) => {
                let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                for n in &self.nodes {
                    let v = (n.point - c.p0).dot(c.axis);
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
                let margin = 0.1 * (hi - lo).max(c.radius);
                Some((lo - margin, hi + margin))
            }
            _ => None,
        };
        Ok(surface.transformed_in(m, range)?.0)
    }

    /// The curve mapped by `m`: nodes move, the parameter stays (it is a node index along
    /// the polyline, not a length that anything downstream relies on).
    pub fn transformed(&self, m: &Mat4) -> Result<NumericCurve> {
        let surface_a = self.surface_copy_transformed(&self.surface_a, m)?;
        let surface_b = self.surface_copy_transformed(&self.surface_b, m)?;
        // The curve corrects its points against the two surfaces, and the closest point on an
        // elliptic wall is only found to about 1e-5: the pcurves of such a curve would not
        // round-trip. Similarities keep the surface kinds, so they are exact.
        for s in [&surface_a, &surface_b] {
            if let Surface::Extrusion(e) = s
                && !matches!(e.profile, Profile2::Line(_) | Profile2::Arc(_))
                && AffineInfo::of(m).similarity.is_none()
            {
                return unsupported(
                    "non-uniform scale of a curved-curved intersection curve on an elliptic wall",
                );
            }
        }
        Ok(NumericCurve {
            surface_a,
            surface_b,
            seed: m.transform_point(self.seed),
            closed: self.closed,
            nodes: self
                .nodes
                .iter()
                .map(|n| crate::numeric::NumericNode {
                    t: n.t,
                    point: m.transform_point(n.point),
                })
                .collect(),
        })
    }
}

impl Curve3 {
    /// The curve mapped by `m`, with the same parameter: `C'(t) = M C(t)` (an error if the
    /// image conic needs a parameter shift).
    pub fn transformed(&self, m: &Mat4) -> Result<Curve3> {
        let (c, shift) = self.transformed_shifted(m)?;
        if shift != 0.0 {
            return unsupported(
                "non-uniform scale of a circular arc turns its axes oblique (a parameter shift is needed)",
            );
        }
        Ok(c)
    }

    /// The curve mapped by `m` and the shift of its parameter: `C'(t + shift) = M C(t)`. The
    /// shift is 0 for everything except a conic whose conjugate images are not orthogonal;
    /// the caller moves the edge's `t0`, `t1` and the coedges' pcurves by it.
    pub fn transformed_shifted(&self, m: &Mat4) -> Result<(Curve3, f64)> {
        let info = AffineInfo::of(m);
        Ok(match self {
            Self::Line(l) => (
                Self::Line(Line3 {
                    p0: m.transform_point(l.p0),
                    p1: m.transform_point(l.p1),
                }),
                0.0,
            ),
            Self::Quad(q) => (
                Self::Quad(QuadBezier3 {
                    p0: m.transform_point(q.p0),
                    p1: m.transform_point(q.p1),
                    p2: m.transform_point(q.p2),
                }),
                0.0,
            ),
            Self::Cubic(c) => (
                Self::Cubic(CubicBezier3 {
                    p0: m.transform_point(c.p0),
                    p1: m.transform_point(c.p1),
                    p2: m.transform_point(c.p2),
                    p3: m.transform_point(c.p3),
                }),
                0.0,
            ),
            Self::Arc(a) => {
                // The images of `ref_dir` and `perp` are conjugate semi-diameters: an arc
                // (equal lengths, orthogonal) or an ellipse, with a parameter shift when they
                // are not orthogonal.
                let perp = a.axis.cross(a.ref_dir);
                let (lr, lp) = (info.vector(a.ref_dir), info.vector(perp));
                if !(lr.length() > 0.0 && lp.length() > 0.0) {
                    return unsupported("a map collapses a circular arc");
                }
                let (pa, pb, shift) = principal_axes3(lr * a.radius, lp * a.radius);
                let (la, lb) = (pa.length(), pb.length());
                let (rd, sd) = (pa / la, pb / lb);
                let center = m.transform_point(a.center);
                if (la - lb).abs() <= 1e-9 * la {
                    (
                        Self::Arc(Arc3 {
                            center,
                            ref_dir: rd,
                            axis: rd.cross(sd),
                            radius: la,
                            t0: a.t0 + shift,
                            t1: a.t1 + shift,
                        }),
                        shift,
                    )
                } else {
                    (
                        Self::Ssi(SsiCurve3 {
                            kind: SsiKind::Ellipse(Ellipse3 {
                                center,
                                normal: rd.cross(sd),
                                ref_dir: rd,
                                a: la,
                                b: lb,
                            }),
                            t0: a.t0 + shift,
                            t1: a.t1 + shift,
                        }),
                        shift,
                    )
                }
            }
            Self::Ssi(c) => {
                let (c2, shift) = c.transformed_shifted(m)?;
                (Self::Ssi(c2), shift)
            }
            Self::Numeric(n) => (Self::Numeric(Arc::new(n.transformed(m)?)), 0.0),
        })
    }
}

impl Curve2 {
    /// The pcurve of the same edge on the mapped face: `c'(t + shift) = R(c(t))`, where
    /// `shift` is the shift of the edge's parameter (0 unless a conic's axes turned oblique).
    /// `new_surface` is the face's mapped surface (projected pcurves are rebuilt on it).
    pub fn transformed(
        &self,
        m: &Mat4,
        r: &UvRemap,
        new_surface: &Surface,
        shift: f64,
    ) -> Result<Curve2> {
        let lin = |v: Point2| Point2::new(r.a * v.u + r.b * v.v, r.c * v.u + r.d * v.v);
        // `P(t) = Q0 + t d` stays a line of the new parameter: `Q0 - shift d + t' d`.
        let line = |p0: Point2, p1: Point2| {
            let d = lin(p1 - p0);
            let q0 = r.apply(p0) - d * shift;
            Curve2::Line(Line2 { p0: q0, p1: q0 + d })
        };
        // a conic `c + a cos t + b sin t` of the old parameter, in the new one
        let conic = |center: Point2, a: Point2, b: Point2, t0: f64, t1: f64| -> Result<Curve2> {
            let (a3, b3) = (lin(a), lin(b));
            let (s, c) = shift.sin_cos();
            // t = t' - shift: cos t = cos t' cos s + sin t' sin s, ...
            let a4 = a3 * c - b3 * s;
            let b4 = a3 * s + b3 * c;
            let (la, lb) = (a4.length(), b4.length());
            if a4.dot(b4).abs() > 1e-7 * la * lb {
                return unsupported(
                    "a conic pcurve whose axes are not principal after the map and the shift",
                );
            }
            if a4.cross(b4) <= 0.0 {
                return unsupported("a conic pcurve under a uv map that reverses its orientation");
            }
            Ok(Curve2::Ellipse(Ellipse2 {
                center: r.apply(center),
                rx: la,
                ry: lb,
                rot: a4.v.atan2(a4.u),
                t0: t0 + shift,
                t1: t1 + shift,
            }))
        };
        Ok(match self {
            Self::Line(l) => line(l.p0, l.p1),
            Self::Quad(_) | Self::Cubic(_) if shift != 0.0 => {
                return unsupported("a Bezier pcurve on an edge whose parameter shifts");
            }
            Self::Quad(q) => Self::Quad(QuadBezier2 {
                p0: r.apply(q.p0),
                p1: r.apply(q.p1),
                p2: r.apply(q.p2),
            }),
            Self::Cubic(c) => Self::Cubic(CubicBezier2 {
                p0: r.apply(c.p0),
                p1: r.apply(c.p1),
                p2: r.apply(c.p2),
                p3: r.apply(c.p3),
            }),
            Self::Arc(a) => {
                if shift == 0.0
                    && let Some(s) = r.uniform_scale()
                {
                    Self::Arc(Arc2 {
                        center: r.apply(a.center),
                        radius: a.radius * s,
                        ..*a
                    })
                } else {
                    conic(
                        a.center,
                        Point2::new(a.radius, 0.0),
                        Point2::new(0.0, a.radius),
                        a.t0,
                        a.t1,
                    )?
                }
            }
            Self::Ellipse(e) => {
                if shift == 0.0
                    && let Some(s) = r.uniform_scale()
                {
                    Self::Ellipse(Ellipse2 {
                        center: r.apply(e.center),
                        rx: e.rx * s,
                        ry: e.ry * s,
                        ..*e
                    })
                } else {
                    let (ax, ay) = e.axes();
                    conic(e.center, ax * e.rx, ay * e.ry, e.t0, e.t1)?
                }
            }
            Self::Ssi(p) => {
                let surface = ProjectSurface::from_surface(new_surface).ok_or_else(|| {
                    JefScadError::Unsupported("a projected pcurve on this surface".into())
                })?;
                let (curve, _) = p.curve.transformed_shifted(m)?;
                Self::Ssi(SsiPcurve2 { surface, curve })
            }
            Self::Numeric(p) => {
                if shift != 0.0 {
                    return unsupported("a numeric pcurve on an edge whose parameter shifts");
                }
                let surface = ProjectSurface::from_surface(new_surface).ok_or_else(|| {
                    JefScadError::Unsupported("a projected pcurve on this surface".into())
                })?;
                let curve = Arc::new(p.curve.transformed(m)?);
                // The seam branch belongs to the face's side of the chart: it stays under a map
                // that keeps the angle, and follows the mapped mid point under one that
                // reverses it (the left half of the chart becomes the right half).
                let u_shift = if r.a > 0.0 {
                    p.u_shift
                } else {
                    let (t0, t1) = p.domain();
                    let mid = r.apply(p.eval(0.5 * (t0 + t1)));
                    if mid.u > std::f64::consts::PI {
                        std::f64::consts::TAU
                    } else {
                        0.0
                    }
                };
                Self::Numeric(NumericPcurve2 {
                    surface,
                    curve,
                    u_shift,
                })
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() <= eps
    }

    fn cubic(p: [(f64, f64); 4]) -> Curve2 {
        let [p0, p1, p2, p3] = p.map(|(u, v)| Point2::new(u, v));
        Curve2::Cubic(CubicBezier2 { p0, p1, p2, p3 })
    }

    /// Gap 1: a point offset by `d` along the normal at `t` (inside the range and past
    /// its ends) comes back with that `t` and that signed distance, for every kind.
    #[test]
    fn closest_unbounded_inverts_a_normal_offset() {
        let pt = Point2::new;
        let profiles = [
            Profile2::Arc(Arc2 {
                center: pt(0.5, 0.0),
                radius: 0.4,
                t0: -1.5,
                t1: 1.5,
            }),
            Profile2::Ellipse(Ellipse2 {
                center: pt(0.1, -0.2),
                rx: 0.9,
                ry: 0.5,
                rot: 0.3,
                t0: 0.0,
                t1: std::f64::consts::PI,
            }),
            Profile2::Quad(QuadBezier2 {
                p0: pt(-0.8, -0.4),
                p1: pt(0.0, -0.6),
                p2: pt(0.8, -0.4),
            }),
            Profile2::Cubic(CubicBezier2 {
                p0: pt(-0.8, -0.4),
                p1: pt(-0.3, -0.6),
                p2: pt(0.3, -0.2),
                p3: pt(0.8, -0.4),
            }),
        ];
        for profile in profiles {
            let (t0, t1) = profile.domain();
            for f in [-0.1, 0.0, 0.3, 0.5, 0.9, 1.1] {
                let t = t0 + (t1 - t0) * f;
                let d1 = profile.dt(t);
                let n = Point2::new(d1.v, -d1.u) * (1.0 / d1.length());
                for d in [-0.02, 0.0, 0.03] {
                    let q = profile.eval(t) + n * d;
                    let (tt, foot, _, dd) = profile.closest_unbounded(q).unwrap();
                    assert!(approx(tt, t, 1e-9), "{profile:?} t {t} -> {tt}");
                    assert!(approx(dd, d, 1e-12), "{profile:?} d {d} -> {dd}");
                    assert!(foot.distance(profile.eval(t)) <= 1e-9);
                }
            }
        }
    }

    #[test]
    fn cubic_signed_area_matches_the_closed_form() {
        // (0,0) -> (3,0) over (0,2), (3,2): x = 9t² - 6t³, y = 6t(1-t).
        // Closed by the base line (zero contribution on y = 0), the contour
        // encloses ∫ y dx = 108/30 = 3.6, traversed clockwise.
        let cw = cubic([(0.0, 0.0), (0.0, 2.0), (3.0, 2.0), (3.0, 0.0)]);
        assert!(
            approx(cw.signed_area(), -3.6, 1e-12),
            "{}",
            cw.signed_area()
        );
        let ccw = cubic([(3.0, 0.0), (3.0, 2.0), (0.0, 2.0), (0.0, 0.0)]);
        assert!(
            approx(ccw.signed_area(), 3.6, 1e-12),
            "{}",
            ccw.signed_area()
        );
        // A cubic that is a straight line contributes exactly ½ p0 × p3.
        let (a, b) = ((1.0, 2.0), (4.0, -1.0));
        let straight = cubic([a, (2.0, 1.0), (3.0, 0.0), b]);
        assert!(approx(
            straight.signed_area(),
            0.5 * Point2::new(1.0, 2.0).cross(Point2::new(4.0, -1.0)),
            1e-12
        ));
        // Degree-elevated quadratic: same area as the quadratic it came from.
        let q = Curve2::Quad(QuadBezier2 {
            p0: Point2::new(3.0, 0.0),
            p1: Point2::new(1.5, 2.0),
            p2: Point2::new(0.0, 0.0),
        });
        let elev = cubic([(3.0, 0.0), (2.0, 4.0 / 3.0), (1.0, 4.0 / 3.0), (0.0, 0.0)]);
        assert!(approx(elev.signed_area(), q.signed_area(), 1e-12));
    }

    #[test]
    fn line_eval_and_derivative() {
        let l = Curve2::line(Point2::new(1.0, 2.0), Point2::new(4.0, 6.0));
        assert_eq!(l.eval(0.0), Point2::new(1.0, 2.0));
        assert_eq!(l.eval(1.0), Point2::new(4.0, 6.0));
        assert_eq!(l.dt(0.5), Point2::new(3.0, 4.0));
    }

    #[test]
    fn arc_eval_and_bbox() {
        let a = Curve2::Arc(Arc2 {
            center: Point2::new(0.0, 0.0),
            radius: 2.0,
            t0: 0.0,
            t1: std::f64::consts::PI,
        });
        let p = a.eval(0.0);
        assert!(p.distance(Point2::new(2.0, 0.0)) < 1e-12);
        let (lo, hi) = a.bbox();
        assert!(approx(lo.u, -2.0, 1e-9) && approx(lo.v, 0.0, 1e-9));
        assert!(approx(hi.u, 2.0, 1e-9) && approx(hi.v, 2.0, 1e-9));
        // dt is tangent: perpendicular to the radius at the midpoint.
        let t = std::f64::consts::FRAC_PI_2;
        assert!(a.eval(t).dot(a.dt(t)).abs() < 1e-12);
    }

    #[test]
    fn bezier_endpoints_and_derivatives() {
        let q = Curve2::Quad(QuadBezier2 {
            p0: Point2::new(0.0, 0.0),
            p1: Point2::new(1.0, 2.0),
            p2: Point2::new(2.0, 0.0),
        });
        assert_eq!(q.eval(0.0), Point2::new(0.0, 0.0));
        assert_eq!(q.eval(1.0), Point2::new(2.0, 0.0));
        assert_eq!(q.dt(0.0), Point2::new(2.0, 4.0));
        assert_eq!(q.dt(1.0), Point2::new(2.0, -4.0));

        let c = Curve2::Cubic(CubicBezier2 {
            p0: Point2::new(0.0, 0.0),
            p1: Point2::new(0.0, 1.0),
            p2: Point2::new(1.0, 1.0),
            p3: Point2::new(1.0, 0.0),
        });
        assert_eq!(c.eval(0.0), Point2::new(0.0, 0.0));
        assert_eq!(c.eval(1.0), Point2::new(1.0, 0.0));
        assert_eq!(c.dt(0.0), Point2::new(0.0, 3.0));
    }

    #[test]
    fn bbox_contains_samples() {
        let curves = [
            Curve2::Quad(QuadBezier2 {
                p0: Point2::new(0.0, 0.0),
                p1: Point2::new(1.0, 3.0),
                p2: Point2::new(2.0, 0.0),
            }),
            Curve2::Cubic(CubicBezier2 {
                p0: Point2::new(0.0, 0.0),
                p1: Point2::new(0.0, 2.0),
                p2: Point2::new(2.0, 3.0),
                p3: Point2::new(3.0, 0.0),
            }),
        ];
        for c in &curves {
            let (lo, hi) = c.bbox();
            for i in 0..=20 {
                let p = c.eval(i as f64 / 20.0);
                assert!(p.u >= lo.u - 1e-12 && p.u <= hi.u + 1e-12);
                assert!(p.v >= lo.v - 1e-12 && p.v <= hi.v + 1e-12);
            }
        }
    }

    #[test]
    fn quadratic_area_matches_triangle_for_collinear_chord() {
        // A quadratic whose chord endpoints are collinear with its control point.
        let q = Curve2::Quad(QuadBezier2 {
            p0: Point2::new(0.0, 0.0),
            p1: Point2::new(1.0, 0.0),
            p2: Point2::new(2.0, 0.0),
        });
        assert!(q.signed_area().abs() < 1e-12);
    }

    #[test]
    fn closed_cubic_area_matches_triangle() {
        // A cubic that traces a straight closed triangle edge contributes 0.
        let c = Curve2::Cubic(CubicBezier2 {
            p0: Point2::new(0.0, 0.0),
            p1: Point2::new(1.0, 0.0),
            p2: Point2::new(2.0, 0.0),
            p3: Point2::new(3.0, 0.0),
        });
        assert!(c.signed_area().abs() < 1e-12);
    }

    #[test]
    fn square_area_via_lines() {
        let pts = [
            Point2::new(0.0, 0.0),
            Point2::new(2.0, 0.0),
            Point2::new(2.0, 3.0),
            Point2::new(0.0, 3.0),
        ];
        let mut area = 0.0;
        for i in 0..4 {
            area += Curve2::line(pts[i], pts[(i + 1) % 4]).signed_area();
        }
        assert!(approx(area, 6.0, 1e-12));
    }

    #[test]
    fn closest_point_on_line_and_bezier() {
        let l = Curve2::line(Point2::new(0.0, 0.0), Point2::new(4.0, 0.0));
        let (t, d) = l.closest_point(Point2::new(2.0, 3.0));
        assert!(approx(t, 0.5, 1e-12) && approx(d, 3.0, 1e-12));
        let q = Curve2::Quad(QuadBezier2 {
            p0: Point2::new(0.0, 0.0),
            p1: Point2::new(1.0, 2.0),
            p2: Point2::new(2.0, 0.0),
        });
        let (_, d) = q.closest_point(Point2::new(1.0, 1.0));
        assert!(d < 1e-6);
    }

    #[test]
    fn extrusion_surface_evals() {
        let s = Surface::Extrusion(Extrusion {
            profile: Profile2::Line(Line2 {
                p0: Point2::new(0.0, 0.0),
                p1: Point2::new(1.0, 0.0),
            }),
            origin: Point3::new(0.0, 0.0, 0.0),
            u_dir: Point3::new(1.0, 0.0, 0.0),
            v_dir: Point3::new(0.0, 1.0, 0.0),
            dir: Point3::new(0.0, 0.0, 1.0),
            height: 2.0,
        });
        assert_eq!(s.eval(0.5, 1.0), Point3::new(0.5, 0.0, 1.0));
        let n = s.normal(0.5, 1.0).unwrap();
        assert!(n.distance(Point3::new(0.0, -1.0, 0.0)) < 1e-12);
    }

    #[test]
    fn quadratic_roots() {
        let roots = roots_quadratic(1.0, -3.0, 2.0);
        assert_eq!(roots.len(), 2);
        assert!(approx(roots[0], 1.0, 1e-12) && approx(roots[1], 2.0, 1e-12));
        assert!(roots_quadratic(1.0, 0.0, 1.0).is_empty());
        let roots = roots_quadratic(0.0, 2.0, -4.0);
        assert_eq!(roots.len(), 1);
        assert!(approx(roots[0], 2.0, 1e-12));
    }

    #[test]
    fn cubic_roots() {
        // (t-1)(t-2)(t-3) = t^3 - 6t^2 + 11t - 6
        let roots = roots_cubic(1.0, -6.0, 11.0, -6.0);
        assert_eq!(roots.len(), 3);
        for (r, want) in roots.iter().zip([1.0, 2.0, 3.0]) {
            assert!(approx(*r, want, 1e-9), "root {r} != {want}");
        }
    }

    #[test]
    fn angle_in_range_handles_backward_and_negative_sweeps() {
        let pi = std::f64::consts::PI;
        // forward, negative start
        assert!(angle_in_range(0.0, -pi / 2.0, pi / 2.0));
        assert!(!angle_in_range(pi, -pi / 2.0, pi / 2.0));
        // backward sweep (a hole's circle drawn clockwise)
        assert!(angle_in_range(1.5 * pi, 2.0 * pi, pi));
        assert!(!angle_in_range(0.5 * pi, 2.0 * pi, pi));
        // negative, backward (the reversed parameter of a bottom-cap edge)
        // [-2pi, -pi] is the same set of directions as [0, pi]
        assert!(angle_in_range(0.5 * pi, -pi, -2.0 * pi));
        assert!(!angle_in_range(1.5 * pi, -pi, -2.0 * pi));
    }

    #[test]
    fn arc_wall_projection_is_continuous_around_the_wall_middle() {
        let pi = std::f64::consts::PI;
        // a wall over angles [-pi/2, pi/2] (u_ref = 0): the seam at angle 0 of
        // the principal range must not split it, and a point beyond the arc's
        // end keeps its own angle instead of being clamped onto the wall
        let wall = ArcWall {
            origin: Point3::ZERO,
            u_dir: Point3::new(1.0, 0.0, 0.0),
            v_dir: Point3::new(0.0, 1.0, 0.0),
            dir: Point3::new(0.0, 0.0, 1.0),
            center: Point2::new(2.0, 0.0),
            radius: 0.5,
            u_ref: 0.0,
        };
        let proj = ProjectSurface::ArcWall(wall);
        let at = |theta: f64| {
            proj.project_uv(Point3::new(2.0 + 0.5 * theta.cos(), 0.5 * theta.sin(), 0.7))
                .unwrap()
        };
        for theta in [-1.4, -0.3, 0.0, 0.3, 1.4] {
            let uv = at(theta);
            assert!((uv.u - theta).abs() < 1e-12, "{theta}: {}", uv.u);
            assert!((uv.v - 0.7).abs() < 1e-12);
        }
        assert!((at(pi * 0.9).u - pi * 0.9).abs() < 1e-12);
        assert!((at(-pi * 0.9).u + pi * 0.9).abs() < 1e-12);
    }

    #[test]
    fn quadratic_with_zero_constant_term_keeps_both_roots() {
        // a ray starting on the surface: c = 0, roots 0 and -b/a
        let mut r = roots_quadratic(0.5, -1.155, 0.0);
        r.sort_by(|x, y| x.partial_cmp(y).unwrap());
        assert_eq!(r.len(), 2);
        assert!(r[0].abs() < 1e-15 && (r[1] - 2.31).abs() < 1e-12, "{r:?}");
        // and with a tiny negative c from roundoff
        let mut r = roots_quadratic(0.5, -1.155, -1e-17);
        r.sort_by(|x, y| x.partial_cmp(y).unwrap());
        assert_eq!(r.len(), 2);
        assert!((r[1] - 2.31).abs() < 1e-12, "{r:?}");
    }

    #[test]
    fn ellipse_area_bbox_and_conjugate_form() {
        let pi = std::f64::consts::PI;
        let e = Ellipse2 {
            center: Point2::new(1.0, -2.0),
            rx: 3.0,
            ry: 1.0,
            rot: 0.6,
            t0: 0.0,
            t1: 2.0 * pi,
        };
        let c = Curve2::Ellipse(e);
        assert!((c.signed_area() - pi * 3.0 * 1.0).abs() < 1e-12);
        // bounding box of the rotated ellipse: half extents sqrt(a^2 cos^2 + b^2 sin^2)
        let (lo, hi) = c.bbox();
        let (s6, c6) = 0.6_f64.sin_cos();
        let hx = (9.0 * c6 * c6 + s6 * s6).sqrt();
        let hy = (9.0 * s6 * s6 + c6 * c6).sqrt();
        assert!((hi.u - (1.0 + hx)).abs() < 1e-12 && (lo.u - (1.0 - hx)).abs() < 1e-12);
        assert!((hi.v - (-2.0 + hy)).abs() < 1e-12 && (lo.v - (-2.0 - hy)).abs() < 1e-12);
        // a quarter sweep: the area integral over the closed chord-less path is half of
        // x dy - y dx; check against the numerical integral
        let q = Curve2::Ellipse(Ellipse2 {
            t0: 0.3,
            t1: 1.9,
            ..e
        });
        let n = 4000;
        let mut num = 0.0;
        let (t0, t1) = q.domain();
        for i in 0..n {
            let t = t0 + (t1 - t0) * (i as f64 + 0.5) / n as f64;
            let (p, d) = (q.eval(t), q.dt(t));
            num += 0.5 * (p.u * d.v - p.v * d.u) * (t1 - t0) / n as f64;
        }
        assert!((q.signed_area() - num).abs() < 1e-7);
        // from_conjugate turns any pair of conjugate semi-diameters into axes
        let a = Point2::new(2.0, 1.0);
        let b = Point2::new(0.5, 1.5);
        let f = Ellipse2::from_conjugate(Point2::new(0.0, 0.0), a, b, 0.2, 1.0).unwrap();
        let g = Curve2::Ellipse(f);
        for t in [0.2_f64, 0.5, 1.0] {
            let want = a * t.cos() + b * t.sin();
            // same point set: parameter shifted by phi
            let tau = t - 0.5 * (-2.0 * a.dot(b)).atan2(b.dot(b) - a.dot(a));
            assert!(g.eval(tau).distance(want) < 1e-12);
        }
    }
}

#[cfg(test)]
mod affine_tests {
    use super::*;

    fn maps() -> Vec<(&'static str, Mat4)> {
        let rot = Mat4::rotation_axis(Point3::new(1.0, 2.0, 3.0), 0.9).unwrap();
        let mul = |a: Mat4, b: Mat4| {
            // a * b with column-major storage: (a*b)(x) = a(b(x))
            let mut out = [0.0; 16];
            for c in 0..4 {
                for r in 0..4 {
                    out[c * 4 + r] = (0..4).map(|k| a.0[k * 4 + r] * b.0[c * 4 + k]).sum();
                }
            }
            Mat4(out)
        };
        vec![
            ("identity", Mat4::identity()),
            ("translate", Mat4::translation(1.0, -2.0, 3.0)),
            ("rotate", rot),
            ("uniform", Mat4::scaling(2.5, 2.5, 2.5)),
            (
                "rotate+uniform+translate",
                mul(
                    Mat4::translation(0.5, 1.0, -1.0),
                    mul(Mat4::scaling(0.4, 0.4, 0.4), rot),
                ),
            ),
            ("mirror-x", Mat4::scaling(-1.0, 1.0, 1.0)),
            ("mirror-rotate", mul(rot, Mat4::scaling(1.0, -1.0, 1.0))),
            (
                "mirror-uniform",
                mul(
                    Mat4::translation(2.0, 0.0, 0.0),
                    Mat4::scaling(-3.0, -3.0, 3.0),
                ),
            ),
            ("mirror-3d", Mat4::scaling(-2.0, -2.0, -2.0)),
        ]
    }

    type Sample = (&'static str, Surface, (f64, f64), (f64, f64));

    fn surfaces() -> Vec<Sample> {
        let axis = Point3::new(0.0, 0.6, 0.8);
        let ref_dir = Point3::new(1.0, 0.0, 0.0);
        let tau = std::f64::consts::TAU;
        let ext = |profile| Extrusion {
            profile,
            origin: Point3::new(0.5, 1.0, -1.0),
            u_dir: Point3::new(1.0, 0.0, 0.0),
            v_dir: Point3::new(0.0, 1.0, 0.0),
            dir: Point3::new(0.0, 0.0, 1.0),
            height: 2.0,
        };
        vec![
            (
                "plane",
                Surface::plane(
                    Point3::new(1.0, 2.0, 3.0),
                    Point3::new(0.0, 1.0, 0.0),
                    Point3::new(0.0, 0.0, 1.0),
                ),
                (-1.0, 2.0),
                (-1.0, 1.5),
            ),
            (
                "extrusion-line",
                Surface::Extrusion(ext(Profile2::Line(Line2 {
                    p0: Point2::new(0.0, 0.0),
                    p1: Point2::new(2.0, 1.0),
                }))),
                (0.0, 1.0),
                (0.0, 2.0),
            ),
            (
                "extrusion-arc",
                Surface::Extrusion(ext(Profile2::Arc(Arc2 {
                    center: Point2::new(0.5, 0.5),
                    radius: 1.5,
                    t0: 0.2,
                    t1: 2.5,
                }))),
                (0.2, 2.5),
                (0.0, 2.0),
            ),
            (
                "extrusion-ellipse",
                Surface::Extrusion(ext(Profile2::Ellipse(Ellipse2 {
                    center: Point2::new(0.0, 0.5),
                    rx: 2.0,
                    ry: 1.0,
                    rot: 0.3,
                    t0: 0.1,
                    t1: 2.0,
                }))),
                (0.1, 2.0),
                (0.0, 2.0),
            ),
            (
                "cylinder",
                Surface::Cylinder(Cylinder {
                    p0: Point3::new(1.0, 1.0, 0.0),
                    axis,
                    ref_dir,
                    radius: 1.5,
                }),
                (0.0, tau),
                (-1.0, 2.0),
            ),
            (
                "cone",
                Surface::Cone(Cone {
                    apex: Point3::new(0.0, 1.0, 2.0),
                    axis,
                    ref_dir,
                    half_angle: 0.4,
                }),
                (0.0, tau),
                (0.2, 2.0),
            ),
            (
                "sphere",
                Surface::Sphere(Sphere {
                    center: Point3::new(1.0, 0.0, -1.0),
                    axis,
                    ref_dir,
                    radius: 1.2,
                }),
                (0.0, tau),
                (-1.3, 1.3),
            ),
            (
                "torus",
                Surface::Torus(Torus {
                    center: Point3::new(0.0, 2.0, 1.0),
                    axis,
                    ref_dir,
                    major_radius: 3.0,
                    minor_radius: 1.0,
                    v_mid: std::f64::consts::PI,
                }),
                (0.0, tau),
                (0.0, tau),
            ),
        ]
    }

    #[test]
    fn surfaces_map_pointwise_and_the_sense_rule_holds() {
        for (mname, m) in maps() {
            let info = AffineInfo::of(&m);
            for (sname, s, (u0, u1), (v0, v1)) in surfaces() {
                let (s2, r) = s
                    .transformed(&m)
                    .unwrap_or_else(|e| panic!("{sname}/{mname}: {e}"));
                for i in 0..=6 {
                    for j in 0..=6 {
                        let u = u0 + (u1 - u0) * (0.05 + 0.9 * i as f64 / 6.0);
                        let v = v0 + (v1 - v0) * (0.05 + 0.9 * j as f64 / 6.0);
                        let want = m.transform_point(s.eval(u, v));
                        let uv2 = r.apply(Point2::new(u, v));
                        let got = s2.eval(uv2.u, uv2.v);
                        assert!(
                            got.distance(want) < 1e-9 * (1.0 + want.length()),
                            "{sname}/{mname}: S'(R(u,v)) {got:?} != M S(u,v) {want:?} at ({u},{v})"
                        );
                        // the normal against the image of the old normal
                        let q = info.vector(s.du(u, v)).cross(info.vector(s.dv(u, v)));
                        let n_exp = q * info.det.signum();
                        let n_new = s2.du(uv2.u, uv2.v).cross(s2.dv(uv2.u, uv2.v));
                        let flips = n_new.dot(n_exp) < 0.0;
                        assert_eq!(
                            flips,
                            sense_flips(&info, &r),
                            "{sname}/{mname}: sense rule at ({u},{v})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_plane_takes_any_affine_map() {
        let m = Mat4::scaling(2.0, 3.0, 0.5);
        let rot = Mat4::rotation_axis(Point3::new(0.0, 1.0, 1.0), 0.7).unwrap();
        let mut sheared = Mat4::identity();
        sheared.0[4] = 0.7; // x' = x + 0.7 y
        for map in [m, rot, sheared, Mat4::scaling(-2.0, 3.0, 1.0)] {
            let s = Surface::plane(
                Point3::new(1.0, 2.0, 3.0),
                Point3::new(1.0, 0.0, 0.0),
                Point3::new(0.0, 1.0, 0.0),
            );
            let (s2, r) = s.transformed(&map).unwrap();
            for (u, v) in [(0.0, 0.0), (1.0, 2.0), (-1.5, 0.7)] {
                let want = map.transform_point(s.eval(u, v));
                let uv2 = r.apply(Point2::new(u, v));
                assert!(s2.eval(uv2.u, uv2.v).distance(want) < 1e-9);
            }
            // the new frame is orthonormal
            let Surface::Plane(p) = s2 else { panic!() };
            assert!((p.u_dir.length() - 1.0).abs() < 1e-12 && p.u_dir.dot(p.v_dir).abs() < 1e-12);
        }
    }

    #[test]
    fn unrepresentable_surfaces_name_themselves() {
        let m = Mat4::scaling(2.0, 1.0, 1.0);
        for (sname, s, _, _) in surfaces() {
            let r = s.transformed(&m);
            match sname {
                // exact under this map (a sphere becomes an ellipsoid, gap 4 run 1; a ring
                // torus an elliptic torus, run 2)
                "plane" | "extrusion-line" | "extrusion-arc" | "extrusion-ellipse" | "sphere"
                | "torus" => {
                    assert!(r.is_ok(), "{sname}")
                }
                // a cone needs the range of its faces (run 2), which a bare surface lacks
                "cone" => {
                    let msg = r.err().map(|e| e.to_string()).unwrap_or_default();
                    assert!(msg.contains("range of its faces"), "cone: {msg}");
                }
                other => {
                    let msg = r.err().map(|e| e.to_string()).unwrap_or_default();
                    assert!(
                        msg.contains("non-uniform")
                            || msg.contains("extrusion")
                            || msg.contains("oblique"),
                        "{other}: {msg}"
                    );
                    if matches!(other, "cylinder" | "cone" | "sphere" | "torus") {
                        assert!(msg.contains(other), "{other}: {msg}");
                    }
                }
            }
        }
    }

    #[test]
    fn axis_aligned_non_uniform_maps_of_aligned_surfaces() {
        let tau = std::f64::consts::TAU;
        let z = Point3::new(0.0, 0.0, 1.0);
        let x = Point3::new(1.0, 0.0, 0.0);
        let cyl = Surface::Cylinder(Cylinder {
            p0: Point3::new(1.0, 0.0, 0.0),
            axis: z,
            ref_dir: x,
            radius: 1.5,
        });
        let cone = Surface::Cone(Cone {
            apex: Point3::new(0.0, 1.0, 2.0),
            axis: z,
            ref_dir: x,
            half_angle: 0.4,
        });
        let ext = |profile| {
            Surface::Extrusion(Extrusion {
                profile,
                origin: Point3::new(0.5, 1.0, -1.0),
                u_dir: x,
                v_dir: Point3::new(0.0, 1.0, 0.0),
                dir: z,
                height: 2.0,
            })
        };
        let arc = ext(Profile2::Arc(Arc2 {
            center: Point2::new(0.5, 0.5),
            radius: 1.5,
            t0: 0.2,
            t1: 2.5,
        }));
        let ell = ext(Profile2::Ellipse(Ellipse2 {
            center: Point2::new(0.0, 0.5),
            rx: 2.0,
            ry: 1.0,
            rot: 0.0,
            t0: 0.1,
            t1: 2.0,
        }));
        let quad = ext(Profile2::Quad(QuadBezier2 {
            p0: Point2::new(0.0, 0.0),
            p1: Point2::new(1.0, 2.0),
            p2: Point2::new(2.0, 0.0),
        }));
        type AlignedCase = (&'static str, Surface, (f64, f64), (f64, f64), Vec<Mat4>);
        let cases: Vec<AlignedCase> = vec![
            (
                "cylinder",
                cyl,
                (0.0, tau),
                (-1.0, 2.0),
                vec![
                    Mat4::scaling(2.0, 2.0, 5.0),
                    Mat4::scaling(2.0, 3.0, 1.0),
                    Mat4::scaling(-2.0, 3.0, 0.5),
                ],
            ),
            (
                "cone",
                cone,
                (0.0, tau),
                (0.2, 2.0),
                vec![Mat4::scaling(2.0, 2.0, 5.0), Mat4::scaling(-2.0, 2.0, 1.0)],
            ),
            (
                "extrusion-arc",
                arc,
                (0.2, 2.5),
                (0.0, 2.0),
                vec![Mat4::scaling(2.0, 3.0, 1.0), Mat4::scaling(-2.0, 2.0, 5.0)],
            ),
            (
                "extrusion-ellipse",
                ell,
                (0.1, 2.0),
                (0.0, 2.0),
                vec![Mat4::scaling(2.0, 3.0, 4.0), Mat4::scaling(1.0, -3.0, 4.0)],
            ),
            (
                "extrusion-quad",
                quad,
                (0.0, 1.0),
                (0.0, 2.0),
                vec![Mat4::scaling(2.0, 3.0, 4.0)],
            ),
        ];
        for (name, s, (u0, u1), (v0, v1), maps) in cases {
            for m in maps {
                let info = AffineInfo::of(&m);
                let (s2, r) = s
                    .transformed_in(&m, Some((v0, v1)))
                    .unwrap_or_else(|e| panic!("{name} under {:?}: {e}", m.0));
                for i in 0..=6 {
                    for j in 0..=6 {
                        let u = u0 + (u1 - u0) * (0.05 + 0.9 * i as f64 / 6.0);
                        let v = v0 + (v1 - v0) * (0.05 + 0.9 * j as f64 / 6.0);
                        let want = m.transform_point(s.eval(u, v));
                        let uv2 = r.apply(Point2::new(u, v));
                        let got = s2.eval(uv2.u, uv2.v);
                        assert!(
                            got.distance(want) < 1e-9 * (1.0 + want.length()),
                            "{name}: S'(R(u,v)) {got:?} != {want:?}"
                        );
                        let q = info.vector(s.du(u, v)).cross(info.vector(s.dv(u, v)));
                        let n_new = s2.du(uv2.u, uv2.v).cross(s2.dv(uv2.u, uv2.v));
                        assert_eq!(
                            n_new.dot(q * info.det.signum()) < 0.0,
                            sense_flips(&info, &r),
                            "{name}: sense rule"
                        );
                    }
                }
            }
        }
        // the elliptic cylinder is a finite extrusion over the given range
        let (s2, _) = cyl
            .transformed_in(&Mat4::scaling(2.0, 3.0, 1.0), Some((-1.0, 2.0)))
            .unwrap();
        assert!(matches!(s2, Surface::Extrusion(_)));
        assert!(cyl.transformed(&Mat4::scaling(2.0, 3.0, 1.0)).is_err());
        // a cylinder with equal radial scales stays a cylinder
        let (s3, _) = cyl.transformed(&Mat4::scaling(2.0, 2.0, 5.0)).unwrap();
        assert!(matches!(s3, Surface::Cylinder(_)));
        // a cone with unequal radial scales is an elliptic cone
        assert!(cone.transformed(&Mat4::scaling(2.0, 3.0, 1.0)).is_err());
    }

    #[test]
    fn arcs_and_their_pcurves_stay_conics_under_diagonal_maps() {
        let arc = Curve3::Arc(Arc3 {
            center: Point3::new(1.0, 1.0, 1.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            axis: Point3::new(0.0, 0.0, 1.0),
            radius: 2.0,
            t0: 0.3,
            t1: 2.0,
        });
        for m in [
            Mat4::scaling(2.0, 2.0, 5.0),
            Mat4::scaling(2.0, 3.0, 1.0),
            Mat4::scaling(-2.0, 3.0, 1.0),
        ] {
            let c2 = arc.transformed(&m).unwrap();
            for k in 0..=6 {
                let t = 0.3 + 1.7 * k as f64 / 6.0;
                assert!(c2.eval(t).distance(m.transform_point(arc.eval(t))) < 1e-12);
            }
        }
        // 2D arcs under a diagonal uv map
        let r = UvRemap::diagonal(2.0, 3.0);
        let a2 = Curve2::Arc(Arc2 {
            center: Point2::new(0.5, 0.2),
            radius: 1.0,
            t0: 0.0,
            t1: 2.0,
        });
        let dummy = Surface::plane(
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
        );
        let b2 = a2.transformed(&Mat4::identity(), &r, &dummy, 0.0).unwrap();
        for k in 0..=5 {
            let t = 0.4 * k as f64;
            assert!(b2.eval(t).distance(r.apply(a2.eval(t))) < 1e-12);
        }
        // a reversing map has no arc image with the same parameter
        assert!(
            a2.transformed(
                &Mat4::identity(),
                &UvRemap {
                    a: -1.0,
                    ..UvRemap::IDENTITY
                },
                &dummy,
                0.0
            )
            .is_err()
        );
    }

    fn curves3() -> Vec<(&'static str, Curve3, (f64, f64))> {
        let numeric = NumericCurve {
            surface_a: Surface::plane(
                Point3::new(0.0, 0.0, 0.0),
                Point3::new(1.0, 0.0, 0.0),
                Point3::new(0.0, 1.0, 0.0),
            ),
            surface_b: Surface::plane(
                Point3::new(0.0, 0.0, 0.0),
                Point3::new(1.0, 0.0, 0.0),
                Point3::new(0.0, 0.0, 1.0),
            ),
            seed: Point3::new(0.0, 0.0, 0.0),
            closed: false,
            nodes: (0..5)
                .map(|i| crate::numeric::NumericNode {
                    t: i as f64 * 0.5,
                    point: Point3::new(i as f64 * 0.5, 0.0, 0.0),
                })
                .collect(),
        };
        vec![
            (
                "line",
                Curve3::line(Point3::new(0.0, 1.0, 2.0), Point3::new(3.0, 1.0, -1.0)),
                (0.0, 1.0),
            ),
            (
                "quad",
                Curve3::Quad(QuadBezier3 {
                    p0: Point3::new(0.0, 0.0, 0.0),
                    p1: Point3::new(1.0, 2.0, 0.5),
                    p2: Point3::new(2.0, 0.0, 1.0),
                }),
                (0.0, 1.0),
            ),
            (
                "cubic",
                Curve3::Cubic(CubicBezier3 {
                    p0: Point3::new(0.0, 0.0, 0.0),
                    p1: Point3::new(1.0, 2.0, 0.5),
                    p2: Point3::new(2.0, 0.0, 1.0),
                    p3: Point3::new(3.0, 1.0, 2.0),
                }),
                (0.0, 1.0),
            ),
            (
                "arc",
                Curve3::Arc(Arc3 {
                    center: Point3::new(1.0, 1.0, 1.0),
                    ref_dir: Point3::new(1.0, 0.0, 0.0),
                    axis: Point3::new(0.0, 0.6, 0.8),
                    radius: 2.0,
                    t0: 0.3,
                    t1: 2.0,
                }),
                (0.3, 2.0),
            ),
            (
                "ssi-line",
                Curve3::Ssi(SsiCurve3 {
                    kind: SsiKind::Line(Line3 {
                        p0: Point3::new(0.0, 0.0, 0.0),
                        p1: Point3::new(1.0, 2.0, 3.0),
                    }),
                    t0: 0.0,
                    t1: 1.0,
                }),
                (0.0, 1.0),
            ),
            (
                "ssi-ellipse",
                Curve3::Ssi(SsiCurve3 {
                    kind: SsiKind::Ellipse(Ellipse3 {
                        center: Point3::new(0.0, 1.0, 0.0),
                        normal: Point3::new(0.0, 0.0, 1.0),
                        ref_dir: Point3::new(1.0, 0.0, 0.0),
                        a: 2.0,
                        b: 1.0,
                    }),
                    t0: 0.2,
                    t1: 3.0,
                }),
                (0.2, 3.0),
            ),
            ("numeric", Curve3::Numeric(Arc::new(numeric)), (0.0, 2.0)),
        ]
    }

    #[test]
    fn curves_map_pointwise_with_the_same_parameter() {
        for (mname, m) in maps() {
            for (cname, c, (t0, t1)) in curves3() {
                let c2 = c
                    .transformed(&m)
                    .unwrap_or_else(|e| panic!("{cname}/{mname}: {e}"));
                for k in 0..=8 {
                    let t = t0 + (t1 - t0) * k as f64 / 8.0;
                    let want = m.transform_point(c.eval(t));
                    let got = c2.eval(t);
                    assert!(
                        got.distance(want) < 1e-9 * (1.0 + want.length()),
                        "{cname}/{mname}: C'(t) {got:?} != M C(t) {want:?} at t={t}"
                    );
                }
            }
        }
    }

    #[test]
    fn conics_under_an_axis_aligned_non_uniform_scale_stay_conics() {
        // an ellipse with axes along x and y, scaled along them
        let c = Curve3::Ssi(SsiCurve3 {
            kind: SsiKind::Ellipse(Ellipse3 {
                center: Point3::new(0.0, 0.0, 0.0),
                normal: Point3::new(0.0, 0.0, 1.0),
                ref_dir: Point3::new(1.0, 0.0, 0.0),
                a: 2.0,
                b: 1.0,
            }),
            t0: 0.0,
            t1: 3.0,
        });
        let m = Mat4::scaling(2.0, 3.0, 5.0);
        let c2 = c.transformed(&m).unwrap();
        for k in 0..=6 {
            let t = 3.0 * k as f64 / 6.0;
            assert!(c2.eval(t).distance(m.transform_point(c.eval(t))) < 1e-12);
        }
        // a rotated frame followed by a scale makes the images oblique: named error
        let rot = Mat4::rotation_z(0.5);
        let mut skew = Mat4::scaling(2.0, 1.0, 1.0);
        for i in 0..3 {
            let _ = i;
        }
        let both = {
            let mut out = [0.0; 16];
            for col in 0..4 {
                for row in 0..4 {
                    out[col * 4 + row] = (0..4)
                        .map(|k| skew.0[k * 4 + row] * rot.0[col * 4 + k])
                        .sum();
                }
            }
            Mat4(out)
        };
        skew = both;
        assert!(c.transformed(&skew).is_err());
        // a circular arc under a non-uniform scale is not an arc
        let arc = Curve3::Arc(Arc3 {
            center: Point3::new(0.0, 0.0, 0.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            axis: Point3::new(0.0, 0.0, 1.0),
            radius: 1.0,
            t0: 0.0,
            t1: 1.0,
        });
        // an arc along the axes becomes an ellipse with the same parameter ...
        let e = arc.transformed(&m).unwrap();
        assert!(matches!(e, Curve3::Ssi(_)));
        for k in 0..=4 {
            let t = k as f64 * 0.25;
            assert!(e.eval(t).distance(m.transform_point(arc.eval(t))) < 1e-12);
        }
        // ... but not when the scale is applied after a rotation of its plane
        assert!(arc.transformed(&skew).is_err());
    }

    #[test]
    fn pcurves_follow_the_surface_remap() {
        // a rim circle on a cylinder: the projected pcurve of an Ssi circle, a seam line
        for (mname, m) in maps() {
            let cyl = Surface::Cylinder(Cylinder {
                p0: Point3::new(0.0, 0.0, 0.0),
                axis: Point3::new(0.0, 0.0, 1.0),
                ref_dir: Point3::new(1.0, 0.0, 0.0),
                radius: 1.0,
            });
            let rim = SsiCurve3 {
                kind: SsiKind::Ellipse(Ellipse3 {
                    center: Point3::new(0.0, 0.0, 2.0),
                    normal: Point3::new(0.0, 0.0, 1.0),
                    ref_dir: Point3::new(1.0, 0.0, 0.0),
                    a: 1.0,
                    b: 1.0,
                }),
                t0: 0.3,
                t1: 2.0,
            };
            let pc = Curve2::Ssi(SsiPcurve2 {
                surface: ProjectSurface::from_surface(&cyl).unwrap(),
                curve: rim,
            });
            let seam = Curve2::line(Point2::new(0.0, 0.0), Point2::new(0.0, 2.0));
            let (cyl2, r) = cyl.transformed(&m).unwrap();
            let pc2 = pc.transformed(&m, &r, &cyl2, 0.0).unwrap();
            let seam2 = seam.transformed(&m, &r, &cyl2, 0.0).unwrap();
            let rim3 = Curve3::Ssi(rim).transformed(&m).unwrap();
            for k in 0..=6 {
                let t = 0.3 + 1.7 * k as f64 / 6.0;
                let on_face = cyl2.eval(pc2.eval(t).u, pc2.eval(t).v);
                assert!(
                    on_face.distance(rim3.eval(t)) < 1e-9,
                    "{mname}: ssi pcurve at {t}"
                );
                let s = k as f64 / 6.0;
                let seam3 = m.transform_point(cyl.eval(0.0, 2.0 * s));
                let on_seam = cyl2.eval(seam2.eval(s).u, seam2.eval(s).v);
                assert!(on_seam.distance(seam3) < 1e-9, "{mname}: seam line at {s}");
            }
        }
    }

    /// A rotation followed by an unequal scale: the image of a circle has oblique conjugate
    /// diameters, found in principal form with a parameter shift.
    fn oblique_map() -> Mat4 {
        let rot = Mat4::rotation_z(0.5);
        let sc = Mat4::scaling(2.0, 1.0, 1.0);
        let mut out = [0.0; 16];
        for c in 0..4 {
            for r in 0..4 {
                out[c * 4 + r] = (0..4).map(|k| sc.0[k * 4 + r] * rot.0[c * 4 + k]).sum();
            }
        }
        Mat4(out)
    }

    #[test]
    fn conics_under_an_oblique_map_shift_their_parameter() {
        let m = oblique_map();
        let arc = Curve3::Arc(Arc3 {
            center: Point3::new(1.0, 2.0, 3.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            axis: Point3::new(0.0, 0.0, 1.0),
            radius: 1.5,
            t0: 0.2,
            t1: 2.4,
        });
        let ell = Curve3::Ssi(SsiCurve3 {
            kind: SsiKind::Ellipse(Ellipse3 {
                center: Point3::new(0.0, 1.0, 0.0),
                normal: Point3::new(0.0, 0.0, 1.0),
                ref_dir: Point3::new(1.0, 0.0, 0.0),
                a: 2.0,
                b: 1.0,
            }),
            t0: 0.3,
            t1: 2.0,
        });
        for (name, c, (t0, t1)) in [("arc", arc, (0.2, 2.4)), ("ellipse", ell, (0.3, 2.0))] {
            let (c2, shift) = c.transformed_shifted(&m).unwrap();
            assert!(
                shift.abs() > 1e-3,
                "{name}: the axes are oblique, a shift is needed"
            );
            let (d0, d1) = c2.domain();
            assert!(
                (d0 - (t0 + shift)).abs() < 1e-12 && (d1 - (t1 + shift)).abs() < 1e-12,
                "{name}"
            );
            for k in 0..=8 {
                let t = t0 + (t1 - t0) * k as f64 / 8.0;
                let want = m.transform_point(c.eval(t));
                let got = c2.eval(t + shift);
                assert!(got.distance(want) < 1e-12, "{name}: C'(t + shift) at {t}");
            }
            // the plain `transformed` refuses what needs a shift
            assert!(c.transformed(&m).is_err());
        }
    }

    #[test]
    fn a_cylinder_under_an_oblique_map_is_an_elliptic_wall_with_a_shifted_angle() {
        let m = oblique_map();
        let cyl = Surface::Cylinder(Cylinder {
            p0: Point3::new(1.0, 0.0, 0.0),
            axis: Point3::new(0.0, 0.0, 1.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            radius: 1.5,
        });
        let (s2, r) = cyl.transformed_in(&m, Some((-1.0, 2.0))).unwrap();
        assert!(matches!(s2, Surface::Extrusion(_)));
        assert!(r.e.abs() > 1e-3);
        let info = AffineInfo::of(&m);
        for i in 0..=6 {
            for j in 0..=4 {
                let u = 6.2 * i as f64 / 6.0;
                let v = -1.0 + 3.0 * j as f64 / 4.0;
                let want = m.transform_point(cyl.eval(u, v));
                let uv2 = r.apply(Point2::new(u, v));
                assert!(
                    s2.eval(uv2.u, uv2.v).distance(want) < 1e-12,
                    "S' at ({u}, {v})"
                );
                let q = info.vector(cyl.du(u, v)).cross(info.vector(cyl.dv(u, v)));
                let n_new = s2.du(uv2.u, uv2.v).cross(s2.dv(uv2.u, uv2.v));
                assert_eq!(
                    n_new.dot(q * info.det.signum()) < 0.0,
                    sense_flips(&info, &r)
                );
            }
        }
    }

    #[test]
    fn an_arc_profile_under_a_shear_is_an_ellipse_with_a_shifted_parameter() {
        let prof = Profile2::Arc(Arc2 {
            center: Point2::new(0.5, 0.25),
            radius: 1.5,
            t0: 0.2,
            t1: 2.5,
        });
        let (a11, a12, a22) = (2.0, 0.7, 1.3);
        let (mapped, shift) = prof.mapped(a11, a12, a22).unwrap();
        assert!(matches!(mapped, Profile2::Ellipse(_)) && shift.abs() > 1e-3);
        for k in 0..=6 {
            let t = 0.2 + 2.3 * k as f64 / 6.0;
            let p = prof.eval(t);
            let want = Point2::new(a11 * p.u + a12 * p.v, a22 * p.v);
            assert!(mapped.eval(t + shift).distance(want) < 1e-12);
        }
    }

    #[test]
    fn pcurve_conics_follow_the_edge_shift() {
        // a cap's circular pcurve under the plane remap of an oblique map
        let m = oblique_map();
        let plane = Surface::plane(
            Point3::new(0.0, 0.0, 1.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
        );
        let (plane2, r) = plane.transformed(&m).unwrap();
        let arc3 = Arc3 {
            center: Point3::new(0.5, 0.25, 1.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            axis: Point3::new(0.0, 0.0, 1.0),
            radius: 1.5,
            t0: 0.2,
            t1: 2.5,
        };
        let pc = Curve2::Arc(Arc2 {
            center: Point2::new(0.5, 0.25),
            radius: 1.5,
            t0: 0.2,
            t1: 2.5,
        });
        let (c2, shift) = Curve3::Arc(arc3).transformed_shifted(&m).unwrap();
        let pc2 = pc.transformed(&m, &r, &plane2, shift).unwrap();
        for k in 0..=6 {
            let t = 0.2 + 2.3 * k as f64 / 6.0;
            let on_face = plane2.eval(pc2.eval(t + shift).u, pc2.eval(t + shift).v);
            assert!(
                on_face.distance(c2.eval(t + shift)) < 1e-12,
                "pcurve at {t}"
            );
        }
    }
}
