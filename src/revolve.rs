//! `revolve`: a profile in the (r, z) half-plane turned about the z axis.
//!
//! A revolved profile segment becomes an analytic surface: a line parallel to the axis is a
//! cylinder, a line perpendicular to it a plane (disk or annulus), an oblique line a cone, a
//! circular arc centred on the axis a sphere. Every curved face is split into angular spans
//! of at most pi (so no face wraps its own seam), the same arrangement the cylinder, cone and
//! sphere primitives use. A sweep short of a full turn adds two planar caps.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::brep::{
    CoEdgeId, Context, Curve2Id, EdgeClass, EdgeId, FaceId, FaceSense, Orientation, Provenance,
    SolidSetId, VertexId, add_single_solid,
};
use crate::compiler::uniform_frame;
use crate::error::{Result, invalid, unsupported};
use crate::geom::{Arc2, Arc3, Cone, Curve2, Curve3, Cylinder, Sphere, Surface, Torus};
use crate::linalg::{Mat4, Point2, Point3};
use crate::path::PathData;

#[derive(Clone, Copy, Debug)]
struct ArcP {
    cx: f64,
    cz: f64,
    radius: f64,
    t0: f64,
    t1: f64,
}

#[derive(Clone, Copy, Debug)]
struct Seg {
    /// Start and end as (r, z).
    p0: (f64, f64),
    p1: (f64, f64),
    arc: Option<ArcP>,
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Axis,
    Plane,
    Cylinder,
    Cone { za: f64, sgn: f64, half: f64 },
    Sphere,
    Torus,
}

fn cos_sin(theta: f64) -> (f64, f64) {
    if theta == 0.0 || theta == TAU {
        (1.0, 0.0)
    } else if theta == PI {
        (-1.0, 0.0)
    } else if theta == FRAC_PI_2 {
        (0.0, 1.0)
    } else {
        (theta.cos(), theta.sin())
    }
}

/// Wrap `t0, t1` by a multiple of tau so their midpoint lies in (-pi, pi].
fn normalize_arc(t0: f64, t1: f64) -> (f64, f64) {
    let mid = 0.5 * (t0 + t1);
    let k = ((mid - PI) / TAU).ceil();
    (t0 - k * TAU, t1 - k * TAU)
}

fn segment_surface_type(seg: &Seg) -> Kind {
    if let Some(a) = seg.arc {
        return if a.cx == 0.0 {
            Kind::Sphere
        } else {
            Kind::Torus
        };
    }
    let (r0, z0) = seg.p0;
    let (r1, z1) = seg.p1;
    if r0 == 0.0 && r1 == 0.0 {
        return Kind::Axis;
    }
    let (dr, dz) = (r1 - r0, z1 - z0);
    let scale = dr.abs().max(dz.abs());
    if dz.abs() <= 1e-12 * scale {
        Kind::Plane
    } else if dr.abs() <= 1e-12 * scale {
        Kind::Cylinder
    } else {
        Kind::Cone {
            za: z0 - r0 * dz / dr,
            sgn: if dr / dz > 0.0 { 1.0 } else { -1.0 },
            half: (dr.abs() / dz.abs()).atan(),
        }
    }
}

struct Lateral {
    surf: Surface,
    chart: Chart,
    v0: f64,
    v1: f64,
    vmid: f64,
    tangent: (f64, f64),
}

impl Lateral {
    fn new(surf: Surface, chart: Chart, v0: f64, v1: f64, vmid: f64, tangent: (f64, f64)) -> Self {
        Self {
            surf,
            chart,
            v0,
            v1,
            vmid,
            tangent,
        }
    }
}

/// `u = a * theta + b` on the face's surface chart.
#[derive(Clone, Copy)]
struct Chart {
    a: f64,
    b: f64,
}

struct Builder<'a> {
    ctx: &'a mut Context,
    origin: Point3,
    u: Point3,
    v: Point3,
    w: Point3,
}

