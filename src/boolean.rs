//! Boolean operations: SSI, clipping, edge splitting, uv arrangement, cycle
//! enumeration, classification, and shell reassembly.
//!
//! Tier 1 (M2) implements plane-plane SSI for cuboid-like operands. The
//! pipeline is written around faces/loops rather than special-casing boxes, so
//! M3 can add plane-extrusion SSI.

use std::collections::{BTreeMap, BTreeSet};

use crate::brep::{
    CoEdge, Context, Curve2Id, EdgeId, FaceId, FaceSense, LoopId, Orientation, Provenance, ShellId,
    SolidSetId, SurfaceId, VertexId, face_uv_contours,
};
use crate::error::{JefscadError, Result, topology, unsupported};
use crate::geom::{Curve2, Curve3, Plane, Surface};
use crate::linalg::{Aabb, Point2, Point3};
use crate::pip2d::{self, Containment};
use crate::pis;
use crate::tolerance::Tolerance;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoolOp {
    Difference,
    Union,
    Intersection,
}

#[derive(Debug)]
struct CutSeg {
    /// The shared edge carrying the intersection curve.
    edge: EdgeId,
    /// Faces that need a half-edge, with the pcurve valid on that face.
    face_pcurves: Vec<(FaceId, Curve2Id)>,
}

pub fn boolean(
    mut ctx: Context,
    a: SolidSetId,
    b: SolidSetId,
    op: BoolOp,
) -> Result<(Context, SolidSetId)> {
    let tol = ctx.tolerance;
    ctx.rebuild_indices();
    let a_faces = ctx.faces_of_set(a);
    let b_faces = ctx.faces_of_set(b);
    // Exact curved surfaces need curved SSI and curved-face splitting, which
    // are not implemented yet. Fail cleanly instead of tessellating an operand.
    for &f in a_faces.iter().chain(b_faces.iter()) {
        if matches!(
            ctx.surface(ctx.face(f).surface),
            Surface::Cylinder(_) | Surface::Cone(_) | Surface::Sphere(_)
        ) {
            return unsupported(
                "boolean: exact curved surfaces require curved SSI (Tier 2 pending)",
            );
        }
    }
    if a_faces.is_empty() || b_faces.is_empty() {
        return Ok(match op {
            BoolOp::Difference | BoolOp::Union => (ctx, a),
            BoolOp::Intersection => {
                let set = ctx.add_solid_set(Vec::new(), 0);
                (ctx, set)
            }
        });
    }
    let scene_scale = ctx
        .solid_set_bbox(a)
        .union(&ctx.solid_set_bbox(b))
        .diagonal()
        .max(1.0);
    let snap = 1e-6 * scene_scale;

    // 1. Edge-face crossings become vertices and split points.
    let a_edges = ctx.edges_of_set(a);
    let b_edges = ctx.edges_of_set(b);
    let mut splits: BTreeMap<EdgeId, Vec<f64>> = BTreeMap::new();
    for (edge, t, _p) in edge_face_intersections(&ctx, &a_edges, &b_faces, &tol) {
        splits.entry(edge).or_default().push(t);
    }
    for (edge, t, _p) in edge_face_intersections(&ctx, &b_edges, &a_faces, &tol) {
        splits.entry(edge).or_default().push(t);
    }
    // Snapping is only needed when a coplanar group will be resolved: it welds
    // shared crossing vertices so the group pass sees one identity. Leaving it
    // off otherwise keeps the curved-boundary paths unchanged.
    let planar_groups = has_straight_coincident_pair(&ctx, a, b, snap);
    split_edges(
        &mut ctx,
        &splits,
        if planar_groups { snap } else { 0.0 },
        &tol,
    )?;
    ctx.rebuild_indices();

    // 2. Surface-surface intersection clipped to both face domains.
    let mut cuts: Vec<CutSeg> = Vec::new();
    for &fa in &a_faces {
        for &fb in &b_faces {
            let ba = ctx.face_bbox(fa);
            let bb = ctx.face_bbox(fb);
            if !bbox_overlap(&ba, &bb, 1e-9 * scene_scale) {
                continue;
            }
            let surf_a = *ctx.surface(ctx.face(fa).surface);
            let surf_b = *ctx.surface(ctx.face(fb).surface);
            if let (Some(pa), Some(pb)) = (planar_surface(&surf_a), planar_surface(&surf_b)) {
                let Some((origin, dir)) = plane_plane_line(&pa, &pb, &tol) else {
                    continue;
                };
                let intervals = clip_line_to_faces(&ctx, fa, fb, origin, dir, scene_scale, &tol);
                for (ta, tb) in intervals {
                    let p0 = origin + dir * ta;
                    let p1 = origin + dir * tb;
                    if p0.distance(p1) <= snap * 1e-3 {
                        continue;
                    }
                    add_cut_segment(&mut ctx, fa, fb, p0, p1, snap, &tol, &mut cuts)?;
                }
            } else if let (Some(pl), Some(ext)) = (planar_surface(&surf_a), extrusion_of(&surf_b)) {
                plane_extrusion_cuts(&mut ctx, fa, fb, &pl, &ext, snap, &mut cuts)?;
            } else if let (Some(pl), Some(ext)) = (planar_surface(&surf_b), extrusion_of(&surf_a)) {
                plane_extrusion_cuts(&mut ctx, fb, fa, &pl, &ext, snap, &mut cuts)?;
            } else {
                return unsupported("boolean: unsupported surface pair");
            }
        }
    }
    ctx.rebuild_indices();

    // 2b. Coincident planar faces (Phase 4.5).
    //
    // Straight-line pairs go through the §7.3/§7.4 coplanar-group pass: the
    // footprints are combined by outline algebra and one merged face replaces
    // both members, with identity decided by the patch table. Curved-boundary
    // pairs (the flush glyph cap) keep the older keep/drop rule.
    let mut pairs: Vec<(FaceId, FaceId, bool)> = Vec::new();
    for &fb in &b_faces {
        let Some(pb) = plane_of(&ctx, fb) else {
            continue;
        };
        for &fa in &a_faces {
            let Some(pa) = plane_of(&ctx, fa) else {
                continue;
            };
            if !planes_coincident(&pa, &pb, snap) {
                continue;
            }
            if !faces_overlap(&ctx, fa, fb) {
                continue;
            }
            let aligned = outward_normal(&ctx, fa).dot(outward_normal(&ctx, fb)) > 0.0;
            pairs.push((fb, fa, aligned));
            break;
        }
    }

    // Whether the operands share any positive-area coplanar patch. Abutting
    // coplanar faces may only be merged when they do: with curve/point contact
    // merging them would glue the two solids into one shell.
    let area_contact = pairs.iter().any(|(fb, fa, _)| {
        face_is_straight(&ctx, *fa)
            && face_is_straight(&ctx, *fb)
            && pair_overlap_area(&ctx, *fa, *fb, &tol) > 1e-9
    });
    let mut merged_faces: Vec<FaceId> = Vec::new();
    let mut dropped: Vec<FaceId> = Vec::new();
    let mut coincident_b: Vec<FaceId> = Vec::new();
    let mut coincident_a: Vec<(FaceId, FaceId, bool)> = Vec::new();
    for (fb, fa, aligned) in pairs {
        if face_is_straight(&ctx, fa) && face_is_straight(&ctx, fb) {
            match merge_coplanar_group(&mut ctx, fa, fb, aligned, op, &tol, snap, area_contact)? {
                MergeOutcome::Done(faces) => {
                    merged_faces.extend(faces);
                    dropped.push(fa);
                    dropped.push(fb);
                }
                MergeOutcome::NotHandled => {
                    coincident_b.push(fb);
                    coincident_a.push((fb, fa, aligned));
                }
                MergeOutcome::Ignore => {}
            }
        } else {
            coincident_b.push(fb);
            coincident_a.push((fb, fa, aligned));
        }
    }
    if !dropped.is_empty() {
        ctx.rebuild_indices();
    }

    // 3. Per-face arrangements and candidate cells.
    let mut candidates: Vec<Candidate> = Vec::new();
    for &f in a_faces.iter().chain(b_faces.iter()) {
        if coincident_b.contains(&f) || dropped.contains(&f) {
            continue;
        }
        let from_b = b_faces.contains(&f);
        let face_cuts: Vec<(EdgeId, Curve2Id)> = cuts
            .iter()
            .flat_map(|c| {
                c.face_pcurves
                    .iter()
                    .filter(|(ff, _)| *ff == f)
                    .map(|(_, pc)| (c.edge, *pc))
            })
            .collect();
        let mut cs = build_face_candidates(&ctx, f, &face_cuts, from_b, &tol)?;
        candidates.append(&mut cs);
    }

    // 4. Classify and keep.
    let mut kept: Vec<Candidate> = Vec::new();
    'candidates: for c in candidates {
        let sample = match sample_region(&c.outer_pts, &c.hole_pts) {
            Some(s) => s,
            None => continue,
        };
        if !point_in_face_domain(&ctx, c.parent, sample) {
            continue;
        }
        let p3 = surface_point(&ctx, c.parent, sample);
        if !c.from_b {
            for (fb, _fa, aligned) in &coincident_a {
                if point_on_face(&ctx, *fb, p3) {
                    match op {
                        BoolOp::Difference if *aligned => continue 'candidates,
                        BoolOp::Difference => {}
                        _ => {
                            return unsupported(
                                "boolean: coincident faces in union/intersection are not implemented",
                            );
                        }
                    }
                }
            }
        }
        let (other_set, reversed) = if c.from_b {
            (a, op == BoolOp::Difference)
        } else {
            (b, false)
        };
        let containment = pis::classify_set(p3, &ctx, other_set, &tol)?;
        if containment == Containment::OnBoundary {
            return topology("classification sample lies on the other solid's boundary");
        }
        let inside = containment == Containment::Inside;
        let keep = match op {
            BoolOp::Difference => {
                if c.from_b {
                    inside
                } else {
                    !inside
                }
            }
            BoolOp::Union => !inside,
            BoolOp::Intersection => inside,
        };
        if !keep {
            continue;
        }
        let mut c = c;
        if reversed {
            // Reverse the face: flip the sense and reverse every loop so the
            // boundary is consistently oriented with the new outward normal.
            c.sense = c.sense.flipped();
            reverse_hes(&mut c.outer_hes);
            for (_, hes) in &mut c.holes {
                reverse_hes(hes);
            }
        }
        kept.push(c);
    }

    // 5. Emit faces, then shells and solids.
    let mut new_faces: Vec<FaceId> = merged_faces;
    for c in &kept {
        let outer = emit_loop(&mut ctx, &c.outer_hes, true);
        let inners = c
            .holes
            .iter()
            .map(|(_, hes)| emit_loop(&mut ctx, hes, false))
            .collect();
        new_faces.push(ctx.add_face(c.surface, outer, inners, c.sense, c.provenance));
    }

    if std::env::var("JEF_DEBUG").is_ok() {
        let mut count: std::collections::BTreeMap<usize, usize> = BTreeMap::new();
        for &f in &new_faces {
            let face = ctx.face(f);
            let p0 = ctx.surface(face.surface).eval(0.0, 0.0);
            let n = ctx
                .surface(face.surface)
                .normal(0.0, 0.0)
                .unwrap_or(Point3::ZERO);
            let mut es = Vec::new();
            for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
                for &cid in &ctx.loop_(*lid).coedges {
                    let e = ctx.coedge(cid).edge.0;
                    es.push(e);
                    *count.entry(e).or_insert(0) += 1;
                }
            }
            eprintln!(
                "FACE {f:?} p0=({:.1},{:.1},{:.1}) n=({:.1},{:.1},{:.1}) edges={es:?}",
                p0.x, p0.y, p0.z, n.x, n.y, n.z
            );
        }
        for (e, c) in count {
            if c != 2 {
                let edge = &ctx.edges().find(|(id, _)| id.0 == e).unwrap().1;
                let c3 = ctx.curve3(edge.curve);
                let a = c3.eval(edge.t0);
                let b = c3.eval(edge.t1);
                eprintln!(
                    "OPEN {e} n={c} v={:?}-{:?} ({:.1},{:.1},{:.1})->({:.1},{:.1},{:.1})",
                    edge.v0, edge.v1, a.x, a.y, a.z, b.x, b.y, b.z
                );
            }
        }
    }
    reassemble(ctx, new_faces, &tol)
}

