//! The constrained rational NURBS surface (`spec/geometry.md` §5, "NURBS fallback").
//!
//! Only the engine creates one, as the image of a circular surface under an affine map
//! (`notes/design-decisions.md`, "NURBS fallback: scope"). The structure is fixed: no
//! author-supplied knots, no knot insertion, no control-point or weight editing. The
//! sources are a sphere (the image is an ellipsoid, gap 4 run 1), a right circular cone
//! (an elliptic cone) and a ring torus (an elliptic torus, run 2).
//!
//! The surface is stored by its affine frame: a centre (the sphere's or torus's centre,
//! the cone's apex) and the images `ax` of three source vectors, which put the source in
//! a fixed local form (right-handed):
//!
//! - sphere: `ax` the images of `r·ref_dir`, `r·perp`, `r·axis`; locally the unit sphere,
//!   `Q(u, v) = (cos v cos u, cos v sin u, sin v)`;
//! - cone: the images of `tan(a)·ref_dir`, `tan(a)·perp`, `axis`; locally the cone
//!   `rho = z, z >= 0`, `Q(u, v) = (v cos u, v sin u, v)` with `v` the source's axial
//!   distance from the apex;
//! - torus: the images of `R·ref_dir`, `R·perp`, `R·axis`; locally the torus of major
//!   radius 1 and minor radius `m = r / R`,
//!   `Q(u, v) = ((1 + m cos v) cos u, (1 + m cos v) sin u, m sin v)`.
//!
//! `eval(u, v) = center + L Q(u, v)`, `L = [ax0 ax1 ax2]`. The natural uv is the source
//! surface's, so a pcurve on the source is the same pcurve on its image. The rational
//! B-spline form (`rational_form`: quarter-arc circles of degree 2, the cone's rulings
//! of degree 1) is a fixed reparameterization of that uv, `param_of_angle`; it is what
//! STEP carries and what bounds the surface. Both forms evaluate the same points.

use crate::linalg::{Point2, Point3};

/// The circular surface a NURBS surface is the affine image of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NurbsSource {
    /// A sphere: the image is an ellipsoid.
    Sphere,
    /// A right circular cone: the image is an elliptic cone. `v0..v1` is the range of `v`
    /// (the axial distance from the apex) its faces use, which bounds the rational form.
    Cone { v0: f64, v1: f64 },
    /// A ring torus of local minor radius `minor` (in `(0, 1)`): the image is an elliptic
    /// torus. `v_mid` is the source's branch of `v` (`geom::Torus::v_mid`).
    Torus { minor: f64, v_mid: f64 },
}

/// The affine image of a sphere, a cone or a ring torus, in its rational B-spline form.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NurbsSurface {
    pub source: NurbsSource,
    pub center: Point3,
    /// Images of the source's local frame vectors (see the module doc); `det > 0`.
    pub ax: [Point3; 3],
}

/// Weight of a quarter arc's middle control point, `cos(pi/4)`.
const W_MID: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// A full circle's knots: four quarter arcs over `[0, 4]`, every interior knot doubled
/// (the spans are rational Bézier quarter arcs).
const CIRCLE_KNOTS: [f64; 12] = [0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0, 4.0];
/// The sphere's meridian, two quarter arcs over `[0, 2]`.
const MERIDIAN_KNOTS: [f64; 8] = [0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0];
/// The cone's ruling, one linear span over `[0, 1]`.
const RULING_KNOTS: [f64; 4] = [0.0, 0.0, 1.0, 1.0];

/// Unit-circle control points of four quarter arcs and their weights, from angle 0.
const CIRCLE: [(f64, f64, f64); 9] = [
    (1.0, 0.0, 1.0),
    (1.0, 1.0, W_MID),
    (0.0, 1.0, 1.0),
    (-1.0, 1.0, W_MID),
    (-1.0, 0.0, 1.0),
    (-1.0, -1.0, W_MID),
    (0.0, -1.0, 1.0),
    (1.0, -1.0, W_MID),
    (1.0, 0.0, 1.0),
];
/// The meridian half circle `(rho, z)` from the south pole to the north, and weights.
const MERIDIAN: [(f64, f64, f64); 5] = [
    (0.0, -1.0, 1.0),
    (1.0, -1.0, W_MID),
    (1.0, 0.0, 1.0),
    (1.0, 1.0, W_MID),
    (0.0, 1.0, 1.0),
];

/// The parameter of a rational quarter arc (end weights 1, middle `cos(pi/4)`) at the angle
/// `phi` in `[0, pi/2]` from its start: with `tau = tan(phi/2)`,
/// `s = sqrt2 tau / (1 + (sqrt2 - 1) tau)`. Its inverse is `arc_angle`.
fn arc_param(phi: f64) -> f64 {
    let tau = (0.5 * phi).tan();
    let r2 = std::f64::consts::SQRT_2;
    r2 * tau / (1.0 + (r2 - 1.0) * tau)
}

fn arc_angle(s: f64) -> f64 {
    let r2 = std::f64::consts::SQRT_2;
    // tau = s / (sqrt2 (1 - s) + s)
    2.0 * (s / (r2 * (1.0 - s) + s)).atan()
}

/// The rational-form parameter of an angle measured in quarter arcs from 0: `angle` in
/// `[0, n pi/2]` maps to `[0, n]`.
fn quarter_param(angle: f64, n: usize) -> f64 {
    let q = std::f64::consts::FRAC_PI_2;
    let k = ((angle / q).floor().max(0.0) as usize).min(n - 1);
    k as f64 + arc_param(angle - k as f64 * q)
}

fn quarter_angle(s: f64, n: usize) -> f64 {
    let k = (s.floor().max(0.0) as usize).min(n - 1);
    k as f64 * std::f64::consts::FRAC_PI_2 + arc_angle(s - k as f64)
}

/// Bernstein weights of degree 1 or 2 at local parameter `t` in `[0, 1]`.
fn bernstein(degree: usize, t: f64) -> [f64; 3] {
    let s = 1.0 - t;
    match degree {
        1 => [s, t, 0.0],
        _ => [s * s, 2.0 * s * t, t * t],
    }
}

/// A rational B-spline surface whose interior knots all have full multiplicity (each span
/// is a rational Bézier patch): control points `[i][j]` (`i` along `u`), weights, knots.
#[derive(Clone, Debug)]
pub struct RationalForm {
    pub u_degree: usize,
    pub v_degree: usize,
    pub u_knots: Vec<f64>,
    pub v_knots: Vec<f64>,
    pub points: Vec<Vec<Point3>>,
    pub weights: Vec<Vec<f64>>,
}

impl RationalForm {
    /// Evaluate at `(s, t)` (the span's rational Bézier patch, in homogeneous coordinates).
    pub fn eval(&self, s: f64, t: f64) -> Point3 {
        let nsu = (self.points.len() - 1) / self.u_degree;
        let nsv = (self.points[0].len() - 1) / self.v_degree;
        let ks = (s.floor().max(0.0) as usize).min(nsu - 1);
        let kt = (t.floor().max(0.0) as usize).min(nsv - 1);
        let bs = bernstein(self.u_degree, s - ks as f64);
        let bt = bernstein(self.v_degree, t - kt as f64);
        let (mut num, mut den) = (Point3::ZERO, 0.0);
        for (a, ba) in bs.iter().enumerate().take(self.u_degree + 1) {
            for (b, bb) in bt.iter().enumerate().take(self.v_degree + 1) {
                let (i, j) = (self.u_degree * ks + a, self.v_degree * kt + b);
                let c = ba * bb * self.weights[i][j];
                num += self.points[i][j] * c;
                den += c;
            }
        }
        num / den
    }

