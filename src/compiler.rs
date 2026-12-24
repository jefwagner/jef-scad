//! Primitive builders: turn authoring values into b-rep topology.
//!
//! Tier 1 supports cuboids and linear extrusions of a single outer contour plus
//! holes. Transforms are applied at construction time; only
//! rotation + translation + uniform scale (extrusions) or orthogonal-axis
//! scaling (cuboids) are supported before Tier 3.

use crate::brep::{
    Context, EdgeClass, FaceId, FaceSense, LoopId, Orientation, Provenance, SolidSetId, VertexId,
    add_single_solid,
};
use crate::error::{Result, invalid, unsupported};
use crate::geom::{
    Arc3, Cone, CubicBezier3, Curve2, Curve3, Cylinder, Ellipse3, Extrusion, Profile2, QuadBezier3,
    Sphere, SsiCurve3, SsiKind, Surface,
};
use crate::linalg::{Mat4, Point2, Point3};
use crate::path::PathData;

/// Build a box centered at the transform of the local origin, with local
/// dimensions `dx,dy,dz` and the bottom face at local `z = -dz/2`.
///
/// The linear part must have orthogonal columns (rotation + per-axis scale).
pub fn build_cuboid(
    ctx: &mut Context,
    dx: f64,
    dy: f64,
    dz: f64,
    xform: Mat4,
) -> Result<SolidSetId> {
    if !(dx > 0.0 && dy > 0.0 && dz > 0.0) {
        return invalid("cuboid dimensions must be positive");
    }
    let (u, v, w, su, sv, sw) = orthogonal_frame(&xform)?;
    // Convention: linear dimensions run 0..L, so the box starts at the origin.
    let path = rectangle_from_origin(dx * su, dy * sv);
    let origin = xform.transform_point(Point3::new(0.0, 0.0, 0.0));
    build_extrusion_impl(ctx, &path, origin, u, v, w, dz * sw, 0)
}

/// Build a linear extrusion of `path` along +z (the profile plane), transformed
/// by `xform`. Only rotation + translation + uniform scale is supported.
pub fn build_extrusion(
    ctx: &mut Context,
    path: &PathData,
    height: f64,
    xform: Mat4,
) -> Result<SolidSetId> {
    if !(height > 0.0) {
        return invalid("extrusion height must be positive");
    }
    let (ax, ay, az) = (
        xform.transform_vector(Point3::new(1.0, 0.0, 0.0)),
        xform.transform_vector(Point3::new(0.0, 1.0, 0.0)),
        xform.transform_vector(Point3::new(0.0, 0.0, 1.0)),
    );
    if ax.cross(ay).dot(az) < 0.0 {
        return unsupported("a reflected (mirrored) extrusion is not supported");
    }
    let scale = match xform.uniform_scale() {
        Some(s) if s > 0.0 => s,
        _ => return build_extrusion_affine(ctx, path, height, xform),
    };
    let u = xform
        .transform_vector(Point3::new(1.0, 0.0, 0.0))
        .normalize()
        .ok_or_else(|| crate::error::JefScadError::InvalidInput("degenerate transform".into()))?;
    let v = xform
        .transform_vector(Point3::new(0.0, 1.0, 0.0))
        .normalize()
        .ok_or_else(|| crate::error::JefScadError::InvalidInput("degenerate transform".into()))?;
    let w = xform
        .transform_vector(Point3::new(0.0, 0.0, 1.0))
        .normalize()
        .ok_or_else(|| crate::error::JefScadError::InvalidInput("degenerate transform".into()))?;
    let scaled = path.scaled(scale);
    let scaled = scaled.finish()?;
    let origin = xform.transform_point(Point3::ZERO);
    build_extrusion_impl(ctx, &scaled, origin, u, v, w, height * scale, 0)
}

/// An extrusion under any transform whose linear part keeps the extrusion direction
/// perpendicular to the profile plane (a rotation times a scale along the profile's
/// own axes, or any linear map of the profile plane combined with a scale along the
/// extrusion direction). The profile is mapped by the 2x2 part (a circle becomes an
/// ellipse), the height scales by the length of the image of `z`.
pub(crate) fn build_extrusion_affine(
    ctx: &mut Context,
    path: &PathData,
    height: f64,
    xform: Mat4,
) -> Result<SolidSetId> {
    let degenerate = || crate::error::JefScadError::InvalidInput("degenerate transform".into());
    let cx = xform.transform_vector(Point3::new(1.0, 0.0, 0.0));
    let cy = xform.transform_vector(Point3::new(0.0, 1.0, 0.0));
    let cz = xform.transform_vector(Point3::new(0.0, 0.0, 1.0));
    let (lx, lz) = (cx.length(), cz.length());
    if !(lx > 0.0 && lz > 0.0 && cy.length() > 0.0) {
        return Err(degenerate());
    }
    let eps = 1e-9;
    if cz.dot(cx).abs() > eps * lz * lx || cz.dot(cy).abs() > eps * lz * cy.length() {
        return unsupported(
            "this transform makes the extrusion oblique (its direction is no longer \
             perpendicular to the profile plane): a shear of an extrusion is not supported",
        );
    }
    let w = cz / lz;
    let u = cx / lx;
    let v = w.cross(u);
    let map = [[lx, cy.dot(u)], [0.0, cy.dot(v)]];
    let mapped = path.linear_mapped(map)?.finish()?;
    let origin = xform.transform_point(Point3::ZERO);
    build_extrusion_impl(ctx, &mapped, origin, u, v, w, height * lz, 0)
}

/// Classify the vertical edge at profile vertex `i` from the tangents of the
/// incoming and outgoing profile segments. A polygon corner is a feature; a
/// tangent continuation (for example two arcs of the same circle) is smooth.
fn profile_vertex_class(segments: &[Curve2], i: usize) -> EdgeClass {
    let n = segments.len();
    let prev = &segments[(i + n - 1) % n];
    let next = &segments[i];
    EdgeClass::from_tangents_2d(prev.dt(prev.domain().1), next.dt(next.domain().0))
}

fn rectangle_from_origin(dx: f64, dy: f64) -> PathData {
    let (hx, hy) = (dx, dy);
    PathData::new()
        .start_contour(0.0, 0.0)
        .expect("empty path accepts a start")
        .line_to(hx, 0.0)
        .expect("open contour")
        .line_to(hx, hy)
        .expect("open contour")
        .line_to(0.0, hy)
        .expect("open contour")
        .close()
        .expect("open contour")
        .finish()
        .expect("rectangle is valid")
}

/// Orthonormal frame and per-axis scale factors of a matrix with mutually
/// orthogonal columns.
fn orthogonal_frame(xform: &Mat4) -> Result<(Point3, Point3, Point3, f64, f64, f64)> {
    let a = xform.axis_x();
    let b = xform.axis_y();
    let c = xform.axis_z();
    let (la, lb, lc) = (a.length(), b.length(), c.length());
    if la <= 0.0 || lb <= 0.0 || lc <= 0.0 {
        return invalid("degenerate transform");
    }
    let eps = 1e-9;
    if a.dot(b).abs() > eps * la * lb
        || a.dot(c).abs() > eps * la * lc
        || b.dot(c).abs() > eps * lb * lc
    {
        return unsupported("sheared cuboid transform");
    }
    let u = a / la;
    let v = b / lb;
    let w = c / lc;
    if u.cross(v).dot(w) < 0.0 {
        return unsupported("reflected transforms are not supported before Tier 3");
    }
    Ok((u, v, w, la, lb, lc))
}

