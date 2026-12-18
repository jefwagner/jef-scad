//! STEP (ISO 10303-21, AP242) export of a compiled solid set.
//!
//! The b-rep is written as it is: analytic surfaces and curves, never a mesh. Each kernel
//! entity has an exact STEP counterpart (`spec/meshing-export.md` §6.4), except the
//! numeric curved-curved intersection curve. That one is written as an
//! `INTERSECTION_CURVE` naming its two surfaces, with a B-spline fitted at export time
//! within the fit tolerance, half of 1e-9 of the diagonal (`curvefit.rs`); a curve that
//! can't be fitted is a named `Unsupported` error. The declared uncertainty is the
//! kernel's vertex snap (`Context::vertex_snap_length`), at least twice the fit
//! tolerance. Units are labelled, never converted.

use std::collections::HashMap;

use crate::brep::{
    Context, Curve3Id, EdgeId, FaceId, FaceSense, LoopId, Orientation, SolidSetId, SurfaceId,
    VertexId,
};
use crate::curvefit::{BSpline, fit_numeric};
use crate::error::{JefscadError, Result, invalid, unsupported};
use crate::geom::{Curve3, Profile2, SsiKind, Surface};
use crate::linalg::{Point2, Point3};

/// The length unit the numbers are labelled with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepUnits {
    Millimeter,
    Centimeter,
    Meter,
    Inch,
}

impl StepUnits {
    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "mm" => Ok(Self::Millimeter),
            "cm" => Ok(Self::Centimeter),
            "m" => Ok(Self::Meter),
            "in" => Ok(Self::Inch),
            other => invalid(format!(
                "unknown STEP units {other:?} (expected \"mm\", \"cm\", \"m\" or \"in\")"
            )),
        }
    }
}

#[derive(Clone, Debug)]
pub struct StepOptions {
    pub units: StepUnits,
    pub name: String,
}

impl Default for StepOptions {
    fn default() -> Self {
        Self {
            units: StepUnits::Millimeter,
            name: "jefscad".to_string(),
        }
    }
}

/// A STEP REAL: always contains a decimal point, never `NaN` or infinity.
pub fn step_real(x: f64) -> Result<String> {
    if !x.is_finite() {
        return invalid("STEP export of a non-finite coordinate");
    }
    if x == 0.0 {
        return Ok("0.".to_string());
    }
    if x.abs() < 1e-4 || x.abs() >= 1e12 {
        // 2.8E-9 rather than twenty digits
        let e = format!("{x:E}");
        let (mantissa, exp) = e.split_once('E').expect("an exponent");
        let mantissa = if mantissa.contains('.') {
            mantissa.to_string()
        } else {
            format!("{mantissa}.")
        };
        return Ok(format!("{mantissa}E{exp}"));
    }
    let mut s = format!("{x}");
    if !s.contains('.') {
        s.push('.');
    }
    Ok(s)
}

fn step_string(s: &str) -> Result<String> {
    if !s.chars().all(|c| c.is_ascii() && !c.is_ascii_control()) {
        return invalid("a STEP name must be printable ASCII");
    }
    Ok(format!("'{}'", s.replace('\'', "''")))
}

fn bool_enum(b: bool) -> &'static str {
    if b { ".T." } else { ".F." }
}

/// What the natural normal of the STEP surface is, to decide `same_sense`.
#[derive(Clone, Copy, Debug)]
enum StepNormal {
    /// Identical to the kernel surface's `du x dv` by construction.
    Kernel,
    Cylinder {
        loc: Point3,
        axis: Point3,
    },
    Cone {
        loc: Point3,
        axis: Point3,
        angle: f64,
    },
    Sphere {
        center: Point3,
    },
    Torus {
        center: Point3,
        axis: Point3,
        major: f64,
    },
}

impl StepNormal {
    fn at(&self, p: Point3, kernel_normal: Point3) -> Option<Point3> {
        match *self {
            Self::Kernel => Some(kernel_normal),
            Self::Cylinder { loc, axis } => {
                let q = p - loc;
                (q - axis * q.dot(axis)).normalize()
            }
            Self::Cone { loc, axis, angle } => {
                let q = p - loc;
                let radial = (q - axis * q.dot(axis)).normalize()?;
                (radial * angle.cos() - axis * angle.sin()).normalize()
            }
            Self::Sphere { center } => (p - center).normalize(),
            Self::Torus {
                center,
                axis,
                major,
            } => {
                let q = p - center;
                let radial = (q - axis * q.dot(axis)).normalize()?;
                (p - (center + radial * major)).normalize()
            }
        }
    }
}