    /// The box of the control net: it holds the surface (convex hull property, all weights
    /// positive).
    pub fn bounds(&self) -> (Point3, Point3) {
        let mut lo = Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut hi = -lo;
        for row in &self.points {
            for p in row {
                lo = Point3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
                hi = Point3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
            }
        }
        (lo, hi)
    }
}

impl NurbsSurface {
    /// The ellipsoid that is the image of a sphere, given the images of its centre and of
    /// its three frame radii.
    pub fn ellipsoid(center: Point3, ax: [Point3; 3]) -> Self {
        Self {
            source: NurbsSource::Sphere,
            center,
            ax,
        }
    }

    /// The elliptic cone that is the image of a right circular cone, given the image of
    /// its apex and of `tan(a)·ref_dir`, `tan(a)·perp`, `axis`, and the range of `v` its
    /// faces use.
    pub fn cone(apex: Point3, ax: [Point3; 3], v_range: (f64, f64)) -> Self {
        Self {
            source: NurbsSource::Cone {
                v0: v_range.0,
                v1: v_range.1,
            },
            center: apex,
            ax,
        }
    }

    /// The elliptic torus that is the image of a ring torus, given the image of its centre
    /// and of `R·ref_dir`, `R·perp`, `R·axis`, its minor-to-major ratio and `v` branch.
    pub fn torus(center: Point3, ax: [Point3; 3], minor: f64, v_mid: f64) -> Self {
        Self {
            source: NurbsSource::Torus { minor, v_mid },
            center,
            ax,
        }
    }

    pub fn is_ellipsoid(&self) -> bool {
        matches!(self.source, NurbsSource::Sphere)
    }

    pub fn is_cone(&self) -> bool {
        matches!(self.source, NurbsSource::Cone { .. })
    }

    pub fn is_torus(&self) -> bool {
        matches!(self.source, NurbsSource::Torus { .. })
    }

