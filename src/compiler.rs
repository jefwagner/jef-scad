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
        let edge = ctx.add_edge(c3, v0, v1, 0.0, 1.0);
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
        seam_edges.push(ctx.add_edge(c3, vid, apex, 0.0, 1.0));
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

/// Build a sphere as a subdivided icosahedron (planar triangular faces).
/// `subdiv` controls refinement: 0 = 20 faces, 1 = 80, 2 = 320, 3 = 1280.
pub fn build_sphere(
    ctx: &mut Context,
    radius: f64,
    subdiv: usize,
    xform: Mat4,
) -> Result<SolidSetId> {
    let phi = (1.0 + 5.0_f64.sqrt()) / 2.0;
    let _s = Point3::new(0.0, 1.0, phi);
    let verts0: Vec<Point3> = vec![
        Point3::new(0.0, 1.0, phi),
        Point3::new(0.0, -1.0, phi),
        Point3::new(0.0, 1.0, -phi),
        Point3::new(0.0, -1.0, -phi),
        Point3::new(1.0, phi, 0.0),
        Point3::new(-1.0, phi, 0.0),
        Point3::new(1.0, -phi, 0.0),
        Point3::new(-1.0, -phi, 0.0),
        Point3::new(phi, 0.0, 1.0),
        Point3::new(phi, 0.0, -1.0),
        Point3::new(-phi, 0.0, 1.0),
        Point3::new(-phi, 0.0, -1.0),
    ];
    // Normalize to unit sphere, then scale and transform.
    let mut verts: Vec<Point3> = verts0
        .iter()
        .map(|p| {
            let d = (p.x * p.x + p.y * p.y + p.z * p.z).sqrt();
            let n = Point3::new(p.x / d, p.y / d, p.z / d);
            let q = Point3::new(n.x * radius, n.y * radius, n.z * radius);
            xform.transform_point(q)
        })
        .collect();
    let mut faces: Vec<[usize; 3]> = vec![
        [0, 5, 4],
        [0, 4, 8],
        [0, 8, 1],
        [0, 1, 10],
        [0, 10, 5],
        [4, 5, 2],
        [4, 2, 9],
        [4, 9, 8],
        [8, 9, 6],
        [8, 6, 1],
        [1, 6, 7],
        [1, 7, 10],
        [10, 7, 11],
        [10, 11, 5],
        [5, 11, 2],
        [3, 9, 2],
        [3, 2, 11],
        [3, 11, 7],
        [3, 7, 6],
        [3, 6, 9],
    ];
    for _ in 0..subdiv {
        let mut new_faces = Vec::with_capacity(faces.len() * 4);
        let mut mid_cache: std::collections::HashMap<(usize, usize), usize> =
            std::collections::HashMap::new();
        for tri in &faces {
            let a = tri[0];
            let b = tri[1];
            let c = tri[2];
            let ab = *mid_cache.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let m = Point3::new(
                    (verts[a].x + verts[b].x) * 0.5,
                    (verts[a].y + verts[b].y) * 0.5,
                    (verts[a].z + verts[b].z) * 0.5,
                );
                let d = (m.x * m.x + m.y * m.y + m.z * m.z).sqrt().max(1e-12);
                let pos = Point3::new(m.x / d * radius, m.y / d * radius, m.z / d * radius);
                let idx = verts.len();
                verts.push(xform.transform_point(pos));
                idx
            });
            let bc = *mid_cache.entry((b.min(c), b.max(c))).or_insert_with(|| {
                let m = Point3::new(
                    (verts[b].x + verts[c].x) * 0.5,
                    (verts[b].y + verts[c].y) * 0.5,
                    (verts[b].z + verts[c].z) * 0.5,
                );
                let d = (m.x * m.x + m.y * m.y + m.z * m.z).sqrt().max(1e-12);
                let pos = Point3::new(m.x / d * radius, m.y / d * radius, m.z / d * radius);
                let idx = verts.len();
                verts.push(xform.transform_point(pos));
                idx
            });
            let ca = *mid_cache.entry((c.min(a), c.max(a))).or_insert_with(|| {
                let m = Point3::new(
                    (verts[c].x + verts[a].x) * 0.5,
                    (verts[c].y + verts[a].y) * 0.5,
                    (verts[c].z + verts[a].z) * 0.5,
                );
                let d = (m.x * m.x + m.y * m.y + m.z * m.z).sqrt().max(1e-12);
                let pos = Point3::new(m.x / d * radius, m.y / d * radius, m.z / d * radius);
                let idx = verts.len();
                verts.push(xform.transform_point(pos));
                idx
            });
            new_faces.push([a, ab, ca]);
            new_faces.push([b, bc, ab]);
            new_faces.push([c, ca, bc]);
            new_faces.push([ab, bc, ca]);
        }
        faces = new_faces;
    }
    // Build B-rep faces as planar triangles.
    let prov = Provenance {
        source_csg_id: 0,
        geom_id: 0,
    };
    let mut vert_ids: Vec<VertexId> = Vec::with_capacity(verts.len());
    for v in &verts {
        vert_ids.push(ctx.add_vertex(*v));
    }
    let mut edge_map: std::collections::HashMap<(usize, usize), crate::brep::EdgeId> =
        std::collections::HashMap::new();
    let mut brep_faces: Vec<crate::brep::FaceId> = Vec::with_capacity(faces.len());
    // Each edge is shared by exactly two faces in a manifold closed surface.
    // We create edges in two passes: first pass creates all edges from first occurrence,
    // second pass creates faces.
    for tri in &faces {
        let a = tri[0];
        let b = tri[1];
        let c = tri[2];
        for &(i, j) in &[(a, b), (b, c), (c, a)] {
            let min_v = i.min(j);
            let max_v = i.max(j);
            let key = (min_v, max_v);
            edge_map.entry(key).or_insert_with(|| {
                let c3 = ctx.add_curve3(Curve3::line(verts[min_v], verts[max_v]));

                ctx.add_edge(c3, vert_ids[min_v], vert_ids[max_v], 0.0, 1.0)
            });
        }
    }
    for tri in &faces {
        let a = tri[0];
        let b = tri[1];
        let c = tri[2];
        let p0 = verts[a];
        let p1 = verts[b];
        let p2 = verts[c];
        let n = (p1 - p0)
            .cross(p2 - p0)
            .normalize()
            .unwrap_or(Point3::new(0.0, 0.0, 1.0));
        // Pick u, v tangent to plane.
        let u_dir = (p1 - p0).normalize().unwrap_or(Point3::new(1.0, 0.0, 0.0));
        let v_dir = n.cross(u_dir);
        let plane = ctx.add_surface(Surface::plane(p0, u_dir, v_dir));
        // Pcurves: map 3D vertices into the plane's uv frame.
        let uv_a = Point2::new(0.0, 0.0);
        let uv_b = Point2::new((p1 - p0).length(), 0.0);
        let uv_c = Point2::new((p2 - p0).dot(u_dir), (p2 - p0).dot(v_dir));
        let (i_ab, j_ab) = (a.min(b), a.max(b));
        let (i_bc, j_bc) = (b.min(c), b.max(c));
        let (i_ca, j_ca) = (c.min(a), c.max(a));
        let e_ab = edge_map[&(i_ab, j_ab)];
        let e_bc = edge_map[&(i_bc, j_bc)];
        let e_ca = edge_map[&(i_ca, j_ca)];
        // Pcurves must match edge parameterization (v0 -> v1).
        let pc_ab = if i_ab == a {
            ctx.add_curve2(Curve2::line(uv_a, uv_b))
        } else {
            ctx.add_curve2(Curve2::line(uv_b, uv_a))
        };
        let pc_bc = if i_bc == b {
            ctx.add_curve2(Curve2::line(uv_b, uv_c))
        } else {
            ctx.add_curve2(Curve2::line(uv_c, uv_b))
        };
        let pc_ca = if i_ca == c {
            ctx.add_curve2(Curve2::line(uv_c, uv_a))
        } else {
            ctx.add_curve2(Curve2::line(uv_a, uv_c))
        };
        let c_ab = ctx.add_coedge(
            e_ab,
            if i_ab == a {
                Orientation::Forward
            } else {
                Orientation::Reverse
            },
            pc_ab,
        );
        let c_bc = ctx.add_coedge(
            e_bc,
            if i_bc == b {
                Orientation::Forward
            } else {
                Orientation::Reverse
            },
            pc_bc,
        );
        let c_ca = ctx.add_coedge(
            e_ca,
            if i_ca == c {
                Orientation::Forward
            } else {
                Orientation::Reverse
            },
            pc_ca,
        );
        let lid = ctx.add_loop(vec![c_ab, c_bc, c_ca], true);
        brep_faces.push(ctx.add_face(plane, lid, Vec::new(), FaceSense::Aligned, prov));
    }
    let shell = ctx.add_shell(brep_faces, true);
    let solid = ctx.add_solid(shell, Vec::new());
    let set = ctx.add_solid_set(vec![solid], 1);
    Ok(set)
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
    fn sphere_approx_volume() {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_sphere(&mut ctx, 5.0, 3, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = crate::mesher::mesh_solid_set(&ctx, set, &crate::mesher::MeshParams::default())
            .unwrap();
        let expected = 4.0 / 3.0 * std::f64::consts::PI * 125.0;
        let err = (mesh.volume() - expected).abs() / expected;
        eprintln!(
            "sphere approx: verts={} tris={} vol={} expected={} err={:.4}%",
            mesh.vertices.len(),
            mesh.triangles.len(),
            mesh.volume(),
            expected,
            err * 100.0
        );
        assert!(mesh.is_watertight(), "mesh not watertight");
        assert!(mesh.is_manifold(), "mesh not manifold");
        assert!(err < 0.01, "volume error {}% exceeds 1%", err * 100.0);
    }
}