/// Core extrusion builder. `path` is a validated contour set in the local
/// (u,v) plane; the solid extends from `origin` along `w` by `height`.
fn build_extrusion_impl(
    ctx: &mut Context,
    path: &PathData,
    origin: Point3,
    u: Point3,
    v: Point3,
    w: Point3,
    height: f64,
    source_csg_id: u64,
) -> Result<SolidSetId> {
    if !(height > 0.0) {
        return invalid("extrusion height must be positive");
    }
    path.validate_apart()?;
    let outer_index = path.single_outer()?;
    let nesting = path.validate_winding()?;
    let prov = Provenance {
        source_csg_id,
        geom_id: 0,
    };

    // Surfaces: top cap plane, bottom cap plane (mirrored v so authored CCW is
    // CCW in the surface's uv frame), and one ruled surface per profile segment.
    let top_plane = ctx.add_surface(Surface::plane(origin + w * height, u, v));
    let bottom_plane = ctx.add_surface(Surface::plane(origin, u, -v));

    // Per-contour, per-segment record.
    struct SegRec {
        contour: usize,
        seg_index: usize,
        seg: Curve2,
        bottom_edge: Option<crate::brep::EdgeId>,
        top_edge: Option<crate::brep::EdgeId>,
    }
    // Per-contour vertices: bottom and top for each contour vertex.
    let mut bottom_verts: Vec<Vec<VertexId>> = Vec::new();
    let mut top_verts: Vec<Vec<VertexId>> = Vec::new();
    let mut segs: Vec<SegRec> = Vec::new();

    for (ci, contour) in path.contours.iter().enumerate() {
        let mut bverts = Vec::new();
        let mut tverts = Vec::new();
        let mut pts = Vec::new();
        for seg in &contour.segments {
            let (t0, _) = seg.domain();
            pts.push(seg.eval(t0));
        }
        for &p in &pts {
            let p3 = origin + u * p.u + v * p.v;
            bverts.push(ctx.add_vertex(p3));
            tverts.push(ctx.add_vertex(p3 + w * height));
        }
        for (si, seg) in contour.segments.iter().enumerate() {
            segs.push(SegRec {
                contour: ci,
                seg_index: si,
                seg: seg.clone(),
                bottom_edge: None,
                top_edge: None,
            });
        }
        bottom_verts.push(bverts);
        top_verts.push(tverts);
    }

    // Edges.
    for rec in &mut segs {
        let contour = &path.contours[rec.contour];
        let (t0, t1) = rec.seg.domain();
        let n = contour.segments.len();
        let i = rec.seg_index;
        let (v0b, v1b) = (
            bottom_verts[rec.contour][i],
            bottom_verts[rec.contour][(i + 1) % n],
        );
        let (v0t, v1t) = (
            top_verts[rec.contour][i],
            top_verts[rec.contour][(i + 1) % n],
        );

        let c3_top = ctx.add_curve3(map_curve_to_3d(&rec.seg, origin, u, v, w, height));
        let bottom_edge =
            if let Some((c3, rt0, rt1)) = reversed_bottom_curve(&rec.seg, origin, u, v, w) {
                // The bottom cap's chart is the mirror image of the profile, and
                // `Curve2::Arc` / `Curve2::Ellipse` cannot express a reversed
                // parameter, so the bottom edge's own parameter is reversed instead:
                // s = -t, the conic about -w, running v1b -> v0b. Its mirrored cap
                // pcurve is then an ordinary arc or ellipse (`mirror_v`) at the same
                // parameter.
                let c3 = ctx.add_curve3(c3);
                ctx.add_edge(c3, v1b, v0b, rt0, rt1, EdgeClass::Feature)
            } else {
                let c3 = ctx.add_curve3(map_curve_to_3d(&rec.seg, origin, u, v, w, 0.0));
                ctx.add_edge(c3, v0b, v1b, t0, t1, EdgeClass::Feature)
            };
        let top_edge = ctx.add_edge(c3_top, v0t, v1t, t0, t1, EdgeClass::Feature);
        rec.bottom_edge = Some(bottom_edge);
        rec.top_edge = Some(top_edge);
        let _ = rec.seg;
    }

    // Vertical edges, one per contour vertex, shared by the two adjacent
    // lateral faces.
    let mut vertical_edges: Vec<Vec<crate::brep::EdgeId>> = Vec::new();
    for (ci, contour) in path.contours.iter().enumerate() {
        let n = contour.segments.len();
        let mut list = Vec::new();
        for i in 0..n {
            let p = contour.segments[i].eval(contour.segments[i].domain().0);
            let p3 = origin + u * p.u + v * p.v;
            let c3 = ctx.add_curve3(Curve3::line(p3, p3 + w * height));
            let class = profile_vertex_class(&contour.segments, i);
            list.push(ctx.add_edge(c3, bottom_verts[ci][i], top_verts[ci][i], 0.0, 1.0, class));
        }
        vertical_edges.push(list);
    }

    // Coedges and pcurves.
    let mut top_loop_coedges: Vec<Vec<crate::brep::CoEdgeId>> =
        Vec::with_capacity(path.contours.len());
    let mut bottom_loop_coedges: Vec<Vec<crate::brep::CoEdgeId>> =
        Vec::with_capacity(path.contours.len());
    let mut lateral_loops: Vec<(usize, usize, LoopId)> = Vec::new();

    for ci in 0..path.contours.len() {
        let n = path.contours[ci].segments.len();
        // Top cap: authored order, Forward; pcurve is the profile itself.
        let mut top_cs = Vec::new();
        for rec_idx in segs
            .iter()
            .enumerate()
            .filter(|(_, r)| r.contour == ci)
            .map(|(i, _)| i)
        {
            let rec = &segs[rec_idx];
            let pc = ctx.add_curve2(rec.seg.clone());
            top_cs.push(ctx.add_coedge(rec.top_edge.unwrap(), Orientation::Forward, pc));
        }
        top_loop_coedges.push(top_cs);

        // Bottom cap: reversed order, Reverse; pcurve is the profile mirrored.
        // An arc's bottom edge is stored with a reversed parameter (see the
        // edge construction), so its cap coedge is Forward.
        let mut bottom_cs = Vec::new();
        let start = segs.iter().position(|r| r.contour == ci).unwrap_or(0);
        for k in (0..n).rev() {
            let rec = &segs[start + k];
            let pc = ctx.add_curve2(mirror_v(&rec.seg));
            let orientation = if is_conic(&rec.seg) {
                Orientation::Forward
            } else {
                Orientation::Reverse
            };
            bottom_cs.push(ctx.add_coedge(rec.bottom_edge.unwrap(), orientation, pc));
        }
        bottom_loop_coedges.push(bottom_cs);

        // Lateral faces: one per profile segment.
        for k in 0..n {
            let idx = start + k;
            let rec = &segs[idx];
            let (s0, s1) = rec.seg.domain();
            let h = height;
            // A lateral pcurve is evaluated at the edge's own parameter `t`,
            // and the surface's natural u is the profile parameter, so the
            // bottom/top pcurves are the line u = t (the line (0,.)..(1,.)
            // evaluated at t), whatever the profile's domain.
            let bottom_edge = rec.bottom_edge.unwrap();
            let top_edge = rec.top_edge.unwrap();
            let v_end = vertical_edges[ci][(k + 1) % n];
            let v_start = vertical_edges[ci][k];

            // The reversed bottom arc edge has parameter s = -t.
            let (bottom_pc_end, bottom_orientation) = if is_conic(&rec.seg) {
                (-1.0, Orientation::Reverse)
            } else {
                (1.0, Orientation::Forward)
            };
            let pc_bottom = ctx.add_curve2(Curve2::line(
                Point2::new(0.0, 0.0),
                Point2::new(bottom_pc_end, 0.0),
            ));
            let pc_top = ctx.add_curve2(Curve2::line(Point2::new(0.0, h), Point2::new(1.0, h)));
            let pc_vert_end =
                ctx.add_curve2(Curve2::line(Point2::new(s1, 0.0), Point2::new(s1, h)));
            let pc_vert_start =
                ctx.add_curve2(Curve2::line(Point2::new(s0, 0.0), Point2::new(s0, h)));

            let cb = ctx.add_coedge(bottom_edge, bottom_orientation, pc_bottom);
            let ce = ctx.add_coedge(v_end, Orientation::Forward, pc_vert_end);
            let ct = ctx.add_coedge(top_edge, Orientation::Reverse, pc_top);
            let cs = ctx.add_coedge(v_start, Orientation::Reverse, pc_vert_start);
            let lid = ctx.add_loop(vec![cb, ce, ct, cs], true);
            lateral_loops.push((ci, k, lid));
        }
    }

    // Assemble faces.
    let mut top_loops: Vec<LoopId> = Vec::new();
    for (ci, cs) in top_loop_coedges.iter().enumerate() {
        top_loops.push(ctx.add_loop(cs.clone(), ci == outer_index));
    }
    let mut bottom_loops: Vec<LoopId> = Vec::new();
    for (ci, cs) in bottom_loop_coedges.iter().enumerate() {
        bottom_loops.push(ctx.add_loop(cs.clone(), ci == outer_index));
    }

    let top_outer = top_loops[outer_index];
    let top_inners: Vec<LoopId> = top_loops
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != outer_index)
        .map(|(_, l)| *l)
        .collect();
    let top_face = ctx.add_face(top_plane, top_outer, top_inners, FaceSense::Aligned, prov);

    let bottom_outer = bottom_loops[outer_index];
    let bottom_inners: Vec<LoopId> = bottom_loops
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != outer_index)
        .map(|(_, l)| *l)
        .collect();
    let bottom_face = ctx.add_face(
        bottom_plane,
        bottom_outer,
        bottom_inners,
        FaceSense::Aligned,
        prov,
    );

    let mut faces: Vec<FaceId> = vec![top_face, bottom_face];
    for (ci, k, lid) in lateral_loops {
        let seg = path.contours[ci].segments[k].clone();
        let profile = Profile2::from_curve2(&seg).ok_or_else(|| {
            crate::error::JefScadError::InvalidInput(
                "extrusion profile contains a non-authored curve".into(),
            )
        })?;
        let surf = ctx.add_surface(Surface::Extrusion(Extrusion {
            profile,
            origin,
            u_dir: u,
            v_dir: v,
            dir: w,
            height,
        }));
        // The wall's normal is `profile.dt x dir`. For an arc swept backwards
        // (a hole's circle, drawn clockwise) `dt` is opposite to the direction
        // of travel, so the surface normal points into the material.
        let sense = match profile {
            Profile2::Arc(a) if a.t1 < a.t0 => FaceSense::AntiAligned,
            Profile2::Ellipse(e) if e.t1 < e.t0 => FaceSense::AntiAligned,
            _ => FaceSense::Aligned,
        };
        faces.push(ctx.add_face(surf, lid, Vec::new(), sense, prov));
    }

    // Remove loops that are referenced by a face; the rest are the cap loops
    // already incorporated above. Nothing else to do: every loop is in a face.

    let solid = crate::brep::add_single_solid(ctx, faces, source_csg_id);
    let _ = (nesting, bottom_face);
    Ok(solid)
}