struct Writer {
    lines: Vec<String>,
    points: HashMap<String, usize>,
    directions: HashMap<String, usize>,
    vertices: HashMap<usize, usize>,
    /// The vertex entity written at each position.
    vertex_at: HashMap<String, usize>,
    curves: HashMap<usize, usize>,
    edges: HashMap<usize, usize>,
    surfaces: HashMap<usize, (usize, StepNormal)>,
    /// The surfaces of the faces on each side of every edge.
    edge_surfaces: HashMap<usize, Vec<SurfaceId>>,
    /// The largest distance a fitted curve may have from its exact curve and surfaces.
    fit_target: f64,
    /// The declared uncertainty: the largest distance an edge's vertex may have from its
    /// exact numeric curve.
    vertex_snap: f64,
}

impl Writer {
    fn new(fit_target: f64, vertex_snap: f64) -> Self {
        Self {
            edge_surfaces: HashMap::new(),
            fit_target,
            vertex_snap,
            lines: Vec::new(),
            points: HashMap::new(),
            directions: HashMap::new(),
            vertices: HashMap::new(),
            vertex_at: HashMap::new(),
            curves: HashMap::new(),
            edges: HashMap::new(),
            surfaces: HashMap::new(),
        }
    }

    fn add(&mut self, body: String) -> usize {
        self.lines.push(body);
        self.lines.len()
    }

    fn coords(p: Point3) -> Result<String> {
        Ok(format!(
            "({},{},{})",
            step_real(p.x)?,
            step_real(p.y)?,
            step_real(p.z)?
        ))
    }

    fn point(&mut self, p: Point3) -> Result<usize> {
        let c = Self::coords(p)?;
        if let Some(&id) = self.points.get(&c) {
            return Ok(id);
        }
        let id = self.add(format!("CARTESIAN_POINT('',{c})"));
        self.points.insert(c, id);
        Ok(id)
    }

    fn direction(&mut self, d: Point3) -> Result<usize> {
        let d = d
            .normalize()
            .ok_or_else(|| JefscadError::InvalidInput("STEP export of a zero direction".into()))?;
        let c = Self::coords(d)?;
        if let Some(&id) = self.directions.get(&c) {
            return Ok(id);
        }
        let id = self.add(format!("DIRECTION('',{c})"));
        self.directions.insert(c, id);
        Ok(id)
    }

    fn vector(&mut self, dir: Point3, magnitude: f64) -> Result<usize> {
        let d = self.direction(dir)?;
        Ok(self.add(format!("VECTOR('',#{d},{})", step_real(magnitude)?)))
    }

    fn placement(&mut self, loc: Point3, axis: Point3, ref_dir: Point3) -> Result<usize> {
        let p = self.point(loc)?;
        let a = self.direction(axis)?;
        let r = self.direction(ref_dir)?;
        Ok(self.add(format!("AXIS2_PLACEMENT_3D('',#{p},#{a},#{r})")))
    }

    fn line(&mut self, p0: Point3, p1: Point3) -> Result<usize> {
        let len = p0.distance(p1);
        let v = self.vector(p1 - p0, len)?;
        let p = self.point(p0)?;
        Ok(self.add(format!("LINE('',#{p},#{v})")))
    }

    fn bezier(&mut self, pts: &[Point3]) -> Result<usize> {
        let ids: Vec<String> = pts
            .iter()
            .map(|&p| self.point(p).map(|i| format!("#{i}")))
            .collect::<Result<_>>()?;
        let degree = pts.len() - 1;
        let mult = degree + 1;
        Ok(self.add(format!(
            "B_SPLINE_CURVE_WITH_KNOTS('',{degree},({}),.UNSPECIFIED.,.F.,.F.,({mult},{mult}),(0.,1.),.UNSPECIFIED.)",
            ids.join(",")
        )))
    }

    fn conic(
        &mut self,
        center: Point3,
        normal: Point3,
        ref_dir: Point3,
        a: f64,
        b: f64,
    ) -> Result<usize> {
        let pl = self.placement(center, normal, ref_dir)?;
        if (a - b).abs() <= 1e-12 * a.abs() {
            Ok(self.add(format!("CIRCLE('',#{pl},{})", step_real(a)?)))
        } else {
            Ok(self.add(format!(
                "ELLIPSE('',#{pl},{},{})",
                step_real(a)?,
                step_real(b)?
            )))
        }
    }

    fn curve(&mut self, ctx: &Context, id: Curve3Id) -> Result<usize> {
        if let Some(&e) = self.curves.get(&id.0) {
            return Ok(e);
        }
        let ent = match ctx.curve3(id) {
            Curve3::Line(l) => self.line(l.p0, l.p1)?,
            Curve3::Arc(a) => self.conic(a.center, a.axis, a.ref_dir, a.radius, a.radius)?,
            Curve3::Quad(q) => self.bezier(&[q.p0, q.p1, q.p2])?,
            Curve3::Cubic(c) => self.bezier(&[c.p0, c.p1, c.p2, c.p3])?,
            Curve3::Ssi(s) => match s.kind {
                SsiKind::Line(l) => self.line(l.p0, l.p1)?,
                SsiKind::Ellipse(e) => self.conic(e.center, e.normal, e.ref_dir, e.a, e.b)?,
            },
            Curve3::Numeric(_) => unreachable!("numeric edges are written by `intersection_edge`"),
        };
        self.curves.insert(id.0, ent);
        Ok(ent)
    }