    /// The surface's name in messages and labels.
    pub fn kind_name(&self) -> &'static str {
        match self.source {
            NurbsSource::Sphere => "ellipsoid",
            NurbsSource::Cone { .. } => "elliptic cone",
            NurbsSource::Torus { .. } => "elliptic torus",
        }
    }

    /// `det [ax0 ax1 ax2]` (positive).
    pub fn det(&self) -> f64 {
        self.ax[0].dot(self.ax[1].cross(self.ax[2]))
    }

    /// The point of the local source surface's frame that `p` maps from:
    /// `L^-1 (p - center)`, `L = [ax0 ax1 ax2]`.
    pub fn local(&self, p: Point3) -> Point3 {
        self.local_vector(p - self.center)
    }

    /// `L^-1 d`.
    pub fn local_vector(&self, d: Point3) -> Point3 {
        let det = self.det();
        Point3::new(
            d.dot(self.ax[1].cross(self.ax[2])) / det,
            d.dot(self.ax[2].cross(self.ax[0])) / det,
            d.dot(self.ax[0].cross(self.ax[1])) / det,
        )
    }

    /// The image of a source-frame point.
    pub fn world(&self, q: Point3) -> Point3 {
        self.center + self.ax[0] * q.x + self.ax[1] * q.y + self.ax[2] * q.z
    }

    /// The image of a source-frame vector.
    pub fn world_vector(&self, q: Point3) -> Point3 {
        self.ax[0] * q.x + self.ax[1] * q.y + self.ax[2] * q.z
    }

    /// `L^-T g`: a local covector (a gradient) in world coordinates.
    pub fn world_covector(&self, g: Point3) -> Point3 {
        (self.ax[1].cross(self.ax[2]) * g.x
            + self.ax[2].cross(self.ax[0]) * g.y
            + self.ax[0].cross(self.ax[1]) * g.z)
            / self.det()
    }

    /// The local point `Q(u, v)` and its derivatives `Q_u`, `Q_v`, `Q_uu`, `Q_uv`, `Q_vv`.
    fn local_jet(&self, u: f64, v: f64) -> [Point3; 6] {
        let (su, cu) = u.sin_cos();
        let (sv, cv) = v.sin_cos();
        match self.source {
            NurbsSource::Sphere => [
                Point3::new(cv * cu, cv * su, sv),
                Point3::new(-cv * su, cv * cu, 0.0),
                Point3::new(-sv * cu, -sv * su, cv),
                Point3::new(-cv * cu, -cv * su, 0.0),
                Point3::new(sv * su, -sv * cu, 0.0),
                Point3::new(-cv * cu, -cv * su, -sv),
            ],
            NurbsSource::Cone { .. } => [
                Point3::new(v * cu, v * su, v),
                Point3::new(-v * su, v * cu, 0.0),
                Point3::new(cu, su, 1.0),
                Point3::new(-v * cu, -v * su, 0.0),
                Point3::new(-su, cu, 0.0),
                Point3::ZERO,
            ],
            NurbsSource::Torus { minor: m, .. } => {
                let rho = 1.0 + m * cv;
                [
                    Point3::new(rho * cu, rho * su, m * sv),
                    Point3::new(-rho * su, rho * cu, 0.0),
                    Point3::new(-m * sv * cu, -m * sv * su, m * cv),
                    Point3::new(-rho * cu, -rho * su, 0.0),
                    Point3::new(m * sv * su, -m * sv * cu, 0.0),
                    Point3::new(-m * cv * cu, -m * cv * su, -m * sv),
                ]
            }
        }
    }

    pub fn eval(&self, u: f64, v: f64) -> Point3 {
        self.world(self.local_jet(u, v)[0])
    }

    pub fn du(&self, u: f64, v: f64) -> Point3 {
        self.world_vector(self.local_jet(u, v)[1])
    }

    pub fn dv(&self, u: f64, v: f64) -> Point3 {
        self.world_vector(self.local_jet(u, v)[2])
    }

    /// Second derivatives `(d2/du2, d2/dudv, d2/dv2)`.
    pub fn d2(&self, u: f64, v: f64) -> (Point3, Point3, Point3) {
        let j = self.local_jet(u, v);
        (
            self.world_vector(j[3]),
            self.world_vector(j[4]),
            self.world_vector(j[5]),
        )
    }

    /// The natural domain: the source surface's.
    pub fn domain(&self) -> ((f64, f64), (f64, f64)) {
        let tau = std::f64::consts::TAU;
        match self.source {
            NurbsSource::Sphere => (
                (0.0, tau),
                (-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2),
            ),
            NurbsSource::Cone { .. } => ((0.0, tau), (0.0, f64::INFINITY)),
            NurbsSource::Torus { .. } => ((0.0, tau), (0.0, tau)),
        }
    }

    /// Point inversion: the uv of `p`, exact for a point on the surface. A point off it is
    /// projected as the source surface projects it, in the local frame (the sphere
    /// radially, the cone along its axis, the torus onto its tube). `u` in `[0, 2 pi)`;
    /// `u = 0` at a pole or on the axis.
    pub fn project_uv(&self, p: Point3) -> Option<Point2> {
        let q = self.local(p);
        let tau = std::f64::consts::TAU;
        let rho = q.x.hypot(q.y);
        match self.source {
            NurbsSource::Sphere => {
                let len = q.length();
                if !(len > 0.0) {
                    return None;
                }
                // `atan2`, not `asin`: see `Sphere::latitude`
                let v = q.z.atan2(q.x.hypot(q.y));
                if rho <= 1e-12 * len {
                    return Some(Point2::new(0.0, v));
                }
                Some(Point2::new(q.y.atan2(q.x).rem_euclid(tau), v))
            }
            NurbsSource::Cone { .. } => {
                if !q.z.is_finite() {
                    return None;
                }
                let u = if rho > 1e-12 * q.z.abs() {
                    q.y.atan2(q.x).rem_euclid(tau)
                } else {
                    0.0
                };
                Some(Point2::new(u, q.z))
            }
            NurbsSource::Torus { v_mid, .. } => {
                let u = if rho > 1e-12 {
                    q.y.atan2(q.x).rem_euclid(tau)
                } else {
                    0.0
                };
                let v = q.z.atan2(rho - 1.0);
                let v = v + tau * ((v_mid - v) / tau).round();
                Some(Point2::new(u, v))
            }
        }
    }

    /// The local implicit function and its gradient in the local frame: zero on the
    /// surface, negative inside (dimensionless). The sphere's is `|q|^2 - 1`; the cone's
    /// and the torus's are the local signed distances `(rho - z) / sqrt2` and
    /// `|(rho - 1, z)| - minor`.
    fn local_implicit(&self, q: Point3) -> (f64, Point3) {
        let rho = q.x.hypot(q.y);
        let radial = if rho > 0.0 {
            (q.x / rho, q.y / rho)
        } else {
            (1.0, 0.0)
        };
        match self.source {
            NurbsSource::Sphere => (q.dot(q) - 1.0, q * 2.0),
            NurbsSource::Cone { .. } => {
                let s = std::f64::consts::FRAC_1_SQRT_2;
                ((rho - q.z) * s, Point3::new(radial.0 * s, radial.1 * s, -s))
            }
            NurbsSource::Torus { minor, .. } => {
                let (a, b) = (rho - 1.0, q.z);
                let len = a.hypot(b);
                let (ga, gb) = if len > 0.0 {
                    (a / len, b / len)
                } else {
                    (1.0, 0.0)
                };
                (len - minor, Point3::new(ga * radial.0, ga * radial.1, gb))
            }
        }
    }

    /// The implicit equation, mapped: `f(p) = g(L^-1 (p - center))` for the local
    /// implicit function `g` (`local_implicit`): zero on the surface, negative inside.
    pub fn implicit(&self, p: Point3) -> f64 {
        self.local_implicit(self.local(p)).0
    }

    /// The gradient of `implicit`: `L^-T grad g`.
    pub fn implicit_gradient(&self, p: Point3) -> Point3 {
        self.world_covector(self.local_implicit(self.local(p)).1)
    }

    /// The outward unit normal at a point of the surface (defined at the ellipsoid's
    /// poles too; at the cone's apex it is the normal of the ruling through `u = 0`).
    pub fn normal_at(&self, p: Point3) -> Option<Point3> {
        self.implicit_gradient(p).normalize()
    }

    /// The first-order distance of `p` from the surface, `f / |grad f|`: signed, positive
    /// outside, exact to first order near the surface.
    pub fn approx_distance(&self, p: Point3) -> f64 {
        let (f, g) = self.local_implicit(self.local(p));
        let g = self.world_covector(g).length();
        if g > 0.0 { f / g } else { 0.0 }
    }

    /// Singular values of `L`, largest first.
    pub fn semi_axes(&self) -> [f64; 3] {
        // eigenvalues of the symmetric L^T L
        let a = &self.ax;
        let g = [
            [a[0].dot(a[0]), a[0].dot(a[1]), a[0].dot(a[2])],
            [a[1].dot(a[0]), a[1].dot(a[1]), a[1].dot(a[2])],
            [a[2].dot(a[0]), a[2].dot(a[1]), a[2].dot(a[2])],
        ];
        let mut ev = sym3_eigenvalues(g);
        ev.sort_by(|x, y| y.total_cmp(x));
        [
            ev[0].max(0.0).sqrt(),
            ev[1].max(0.0).sqrt(),
            ev[2].max(0.0).sqrt(),
        ]
    }

    /// The semi-axes `(a, b)`, `a >= b`, of the ellipse `ax0`, `ax1` span (the cone's
    /// section at `v = 1`, the torus's unit circle).
    fn section_semi_axes(&self) -> (f64, f64) {
        let (p, q) = (self.ax[0], self.ax[1]);
        let (g00, g01, g11) = (p.dot(p), p.dot(q), q.dot(q));
        let mean = 0.5 * (g00 + g11);
        let d = (0.25 * (g00 - g11).powi(2) + g01 * g01).sqrt();
        ((mean + d).max(0.0).sqrt(), (mean - d).max(0.0).sqrt())
    }

    /// A lower bound on the radius of curvature of the surface near the local point at
    /// `v` (the ellipsoid's and torus's anywhere; the cone's on its section at `v`).
    pub fn min_curvature_radius_at(&self, v: f64) -> f64 {
        let s = self.semi_axes();
        match self.source {
            NurbsSource::Sphere => s[2] * s[2] / s[0],
            NurbsSource::Cone { .. } => {
                let (a, b) = self.section_semi_axes();
                (v.abs() * b * b / a).max(0.0)
            }
            NurbsSource::Torus { minor, .. } => minor * s[2] * s[2] / s[0],
        }
    }

    /// The smallest radius of curvature anywhere on the ellipsoid or torus.
    pub fn min_curvature_radius(&self) -> f64 {
        self.min_curvature_radius_at(1.0)
    }

    /// The surface's length scale near `p`: the ellipsoid's and torus's largest radius,
    /// the cone's distance of `p` from its apex.
    pub fn scale_at(&self, p: Point3) -> f64 {
        match self.source {
            NurbsSource::Cone { .. } => (p - self.center).length(),
            NurbsSource::Torus { minor, .. } => self.semi_axes()[0] * (1.0 + minor),
            NurbsSource::Sphere => self.semi_axes()[0],
        }
    }

    /// The largest semi-axis, the ellipsoid's length scale (the torus's outer radius,
    /// the cone's at the far end of its range).
    pub fn scale(&self) -> f64 {
        let s = self.semi_axes()[0];
        match self.source {
            NurbsSource::Sphere => s,
            NurbsSource::Torus { minor, .. } => s * (1.0 + minor),
            NurbsSource::Cone { v0, v1 } => s * v0.abs().max(v1.abs()) * std::f64::consts::SQRT_2,
        }
    }

    /// Half extents of the axis-aligned box around the whole ellipsoid or torus about its
    /// centre (exact): the support of the local surface along `L^T e_k`.
    pub fn half_extents(&self) -> Point3 {
        let a = &self.ax;
        let support = |d: Point3| {
            let w = Point3::new(a[0].dot(d), a[1].dot(d), a[2].dot(d));
            match self.source {
                NurbsSource::Torus { minor, .. } => w.x.hypot(w.y) + minor * w.length(),
                _ => w.length(),
            }
        };
        Point3::new(
            support(Point3::new(1.0, 0.0, 0.0)),
            support(Point3::new(0.0, 1.0, 0.0)),
            support(Point3::new(0.0, 0.0, 1.0)),
        )
    }

    /// The image under an affine map, given its linear part `lin` (images of the axes) and
    /// the image of the centre. A map with a negative determinant reverses the longitude:
    /// the returned flag says so (`u -> 2 pi - u`, keeping the frame right-handed).
    pub fn mapped(&self, center: Point3, lin: impl Fn(Point3) -> Point3) -> (Self, bool) {
        let ax = [lin(self.ax[0]), lin(self.ax[1]), lin(self.ax[2])];
        let flip = ax[0].dot(ax[1].cross(ax[2])) < 0.0;
        let ax = if flip { [ax[0], -ax[1], ax[2]] } else { ax };
        (
            Self {
                source: self.source,
                center,
                ax,
            },
            flip,
        )
    }

    // ---- the rational B-spline form

    /// The torus's minor circle starts its rational form at `v_mid - pi`, opposite the
    /// branch its faces use, so no face crosses the form's seam in `v`.
    fn torus_v_start(v_mid: f64) -> f64 {
        v_mid - std::f64::consts::PI
    }

    /// The rational B-spline form: control points (`[i][j]`, `i` along `u`), weights and
    /// knots. The ellipsoid's is degree 2 × 2, 9 × 5; the cone's degree 2 × 1, 9 × 2 over
    /// its `v` range; the torus's degree 2 × 2, 9 × 9.
    pub fn rational_form(&self) -> RationalForm {
        let mut points = Vec::with_capacity(CIRCLE.len());
        let mut weights = Vec::with_capacity(CIRCLE.len());
        let (v_degree, v_knots): (usize, Vec<f64>) = match self.source {
            NurbsSource::Sphere => (2, MERIDIAN_KNOTS.to_vec()),
            NurbsSource::Cone { .. } => (1, RULING_KNOTS.to_vec()),
            NurbsSource::Torus { .. } => (2, CIRCLE_KNOTS.to_vec()),
        };
        for &(cx, cy, wu) in &CIRCLE {
            let (mut row, mut wrow) = (Vec::new(), Vec::new());
            match self.source {
                NurbsSource::Sphere => {
                    for &(rho, z, wv) in &MERIDIAN {
                        row.push(self.world(Point3::new(cx * rho, cy * rho, z)));
                        wrow.push(wu * wv);
                    }
                }
                NurbsSource::Cone { v0, v1 } => {
                    for v in [v0, v1] {
                        row.push(self.world(Point3::new(cx * v, cy * v, v)));
                        wrow.push(wu);
                    }
                }
                NurbsSource::Torus { minor, v_mid } => {
                    let (s0, c0) = Self::torus_v_start(v_mid).sin_cos();
                    for &(mx, mz, wv) in &CIRCLE {
                        // the minor circle's control point, turned to start at v_start
                        let (x, z) = (c0 * mx - s0 * mz, s0 * mx + c0 * mz);
                        let rho = 1.0 + minor * x;
                        row.push(self.world(Point3::new(cx * rho, cy * rho, minor * z)));
                        wrow.push(wu * wv);
                    }
                }
            }
            points.push(row);
            weights.push(wrow);
        }
        RationalForm {
            u_degree: 2,
            v_degree,
            u_knots: CIRCLE_KNOTS.to_vec(),
            v_knots,
            points,
            weights,
        }
    }

    /// The rational-form parameter `(s, t)` of the natural `(u, v)`: `s` in `[0, 4]`; `t`
    /// in `[0, 2]` (ellipsoid), `[0, 1]` (cone, linear in `v` over its range) or `[0, 4]`
    /// (torus).
    pub fn param_of_angle(&self, u: f64, v: f64) -> (f64, f64) {
        let tau = std::f64::consts::TAU;
        let s = quarter_param(u.rem_euclid(tau), 4);
        let t = match self.source {
            NurbsSource::Sphere => quarter_param(v + std::f64::consts::FRAC_PI_2, 2),
            NurbsSource::Cone { v0, v1 } => (v - v0) / (v1 - v0),
            NurbsSource::Torus { v_mid, .. } => {
                quarter_param((v - Self::torus_v_start(v_mid)).rem_euclid(tau), 4)
            }
        };
        (s, t)
    }

    /// `param_of_angle` without wrapping `u` (or the torus's `v`) into one period: a turn
    /// of `u` adds 4 to `s`, so the map is continuous and increasing along a pcurve, and a
    /// face on the far side of the seam (`u = 2 pi`) gets `s = 4`, not 0. STEP export
    /// writes pcurves in this (s, t).
    pub fn param_of_angle_continuous(&self, u: f64, v: f64) -> (f64, f64) {
        let tau = std::f64::consts::TAU;
        let s = quarter_param(u.rem_euclid(tau), 4) + 4.0 * (u / tau).floor();
        let t = match self.source {
            NurbsSource::Sphere => quarter_param(v + std::f64::consts::FRAC_PI_2, 2),
            NurbsSource::Cone { v0, v1 } => (v - v0) / (v1 - v0),
            NurbsSource::Torus { v_mid, .. } => {
                let w = v - Self::torus_v_start(v_mid);
                quarter_param(w.rem_euclid(tau), 4) + 4.0 * (w / tau).floor()
            }
        };
        (s, t)
    }

    /// The natural `(u, v)` of a rational-form parameter.
    pub fn angle_of_param(&self, s: f64, t: f64) -> (f64, f64) {
        let u = quarter_angle(s, 4);
        let v = match self.source {
            NurbsSource::Sphere => quarter_angle(t, 2) - std::f64::consts::FRAC_PI_2,
            NurbsSource::Cone { v0, v1 } => v0 + t * (v1 - v0),
            NurbsSource::Torus { v_mid, .. } => Self::torus_v_start(v_mid) + quarter_angle(t, 4),
        };
        (u, v)
    }

    /// Evaluate the rational form at `(s, t)`.
    pub fn eval_rational(&self, s: f64, t: f64) -> Point3 {
        self.rational_form().eval(s, t)
    }

    /// The box of the control net: it holds the surface (the cone's over its range).
    pub fn control_bounds(&self) -> (Point3, Point3) {
        self.rational_form().bounds()
    }
}

