//! Pcurves for STEP export: every edge's curve in the parameters of each face's STEP
//! surface (`spec/meshing-export.md` §6.4, "Pcurves").
//!
//! The kernel holds an exact pcurve for every coedge, in the kernel surface's uv and in
//! the edge's own parameter. STEP wants it in the STEP surface's parameters (ISO
//! 10303-42) and in the parameter of the 3D curve the file writes. For a plane, a cylinder,
//! a cone, a sphere, a torus and the extrusion walls the two parameterizations differ by an
//! affine map (the identity for the four surfaces of revolution); for the B-spline surface
//! the rational form's `(s, t)` is a fixed nonlinear reparameterization of the kernel's uv
//! (`NurbsSurface::param_of_angle_continuous`).
//!
//! A pcurve is written exactly when its image is a line, a circle, an ellipse (with its
//! parameter kept) or a Bézier segment. Otherwise a cubic B-spline is fitted for the file
//! only, as `curvefit` fits numeric 3D edges: it interpolates the exact pcurve, and every
//! span is checked at `SAMPLES_PER_SPAN` samples that the STEP surface evaluated on the
//! pcurve lies within the target of the file's 3D curve at the same parameter. The kernel
//! stores no approximate curve. A fit that would need more than `MAX_CONTROL_POINTS` is a
//! named error, never a looser fit.

use crate::curvefit::{BSpline, MAX_CONTROL_POINTS, SAMPLES_PER_SPAN, interpolate_at};
use crate::geom::{Curve2, Curve3, Profile2, SsiKind, Surface};
use crate::linalg::{Point2, Point3};
use crate::nurbs::{NurbsSurface, RationalForm};

const TAU: f64 = std::f64::consts::TAU;
/// Points of the first interpolation of a fitted pcurve.
const INITIAL_POINTS: usize = 9;
/// Samples checked along an exact pcurve.
const EXACT_SAMPLES: usize = 32;

/// An orthonormal STEP frame from a placement's axis and reference direction, as ISO
/// 10303-42 builds it (`x` is the reference direction made perpendicular to `z`).
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub loc: Point3,
    pub x: Point3,
    pub y: Point3,
    pub z: Point3,
}

impl Frame {
    pub fn new(loc: Point3, axis: Point3, ref_dir: Point3) -> Option<Self> {
        let z = axis.normalize()?;
        let x = (ref_dir - z * ref_dir.dot(z)).normalize()?;
        Some(Self {
            loc,
            x,
            y: z.cross(x),
            z,
        })
    }

    fn coords(&self, p: Point3) -> Point2 {
        let q = p - self.loc;
        Point2::new(q.dot(self.x), q.dot(self.y))
    }

    fn vec2(&self, d: Point3) -> Point2 {
        Point2::new(d.dot(self.x), d.dot(self.y))
    }
}

/// A STEP surface as the file writes it, evaluated by ISO 10303-42's formulas.
#[derive(Clone, Debug)]
pub enum StepGeom {
    Plane(Frame),
    Cylinder(Frame, f64),
    /// Apex placement, `tan` of the semi-angle (radius 0 at the placement).
    Cone(Frame, f64),
    Sphere(Frame, f64),
    Torus(Frame, f64, f64),
    /// `SURFACE_OF_LINEAR_EXTRUSION` of the written profile curve along its unit direction.
    Extrusion(Swept, Point3),
    BSpline(RationalForm),
}

impl StepGeom {
    pub fn eval(&self, uv: Point2) -> Point3 {
        let (u, v) = (uv.u, uv.v);
        match self {
            Self::Plane(f) => f.loc + f.x * u + f.y * v,
            Self::Cylinder(f, r) => f.loc + (f.x * u.cos() + f.y * u.sin()) * *r + f.z * v,
            Self::Cone(f, k) => f.loc + (f.x * u.cos() + f.y * u.sin()) * (v * k) + f.z * v,
            Self::Sphere(f, r) => {
                f.loc + ((f.x * u.cos() + f.y * u.sin()) * v.cos() + f.z * v.sin()) * *r
            }
            Self::Torus(f, major, minor) => {
                f.loc
                    + (f.x * u.cos() + f.y * u.sin()) * (major + minor * v.cos())
                    + f.z * (minor * v.sin())
            }
            Self::Extrusion(c, d) => c.eval(u) + *d * v,
            Self::BSpline(form) => form.eval(u, v),
        }
    }