/// A circular or elliptical arc: the segments whose bottom edge carries the
/// reversed parameter.
fn is_conic(seg: &Curve2) -> bool {
    matches!(seg, Curve2::Arc(_) | Curve2::Ellipse(_))
}

/// The bottom edge's curve for a conic profile segment, and its parameter range:
/// `s = -t`, about `-w`, so that the mirrored cap pcurve is an ordinary conic.
fn reversed_bottom_curve(
    seg: &Curve2,
    origin: Point3,
    u: Point3,
    v: Point3,
    w: Point3,
) -> Option<(Curve3, f64, f64)> {
    match seg {
        Curve2::Arc(a) => Some((
            Curve3::Arc(Arc3 {
                center: origin + u * a.center.u + v * a.center.v,
                ref_dir: u,
                axis: -w,
                radius: a.radius,
                t0: -a.t1,
                t1: -a.t0,
            }),
            -a.t1,
            -a.t0,
        )),
        Curve2::Ellipse(e) => {
            let (ex, _) = e.axes();
            Some((
                Curve3::Ssi(SsiCurve3 {
                    kind: SsiKind::Ellipse(Ellipse3 {
                        center: origin + u * e.center.u + v * e.center.v,
                        normal: -w,
                        ref_dir: u * ex.u + v * ex.v,
                        a: e.rx,
                        b: e.ry,
                    }),
                    t0: -e.t1,
                    t1: -e.t0,
                }),
                -e.t1,
                -e.t0,
            ))
        }
        _ => None,
    }
}

fn map_curve_to_3d(
    curve: &Curve2,
    origin: Point3,
    u: Point3,
    v: Point3,
    w: Point3,
    height: f64,
) -> Curve3 {
    let lift = |p: Point2| origin + u * p.u + v * p.v + w * height;
    match curve.clone() {
        Curve2::Line(l) => Curve3::line(lift(l.p0), lift(l.p1)),
        Curve2::Arc(a) => {
            let center = lift(a.center);
            Curve3::Arc(Arc3 {
                center,
                ref_dir: u,
                axis: w,
                radius: a.radius,
                t0: a.t0,
                t1: a.t1,
            })
        }
        Curve2::Ellipse(e) => {
            let (ex, _) = e.axes();
            Curve3::Ssi(SsiCurve3 {
                kind: SsiKind::Ellipse(Ellipse3 {
                    center: lift(e.center),
                    normal: w,
                    ref_dir: u * ex.u + v * ex.v,
                    a: e.rx,
                    b: e.ry,
                }),
                t0: e.t0,
                t1: e.t1,
            })
        }
        Curve2::Quad(q) => Curve3::Quad(QuadBezier3 {
            p0: lift(q.p0),
            p1: lift(q.p1),
            p2: lift(q.p2),
        }),
        Curve2::Cubic(c) => Curve3::Cubic(CubicBezier3 {
            p0: lift(c.p0),
            p1: lift(c.p1),
            p2: lift(c.p2),
            p3: lift(c.p3),
        }),
        Curve2::Ssi(s) => Curve3::Ssi(s.curve),
        Curve2::Numeric(n) => Curve3::Numeric(n.curve.clone()),
    }
}

fn mirror_v(curve: &Curve2) -> Curve2 {
    let m = |p: Point2| Point2::new(p.u, -p.v);
    match curve.clone() {
        Curve2::Line(l) => Curve2::line(m(l.p0), m(l.p1)),
        Curve2::Arc(a) => Curve2::Arc(crate::geom::Arc2 {
            center: m(a.center),
            radius: a.radius,
            t0: -a.t1,
            t1: -a.t0,
        }),
        Curve2::Ellipse(e) => Curve2::Ellipse(crate::geom::Ellipse2 {
            center: m(e.center),
            rx: e.rx,
            ry: e.ry,
            rot: -e.rot,
            t0: -e.t1,
            t1: -e.t0,
        }),
        Curve2::Quad(q) => Curve2::Quad(crate::geom::QuadBezier2 {
            p0: m(q.p0),
            p1: m(q.p1),
            p2: m(q.p2),
        }),
        Curve2::Cubic(c) => Curve2::Cubic(crate::geom::CubicBezier2 {
            p0: m(c.p0),
            p1: m(c.p1),
            p2: m(c.p2),
            p3: m(c.p3),
        }),
        Curve2::Ssi(s) => Curve2::Ssi(s),
        Curve2::Numeric(n) => Curve2::Numeric(n.clone()),
    }
}

pub fn build_pyramid(
    ctx: &mut Context,
    path: &PathData,
    height: f64,
    xform: Mat4,
) -> Result<SolidSetId> {
    if !(height > 0.0) {
        return invalid("pyramid height must be positive");
    }
    let outer_index = path.single_outer()?;
    let contour = &path.contours[outer_index];
    let n = contour.segments.len();
    if n < 3 {
        return invalid("pyramid base must have at least 3 sides");
    }
    let (u, v, w, _su, _sv, sw) = orthogonal_frame(&xform)?;
    let h = height * sw;
    let origin = xform.transform_point(Point3::new(0.0, 0.0, 0.0));

    // Base vertices.
    let mut base_verts: Vec<VertexId> = Vec::with_capacity(n);
    for seg in &contour.segments {
        let (t0, _) = seg.domain();
        let p = seg.eval(t0);
        let p3 = origin + u * p.u + v * p.v;
        base_verts.push(ctx.add_vertex(p3));
    }

    // Apex vertex at the average of base vertices plus height.
    let mut avg = Point3::new(0.0, 0.0, 0.0);
    for &vid in &base_verts {
        avg += ctx.vertex(vid).point;
    }
    avg = avg * (1.0 / n as f64);
    let apex = ctx.add_vertex(avg + w * h);

    // Bottom face with all base edges.
    let bottom_plane = ctx.add_surface(Surface::plane(origin, u, -v));
    let prov = Provenance {
        source_csg_id: 0,
        geom_id: 0,
    };
    let mut bottom_cs: Vec<crate::brep::CoEdgeId> = Vec::with_capacity(n);
    let mut base_edges: Vec<crate::brep::EdgeId> = Vec::with_capacity(n);
    for (i, seg) in contour.segments.iter().enumerate() {
        let v0 = base_verts[i];
        let v1 = base_verts[(i + 1) % n];
        let c3 = ctx.add_curve3(map_curve_to_3d(seg, origin, u, v, w, 0.0));
        let edge = ctx.add_edge(c3, v0, v1, 0.0, 1.0, EdgeClass::Feature);
        base_edges.push(edge);
    }
    for i in (0..n).rev() {
        let seg = &contour.segments[i];
        let pc = ctx.add_curve2(mirror_v(seg));
        bottom_cs.push(ctx.add_coedge(base_edges[i], Orientation::Reverse, pc));
    }
    let bottom_loop = ctx.add_loop(bottom_cs, true);
    let bottom_face = ctx.add_face(
        bottom_plane,
        bottom_loop,
        Vec::new(),
        FaceSense::Aligned,
        prov,
    );

    // Seam edges from each base vertex to the apex (shared by two lateral faces).
    let mut seam_edges: Vec<crate::brep::EdgeId> = Vec::with_capacity(n);
    for &vid in &base_verts {
        let c3 = ctx.add_curve3(Curve3::line(ctx.vertex(vid).point, ctx.vertex(apex).point));
        seam_edges.push(ctx.add_edge(c3, vid, apex, 0.0, 1.0, EdgeClass::Feature));
    }

    // Lateral faces: each triangle reuses one base edge and two seam edges.
    let mut faces = vec![bottom_face];
    for i in 0..n {
        let v0 = base_verts[i];
        let v1 = base_verts[(i + 1) % n];
        let e_base = base_edges[i];
        let e_s0 = seam_edges[i];
        let e_s1 = seam_edges[(i + 1) % n];

        let p0 = ctx.vertex(v0).point;
        let p1 = ctx.vertex(v1).point;
        let pa = ctx.vertex(apex).point;
        let n_dir = (p1 - p0).cross(pa - p0).normalize().unwrap_or(w);
        let u_dir = (p1 - p0).normalize().unwrap_or(u);
        let v_dir = n_dir.cross(u_dir);
        let plane = ctx.add_surface(Surface::plane(p0, u_dir, v_dir));

        let pc_base = ctx.add_curve2(Curve2::line(
            Point2::new(0.0, 0.0),
            Point2::new((p1 - p0).length(), 0.0),
        ));
        let pc_s1 = ctx.add_curve2(Curve2::line(
            Point2::new((p1 - p0).length(), 0.0),
            Point2::new((pa - p0).dot(u_dir), (pa - p0).dot(v_dir)),
        ));
        let pc_s0 = ctx.add_curve2(Curve2::line(
            Point2::new(0.0, 0.0),
            Point2::new((pa - p0).dot(u_dir), (pa - p0).dot(v_dir)),
        ));

        let c_base = ctx.add_coedge(e_base, Orientation::Forward, pc_base);
        let c_s1 = ctx.add_coedge(e_s1, Orientation::Forward, pc_s1);
        let c_s0 = ctx.add_coedge(e_s0, Orientation::Reverse, pc_s0);
        let lid = ctx.add_loop(vec![c_base, c_s1, c_s0], true);
        faces.push(ctx.add_face(plane, lid, Vec::new(), FaceSense::Aligned, prov));
    }

    let shell = ctx.add_shell(faces, true);
    let solid = ctx.add_solid(shell, Vec::new());
    let set = ctx.add_solid_set(vec![solid], 1);
    Ok(set)
}

