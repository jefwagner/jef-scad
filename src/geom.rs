//! Analytic curves and surfaces.
//!
//! Parameterizations and domains follow `spec/geometry.md`. Curves are
//! parameterized on their natural domain; an `Edge` stores a sub-range.

use crate::linalg::{Aabb, Point2, Point3};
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

fn cubic_power(p0: f64, p1: f64, p2: f64, p3: f64) -> [f64; 4] {
    [
        -p0 + 3.0 * p1 - 3.0 * p2 + p3,
        3.0 * p0 - 6.0 * p1 + 3.0 * p2,
        -3.0 * p0 + 3.0 * p1,
        p0,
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
                _ => None,
            },
        }
    }

    pub fn project_uv(&self, p: Point3) -> Option<Point2> {
        match self {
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
                let v = (local.dot(s.axis) / s.radius).clamp(-1.0, 1.0).asin();
                if v.cos().abs() < 1e-12 {
                    return Some(Point2::new(0.0, v));
                }
                let u = local
                    .dot(s.axis.cross(s.ref_dir))
                    .atan2(local.dot(s.ref_dir));
                Some(Point2::new(u.rem_euclid(std::f64::consts::TAU), v))
            }
            Self::Torus(t) => Surface::Torus(*t).project_uv(p),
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
        if matches!(self.surface, ProjectSurface::Sphere(_))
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
        if matches!(self.surface, ProjectSurface::Torus(_)) {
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
            ProjectSurface::Cylinder(_) | ProjectSurface::Cone(_) | ProjectSurface::Sphere(_)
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

    pub fn eval(&self, t: f64) -> Point2 {
        let Some(mut uv) = self.surface.project_uv(self.curve.eval(t)) else {
            return Point2::new(f64::NAN, f64::NAN);
        };
        // Seam handling only applies to an angular `u`. On a plane `u` is a
        // length: subtracting 2*pi from any x above 6.28 moved the pcurve 2*pi
        // away from its 3D curve for models larger than a few units.
        if matches!(
            self.surface,
            ProjectSurface::Plane(_)
                | ProjectSurface::LineWall(_)
                | ProjectSurface::ArcWall(_)
                | ProjectSurface::EllipseWall(_)
        ) {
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
                let v = (local.dot(s.axis) / s.radius).clamp(-1.0, 1.0).asin();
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
        }
    }

    pub fn normal(&self, u: f64, v: f64) -> Option<Point3> {
        self.du(u, v).cross(self.dv(u, v)).normalize()
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Plane(_) => "plane",
            Self::Extrusion(_) => "extrusion",
            Self::Cylinder(_) => "cylinder",
            Self::Cone(_) => "cone",
            Self::Sphere(_) => "sphere",
            Self::Torus(_) => "torus",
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

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() <= eps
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