/// The rotation about the z axis, as an angle, that makes the images of the x and y axes
/// under `lin` perpendicular: a cone or torus built turned by it about its axis and then
/// mapped has its section ellipse's principal semi-axes as `ax0`, `ax1` (its control net
/// lies along them). The angle nearest 0 is taken, so a scale along the axes gives 0.
pub(crate) fn principal_turn(lin: [Point3; 3]) -> f64 {
    let (p, q) = (lin[0], lin[1]);
    let (g00, g01, g11) = (p.dot(p), p.dot(q), q.dot(q));
    if g01.abs() <= 1e-15 * (g00 + g11) {
        return 0.0;
    }
    // the eigenvector angle of [[g00 g01] [g01 g11]]
    let theta = 0.5 * (2.0 * g01).atan2(g00 - g11);
    // the nearest of theta + k pi/2 to 0
    let q4 = std::f64::consts::FRAC_PI_2;
    theta - q4 * (theta / q4).round()
}

/// Eigenpairs of a symmetric 3x3 matrix by cyclic Jacobi rotations: the eigenvalues and
/// unit eigenvectors (orthonormal), in no particular order.
pub(crate) fn sym3_eigen(a: [[f64; 3]; 3]) -> [(f64, Point3); 3] {
    let mut a = a;
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..64 {
        let off = a[0][1].powi(2) + a[0][2].powi(2) + a[1][2].powi(2);
        let diag = a[0][0].powi(2) + a[1][1].powi(2) + a[2][2].powi(2);
        if off <= 1e-32 * diag || off == 0.0 {
            break;
        }
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if a[p][q] == 0.0 {
                continue;
            }
            let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
            let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
            let t = if theta == 0.0 { 1.0 } else { t };
            let c = 1.0 / (t * t + 1.0).sqrt();
            let s = t * c;
            // a <- Jᵀ a J, v <- v J for the rotation J in the (p, q) plane
            for k in 0..3 {
                let (akp, akq) = (a[k][p], a[k][q]);
                a[k][p] = c * akp - s * akq;
                a[k][q] = s * akp + c * akq;
            }
            for k in 0..3 {
                let (apk, aqk) = (a[p][k], a[q][k]);
                a[p][k] = c * apk - s * aqk;
                a[q][k] = s * apk + c * aqk;
            }
            for row in v.iter_mut() {
                let (vp, vq) = (row[p], row[q]);
                row[p] = c * vp - s * vq;
                row[q] = s * vp + c * vq;
            }
        }
    }
    let col = |j: usize| Point3::new(v[0][j], v[1][j], v[2][j]);
    [(a[0][0], col(0)), (a[1][1], col(1)), (a[2][2], col(2))]
}