impl Builder<'_> {
    fn e_r(&self, theta: f64) -> Point3 {
        let (c, s) = cos_sin(theta);
        self.u * c + self.v * s
    }

    fn pos(&self, r: f64, z: f64, theta: f64) -> Point3 {
        self.origin + self.e_r(theta) * r + self.w * z
    }

    fn degenerate_edge(&mut self, vertex: VertexId, p: Point3) -> EdgeId {
        let c = self.ctx.add_curve3(Curve3::line(p, p));
        self.ctx
            .add_edge(c, vertex, vertex, 0.0, 1.0, EdgeClass::Smooth)
    }
}

/// The profile's `(r0, r1, z0, z1)` when it is a rectangle with sides along and across the
/// axis (`r0 >= 0`): its revolve is a tube (`r0 > 0`) or a puck (`r0 == 0`).
fn axis_rectangle(path: &PathData) -> Option<(f64, f64, f64, f64)> {
    let c = &path.contours[0];
    if c.segments.len() != 4 {
        return None;
    }
    let mut ends = Vec::new();
    for seg in &c.segments {
        let Curve2::Line(l) = seg else { return None };
        ends.push(l.p0);
    }
    let (r0, r1) = ends
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
            (a.min(p.u), b.max(p.u))
        });
    let (z0, z1) = ends
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
            (a.min(p.v), b.max(p.v))
        });
    let size = (r1 - r0).max(z1 - z0);
    let at = |x: f64, y: f64| (x - y).abs() <= 1e-12 * size.max(r1.abs());
    let corners = ends
        .iter()
        .all(|p| (at(p.u, r0) || at(p.u, r1)) && (at(p.v, z0) || at(p.v, z1)));
    let r0 = if r0.abs() <= 1e-12 * r1.abs() {
        0.0
    } else {
        r0
    };
    (corners && r0 >= 0.0 && r1 > r0 && z1 > z0).then_some((r0, r1, z0, z1))
}

/// A disc of radius `r1`, with a hole of radius `r0` when `r0 > 0`, centred on the axis.
fn annulus_path(r0: f64, r1: f64) -> Result<PathData> {
    let mut p = PathData::new();
    // the outer circle counter-clockwise, the hole clockwise
    for (r, sense) in [(r1, 1.0), (r0, -1.0)] {
        if r <= 0.0 {
            continue;
        }
        p = p
            .start_contour(r, 0.0)?
            .arc_to(0.0, 0.0, r, 0.0, sense * std::f64::consts::PI)?
            .arc_to(0.0, 0.0, r, sense * std::f64::consts::PI, sense * TAU)?
            .close()?;
    }
    p.finish()
}