    /// Whether `uv` is in the surface's parameter range along its non-periodic directions
    /// (a sphere's latitude, the B-spline's knot ranges), to a relative `1e-9`. A point
    /// outside can still evaluate to the right place (a sphere at `v + 2 pi`), but a
    /// reader rejects the pcurve.
    pub fn in_domain(&self, uv: Point2) -> bool {
        let within = |x: f64, lo: f64, hi: f64| {
            let slack = 1e-9 * (hi - lo).abs().max(1.0);
            x >= lo - slack && x <= hi + slack
        };
        match self {
            Self::Sphere(..) => within(
                uv.v,
                -std::f64::consts::FRAC_PI_2,
                std::f64::consts::FRAC_PI_2,
            ),
            Self::BSpline(form) => {
                let (u0, u1) = (form.u_knots[0], *form.u_knots.last().expect("knots"));
                let (v0, v1) = (form.v_knots[0], *form.v_knots.last().expect("knots"));
                within(uv.u, u0, u1) && within(uv.v, v0, v1)
            }
            _ => true,
        }
    }
}

/// The curve a `SURFACE_OF_LINEAR_EXTRUSION` sweeps, as written: an `ELLIPSE` (placement,
/// semi-axes) or a one-span B-spline on `[0, 1]`.
#[derive(Clone, Debug)]
pub enum Swept {
    Ellipse(Frame, f64, f64),
    Bezier(Vec<Point3>),
}

impl Swept {
    fn eval(&self, t: f64) -> Point3 {
        match self {
            Self::Ellipse(f, a, b) => f.loc + f.x * (a * t.cos()) + f.y * (b * t.sin()),
            Self::Bezier(pts) => {
                let mut q = pts.clone();
                for k in 1..q.len() {
                    for i in 0..q.len() - k {
                        q[i] = q[i].lerp(q[i + 1], t);
                    }
                }
                q[0]
            }
        }
    }
}

/// How the kernel surface's uv maps to its STEP surface's parameters.
#[derive(Clone, Copy, Debug)]
pub enum UvMap {
    /// `step = m uv + c`, `m` by rows.
    Affine { m: [[f64; 2]; 2], c: Point2 },
    /// The B-spline form's `(s, t)`.
    Nurbs(NurbsSurface),
}

impl UvMap {
    pub const IDENTITY: Self = Self::Affine {
        m: [[1.0, 0.0], [0.0, 1.0]],
        c: Point2::new(0.0, 0.0),
    };

    pub fn apply(&self, uv: Point2) -> Point2 {
        match self {
            Self::Affine { m, c } => Point2::new(
                m[0][0] * uv.u + m[0][1] * uv.v + c.u,
                m[1][0] * uv.u + m[1][1] * uv.v + c.v,
            ),
            Self::Nurbs(n) => {
                let (s, t) = n.param_of_angle_continuous(uv.u, uv.v);
                Point2::new(s, t)
            }
        }
    }

    fn vector(&self, d: Point2) -> Option<Point2> {
        match self {
            Self::Affine { m, .. } => Some(Point2::new(
                m[0][0] * d.u + m[0][1] * d.v,
                m[1][0] * d.u + m[1][1] * d.v,
            )),
            Self::Nurbs(_) => None,
        }
    }
}

/// The periods of the kernel surface's uv in `u` and `v` (0 when not periodic), used to
/// keep a projected point on the branch of the kernel's pcurve.
fn periods(surface: &Surface) -> (f64, f64) {
    match surface {
        Surface::Plane(_) => (0.0, 0.0),
        Surface::Extrusion(e) => match e.profile {
            Profile2::Arc(_) | Profile2::Ellipse(_) => (TAU, 0.0),
            _ => (0.0, 0.0),
        },
        Surface::Cylinder(_) | Surface::Cone(_) | Surface::Sphere(_) => (TAU, 0.0),
        Surface::Torus(_) => (TAU, TAU),
        Surface::Nurbs(n) => (TAU, if n.is_torus() { TAU } else { 0.0 }),
    }
}