/// Build a right circular cylinder on `Surface::Cylinder`.
///
/// Two lateral half-faces (`u in [0,pi]` and `[pi,2pi]`) share the two seam
/// lines; the planar caps reuse the same half-arc edges. 4 faces, 6 edges.
pub fn build_cylinder_exact(
    ctx: &mut Context,
    radius: f64,
    height: f64,
    xform: Mat4,
) -> Result<SolidSetId> {
    if !(radius > 0.0 && height > 0.0) {
        return invalid("cylinder radius and height must be positive");
    }
    let Some((u, v, w, sxy, sz)) = similar_frame(&xform) else {
        // A scale that is not the same along both profile axes: the cylinder is the
        // extrusion of an ellipse.
        let circle = crate::path::PathData::new()
            .start_contour(radius, 0.0)?
            .arc_to(0.0, 0.0, radius, 0.0, std::f64::consts::PI)?
            .arc_to(
                0.0,
                0.0,
                radius,
                std::f64::consts::PI,
                std::f64::consts::TAU,
            )?
            .close()?
            .finish()?;
        return build_extrusion_affine(ctx, &circle, height, xform);
    };
    let r = radius * sxy;
    let h = height * sz;
    let origin = xform.transform_point(Point3::ZERO);
    let prov = Provenance {
        source_csg_id: 0,
        geom_id: 0,
    };

    let lateral_surface = ctx.add_surface(Surface::Cylinder(Cylinder {
        p0: origin,
        axis: w,
        ref_dir: u,
        radius: r,
    }));
    let top_plane = ctx.add_surface(Surface::plane(origin + w * h, u, v));
    // The bottom plane's normal is +w; the face sense is AntiAligned so the
    // solid's outward normal is -w and the cap pcurves can use positive angles.
    let bottom_plane = ctx.add_surface(Surface::plane(origin, u, v));

    let b0 = ctx.add_vertex(origin + u * r);
    let bpi = ctx.add_vertex(origin - u * r);
    let t0 = ctx.add_vertex(origin + w * h + u * r);
    let tpi = ctx.add_vertex(origin + w * h - u * r);

    let pi = std::f64::consts::PI;
    let tau = std::f64::consts::TAU;
    let c_ba = ctx.add_curve3(Curve3::Arc(Arc3 {
        center: origin,
        ref_dir: u,
        axis: w,
        radius: r,
        t0: 0.0,
        t1: pi,
    }));
    let c_bb = ctx.add_curve3(Curve3::Arc(Arc3 {
        center: origin,
        ref_dir: u,
        axis: w,
        radius: r,
        t0: pi,
        t1: tau,
    }));
    let c_ta = ctx.add_curve3(Curve3::Arc(Arc3 {
        center: origin + w * h,
        ref_dir: u,
        axis: w,
        radius: r,
        t0: 0.0,
        t1: pi,
    }));
    let c_tb = ctx.add_curve3(Curve3::Arc(Arc3 {
        center: origin + w * h,
        ref_dir: u,
        axis: w,
        radius: r,
        t0: pi,
        t1: tau,
    }));
    let c_s0 = ctx.add_curve3(Curve3::line(origin + u * r, origin + w * h + u * r));
    let c_spi = ctx.add_curve3(Curve3::line(origin - u * r, origin + w * h - u * r));

    let e_ba = ctx.add_edge(c_ba, b0, bpi, 0.0, pi, EdgeClass::Feature);
    let e_bb = ctx.add_edge(c_bb, bpi, b0, pi, tau, EdgeClass::Feature);
    let e_ta = ctx.add_edge(c_ta, t0, tpi, 0.0, pi, EdgeClass::Feature);
    let e_tb = ctx.add_edge(c_tb, tpi, t0, pi, tau, EdgeClass::Feature);
    let e_s0 = ctx.add_edge(c_s0, b0, t0, 0.0, 1.0, EdgeClass::Smooth);
    let e_spi = ctx.add_edge(c_spi, bpi, tpi, 0.0, 1.0, EdgeClass::Smooth);

    // Lateral pcurves are straight lines in (u,v). Arc edges are parameterized
    // by their angle, so the line direction is one unit of u per unit of t.
    let p_u_a = ctx.add_curve2(Curve2::line(Point2::new(0.0, 0.0), Point2::new(1.0, 0.0)));
    let p_u_b = ctx.add_curve2(Curve2::line(Point2::new(0.0, 0.0), Point2::new(1.0, 0.0)));
    let p_u_top_a = ctx.add_curve2(Curve2::line(Point2::new(0.0, h), Point2::new(1.0, h)));
    let p_u_top_b = ctx.add_curve2(Curve2::line(Point2::new(0.0, h), Point2::new(1.0, h)));
    let p_s0_lo = ctx.add_curve2(Curve2::line(Point2::new(0.0, 0.0), Point2::new(0.0, h)));
    let p_s0_hi = ctx.add_curve2(Curve2::line(
        Point2::new(2.0 * pi, 0.0),
        Point2::new(2.0 * pi, h),
    ));
    let p_sp_lo = ctx.add_curve2(Curve2::line(Point2::new(pi, 0.0), Point2::new(pi, h)));

    let loop_a_0 = ctx.add_coedge(e_ba, Orientation::Forward, p_u_a);
    let loop_a_1 = ctx.add_coedge(e_spi, Orientation::Forward, p_sp_lo);
    let loop_a_2 = ctx.add_coedge(e_ta, Orientation::Reverse, p_u_top_a);
    let loop_a_3 = ctx.add_coedge(e_s0, Orientation::Reverse, p_s0_lo);
    let loop_a = ctx.add_loop(vec![loop_a_0, loop_a_1, loop_a_2, loop_a_3], true);
    let face_a = ctx.add_face(
        lateral_surface,
        loop_a,
        Vec::new(),
        FaceSense::Aligned,
        prov,
    );

    let loop_b_0 = ctx.add_coedge(e_bb, Orientation::Forward, p_u_b);
    let loop_b_1 = ctx.add_coedge(e_s0, Orientation::Forward, p_s0_hi);
    let loop_b_2 = ctx.add_coedge(e_tb, Orientation::Reverse, p_u_top_b);
    let loop_b_3 = ctx.add_coedge(e_spi, Orientation::Reverse, p_sp_lo);
    let loop_b = ctx.add_loop(vec![loop_b_0, loop_b_1, loop_b_2, loop_b_3], true);
    let face_b = ctx.add_face(
        lateral_surface,
        loop_b,
        Vec::new(),
        FaceSense::Aligned,
        prov,
    );

    // Bottom cap: clockwise in the plane's +z frame, hence AntiAligned.
    let bottom_pc_a = ctx.add_curve2(Curve2::Arc(crate::geom::Arc2 {
        center: Point2::new(0.0, 0.0),
        radius: r,
        t0: 0.0,
        t1: pi,
    }));
    let bottom_pc_b = ctx.add_curve2(Curve2::Arc(crate::geom::Arc2 {
        center: Point2::new(0.0, 0.0),
        radius: r,
        t0: pi,
        t1: tau,
    }));
    let bottom_loop_c0 = ctx.add_coedge(e_bb, Orientation::Reverse, bottom_pc_b);
    let bottom_loop_c1 = ctx.add_coedge(e_ba, Orientation::Reverse, bottom_pc_a);
    let bottom_loop = ctx.add_loop(vec![bottom_loop_c0, bottom_loop_c1], true);
    let bottom_face = ctx.add_face(
        bottom_plane,
        bottom_loop,
        Vec::new(),
        FaceSense::AntiAligned,
        prov,
    );

    let top_pc_a = ctx.add_curve2(Curve2::Arc(crate::geom::Arc2 {
        center: Point2::new(0.0, 0.0),
        radius: r,
        t0: 0.0,
        t1: pi,
    }));
    let top_pc_b = ctx.add_curve2(Curve2::Arc(crate::geom::Arc2 {
        center: Point2::new(0.0, 0.0),
        radius: r,
        t0: pi,
        t1: tau,
    }));
    let top_loop_c0 = ctx.add_coedge(e_ta, Orientation::Forward, top_pc_a);
    let top_loop_c1 = ctx.add_coedge(e_tb, Orientation::Forward, top_pc_b);
    let top_loop = ctx.add_loop(vec![top_loop_c0, top_loop_c1], true);
    let top_face = ctx.add_face(top_plane, top_loop, Vec::new(), FaceSense::Aligned, prov);

    Ok(add_single_solid(
        ctx,
        vec![face_a, face_b, bottom_face, top_face],
        0,
    ))
}