/// The linear part of a rotation `R` such that `lin · R` maps the unit axes onto the
/// principal semi-axes of the ellipsoid `lin` makes of the unit sphere (`lin linᵀ = U Σ² Uᵀ`,
/// `R = lin⁻¹ U Σ`): a sphere built in the frame `R` and then mapped by `lin` has its
/// ellipsoid's poles at the ends of a principal axis. The principal axis nearest to the
/// image of each unit axis is taken (z first), so an axis-aligned scale gives `R = I`.
/// `None` when `lin` is singular.
pub(crate) fn principal_rotation(lin: [Point3; 3]) -> Option<[Point3; 3]> {
    let mut m = [[0.0; 3]; 3];
    for a in lin {
        let c = [a.x, a.y, a.z];
        for (i, row) in m.iter_mut().enumerate() {
            for (j, e) in row.iter_mut().enumerate() {
                *e += c[i] * c[j];
            }
        }
    }
    let pairs = sym3_eigen(m);
    let mut used = [false; 3];
    let mut cols = [Point3::ZERO; 3];
    for k in [2usize, 0, 1] {
        let target = lin[k];
        let mut best: Option<(usize, f64)> = None;
        for (i, &(_, u)) in pairs.iter().enumerate() {
            if used[i] {
                continue;
            }
            let d = u.dot(target);
            if best.is_none_or(|(_, b)| d.abs() > b.abs()) {
                best = Some((i, d));
            }
        }
        let (i, d) = best?;
        used[i] = true;
        let (lambda, u) = pairs[i];
        if !(lambda > 0.0) {
            return None;
        }
        cols[k] = u * (lambda.sqrt() * if d < 0.0 { -1.0 } else { 1.0 });
    }
    let det = |c: [Point3; 3]| c[0].dot(c[1].cross(c[2]));
    if det(cols) * det(lin) < 0.0 {
        cols[1] = -cols[1];
    }
    // R = lin⁻¹ · cols, by Cramer's rule: column j solves lin · x = cols[j]
    let d = det(lin);
    if !(d.abs() > 0.0) || !d.is_finite() {
        return None;
    }
    let solve = |b: Point3| {
        Point3::new(
            b.dot(lin[1].cross(lin[2])) / d,
            lin[0].dot(b.cross(lin[2])) / d,
            lin[0].dot(lin[1].cross(b)) / d,
        )
    };
    Some([solve(cols[0]), solve(cols[1]), solve(cols[2])])
}