    fn vertex(&mut self, ctx: &Context, v: VertexId) -> Result<usize> {
        if let Some(&e) = self.vertices.get(&v.0) {
            return Ok(e);
        }
        // Distinct vertices at one position (where a result touches itself, §7.5,
        // one per fan) are written as one vertex: a reader heals a wire that passes
        // a point twice by merging them, and does so only in some faces.
        let point = ctx.vertex(v).point;
        let c = Self::coords(point)?;
        if let Some(&e) = self.vertex_at.get(&c) {
            self.vertices.insert(v.0, e);
            return Ok(e);
        }
        let p = self.point(point)?;
        let e = self.add(format!("VERTEX_POINT('',#{p})"));
        self.vertices.insert(v.0, e);
        self.vertex_at.insert(c, e);
        Ok(e)
    }

    fn spline(&mut self, s: &BSpline) -> Result<usize> {
        let ids: Vec<String> = s
            .points
            .iter()
            .map(|&p| self.point(p).map(|i| format!("#{i}")))
            .collect::<Result<_>>()?;
        let (knots, mults) = s.knots_with_multiplicities();
        let knots: Vec<String> = knots.iter().map(|&k| step_real(k)).collect::<Result<_>>()?;
        let mults: Vec<String> = mults.iter().map(|m| m.to_string()).collect();
        Ok(self.add(format!(
            "B_SPLINE_CURVE_WITH_KNOTS('',{},({}),.UNSPECIFIED.,.F.,.F.,({}),({}),.UNSPECIFIED.)",
            s.degree,
            ids.join(","),
            mults.join(","),
            knots.join(",")
        )))
    }

    /// An edge whose curve is numeric: an `INTERSECTION_CURVE` of the two faces' surfaces,
    /// its 3D curve a B-spline fitted from the edge's start vertex to its end vertex.
    fn intersection_edge(&mut self, ctx: &Context, id: EdgeId) -> Result<usize> {
        let edge = *ctx.edge(id);
        let Curve3::Numeric(n) = ctx.curve3(edge.curve) else {
            unreachable!("called for numeric edges")
        };
        let p0 = ctx.vertex(edge.v0).point;
        let p1 = ctx.vertex(edge.v1).point;
        let describe = || {
            format!(
                "STEP export of a numeric intersection curve ({} x {}) from ({:.6}, {:.6}, {:.6}) to ({:.6}, {:.6}, {:.6})",
                n.surface_a.type_name(),
                n.surface_b.type_name(),
                p0.x,
                p0.y,
                p0.z,
                p1.x,
                p1.y,
                p1.z
            )
        };
        let mut sides: Vec<SurfaceId> = self.edge_surfaces.get(&id.0).cloned().unwrap_or_default();
        sides.dedup();
        if sides.len() != 2 || sides[0] == sides[1] {
            return unsupported(format!(
                "{}: it doesn't lie between faces on two distinct surfaces",
                describe()
            ));
        }
        let fit = match fit_numeric(
            n,
            edge.t0,
            edge.t1,
            p0,
            p1,
            self.fit_target,
            self.vertex_snap,
        ) {
            Ok(fit) => fit,
            Err(why) => return unsupported(format!("{}: {why}", describe())),
        };
        let spline = self.spline(&fit.spline)?;
        let (sa, _) = self.surface(ctx, sides[0])?;
        let (sb, _) = self.surface(ctx, sides[1])?;
        let curve = self.add(format!(
            "INTERSECTION_CURVE('',#{spline},(#{sa},#{sb}),.CURVE_3D.)"
        ));
        let v0 = self.vertex(ctx, edge.v0)?;
        let v1 = self.vertex(ctx, edge.v1)?;
        Ok(self.add(format!("EDGE_CURVE('',#{v0},#{v1},#{curve},.T.)")))
    }

    fn edge(&mut self, ctx: &Context, id: EdgeId) -> Result<usize> {
        if let Some(&e) = self.edges.get(&id.0) {
            return Ok(e);
        }
        let edge = *ctx.edge(id);
        if matches!(ctx.curve3(edge.curve), Curve3::Numeric(_)) {
            let ent = self.intersection_edge(ctx, id)?;
            self.edges.insert(id.0, ent);
            return Ok(ent);
        }
        let curve = self.curve(ctx, edge.curve)?;
        let v0 = self.vertex(ctx, edge.v0)?;
        let v1 = self.vertex(ctx, edge.v1)?;
        let ent = self.add(format!(
            "EDGE_CURVE('',#{v0},#{v1},#{curve},{})",
            bool_enum(edge.t1 >= edge.t0)
        ));
        self.edges.insert(id.0, ent);
        Ok(ent)
    }