/// Build a right circular cone on `Surface::Cone`.
///
/// The Python cone has its base at `z = 0` and apex at `z = height`, while
/// `Cone::axis` points apex -> base. Two lateral half-faces share the seam
/// lines; the base cap reuses the half-arc edges. 3 faces, 4 edges.
pub fn build_cone_exact(
    ctx: &mut Context,
    radius: f64,
    height: f64,
    xform: Mat4,
) -> Result<SolidSetId> {
    if !(radius > 0.0 && height > 0.0) {
        return invalid("cone radius and height must be positive");
    }
    if similar_frame(&xform).is_none() {
        // Any other affine map makes an elliptic cone (gap 4 run 2): built at the identity,
        // turned about its axis so the base ellipse's principal axes are the images of its
        // frame (spec/geometry.md 3.8), then mapped.
        let turn = Mat4::rotation_z(crate::nurbs::principal_turn(linear_part(&xform)));
        if let Some(set) = build_mapped(ctx, &xform, |ctx| {
            build_cone_exact(ctx, radius, height, turn)
        })? {
            return Ok(set);
        }
    }
    let Some((u, v, w, sxy, sz)) = similar_frame(&xform) else {
        return unsupported(
            "non-uniform scale of a cone in its base plane makes an elliptic cone, which is \
             not supported (a scale along the axis, or the same in x and y, is)",
        );
    };
    let r = radius * sxy;
    let h = height * sz;
    let origin = xform.transform_point(Point3::ZERO);
    let apex = origin + w * h;
    let axis = -w;
    let prov = Provenance {
        source_csg_id: 0,
        geom_id: 0,
    };

    let lateral_surface = ctx.add_surface(Surface::Cone(Cone {
        apex,
        axis,
        ref_dir: u,
        half_angle: (r / h).atan(),
    }));
    // Base frame: u = radial x, v = -radial y; normal is -w (outward).
    let base_plane = ctx.add_surface(Surface::plane(origin, u, -v));

    let b0 = ctx.add_vertex(origin + u * r);
    let bpi = ctx.add_vertex(origin - u * r);
    let a = ctx.add_vertex(apex);

    let pi = std::f64::consts::PI;
    let tau = std::f64::consts::TAU;
    let c_ba = ctx.add_curve3(Curve3::Arc(Arc3 {
        center: origin,
        ref_dir: u,
        axis: -w,
        radius: r,
        t0: 0.0,
        t1: pi,
    }));
    let c_bb = ctx.add_curve3(Curve3::Arc(Arc3 {
        center: origin,
        ref_dir: u,
        axis: -w,
        radius: r,
        t0: pi,
        t1: tau,
    }));
    let c_s0 = ctx.add_curve3(Curve3::line(origin + u * r, apex));
    let c_spi = ctx.add_curve3(Curve3::line(origin - u * r, apex));

    let e_ba = ctx.add_edge(c_ba, b0, bpi, 0.0, pi, EdgeClass::Feature);
    let e_bb = ctx.add_edge(c_bb, bpi, b0, pi, tau, EdgeClass::Feature);
    let e_s0 = ctx.add_edge(c_s0, b0, a, 0.0, 1.0, EdgeClass::Smooth);
    let e_spi = ctx.add_edge(c_spi, bpi, a, 0.0, 1.0, EdgeClass::Smooth);

    let p_base_a = ctx.add_curve2(Curve2::line(Point2::new(0.0, h), Point2::new(1.0, h)));
    let p_base_b = ctx.add_curve2(Curve2::line(Point2::new(0.0, h), Point2::new(1.0, h)));
    let p_s0 = ctx.add_curve2(Curve2::line(Point2::new(0.0, h), Point2::new(0.0, 0.0)));
    let p_spi = ctx.add_curve2(Curve2::line(Point2::new(pi, h), Point2::new(pi, 0.0)));
    let p_s2 = ctx.add_curve2(Curve2::line(
        Point2::new(2.0 * pi, h),
        Point2::new(2.0 * pi, 0.0),
    ));

    let loop_a_c0 = ctx.add_coedge(e_s0, Orientation::Forward, p_s0);
    let loop_a_c1 = ctx.add_coedge(e_spi, Orientation::Reverse, p_spi);
    let loop_a_c2 = ctx.add_coedge(e_ba, Orientation::Reverse, p_base_a);
    let loop_a = ctx.add_loop(vec![loop_a_c0, loop_a_c1, loop_a_c2], true);
    let face_a = ctx.add_face(
        lateral_surface,
        loop_a,
        Vec::new(),
        FaceSense::Aligned,
        prov,
    );

    let loop_b_c0 = ctx.add_coedge(e_spi, Orientation::Forward, p_spi);
    let loop_b_c1 = ctx.add_coedge(e_s0, Orientation::Reverse, p_s2);
    let loop_b_c2 = ctx.add_coedge(e_bb, Orientation::Reverse, p_base_b);
    let loop_b = ctx.add_loop(vec![loop_b_c0, loop_b_c1, loop_b_c2], true);
    let face_b = ctx.add_face(
        lateral_surface,
        loop_b,
        Vec::new(),
        FaceSense::Aligned,
        prov,
    );

    let cap_pc_a = ctx.add_curve2(Curve2::Arc(crate::geom::Arc2 {
        center: Point2::new(0.0, 0.0),
        radius: r,
        t0: 0.0,
        t1: pi,
    }));
    let cap_pc_b = ctx.add_curve2(Curve2::Arc(crate::geom::Arc2 {
        center: Point2::new(0.0, 0.0),
        radius: r,
        t0: pi,
        t1: tau,
    }));
    let cap_loop_c0 = ctx.add_coedge(e_ba, Orientation::Forward, cap_pc_a);
    let cap_loop_c1 = ctx.add_coedge(e_bb, Orientation::Forward, cap_pc_b);
    let cap_loop = ctx.add_loop(vec![cap_loop_c0, cap_loop_c1], true);
    let cap_face = ctx.add_face(base_plane, cap_loop, Vec::new(), FaceSense::Aligned, prov);

    Ok(add_single_solid(ctx, vec![face_a, face_b, cap_face], 0))
}