/// Build a solid of revolution from a single closed profile in the (x, y) = (r, z)
/// half-plane (`r >= 0`), turned `angle` radians about the local z axis.
pub fn build_revolve(
    ctx: &mut Context,
    path: &PathData,
    angle: f64,
    xform: Mat4,
) -> Result<SolidSetId> {
    if !(angle > 0.0 && angle <= TAU * (1.0 + 1e-12)) {
        return invalid("revolve angle must be in (0, 2*pi]");
    }
    let full = angle >= TAU * (1.0 - 1e-12);
    let angle = if full { TAU } else { angle };
    path.validate_apart()?;
    if path.contours.len() != 1 {
        return unsupported("revolve of a profile with holes or several contours is not supported");
    }
    let mut path = path.clone();
    if path.contours[0].signed_area() < 0.0 {
        path = path.reverse_contour(0)?;
    }
    if full
        && crate::geom::AffineInfo::of(&xform).similarity.is_none()
        && let Some((r0, r1, z0, z1)) = axis_rectangle(&path)
    {
        // A tube or a puck (a rectangle with sides along and across the axis) is the
        // extrusion of an annulus or a disc: mapped, it takes the scaled cylinder's path,
        // an affine extrusion with elliptic walls and plane caps (gap 4, decision 3).
        let disc = annulus_path(r0, r1)?;
        return crate::compiler::build_extrusion_affine(
            ctx,
            &disc,
            z1 - z0,
            xform * Mat4::translation(0.0, 0.0, z0),
        );
    }
    // A full revolve is the same solid turned about its axis: turned so its cone's or
    // torus's section ellipse has its principal axes as the images of its frame
    // (spec/geometry.md 3.8). A partial one keeps its frame.
    let turn = if full {
        Mat4::rotation_z(crate::nurbs::principal_turn(crate::compiler::linear_part(
            &xform,
        )))
    } else {
        Mat4::identity()
    };
    if let Some(set) =
        crate::compiler::build_mapped(ctx, &xform, |ctx| build_revolve(ctx, &path, angle, turn))?
    {
        // each face by its surface's rule: a sphere an ellipsoid, a cylinder an elliptic
        // wall, a plane a plane, a cone or ring torus an elliptic one (gap 4)
        return Ok(set);
    }
    let (u, v, w, s) = uniform_frame(&xform)?;
    let origin = xform.transform_point(Point3::ZERO);

    // ---- profile segments (r, z), scaled
    let mut segs: Vec<Seg> = Vec::new();
    for c in &path.contours[0].segments {
        match c {
            Curve2::Line(l) => segs.push(Seg {
                p0: (l.p0.u * s, l.p0.v * s),
                p1: (l.p1.u * s, l.p1.v * s),
                arc: None,
            }),
            Curve2::Arc(a) => {
                let (t0, t1) = normalize_arc(a.t0, a.t1);
                let (cx, cz, rad) = (a.center.u * s, a.center.v * s, a.radius * s);
                let cx = if cx.abs() <= 1e-10 * rad { 0.0 } else { cx };
                if cx != 0.0 && cx <= rad * (1.0 + 1e-9) {
                    return unsupported(
                        "a revolved arc whose circle reaches the axis (a horn or spindle torus) \
                         is not supported",
                    );
                }
                segs.push(Seg {
                    p0: (cx + rad * t0.cos(), cz + rad * t0.sin()),
                    p1: (cx + rad * t1.cos(), cz + rad * t1.sin()),
                    arc: Some(ArcP {
                        cx,
                        cz,
                        radius: rad,
                        t0,
                        t1,
                    }),
                });
                let minr = {
                    let (lo, hi) = (t0.min(t1), t0.max(t1));
                    let mut m = (cx + rad * t0.cos()).min(cx + rad * t1.cos());
                    for k in -2..=2 {
                        let tt = PI + TAU * k as f64;
                        if tt > lo && tt < hi {
                            m = m.min(cx - rad);
                        }
                    }
                    m
                };
                if minr < -1e-10 * rad {
                    return invalid("the revolved profile crosses the axis (it has x < 0)");
                }
            }
            Curve2::Quad(_) | Curve2::Cubic(_) => {
                return unsupported(
                    "a revolved profile with a quadratic or cubic bezier segment is not \
                     supported (only lines and circular arcs)",
                );
            }
            Curve2::Ellipse(_) => {
                return unsupported(
                    "a revolved profile with an elliptical arc is not supported (only lines \
                     and circular arcs)",
                );
            }
            _ => return unsupported("unsupported revolve profile segment"),
        }
    }
    if segs.is_empty() {
        return invalid("empty revolve profile");
    }
    let extent = segs
        .iter()
        .flat_map(|g| [g.p0.0.abs(), g.p0.1.abs(), g.p1.0.abs(), g.p1.1.abs()])
        .fold(0.0_f64, f64::max);
    let eps = 1e-10 * extent;
    for g in &mut segs {
        for p in [&mut g.p0, &mut g.p1] {
            if p.0 < -eps {
                return invalid("the revolved profile crosses the axis (it has x < 0)");
            }
            if p.0.abs() <= eps {
                p.0 = 0.0;
            }
        }
    }
    // Split arcs on the axis at their equator so each face lies in one hemisphere.
    let mut split: Vec<Seg> = Vec::new();
    for g in segs {
        match g.arc {
            Some(a)
                if a.cx == 0.0 && ((a.t0 < 0.0 && a.t1 > 0.0) || (a.t0 > 0.0 && a.t1 < 0.0)) =>
            {
                let mid = (a.cx + a.radius, a.cz);
                split.push(Seg {
                    p0: g.p0,
                    p1: mid,
                    arc: Some(ArcP { t1: 0.0, ..a }),
                });
                split.push(Seg {
                    p0: mid,
                    p1: g.p1,
                    arc: Some(ArcP { t0: 0.0, ..a }),
                });
            }
            _ => split.push(g),
        }
    }
    let segs = split;
    let n = segs.len();
    // Shared vertex coordinates: the start of each segment.
    let verts: Vec<(f64, f64)> = segs.iter().map(|g| g.p0).collect();
    let kinds: Vec<Kind> = segs.iter().map(segment_surface_type).collect();
    let curves2: Vec<Curve2> = segs
        .iter()
        .map(|g| match g.arc {
            None => Curve2::line(Point2::new(g.p0.0, g.p0.1), Point2::new(g.p1.0, g.p1.1)),
            Some(a) => Curve2::Arc(Arc2 {
                center: Point2::new(a.cx, a.cz),
                radius: a.radius,
                t0: a.t0,
                t1: a.t1,
            }),
        })
        .collect();

    let thetas: Vec<f64> = if angle <= PI * (1.0 + 1e-12) {
        vec![0.0, angle]
    } else {
        vec![0.0, PI, angle]
    };
    let m = thetas.len() - 1;
    let prov = Provenance {
        source_csg_id: 0,
        geom_id: 0,
    };
    let mut b = Builder {
        ctx,
        origin,
        u,
        v,
        w,
    };

    // ---- vertices pv[i][j]
    let mut pv: Vec<Vec<VertexId>> = Vec::with_capacity(n);
    for &(r, z) in &verts {
        let mut row: Vec<VertexId> = Vec::new();
        if r == 0.0 {
            let id = b.ctx.add_vertex(b.pos(0.0, z, 0.0));
            row.resize(m + 1, id);
        } else {
            for (j, &th) in thetas.iter().enumerate() {
                if full && j == m {
                    row.push(row[0]);
                } else {
                    let p = b.pos(r, z, th);
                    row.push(b.ctx.add_vertex(p));
                }
            }
        }
        pv.push(row);
    }

    // ---- circle edges ce[i][k]
    let mut ce: Vec<Vec<Option<EdgeId>>> = vec![vec![None; m]; n];
    for i in 0..n {
        let (r, z) = verts[i];
        if r == 0.0 {
            continue;
        }
        let class = {
            let prev = &curves2[(i + n - 1) % n];
            let next = &curves2[i];
            EdgeClass::from_tangents_2d(prev.dt(prev.domain().1), next.dt(next.domain().0))
        };
        for k in 0..m {
            let c = b.ctx.add_curve3(Curve3::Arc(Arc3 {
                center: origin + w * z,
                ref_dir: u,
                axis: w,
                radius: r,
                t0: thetas[k],
                t1: thetas[k + 1],
            }));
            ce[i][k] =
                Some(
                    b.ctx
                        .add_edge(c, pv[i][k], pv[i][k + 1], thetas[k], thetas[k + 1], class),
                );
        }
    }

    // ---- seam edges se[i][j] (and axis edges for a partial sweep)
    let mut se: Vec<Vec<Option<EdgeId>>> = vec![vec![None; m + 1]; n];
    for i in 0..n {
        let kind = kinds[i];
        let j1 = (i + 1) % n;
        for j in 0..=m {
            let on_axis = matches!(kind, Kind::Axis);
            if on_axis && full {
                continue;
            }
            if matches!(kind, Kind::Plane) && (full || (j != 0 && j != m)) {
                continue;
            }
            if full && j == m {
                se[i][j] = se[i][0];
                continue;
            }
            let th = thetas[j];
            let g = &segs[i];
            let (curve, t0, t1) = match g.arc {
                None => (
                    Curve3::line(b.pos(g.p0.0, g.p0.1, th), b.pos(g.p1.0, g.p1.1, th)),
                    0.0,
                    1.0,
                ),
                Some(a) => {
                    let rd = b.e_r(th);
                    (
                        Curve3::Arc(Arc3 {
                            center: origin + w * a.cz + rd * a.cx,
                            ref_dir: rd,
                            axis: rd.cross(w),
                            radius: a.radius,
                            t0: a.t0,
                            t1: a.t1,
                        }),
                        a.t0,
                        a.t1,
                    )
                }
            };
            let class = if full || (j != 0 && j != m) {
                EdgeClass::Smooth
            } else {
                EdgeClass::Feature
            };
            let cid = b.ctx.add_curve3(curve);
            se[i][j] = Some(b.ctx.add_edge(cid, pv[i][j], pv[j1][j], t0, t1, class));
        }
    }

    let mut faces: Vec<FaceId> = Vec::new();

    // ---- lateral and planar faces
    for i in 0..n {
        let j1 = (i + 1) % n;
        let g = segs[i];
        let (r0, z0) = g.p0;
        let (r1, z1) = g.p1;
        match kinds[i] {
            Kind::Axis => {}
            Kind::Plane => {
                let z = z0;
                let surf = b.ctx.add_surface(Surface::plane(origin + w * z, u, v));
                let sense = if r1 < r0 {
                    FaceSense::Aligned
                } else {
                    FaceSense::AntiAligned
                };
                let circle_pc = |b: &mut Builder, r: f64, k: usize| -> Curve2Id {
                    b.ctx.add_curve2(Curve2::Arc(Arc2 {
                        center: Point2::new(0.0, 0.0),
                        radius: r,
                        t0: thetas[k],
                        t1: thetas[k + 1],
                    }))
                };
                let mut start_cs: Vec<CoEdgeId> = Vec::new();
                if r0 > 0.0 {
                    for k in 0..m {
                        let pc = circle_pc(&mut b, r0, k);
                        start_cs.push(b.ctx.add_coedge(
                            ce[i][k].unwrap(),
                            Orientation::Forward,
                            pc,
                        ));
                    }
                }
                let mut end_cs: Vec<CoEdgeId> = Vec::new();
                if r1 > 0.0 {
                    for k in (0..m).rev() {
                        let pc = circle_pc(&mut b, r1, k);
                        end_cs.push(
                            b.ctx
                                .add_coedge(ce[j1][k].unwrap(), Orientation::Reverse, pc),
                        );
                    }
                }
                let face = if full {
                    let (outer, hole) = if r0 > r1 {
                        (start_cs, end_cs)
                    } else {
                        (end_cs, start_cs)
                    };
                    let ol = b.ctx.add_loop(outer, true);
                    let holes = if hole.is_empty() {
                        Vec::new()
                    } else {
                        vec![b.ctx.add_loop(hole, false)]
                    };
                    b.ctx.add_face(surf, ol, holes, sense, prov)
                } else {
                    let seam_pc = |b: &mut Builder, th: f64| -> Curve2Id {
                        let (c, sn) = cos_sin(th);
                        b.ctx.add_curve2(Curve2::line(
                            Point2::new(r0 * c, r0 * sn),
                            Point2::new(r1 * c, r1 * sn),
                        ))
                    };
                    let mut cs = start_cs;
                    let pc_end = seam_pc(&mut b, thetas[m]);
                    cs.push(
                        b.ctx
                            .add_coedge(se[i][m].unwrap(), Orientation::Forward, pc_end),
                    );
                    cs.extend(end_cs);
                    let pc_start = seam_pc(&mut b, thetas[0]);
                    cs.push(
                        b.ctx
                            .add_coedge(se[i][0].unwrap(), Orientation::Reverse, pc_start),
                    );
                    let l = b.ctx.add_loop(cs, true);
                    b.ctx.add_face(surf, l, Vec::new(), sense, prov)
                };
                faces.push(face);
            }
            kind => {
                // Surface, chart, v at the two ends.
                let Lateral {
                    surf,
                    chart,
                    v0,
                    v1,
                    vmid,
                    tangent,
                } = match kind {
                    Kind::Cylinder => Lateral::new(
                        Surface::Cylinder(Cylinder {
                            p0: origin,
                            axis: w,
                            ref_dir: u,
                            radius: r0,
                        }),
                        Chart { a: 1.0, b: 0.0 },
                        z0,
                        z1,
                        0.5 * (z0 + z1),
                        (0.0, z1 - z0),
                    ),
                    Kind::Cone { za, sgn, half } => Lateral::new(
                        Surface::Cone(Cone {
                            apex: origin + w * za,
                            axis: w * sgn,
                            ref_dir: u,
                            half_angle: half,
                        }),
                        Chart {
                            a: sgn,
                            b: if sgn < 0.0 { TAU } else { 0.0 },
                        },
                        (z0 - za) * sgn,
                        (z1 - za) * sgn,
                        (0.5 * (z0 + z1) - za) * sgn,
                        (r1 - r0, z1 - z0),
                    ),
                    Kind::Sphere => {
                        let a = g.arc.unwrap();
                        let tm = 0.5 * (a.t0 + a.t1);
                        let dir = if a.t1 > a.t0 { 1.0 } else { -1.0 };
                        Lateral::new(
                            Surface::Sphere(Sphere {
                                center: origin + w * a.cz,
                                axis: w,
                                ref_dir: u,
                                radius: a.radius,
                            }),
                            Chart { a: 1.0, b: 0.0 },
                            a.t0,
                            a.t1,
                            tm,
                            (-dir * tm.sin(), dir * tm.cos()),
                        )
                    }
                    Kind::Torus => {
                        let a = g.arc.unwrap();
                        let tm = 0.5 * (a.t0 + a.t1);
                        let dir = if a.t1 > a.t0 { 1.0 } else { -1.0 };
                        Lateral::new(
                            Surface::Torus(Torus {
                                center: origin + w * a.cz,
                                axis: w,
                                ref_dir: u,
                                major_radius: a.cx,
                                minor_radius: a.radius,
                                v_mid: tm,
                            }),
                            Chart { a: 1.0, b: 0.0 },
                            a.t0,
                            a.t1,
                            tm,
                            (-dir * tm.sin(), dir * tm.cos()),
                        )
                    }
                    Kind::Axis | Kind::Plane => unreachable!(),
                };
                let surf_id = b.ctx.add_surface(surf);
                let is_sphere = matches!(kind, Kind::Sphere);
                let sphere_arc = g.arc;
                for k in 0..m {
                    let th_mid = 0.5 * (thetas[k] + thetas[k + 1]);
                    let (c, sn) = cos_sin(th_mid);
                    let e_r = u * c + v * sn;
                    let n_out = (e_r * tangent.1 - w * tangent.0).normalize().unwrap_or(e_r);
                    let natural = surf
                        .normal(chart.a * th_mid + chart.b, vmid)
                        .unwrap_or(n_out);
                    let sense = if natural.dot(n_out) > 0.0 {
                        FaceSense::Aligned
                    } else {
                        FaceSense::AntiAligned
                    };
                    let u_at = |th: f64| chart.a * th + chart.b;
                    let mut cs: Vec<CoEdgeId> = Vec::new();
                    // start circle (or pole)
                    if r0 > 0.0 {
                        let pc = b.ctx.add_curve2(Curve2::line(
                            Point2::new(chart.b, v0),
                            Point2::new(chart.b + chart.a, v0),
                        ));
                        cs.push(
                            b.ctx
                                .add_coedge(ce[i][k].unwrap(), Orientation::Forward, pc),
                        );
                    } else if is_sphere {
                        let e = b.degenerate_edge(pv[i][k], b.pos(0.0, z0, 0.0));
                        let pc = b.ctx.add_curve2(Curve2::line(
                            Point2::new(u_at(thetas[k]), v0),
                            Point2::new(u_at(thetas[k + 1]), v0),
                        ));
                        cs.push(b.ctx.add_coedge(e, Orientation::Reverse, pc));
                        cs.push(b.ctx.add_coedge(e, Orientation::Forward, pc));
                    }
                    // seam at the end angle
                    let seam_pc = |b: &mut Builder, th: f64| -> Curve2Id {
                        let uu = u_at(th);
                        if sphere_arc.is_some() {
                            b.ctx.add_curve2(Curve2::line(
                                Point2::new(uu, 0.0),
                                Point2::new(uu, 1.0),
                            ))
                        } else {
                            b.ctx
                                .add_curve2(Curve2::line(Point2::new(uu, v0), Point2::new(uu, v1)))
                        }
                    };
                    let pc = seam_pc(&mut b, thetas[k + 1]);
                    cs.push(
                        b.ctx
                            .add_coedge(se[i][k + 1].unwrap(), Orientation::Forward, pc),
                    );
                    // end circle (or pole)
                    if r1 > 0.0 {
                        let pc = b.ctx.add_curve2(Curve2::line(
                            Point2::new(chart.b, v1),
                            Point2::new(chart.b + chart.a, v1),
                        ));
                        cs.push(
                            b.ctx
                                .add_coedge(ce[j1][k].unwrap(), Orientation::Reverse, pc),
                        );
                    } else if is_sphere {
                        let e = b.degenerate_edge(pv[j1][k], b.pos(0.0, z1, 0.0));
                        let pc = b.ctx.add_curve2(Curve2::line(
                            Point2::new(u_at(thetas[k + 1]), v1),
                            Point2::new(u_at(thetas[k]), v1),
                        ));
                        cs.push(b.ctx.add_coedge(e, Orientation::Forward, pc));
                        cs.push(b.ctx.add_coedge(e, Orientation::Reverse, pc));
                    }
                    let pc = seam_pc(&mut b, thetas[k]);
                    cs.push(
                        b.ctx
                            .add_coedge(se[i][k].unwrap(), Orientation::Reverse, pc),
                    );
                    let l = b.ctx.add_loop(cs, true);
                    faces.push(b.ctx.add_face(surf_id, l, Vec::new(), sense, prov));
                }
            }
        }
    }

    // ---- planar caps of a partial sweep
    if !full {
        // Axis edges shared by both caps.
        let mut axis_edges: Vec<Option<EdgeId>> = vec![None; n];
        for i in 0..n {
            if matches!(kinds[i], Kind::Axis) {
                let g = &segs[i];
                let c = b.ctx.add_curve3(Curve3::line(
                    b.pos(0.0, g.p0.1, 0.0),
                    b.pos(0.0, g.p1.1, 0.0),
                ));
                axis_edges[i] = Some(b.ctx.add_edge(
                    c,
                    pv[i][0],
                    pv[(i + 1) % n][0],
                    0.0,
                    1.0,
                    EdgeClass::Feature,
                ));
            }
        }
        for &j in &[0usize, m] {
            let rd = b.e_r(thetas[j]);
            let surf = b.ctx.add_surface(Surface::plane(origin, rd, w));
            let mut cs: Vec<CoEdgeId> = Vec::new();
            let order: Vec<usize> = if j == 0 {
                (0..n).collect()
            } else {
                (0..n).rev().collect()
            };
            for i in order {
                let g = &segs[i];
                let edge = if matches!(kinds[i], Kind::Axis) {
                    axis_edges[i].unwrap()
                } else {
                    se[i][j].unwrap()
                };
                let pc = match g.arc {
                    None => b.ctx.add_curve2(Curve2::line(
                        Point2::new(g.p0.0, g.p0.1),
                        Point2::new(g.p1.0, g.p1.1),
                    )),
                    Some(a) => b.ctx.add_curve2(Curve2::Arc(Arc2 {
                        center: Point2::new(a.cx, a.cz),
                        radius: a.radius,
                        t0: a.t0,
                        t1: a.t1,
                    })),
                };
                let o = if j == 0 {
                    Orientation::Forward
                } else {
                    Orientation::Reverse
                };
                cs.push(b.ctx.add_coedge(edge, o, pc));
            }
            let l = b.ctx.add_loop(cs, true);
            let sense = if j == 0 {
                FaceSense::Aligned
            } else {
                FaceSense::AntiAligned
            };
            faces.push(b.ctx.add_face(surf, l, Vec::new(), sense, prov));
        }
    }

    Ok(add_single_solid(b.ctx, faces, 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pip2d::Containment;
    use crate::pis::classify_set;
    use crate::tolerance::Tolerance;

    fn torus_set(ctx: &mut Context) -> SolidSetId {
        let path = PathData::new()
            .start_contour(4.0, 0.0)
            .unwrap()
            .arc_to(3.0, 0.0, 1.0, 0.0, PI)
            .unwrap()
            .arc_to(3.0, 0.0, 1.0, PI, TAU)
            .unwrap()
            .close()
            .unwrap()
            .finish()
            .unwrap();
        let set = build_revolve(ctx, &path, TAU, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        set
    }

    #[test]
    fn torus_point_in_solid() {
        let mut ctx = Context::new(Tolerance::default());
        let set = torus_set(&mut ctx);
        let tol = ctx.tolerance;
        let at = |x, y, z| classify_set(Point3::new(x, y, z), &ctx, set, &tol).unwrap();
        assert_eq!(at(3.0, 0.0, 0.0), Containment::Inside);
        assert_eq!(at(0.0, -3.2, 0.5), Containment::Inside);
        assert_eq!(at(0.0, 0.0, 0.0), Containment::Outside);
        assert_eq!(at(3.0, 0.0, 1.5), Containment::Outside);
        assert_eq!(at(5.0, 0.0, 0.0), Containment::Outside);
    }

    #[test]
    fn torus_surface_round_trips_uv() {
        let t = Surface::Torus(Torus {
            center: Point3::new(1.0, 2.0, 3.0),
            axis: Point3::new(0.0, 0.0, 1.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            major_radius: 3.0,
            minor_radius: 1.0,
            v_mid: 0.0,
        });
        for &(u, v) in &[(0.3, 0.2), (2.0, 4.0), (5.5, 3.0)] {
            let p = t.eval(u, v);
            let uv = t.project_uv(p).unwrap();
            let wrap = |x: f64| (x + PI).rem_euclid(TAU) - PI;
            assert!((uv.u - u).abs() < 1e-12 && wrap(uv.v - v).abs() < 1e-12);
            // The normal points away from the tube centre.
            let ring = t.eval(u, 0.0) - Point3::new(0.0, 0.0, 0.0);
            let _ = ring;
            let n = t.normal(u, v).unwrap();
            let centre = Point3::new(1.0, 2.0, 3.0)
                + (t.eval(u, 0.0) - Point3::new(1.0, 2.0, 3.0))
                    .normalize()
                    .unwrap()
                    * 3.0;
            assert!(n.dot(p - centre) > 0.0);
        }
    }

    #[test]
    fn quartic_roots() {
        // (t+3)(t+1)(t-2)(t-5) = t^4 - 3t^3 - 15t^2 + 19t + 30
        let mut r = crate::geom::roots_quartic(1.0, -3.0, -15.0, 19.0, 30.0);
        r.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(r.len(), 4);
        for (got, want) in r.iter().zip([-3.0, -1.0, 2.0, 5.0]) {
            assert!((got - want).abs() < 1e-9);
        }
    }

    #[test]
    fn revolved_rectangle_has_cylinder_cone_plane_faces() {
        let mut ctx = Context::new(Tolerance::default());
        let path = PathData::new()
            .start_contour(0.0, 0.0)
            .unwrap()
            .line_to(2.0, 0.0)
            .unwrap()
            .line_to(1.0, 3.0)
            .unwrap()
            .line_to(0.0, 3.0)
            .unwrap()
            .close()
            .unwrap()
            .finish()
            .unwrap();
        let set = build_revolve(&mut ctx, &path, TAU, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mut names: Vec<_> = ctx
            .faces_of_set(set)
            .into_iter()
            .map(|f| ctx.surface(ctx.face(f).surface).type_name())
            .collect();
        names.sort();
        assert_eq!(names, ["cone", "cone", "plane", "plane"]);
    }
}
