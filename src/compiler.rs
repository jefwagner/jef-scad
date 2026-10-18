//! Primitive builders: turn authoring values into b-rep topology.
//!
//! Tier 1 supports cuboids and linear extrusions of a single outer contour plus
//! holes. Transforms are applied at construction time; only
//! rotation + translation + uniform scale (extrusions) or orthogonal-axis
//! scaling (cuboids) are supported before Tier 3.

use crate::brep::{
    Context, FaceId, FaceSense, LoopId, Orientation, Provenance, SolidSetId, VertexId,
};
use crate::error::{Result, invalid, unsupported};
use crate::geom::{Arc3, CubicBezier3, Curve2, Curve3, Extrusion, QuadBezier3, Surface};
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
    let path = rectangle(dx * su, dy * sv);
    let origin = xform.transform_point(Point3::new(0.0, 0.0, -dz / 2.0));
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
    let scale = match xform.uniform_scale() {
        Some(s) if s > 0.0 => s,
        _ => {
            return unsupported("non-uniform scale of an extrusion is not supported before Tier 3");
        }
    };
    let u = xform
        .transform_vector(Point3::new(1.0, 0.0, 0.0))
        .normalize()
        .ok_or_else(|| crate::error::JefscadError::InvalidInput("degenerate transform".into()))?;
    let v = xform
        .transform_vector(Point3::new(0.0, 1.0, 0.0))
        .normalize()
        .ok_or_else(|| crate::error::JefscadError::InvalidInput("degenerate transform".into()))?;
    let w = xform
        .transform_vector(Point3::new(0.0, 0.0, 1.0))
        .normalize()
        .ok_or_else(|| crate::error::JefscadError::InvalidInput("degenerate transform".into()))?;
    let scaled = path.scaled(scale);
    let scaled = scaled.finish()?;
    let origin = xform.transform_point(Point3::ZERO);
    build_extrusion_impl(ctx, &scaled, origin, u, v, w, height * scale, 0)
}

fn rectangle(dx: f64, dy: f64) -> PathData {
    let (hx, hy) = (dx / 2.0, dy / 2.0);
    PathData::new()
        .start_contour(-hx, -hy)
        .expect("empty path accepts a start")
        .line_to(hx, -hy)
        .expect("open contour")
        .line_to(hx, hy)
        .expect("open contour")
        .line_to(-hx, hy)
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
                seg: *seg,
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

        let c3_bottom = ctx.add_curve3(map_curve_to_3d(&rec.seg, origin, u, v, w, 0.0));
        let c3_top = ctx.add_curve3(map_curve_to_3d(&rec.seg, origin, u, v, w, height));
        let bottom_edge = ctx.add_edge(c3_bottom, v0b, v1b, t0, t1);
        let top_edge = ctx.add_edge(c3_top, v0t, v1t, t0, t1);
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
            list.push(ctx.add_edge(c3, bottom_verts[ci][i], top_verts[ci][i], 0.0, 1.0));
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
            let pc = ctx.add_curve2(rec.seg);
            top_cs.push(ctx.add_coedge(rec.top_edge.unwrap(), Orientation::Forward, pc));
        }
        top_loop_coedges.push(top_cs);

        // Bottom cap: reversed order, Reverse; pcurve is the profile mirrored.
        let mut bottom_cs = Vec::new();
        let start = segs.iter().position(|r| r.contour == ci).unwrap_or(0);
        for k in (0..n).rev() {
            let rec = &segs[start + k];
            let pc = ctx.add_curve2(mirror_v(&rec.seg));
            bottom_cs.push(ctx.add_coedge(rec.bottom_edge.unwrap(), Orientation::Reverse, pc));
        }
        bottom_loop_coedges.push(bottom_cs);

        // Lateral faces: one per profile segment.
        for k in 0..n {
            let idx = start + k;
            let rec = &segs[idx];
            let (s0, s1) = rec.seg.domain();
            let h = height;
            let bottom_edge = rec.bottom_edge.unwrap();
            let top_edge = rec.top_edge.unwrap();
            let v_end = vertical_edges[ci][(k + 1) % n];
            let v_start = vertical_edges[ci][k];

            let pc_bottom =
                ctx.add_curve2(Curve2::line(Point2::new(s0, 0.0), Point2::new(s1, 0.0)));
            let pc_top = ctx.add_curve2(Curve2::line(Point2::new(s0, h), Point2::new(s1, h)));
            let pc_vert_end =
                ctx.add_curve2(Curve2::line(Point2::new(s1, 0.0), Point2::new(s1, h)));
            let pc_vert_start =
                ctx.add_curve2(Curve2::line(Point2::new(s0, 0.0), Point2::new(s0, h)));

            let cb = ctx.add_coedge(bottom_edge, Orientation::Forward, pc_bottom);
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
        let seg = path.contours[ci].segments[k];
        let surf = ctx.add_surface(Surface::Extrusion(Extrusion {
            profile: seg,
            origin,
            u_dir: u,
            v_dir: v,
            dir: w,
            height,
        }));
        faces.push(ctx.add_face(surf, lid, Vec::new(), FaceSense::Aligned, prov));
    }

    // Remove loops that are referenced by a face; the rest are the cap loops
    // already incorporated above. Nothing else to do: every loop is in a face.

    let solid = crate::brep::add_single_solid(ctx, faces, source_csg_id);
    let _ = (nesting, bottom_face);
    Ok(solid)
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
    match *curve {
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
    }
}

fn mirror_v(curve: &Curve2) -> Curve2 {
    let m = |p: Point2| Point2::new(p.u, -p.v);
    match *curve {
        Curve2::Line(l) => Curve2::line(m(l.p0), m(l.p1)),
        Curve2::Arc(a) => Curve2::Arc(crate::geom::Arc2 {
            center: m(a.center),
            radius: a.radius,
            t0: -a.t1,
            t1: -a.t0,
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
    }
}