/// A pcurve as the file writes it, in its 3D curve's parameter.
#[derive(Clone, Debug)]
pub enum Pcurve {
    /// `p + t d`.
    Line { p: Point2, d: Point2 },
    /// `center + a cos t x + b sin t perp(x)`; a circle when `a == b`.
    Conic {
        center: Point2,
        x: Point2,
        a: f64,
        b: f64,
    },
    /// A Bézier segment on `[0, 1]`.
    Bezier(Vec<Point2>),
    /// A fitted cubic B-spline (points with `z = 0`).
    Spline(BSpline),
}

impl Pcurve {
    pub fn eval(&self, t: f64) -> Point2 {
        match self {
            Self::Line { p, d } => *p + *d * t,
            Self::Conic { center, x, a, b } => {
                let (s, c) = t.sin_cos();
                *center + *x * (a * c) + x.perp() * (b * s)
            }
            Self::Bezier(pts) => {
                // de Casteljau
                let mut q = pts.clone();
                for k in 1..q.len() {
                    for i in 0..q.len() - k {
                        q[i] = q[i].lerp(q[i + 1], t);
                    }
                }
                q[0]
            }
            Self::Spline(s) => {
                let p = s.eval(t);
                Point2::new(p.x, p.y)
            }
        }
    }

    pub fn is_fitted(&self) -> bool {
        matches!(self, Self::Spline(_))
    }
}

/// An exact pcurve before it is put in the file's parameter: a conic is held by
/// conjugate semi-diameters, `center + av cos t + bv sin t`.
#[derive(Clone, Debug)]
enum Candidate {
    Line {
        p: Point2,
        d: Point2,
    },
    Conic {
        center: Point2,
        av: Point2,
        bv: Point2,
    },
    Bezier(Vec<Point2>),
}

impl Candidate {
    /// The pcurve in the file's parameter `tau = t + shift`, if it has an exact form there.
    fn finish(self, shift: f64) -> Option<Pcurve> {
        match self {
            Self::Line { p, d } => Some(Pcurve::Line {
                p: p - d * shift,
                d,
            }),
            Self::Conic { center, av, bv } => {
                // t = tau - shift: turn the conjugate pair by the shift
                let (s, c) = shift.sin_cos();
                conic(center, av * c - bv * s, av * s + bv * c)
            }
            Self::Bezier(pts) => (shift == 0.0).then_some(Pcurve::Bezier(pts)),
        }
    }
}

/// The conic `center + av cos t + bv sin t` as a STEP conic of the same parameter, when
/// `av` and `bv` are perpendicular, turn counter-clockwise (STEP's 2D placement has
/// `y = perp(x)`) and `|av| >= |bv|`: a reader keeps an ellipse's first semi-axis the
/// major one, turning the frame and the parameter a quarter turn otherwise (OCP does).
fn conic(center: Point2, av: Point2, bv: Point2) -> Option<Pcurve> {
    let (a, b) = (av.length(), bv.length());
    if !(a > 0.0 && b > 0.0) {
        return None;
    }
    if av.dot(bv).abs() > 1e-12 * a * b || av.cross(bv) <= 0.0 || b > a * (1.0 + 1e-12) {
        return None;
    }
    let b = if (a - b).abs() <= 1e-12 * a { a } else { b };
    Some(Pcurve::Conic {
        center,
        x: av / a,
        a,
        b,
    })
}

/// The exact image of a 3D curve lying in a STEP plane, in the curve's own parameter.
fn in_plane(frame: &Frame, curve: &Curve3) -> Option<Candidate> {
    let line = |p0: Point3, p1: Point3| Candidate::Line {
        p: frame.coords(p0),
        d: frame.vec2(p1 - p0),
    };
    let ellipse = |center: Point3, normal: Point3, ref_dir: Point3, a: f64, b: f64| {
        Some(Candidate::Conic {
            center: frame.coords(center),
            av: frame.vec2(ref_dir) * a,
            bv: frame.vec2(normal.cross(ref_dir)) * b,
        })
    };
    match curve {
        Curve3::Line(l) => Some(line(l.p0, l.p1)),
        Curve3::Arc(a) => ellipse(a.center, a.axis, a.ref_dir, a.radius, a.radius),
        Curve3::Quad(q) => Some(Candidate::Bezier(
            [q.p0, q.p1, q.p2]
                .iter()
                .map(|&p| frame.coords(p))
                .collect(),
        )),
        Curve3::Cubic(c) => Some(Candidate::Bezier(
            [c.p0, c.p1, c.p2, c.p3]
                .iter()
                .map(|&p| frame.coords(p))
                .collect(),
        )),
        Curve3::Ssi(s) => match s.kind {
            SsiKind::Line(l) => Some(line(l.p0, l.p1)),
            SsiKind::Ellipse(e) => ellipse(e.center, e.normal, e.ref_dir, e.a, e.b),
        },
        Curve3::Numeric(_) => None,
    }
}