    /// The 3D point and 3D profile curve of a profile coordinate in an extrusion's frame.
    fn profile_curve(&mut self, e: &crate::geom::Extrusion) -> Result<usize> {
        let to3 = |p: Point2| e.point2(p);
        match e.profile {
            Profile2::Ellipse(el) => {
                let center = to3(el.center);
                let (s, c) = el.rot.sin_cos();
                let ref_dir = e.u_dir * c + e.v_dir * s;
                let normal = e.u_dir.cross(e.v_dir);
                self.conic(center, normal, ref_dir, el.rx, el.ry)
            }
            Profile2::Quad(q) => self.bezier(&[to3(q.p0), to3(q.p1), to3(q.p2)]),
            Profile2::Cubic(c) => self.bezier(&[to3(c.p0), to3(c.p1), to3(c.p2), to3(c.p3)]),
            Profile2::Line(_) | Profile2::Arc(_) => {
                unreachable!("lines and arcs are planes and cylinders")
            }
        }
    }

    fn surface(&mut self, ctx: &Context, id: SurfaceId) -> Result<(usize, StepNormal)> {
        if let Some(&s) = self.surfaces.get(&id.0) {
            return Ok(s);
        }
        let res = match *ctx.surface(id) {
            Surface::Plane(p) => {
                let n = p.u_dir.cross(p.v_dir);
                let pl = self.placement(p.p0, n, p.u_dir)?;
                (self.add(format!("PLANE('',#{pl})")), StepNormal::Kernel)
            }
            Surface::Extrusion(e) => match e.profile {
                Profile2::Line(l) => {
                    // a planar wall: the plane through the line, with the wall's own normal
                    let a = e.point2(l.p0);
                    let b = e.point2(l.p1);
                    let n = (b - a).cross(e.dir);
                    let pl = self.placement(a, n, b - a)?;
                    (self.add(format!("PLANE('',#{pl})")), StepNormal::Kernel)
                }
                Profile2::Arc(a) => {
                    let center = e.point2(a.center);
                    let pl = self.placement(center, e.dir, e.u_dir)?;
                    let n = StepNormal::Cylinder {
                        loc: center,
                        axis: e.dir,
                    };
                    (
                        self.add(format!(
                            "CYLINDRICAL_SURFACE('',#{pl},{})",
                            step_real(a.radius)?
                        )),
                        n,
                    )
                }
                _ => {
                    let curve = self.profile_curve(&e)?;
                    let v = self.vector(e.dir, 1.0)?;
                    (
                        self.add(format!("SURFACE_OF_LINEAR_EXTRUSION('',#{curve},#{v})")),
                        StepNormal::Kernel,
                    )
                }
            },
            Surface::Cylinder(c) => {
                let pl = self.placement(c.p0, c.axis, c.ref_dir)?;
                (
                    self.add(format!(
                        "CYLINDRICAL_SURFACE('',#{pl},{})",
                        step_real(c.radius)?
                    )),
                    StepNormal::Cylinder {
                        loc: c.p0,
                        axis: c.axis,
                    },
                )
            }
            Surface::Cone(c) => {
                let pl = self.placement(c.apex, c.axis, c.ref_dir)?;
                (
                    self.add(format!(
                        "CONICAL_SURFACE('',#{pl},0.,{})",
                        step_real(c.half_angle)?
                    )),
                    StepNormal::Cone {
                        loc: c.apex,
                        axis: c.axis,
                        angle: c.half_angle,
                    },
                )
            }
            Surface::Sphere(s) => {
                let pl = self.placement(s.center, s.axis, s.ref_dir)?;
                (
                    self.add(format!(
                        "SPHERICAL_SURFACE('',#{pl},{})",
                        step_real(s.radius)?
                    )),
                    StepNormal::Sphere { center: s.center },
                )
            }
            Surface::Torus(t) => {
                let pl = self.placement(t.center, t.axis, t.ref_dir)?;
                (
                    self.add(format!(
                        "TOROIDAL_SURFACE('',#{pl},{},{})",
                        step_real(t.major_radius)?,
                        step_real(t.minor_radius)?
                    )),
                    StepNormal::Torus {
                        center: t.center,
                        axis: t.axis,
                        major: t.major_radius,
                    },
                )
            }
            Surface::Nurbs(n) => {
                // The ellipsoid, elliptic cone or torus as its rational B-spline form
                // (`crate::nurbs`): the quarter-arc circle in `u`, the meridian, ruling or
                // minor circle in `v`. Its parameters increase with the kernel's `u` and
                // `v`, so its natural normal is the kernel's `du x dv`.
                let form = n.rational_form();
                let mut rows = Vec::with_capacity(form.points.len());
                let mut wrows = Vec::with_capacity(form.points.len());
                for (row, wrow) in form.points.iter().zip(form.weights.iter()) {
                    let mut ids = Vec::with_capacity(row.len());
                    for p in row {
                        ids.push(format!("#{}", self.point(*p)?));
                    }
                    rows.push(format!("({})", ids.join(",")));
                    let ws: Result<Vec<String>> = wrow.iter().map(|x| step_real(*x)).collect();
                    wrows.push(format!("({})", ws?.join(",")));
                }
                let mults = |knots: &[f64]| {
                    let mut out: Vec<(f64, usize)> = Vec::new();
                    for &k in knots {
                        match out.last_mut() {
                            Some((v, m)) if *v == k => *m += 1,
                            _ => out.push((k, 1)),
                        }
                    }
                    out
                };
                let (um, vm) = (mults(&form.u_knots), mults(&form.v_knots));
                let list = |m: &[(f64, usize)], f: &dyn Fn(&(f64, usize)) -> String| {
                    m.iter().map(f).collect::<Vec<_>>().join(",")
                };
                let real = |k: &(f64, usize)| format!("{:.1}", k.0);
                let mult = |k: &(f64, usize)| k.1.to_string();
                let (du, dv) = (form.u_degree, form.v_degree);
                (
                    self.add(format!(
                        "( BOUNDED_SURFACE() B_SPLINE_SURFACE({du},{dv},({}),.UNSPECIFIED.,.F.,.F.,.F.) \
                         B_SPLINE_SURFACE_WITH_KNOTS(({}),({}),({}),({}),.UNSPECIFIED.) \
                         GEOMETRIC_REPRESENTATION_ITEM() RATIONAL_B_SPLINE_SURFACE(({})) \
                         REPRESENTATION_ITEM('') SURFACE() )",
                        rows.join(","),
                        list(&um, &mult),
                        list(&vm, &mult),
                        list(&um, &real),
                        list(&vm, &real),
                        wrows.join(","),
                    )),
                    StepNormal::Kernel,
                )
            }
        };
        self.surfaces.insert(id.0, res);
        Ok(res)
    }
}