/// Build a sphere as four quarter-sphere faces on `Surface::Sphere`.
///
/// Each hemisphere is split at `u = 0` and `u = pi`. This is the
/// arrangement-friendly form: a horizontal latitude cut and a plane section
/// no longer wrap the seam in the same face, and the meridian seams are
/// distinct edges. Pole edges remain degenerate (constant 3D curve, full-half-u
/// pcurve) and are used twice in their face loop, so the two-coedge invariant
/// holds and the pole stays one vertex. The boolean arrangement skips a
/// degenerate self-loop edge, leaving a valid uv cycle.
pub fn build_sphere_exact(ctx: &mut Context, radius: f64, xform: Mat4) -> Result<SolidSetId> {
    if !(radius > 0.0) {
        return invalid("sphere radius must be positive");
    }
    // Built in the frame that `xform` takes to the ellipsoid's principal axes: its
    // poles are then the ends of a principal axis, where a reader's projection onto the
    // B-spline form is well conditioned (spec/geometry.md 3.8).
    let lin = [
        xform.transform_vector(Point3::new(1.0, 0.0, 0.0)),
        xform.transform_vector(Point3::new(0.0, 1.0, 0.0)),
        xform.transform_vector(Point3::new(0.0, 0.0, 1.0)),
    ];
    let mut frame = Mat4::identity();
    if let Some(r) = crate::nurbs::principal_rotation(lin) {
        for (j, c) in r.iter().enumerate() {
            frame.0[4 * j] = c.x;
            frame.0[4 * j + 1] = c.y;
            frame.0[4 * j + 2] = c.z;
        }
    }
    if let Some(set) = build_mapped(ctx, &xform, |ctx| build_sphere_exact(ctx, radius, frame))? {
        // an ellipsoid: the rational NURBS surface (spec/geometry.md 3.8)
        return Ok(set);
    }
    let (u, _v, w, s) = uniform_frame(&xform)?;
    let r = radius * s;
    let center = xform.transform_point(Point3::ZERO);
    let prov = Provenance {
        source_csg_id: 0,
        geom_id: 0,
    };
    let sphere_surface = ctx.add_surface(Surface::Sphere(Sphere {
        center,
        axis: w,
        ref_dir: u,
        radius: r,
    }));

    let e0 = ctx.add_vertex(center + u * r);
    let epi = ctx.add_vertex(center - u * r);
    let np = ctx.add_vertex(center + w * r);
    let sp = ctx.add_vertex(center - w * r);

    let pi = std::f64::consts::PI;
    let tau = std::f64::consts::TAU;
    let half_pi = std::f64::consts::FRAC_PI_2;
    let meridian_axis = u.cross(w);

    let c_eq_a = ctx.add_curve3(Curve3::Arc(Arc3 {
        center,
        ref_dir: u,
        axis: w,
        radius: r,
        t0: 0.0,
        t1: pi,
    }));
    let c_eq_b = ctx.add_curve3(Curve3::Arc(Arc3 {
        center,
        ref_dir: u,
        axis: w,
        radius: r,
        t0: pi,
        t1: tau,
    }));
    let c_mer_n0 = ctx.add_curve3(Curve3::Arc(Arc3 {
        center,
        ref_dir: u,
        axis: meridian_axis,
        radius: r,
        t0: 0.0,
        t1: half_pi,
    }));
    let c_mer_npi = ctx.add_curve3(Curve3::Arc(Arc3 {
        center,
        ref_dir: -u,
        axis: -meridian_axis,
        radius: r,
        t0: 0.0,
        t1: half_pi,
    }));
    let c_mer_s0 = ctx.add_curve3(Curve3::Arc(Arc3 {
        center,
        ref_dir: u,
        axis: meridian_axis,
        radius: r,
        t0: 0.0,
        t1: -half_pi,
    }));
    let c_mer_spi = ctx.add_curve3(Curve3::Arc(Arc3 {
        center,
        ref_dir: -u,
        axis: -meridian_axis,
        radius: r,
        t0: 0.0,
        t1: -half_pi,
    }));
    let c_pole_n0 = ctx.add_curve3(Curve3::line(center + w * r, center + w * r));
    let c_pole_n1 = ctx.add_curve3(Curve3::line(center + w * r, center + w * r));
    let c_pole_s0 = ctx.add_curve3(Curve3::line(center - w * r, center - w * r));
    let c_pole_s1 = ctx.add_curve3(Curve3::line(center - w * r, center - w * r));

    let e_eq_a = ctx.add_edge(c_eq_a, e0, epi, 0.0, pi, EdgeClass::Smooth);
    let e_eq_b = ctx.add_edge(c_eq_b, epi, e0, pi, tau, EdgeClass::Smooth);
    let e_mer_n0 = ctx.add_edge(c_mer_n0, e0, np, 0.0, half_pi, EdgeClass::Smooth);
    let e_mer_npi = ctx.add_edge(c_mer_npi, epi, np, 0.0, half_pi, EdgeClass::Smooth);
    let e_mer_s0 = ctx.add_edge(c_mer_s0, e0, sp, 0.0, -half_pi, EdgeClass::Smooth);
    let e_mer_spi = ctx.add_edge(c_mer_spi, epi, sp, 0.0, -half_pi, EdgeClass::Smooth);
    let e_pole_n0 = ctx.add_edge(c_pole_n0, np, np, 0.0, 1.0, EdgeClass::Smooth);
    let e_pole_n1 = ctx.add_edge(c_pole_n1, np, np, 0.0, 1.0, EdgeClass::Smooth);
    let e_pole_s0 = ctx.add_edge(c_pole_s0, sp, sp, 0.0, 1.0, EdgeClass::Smooth);
    let e_pole_s1 = ctx.add_edge(c_pole_s1, sp, sp, 0.0, 1.0, EdgeClass::Smooth);

    let p_eq = ctx.add_curve2(Curve2::line(Point2::new(0.0, 0.0), Point2::new(1.0, 0.0)));
    let p_u0 = ctx.add_curve2(Curve2::line(Point2::new(0.0, 0.0), Point2::new(0.0, 1.0)));
    let p_upi = ctx.add_curve2(Curve2::line(Point2::new(pi, 0.0), Point2::new(pi, 1.0)));
    let p_u2pi = ctx.add_curve2(Curve2::line(Point2::new(tau, 0.0), Point2::new(tau, 1.0)));
    let p_pole_n0 = ctx.add_curve2(Curve2::line(
        Point2::new(pi, half_pi),
        Point2::new(0.0, half_pi),
    ));
    let p_pole_n1 = ctx.add_curve2(Curve2::line(
        Point2::new(tau, half_pi),
        Point2::new(pi, half_pi),
    ));
    let p_pole_s0 = ctx.add_curve2(Curve2::line(
        Point2::new(0.0, -half_pi),
        Point2::new(pi, -half_pi),
    ));
    let p_pole_s1 = ctx.add_curve2(Curve2::line(
        Point2::new(pi, -half_pi),
        Point2::new(tau, -half_pi),
    ));

    let n0_c0 = ctx.add_coedge(e_eq_a, Orientation::Forward, p_eq);
    let n0_c1 = ctx.add_coedge(e_mer_npi, Orientation::Forward, p_upi);
    let n0_c2 = ctx.add_coedge(e_pole_n0, Orientation::Forward, p_pole_n0);
    let n0_c3 = ctx.add_coedge(e_pole_n0, Orientation::Reverse, p_pole_n0);
    let n0_c4 = ctx.add_coedge(e_mer_n0, Orientation::Reverse, p_u0);
    let north0_loop = ctx.add_loop(vec![n0_c0, n0_c1, n0_c2, n0_c3, n0_c4], true);
    let north0 = ctx.add_face(
        sphere_surface,
        north0_loop,
        Vec::new(),
        FaceSense::Aligned,
        prov,
    );

    let n1_c0 = ctx.add_coedge(e_eq_b, Orientation::Forward, p_eq);
    let n1_c1 = ctx.add_coedge(e_mer_n0, Orientation::Forward, p_u2pi);
    let n1_c2 = ctx.add_coedge(e_pole_n1, Orientation::Forward, p_pole_n1);
    let n1_c3 = ctx.add_coedge(e_pole_n1, Orientation::Reverse, p_pole_n1);
    let n1_c4 = ctx.add_coedge(e_mer_npi, Orientation::Reverse, p_upi);
    let north1_loop = ctx.add_loop(vec![n1_c0, n1_c1, n1_c2, n1_c3, n1_c4], true);
    let north1 = ctx.add_face(
        sphere_surface,
        north1_loop,
        Vec::new(),
        FaceSense::Aligned,
        prov,
    );

    let s0_c0 = ctx.add_coedge(e_pole_s0, Orientation::Reverse, p_pole_s0);
    let s0_c1 = ctx.add_coedge(e_pole_s0, Orientation::Forward, p_pole_s0);
    let s0_c2 = ctx.add_coedge(e_mer_spi, Orientation::Reverse, p_upi);
    let s0_c3 = ctx.add_coedge(e_eq_a, Orientation::Reverse, p_eq);
    let s0_c4 = ctx.add_coedge(e_mer_s0, Orientation::Forward, p_u0);
    let south0_loop = ctx.add_loop(vec![s0_c0, s0_c1, s0_c2, s0_c3, s0_c4], true);
    let south0 = ctx.add_face(
        sphere_surface,
        south0_loop,
        Vec::new(),
        FaceSense::Aligned,
        prov,
    );

    let s1_c0 = ctx.add_coedge(e_pole_s1, Orientation::Reverse, p_pole_s1);
    let s1_c1 = ctx.add_coedge(e_pole_s1, Orientation::Forward, p_pole_s1);
    let s1_c2 = ctx.add_coedge(e_mer_s0, Orientation::Reverse, p_u2pi);
    let s1_c3 = ctx.add_coedge(e_eq_b, Orientation::Reverse, p_eq);
    let s1_c4 = ctx.add_coedge(e_mer_spi, Orientation::Forward, p_upi);
    let south1_loop = ctx.add_loop(vec![s1_c0, s1_c1, s1_c2, s1_c3, s1_c4], true);
    let south1 = ctx.add_face(
        sphere_surface,
        south1_loop,
        Vec::new(),
        FaceSense::Aligned,
        prov,
    );

    Ok(add_single_solid(
        ctx,
        vec![north0, north1, south0, south1],
        0,
    ))
}