/// The exact image of a kernel pcurve under an affine uv map.
fn mapped(map: &UvMap, pc: &Curve2) -> Option<Candidate> {
    let UvMap::Affine { .. } = map else {
        return None;
    };
    match pc {
        Curve2::Line(l) => Some(Candidate::Line {
            p: map.apply(l.p0),
            d: map.vector(l.p1 - l.p0)?,
        }),
        Curve2::Arc(a) => Some(Candidate::Conic {
            center: map.apply(a.center),
            av: map.vector(Point2::new(a.radius, 0.0))?,
            bv: map.vector(Point2::new(0.0, a.radius))?,
        }),
        Curve2::Ellipse(e) => {
            let (ex, ey) = e.axes();
            Some(Candidate::Conic {
                center: map.apply(e.center),
                av: map.vector(ex * e.rx)?,
                bv: map.vector(ey * e.ry)?,
            })
        }
        Curve2::Quad(q) => Some(Candidate::Bezier(
            [q.p0, q.p1, q.p2].iter().map(|&p| map.apply(p)).collect(),
        )),
        Curve2::Cubic(c) => Some(Candidate::Bezier(
            [c.p0, c.p1, c.p2, c.p3]
                .iter()
                .map(|&p| map.apply(p))
                .collect(),
        )),
        Curve2::Ssi(_) | Curve2::Numeric(_) => None,
    }
}

/// One coedge's pcurve to find: its surfaces and maps, and how the file's 3D curve's
/// parameter `tau` relates to the kernel's.
pub struct Job<'a> {
    pub surface: &'a Surface,
    pub geom: &'a StepGeom,
    pub map: UvMap,
    pub pcurve: &'a Curve2,
    /// The kernel's 3D curve (exact edges) and the shift `tau = t + shift`.
    pub curve: &'a Curve3,
    pub shift: f64,
    /// The fitted 3D B-spline and its nodes (spline parameter, kernel `t`), for a numeric
    /// edge.
    pub fitted: Option<(&'a BSpline, &'a [(f64, f64)])>,
    /// The file curve's parameter range, increasing.
    pub range: (f64, f64),
    /// The largest distance allowed between the surface on an exact pcurve and the 3D
    /// curve (half the declared uncertainty), and the fit's target (the fit tolerance,
    /// no more than that).
    pub exact_bar: f64,
    pub fit_target: f64,
}

/// Why a pcurve could not be written.
#[derive(Clone, Debug)]
pub enum PcurveError {
    TooManyPoints { deviation: f64 },
    OffCurve { gap: f64 },
    NotFinite,
}

impl std::fmt::Display for PcurveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooManyPoints { deviation } => write!(
                f,
                "a pcurve of {MAX_CONTROL_POINTS} control points still deviates {deviation:.3e}"
            ),
            Self::OffCurve { gap } => write!(
                f,
                "the surface on it is {gap:.3e} off the 3D curve, over half the uncertainty"
            ),
            Self::NotFinite => write!(f, "the kernel's pcurve is undefined along the edge"),
        }
    }
}