/// An edge of zero length (a sphere pole, a cone apex): not written.
fn is_degenerate(ctx: &Context, id: EdgeId) -> bool {
    let e = ctx.edge(id);
    if e.v0 != e.v1 {
        return false;
    }
    let c = ctx.curve3(e.curve);
    let a = c.eval(e.t0);
    let m = c.eval(0.5 * (e.t0 + e.t1));
    let b = c.eval(e.t1);
    let scale = a.length().max(1.0) * 1e-12;
    a.distance(m) <= scale && a.distance(b) <= scale
}

/// Whether the STEP surface's natural normal agrees with the face's outward normal, found at
/// a point of the face's boundary.
fn same_sense(ctx: &Context, face: FaceId, normal: StepNormal) -> Result<bool> {
    let f = ctx.face(face);
    let surface = ctx.surface(f.surface);
    for lid in std::iter::once(f.outer).chain(f.inners.iter().copied()) {
        for &cid in &ctx.loop_(lid).coedges {
            let ce = ctx.coedge(cid);
            let e = ctx.edge(ce.edge);
            if is_degenerate(ctx, ce.edge) {
                continue;
            }
            for frac in [0.5, 0.3, 0.7] {
                let t = e.t0 + (e.t1 - e.t0) * frac;
                let uv = ctx.curve2(ce.pcurve).eval(t);
                if !uv.u.is_finite() || !uv.v.is_finite() {
                    continue;
                }
                let Some(kn) = surface.normal(uv.u, uv.v) else {
                    continue;
                };
                let p = surface.eval(uv.u, uv.v);
                let Some(sn) = normal.at(p, kn) else { continue };
                let outward = if f.sense == FaceSense::Aligned {
                    kn
                } else {
                    -kn
                };
                let d = outward.dot(sn);
                if d.abs() > 0.5 {
                    return Ok(d > 0.0);
                }
            }
        }
    }
    invalid("STEP export: cannot determine the orientation of a face")
}

fn units_entities(w: &mut Writer, units: StepUnits) -> Result<usize> {
    let si = |w: &mut Writer, prefix: &str| {
        w.add(format!(
            "( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT({prefix},.METRE.) )"
        ))
    };
    Ok(match units {
        StepUnits::Millimeter => si(w, ".MILLI."),
        StepUnits::Centimeter => si(w, ".CENTI."),
        StepUnits::Meter => si(w, "$"),
        StepUnits::Inch => {
            let mm = si(w, ".MILLI.");
            let measure = w.add(format!(
                "LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE({}),#{mm})",
                step_real(25.4)?
            ));
            let dims = w.add("DIMENSIONAL_EXPONENTS(1.,0.,0.,0.,0.,0.,0.)".to_string());
            w.add(format!(
                "( CONVERSION_BASED_UNIT('INCH',#{measure}) LENGTH_UNIT() NAMED_UNIT(#{dims}) )"
            ))
        }
    })
}