/// The images of the unit axes under a transform's linear part.
pub(crate) fn linear_part(xform: &Mat4) -> [Point3; 3] {
    [
        xform.transform_vector(Point3::new(1.0, 0.0, 0.0)),
        xform.transform_vector(Point3::new(0.0, 1.0, 0.0)),
        xform.transform_vector(Point3::new(0.0, 0.0, 1.0)),
    ]
}

/// Orthonormal frame plus uniform scale of a rigid + uniform-scale transform.
/// The frame of a transform that is a rotation times a scale which is the same along
/// both profile axes (`sxy`) and arbitrary along the axis (`sz`): a cylinder or cone
/// stays a cylinder or cone. `None` for anything else (including a shear or a
/// reflection, which the callers report themselves).
fn similar_frame(xform: &Mat4) -> Option<(Point3, Point3, Point3, f64, f64)> {
    let (u, v, w, la, lb, lc) = orthogonal_frame(xform).ok()?;
    ((la - lb).abs() <= 1e-9 * la).then_some((u, v, w, la, lc))
}

/// A primitive under an affine map that is not a similarity (a non-uniform scale, a shear):
/// built at the identity, then its b-rep mapped (`Context::transform_set`), so each face
/// takes its surface's rule of `spec/geometry.md` §5 (a sphere becomes an ellipsoid, a
/// cylinder an elliptic wall; a cone or torus gives its named error). `None` for a
/// similarity, which the builders take directly.
pub(crate) fn build_mapped(
    ctx: &mut Context,
    xform: &Mat4,
    build: impl FnOnce(&mut Context) -> Result<SolidSetId>,
) -> Result<Option<SolidSetId>> {
    let info = crate::geom::AffineInfo::of(xform);
    if info.similarity.is_some() {
        return Ok(None);
    }
    if !info.det.is_finite() || info.det == 0.0 {
        return invalid("degenerate transform");
    }
    let set = build(ctx)?;
    ctx.transform_set(set, xform)?;
    Ok(Some(set))
}