/// Eigenvalues of a symmetric 3x3 matrix (the trigonometric closed form).
fn sym3_eigenvalues(a: [[f64; 3]; 3]) -> [f64; 3] {
    let p1 = a[0][1].powi(2) + a[0][2].powi(2) + a[1][2].powi(2);
    let q = (a[0][0] + a[1][1] + a[2][2]) / 3.0;
    if p1 <= 1e-30 * q.abs().max(f64::MIN_POSITIVE).powi(2) {
        return [a[0][0], a[1][1], a[2][2]];
    }
    let p2 = (a[0][0] - q).powi(2) + (a[1][1] - q).powi(2) + (a[2][2] - q).powi(2) + 2.0 * p1;
    let p = (p2 / 6.0).sqrt();
    let b = |i: usize, j: usize| (a[i][j] - if i == j { q } else { 0.0 }) / p;
    let det_b = b(0, 0) * (b(1, 1) * b(2, 2) - b(1, 2) * b(2, 1))
        - b(0, 1) * (b(1, 0) * b(2, 2) - b(1, 2) * b(2, 0))
        + b(0, 2) * (b(1, 0) * b(2, 1) - b(1, 1) * b(2, 0));
    let r = (det_b / 2.0).clamp(-1.0, 1.0);
    let phi = r.acos() / 3.0;
    let e1 = q + 2.0 * p * phi.cos();
    let e3 = q + 2.0 * p * (phi + 2.0 * std::f64::consts::PI / 3.0).cos();
    [e1, 3.0 * q - e1 - e3, e3]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linalg::Mat4;

    #[test]
    fn the_principal_rotation_puts_the_poles_on_a_principal_axis() {
        for (_, m) in maps() {
            let lin = [
                m.transform_vector(Point3::new(1.0, 0.0, 0.0)),
                m.transform_vector(Point3::new(0.0, 1.0, 0.0)),
                m.transform_vector(Point3::new(0.0, 0.0, 1.0)),
            ];
            let r = principal_rotation(lin).expect("regular map");
            // R is a rotation
            for i in 0..3 {
                for j in 0..3 {
                    let want = if i == j { 1.0 } else { 0.0 };
                    assert!((r[i].dot(r[j]) - want).abs() < 1e-12, "{i} {j}");
                }
            }
            assert!(r[0].dot(r[1].cross(r[2])) > 0.0);
            // lin · R has orthogonal columns: the principal semi-axes
            let cols = r.map(|c| lin[0] * c.x + lin[1] * c.y + lin[2] * c.z);
            for (i, j) in [(0, 1), (0, 2), (1, 2)] {
                let scale = cols[i].length() * cols[j].length();
                assert!(cols[i].dot(cols[j]).abs() < 1e-12 * scale, "{i} {j}");
            }
        }
        // an axis-aligned scale keeps the sphere's frame
        let r = principal_rotation([
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.3, 0.0),
            Point3::new(0.0, 0.0, 0.7),
        ])
        .unwrap();
        assert!((r[0] - Point3::new(1.0, 0.0, 0.0)).length() < 1e-15);
        assert!((r[2] - Point3::new(0.0, 0.0, 1.0)).length() < 1e-15);
    }

    /// An ellipsoid from a sphere of radius `r` at `c` under `m` (the source frame is the
    /// world frame).
    fn image(m: &Mat4, c: Point3, r: f64) -> NurbsSurface {
        let lin = |v: Point3| m.transform_vector(v);
        let s = NurbsSurface::ellipsoid(
            c,
            [
                Point3::new(r, 0.0, 0.0),
                Point3::new(0.0, r, 0.0),
                Point3::new(0.0, 0.0, r),
            ],
        );
        s.mapped(m.transform_point(c), lin).0
    }

    /// Decision 2's maps, size-free (the size comes from the radius and centre), and a mirror.
    fn maps() -> Vec<(&'static str, Mat4)> {
        let rot = Mat4::rotation_axis(Point3::new(1.0, 2.0, 3.0), 0.7).unwrap();
        let mut shear = Mat4::identity();
        shear.0[4] = 0.4; // x += 0.4 y (column-major: m[col*4+row])
        shear.0[9] = -0.3;
        vec![
            ("axis", Mat4::scaling(1.0, 1.3, 0.7)),
            ("rot-scale", Mat4::scaling(1.0, 1.3, 0.7) * rot),
            ("shear", shear * Mat4::scaling(0.8, 1.1, 1.0)),
            ("mirror", Mat4::scaling(-1.0, 1.3, 0.7)),
        ]
    }

    const SCALES: [f64; 3] = [1e-3, 1.0, 1e3];

    fn grid() -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        for i in 0..=16 {
            for j in 0..=8 {
                let u = std::f64::consts::TAU * i as f64 / 16.0 + 0.013;
                let v = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * j as f64 / 8.0;
                out.push((u, v));
            }
        }
        out
    }

    #[test]
    fn the_rational_form_evaluates_the_same_points() {
        for k in SCALES {
            for (name, m) in maps() {
                let e = image(&m, Point3::new(0.3, -0.2, 0.5) * k, 0.9 * k);
                for (u, v) in grid() {
                    let (s, t) = e.param_of_angle(u, v);
                    let p = e.eval_rational(s, t);
                    let q = e.eval(u, v);
                    assert!(p.distance(q) <= 1e-12 * k, "{name} {u} {v}: {p:?} {q:?}");
                    let (u2, v2) = e.angle_of_param(s, t);
                    assert!((v2 - v).abs() <= 1e-12, "{name} {v} {v2}");
                    if v.cos() > 1e-9 {
                        let du = (u2 - u.rem_euclid(std::f64::consts::TAU)).abs();
                        assert!(du <= 1e-12, "{name} {u} {u2}");
                    }
                }
            }
        }
    }

    #[test]
    fn evaluated_points_satisfy_the_implicit_equation_and_invert() {
        let tau = std::f64::consts::TAU;
        for k in SCALES {
            for (name, m) in maps() {
                let e = image(&m, Point3::new(0.3, -0.2, 0.5) * k, 0.9 * k);
                for (u, v) in grid() {
                    let p = e.eval(u, v);
                    assert!(
                        e.implicit(p).abs() <= 1e-12,
                        "{name}: f = {}",
                        e.implicit(p)
                    );
                    assert!(e.approx_distance(p).abs() <= 1e-12 * k);
                    let uv = e.project_uv(p).unwrap();
                    assert!((uv.v - v).abs() <= 1e-9, "{name} v {v} -> {}", uv.v);
                    if v.cos() > 1e-6 {
                        let d = (uv.u - u).rem_euclid(tau);
                        assert!(d.min(tau - d) <= 1e-9, "{name} u {u} -> {}", uv.u);
                    } else {
                        assert_eq!(uv.u, 0.0, "{name}: a pole inverts to u = 0");
                    }
                    assert!(e.eval(uv.u, uv.v).distance(p) <= 1e-12 * k);
                }
            }
        }
    }

    #[test]
    fn derivatives_match_differences_and_the_normal_is_outward() {
        for k in SCALES {
            for (name, m) in maps() {
                let c = Point3::new(0.3, -0.2, 0.5) * k;
                let e = image(&m, c, 0.9 * k);
                let h = 1e-6;
                for (u, v) in grid() {
                    if v.cos() < 1e-3 {
                        continue;
                    }
                    let du = (e.eval(u + h, v) - e.eval(u - h, v)) / (2.0 * h);
                    let dv = (e.eval(u, v + h) - e.eval(u, v - h)) / (2.0 * h);
                    assert!(du.distance(e.du(u, v)) <= 1e-7 * k, "{name} du");
                    assert!(dv.distance(e.dv(u, v)) <= 1e-7 * k, "{name} dv");
                    let (uu, uv, vv) = e.d2(u, v);
                    let duu = (e.du(u + h, v) - e.du(u - h, v)) / (2.0 * h);
                    let duv = (e.du(u, v + h) - e.du(u, v - h)) / (2.0 * h);
                    let dvv = (e.dv(u, v + h) - e.dv(u, v - h)) / (2.0 * h);
                    assert!(duu.distance(uu) <= 1e-7 * k && duv.distance(uv) <= 1e-7 * k);
                    assert!(dvv.distance(vv) <= 1e-7 * k, "{name} d2");
                    // du x dv points out (the frame stays right-handed, mirror included)
                    let p = e.eval(u, v);
                    let n = e.du(u, v).cross(e.dv(u, v)).normalize().unwrap();
                    let g = e.normal_at(p).unwrap();
                    assert!(n.dot(g) >= 1.0 - 1e-9, "{name}: {n:?} vs {g:?}");
                    assert!(g.dot(p - e.center) > 0.0);
                }
                // the poles have the normal of the implicit gradient: +-image of the axis' dual
                for sign in [1.0, -1.0] {
                    let pole = e.eval(0.0, sign * std::f64::consts::FRAC_PI_2);
                    let g = e.normal_at(pole).unwrap();
                    assert!(g.dot(pole - e.center) > 0.0, "{name} pole");
                }
            }
        }
    }

    #[test]
    fn the_seam_and_poles_are_continuous() {
        let tau = std::f64::consts::TAU;
        for k in SCALES {
            for (name, m) in maps() {
                let e = image(&m, Point3::ZERO, k);
                for j in 0..=8 {
                    let v = -1.5 + 3.0 * j as f64 / 8.0;
                    assert!(
                        e.eval(0.0, v).distance(e.eval(tau, v)) <= 1e-12 * k,
                        "{name}"
                    );
                    let (s0, t0) = e.param_of_angle(0.0, v);
                    assert!(
                        e.eval_rational(s0, t0).distance(e.eval_rational(4.0, t0)) <= 1e-12 * k
                    );
                }
                for sign in [1.0, -1.0] {
                    let v = sign * std::f64::consts::FRAC_PI_2;
                    let pole = e.eval(0.0, v);
                    for i in 0..8 {
                        let u = tau * i as f64 / 8.0;
                        assert!(e.eval(u, v).distance(pole) <= 1e-12 * k, "{name} pole");
                        let (s, t) = e.param_of_angle(u, v);
                        assert!(e.eval_rational(s, t).distance(pole) <= 1e-12 * k);
                    }
                }
            }
        }
    }

    #[test]
    fn the_control_net_bounds_the_surface_and_the_extents_are_exact() {
        for k in SCALES {
            for (name, m) in maps() {
                let e = image(&m, Point3::new(0.3, -0.2, 0.5) * k, 0.9 * k);
                let (lo, hi) = e.control_bounds();
                let h = e.half_extents();
                let (mut blo, mut bhi) = (e.center, e.center);
                for i in 0..=64 {
                    for j in 0..=32 {
                        let u = std::f64::consts::TAU * i as f64 / 64.0;
                        let v =
                            -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * j as f64 / 32.0;
                        let p = e.eval(u, v);
                        let eps = 1e-12 * k;
                        assert!(p.x >= lo.x - eps && p.y >= lo.y - eps && p.z >= lo.z - eps);
                        assert!(p.x <= hi.x + eps && p.y <= hi.y + eps && p.z <= hi.z + eps);
                        blo = Point3::new(blo.x.min(p.x), blo.y.min(p.y), blo.z.min(p.z));
                        bhi = Point3::new(bhi.x.max(p.x), bhi.y.max(p.y), bhi.z.max(p.z));
                    }
                }
                for (a, b) in [
                    (h.x, bhi.x - e.center.x),
                    (h.y, bhi.y - e.center.y),
                    (h.z, bhi.z - e.center.z),
                ] {
                    assert!(
                        b <= a + 1e-12 * k && b >= a * (1.0 - 2e-3),
                        "{name}: {a} {b}"
                    );
                }
                let s = e.semi_axes();
                assert!(s[0] >= s[1] && s[1] >= s[2] && s[2] > 0.0);
                // the product of the semi-axes is |det|
                assert!(
                    (s[0] * s[1] * s[2] - e.det()).abs() <= 1e-9 * e.det(),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn a_mapped_sphere_surface_is_the_ellipsoid_in_the_same_uv() {
        use crate::geom::{Sphere, Surface};
        let tau = std::f64::consts::TAU;
        for k in SCALES {
            let sphere = Surface::Sphere(Sphere {
                center: Point3::new(0.3, -0.2, 0.5) * k,
                axis: Point3::new(0.0, 0.0, 1.0),
                ref_dir: Point3::new(1.0, 0.0, 0.0),
                radius: 0.9 * k,
            });
            for (name, m) in maps() {
                let (image, remap) = sphere.transformed(&m).unwrap();
                assert!(matches!(image, Surface::Nurbs(_)), "{name}");
                for (u, v) in grid() {
                    // S'(remap(u, v)) = M S(u, v)
                    let (u2, v2) = (
                        remap.a * u + remap.b * v + remap.e,
                        remap.c * u + remap.d * v + remap.f,
                    );
                    let want = m.transform_point(sphere.eval(u, v));
                    assert!(image.eval(u2, v2).distance(want) <= 1e-12 * k, "{name}");
                    let uv = image.project_uv(want).unwrap();
                    if v.cos() > 1e-6 {
                        let d = (uv.u - u2).rem_euclid(tau);
                        assert!(
                            d.min(tau - d) <= 1e-9 && (uv.v - v2).abs() <= 1e-9,
                            "{name}"
                        );
                    }
                }
                // a second map composes
                let (twice, _) = image.transformed(&m).unwrap();
                let Surface::Nurbs(t) = twice else { panic!() };
                let p = m.transform_point(m.transform_point(sphere.eval(0.4, 0.3)));
                assert!(t.implicit(p).abs() <= 1e-12, "{name}");
            }
            // a similarity keeps the sphere
            let (same, _) = sphere.transformed(&Mat4::rotation_x(0.3)).unwrap();
            assert!(matches!(same, Surface::Sphere(_)));
        }
    }

    #[test]
    fn a_sphere_is_its_own_image_under_the_identity() {
        for k in SCALES {
            let e = image(&Mat4::identity(), Point3::new(1.0, 2.0, 3.0) * k, 2.0 * k);
            for (u, v) in grid() {
                let p = e.eval(u, v);
                assert!(((p - e.center).length() - 2.0 * k).abs() <= 1e-12 * k);
            }
            let s = e.semi_axes();
            assert!((s[0] - 2.0 * k).abs() <= 1e-12 * k && (s[2] - 2.0 * k).abs() <= 1e-12 * k);
        }
    }

    // ---- the elliptic cone and torus (gap 4 run 2)

    /// An elliptic cone and an elliptic torus under `m`, from a source of size `k`: the
    /// cone from a right circular cone (apex `c`, half angle 0.4, axis tilted), the torus
    /// from a ring torus (R = 0.8 k, r = 0.3 k, the branch `v_mid = 0.7`).
    fn sources(m: &Mat4, c: Point3, k: f64) -> Vec<(&'static str, NurbsSurface)> {
        let axis = Point3::new(0.2, -0.3, 1.0).normalize().unwrap();
        let ref_dir = axis.cross(Point3::new(1.0, 0.0, 0.0)).normalize().unwrap();
        let perp = axis.cross(ref_dir);
        let t = 0.4f64.tan();
        let cone = NurbsSurface::cone(c, [ref_dir * t, perp * t, axis], (0.1 * k, 1.5 * k));
        let r = 0.8 * k;
        let torus = NurbsSurface::torus(c, [ref_dir * r, perp * r, axis * r], 0.3 / 0.8, 0.7);
        let lin = |v: Point3| m.transform_vector(v);
        vec![
            ("cone", cone.mapped(m.transform_point(c), lin).0),
            ("torus", torus.mapped(m.transform_point(c), lin).0),
        ]
    }

    /// Sample `(u, v)` over the surface's face range: the cone's `v` in its range, the
    /// torus's `v` round its branch.
    fn samples(e: &NurbsSurface) -> Vec<(f64, f64)> {
        let (v0, v1) = match e.source {
            NurbsSource::Cone { v0, v1 } => (v0, v1),
            NurbsSource::Torus { v_mid, .. } => {
                (v_mid - std::f64::consts::PI, v_mid + std::f64::consts::PI)
            }
            NurbsSource::Sphere => (-1.5, 1.5),
        };
        let mut out = Vec::new();
        for i in 0..=16 {
            for j in 0..=8 {
                let u = std::f64::consts::TAU * i as f64 / 16.0 + 0.013;
                let v = v0 + (v1 - v0) * (j as f64 + 0.01) / 8.02;
                out.push((u, v));
            }
        }
        out
    }

    #[test]
    fn the_cone_and_torus_rational_forms_evaluate_the_same_points() {
        let tau = std::f64::consts::TAU;
        for k in SCALES {
            for (name, m) in maps() {
                for (kind, e) in sources(&m, Point3::new(0.3, -0.2, 0.5) * k, k) {
                    for (u, v) in samples(&e) {
                        let (s, t) = e.param_of_angle(u, v);
                        let p = e.eval_rational(s, t);
                        let q = e.eval(u, v);
                        assert!(
                            p.distance(q) <= 1e-12 * k,
                            "{kind} {name} {u} {v}: {p:?} {q:?}"
                        );
                        let (u2, v2) = e.angle_of_param(s, t);
                        let du = (u2 - u).rem_euclid(tau);
                        let dv = (v2 - v).rem_euclid(tau);
                        assert!(du.min(tau - du) <= 1e-12, "{kind} {name} u {u} {u2}");
                        if e.is_torus() {
                            assert!(dv.min(tau - dv) <= 1e-12, "{kind} {name} v {v} {v2}");
                        } else {
                            assert!((v2 - v).abs() <= 1e-12 * k, "{kind} {name} v {v} {v2}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn cone_and_torus_points_satisfy_the_implicit_equation_and_invert() {
        let tau = std::f64::consts::TAU;
        for k in SCALES {
            for (name, m) in maps() {
                for (kind, e) in sources(&m, Point3::new(0.3, -0.2, 0.5) * k, k) {
                    for (u, v) in samples(&e) {
                        let p = e.eval(u, v);
                        assert!(e.approx_distance(p).abs() <= 1e-12 * k, "{kind} {name}");
                        let uv = e.project_uv(p).unwrap();
                        let d = (uv.u - u).rem_euclid(tau);
                        assert!(d.min(tau - d) <= 1e-9, "{kind} {name} u {u} -> {}", uv.u);
                        // the torus's v comes back on its branch, the cone's exactly
                        assert!(
                            (uv.v - v).abs() <= 1e-9 * k.max(1.0),
                            "{kind} {name} v {v} -> {}",
                            uv.v
                        );
                        assert!(e.eval(uv.u, uv.v).distance(p) <= 1e-12 * k);
                        // a point off the surface along the normal: its distance, to first
                        // order, and the right sign
                        let n = e.normal_at(p).unwrap();
                        let h = 1e-6 * k;
                        let out = e.approx_distance(p + n * h);
                        assert!((out - h).abs() <= 1e-3 * h, "{kind} {name}: {out} vs {h}");
                        assert!(e.implicit(p - n * h) < 0.0, "{kind} {name}: inside");
                    }
                }
            }
        }
    }

    #[test]
    fn cone_and_torus_derivatives_match_differences_and_the_normal_is_outward() {
        for k in SCALES {
            for (name, m) in maps() {
                for (kind, e) in sources(&m, Point3::new(0.3, -0.2, 0.5) * k, k) {
                    let h = 1e-6;
                    for (u, v) in samples(&e) {
                        let du = (e.eval(u + h, v) - e.eval(u - h, v)) / (2.0 * h);
                        let dv = (e.eval(u, v + h) - e.eval(u, v - h)) / (2.0 * h);
                        assert!(du.distance(e.du(u, v)) <= 1e-7 * k, "{kind} {name} du");
                        assert!(
                            dv.distance(e.dv(u, v)) <= 1e-7 * k.max(1.0),
                            "{kind} {name} dv"
                        );
                        let (uu, uv, vv) = e.d2(u, v);
                        let duu = (e.du(u + h, v) - e.du(u - h, v)) / (2.0 * h);
                        let duv = (e.du(u, v + h) - e.du(u, v - h)) / (2.0 * h);
                        let dvv = (e.dv(u, v + h) - e.dv(u, v - h)) / (2.0 * h);
                        assert!(duu.distance(uu) <= 1e-7 * k.max(1.0), "{kind} {name} uu");
                        assert!(duv.distance(uv) <= 1e-7 * k.max(1.0), "{kind} {name} uv");
                        assert!(dvv.distance(vv) <= 1e-7 * k.max(1.0), "{kind} {name} vv");
                        let p = e.eval(u, v);
                        let n = e.du(u, v).cross(e.dv(u, v)).normalize().unwrap();
                        let g = e.normal_at(p).unwrap();
                        assert!(n.dot(g) >= 1.0 - 1e-9, "{kind} {name}: {n:?} vs {g:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_cone_apex_and_the_seams_are_continuous() {
        let tau = std::f64::consts::TAU;
        for k in SCALES {
            for (name, m) in maps() {
                for (kind, e) in sources(&m, Point3::ZERO, k) {
                    for (_, v) in samples(&e) {
                        assert!(
                            e.eval(0.0, v).distance(e.eval(tau, v)) <= 1e-12 * k,
                            "{kind} {name}"
                        );
                        let (s0, t0) = e.param_of_angle(0.0, v);
                        assert!(s0 == 0.0);
                        assert!(
                            e.eval_rational(0.0, t0).distance(e.eval_rational(4.0, t0))
                                <= 1e-12 * k
                        );
                    }
                    if e.is_torus() {
                        // the v seam: round the tube
                        for i in 0..8 {
                            let u = tau * i as f64 / 8.0;
                            let p = e.eval(u, 0.3);
                            assert!(p.distance(e.eval(u, 0.3 + tau)) <= 1e-12 * k);
                            let (s, _) = e.param_of_angle(u, 0.3);
                            assert!(
                                e.eval_rational(s, 0.0).distance(e.eval_rational(s, 4.0))
                                    <= 1e-12 * k
                            );
                        }
                    } else {
                        // the apex: every u at v = 0, and the apex inverts to u = 0
                        let apex = e.eval(0.0, 0.0);
                        assert!(apex.distance(e.center) <= 1e-12 * k);
                        for i in 0..8 {
                            assert!(e.eval(tau * i as f64 / 8.0, 0.0).distance(apex) <= 1e-12 * k);
                        }
                        assert_eq!(e.project_uv(apex).unwrap(), Point2::new(0.0, 0.0));
                        assert!(e.approx_distance(apex).abs() <= 1e-12 * k);
                        // the cone continued through the apex is not the surface (one nappe)
                        let behind = e.world(Point3::new(0.0, 0.0, -0.5 * k));
                        assert!(
                            e.implicit(behind) > 0.0,
                            "{kind} {name}: behind the apex is outside"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_cone_and_torus_control_nets_bound_the_surfaces() {
        for k in SCALES {
            for (name, m) in maps() {
                for (kind, e) in sources(&m, Point3::new(0.3, -0.2, 0.5) * k, k) {
                    let (lo, hi) = e.control_bounds();
                    let form = e.rational_form();
                    assert_eq!(form.points.len(), 9);
                    assert_eq!(
                        form.points[0].len(),
                        if e.is_torus() { 9 } else { 2 },
                        "{kind}"
                    );
                    assert!(form.weights.iter().flatten().all(|&w| w > 0.0));
                    let eps = 1e-12 * k;
                    for (u, v) in samples(&e) {
                        let p = e.eval(u, v);
                        assert!(
                            p.x >= lo.x - eps && p.y >= lo.y - eps && p.z >= lo.z - eps,
                            "{kind} {name}"
                        );
                        assert!(
                            p.x <= hi.x + eps && p.y <= hi.y + eps && p.z <= hi.z + eps,
                            "{kind} {name}"
                        );
                    }
                    if e.is_torus() {
                        // the torus's box is exact
                        let h = e.half_extents();
                        let mut b = Point3::ZERO;
                        for i in 0..=96 {
                            for j in 0..=96 {
                                let u = std::f64::consts::TAU * i as f64 / 96.0;
                                let v = std::f64::consts::TAU * j as f64 / 96.0;
                                let d = e.eval(u, v) - e.center;
                                b = Point3::new(
                                    b.x.max(d.x.abs()),
                                    b.y.max(d.y.abs()),
                                    b.z.max(d.z.abs()),
                                );
                            }
                        }
                        for (a, b) in [(h.x, b.x), (h.y, b.y), (h.z, b.z)] {
                            assert!(
                                b <= a + 1e-12 * k && b >= a * (1.0 - 2e-3),
                                "{kind} {name}: {a} {b}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_mapped_cone_and_torus_are_nurbs_in_the_same_uv() {
        use crate::geom::{Cone, Surface, Torus};
        let tau = std::f64::consts::TAU;
        for k in SCALES {
            let axis = Point3::new(0.0, 0.0, -1.0);
            let ref_dir = Point3::new(1.0, 0.0, 0.0);
            let cone = Surface::Cone(Cone {
                apex: Point3::new(0.3, -0.2, 0.5) * k,
                axis,
                ref_dir,
                half_angle: 0.4,
            });
            let torus = Surface::Torus(Torus {
                center: Point3::new(0.3, -0.2, 0.5) * k,
                axis: Point3::new(0.0, 0.0, 1.0),
                ref_dir,
                major_radius: 0.8 * k,
                minor_radius: 0.3 * k,
                v_mid: 0.0,
            });
            for (name, m) in maps() {
                for (kind, src, vs) in [
                    ("cone", cone, [0.2 * k, 0.7 * k, 1.1 * k]),
                    ("torus", torus, [-1.0, 0.4, 2.5]),
                ] {
                    let (image, remap) = src.transformed_in(&m, Some((0.0, 1.2 * k))).unwrap();
                    let Surface::Nurbs(n) = image else {
                        panic!("{kind} {name}: {image:?}")
                    };
                    assert_eq!(n.is_torus(), kind == "torus");
                    for i in 0..12 {
                        let u = tau * i as f64 / 12.0 + 0.1;
                        for v in vs {
                            let (u2, v2) = (
                                remap.a * u + remap.b * v + remap.e,
                                remap.c * u + remap.d * v + remap.f,
                            );
                            let want = m.transform_point(src.eval(u, v));
                            assert!(
                                image.eval(u2, v2).distance(want) <= 1e-12 * k,
                                "{kind} {name}"
                            );
                            let uv = image.project_uv(want).unwrap();
                            let d = (uv.u - u2).rem_euclid(tau);
                            assert!(d.min(tau - d) <= 1e-9, "{kind} {name} u");
                            assert!((uv.v - v2).abs() <= 1e-9 * k.max(1.0), "{kind} {name} v");
                        }
                    }
                    // a second map composes
                    let (twice, _) = image.transformed(&m).unwrap();
                    let Surface::Nurbs(t) = twice else { panic!() };
                    let p = m.transform_point(m.transform_point(src.eval(0.4, vs[1])));
                    assert!(t.approx_distance(p).abs() <= 1e-12 * k, "{kind} {name}");
                }
            }
            // a map that keeps the cone circular keeps the cone; a similarity the torus
            let (same, _) = cone.transformed(&Mat4::scaling(2.0, 2.0, 0.5)).unwrap();
            assert!(matches!(same, Surface::Cone(_)));
            let (same, _) = torus.transformed(&Mat4::rotation_x(0.3)).unwrap();
            assert!(matches!(same, Surface::Torus(_)));
        }
    }

    #[test]
    fn the_principal_turn_makes_the_section_axes_perpendicular() {
        for (name, m) in maps() {
            let lin = [
                m.transform_vector(Point3::new(1.0, 0.0, 0.0)),
                m.transform_vector(Point3::new(0.0, 1.0, 0.0)),
                m.transform_vector(Point3::new(0.0, 0.0, 1.0)),
            ];
            let th = principal_turn(lin);
            assert!(th.abs() <= std::f64::consts::FRAC_PI_4 + 1e-12);
            let x = lin[0] * th.cos() + lin[1] * th.sin();
            let y = lin[1] * th.cos() - lin[0] * th.sin();
            assert!(x.dot(y).abs() <= 1e-12 * x.length() * y.length(), "{name}");
        }
        let axis = [
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.3, 0.0),
            Point3::new(0.0, 0.0, 0.7),
        ];
        assert_eq!(principal_turn(axis), 0.0);
    }
}