fn timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // civil date from days since 1970-01-01 (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn face_bounds(w: &mut Writer, ctx: &Context, face: FaceId, flip: bool) -> Result<Vec<usize>> {
    let f = ctx.face(face).clone();
    let mut bounds = Vec::new();
    let loops: Vec<(LoopId, bool)> = std::iter::once((f.outer, true))
        .chain(f.inners.iter().map(|&l| (l, false)))
        .collect();
    for (lid, outer) in loops {
        let mut oriented = Vec::new();
        let mut any_vertex = None;
        for &cid in &ctx.loop_(lid).coedges {
            let ce = *ctx.coedge(cid);
            any_vertex = Some(ctx.edge(ce.edge).v0);
            if is_degenerate(ctx, ce.edge) {
                continue;
            }
            let edge = w.edge(ctx, ce.edge)?;
            let fwd = ce.orientation == Orientation::Forward;
            oriented.push(w.add(format!("ORIENTED_EDGE('',*,*,#{edge},{})", bool_enum(fwd))));
        }
        let loop_ent = if oriented.is_empty() {
            // the boundary is a single point (a pole cap)
            let v = any_vertex
                .ok_or_else(|| JefscadError::Topology("a face loop without edges".into()))?;
            let v = w.vertex(ctx, v)?;
            w.add(format!("VERTEX_LOOP('',#{v})"))
        } else {
            let list: Vec<String> = oriented.iter().map(|o| format!("#{o}")).collect();
            w.add(format!("EDGE_LOOP('',({}))", list.join(",")))
        };
        let orient = bool_enum(!flip);
        let bound = if outer {
            w.add(format!("FACE_OUTER_BOUND('',#{loop_ent},{orient})"))
        } else {
            w.add(format!("FACE_BOUND('',#{loop_ent},{orient})"))
        };
        bounds.push(bound);
    }
    Ok(bounds)
}