pub(crate) fn uniform_frame(xform: &Mat4) -> Result<(Point3, Point3, Point3, f64)> {
    let (u, v, w, su, sv, sw) = orthogonal_frame(xform)?;
    let s = su;
    if (sv - s).abs() > 1e-9 * s || (sw - s).abs() > 1e-9 * s {
        return unsupported(
            "non-uniform scale of a curved primitive is not supported before Tier 3",
        );
    }
    Ok((u, v, w, s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linalg::Mat4;
    use crate::tolerance::Tolerance;

    #[test]
    fn pyramid_validates() {
        let mut ctx = Context::new(Tolerance::default());
        let path = PathData::new()
            .start_contour(3.0, 0.0)
            .unwrap()
            .line_to(0.0, 3.0)
            .unwrap()
            .line_to(-3.0, 0.0)
            .unwrap()
            .line_to(0.0, -3.0)
            .unwrap()
            .close()
            .unwrap()
            .finish()
            .unwrap();
        let set = build_pyramid(&mut ctx, &path, 10.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
    }

    #[test]
    fn polygon_extrusion_marks_every_side_edge_feature() {
        let mut ctx = Context::new(Tolerance::default());
        let r = 10.0;
        let mut path = PathData::new().start_contour(r, 0.0).unwrap();
        for k in 1..20 {
            let a = std::f64::consts::TAU * k as f64 / 20.0;
            path = path.line_to(r * a.cos(), r * a.sin()).unwrap();
        }
        let path = path.close().unwrap().finish().unwrap();
        let set = build_extrusion(&mut ctx, &path, 5.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        assert_eq!(ctx.edges_of_set(set).len(), 60);
        assert_eq!(edge_class_counts(&ctx, set), (60, 0));
    }

    #[test]
    fn smooth_profile_seam_is_not_a_feature() {
        let mut ctx = Context::new(Tolerance::default());
        // Split the bottom edge into two collinear segments. The vertical edge
        // at the shared point is a tangent continuation, not a crease.
        let path = PathData::new()
            .start_contour(0.0, 0.0)
            .unwrap()
            .line_to(5.0, 0.0)
            .unwrap()
            .line_to(10.0, 0.0)
            .unwrap()
            .line_to(10.0, 10.0)
            .unwrap()
            .line_to(0.0, 10.0)
            .unwrap()
            .close()
            .unwrap()
            .finish()
            .unwrap();
        let set = build_extrusion(&mut ctx, &path, 5.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        assert_eq!(edge_class_counts(&ctx, set), (14, 1));
    }

    #[test]
    fn sphere_volume_is_within_one_percent() {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_sphere_exact(&mut ctx, 5.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = crate::mesher::mesh_solid_set(&ctx, set, &crate::mesher::MeshParams::default())
            .unwrap();
        let expected = 4.0 / 3.0 * std::f64::consts::PI * 125.0;
        let err = (mesh.volume() - expected).abs() / expected;
        assert!(mesh.is_watertight(), "mesh not watertight");
        assert!(mesh.is_manifold(), "mesh not manifold");
        assert!(err < 0.01, "volume error {}% exceeds 1%", err * 100.0);
    }

    /// Decision 2's maps of gap 4 run 1: an axis-aligned scale, a rotation then a scale, a
    /// shear; and a mirror.
    fn ellipsoid_maps() -> Vec<(&'static str, Mat4)> {
        let rot = Mat4::rotation_axis(Point3::new(1.0, 2.0, 3.0), 0.7).unwrap();
        let mut shear = Mat4::identity();
        shear.0[4] = 0.4;
        shear.0[9] = -0.3;
        vec![
            ("scale", Mat4::scaling(1.0, 1.3, 0.7)),
            ("rotate-scale", Mat4::scaling(1.0, 1.3, 0.7) * rot),
            ("shear", shear * Mat4::scaling(0.8, 1.1, 1.0)),
            ("mirror-scale", Mat4::scaling(-1.0, 1.3, 0.7)),
        ]
    }

    #[test]
    fn an_ellipsoid_compiles_meshes_and_has_its_volume() {
        for s in [1e-3, 1.0, 1e3] {
            for (name, m) in ellipsoid_maps() {
                let mut ctx = Context::new(Tolerance::default());
                let xform = Mat4::translation(0.2 * s, -0.1 * s, 0.3 * s) * m;
                let set = build_sphere_exact(&mut ctx, 0.9 * s, xform).unwrap();
                ctx.rebuild_indices();
                ctx.validate_set(set).unwrap();
                let nurbs = ctx
                    .faces_of_set(set)
                    .iter()
                    .filter(|&&f| matches!(ctx.surface(ctx.face(f).surface), Surface::Nurbs(_)))
                    .count();
                assert_eq!(nurbs, 4, "{name}: four quarter faces on the ellipsoid");
                let params = crate::mesher::MeshParams::defaults_for(&ctx.solid_set_bbox(set));
                let mesh = crate::mesher::mesh_solid_set(&ctx, set, &params).unwrap();
                assert!(mesh.is_watertight() && mesh.is_manifold(), "{name} {s}");
                let det = crate::geom::AffineInfo::of(&m).det.abs();
                let expected = 4.0 / 3.0 * std::f64::consts::PI * (0.9 * s).powi(3) * det;
                let err = (mesh.volume() - expected).abs() / expected;
                assert!(err < 0.01, "{name} {s}: volume error {err}");
                assert!(mesh.volume() > 0.0, "{name}: outward");
            }
        }
    }

    fn check_two_coedges(ctx: &mut Context, set: SolidSetId) {
        ctx.rebuild_indices();
        for e in ctx.edges_of_set(set) {
            let cs = ctx.coedges_of_edge(e);
            assert_eq!(cs.len(), 2, "edge {e:?} does not have two coedges");
            assert_ne!(
                ctx.coedge(cs[0]).orientation,
                ctx.coedge(cs[1]).orientation,
                "edge {e:?} has two coedges with the same orientation"
            );
        }
    }

    fn edge_class_counts(ctx: &Context, set: SolidSetId) -> (usize, usize) {
        let mut feature = 0;
        let mut smooth = 0;
        for e in ctx.edges_of_set(set) {
            if ctx.edge(e).class.is_feature() {
                feature += 1;
            } else {
                smooth += 1;
            }
        }
        (feature, smooth)
    }

    fn surface_counts(ctx: &Context, set: SolidSetId) -> (usize, usize, usize, usize) {
        let mut planes = 0;
        let mut cylinders = 0;
        let mut cones = 0;
        let mut spheres = 0;
        for f in ctx.faces_of_set(set) {
            match ctx.surface(ctx.face(f).surface) {
                Surface::Plane(_) => planes += 1,
                Surface::Cylinder(_) => cylinders += 1,
                Surface::Cone(_) => cones += 1,
                Surface::Sphere(_) => spheres += 1,
                Surface::Extrusion(_) | Surface::Torus(_) | Surface::Nurbs(_) => {}
            }
        }
        (planes, cylinders, cones, spheres)
    }

    #[test]
    fn cylinder_exact_topology_and_volume() {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_cylinder_exact(&mut ctx, 3.0, 10.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        check_two_coedges(&mut ctx, set);
        let faces = ctx.faces_of_set(set);
        let edges = ctx.edges_of_set(set);
        assert_eq!(faces.len(), 4);
        assert_eq!(edges.len(), 6);
        assert_eq!(surface_counts(&ctx, set), (2, 2, 0, 0));
        assert_eq!(edge_class_counts(&ctx, set), (4, 2));

        let params = crate::mesher::MeshParams::default();
        let mesh = crate::mesher::mesh_solid_set(&ctx, set, &params).unwrap();
        let bbox = mesh.bbox();
        assert!((bbox.min.x + 3.0).abs() < 1e-9 && (bbox.max.x - 3.0).abs() < 1e-9);
        assert!((bbox.min.y + 3.0).abs() < 1e-9 && (bbox.max.y - 3.0).abs() < 1e-9);
        assert!((bbox.min.z).abs() < 1e-9 && (bbox.max.z - 10.0).abs() < 1e-9);
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        let expected = std::f64::consts::PI * 9.0 * 10.0;
        assert!(
            (mesh.volume() - expected).abs() / expected < 0.01,
            "cylinder volume {} vs {}",
            mesh.volume(),
            expected
        );
    }

    #[test]
    fn cone_exact_topology_and_volume() {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_cone_exact(&mut ctx, 3.0, 10.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        check_two_coedges(&mut ctx, set);
        let faces = ctx.faces_of_set(set);
        let edges = ctx.edges_of_set(set);
        assert_eq!(faces.len(), 3);
        assert_eq!(edges.len(), 4);
        assert_eq!(surface_counts(&ctx, set), (1, 0, 2, 0));
        assert_eq!(edge_class_counts(&ctx, set), (2, 2));

        let params = crate::mesher::MeshParams::default();
        let mesh = crate::mesher::mesh_solid_set(&ctx, set, &params).unwrap();
        let bbox = mesh.bbox();
        assert!((bbox.min.x + 3.0).abs() < 1e-9 && (bbox.max.x - 3.0).abs() < 1e-9);
        assert!((bbox.min.y + 3.0).abs() < 1e-9 && (bbox.max.y - 3.0).abs() < 1e-9);
        assert!((bbox.min.z).abs() < 1e-9 && (bbox.max.z - 10.0).abs() < 1e-9);
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        let expected = std::f64::consts::PI * 9.0 * 10.0 / 3.0;
        assert!(
            (mesh.volume() - expected).abs() / expected < 0.01,
            "cone volume {} vs {}",
            mesh.volume(),
            expected
        );
    }

    #[test]
    fn sphere_exact_topology_and_poles() {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_sphere_exact(&mut ctx, 5.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        check_two_coedges(&mut ctx, set);
        let faces = ctx.faces_of_set(set);
        let edges = ctx.edges_of_set(set);
        assert_eq!(faces.len(), 4);
        assert_eq!(edges.len(), 10);
        assert_eq!(surface_counts(&ctx, set), (0, 0, 0, 4));
        assert_eq!(edge_class_counts(&ctx, set), (0, 10));

        let params = crate::mesher::MeshParams::default();
        let mesh = crate::mesher::mesh_solid_set(&ctx, set, &params).unwrap();
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        let bbox = mesh.bbox();
        assert!((bbox.min.x + 5.0).abs() < 1e-9 && (bbox.max.x - 5.0).abs() < 1e-9);
        assert!((bbox.min.y + 5.0).abs() < 1e-9 && (bbox.max.y - 5.0).abs() < 1e-9);
        assert!((bbox.min.z + 5.0).abs() < 1e-9 && (bbox.max.z - 5.0).abs() < 1e-9);
        let expected = 4.0 / 3.0 * std::f64::consts::PI * 125.0;
        assert!(
            (mesh.volume() - expected).abs() / expected < 0.01,
            "sphere volume {} vs {}",
            mesh.volume(),
            expected
        );
        for pole in [Point3::new(0.0, 0.0, 5.0), Point3::new(0.0, 0.0, -5.0)] {
            let n = mesh
                .to_indexed()
                .vertices
                .iter()
                .filter(|p| p.distance(pole) < 1e-9)
                .count();
            assert_eq!(n, 1, "expected exactly one mesh vertex at {pole:?}");
        }
    }

    #[test]
    fn curved_mesh_refines_with_deflection() {
        let mut ctx = Context::new(Tolerance::default());
        let cyl = build_cylinder_exact(&mut ctx, 3.0, 10.0, Mat4::identity()).unwrap();
        let cone = build_cone_exact(&mut ctx, 3.0, 10.0, Mat4::identity()).unwrap();
        let sph = build_sphere_exact(&mut ctx, 5.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        let coarse = crate::mesher::MeshParams {
            linear_deflection: 0.1,
            angular_deflection: std::f64::consts::PI / 6.0,
        };
        let fine = crate::mesher::MeshParams {
            linear_deflection: 0.05,
            angular_deflection: std::f64::consts::PI / 12.0,
        };
        for set in [cyl, cone, sph] {
            let m0 = crate::mesher::mesh_solid_set(&ctx, set, &coarse).unwrap();
            let m1 = crate::mesher::mesh_solid_set(&ctx, set, &fine).unwrap();
            assert!(
                m1.face_count() > m0.face_count(),
                "finer deflection must add triangles"
            );
            assert!(m1.is_watertight() && m1.is_manifold());
        }
        let m0 = crate::mesher::mesh_solid_set(&ctx, sph, &coarse).unwrap();
        let m1 = crate::mesher::mesh_solid_set(&ctx, sph, &fine).unwrap();
        let expected = 4.0 / 3.0 * std::f64::consts::PI * 125.0;
        let e0 = (m0.volume() - expected).abs() / expected;
        let e1 = (m1.volume() - expected).abs() / expected;
        assert!(
            e1 <= e0 + 1e-12,
            "halving deflection increased sphere error: {e0} -> {e1}"
        );
    }

    #[test]
    fn built_b_cylinder_uses_the_expected_frame() {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_cylinder_exact(
            &mut ctx,
            1.0,
            4.0,
            Mat4::translation(-2.0, 0.0, 0.0) * Mat4::rotation_y(std::f64::consts::FRAC_PI_2),
        )
        .unwrap();
        ctx.rebuild_indices();
        let face = ctx
            .faces_of_set(set)
            .into_iter()
            .find(|&f| matches!(ctx.surface(ctx.face(f).surface), Surface::Cylinder(_)))
            .unwrap();
        let Surface::Cylinder(c) = *ctx.surface(ctx.face(face).surface) else {
            unreachable!()
        };
        assert!(c.p0.distance(Point3::new(-2.0, 0.0, 0.0)) < 1e-12);
        assert!(c.axis.distance(Point3::new(1.0, 0.0, 0.0)) < 1e-12);
        assert!(c.ref_dir.distance(Point3::new(0.0, 0.0, -1.0)) < 1e-12);
        let uv = ctx
            .surface(ctx.face(face).surface)
            .project_uv(Point3::new(1.0, 0.0, 1.0))
            .unwrap();
        assert!((uv.v - 3.0).abs() < 1e-9, "v {uv:?}");
    }
}