// ---------------------------------------------------------------------------
// Edge-face intersections
// ---------------------------------------------------------------------------

fn edge_face_intersections(
    ctx: &Context,
    edges: &[EdgeId],
    faces: &[FaceId],
    tol: &Tolerance,
) -> Vec<(EdgeId, f64, Point3)> {
    let mut out = Vec::new();
    for &eid in edges {
        let e = ctx.edge(eid);
        let curve = ctx.curve3(e.curve);
        for &fid in faces {
            let Some(plane) = plane_of(ctx, fid) else {
                continue;
            };
            let n = plane.normal();
            let f = |t: f64| n.dot(curve.eval(t) - plane.p0);
            let mut ts = Vec::new();
            match curve {
                Curve3::Line(_) => {
                    let f0 = f(e.t0);
                    let f1 = f(e.t1);
                    if (f0 > 0.0) != (f1 > 0.0) {
                        let t = e.t0 + (e.t1 - e.t0) * (f0 / (f0 - f1));
                        ts.push(t);
                    }
                }
                _ => {
                    const N: usize = 64;
                    let mut prev_t = e.t0;
                    let mut prev = f(e.t0);
                    for i in 1..=N {
                        let t = e.t0 + (e.t1 - e.t0) * i as f64 / N as f64;
                        let val = f(t);
                        if prev * val < 0.0 {
                            let mut lo = prev_t;
                            let mut hi = t;
                            let flo = prev;
                            for _ in 0..70 {
                                let mid = 0.5 * (lo + hi);
                                let fm = f(mid);
                                if flo * fm <= 0.0 {
                                    hi = mid;
                                } else {
                                    lo = mid;
                                }
                            }
                            ts.push(0.5 * (lo + hi));
                        }
                        prev_t = t;
                        prev = val;
                    }
                }
            }
            for t in ts {
                let edge_len = (e.t1 - e.t0).abs().max(1e-12);
                if (t - e.t0).abs() <= 1e-9 * edge_len || (t - e.t1).abs() <= 1e-9 * edge_len {
                    continue;
                }
                let p = curve.eval(t);
                let uv = project_to_plane(&plane, p);
                if matches!(
                    crate::brep::point_in_face(ctx, fid, uv, tol),
                    Containment::Inside | Containment::OnBoundary
                ) {
                    out.push((eid, t, p));
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Edge splitting
// ---------------------------------------------------------------------------

fn split_edges(
    ctx: &mut Context,
    splits: &BTreeMap<EdgeId, Vec<f64>>,
    snap: f64,
    tol: &Tolerance,
) -> Result<()> {
    for (&eid, ts) in splits {
        let e = *ctx.edge(eid);
        let mut ts: Vec<f64> = ts.clone();
        let span = (e.t1 - e.t0).abs().max(1e-12);
        ts.retain(|t| *t > e.t0 + 1e-9 * span && *t < e.t1 - 1e-9 * span);
        ts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        ts.dedup_by(|a, b| (*a - *b).abs() <= tol.eps_rel * span.max(1.0));
        if ts.is_empty() {
            continue;
        }
        let curve = *ctx.curve3(e.curve);
        let split_points: Vec<Point3> = ts.iter().map(|t| curve.eval(*t)).collect();
        // Snap split points onto existing vertices: a crossing shared with the
        // other operand must not become a second vertex at the same point, or
        // the coplanar-group pass sees duplicate edges (spec §7.4).
        let mut verts = vec![e.v0];
        for p in split_points {
            let v = if snap > 0.0 {
                crate::patch::snap_vertex(ctx, p, snap)
            } else {
                ctx.add_vertex(p)
            };
            verts.push(v);
        }
        verts.push(e.v1);
        let mut t_bounds = vec![e.t0];
        t_bounds.extend(ts.iter().copied());
        t_bounds.push(e.t1);
        let mut chain = Vec::new();
        for i in 0..t_bounds.len() - 1 {
            if verts[i] == verts[i + 1] {
                continue;
            }
            // Snapping can make a piece coincide with an edge that already
            // exists (the flush cap outline); reuse it instead of duplicating.
            // Only straight pieces: for a curved parent the existing edge may
            // carry a different parameterization, which would break the
            // coedge's pcurve.
            let existing = matches!(ctx.curve3(e.curve), Curve3::Line(_))
                .then(|| {
                    ctx.edges().find_map(|(id, x)| {
                        let same = (x.v0 == verts[i] && x.v1 == verts[i + 1])
                            || (x.v0 == verts[i + 1] && x.v1 == verts[i]);
                        if same { Some(id) } else { None }
                    })
                })
                .flatten();
            chain.push(match existing {
                Some(id) => id,
                None => ctx.add_edge(
                    e.curve,
                    verts[i],
                    verts[i + 1],
                    t_bounds[i],
                    t_bounds[i + 1],
                ),
            });
        }
        // Replace every coedge referencing the old edge.
        let refs: Vec<(LoopId, usize, CoEdge)> = ctx
            .loops()
            .flat_map(|(lid, l)| {
                l.coedges
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| ctx.coedge(**c).edge == eid)
                    .map(|(i, c)| (lid, i, *ctx.coedge(*c)))
                    .collect::<Vec<_>>()
            })
            .collect();
        // Process from the back so indices stay valid.
        for (lid, pos, coedge) in refs.into_iter().rev() {
            let mut new_ids = Vec::new();
            match coedge.orientation {
                Orientation::Forward => {
                    for &ne in &chain {
                        new_ids.push(ctx.add_coedge(ne, Orientation::Forward, coedge.pcurve));
                    }
                }
                Orientation::Reverse => {
                    for &ne in chain.iter().rev() {
                        new_ids.push(ctx.add_coedge(ne, Orientation::Reverse, coedge.pcurve));
                    }
                }
            }
            ctx.loop_mut(lid).coedges.splice(pos..pos + 1, new_ids);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// SSI and clipping
// ---------------------------------------------------------------------------

/// A plane equivalent of a planar surface: a plane, or the ruled surface of a
/// straight line profile.
fn planar_surface(surface: &Surface) -> Option<Plane> {
    match surface {
        Surface::Plane(p) => Some(*p),
        Surface::Extrusion(e) => {
            let Curve2::Line(l) = e.profile else {
                return None;
            };
            let p0 = e.point2(l.p0);
            let p1 = e.point2(l.p1);
            let u_dir = (p1 - p0).normalize()?;
            Some(Plane {
                p0,
                u_dir,
                v_dir: e.dir,
            })
        }
        _ => None,
    }
}

fn plane_of(ctx: &Context, f: FaceId) -> Option<Plane> {
    planar_surface(ctx.surface(ctx.face(f).surface))
}

fn extrusion_of(surface: &Surface) -> Option<crate::geom::Extrusion> {
    match surface {
        Surface::Extrusion(e) => Some(*e),
        _ => None,
    }
}

/// Intersect a plane face with a ruled extrusion face. Emits cut edges whose
/// curves are the analytic affine image of the profile segment.
fn plane_extrusion_cuts(
    ctx: &mut Context,
    fp: FaceId,
    fe: FaceId,
    plane: &Plane,
    ext: &crate::geom::Extrusion,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    if matches!(ext.profile, Curve2::Arc(_)) {
        return unsupported("boolean: arc profile in plane-extrusion SSI");
    }
    let n = plane.normal();
    let c = n.dot(ext.dir);
    if c.abs() <= 1e-12 {
        return unsupported("boolean: plane parallel to extrusion direction");
    }
    let d = n.dot(plane.p0);
    let t_at = |q: Point2| (d - n.dot(ext.point2(q))) / c;
    let p3_at = |q: Point2| ext.point2(q) + ext.dir * t_at(q);
    let seg = ext.profile;
    let (s0, s1) = seg.domain();
    let inside = |s: f64| {
        let q = seg.eval(s);
        let t = t_at(q);
        if t < -1e-9 || t > ext.height + 1e-9 {
            return false;
        }
        let uv_r = Point2::new(s, t.clamp(0.0, ext.height));
        let p = p3_at(q);
        let Some(uv_p) = project_to_surface(ctx.surface(ctx.face(fp).surface), p) else {
            return false;
        };
        inside_face(ctx, fe, uv_r) && inside_face(ctx, fp, uv_p)
    };
    const N: usize = 256;
    let mut intervals = Vec::new();
    let mut prev_s = s0;
    let mut prev = inside(s0);
    let mut start = if prev { Some(s0) } else { None };
    for i in 1..=N {
        let s = s0 + (s1 - s0) * i as f64 / N as f64;
        let cur = inside(s);
        if cur != prev {
            let mut lo = prev_s;
            let mut hi = s;
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                if inside(mid) == prev {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let boundary = 0.5 * (lo + hi);
            if cur {
                start = Some(boundary);
            } else if let Some(a) = start.take() {
                intervals.push((a, boundary));
            }
        }
        prev_s = s;
        prev = cur;
    }
    if let Some(a) = start {
        intervals.push((a, s1));
    }
    for (a, b) in intervals {
        if (b - a).abs() <= 1e-12 {
            continue;
        }
        let lo = a.min(b);
        let hi = a.max(b);
        let sub = seg.subcurve(lo, hi);
        let (curve3, pc_plane, pc_ruled) =
            build_plane_extrusion_cut(&sub, lo, hi, plane, ext, &t_at, &p3_at)?;
        let p_start = curve3.eval(0.0);
        let p_end = curve3.eval(1.0);
        add_curve_cut(
            ctx, fp, fe, curve3, pc_plane, pc_ruled, p_start, p_end, snap, cuts,
        )?;
    }
    Ok(())
}

fn build_plane_extrusion_cut(
    sub: &Curve2,
    a: f64,
    b: f64,
    plane: &Plane,
    _ext: &crate::geom::Extrusion,
    t_at: &impl Fn(Point2) -> f64,
    p3_at: &impl Fn(Point2) -> Point3,
) -> Result<(Curve3, Curve2, Curve2)> {
    let proj = |q: Point2| project_to_plane(plane, p3_at(q));
    let mid = 0.5 * (a + b);
    let third1 = a + (b - a) / 3.0;
    let third2 = a + 2.0 * (b - a) / 3.0;
    let build =
        |c3: Curve3, pp: Vec<Point2>, pr: Vec<Point2>| -> Result<(Curve3, Curve2, Curve2)> {
            let pc_p = match pp.as_slice() {
                [p0, p1] => Curve2::line(*p0, *p1),
                [p0, p1, p2] => Curve2::Quad(crate::geom::QuadBezier2 {
                    p0: *p0,
                    p1: *p1,
                    p2: *p2,
                }),
                [p0, p1, p2, p3] => Curve2::Cubic(crate::geom::CubicBezier2 {
                    p0: *p0,
                    p1: *p1,
                    p2: *p2,
                    p3: *p3,
                }),
                _ => return unsupported("boolean: unsupported profile degree"),
            };
            let pc_r = match pr.as_slice() {
                [p0, p1] => Curve2::line(*p0, *p1),
                [p0, p1, p2] => Curve2::Quad(crate::geom::QuadBezier2 {
                    p0: *p0,
                    p1: *p1,
                    p2: *p2,
                }),
                [p0, p1, p2, p3] => Curve2::Cubic(crate::geom::CubicBezier2 {
                    p0: *p0,
                    p1: *p1,
                    p2: *p2,
                    p3: *p3,
                }),
                _ => return unsupported("boolean: unsupported profile degree"),
            };
            Ok((c3, pc_p, pc_r))
        };
    match *sub {
        Curve2::Line(l) => {
            let c3 = Curve3::line(p3_at(l.p0), p3_at(l.p1));
            build(
                c3,
                vec![proj(l.p0), proj(l.p1)],
                vec![Point2::new(a, t_at(l.p0)), Point2::new(b, t_at(l.p1))],
            )
        }
        Curve2::Quad(q) => {
            let c3 = Curve3::Quad(crate::geom::QuadBezier3 {
                p0: p3_at(q.p0),
                p1: p3_at(q.p1),
                p2: p3_at(q.p2),
            });
            build(
                c3,
                vec![proj(q.p0), proj(q.p1), proj(q.p2)],
                vec![
                    Point2::new(a, t_at(q.p0)),
                    Point2::new(mid, t_at(q.p1)),
                    Point2::new(b, t_at(q.p2)),
                ],
            )
        }
        Curve2::Cubic(q) => {
            let c3 = Curve3::Cubic(crate::geom::CubicBezier3 {
                p0: p3_at(q.p0),
                p1: p3_at(q.p1),
                p2: p3_at(q.p2),
                p3: p3_at(q.p3),
            });
            build(
                c3,
                vec![proj(q.p0), proj(q.p1), proj(q.p2), proj(q.p3)],
                vec![
                    Point2::new(a, t_at(q.p0)),
                    Point2::new(third1, t_at(q.p1)),
                    Point2::new(third2, t_at(q.p2)),
                    Point2::new(b, t_at(q.p3)),
                ],
            )
        }
        Curve2::Arc(_) => unsupported("boolean: arc profile in plane-extrusion SSI"),
    }
}

fn inside_face(ctx: &Context, f: FaceId, uv: Point2) -> bool {
    matches!(
        crate::brep::point_in_face(ctx, f, uv, &ctx.tolerance),
        Containment::Inside | Containment::OnBoundary
    )
}

fn add_curve_cut(
    ctx: &mut Context,
    fa: FaceId,
    fb: FaceId,
    curve3: Curve3,
    pc_a: Curve2,
    pc_b: Curve2,
    p0: Point3,
    p1: Point3,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    let va = snap_vertex(ctx, p0, snap);
    let vb = snap_vertex(ctx, p1, snap);
    if va == vb {
        return Ok(());
    }
    let mid = curve3.eval(0.5);
    let existing = ctx.edges().find_map(|(id, e)| {
        let ends_ok = (e.v0 == va && e.v1 == vb) || (e.v0 == vb && e.v1 == va);
        if !ends_ok || (e.t0 - 0.0).abs() > 1e-9 || (e.t1 - 1.0).abs() > 1e-9 {
            return None;
        }
        let em = ctx.curve3(e.curve).eval(0.5);
        if em.distance(mid) <= snap {
            Some(id)
        } else {
            None
        }
    });
    if let Some(eid) = existing {
        let swapped = ctx.edge(eid).v0 == vb;
        let mut face_pcurves = Vec::new();
        for (f, pc) in [(fa, pc_a), (fb, pc_b)] {
            if !face_has_edge(ctx, f, eid) {
                let pc = if swapped { pc.reversed() } else { pc };
                face_pcurves.push((f, ctx.add_curve2(pc)));
            }
        }
        if !face_pcurves.is_empty() {
            cuts.push(CutSeg {
                edge: eid,
                face_pcurves,
            });
        }
        return Ok(());
    }
    let c3 = ctx.add_curve3(curve3);
    let edge = ctx.add_edge(c3, va, vb, 0.0, 1.0);
    let pca = ctx.add_curve2(pc_a);
    let pcb = ctx.add_curve2(pc_b);
    cuts.push(CutSeg {
        edge,
        face_pcurves: vec![(fa, pca), (fb, pcb)],
    });
    Ok(())
}

/// Project a 3D point into a surface's natural uv coordinates.
fn project_to_surface(surface: &Surface, p: Point3) -> Option<Point2> {
    match surface {
        Surface::Plane(pl) => Some(project_to_plane(pl, p)),
        Surface::Extrusion(e) => {
            let q = Point2::new((p - e.origin).dot(e.u_dir), (p - e.origin).dot(e.v_dir));
            let s = match e.profile {
                Curve2::Line(l) => {
                    let d = l.p1 - l.p0;
                    let len2 = d.dot(d);
                    if len2 <= 0.0 {
                        return None;
                    }
                    (q - l.p0).dot(d) / len2
                }
                _ => e.profile.closest_point(q).0,
            };
            let t = (p - e.origin).dot(e.dir);
            Some(Point2::new(s, t))
        }
        Surface::Cylinder(c) => {
            let local = p - c.p0;
            let v = local.dot(c.axis);
            let radial = local - c.axis * v;
            Some(Point2::new(angle_uv(radial, c.axis, c.ref_dir)?, v))
        }
        Surface::Cone(c) => {
            let local = p - c.apex;
            let v = local.dot(c.axis);
            if v <= 0.0 {
                return None;
            }
            let radial = local - c.axis * v;
            Some(Point2::new(angle_uv(radial, c.axis, c.ref_dir)?, v))
        }
        Surface::Sphere(s) => {
            let local = p - s.center;
            let sin_v = (local.dot(s.axis) / s.radius).clamp(-1.0, 1.0);
            let v = sin_v.asin();
            if v.cos().abs() < 1e-12 {
                return Some(Point2::new(0.0, v));
            }
            Some(Point2::new(angle_uv(local, s.axis, s.ref_dir)?, v))
        }
    }
}

/// Seam-aware angle coordinate of `radial` about `axis`, with `ref_dir` at 0.
fn angle_uv(radial: Point3, axis: Point3, ref_dir: Point3) -> Option<f64> {
    let perp = axis.cross(ref_dir);
    let x = radial.dot(ref_dir);
    let y = radial.dot(perp);
    if x.abs() < 1e-300 && y.abs() < 1e-300 {
        return None;
    }
    Some(y.atan2(x).rem_euclid(std::f64::consts::TAU))
}

/// Intersection line of two planes: `(origin, unit direction)`.
fn plane_plane_line(a: &Plane, b: &Plane, tol: &Tolerance) -> Option<(Point3, Point3)> {
    let na = a.normal();
    let nb = b.normal();
    let dir = na.cross(nb);
    let scale = na.length() * nb.length();
    if dir.length() <= 1e-10 * scale.max(1.0) {
        return None;
    }
    let dir = dir.normalize()?;
    let da = na.dot(a.p0);
    let db = nb.dot(b.p0);
    // Minimum-norm point satisfying both plane equations.
    let p0 = (nb.cross(dir) * da + dir.cross(na) * db) / (dir.dot(na.cross(nb)));
    let _ = tol;
    Some((p0, dir))
}

fn clip_line_to_faces(
    ctx: &Context,
    fa: FaceId,
    fb: FaceId,
    origin: Point3,
    dir: Point3,
    scene_scale: f64,
    tol: &Tolerance,
) -> Vec<(f64, f64)> {
    let ba = ctx.face_bbox(fa);
    let bb = ctx.face_bbox(fb);
    let b = ba.union(&bb).expand(scene_scale * 1e-6);
    let mut tmin = f64::INFINITY;
    let mut tmax = f64::NEG_INFINITY;
    for corner in aabb_corners(&b) {
        let t = (corner - origin).dot(dir);
        tmin = tmin.min(t);
        tmax = tmax.max(t);
    }
    if !tmin.is_finite() || !tmax.is_finite() || tmax - tmin <= 0.0 {
        return Vec::new();
    }
    const N: usize = 512;
    let inside = |t: f64| {
        let p = origin + dir * t;
        let Some(uva) = project_to_surface(ctx.surface(ctx.face(fa).surface), p) else {
            return false;
        };
        let Some(uvb) = project_to_surface(ctx.surface(ctx.face(fb).surface), p) else {
            return false;
        };
        matches!(
            crate::brep::point_in_face(ctx, fa, uva, tol),
            Containment::Inside | Containment::OnBoundary
        ) && matches!(
            crate::brep::point_in_face(ctx, fb, uvb, tol),
            Containment::Inside | Containment::OnBoundary
        )
    };
    let mut intervals = Vec::new();
    let mut prev_t = tmin;
    let mut prev = inside(tmin);
    let mut start = if prev { Some(tmin) } else { None };
    for i in 1..=N {
        let t = tmin + (tmax - tmin) * i as f64 / N as f64;
        let cur = inside(t);
        if cur != prev {
            let mut lo = prev_t;
            let mut hi = t;
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                if inside(mid) == prev {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let boundary = 0.5 * (lo + hi);
            if cur {
                start = Some(boundary);
            } else if let Some(s) = start.take() {
                intervals.push((s, boundary));
            }
        }
        prev_t = t;
        prev = cur;
    }
    if let Some(s) = start {
        intervals.push((s, tmax));
    }
    intervals
}

fn add_cut_segment(
    ctx: &mut Context,
    fa: FaceId,
    fb: FaceId,
    p0: Point3,
    p1: Point3,
    snap: f64,
    tol: &Tolerance,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    let va = snap_vertex(ctx, p0, snap);
    let vb = snap_vertex(ctx, p1, snap);
    if va == vb {
        return Ok(());
    }
    let a3 = ctx.vertex(va).point;
    let b3 = ctx.vertex(vb).point;
    if a3.distance(b3) <= snap * 1e-3 {
        return Ok(());
    }

    // Reuse an existing edge with the same endpoints (flush/coincident case).
    let existing = ctx.edges().find_map(|(id, e)| {
        let same = (e.v0 == va && e.v1 == vb) || (e.v0 == vb && e.v1 == va);
        if same { Some(id) } else { None }
    });
    if let Some(eid) = existing {
        let mut face_pcurves = Vec::new();
        for f in [fa, fb] {
            if !face_has_edge(ctx, f, eid) {
                let pc = pcurve_for_edge_on_face(ctx, eid, f)?;
                face_pcurves.push((f, pc));
            }
        }
        if !face_pcurves.is_empty() {
            cuts.push(CutSeg {
                edge: eid,
                face_pcurves,
            });
        }
        return Ok(());
    }

    let surf_a = ctx.surface(ctx.face(fa).surface);
    let surf_b = ctx.surface(ctx.face(fb).surface);
    let uva0 = project_to_surface(surf_a, a3)
        .ok_or_else(|| JefscadError::Unsupported("boolean: cannot project onto face A".into()))?;
    let uva1 = project_to_surface(surf_a, b3)
        .ok_or_else(|| JefscadError::Unsupported("boolean: cannot project onto face A".into()))?;
    let uvb0 = project_to_surface(surf_b, a3)
        .ok_or_else(|| JefscadError::Unsupported("boolean: cannot project onto face B".into()))?;
    let uvb1 = project_to_surface(surf_b, b3)
        .ok_or_else(|| JefscadError::Unsupported("boolean: cannot project onto face B".into()))?;
    let c3 = ctx.add_curve3(Curve3::line(a3, b3));
    let edge = ctx.add_edge(c3, va, vb, 0.0, 1.0);
    let pca = ctx.add_curve2(Curve2::line(uva0, uva1));
    let pcb = ctx.add_curve2(Curve2::line(uvb0, uvb1));
    let _ = tol;
    cuts.push(CutSeg {
        edge,
        face_pcurves: vec![(fa, pca), (fb, pcb)],
    });
    Ok(())
}

fn snap_vertex(ctx: &mut Context, p: Point3, snap: f64) -> VertexId {
    let mut best: Option<(VertexId, f64)> = None;
    for (id, v) in ctx.vertices() {
        let d = v.point.distance(p);
        if d <= snap && best.map(|(_, bd)| d < bd).unwrap_or(true) {
            best = Some((id, d));
        }
    }
    if let Some((id, _)) = best {
        return id;
    }
    ctx.add_vertex(p)
}

fn face_has_edge(ctx: &Context, f: FaceId, e: EdgeId) -> bool {
    let face = ctx.face(f);
    for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
        for &cid in &ctx.loop_(*lid).coedges {
            if ctx.coedge(cid).edge == e {
                return true;
            }
        }
    }
    false
}

fn pcurve_for_edge_on_face(ctx: &mut Context, e: EdgeId, f: FaceId) -> Result<Curve2Id> {
    let surface = *ctx.surface(ctx.face(f).surface);
    let edge = *ctx.edge(e);
    let c = *ctx.curve3(edge.curve);
    let p0 = c.eval(edge.t0);
    let p1 = c.eval(edge.t1);
    let uv0 = project_to_surface(&surface, p0)
        .ok_or_else(|| JefscadError::Unsupported("boolean: cannot project onto face".into()))?;
    let uv1 = project_to_surface(&surface, p1)
        .ok_or_else(|| JefscadError::Unsupported("boolean: cannot project onto face".into()))?;
    Ok(ctx.add_curve2(Curve2::line(uv0, uv1)))
}

// ---------------------------------------------------------------------------
// Arrangement and cycles
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct OutHalfEdge {
    edge: EdgeId,
    pcurve: Curve2Id,
    orientation: Orientation,
    start: VertexId,
    end: VertexId,
    points: Vec<Point2>,
    angle: f64,
}

#[derive(Debug)]
struct Candidate {
    parent: FaceId,
    surface: SurfaceId,
    sense: FaceSense,
    provenance: Provenance,
    from_b: bool,
    outer_pts: Vec<Point2>,
    outer_hes: Vec<OutHalfEdge>,
    holes: Vec<(Vec<Point2>, Vec<OutHalfEdge>)>,
    hole_pts: Vec<Vec<Point2>>,
}

fn build_face_candidates(
    ctx: &Context,
    face_id: FaceId,
    cut_edges: &[(EdgeId, Curve2Id)],
    from_b: bool,
    _tol: &Tolerance,
) -> Result<Vec<Candidate>> {
    let face = ctx.face(face_id);
    let surface = face.surface;
    let sense = face.sense;
    let prov = face.prov;

    // Gather one pcurve per edge on this face.
    let mut edge_pcurves: BTreeMap<usize, (EdgeId, Curve2Id)> = BTreeMap::new();
    for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
        for &cid in &ctx.loop_(*lid).coedges {
            let c = ctx.coedge(cid);
            edge_pcurves.entry(c.edge.0).or_insert((c.edge, c.pcurve));
        }
    }
    for &(e, pc) in cut_edges {
        edge_pcurves.entry(e.0).or_insert((e, pc));
    }

    // Build both directions of every edge.
    let mut half_edges: Vec<OutHalfEdge> = Vec::new();
    let mut twin_of: Vec<usize> = Vec::new();
    for (_, (eid, pc)) in edge_pcurves {
        let e = *ctx.edge(eid);
        let curve = ctx.curve2(pc);
        let mut fwd_pts = Vec::new();
        let mut rev_pts = Vec::new();
        let n = 8;
        for i in 0..=n {
            let f = i as f64 / n as f64;
            fwd_pts.push(curve.eval(e.t0 + (e.t1 - e.t0) * f));
            rev_pts.push(curve.eval(e.t1 + (e.t0 - e.t1) * f));
        }
        let angle_fwd = angle_of(&fwd_pts);
        let angle_rev = angle_of(&rev_pts);
        half_edges.push(OutHalfEdge {
            edge: eid,
            pcurve: pc,
            orientation: Orientation::Forward,
            start: e.v0,
            end: e.v1,
            points: fwd_pts,
            angle: angle_fwd,
        });
        let idx = half_edges.len() - 1;
        half_edges.push(OutHalfEdge {
            edge: eid,
            pcurve: pc,
            orientation: Orientation::Reverse,
            start: e.v1,
            end: e.v0,
            points: rev_pts,
            angle: angle_rev,
        });
        let rev_idx = half_edges.len() - 1;
        twin_of.push(rev_idx);
        twin_of.push(idx);
    }

    // Outgoing half-edges per start node, sorted CCW by angle.
    let mut outgoing: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, h) in half_edges.iter().enumerate() {
        outgoing.entry(h.start.0).or_default().push(i);
    }
    for list in outgoing.values_mut() {
        list.sort_by(|a, b| {
            half_edges[*a]
                .angle
                .partial_cmp(&half_edges[*b].angle)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }

    let next = |h: usize| -> Result<usize> {
        let twin = twin_of[h];
        let node = half_edges[twin].start.0;
        let list = outgoing.get(&node).ok_or_else(|| {
            JefscadError::Topology("arrangement node has no outgoing edge".into())
        })?;
        let pos = list
            .iter()
            .position(|&x| x == twin)
            .ok_or_else(|| JefscadError::Topology("arrangement twin missing".into()))?;
        Ok(list[(pos + list.len() - 1) % list.len()])
    };

    // Enumerate all cycles.
    let mut visited = vec![false; half_edges.len()];
    let mut cycles: Vec<(Vec<usize>, f64)> = Vec::new();
    for start in 0..half_edges.len() {
        if visited[start] {
            continue;
        }
        let mut cycle = Vec::new();
        let mut h = start;
        let mut guard = 0;
        loop {
            if visited[h] {
                break;
            }
            visited[h] = true;
            cycle.push(h);
            h = next(h)?;
            guard += 1;
            if h == start || guard > half_edges.len() * 2 {
                break;
            }
        }
        if cycle.len() < 3 {
            continue;
        }
        let pts = cycle_points(&half_edges, &cycle);
        let area = polygon_area(&pts);
        cycles.push((cycle, area));
    }

    // Positive cycles are cells; negative cycles are hole boundaries.
    let mut positives: Vec<(Vec<usize>, Vec<Point2>, f64)> = Vec::new();
    let mut negatives: Vec<(Vec<usize>, Vec<Point2>)> = Vec::new();
    for (cycle, area) in cycles {
        let pts = cycle_points(&half_edges, &cycle);
        if area > 0.0 {
            positives.push((cycle, pts, area));
        } else if area < 0.0 {
            negatives.push((cycle, pts));
        }
    }

    let mut out = Vec::new();
    for pi in 0..positives.len() {
        let (cycle, pts, area) = positives[pi].clone();
        let mut hole_polys = Vec::new();
        let mut hole_hes = Vec::new();
        for (neg_cycle, neg_pts) in &negatives {
            let Some(probe) = neg_pts.first().copied() else {
                continue;
            };
            if !matches!(
                pip2d::classify_sampled(probe, std::slice::from_ref(&pts), _tol),
                Ok(Containment::Inside)
            ) {
                continue;
            }
            // Only the smallest containing positive cycle claims the hole.
            let claimed = (0..positives.len()).any(|j| {
                j != pi
                    && positives[j].2 < area
                    && matches!(
                        pip2d::classify_sampled(probe, std::slice::from_ref(&positives[j].1), _tol),
                        Ok(Containment::Inside)
                    )
            });
            if !claimed {
                hole_polys.push(neg_pts.clone());
                hole_hes.push(neg_cycle.clone());
            }
        }
        let outer_hes: Vec<OutHalfEdge> = cycle.iter().map(|&i| half_edges[i].clone()).collect();
        let holes: Vec<(Vec<Point2>, Vec<OutHalfEdge>)> = hole_polys
            .iter()
            .cloned()
            .zip(hole_hes.iter())
            .map(|(pts, hes)| (pts, hes.iter().map(|&i| half_edges[i].clone()).collect()))
            .collect();
        out.push(Candidate {
            parent: face_id,
            surface,
            sense,
            provenance: prov,
            from_b,
            outer_pts: pts,
            outer_hes,
            holes,
            hole_pts: hole_polys,
        });
    }
    Ok(out)
}

fn angle_of(points: &[Point2]) -> f64 {
    for w in points.windows(2) {
        let d = w[1] - w[0];
        if d.length() > 1e-12 {
            return d.v.atan2(d.u);
        }
    }
    0.0
}

fn cycle_points(half_edges: &[OutHalfEdge], cycle: &[usize]) -> Vec<Point2> {
    let mut pts: Vec<Point2> = Vec::new();
    for &i in cycle {
        for &p in &half_edges[i].points {
            let keep = match pts.last() {
                None => true,
                Some(q) => q.distance(p) > 1e-12,
            };
            if keep {
                pts.push(p);
            }
        }
    }
    if pts.len() > 1 && pts[0].distance(*pts.last().unwrap()) <= 1e-12 {
        pts.pop();
    }
    pts
}

fn reverse_hes(hes: &mut Vec<OutHalfEdge>) {
    hes.reverse();
    for h in hes.iter_mut() {
        h.orientation = h.orientation.flipped();
        std::mem::swap(&mut h.start, &mut h.end);
        h.points.reverse();
        h.angle = angle_of(&h.points);
    }
}

fn polygon_area(pts: &[Point2]) -> f64 {
    let mut a = 0.0;
    for i in 0..pts.len() {
        a += 0.5 * pts[i].cross(pts[(i + 1) % pts.len()]);
    }
    a
}

// ---------------------------------------------------------------------------
// Emission and reassembly
// ---------------------------------------------------------------------------

fn emit_loop(ctx: &mut Context, hes: &[OutHalfEdge], is_outer: bool) -> LoopId {
    let mut coedges = Vec::with_capacity(hes.len());
    for h in hes {
        coedges.push(ctx.add_coedge(h.edge, h.orientation, h.pcurve));
    }
    ctx.add_loop(coedges, is_outer)
}

// ---------------------------------------------------------------------------
// Phase 4.5 — coplanar groups (§7.3) over the patch identity table (§7.4)
// ---------------------------------------------------------------------------

/// True when some planar face of A coincides with one of B *and* both
/// boundaries are straight lines, i.e. the coplanar-group pass will run.
fn has_straight_coincident_pair(ctx: &Context, a: SolidSetId, b: SolidSetId, snap: f64) -> bool {
    let a_faces = ctx.faces_of_set(a);
    let b_faces = ctx.faces_of_set(b);
    for &fb in &b_faces {
        let Some(pb) = plane_of(ctx, fb) else {
            continue;
        };
        if !face_is_straight(ctx, fb) {
            continue;
        }
        for &fa in &a_faces {
            let Some(pa) = plane_of(ctx, fa) else {
                continue;
            };
            if !planes_coincident(&pa, &pb, snap) || !face_is_straight(ctx, fa) {
                continue;
            }
            if faces_overlap(ctx, fa, fb)
                && pair_overlap_area(ctx, fa, fb, &Tolerance::default()) > 1e-9
            {
                return true;
            }
        }
    }
    false
}

/// Area of the shared footprint of two coplanar, straight-line faces.
fn pair_overlap_area(ctx: &Context, fa: FaceId, fb: FaceId, tol: &Tolerance) -> f64 {
    let Some(plane) = plane_of(ctx, fa) else {
        return 0.0;
    };
    let a = face_loops_uv(ctx, fa, &plane);
    let b = face_loops_uv(ctx, fb, &plane);
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    match crate::coplanar::combine(&a, &b, crate::coplanar::RegionOp::Intersection, tol) {
        Ok(r) => crate::coplanar::area(&r.loops).abs(),
        Err(_) => 0.0,
    }
}

/// Only straight-line member boundaries are handled by outline algebra.
fn face_is_straight(ctx: &Context, f: FaceId) -> bool {
    let face = ctx.face(f);
    for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
        for &cid in &ctx.loop_(*lid).coedges {
            let c = ctx.coedge(cid);
            let e = ctx.edge(c.edge);
            if !matches!(ctx.curve3(e.curve), Curve3::Line(_)) {
                return false;
            }
        }
    }
    true
}

/// The face's loops as closed `uv` chains in `plane`, following its coedges.
fn face_loops_uv(ctx: &Context, f: FaceId, plane: &Plane) -> Vec<Vec<Point2>> {
    let face = ctx.face(f);
    let mut out = Vec::new();
    for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
        let mut pts: Vec<Point2> = Vec::new();
        for &cid in &ctx.loop_(*lid).coedges {
            let c = ctx.coedge(cid);
            let e = ctx.edge(c.edge);
            let (a, b) = match c.orientation {
                Orientation::Forward => (e.v0, e.v1),
                Orientation::Reverse => (e.v1, e.v0),
            };
            for v in [a, b] {
                let p = uv_of_point(plane, ctx.vertex(v).point);
                if pts.last().map(|q| q.distance(p)).unwrap_or(1.0) > 1e-9 {
                    pts.push(p);
                }
            }
        }
        if pts.len() > 1 && pts.first().unwrap().distance(*pts.last().unwrap()) <= 1e-9 {
            pts.pop();
        }
        if pts.len() >= 3 {
            out.push(pts);
        }
    }
    out
}

fn uv_of_point(plane: &Plane, p: Point3) -> Point2 {
    Point2::new(
        (p - plane.p0).dot(plane.u_dir),
        (p - plane.p0).dot(plane.v_dir),
    )
}

fn plane_point(plane: &Plane, uv: Point2) -> Point3 {
    plane.p0 + plane.u_dir * uv.u + plane.v_dir * uv.v
}

/// Resolve one coincident pair by the §7.1 algebra, using the patch table for
/// identity. `None` means the group contributes no face (anti-aligned
/// intersection, or an empty region).
enum MergeOutcome {
    Done(Vec<FaceId>),
    /// The region has a shape this pass does not handle yet; the caller keeps
    /// the legacy rule instead.
    NotHandled,
    /// The pair is coplanar but only abuts (§7.1 does not apply): leave both
    /// faces to the normal arrangement and classification.
    Ignore,
}

fn merge_coplanar_group(
    ctx: &mut Context,
    fa: FaceId,
    fb: FaceId,
    aligned: bool,
    op: BoolOp,
    tol: &Tolerance,
    snap: f64,
    area_contact: bool,
) -> Result<MergeOutcome> {
    let Some(plane) = plane_of(ctx, fa) else {
        return Ok(MergeOutcome::NotHandled);
    };
    let loops_a = face_loops_uv(ctx, fa, &plane);
    let loops_b = face_loops_uv(ctx, fb, &plane);
    if loops_a.is_empty() || loops_b.is_empty() {
        return Ok(MergeOutcome::NotHandled);
    }
    // Outline overlap decides whether the pair is a patch or an abutment.
    let overlap = crate::coplanar::combine(
        &loops_a,
        &loops_b,
        crate::coplanar::RegionOp::Intersection,
        tol,
    )?;
    let abutting = crate::coplanar::area(&overlap.loops).abs() <= 1e-9 * snap.max(1e-12);
    if abutting {
        // Abutting coplanar faces are only merged when the operands already
        // meet in a face somewhere; otherwise merging them would glue solids
        // that only touch along a curve or point (§7.5). Anti-aligned abutments
        // are a fold in any case, so one face cannot carry both normals.
        if !area_contact || !aligned {
            return Ok(MergeOutcome::Ignore);
        }
    }
    let region = if matches!((op, aligned), (BoolOp::Difference, false)) {
        // A's footprint is untouched by an anti-aligned neighbour (§7.1).
        crate::coplanar::Region {
            loops: loops_a.clone(),
            crossings: Vec::new(),
        }
    } else {
        let region_op = match (op, aligned) {
            (BoolOp::Difference, true) => crate::coplanar::RegionOp::Difference,
            (BoolOp::Union, true) => crate::coplanar::RegionOp::Union,
            (BoolOp::Union, false) => crate::coplanar::RegionOp::SymmetricDifference,
            (BoolOp::Intersection, true) => crate::coplanar::RegionOp::Intersection,
            // Anti-aligned intersection: contact only, no volume, no face.
            _ => return Ok(MergeOutcome::Done(Vec::new())),
        };
        crate::coplanar::combine(&loops_a, &loops_b, region_op, tol)?
    };
    if region.loops.is_empty() {
        return Ok(MergeOutcome::Done(Vec::new()));
    }

    // ── build the identity table ──────────────────────────────────────────
    let surface = ctx.face(fa).surface;
    let sense = ctx.face(fa).sense;
    let prov = ctx.face(fa).prov;
    let mut table =
        crate::patch::SurfaceTable::new(crate::patch::SurfaceMap::new(surface, None), snap);
    // Crossings first: they decide where member edges get split.
    for p in &region.crossings {
        table.vertex(plane_point(&plane, *p));
    }
    // Then every member edge, with all interned vertices offered as splits.
    let member_edges: Vec<(EdgeId, f64, f64)> = [fa, fb]
        .into_iter()
        .flat_map(|f| {
            let face = ctx.face(f);
            let mut v = Vec::new();
            for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
                for &cid in &ctx.loop_(*lid).coedges {
                    let e = ctx.edge(ctx.coedge(cid).edge);
                    v.push((ctx.coedge(cid).edge, e.t0, e.t1));
                }
            }
            v
        })
        .collect();
    for &(eid, t0, t1) in &member_edges {
        let all: Vec<usize> = (0..table.vertices().len()).collect();
        table.add_member_edge(ctx, eid, t0, t1, &all);
    }
    // Finally the region loops, resolved into table indices.
    let loop_verts: Vec<Vec<usize>> = region
        .loops
        .iter()
        .map(|l| {
            l.iter()
                .map(|p| table.vertex(plane_point(&plane, *p)))
                .collect()
        })
        .collect();
    let loop_edges: Vec<Vec<usize>> = loop_verts
        .iter()
        .map(|l| {
            (0..l.len())
                .map(|i| table.segment(l[i], l[(i + 1) % l.len()]))
                .collect()
        })
        .collect();

    // ── commit, then emit ─────────────────────────────────────────────────
    let ids = table.commit(ctx)?;
    let face = emit_patch_face(
        ctx,
        surface,
        sense,
        prov,
        &plane,
        &region.loops,
        &loop_verts,
        &loop_edges,
        &ids,
        tol,
    )?;
    Ok(MergeOutcome::Done(face))
}

/// Emit the merged face(s) from the resolved loops. Pcurves are derived here by
/// projecting each edge's curve over its full parameter domain; none are stored
/// in the table (§7.4).
#[allow(clippy::too_many_arguments)]
fn emit_patch_face(
    ctx: &mut Context,
    surface: SurfaceId,
    sense: FaceSense,
    prov: Provenance,
    plane: &Plane,
    loops_uv: &[Vec<Point2>],
    loop_verts: &[Vec<usize>],
    loop_edges: &[Vec<usize>],
    ids: &crate::patch::Committed,
    tol: &Tolerance,
) -> Result<Vec<FaceId>> {
    let surf = *ctx.surface(surface);
    let ccw = sense == FaceSense::Aligned;
    let mut outers: Vec<(usize, LoopId)> = Vec::new();
    let mut holes: Vec<(usize, LoopId)> = Vec::new();
    for (li, uv) in loops_uv.iter().enumerate() {
        if loop_edges[li].len() != uv.len() {
            continue;
        }
        let area = crate::coplanar::signed_area(uv);
        let mut coedges = Vec::with_capacity(uv.len());
        let mut ok = true;
        for i in 0..uv.len() {
            let eid = ids.edge[loop_edges[li][i]];
            let start = ids.vert[loop_verts[li][i]];
            let e = *ctx.edge(eid);
            let orientation = if e.v0 == start {
                Orientation::Forward
            } else {
                Orientation::Reverse
            };
            let c3 = *ctx.curve3(e.curve);
            let (d0, d1) = c3.domain();
            let (Some(ua), Some(ub)) = (
                project_to_surface(&surf, c3.eval(d0)),
                project_to_surface(&surf, c3.eval(d1)),
            ) else {
                ok = false;
                break;
            };
            let pc = ctx.add_curve2(Curve2::line(ua, ub));
            coedges.push(ctx.add_coedge(eid, orientation, pc));
        }
        if !ok || coedges.len() < 3 {
            continue;
        }
        let is_outer = (area > 0.0) == ccw;
        let lid = ctx.add_loop(coedges, is_outer);
        if is_outer {
            outers.push((li, lid));
        } else {
            holes.push((li, lid));
        }
    }
    if outers.is_empty() {
        return Ok(Vec::new());
    }
    // Assign each hole to the innermost outer that contains it. The loop
    // winding already encodes nesting depth (the 2D pass walks every region
    // boundary with the region on its left), so an island inside a hole comes
    // out counter-clockwise and is classified as an outer here.
    let mut faces = Vec::new();
    let mut owner: Vec<Option<usize>> = vec![None; holes.len()];
    for (hi, (hole_li, _)) in holes.iter().enumerate() {
        let probe = loops_uv[*hole_li][0];
        let mut best: Option<(usize, f64)> = None;
        for (oi, (outer_li, _)) in outers.iter().enumerate() {
            if crate::pip2d::classify_sampled(
                probe,
                std::slice::from_ref(&loops_uv[*outer_li]),
                tol,
            )? == Containment::Outside
            {
                continue;
            }
            let area = crate::coplanar::signed_area(&loops_uv[*outer_li]).abs();
            if best.map(|(_, a)| area < a).unwrap_or(true) {
                best = Some((oi, area));
            }
        }
        owner[hi] = best.map(|(oi, _)| oi);
    }
    for (oi, (_, outer_lid)) in outers.iter().enumerate() {
        let inners: Vec<LoopId> = holes
            .iter()
            .enumerate()
            .filter(|(hi, _)| owner[*hi] == Some(oi))
            .map(|(_, (_, lid))| *lid)
            .collect();
        faces.push(ctx.add_face(surface, *outer_lid, inners, sense, prov));
    }
    let _ = plane;
    Ok(faces)
}

fn reassemble(
    mut ctx: Context,
    faces: Vec<FaceId>,
    tol: &Tolerance,
) -> Result<(Context, SolidSetId)> {
    if faces.is_empty() {
        let set = ctx.add_solid_set(Vec::new(), 0);
        return Ok((ctx, set));
    }

    // Every edge referenced by the new faces must have exactly two coedges.
    let mut edge_coedges: BTreeMap<usize, usize> = BTreeMap::new();
    for &f in &faces {
        let face = ctx.face(f);
        for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            for &cid in &ctx.loop_(*lid).coedges {
                *edge_coedges.entry(ctx.coedge(cid).edge.0).or_insert(0) += 1;
            }
        }
    }
    for (e, count) in &edge_coedges {
        if *count != 2 {
            return topology(format!("open result: edge {e} has {count} coedges"));
        }
    }

    // Connected components of faces sharing an edge.
    let mut adjacency: BTreeMap<usize, Vec<FaceId>> = BTreeMap::new();
    for &f in &faces {
        let face = ctx.face(f);
        let mut edges = Vec::new();
        for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            for &cid in &ctx.loop_(*lid).coedges {
                edges.push(ctx.coedge(cid).edge.0);
            }
        }
        for e in edges {
            adjacency.entry(e).or_default().push(f);
        }
    }
    let mut seen: BTreeSet<usize> = BTreeSet::new();
    let mut components: Vec<Vec<FaceId>> = Vec::new();
    for &f in &faces {
        if seen.contains(&f.0) {
            continue;
        }
        let mut comp = Vec::new();
        let mut stack = vec![f];
        seen.insert(f.0);
        while let Some(cur) = stack.pop() {
            comp.push(cur);
            let face = ctx.face(cur);
            for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
                for &cid in &ctx.loop_(*lid).coedges {
                    let e = ctx.coedge(cid).edge.0;
                    if let Some(neighbors) = adjacency.get(&e) {
                        for &n in neighbors {
                            if seen.insert(n.0) {
                                stack.push(n);
                            }
                        }
                    }
                }
            }
        }
        components.push(comp);
    }

    // Shell sign from a planar divergence-theorem volume.
    let mut outers: Vec<(ShellId, Aabb, f64)> = Vec::new();
    let mut inners: Vec<(ShellId, Aabb, f64)> = Vec::new();
    for comp in &components {
        let vol = component_volume(&ctx, comp);
        let mut bbox = Aabb::empty();
        for &f in comp {
            bbox = bbox.union(&ctx.face_bbox(f));
        }
        let shell = ctx.add_shell(comp.clone(), vol >= 0.0);
        if vol >= 0.0 {
            outers.push((shell, bbox, vol));
        } else {
            inners.push((shell, bbox, vol));
        }
    }

    let mut solids = Vec::new();
    for (shell, _bbox, _vol) in &outers {
        let mut voids = Vec::new();
        for (inner, ibbox, _) in &inners {
            if bbox_contains(_bbox, ibbox) {
                voids.push(*inner);
            }
        }
        solids.push(ctx.add_solid(*shell, voids));
    }
    let set = ctx.add_solid_set(solids, 0);
    let _ = tol;
    Ok((ctx, set))
}

fn component_volume(ctx: &Context, faces: &[FaceId]) -> f64 {
    let mut vol = 0.0;
    for &f in faces {
        let face = ctx.face(f);
        let surface = ctx.surface(face.surface);
        let mut area_region = 0.0;
        let mut weighted = Point2::new(0.0, 0.0);
        for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            let pts = loop_points_uv(ctx, *lid);
            let a = polygon_area(&pts).abs();
            if a <= 1e-15 {
                continue;
            }
            let mut cx = 0.0;
            let mut cy = 0.0;
            for i in 0..pts.len() {
                let p = pts[i];
                let q = pts[(i + 1) % pts.len()];
                let cr = p.cross(q);
                cx += (p.u + q.u) * cr;
                cy += (p.v + q.v) * cr;
            }
            let cent = Point2::new(
                cx / (6.0 * polygon_area(&pts)),
                cy / (6.0 * polygon_area(&pts)),
            );
            if ctx.loop_(*lid).is_outer {
                area_region += a;
                weighted = weighted + cent * a;
            } else {
                area_region -= a;
                weighted = weighted - cent * a;
            }
        }
        if area_region.abs() <= 1e-15 {
            continue;
        }
        let centroid = weighted / area_region;
        let p3 = surface.eval(centroid.u, centroid.v);
        let Some(n) = surface.normal(centroid.u, centroid.v) else {
            continue;
        };
        let n = match face.sense {
            FaceSense::Aligned => n,
            FaceSense::AntiAligned => -n,
        };
        let jac = surface
            .du(centroid.u, centroid.v)
            .cross(surface.dv(centroid.u, centroid.v))
            .length();
        vol += area_region * jac * p3.dot(n) / 3.0;
    }
    vol
}

fn loop_points_uv(ctx: &Context, lid: LoopId) -> Vec<Point2> {
    let mut pts = Vec::new();
    for &cid in &ctx.loop_(lid).coedges {
        let c = ctx.coedge(cid);
        let e = ctx.edge(c.edge);
        let curve = ctx.curve2(c.pcurve);
        let n = 16;
        for i in 0..n {
            let f = i as f64 / n as f64;
            let t = match c.orientation {
                Orientation::Forward => e.t0 + (e.t1 - e.t0) * f,
                Orientation::Reverse => e.t1 + (e.t0 - e.t1) * f,
            };
            pts.push(curve.eval(t));
        }
    }
    pts
}

// ---------------------------------------------------------------------------
// Sampling helpers
// ---------------------------------------------------------------------------

fn sample_region(outer: &[Point2], holes: &[Vec<Point2>]) -> Option<Point2> {
    if outer.len() < 3 {
        return None;
    }
    let mut vs: Vec<f64> = outer.iter().map(|p| p.v).collect();
    for h in holes {
        vs.extend(h.iter().map(|p| p.v));
    }
    vs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    vs.dedup();
    if vs.len() < 2 {
        return None;
    }
    let tol = Tolerance::default();
    for w in vs.windows(2) {
        let v = 0.5 * (w[0] + w[1]);
        let mut xs = Vec::new();
        for contour in std::iter::once(outer).chain(holes.iter().map(|h| h.as_slice())) {
            for i in 0..contour.len() {
                let a = contour[i];
                let b = contour[(i + 1) % contour.len()];
                if (a.v > v) != (b.v > v) {
                    let u = a.u + (v - a.v) / (b.v - a.v) * (b.u - a.u);
                    xs.push(u);
                }
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for pair in xs.chunks(2) {
            if pair.len() == 2 {
                let p = Point2::new(0.5 * (pair[0] + pair[1]), v);
                if matches!(
                    pip2d::classify_sampled(
                        p,
                        &[outer.to_vec()]
                            .into_iter()
                            .chain(holes.iter().cloned())
                            .collect::<Vec<_>>(),
                        &tol
                    ),
                    Ok(Containment::Inside)
                ) {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn planes_coincident(a: &Plane, b: &Plane, snap: f64) -> bool {
    let na = a.normal();
    let nb = b.normal();
    let la = na.length();
    let lb = nb.length();
    if la <= 0.0 || lb <= 0.0 {
        return false;
    }
    if na.cross(nb).length() > 1e-9 * la * lb {
        return false;
    }
    let n = na / la;
    (n.dot(b.p0 - a.p0)).abs() <= snap * 10.0
}

fn outward_normal(ctx: &Context, f: FaceId) -> Point3 {
    let face = ctx.face(f);
    let n = ctx
        .surface(face.surface)
        .normal(0.0, 0.0)
        .unwrap_or(Point3::ZERO);
    match face.sense {
        FaceSense::Aligned => n,
        FaceSense::AntiAligned => -n,
    }
}

fn faces_overlap(ctx: &Context, fa: FaceId, fb: FaceId) -> bool {
    // Cheap reject: coplanar faces that cannot meet cannot overlap or abut.
    if !bbox_overlap(&ctx.face_bbox(fa), &ctx.face_bbox(fb), 0.0) {
        return false;
    }
    for (this, other) in [(fa, fb), (fb, fa)] {
        let contours = face_uv_contours(ctx, this);
        let surf = ctx.surface(ctx.face(this).surface);
        let osurf = ctx.surface(ctx.face(other).surface);
        for c in contours {
            // Every sample, not every fourth: coplanar faces that merely abut
            // share only an edge, and a sparse sample can miss it, which would
            // leave the shared crease unmerged (§7.1 face contact).
            for p in c.iter() {
                let p3 = surf.eval(p.u, p.v);
                if let Some(uv) = project_to_surface(osurf, p3)
                    && inside_face(ctx, other, uv)
                {
                    return true;
                }
            }
        }
    }
    false
}

fn point_on_face(ctx: &Context, f: FaceId, p: Point3) -> bool {
    let surf = ctx.surface(ctx.face(f).surface);
    match project_to_surface(surf, p) {
        Some(uv) => inside_face(ctx, f, uv),
        None => false,
    }
}

fn point_in_face_domain(ctx: &Context, face: FaceId, uv: Point2) -> bool {
    matches!(
        pip2d::classify_sampled(uv, &face_uv_contours(ctx, face), &ctx.tolerance),
        Ok(Containment::Inside) | Ok(Containment::OnBoundary)
    )
}

fn surface_point(ctx: &Context, face: FaceId, uv: Point2) -> Point3 {
    ctx.surface(ctx.face(face).surface).eval(uv.u, uv.v)
}

fn project_to_plane(p: &Plane, x: Point3) -> Point2 {
    Point2::new((x - p.p0).dot(p.u_dir), (x - p.p0).dot(p.v_dir))
}

fn bbox_overlap(a: &Aabb, b: &Aabb, margin: f64) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a.max.x + margin >= b.min.x
        && b.max.x + margin >= a.min.x
        && a.max.y + margin >= b.min.y
        && b.max.y + margin >= a.min.y
        && a.max.z + margin >= b.min.z
        && b.max.z + margin >= a.min.z
}

fn aabb_corners(b: &Aabb) -> Vec<Point3> {
    let mut out = Vec::with_capacity(8);
    for &x in &[b.min.x, b.max.x] {
        for &y in &[b.min.y, b.max.y] {
            for &z in &[b.min.z, b.max.z] {
                out.push(Point3::new(x, y, z));
            }
        }
    }
    out
}

fn bbox_contains(outer: &Aabb, inner: &Aabb) -> bool {
    outer.min.x <= inner.min.x + 1e-9
        && outer.min.y <= inner.min.y + 1e-9
        && outer.min.z <= inner.min.z + 1e-9
        && outer.max.x >= inner.max.x - 1e-9
        && outer.max.y >= inner.max.y - 1e-9
        && outer.max.z >= inner.max.z - 1e-9
}

impl Orientation {
    fn flipped(self) -> Self {
        match self {
            Self::Forward => Self::Reverse,
            Self::Reverse => Self::Forward,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::{build_cuboid, build_extrusion};
    use crate::linalg::Mat4;
    use crate::mesher::{MeshParams, mesh_solid_set};
    use crate::path::PathData;

    fn merged_cube_box(
        box_size: (f64, f64, f64),
        xform: Mat4,
    ) -> (Context, SolidSetId, SolidSetId) {
        let a = {
            let mut c = Context::new(Tolerance::default());
            let s = build_cuboid(&mut c, 20.0, 20.0, 20.0, Mat4::identity()).unwrap();
            (c, s)
        };
        let b = {
            let mut c = Context::new(Tolerance::default());
            let (dx, dy, dz) = box_size;
            let s = build_cuboid(&mut c, dx, dy, dz, xform).unwrap();
            (c, s)
        };
        let mut ctx = Context::new(Tolerance::default());
        let ma = ctx.import_context(&a.0);
        let mb = ctx.import_context(&b.0);
        (ctx, ma.solid_set(a.1), mb.solid_set(b.1))
    }

    #[test]
    fn cube_minus_box_matches_analytic_volume() {
        let (ctx, a, b) = merged_cube_box((5.0, 5.0, 10.0), Mat4::translation(0.0, 0.0, 15.0));
        let (ctx, set) = boolean(ctx, a, b, BoolOp::Difference).unwrap();
        let mut ctx = ctx;
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        assert!(mesh.is_watertight(), "not watertight");
        assert!(mesh.is_manifold());
        assert!((mesh.volume() - 7875.0).abs() < 1e-6 * 7875.0);
    }

    #[test]
    fn cube_minus_flush_glyph() {
        let font =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/DejaVuSans.ttf");
        let path = crate::font::glyph_path(&font, 'A').unwrap();
        let path = path.prepare_glyph(20.0, 0.15).unwrap();
        let area = path.area().unwrap().abs();
        let mut ctx = Context::new(Tolerance::default());
        let a = build_cuboid(&mut ctx, 20.0, 20.0, 20.0, Mat4::identity()).unwrap();
        let b = build_extrusion(&mut ctx, &path, 1.0, Mat4::translation(10.0, 10.0, 19.0)).unwrap();
        let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Difference).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        assert!(mesh.is_watertight(), "flush glyph mesh not watertight");
        let expected = 8000.0 - area;
        assert!(
            (mesh.volume() - expected).abs() < 0.01 * expected,
            "volume {} vs {}",
            mesh.volume(),
            expected
        );
    }

    #[test]
    fn cube_minus_poke_glyph() {
        let font =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/DejaVuSans.ttf");
        let path = crate::font::glyph_path(&font, 'A').unwrap();
        let path = path.prepare_glyph(20.0, 0.15).unwrap();
        let area = path.area().unwrap().abs();
        let mut ctx = Context::new(Tolerance::default());
        let a = build_cuboid(&mut ctx, 20.0, 20.0, 20.0, Mat4::identity()).unwrap();
        let b = build_extrusion(&mut ctx, &path, 3.0, Mat4::translation(10.0, 10.0, 19.0)).unwrap();
        let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Difference).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        assert!(mesh.is_watertight(), "poke glyph mesh not watertight");
        let expected = 8000.0 - area;
        assert!(
            (mesh.volume() - expected).abs() < 0.01 * expected,
            "volume {} vs {}",
            mesh.volume(),
            expected
        );
    }

    #[test]
    fn open_paths_are_not_involved() {
        // Guard: an extrusion cube minus a translated extrusion.
        let mut ctx = Context::new(Tolerance::default());
        let path = PathData::new()
            .start_contour(-2.5, -2.5)
            .unwrap()
            .line_to(2.5, -2.5)
            .unwrap()
            .line_to(2.5, 2.5)
            .unwrap()
            .line_to(-2.5, 2.5)
            .unwrap()
            .close()
            .unwrap()
            .finish()
            .unwrap();
        let a = build_cuboid(&mut ctx, 20.0, 20.0, 20.0, Mat4::identity()).unwrap();
        let b =
            build_extrusion(&mut ctx, &path, 10.0, Mat4::translation(10.0, 10.0, 15.0)).unwrap();
        let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Difference).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        assert!(mesh.is_watertight());
        assert!((mesh.volume() - 7875.0).abs() < 1e-6 * 7875.0);
    }

    #[test]
    fn union_overlapping_cubes() {
        let mut ctx = Context::new(Tolerance::default());
        let a = build_cuboid(&mut ctx, 10.0, 10.0, 10.0, Mat4::identity()).unwrap();
        let b = build_cuboid(&mut ctx, 10.0, 10.0, 10.0, Mat4::translation(5.0, 0.0, 0.0)).unwrap();
        let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Union).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = crate::mesher::mesh_solid_set(&ctx, set, &crate::mesher::MeshParams::default())
            .unwrap();
        assert!(mesh.is_watertight(), "union mesh not watertight");
        assert!(mesh.is_manifold(), "union mesh not manifold");
        // Two 1000-cubes overlapping in a 5x10x10 box.
        let expected = 1000.0 + 1000.0 - 500.0;
        assert!(
            (mesh.volume() - expected).abs() < 1e-6 * expected,
            "union volume {} vs {}",
            mesh.volume(),
            expected
        );
    }

    #[test]
    fn difference_overlapping_cubes() {
        let mut ctx = Context::new(Tolerance::default());
        let a = build_cuboid(&mut ctx, 10.0, 10.0, 10.0, Mat4::identity()).unwrap();
        let b = build_cuboid(&mut ctx, 10.0, 10.0, 10.0, Mat4::translation(5.0, 0.0, 0.0)).unwrap();
        let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Difference).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = crate::mesher::mesh_solid_set(&ctx, set, &crate::mesher::MeshParams::default())
            .unwrap();
        assert!(mesh.is_watertight(), "difference mesh not watertight");
        let expected = 500.0;
        assert!(
            (mesh.volume() - expected).abs() < 1e-6 * expected,
            "difference volume {} vs {}",
            mesh.volume(),
            expected
        );
    }

    #[test]
    fn curved_surface_projection_round_trips() {
        use crate::compiler::{build_cone_exact, build_cylinder_exact, build_sphere_exact};
        let mut ctx = Context::new(Tolerance::default());
        let cyl = build_cylinder_exact(&mut ctx, 3.0, 10.0, Mat4::identity()).unwrap();
        let cone = build_cone_exact(&mut ctx, 3.0, 10.0, Mat4::identity()).unwrap();
        let sph = build_sphere_exact(&mut ctx, 5.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        for set in [cyl, cone, sph] {
            for f in ctx.faces_of_set(set) {
                let surface = *ctx.surface(ctx.face(f).surface);
                if matches!(
                    surface,
                    Surface::Cylinder(_) | Surface::Cone(_) | Surface::Sphere(_)
                ) {
                    let (u, v) = surface.domain();
                    let u = if u.1.is_finite() {
                        (u.0 + u.1) * 0.5
                    } else {
                        1.0
                    };
                    let v = (v.0.max(-1.0) + v.1.min(1.0)) * 0.5;
                    let p = surface.eval(u, v);
                    let uv = project_to_surface(&surface, p).unwrap();
                    assert!(
                        surface.eval(uv.u, uv.v).distance(p) < 1e-9,
                        "projection did not round-trip on {}",
                        surface.type_name()
                    );
                }
            }
        }
    }
}