/// Write the solid set of `ctx` as an AP242 STEP file.
pub fn export_step(ctx: &Context, set: SolidSetId, opts: &StepOptions) -> Result<String> {
    let name = step_string(&opts.name)?;
    let bbox = ctx.solid_set_bbox(set);
    let diag = bbox.diagonal();
    if !diag.is_finite() {
        return invalid("STEP export of an empty or non-finite solid");
    }
    // The fit tolerance: a fitted curve keeps within it of its exact curve and both
    // surfaces at its check samples (half of 1e-9 of the diagonal).
    let fit_tolerance = (0.5e-9 * diag).max(0.5e-12);
    // The declared uncertainty is what the kernel's vertices deliver: its vertex snap
    // (relative tolerance times the model's reference length), never less than twice the
    // fit tolerance. A vertex may be that far off its curve and surfaces; the fitted
    // curve ends at the vertex's projection onto the exact curve.
    let uncertainty_value = ctx.vertex_snap_length(set).max(2.0 * fit_tolerance);
    let mut w = Writer::new(fit_tolerance, uncertainty_value);
    for &sid in &ctx.solid_set(set).solids {
        let solid = ctx.solid(sid);
        for shell in std::iter::once(solid.outer).chain(solid.inners.iter().copied()) {
            for &fid in &ctx.shell(shell).faces {
                let f = ctx.face(fid);
                for lid in std::iter::once(f.outer).chain(f.inners.iter().copied()) {
                    for &cid in &ctx.loop_(lid).coedges {
                        let e = ctx.coedge(cid).edge;
                        w.edge_surfaces.entry(e.0).or_default().push(f.surface);
                    }
                }
            }
        }
    }

    // units and the geometric context
    let length = units_entities(&mut w, opts.units)?;
    let angle = w.add("( NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.) )".to_string());
    let solid_angle =
        w.add("( NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT() )".to_string());
    let uncertainty = w.add(format!(
        "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE({}),#{length},'distance_accuracy_value','confusion accuracy')",
        step_real(uncertainty_value)?
    ));
    let context = w.add(format!(
        "( GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{uncertainty})) GLOBAL_UNIT_ASSIGNED_CONTEXT((#{length},#{angle},#{solid_angle})) REPRESENTATION_CONTEXT('Context3D','3D') )"
    ));

    // the solids
    let mut face_colors: Vec<(usize, [f64; 3])> = Vec::new();
    let mut solid_ents = Vec::new();
    let solids = ctx.solid_set(set).solids.clone();
    for sid in solids {
        let solid = ctx.solid(sid).clone();
        // coincident vertices are merged within a solid only: separate solids
        // that touch share no topology
        w.vertex_at.clear();
        let mut shell_ents = Vec::new();
        let shells: Vec<(_, bool)> = std::iter::once((solid.outer, false))
            .chain(solid.inners.iter().map(|&s| (s, true)))
            .collect();
        for (shell, is_void) in shells {
            let mut faces = Vec::new();
            for &fid in &ctx.shell(shell).faces {
                let face = ctx.face(fid).clone();
                let (surf, normal) = w.surface(ctx, face.surface)?;
                let mut same = same_sense(ctx, fid, normal)?;
                // a void is written as a solid of its own (normals out of the cavity,
                // into the material) and flipped by its oriented shell
                if is_void {
                    same = !same;
                }
                let bounds = face_bounds(&mut w, ctx, fid, is_void)?;
                let list: Vec<String> = bounds.iter().map(|b| format!("#{b}")).collect();
                let ent = w.add(format!(
                    "ADVANCED_FACE('',({}),#{surf},{})",
                    list.join(","),
                    bool_enum(same)
                ));
                if let Some(c) = &face.color {
                    face_colors.push((ent, c.rgb01()));
                }
                faces.push(ent);
            }
            let list: Vec<String> = faces.iter().map(|f| format!("#{f}")).collect();
            shell_ents.push(w.add(format!("CLOSED_SHELL('',({}))", list.join(","))));
        }
        let outer = shell_ents[0];
        let solid_ent = if shell_ents.len() == 1 {
            w.add(format!("MANIFOLD_SOLID_BREP({name},#{outer})"))
        } else {
            let voids: Vec<String> = shell_ents[1..]
                .iter()
                .map(|&s| {
                    format!(
                        "#{}",
                        w.add(format!("ORIENTED_CLOSED_SHELL('',*,#{s},.F.)"))
                    )
                })
                .collect();
            w.add(format!(
                "BREP_WITH_VOIDS({name},#{outer},({}))",
                voids.join(",")
            ))
        };
        solid_ents.push(solid_ent);
    }

    // the product structure
    let origin = w.point(Point3::ZERO)?;
    let z = w.direction(Point3::new(0.0, 0.0, 1.0))?;
    let x = w.direction(Point3::new(1.0, 0.0, 0.0))?;
    let axis = w.add(format!("AXIS2_PLACEMENT_3D('',#{origin},#{z},#{x})"));
    let mut items = vec![format!("#{axis}")];
    items.extend(solid_ents.iter().map(|s| format!("#{s}")));
    let app = w.add("APPLICATION_CONTEXT('managed model based 3d engineering')".to_string());
    w.add(format!(
        "APPLICATION_PROTOCOL_DEFINITION('international standard','ap242_managed_model_based_3d_engineering',2011,#{app})"
    ));
    let mech = w.add(format!("MECHANICAL_CONTEXT('none',#{app},'mechanical')"));
    let product = w.add(format!("PRODUCT({name},{name},'',(#{mech}))"));
    let pdctx = w.add(format!(
        "PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')"
    ));
    let formation = w.add(format!("PRODUCT_DEFINITION_FORMATION('','',#{product})"));
    let pdef = w.add(format!(
        "PRODUCT_DEFINITION('design','',#{formation},#{pdctx})"
    ));
    let pshape = w.add(format!("PRODUCT_DEFINITION_SHAPE('','',#{pdef})"));
    let rep = w.add(format!(
        "ADVANCED_BREP_SHAPE_REPRESENTATION({name},({}),#{context})",
        items.join(",")
    ));
    w.add(format!("SHAPE_DEFINITION_REPRESENTATION(#{pshape},#{rep})"));

    // colors: one style per distinct color
    if !face_colors.is_empty() {
        let mut by_color: Vec<([f64; 3], usize)> = Vec::new();
        let mut styled = Vec::new();
        for (face, rgb) in face_colors {
            let psa = match by_color.iter().find(|(c, _)| *c == rgb) {
                Some(&(_, psa)) => psa,
                None => {
                    let c = w.add(format!(
                        "COLOUR_RGB('',{},{},{})",
                        step_real(rgb[0])?,
                        step_real(rgb[1])?,
                        step_real(rgb[2])?
                    ));
                    let fill = w.add(format!("FILL_AREA_STYLE_COLOUR('',#{c})"));
                    let fas = w.add(format!("FILL_AREA_STYLE('',(#{fill}))"));
                    let sfa = w.add(format!("SURFACE_STYLE_FILL_AREA(#{fas})"));
                    let ssd = w.add(format!("SURFACE_SIDE_STYLE('',(#{sfa}))"));
                    let ssu = w.add(format!("SURFACE_STYLE_USAGE(.BOTH.,#{ssd})"));
                    let psa = w.add(format!("PRESENTATION_STYLE_ASSIGNMENT((#{ssu}))"));
                    by_color.push((rgb, psa));
                    psa
                }
            };
            styled.push(w.add(format!("STYLED_ITEM('',(#{psa}),#{face})")));
        }
        let list: Vec<String> = styled.iter().map(|s| format!("#{s}")).collect();
        w.add(format!(
            "MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION('',({}),#{context})",
            list.join(",")
        ));
    }

    // assemble the file
    let mut out = String::new();
    out.push_str("ISO-10303-21;\nHEADER;\n");
    out.push_str("FILE_DESCRIPTION(('jefscad export'),'2;1');\n");
    out.push_str(&format!(
        "FILE_NAME({name},'{}',('jefscad'),(''),'jefscad','jefscad','');\n",
        timestamp()
    ));
    out.push_str(
        "FILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 1 1 4 }'));\n",
    );
    out.push_str("ENDSEC;\nDATA;\n");
    for (i, body) in w.lines.iter().enumerate() {
        out.push_str(&format!("#{} = {body};\n", i + 1));
    }
    out.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_real_has_a_decimal_point() {
        for x in [0.0, -0.0, 1.0, -2.5, 1e-7, 123456.0, 1e12, 0.1 + 0.2] {
            let s = step_real(x).unwrap();
            assert!(s.contains('.'), "{x} -> {s}");
            assert!(
                (s.replace('E', "e").parse::<f64>().unwrap() - x).abs() <= 1e-15 * x.abs().max(1.0)
            );
        }
        assert!(step_real(f64::NAN).is_err());
        assert!(step_real(f64::INFINITY).is_err());
    }

    #[test]
    fn units_parse_and_reject() {
        assert_eq!(StepUnits::parse("mm").unwrap(), StepUnits::Millimeter);
        assert_eq!(StepUnits::parse("in").unwrap(), StepUnits::Inch);
        assert!(StepUnits::parse("furlong").is_err());
    }

    #[test]
    fn names_are_escaped_or_refused() {
        assert_eq!(step_string("it's").unwrap(), "'it''s'");
        assert!(step_string("caf\u{e9}").is_err());
    }

    #[test]
    fn the_timestamp_has_the_iso_shape() {
        let t = timestamp();
        assert_eq!(t.len(), 19, "{t}");
        assert_eq!(&t[4..5], "-");
        assert_eq!(&t[10..11], "T");
    }

    #[test]
    fn an_ellipsoid_is_written_as_a_rational_b_spline_surface() {
        use crate::brep::Context;
        use crate::tolerance::Tolerance;
        let mut ctx = Context::new(Tolerance::default());
        let m = crate::linalg::Mat4::scaling(1.0, 1.3, 0.7);
        let set = crate::compiler::build_sphere_exact(&mut ctx, 0.9, m).unwrap();
        ctx.rebuild_indices();
        let text = export_step(&ctx, set, &StepOptions::default()).unwrap();
        // one surface entity, shared by the four quarter faces
        assert_eq!(
            text.matches("RATIONAL_B_SPLINE_SURFACE").count(),
            1,
            "{text}"
        );
        assert_eq!(text.matches("B_SPLINE_SURFACE_WITH_KNOTS((3,2,2,2,3),(3,2,3),(0.0,1.0,2.0,3.0,4.0),(0.0,1.0,2.0)").count(), 1);
        assert!(!text.contains("SPHERICAL_SURFACE"));
        assert_eq!(text.matches("ADVANCED_FACE").count(), 4);
        // nine rows of five control points
        let line = text
            .lines()
            .find(|l| l.contains("B_SPLINE_SURFACE(2,2,"))
            .unwrap();
        assert_eq!(line.matches('#').count(), 1 + 45, "{line}");
    }

    #[test]
    fn written_conics_and_lines_evaluate_like_the_kernel() {
        // a circle and an ellipse by the STEP formulas against Curve3::eval
        use crate::geom::{Arc3, Ellipse3};
        let arc = Arc3 {
            center: Point3::new(1.0, 2.0, 3.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            axis: Point3::new(0.0, 0.0, 1.0),
            radius: 2.0,
            t0: 0.0,
            t1: 3.0,
        };
        let c = Curve3::Arc(arc);
        for k in 0..=6 {
            let t = k as f64 * 0.5;
            let y = arc.axis.cross(arc.ref_dir);
            let step =
                arc.center + arc.ref_dir * (arc.radius * t.cos()) + y * (arc.radius * t.sin());
            assert!(c.eval(t).distance(step) < 1e-12);
        }
        let e = Ellipse3 {
            center: Point3::new(0.0, 0.0, 0.0),
            normal: Point3::new(0.0, 0.0, 1.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            a: 3.0,
            b: 1.0,
        };
        for k in 0..=6 {
            let t = k as f64 * 0.5;
            let y = e.normal.cross(e.ref_dir);
            let step = e.center + e.ref_dir * (e.a * t.cos()) + y * (e.b * t.sin());
            assert!(e.eval(t).distance(step) < 1e-12);
        }
    }
}