impl Job<'_> {
    /// The file's 3D curve at `tau`.
    fn curve3(&self, tau: f64) -> Point3 {
        match self.fitted {
            Some((s, _)) => s.eval(tau),
            None => self.curve.eval(tau - self.shift),
        }
    }

    /// What a pcurve is fitted to at `tau`: the 3D curve of an exact edge; for a numeric
    /// edge, the surface at the 3D B-spline's projection (the B-spline is itself up to
    /// the fit tolerance off the surface, so held to it the fit could never converge).
    fn reference(&self, tau: f64) -> Point3 {
        match self.fitted {
            None => self.curve3(tau),
            Some(_) => match self.target_uv(tau) {
                Some(uv) if self.geom.in_domain(uv) => self.geom.eval(uv),
                _ => Point3::new(f64::NAN, f64::NAN, f64::NAN),
            },
        }
    }

    /// The largest distance between the STEP surface on `pc` and the file's 3D curve.
    fn gap(&self, pc: &Pcurve, a: f64, b: f64, n: usize) -> f64 {
        let mut worst: f64 = 0.0;
        for k in 0..=n {
            let tau = a + (b - a) * k as f64 / n as f64;
            let uv = pc.eval(tau);
            if !self.geom.in_domain(uv) {
                return f64::INFINITY;
            }
            let d = self.geom.eval(uv).distance(self.curve3(tau));
            worst = worst.max(if d.is_finite() { d } else { f64::INFINITY });
        }
        worst
    }

    /// The exact pcurve at `tau`, in STEP parameters.
    fn target_uv(&self, tau: f64) -> Option<Point2> {
        let uv = match self.fitted {
            None => self.pcurve.eval(tau - self.shift),
            Some((spline, nodes)) => {
                // the kernel's pcurve at the nearest node gives the branch; the point is
                // the fitted curve's projection onto the surface
                let k = nodes
                    .partition_point(|n| n.0 <= tau)
                    .clamp(1, nodes.len() - 1);
                let (a, b) = (nodes[k - 1], nodes[k]);
                let f = if b.0 > a.0 {
                    (tau - a.0) / (b.0 - a.0)
                } else {
                    0.0
                };
                let reference = self.pcurve.eval(a.1 + (b.1 - a.1) * f);
                let mut uv = self.surface.project_uv(spline.eval(tau))?;
                let (pu, pv) = periods(self.surface);
                if pu > 0.0 {
                    uv.u += pu * ((reference.u - uv.u) / pu).round();
                }
                if pv > 0.0 {
                    uv.v += pv * ((reference.v - uv.v) / pv).round();
                }
                // at a pole or apex `u` is undefined, and rounding gives it any value where the
                // point is nearer to the axis than the fit's accuracy: keep the reference's,
                // the angle the curve arrives at
                if self.surface.normal(uv.u, uv.v).is_none()
                    || self.surface.du(uv.u, uv.v).length() <= 1e-3 * self.fit_target
                {
                    uv.u = reference.u;
                }
                uv
            }
        };
        if !(uv.u.is_finite() && uv.v.is_finite()) {
            return None;
        }
        Some(self.map.apply(uv))
    }

    /// The largest distance between the STEP surface on `pc` and the reference (`reference`),
    /// at `n` + 1 equally spaced parameters of `[a, b]`.
    fn deviation(&self, pc: &Pcurve, a: f64, b: f64, n: usize, skip_ends: bool) -> f64 {
        self.deviation_with(pc, a, b, n, skip_ends, &mut |tau| self.reference(tau))
    }

    /// `deviation`, with the reference given (the fit memoizes it: a span's samples recur
    /// from pass to pass, and a numeric edge's reference is a projection).
    fn deviation_with(
        &self,
        pc: &Pcurve,
        a: f64,
        b: f64,
        n: usize,
        skip_ends: bool,
        reference: &mut dyn FnMut(f64) -> Point3,
    ) -> f64 {
        let mut worst: f64 = 0.0;
        for k in 0..=n {
            if skip_ends && (k == 0 || k == n) {
                continue;
            }
            let tau = a + (b - a) * k as f64 / n as f64;
            let uv = pc.eval(tau);
            if !self.geom.in_domain(uv) {
                return f64::INFINITY;
            }
            let d = self.geom.eval(uv).distance(reference(tau));
            worst = worst.max(if d.is_finite() { d } else { f64::INFINITY });
        }
        worst
    }

    /// The pcurve: exact where the image allows, else fitted.
    pub fn solve(&self) -> Result<Pcurve, PcurveError> {
        let exact = if self.fitted.is_some() {
            None
        } else if let StepGeom::Plane(frame) = self.geom {
            in_plane(frame, self.curve).or_else(|| mapped(&self.map, self.pcurve))
        } else {
            mapped(&self.map, self.pcurve)
        };
        // The kernel's pcurve is in the kernel's `t`, the file's in `tau = t + shift`
        // (a line moves back by the shift: on a sphere `v` and `v + 2 pi` are the same
        // point, but only one is in its parameter range; a conic turns its semi-diameters)
        let exact = exact.and_then(|c| c.finish(self.shift));
        if let Some(pc) = exact {
            let (a, b) = self.range;
            if self.deviation(&pc, a, b, EXACT_SAMPLES, false) <= self.exact_bar {
                return Ok(pc);
            }
        }
        self.fit()
    }

    fn fit(&self) -> Result<Pcurve, PcurveError> {
        let (a, b) = self.range;
        let at = |tau: f64| -> Result<Point3, PcurveError> {
            let uv = self.target_uv(tau).ok_or(PcurveError::NotFinite)?;
            Ok(Point3::new(uv.u, uv.v, 0.0))
        };
        let mut taus: Vec<f64> = (0..INITIAL_POINTS)
            .map(|k| a + (b - a) * k as f64 / (INITIAL_POINTS - 1) as f64)
            .collect();
        let mut pts: Vec<Point3> = taus.iter().map(|&t| at(t)).collect::<Result<_, _>>()?;
        let mut memo: std::collections::HashMap<u64, Point3> = std::collections::HashMap::new();
        let mut reference = |tau: f64| -> Point3 {
            *memo
                .entry(tau.to_bits())
                .or_insert_with(|| self.reference(tau))
        };
        loop {
            let spline = interpolate_at(&taus, &pts);
            let pc = Pcurve::Spline(spline);
            let mut bad = Vec::new();
            let mut worst: f64 = 0.0;
            for i in 0..taus.len() - 1 {
                let d = self.deviation_with(
                    &pc,
                    taus[i],
                    taus[i + 1],
                    SAMPLES_PER_SPAN,
                    false,
                    &mut reference,
                );
                worst = worst.max(d);
                if d > self.fit_target {
                    bad.push(i);
                }
            }
            if bad.is_empty() {
                // what a reader sees: the surface on the pcurve against the 3D curve
                let (a, b) = self.range;
                let n = (SAMPLES_PER_SPAN * (taus.len() - 1)).max(EXACT_SAMPLES);
                let gap = self.gap(&pc, a, b, n);
                if !(gap <= self.exact_bar) {
                    return Err(PcurveError::OffCurve { gap });
                }
                return Ok(pc);
            }
            if taus.len() + bad.len() > MAX_CONTROL_POINTS {
                return Err(PcurveError::TooManyPoints { deviation: worst });
            }
            let mut nt = Vec::with_capacity(taus.len() + bad.len());
            let mut np = Vec::with_capacity(taus.len() + bad.len());
            let mut next = bad.iter().peekable();
            for i in 0..taus.len() {
                nt.push(taus[i]);
                np.push(pts[i]);
                if next.peek() == Some(&&i) {
                    next.next();
                    let tm = 0.5 * (taus[i] + taus[i + 1]);
                    nt.push(tm);
                    np.push(at(tm)?);
                }
            }
            taus = nt;
            pts = np;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Ellipse3, Sphere, SsiCurve3};

    #[test]
    fn a_conic_keeps_its_parameter_or_is_refused() {
        let c = Point2::new(1.0, 2.0);
        // a circle and an ellipse turning counter-clockwise
        let Some(Pcurve::Conic { a, b, .. }) =
            conic(c, Point2::new(2.0, 0.0), Point2::new(0.0, 2.0))
        else {
            panic!("a circle")
        };
        assert_eq!(a, b);
        let e = conic(c, Point2::new(0.0, 3.0), Point2::new(-1.0, 0.0)).unwrap();
        for k in 0..8 {
            let t = k as f64 * 0.8;
            let want = c + Point2::new(0.0, 3.0) * t.cos() + Point2::new(-1.0, 0.0) * t.sin();
            assert!(e.eval(t).distance(want) < 1e-12);
        }
        // clockwise: the parameter would run backwards
        assert!(conic(c, Point2::new(1.0, 0.0), Point2::new(0.0, -1.0)).is_none());
        // conjugate but not perpendicular semi-diameters
        assert!(conic(c, Point2::new(1.0, 0.0), Point2::new(0.5, 1.0)).is_none());
    }

    #[test]
    fn a_bezier_evaluates_by_de_casteljau() {
        let pts = vec![
            Point2::new(0.0, 0.0),
            Point2::new(1.0, 2.0),
            Point2::new(3.0, 2.0),
            Point2::new(4.0, 0.0),
        ];
        let b = Pcurve::Bezier(pts.clone());
        let t: f64 = 0.3;
        let m = 1.0 - t;
        let want = pts[0] * (m * m * m)
            + pts[1] * (3.0 * m * m * t)
            + pts[2] * (3.0 * m * t * t)
            + pts[3] * (t * t * t);
        assert!(b.eval(t).distance(want) < 1e-14);
    }

    #[test]
    fn the_continuous_nurbs_parameter_crosses_the_seam() {
        let n = NurbsSurface::ellipsoid(
            Point3::ZERO,
            [
                Point3::new(1.0, 0.0, 0.0),
                Point3::new(0.0, 1.3, 0.0),
                Point3::new(0.0, 0.0, 0.7),
            ],
        );
        for &(u, v) in &[(0.3, 0.2), (2.0, -1.0), (5.9, 0.4)] {
            let (s0, t0) = n.param_of_angle(u, v);
            let (s1, t1) = n.param_of_angle_continuous(u, v);
            assert!((s0 - s1).abs() < 1e-14 && (t0 - t1).abs() < 1e-14);
        }
        // u = 2 pi is s = 4, and a turn adds 4
        assert!((n.param_of_angle_continuous(TAU, 0.0).0 - 4.0).abs() < 1e-14);
        assert!(
            (n.param_of_angle_continuous(TAU + 0.3, 0.2).0 - 4.0 - n.param_of_angle(0.3, 0.2).0)
                .abs()
                < 1e-14
        );
        let (a, _) = n.param_of_angle_continuous(TAU - 1e-9, 0.0);
        assert!((a - 4.0).abs() < 1e-8);
    }

    #[test]
    fn a_circle_near_a_sphere_pole_is_fitted_within_the_target() {
        // G-5's case: a circle of the sphere passing near its pole
        let sphere = Sphere {
            center: Point3::ZERO,
            axis: Point3::new(0.0, 0.0, 1.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            radius: 0.5,
        };
        let surface = Surface::Sphere(sphere);
        // the plane x = 0.0128 cuts the sphere in a circle through (0.0128, 0, 0.49984)
        let d = 0.0128;
        let r = (0.25f64 - d * d).sqrt();
        let e = Ellipse3 {
            center: Point3::new(d, 0.0, 0.0),
            normal: Point3::new(1.0, 0.0, 0.0),
            ref_dir: Point3::new(0.0, 0.0, 1.0),
            a: r,
            b: r,
        };
        let ssi = SsiCurve3 {
            kind: SsiKind::Ellipse(e),
            t0: -1.0,
            t1: 1.0,
        };
        let curve = Curve3::Ssi(ssi);
        let pcurve = Curve2::Ssi(crate::geom::SsiPcurve2 {
            surface: crate::geom::ProjectSurface::Sphere(sphere),
            curve: ssi,
        });
        let frame = Frame::new(Point3::ZERO, sphere.axis, sphere.ref_dir).unwrap();
        let geom = StepGeom::Sphere(frame, 0.5);
        let target = 0.5e-9;
        let job = Job {
            surface: &surface,
            geom: &geom,
            map: UvMap::IDENTITY,
            pcurve: &pcurve,
            curve: &curve,
            shift: TAU,
            fitted: None,
            range: (TAU - 1.0, TAU + 1.0),
            exact_bar: 2.0 * target,
            fit_target: target,
        };
        let pc = job.solve().unwrap();
        assert!(pc.is_fitted());
        let Pcurve::Spline(s) = &pc else {
            unreachable!()
        };
        assert!(
            s.points.len() <= MAX_CONTROL_POINTS,
            "{} points",
            s.points.len()
        );
        for k in 0..=1000 {
            let tau = TAU - 1.0 + 2.0 * k as f64 / 1000.0;
            let d = geom.eval(pc.eval(tau)).distance(curve.eval(tau - TAU));
            assert!(d <= target, "{d} at {tau}");
        }
    }
}
