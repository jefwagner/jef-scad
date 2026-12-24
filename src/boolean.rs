//! Boolean operations: SSI, clipping, edge splitting, uv arrangement, cycle
//! enumeration, classification, and shell reassembly.
//!
//! Tier 1 (M2) implements plane-plane SSI for cuboid-like operands. The
//! pipeline is written around faces/loops rather than special-casing boxes, so
//! M3 can add plane-extrusion SSI.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::brep::{
    CoEdge, CoEdgeId, Context, Curve2Id, EdgeId, FaceId, FaceSense, LoopId, Orientation,
    Provenance, ShellId, SolidId, SolidSetId, SurfaceId, VertexId, classify_edge_between_faces,
    face_uv_contours,
};
use crate::color::Color;
use crate::error::{JefScadError, Result, topology, unsupported};
use crate::geom::{
    Curve2, Curve3, Cylinder, Ellipse3, Plane, Profile2, ProjectSurface, SsiCurve3, SsiKind,
    SsiPcurve2, Surface,
};
use crate::linalg::{Aabb, Point2, Point3};
use crate::pip2d::{self, Containment};
use crate::pis;
use crate::section2d::Section;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NumericEndKind {
    Boundary,
    Singular,
}

#[derive(Clone, Debug)]
struct NumericBranchSegment {
    curve: crate::numeric::NumericCurve,
    start_kind: NumericEndKind,
    end_kind: NumericEndKind,
    start_tangent: Point3,
    end_tangent: Point3,
    start_point: Point3,
    end_point: Point3,
}

/// Boolean of two solid sets.
///
/// Solids of the two operands are partitioned into groups connected by
/// bounding-box overlap. Only groups that contain solids from *both* operands
/// need the full split/classify/reassemble pipeline; the rest are passed
/// through (union keeps them, difference keeps `a`'s and drops `b`'s,
/// intersection drops them). This keeps unrelated solids (e.g. text tools on
/// different faces of a die) from interacting at all, so a failure or
/// tolerance sensitivity in one cut cannot reach another, and avoids
/// classifying faces against solids they cannot touch.
pub fn boolean(
    mut ctx: Context,
    a: SolidSetId,
    b: SolidSetId,
    op: BoolOp,
) -> Result<(Context, SolidSetId)> {
    let a_solids = ctx.solid_set(a).solids.clone();
    let b_solids = ctx.solid_set(b).solids.clone();
    if a_solids.len() + b_solids.len() <= 2
        || !solids_have_reliable_bboxes(&ctx, &a_solids, &b_solids)
    {
        return boolean_in_context(ctx, a, b, op, None);
    }

    let na = a_solids.len();
    let all: Vec<SolidId> = a_solids.iter().chain(b_solids.iter()).copied().collect();
    let bboxes: Vec<Aabb> = all.iter().map(|&sid| solid_bbox(&ctx, sid)).collect();
    let scene = bboxes
        .iter()
        .fold(Aabb::empty(), |acc, bb| acc.union(bb))
        .diagonal()
        .max(crate::tolerance::MIN_SCALE);
    // Same order of magnitude as the boolean's own snap distance, so solids
    // that merely touch (coincident faces) stay in one group.
    let margin = 1e-6 * scene;

    // Union-find over (a solids, then b solids); only a-b overlaps connect.
    let mut parent: Vec<usize> = (0..all.len()).collect();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for i in 0..na {
        for j in na..all.len() {
            if bbox_overlap(&bboxes[i], &bboxes[j], margin) {
                let (ri, rj) = (find(&mut parent, i), find(&mut parent, j));
                if ri != rj {
                    parent[rj] = ri;
                }
            }
        }
    }
    // Groups in order of first appearance, so results are deterministic.
    let mut order: Vec<usize> = Vec::new();
    let mut groups: BTreeMap<usize, (Vec<SolidId>, Vec<SolidId>)> = BTreeMap::new();
    for (idx, &sid) in all.iter().enumerate() {
        let root = find(&mut parent, idx);
        if !groups.contains_key(&root) {
            order.push(root);
        }
        let entry = groups.entry(root).or_default();
        if idx < na {
            entry.0.push(sid);
        } else {
            entry.1.push(sid);
        }
    }
    if order.len() == 1 {
        return boolean_in_context(ctx, a, b, op, None);
    }

    let group_count = order.len();
    let mut out: Vec<SolidId> = Vec::new();
    for (group_index, root) in order.into_iter().enumerate() {
        let (ga, gb) = groups.remove(&root).unwrap_or_default();
        match (ga.is_empty(), gb.is_empty()) {
            (false, false) => {
                let sa = ctx.add_solid_set(ga, 0);
                let sb = ctx.add_solid_set(gb, 0);
                let (next, result) =
                    boolean_in_context(ctx, sa, sb, op, Some((group_index + 1, group_count)))?;
                ctx = next;
                out.extend(ctx.solid_set(result).solids.iter().copied());
            }
            (false, true) => {
                if op != BoolOp::Intersection {
                    out.extend(ga);
                }
            }
            (true, false) => {
                if op == BoolOp::Union {
                    out.extend(gb);
                }
            }
            (true, true) => {}
        }
    }
    let set = ctx.add_solid_set(out, 0);
    Ok((ctx, set))
}

/// Run the core boolean, naming the operation and operand locations in any
/// error so that a failure inside a many-tool engraving can be traced to the
/// tool (and region of the model) that caused it.
fn boolean_in_context(
    mut ctx: Context,
    a: SolidSetId,
    b: SolidSetId,
    op: BoolOp,
    group: Option<(usize, usize)>,
) -> Result<(Context, SolidSetId)> {
    let bbox_of = |ctx: &Context, set: SolidSetId| {
        ctx.solid_set(set)
            .solids
            .iter()
            .fold(Aabb::empty(), |acc, &sid| acc.union(&solid_bbox(ctx, sid)))
    };
    let (bbox_a, bbox_b) = (bbox_of(&ctx, a), bbox_of(&ctx, b));
    let (count_a, count_b) = (ctx.solid_set(a).solids.len(), ctx.solid_set(b).solids.len());
    let context_text = {
        let group_text = match group {
            Some((i, n)) => format!(", independent group {i} of {n}"),
            None => String::new(),
        };
        move || {
            format!(
                " [while computing {op:?}{group_text}: operand A ({count_a} solid(s)) spans {}; \
                 operand B ({count_b} solid(s)) spans {}]",
                fmt_bbox(&bbox_a),
                fmt_bbox(&bbox_b)
            )
        }
    };
    ctx.rebuild_indices();
    let shape_before = shape_counts(&ctx, a);
    boolean_core(ctx, a, b, op)
        .and_then(|(mut result_ctx, result)| {
            ensure_not_silent_noop(&mut result_ctx, b, result, op, shape_before)?;
            Ok((result_ctx, result))
        })
        .map_err(|err| match err {
            JefScadError::InvalidInput(m) => JefScadError::InvalidInput(m + &context_text()),
            JefScadError::Unsupported(m) => JefScadError::Unsupported(m + &context_text()),
            JefScadError::Degenerate(m) => JefScadError::Degenerate(m + &context_text()),
            JefScadError::Topology(m) => JefScadError::Topology(m + &context_text()),
            other => other,
        })
}

/// Topology fingerprint of a solid set: (faces, edges, solids). A boolean that
/// really cuts the minuend adds the tool's boundary, so the fingerprint grows.
fn shape_counts(ctx: &Context, set: SolidSetId) -> (usize, usize, usize) {
    let faces = ctx.faces_of_set(set);
    let mut edges = BTreeSet::new();
    for &f in &faces {
        let face = ctx.face(f);
        for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            for &cid in &ctx.loop_(*lid).coedges {
                edges.insert(ctx.coedge(cid).edge);
            }
        }
    }
    (faces.len(), edges.len(), ctx.solid_set(set).solids.len())
}

/// Guard against a difference that silently did nothing.
///
/// If the subtrahend has a vertex strictly inside the minuend, the cut must add
/// its boundary to the minuend (more faces and edges, or more solids). A result
/// with exactly operand A's fingerprint means the cut was lost (for instance a
/// tool far smaller than the tolerances can resolve), and returning it would
/// hand the caller an uncut solid with no sign of failure. Legitimate no-ops
/// (tool outside, touching, tangent) have no vertex strictly inside, so they
/// pass: only an `Inside` verdict counts, never `OnBoundary`. Intersections are
/// not checked: an intersection can legitimately keep the face count of A.
fn ensure_not_silent_noop(
    ctx: &mut Context,
    b: SolidSetId,
    result: SolidSetId,
    op: BoolOp,
    shape_before: (usize, usize, usize),
) -> Result<()> {
    if op != BoolOp::Difference {
        return Ok(());
    }
    ctx.rebuild_indices();
    if shape_counts(ctx, result) != shape_before {
        return Ok(());
    }
    let tol = ctx.tolerance;
    let mut seen = BTreeSet::new();
    for edge in ctx.edges_of_set(b) {
        for v in [ctx.edge(edge).v0, ctx.edge(edge).v1] {
            if !seen.insert(v) {
                continue;
            }
            let point = ctx.vertex(v).point;
            // A point on a box's side counts as inside or outside as rounding has it
            // (`pis::classify_set` knows the caps' planes only): a tool that touches a wall
            // cuts nothing.
            let on_a_side = || {
                ctx.faces_of_set(result)
                    .into_iter()
                    .any(|f| plane_of(ctx, f).is_some() && point_on_face(ctx, f, point))
            };
            if let Ok(Containment::Inside) = pis::classify_set(point, ctx, result, &tol)
                && !on_a_side()
            {
                return Err(JefScadError::Degenerate(format!(
                    "Difference had no effect although subtracted operand B has a vertex \
                     strictly inside the minuend A at ({:.6e}, {:.6e}, {:.6e}); the tool is \
                     probably too small or thin for the tolerances at this model scale",
                    point.x, point.y, point.z
                )));
            }
        }
    }
    Ok(())
}

/// Bounding box of one solid from its faces' boundary curves.
fn solid_bbox(ctx: &Context, sid: SolidId) -> Aabb {
    let solid = ctx.solid(sid);
    let mut b = Aabb::empty();
    for sh in std::iter::once(&solid.outer).chain(solid.inners.iter()) {
        for &f in &ctx.shell(*sh).faces {
            b = b.union(&ctx.face_bbox(f));
        }
    }
    b
}

/// Face bounding boxes come from boundary curves, which bound a face only when
/// it is ruled between them. Planes and extrusions are; spheres, cones and
/// cylinders may bulge past their boundary, so any such solid disables
/// partitioning and the whole pair goes through the full pipeline.
fn solids_have_reliable_bboxes(ctx: &Context, a: &[SolidId], b: &[SolidId]) -> bool {
    a.iter().chain(b.iter()).all(|&sid| {
        let solid = ctx.solid(sid);
        std::iter::once(&solid.outer)
            .chain(solid.inners.iter())
            .all(|sh| {
                ctx.shell(*sh).faces.iter().all(|&f| {
                    matches!(
                        ctx.surface(ctx.face(f).surface),
                        Surface::Plane(_) | Surface::Extrusion(_)
                    )
                })
            })
    })
}

fn boolean_core(
    mut ctx: Context,
    a: SolidSetId,
    b: SolidSetId,
    op: BoolOp,
) -> Result<(Context, SolidSetId)> {
    let tol = ctx.tolerance;
    ctx.rebuild_indices();
    let a_faces = ctx.faces_of_set(a);
    let b_faces = ctx.faces_of_set(b);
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
        .max(crate::tolerance::MIN_SCALE);
    let snap = crate::tolerance::VERTEX_SNAP_REL * scene_scale;
    ctx.reference_length = ctx.reference_length.max(scene_scale);

    // 1. Edge-face crossings become vertices and split points.
    let a_edges = ctx.edges_of_set(a);
    let b_edges = ctx.edges_of_set(b);
    let mut splits: BTreeMap<EdgeId, Vec<f64>> = BTreeMap::new();
    for (edge, t, p) in edge_face_intersections(&ctx, &a_edges, &b_faces, &tol) {
        if std::env::var("JEF_DEBUG_SPLIT").is_ok() {
            eprintln!("SPLIT A edge {edge:?} t={t} p={p:?}");
        }
        splits.entry(edge).or_default().push(t);
    }
    for (edge, t, p) in edge_face_intersections(&ctx, &b_edges, &a_faces, &tol) {
        if std::env::var("JEF_DEBUG_SPLIT").is_ok() {
            eprintln!("SPLIT B edge {edge:?} t={t} p={p:?}");
        }
        splits.entry(edge).or_default().push(t);
    }
    // Edges of A and B lying in one plane (the rims of flush or stacked faces) cross
    // each other there without crossing a plane: §3.3's edge-edge points.
    let (coplanar_points, shared_corners) = coplanar_edge_crossings(&ctx, &a_faces, &b_faces, snap);
    // Two operands' rims that meet at a corner of both (a pillow stacked on a wavy square
    // with the same four corners) meet at one vertex.
    if !shared_corners.is_empty() {
        weld_coincident_vertices(&mut ctx, &shared_corners, snap);
    }
    for (edge, t, p) in coplanar_points {
        if std::env::var("JEF_DEBUG_SPLIT").is_ok() {
            eprintln!("SPLIT coplanar edge {edge:?} t={t} p={p:?}");
        }
        splits.entry(edge).or_default().push(t);
    }
    // A curved edge crossed by, or lying on, an edge of the other operand anywhere else (a
    // cap's rim on a sphere's equator, a rim over a wall's seam) is split there as well.
    for (edge, t, p) in curved_edge_crossings(&ctx, &a_edges, &b_edges, snap) {
        if std::env::var("JEF_DEBUG_SPLIT").is_ok() {
            eprintln!("SPLIT curved edge {edge:?} t={t} p={p:?}");
        }
        splits.entry(edge).or_default().push(t);
    }
    // Snapping is only needed when a coplanar group will be resolved: it welds
    // shared crossing vertices so the group pass sees one identity. Leaving it
    // off otherwise keeps the curved-boundary paths unchanged.
    let planar_groups = has_straight_coincident_pair(&ctx, a, b, snap);
    let _ = planar_groups;
    split_edges(&mut ctx, &splits, snap, &tol)?;
    ctx.rebuild_indices();
    if std::env::var("JEF_DEBUG_EDGES").is_ok() {
        for (id, e) in ctx.edges() {
            eprintln!(
                "EDGE {id:?} v={:?}->{:?} t=[{},{}] {} p0={:?} p1={:?}",
                e.v0,
                e.v1,
                e.t0,
                e.t1,
                ctx.curve3(e.curve).type_name(),
                ctx.curve3(e.curve).eval(e.t0),
                ctx.curve3(e.curve).eval(e.t1)
            );
        }
    }
    // 2. Surface-surface intersection clipped to both face domains.
    let mut cuts: Vec<CutSeg> = Vec::new();
    let cull_boxes: BTreeMap<FaceId, crate::linalg::Aabb> = a_faces
        .iter()
        .chain(b_faces.iter())
        .map(|&f| (f, cull_bbox(&ctx, f)))
        .collect();
    for &fa in &a_faces {
        for &fb in &b_faces {
            let ba = cull_boxes[&fa];
            let bb = cull_boxes[&fb];
            if !bbox_overlap(&ba, &bb, 1e-9 * scene_scale) {
                continue;
            }
            let surf_a = *ctx.surface(ctx.face(fa).surface);
            let surf_b = *ctx.surface(ctx.face(fb).surface);
            if same_quadric(&surf_a, &surf_b, snap) {
                // The same surface: no transversal intersection. The overlap is
                // resolved as a coincident pair (Phase 4.5).
                continue;
            }
            if let (Some(pa), Some(pb)) = (planar_surface(&surf_a), planar_surface(&surf_b)) {
                let Some((origin, dir)) = plane_plane_line(&pa, &pb, &tol) else {
                    continue;
                };
                let intervals = clip_line_to_faces(&ctx, fa, fb, origin, dir, scene_scale, &tol);
                if std::env::var("JEF_DEBUG").is_ok() {
                    eprintln!("PLPL {fa:?} {fb:?} origin={origin:?} dir={dir:?} ivs={intervals:?}");
                }
                // A cut that runs partly along a boundary edge of either face (a flush
                // face, the inner wall of an L) is split at the boundary vertices on
                // its line, so that each piece either lies on a boundary edge (reused) or
                // crosses the face.
                let line_vertices = vertices_on_line(&ctx, &[fa, fb], origin, dir, snap);
                for (ta, tb) in intervals {
                    let mut ts = vec![ta];
                    ts.extend(
                        line_vertices
                            .iter()
                            .copied()
                            .filter(|&t| t > ta + snap && t < tb - snap),
                    );
                    ts.push(tb);
                    for w in ts.windows(2) {
                        let p0 = origin + dir * w[0];
                        let p1 = origin + dir * w[1];
                        if p0.distance(p1) <= snap * 1e-3 {
                            continue;
                        }
                        add_cut_segment(&mut ctx, fa, fb, p0, p1, snap, &tol, &mut cuts)?;
                    }
                }
            } else if let (Some(pl), Some(ext)) = (planar_surface(&surf_a), extrusion_of(&surf_b)) {
                plane_extrusion_cuts(&mut ctx, fa, fb, &pl, &ext, snap, &mut cuts)?;
            } else if let (Some(pl), Some(ext)) = (planar_surface(&surf_b), extrusion_of(&surf_a)) {
                plane_extrusion_cuts(&mut ctx, fb, fa, &pl, &ext, snap, &mut cuts)?;
            } else if let (Some(pl), Surface::Cylinder(cyl)) = (planar_surface(&surf_a), &surf_b) {
                if pl.normal().dot(cyl.axis).abs() <= PARALLEL_DOT {
                    parallel_plane_cylinder_cuts(
                        &mut ctx, fa, fb, &surf_a, &pl, cyl, snap, &mut cuts,
                    )?;
                } else {
                    if !plane_cylinder_cuts(&mut ctx, fa, fb, &pl, cyl, snap, &mut cuts)? {
                        // The section leaves a face: clip the exact ellipse to both.
                        if let Some(ellipse) = plane_cylinder_ellipse(&pl, cyl) {
                            plane_ellipse_clipped_cuts(
                                &mut ctx, fa, fb, &ellipse, snap, &mut cuts,
                            )?;
                        } else {
                            numeric_ssi_cuts(&mut ctx, fa, fb, &surf_a, &surf_b, snap, &mut cuts)?;
                        }
                    }
                }
            } else if let (Surface::Cylinder(cyl), Some(pl)) = (&surf_a, planar_surface(&surf_b)) {
                if pl.normal().dot(cyl.axis).abs() <= PARALLEL_DOT {
                    parallel_plane_cylinder_cuts(
                        &mut ctx, fb, fa, &surf_b, &pl, cyl, snap, &mut cuts,
                    )?;
                } else {
                    if !plane_cylinder_cuts(&mut ctx, fb, fa, &pl, cyl, snap, &mut cuts)? {
                        if let Some(ellipse) = plane_cylinder_ellipse(&pl, cyl) {
                            plane_ellipse_clipped_cuts(
                                &mut ctx, fb, fa, &ellipse, snap, &mut cuts,
                            )?;
                        } else {
                            numeric_ssi_cuts(&mut ctx, fb, fa, &surf_b, &surf_a, snap, &mut cuts)?;
                        }
                    }
                }
            } else if let (Some(pl), Surface::Cone(cone)) = (planar_surface(&surf_a), &surf_b) {
                if let Some(ellipse) = plane_cone_ellipse(&pl, cone) {
                    plane_ellipse_clipped_cuts(&mut ctx, fa, fb, &ellipse, snap, &mut cuts)?;
                } else if plane_cone_apex_lines(&mut ctx, fa, fb, &pl, cone, snap, &mut cuts)? {
                    // handled as generator lines
                } else {
                    numeric_ssi_cuts(&mut ctx, fa, fb, &surf_a, &surf_b, snap, &mut cuts)?;
                }
            } else if let (Surface::Cone(cone), Some(pl)) = (&surf_a, planar_surface(&surf_b)) {
                if let Some(ellipse) = plane_cone_ellipse(&pl, cone) {
                    plane_ellipse_clipped_cuts(&mut ctx, fb, fa, &ellipse, snap, &mut cuts)?;
                } else if plane_cone_apex_lines(&mut ctx, fb, fa, &pl, cone, snap, &mut cuts)? {
                    // handled as generator lines
                } else {
                    numeric_ssi_cuts(&mut ctx, fb, fa, &surf_b, &surf_a, snap, &mut cuts)?;
                }
            } else if let (Some(pl), Surface::Torus(t)) = (planar_surface(&surf_a), &surf_b) {
                match plane_torus_circles(&pl, t) {
                    Some(circles) => {
                        for circle in circles {
                            plane_ellipse_clipped_cuts(&mut ctx, fa, fb, &circle, snap, &mut cuts)?;
                        }
                    }
                    None => {
                        // Gap 2: a spiric or Villarceau section, marched (spec §3.2,
                        // "Torus and coaxial revolved pairs"). The torus face is
                        // sampled for seeds: it is bounded, the plane face may not be.
                        numeric_ssi_cuts(&mut ctx, fb, fa, &surf_b, &surf_a, snap, &mut cuts)?;
                    }
                }
            } else if let (Surface::Torus(t), Some(pl)) = (&surf_a, planar_surface(&surf_b)) {
                match plane_torus_circles(&pl, t) {
                    Some(circles) => {
                        for circle in circles {
                            plane_ellipse_clipped_cuts(&mut ctx, fb, fa, &circle, snap, &mut cuts)?;
                        }
                    }
                    None => {
                        // Gap 2: a spiric or Villarceau section, marched (spec §3.2,
                        // "Torus and coaxial revolved pairs"). The torus face is
                        // sampled for seeds: it is bounded, the plane face may not be.
                        numeric_ssi_cuts(&mut ctx, fa, fb, &surf_a, &surf_b, snap, &mut cuts)?;
                    }
                }
            } else if let (Some(pl), Surface::Sphere(sph)) = (planar_surface(&surf_a), &surf_b) {
                if let Some(ellipse) = plane_sphere_ellipse(&pl, sph) {
                    plane_ellipse_clipped_cuts(&mut ctx, fa, fb, &ellipse, snap, &mut cuts)?;
                }
            } else if let (Surface::Sphere(sph), Some(pl)) = (&surf_a, planar_surface(&surf_b)) {
                if let Some(ellipse) = plane_sphere_ellipse(&pl, sph) {
                    plane_ellipse_clipped_cuts(&mut ctx, fb, fa, &ellipse, snap, &mut cuts)?;
                }
            } else if let (Some(pl), Surface::Nurbs(e)) = (planar_surface(&surf_a), &surf_b) {
                // gap 4: a plane against an ellipsoid, an elliptic cone or torus
                plane_nurbs_cuts(&mut ctx, fa, fb, &pl, e, &surf_a, &surf_b, snap, &mut cuts)?;
            } else if let (Surface::Nurbs(e), Some(pl)) = (&surf_a, planar_surface(&surf_b)) {
                plane_nurbs_cuts(&mut ctx, fb, fa, &pl, e, &surf_b, &surf_a, snap, &mut cuts)?;
            } else if let (Some((_, _, da)), Some((_, _, db))) =
                (conic_wall_of(&surf_a), conic_wall_of(&surf_b))
                && da.cross(db).length() <= 1e-9
                && (matches!(surf_a, Surface::Extrusion(_))
                    || matches!(surf_b, Surface::Extrusion(_)))
            {
                parallel_wall_rulings(&mut ctx, fa, fb, &surf_a, &surf_b, snap, &mut cuts)?;
            } else if let (Surface::Sphere(sa), Surface::Sphere(sb)) = (&surf_a, &surf_b) {
                if let Some(circle) = sphere_sphere_circle(sa, sb) {
                    sphere_sphere_cuts(&mut ctx, fa, fb, &circle, snap, &mut cuts)?;
                }
            } else if let (Surface::Cylinder(ca), Surface::Cylinder(cb)) = (&surf_a, &surf_b)
                && ca.axis.cross(cb.axis).length() <= 1e-9
            {
                parallel_cylinder_cuts(&mut ctx, fa, fb, ca, cb, snap, &mut cuts)?;
            } else if let (Some(da), Some(db)) = (ruling_dir(&surf_a), ruling_dir(&surf_b))
                && da.cross(db).length() <= 1e-9 * da.length() * db.length()
            {
                parallel_ruled_cuts(&mut ctx, fa, fb, &surf_a, &surf_b, snap, &mut cuts)?;
            } else if let Some(circles) = coaxial_revolved_circles(&surf_a, &surf_b, snap) {
                if std::env::var("JEF_DEBUG").is_ok() {
                    eprintln!("COAXIAL {fa:?} {fb:?} circles={circles:?}");
                }
                for circle in circles {
                    sphere_sphere_cuts(&mut ctx, fa, fb, &circle, snap, &mut cuts)?;
                }
            } else if let Some(ellipses) = affine_coaxial_sections(&surf_a, &surf_b, snap) {
                // Gap 4 run 2: the images of coaxial revolved surfaces under one affine
                // map meet in the images of the coaxial pair's circles (spec §3.2,
                // "Affinely coaxial pairs").
                for ellipse in ellipses {
                    sphere_sphere_cuts(&mut ctx, fa, fb, &ellipse, snap, &mut cuts)?;
                }
            } else if matches!(
                surf_a,
                Surface::Cylinder(_) | Surface::Cone(_) | Surface::Sphere(_)
            ) && matches!(
                surf_b,
                Surface::Cylinder(_) | Surface::Cone(_) | Surface::Sphere(_)
            ) {
                numeric_ssi_cuts(&mut ctx, fa, fb, &surf_a, &surf_b, snap, &mut cuts)?;
            } else if curved_wall_pair(&surf_a, &surf_b) {
                // Gap 1: a curved extrusion wall against a cylinder, cone or sphere
                // (spec §3.2, "Curved extrusion walls"). Parallel walls were taken
                // above; the marcher measures the wall in its cross-section.
                numeric_ssi_cuts(&mut ctx, fa, fb, &surf_a, &surf_b, snap, &mut cuts)?;
            } else if nurbs_curved_pair(&surf_a, &surf_b) {
                // Gap 4: an ellipsoid or elliptic cone against a curved surface, marched
                // through its implicit equation (no per-pair code; spec §3.2, "The
                // ellipsoid", "The elliptic cone and torus").
                numeric_ssi_cuts(&mut ctx, fa, fb, &surf_a, &surf_b, snap, &mut cuts)?;
            } else {
                // Named, so that the error says which pair (an elliptic torus against a
                // curved surface that is not affinely coaxial with it, say).
                return unsupported(format!(
                    "boolean: unsupported surface pair ({} and {})",
                    surf_a.type_name(),
                    surf_b.type_name()
                ));
            }
        }
    }
    if std::env::var("JEF_DEBUG").is_ok() {
        for c in &cuts {
            let e = *ctx.edge(c.edge);
            let cv = ctx.curve3(e.curve);
            eprintln!(
                "CUT edge {:?} v {:?}->{:?} {:?}..{:?} curve {} faces {:?}",
                c.edge,
                e.v0,
                e.v1,
                cv.eval(e.t0),
                cv.eval(e.t1),
                ctx.curve3(ctx.edge(c.edge).curve).type_name(),
                c.face_pcurves
                    .iter()
                    .map(|(f, pc)| (*f, ctx.curve2(*pc).type_name()))
                    .collect::<Vec<_>>()
            );
        }
    }
    // A cut that ends where both operands have a vertex (a box's corner on a sphere's
    // equator or pole) must connect to both of their edges there.
    weld_vertices_at_cut_ends(&mut ctx, &a_faces, &b_faces, &mut cuts, snap)?;
    // A cut that ends inside another cut of a face they share (a tangent ruling
    // ending on the section circle that touches the rim there) splits it: the
    // face's arrangement needs the vertex on both.
    split_cuts_at_cut_ends(&mut ctx, &mut cuts, snap);
    use_operand_edges_for_cuts(&mut ctx, &a_faces, &b_faces, &mut cuts)?;
    // Split every face boundary at cut endpoints. Numeric arcs terminate on
    // seams and cap rims here; the analytic cuts may also have endpoints that
    // were not discovered by edge-face intersection.
    let mut boundary_points: Vec<(FaceId, Vec<Point3>)> = Vec::new();
    for c in &cuts {
        let e = *ctx.edge(c.edge);
        let curve = ctx.curve3(e.curve);
        let p0 = curve.eval(e.t0);
        let p1 = curve.eval(e.t1);
        for &(f, _) in &c.face_pcurves {
            if let Some((_, pts)) = boundary_points.iter_mut().find(|(ff, _)| *ff == f) {
                pts.push(p0);
                pts.push(p1);
            } else {
                boundary_points.push((f, vec![p0, p1]));
            }
        }
    }
    for (f, points) in boundary_points {
        split_face_boundary_at_many(&mut ctx, f, &points, snap, &tol)?;
    }
    follow_split_edges(&mut ctx, &a_faces, &b_faces, &mut cuts);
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
            let straight = face_is_straight(&ctx, fa) && face_is_straight(&ctx, fb);
            // A curved pair keeps the first partner only. A straight face can be flush
            // with several faces of the other operand (a cutter face along two separate
            // walls of a T).
            if !straight && pairs.iter().any(|(f, _, _)| *f == fb) {
                continue;
            }
            pairs.push((fb, fa, aligned));
            if !straight {
                break;
            }
        }
    }
    let multi: std::collections::HashSet<usize> = {
        let mut count: BTreeMap<usize, usize> = BTreeMap::new();
        for (fb, fa, _) in &pairs {
            *count.entry(fb.0).or_default() += 1;
            *count.entry(fa.0).or_default() += 1;
        }
        count
            .into_iter()
            .filter(|&(_, n)| n > 1)
            .map(|(f, _)| f)
            .collect()
    };

    // Whether the operands share any positive-area coplanar patch. Abutting
    // coplanar faces may only be merged when they do: with curve/point contact
    // merging them would glue the two solids into one shell.
    let area_contact = pairs.iter().any(|(fb, fa, _)| {
        face_is_straight(&ctx, *fa)
            && face_is_straight(&ctx, *fb)
            && pair_overlap_area(&ctx, *fa, *fb, &tol) > positive_overlap_area(&ctx, *fa, *fb)
    });
    // The corners of two operands' coplanar faces that land on each other are one vertex:
    // the edges the faces of both operands share must be shared edges.
    {
        let mut among: Vec<VertexId> = Vec::new();
        for (fb, fa, _) in &pairs {
            if face_is_straight(&ctx, *fa)
                && face_is_straight(&ctx, *fb)
                && pair_overlap_area(&ctx, *fa, *fb, &tol) > positive_overlap_area(&ctx, *fa, *fb)
            {
                for f in [*fa, *fb] {
                    let face = ctx.face(f);
                    for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
                        for &cid in &ctx.loop_(*lid).coedges {
                            let e = ctx.edge(ctx.coedge(cid).edge);
                            among.push(e.v0);
                            among.push(e.v1);
                        }
                    }
                }
            }
        }
        if !among.is_empty() {
            weld_coincident_vertices(&mut ctx, &among, snap);
            let faces: Vec<FaceId> = a_faces.iter().chain(b_faces.iter()).copied().collect();
            weld_duplicate_edges(&mut ctx, &faces, &mut cuts, &among, snap)?;
            ctx.rebuild_indices();
        }
    }
    // The faces that two or more pairs would resolve: one that overlaps a face of the other
    // operand and abuts another, or abuts two. Merging an abutting pair takes each of its
    // faces whole, so neither may be resolved elsewhere as well.
    let shared: std::collections::HashSet<usize> = {
        let mut count: BTreeMap<usize, usize> = BTreeMap::new();
        for &(fb, fa, aligned) in &pairs {
            let abutting = face_is_straight(&ctx, fa)
                && face_is_straight(&ctx, fb)
                && pair_overlap_area(&ctx, fa, fb, &tol) <= positive_overlap_area(&ctx, fa, fb);
            // `merge_coplanar_group` leaves the other abutting pairs alone
            if !abutting || (aligned && area_contact) {
                *count.entry(fb.0).or_default() += 1;
                *count.entry(fa.0).or_default() += 1;
            }
        }
        count
            .into_iter()
            .filter(|&(_, n)| n > 1)
            .map(|(f, _)| f)
            .collect()
    };
    let mut merged_faces: Vec<FaceId> = Vec::new();
    let mut dropped: Vec<FaceId> = Vec::new();
    let mut coincident_b: Vec<FaceId> = Vec::new();
    let mut coincident_a: Vec<(FaceId, FaceId, bool)> = Vec::new();
    let mut overlap_rules: Vec<OverlapRule> = Vec::new();
    let mut skipped: Vec<FaceId> = Vec::new();
    for (fb, fa, aligned) in pairs {
        if face_is_straight(&ctx, fa)
            && face_is_straight(&ctx, fb)
            && pair_overlap_area(&ctx, fa, fb, &tol) > positive_overlap_area(&ctx, fa, fb)
            && (multi.contains(&fa.0)
                || multi.contains(&fb.0)
                || remainder_inside_other(&ctx, fa, fb, &cuts, a, b, &tol)?)
        {
            // The part of a face outside the other face's outline lies inside the other
            // solid (a non-convex operand, a cutter that crosses the interior): the
            // whole-face outline algebra would drop or keep it wrongly. The faces are
            // split by the cuts along the other operand's walls, so every cell lies wholly
            // on or off the other face: apply the §7.1 table per cell.
            overlap_rules.push(partial_cell_rule(fa, fb, op, aligned));
            continue;
        }
        if !(face_is_straight(&ctx, fa) && face_is_straight(&ctx, fb))
            && match footprint_relation(&ctx, fa, fb) {
                Footprints::Partial => true,
                Footprints::Touch => false,
                // one outline inside the other: the faces are resolved whole, unless a face
                // also crosses the other solid's interior outside the overlap (a cutter
                // flush with a sweep's end cap that cuts through the rest of it)
                _ => remainder_inside_other(&ctx, fa, fb, &cuts, a, b, &tol)?,
            }
        {
            // Two coplanar faces, at least one with a curved outline, that overlap only
            // partly: each is cut along the other solid's walls, so every cell lies wholly
            // on or off the other face and the §7.1 table applies per cell.
            overlap_rules.push(partial_cell_rule(fa, fb, op, aligned));
            continue;
        }
        if aligned
            && area_contact
            && face_is_straight(&ctx, fa)
            && face_is_straight(&ctx, fb)
            && pair_overlap_area(&ctx, fa, fb, &tol) <= positive_overlap_area(&ctx, fa, fb)
            && (shared.contains(&fa.0)
                || shared.contains(&fb.0)
                || remainder_inside_other(&ctx, fa, fb, &cuts, a, b, &tol)?)
        {
            // Two faces that only share a border, of which one also runs into the other solid
            // (a bar through the wall that the neighbour is flush with), or is resolved
            // against another face: no whole face can be kept. Both stay, cut by the other
            // operand's walls, and each cell is classified by itself.
            continue;
        }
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
        } else if matches!((op, aligned), (BoolOp::Difference, true)) {
            coincident_b.push(fb);
            coincident_a.push((fb, fa, aligned));
        } else if op == BoolOp::Union
            && aligned
            && footprint_relation(&ctx, fa, fb) == Footprints::Touch
            && (rim_lies_on(&ctx, fb, fa, snap) || rim_lies_on(&ctx, fa, fb, snap))
        {
            // Same-side coplanar faces that only touch, one filling a hole of the other
            // (a peg's cap flush in the mouth of its hole): both stay, and their
            // coincident rims become one edge between them.
            if rim_lies_on(&ctx, fb, fa, snap) {
                weld_equal_rims(&mut ctx, fa, fb, snap, true, false)?;
            } else {
                weld_equal_rims(&mut ctx, fb, fa, snap, true, false)?;
            }
        } else if let Some((rule, skip, weld)) =
            curved_overlap_rule(&ctx, fa, fb, aligned, op, false)?
        {
            if let Some(partial) = weld {
                weld_equal_rims(&mut ctx, fa, fb, snap, false, partial)?;
            }
            overlap_rules.push(rule);
            skipped.extend(skip);
        }
    }
    // Faces on the same quadric surface (a coaxial equal-radius cylinder, an
    // identical sphere or cone): the same table of rules as for coplanar faces.
    for &fb in &b_faces {
        for &fa in &a_faces {
            let (sa, sb) = (
                *ctx.surface(ctx.face(fa).surface),
                *ctx.surface(ctx.face(fb).surface),
            );
            if !same_quadric(&sa, &sb, snap) {
                continue;
            }
            let rel = footprint_relation(&ctx, fa, fb);
            if rel == Footprints::Touch {
                continue;
            }
            let Some(&probe) = boundary_points_3d(&ctx, fb).first() else {
                continue;
            };
            let (Some(na), Some(nb)) = (
                outward_normal_at(&ctx, fa, probe),
                outward_normal_at(&ctx, fb, probe),
            ) else {
                continue;
            };
            let aligned = na.dot(nb) > 0.0;
            if matches!((op, aligned), (BoolOp::Difference, true)) {
                coincident_b.push(fb);
                coincident_a.push((fb, fa, aligned));
            } else if let Some((rule, skip, _)) =
                curved_overlap_rule(&ctx, fa, fb, aligned, op, true)?
            {
                overlap_rules.push(rule);
                skipped.extend(skip);
            }
        }
    }
    if !dropped.is_empty() {
        ctx.rebuild_indices();
    }

    // 3. Per-face arrangements and candidate cells.
    let mut candidates: Vec<Candidate> = Vec::new();
    for &f in a_faces.iter().chain(b_faces.iter()) {
        if coincident_b.contains(&f) || dropped.contains(&f) || skipped.contains(&f) {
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
        let mut cs = split_face_candidates(&ctx, f, &face_cuts, from_b, &tol)?;
        if std::env::var("JEF_DEBUG").is_ok() {
            eprintln!(
                "SPLIT {f:?} cuts={} -> {} candidates",
                face_cuts.len(),
                cs.len()
            );
        }
        candidates.append(&mut cs);
    }

    // 4. Classify and keep.
    let mut kept: Vec<Candidate> = Vec::new();
    'candidates: for c in candidates {
        let sample = match sample_region(&c.outer_pts, &c.hole_pts) {
            Some(s) => s,
            None => {
                if std::env::var("JEF_DEBUG").is_ok() {
                    eprintln!(
                        "DROP no sample {:?} outer={} holes={}",
                        c.parent,
                        c.outer_pts.len(),
                        c.hole_pts.len()
                    );
                }
                continue;
            }
        };
        if !point_in_face_domain(&ctx, c.parent, sample) {
            if std::env::var("JEF_DEBUG").is_ok() {
                eprintln!(
                    "DROP domain {:?} {sample:?} outer={} holes={:?} first={:?}",
                    c.parent,
                    c.outer_pts.len(),
                    c.hole_pts.iter().map(|h| h.len()).collect::<Vec<_>>(),
                    c.outer_pts.iter().take(3).collect::<Vec<_>>()
                );
            }
            continue;
        }
        let p3 = surface_point(&ctx, c.parent, sample);
        let mut keep_without_classifying = false;
        for rule in &overlap_rules {
            let (own, other, action) = if c.from_b {
                (rule.fb, rule.fa, rule.b)
            } else {
                (rule.fa, rule.fb, rule.a)
            };
            if c.parent != own || !point_on_face(&ctx, other, p3) {
                continue;
            }
            match action {
                Some(OverlapAction::Drop) => {
                    if std::env::var("JEF_DEBUG").is_ok() {
                        eprintln!("DROP overlap {:?} on {other:?}", c.parent);
                    }
                    continue 'candidates;
                }
                Some(OverlapAction::Keep) => keep_without_classifying = true,
                None => {}
            }
        }
        if keep_without_classifying {
            kept.push(c);
            continue;
        }
        if !c.from_b {
            for (fb, _fa, aligned) in &coincident_a {
                if point_on_face(&ctx, *fb, p3) {
                    match op {
                        BoolOp::Difference if *aligned => {
                            if std::env::var("JEF_DEBUG").is_ok() {
                                eprintln!("DROP coincident {:?} on {fb:?}", c.parent);
                            }
                            continue 'candidates;
                        }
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
        let mut containment = pis::classify_set(p3, &ctx, other_set, &tol)?;
        if containment == Containment::OnBoundary {
            // The representative point can lie exactly on the other solid's
            // boundary (the centre of a cap that a tangent cylinder's rim passes
            // through): any other point of the same region classifies it.
            for alt in sample_region_candidates(&c.outer_pts, &c.hole_pts)
                .into_iter()
                .skip(1)
                .take(24)
            {
                if !point_in_face_domain(&ctx, c.parent, alt) {
                    continue;
                }
                let q3 = surface_point(&ctx, c.parent, alt);
                let alt_containment = pis::classify_set(q3, &ctx, other_set, &tol)?;
                if alt_containment != Containment::OnBoundary {
                    containment = alt_containment;
                    break;
                }
            }
        }
        if containment == Containment::OnBoundary {
            if std::env::var("JEF_DEBUG").is_ok() {
                eprintln!(
                    "ONBOUND parent {:?} sample {sample:?} p3 {p3:?} from_b {}",
                    c.parent, c.from_b
                );
            }
            return topology("classification sample lies on the other solid's boundary");
        }
        let inside = containment == Containment::Inside;
        if std::env::var("JEF_DEBUG").is_ok() {
            eprintln!(
                "CAND {:?} {} from_b={} sample={sample:?} p3=({:.2},{:.2},{:.2}) {:?}",
                c.parent,
                ctx.surface(c.surface).type_name(),
                c.from_b,
                p3.x,
                p3.y,
                p3.z,
                containment
            );
        }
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
        new_faces.push(ctx.add_face_with_color(
            c.surface,
            outer,
            inners,
            c.sense,
            c.provenance,
            c.color.clone(),
        ));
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
                    if std::env::var("JEF_DEBUG_ORIENT").is_ok() {
                        eprintln!("  ORIENT {f:?} edge {e} {:?}", ctx.coedge(cid).orientation);
                    }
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
    reassemble(ctx, new_faces, snap, &tol)
}

// ---------------------------------------------------------------------------
// Edge-face intersections
// ---------------------------------------------------------------------------

/// Merge the vertices `among` that are at the same position (within `snap`) into the
/// lowest-numbered one. A corner of one operand that lands on a corner of the other (a flush cutter, a
/// shared step) otherwise stays two vertices, and every edge that should be shared
/// between faces of the two operands is then two edges.
fn weld_coincident_vertices(ctx: &mut Context, among: &[VertexId], snap: f64) {
    let mut pts: Vec<(VertexId, Point3)> =
        among.iter().map(|&id| (id, ctx.vertex(id).point)).collect();
    pts.sort_by_key(|p| p.0.0);
    pts.dedup_by_key(|p| p.0);
    pts.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
    let mut canon: std::collections::HashMap<usize, VertexId> = std::collections::HashMap::new();
    for i in 0..pts.len() {
        let (idi, pi) = pts[i];
        for &(idj, pj) in &pts[i + 1..] {
            if pj.x - pi.x > snap {
                break;
            }
            if pi.distance(pj) <= snap {
                let root = |m: &std::collections::HashMap<usize, VertexId>, v: VertexId| {
                    let mut v = v;
                    while let Some(&n) = m.get(&v.0) {
                        v = n;
                    }
                    v
                };
                let (ri, rj) = (root(&canon, idi), root(&canon, idj));
                if ri != rj {
                    let (lo, hi) = if ri.0 < rj.0 { (ri, rj) } else { (rj, ri) };
                    canon.insert(hi.0, lo);
                }
            }
        }
    }
    if canon.is_empty() {
        return;
    }
    let root = |v: VertexId| {
        let mut v = v;
        while let Some(&n) = canon.get(&v.0) {
            v = n;
        }
        v
    };
    let ids: Vec<EdgeId> = ctx.edges().map(|(id, _)| id).collect();
    for id in ids {
        let (v0, v1) = {
            let e = ctx.edge(id);
            (root(e.v0), root(e.v1))
        };
        let e = ctx.edge_mut(id);
        e.v0 = v0;
        e.v1 = v1;
    }
}

/// Weld the operands' coincident vertices at the ends of the cuts. A vertex found for a cut's
/// end is one of the vertices at that point: when both operands have one there, the cut would
/// connect to only one operand's edges, and the other operand's face would not be split.
/// Vertices that no cut reaches (solids that only touch at a corner) stay separate.
fn weld_vertices_at_cut_ends(
    ctx: &mut Context,
    a_faces: &[FaceId],
    b_faces: &[FaceId],
    cuts: &mut [CutSeg],
    snap: f64,
) -> Result<()> {
    let mut ends: BTreeSet<usize> = BTreeSet::new();
    for c in cuts.iter() {
        let e = ctx.edge(c.edge);
        ends.extend([e.v0.0, e.v1.0]);
    }
    let mut by_x: Vec<(f64, VertexId)> = ends
        .iter()
        .map(|&v| (ctx.vertex(VertexId(v)).point.x, VertexId(v)))
        .collect();
    by_x.sort_by(|p, q| p.0.total_cmp(&q.0));
    let faces: Vec<FaceId> = a_faces.iter().chain(b_faces).copied().collect();
    let mut among: BTreeSet<usize> = BTreeSet::new();
    for &f in &faces {
        for eid in face_boundary_edges(ctx, f) {
            let e = ctx.edge(eid);
            for v in [e.v0, e.v1] {
                let p = ctx.vertex(v).point;
                let first = by_x.partition_point(|(x, _)| *x < p.x - snap);
                for &(x, end) in &by_x[first..] {
                    if x > p.x + snap {
                        break;
                    }
                    if end != v && ctx.vertex(end).point.distance(p) <= snap {
                        among.extend([v.0, end.0]);
                    }
                }
            }
        }
    }
    if among.is_empty() {
        return Ok(());
    }
    let among: Vec<VertexId> = among.into_iter().map(VertexId).collect();
    weld_coincident_vertices(ctx, &among, snap);
    weld_duplicate_edges(ctx, &faces, cuts, &among, snap)?;
    ctx.rebuild_indices();
    Ok(())
}

/// After vertices were welded, two straight edges can join the same two vertices along
/// the same segment (a corner edge of one operand and the piece of the other operand's
/// edge it lies on). Keep the lower-numbered edge and point every coedge and cut that used
/// the other at it, with pcurves recomputed for the kept edge.
fn weld_duplicate_edges(
    ctx: &mut Context,
    faces: &[FaceId],
    cuts: &mut [CutSeg],
    among: &[VertexId],
    snap: f64,
) -> Result<()> {
    let near: std::collections::HashSet<usize> = among.iter().map(|v| v.0).collect();
    let mut groups: BTreeMap<(usize, usize), Vec<EdgeId>> = BTreeMap::new();
    for (id, e) in ctx.edges() {
        if e.v0 == e.v1 || !matches!(ctx.curve3(e.curve), Curve3::Line(_)) {
            continue;
        }
        if near.contains(&e.v0.0) || near.contains(&e.v1.0) {
            groups
                .entry((e.v0.0.min(e.v1.0), e.v0.0.max(e.v1.0)))
                .or_default()
                .push(id);
        }
    }
    let mut remap: BTreeMap<usize, EdgeId> = BTreeMap::new();
    for ids in groups.values() {
        let mut kept: Vec<EdgeId> = Vec::new();
        for &id in ids {
            let e = *ctx.edge(id);
            let mid = ctx.curve3(e.curve).eval(0.5 * (e.t0 + e.t1));
            let same = kept.iter().copied().find(|&k| {
                let ke = *ctx.edge(k);
                ctx.curve3(ke.curve)
                    .eval(0.5 * (ke.t0 + ke.t1))
                    .distance(mid)
                    <= snap
            });
            match same {
                Some(k) => {
                    remap.insert(id.0, k);
                }
                None => kept.push(id),
            }
        }
    }
    if remap.is_empty() {
        return Ok(());
    }
    for &f in faces {
        let face = ctx.face(f).clone();
        for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            for cid in ctx.loop_(*lid).coedges.clone() {
                let ce = *ctx.coedge(cid);
                let Some(&k) = remap.get(&ce.edge.0) else {
                    continue;
                };
                let (old, new) = (*ctx.edge(ce.edge), *ctx.edge(k));
                let same_dir = old.v0 == new.v0;
                let orientation = match (ce.orientation, same_dir) {
                    (o, true) => o,
                    (Orientation::Forward, false) => Orientation::Reverse,
                    (Orientation::Reverse, false) => Orientation::Forward,
                };
                let pcurve = pcurve_in_place_of(ctx, k, f, ce.edge, ce.pcurve)?;
                let c = ctx.coedge_mut(cid);
                c.edge = k;
                c.orientation = orientation;
                c.pcurve = pcurve;
            }
        }
    }
    for cut in cuts.iter_mut() {
        if let Some(&k) = remap.get(&cut.edge.0) {
            let old = cut.edge;
            cut.edge = k;
            for (f, pc) in &mut cut.face_pcurves {
                *pc = pcurve_in_place_of(ctx, k, *f, old, *pc)?;
            }
        }
    }
    Ok(())
}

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
            // A distance within rounding of the plane is zero: an edge lying in the
            // plane (a cap's rim on the coplanar face of the other operand, in a rotated
            // frame) would otherwise cross it at every sign flip of the noise.
            let band = 1e-10 * curve.bbox().diagonal().max(crate::tolerance::MIN_SCALE);
            let f = |t: f64| {
                let d = n.dot(curve.eval(t) - plane.p0);
                if d.abs() <= band { 0.0 } else { d }
            };
            let mut ts = Vec::new();
            match curve {
                Curve3::Line(_) => {
                    let f0 = f(e.t0);
                    let f1 = f(e.t1);
                    if f0 != 0.0 && f1 != 0.0 && (f0 > 0.0) != (f1 > 0.0) {
                        let t = e.t0 + (e.t1 - e.t0) * (f0 / (f0 - f1));
                        ts.push(t);
                    }
                }
                _ => {
                    const N: usize = 64;
                    let vals: Vec<f64> = (0..=N)
                        .map(|i| f(e.t0 + (e.t1 - e.t0) * i as f64 / N as f64))
                        .collect();
                    for i in 1..=N {
                        let (prev, val) = (vals[i - 1], vals[i]);
                        let (prev_t, t) = (
                            e.t0 + (e.t1 - e.t0) * (i - 1) as f64 / N as f64,
                            e.t0 + (e.t1 - e.t0) * i as f64 / N as f64,
                        );
                        if val == 0.0 {
                            // a crossing exactly at a sample (a circle through a plane at its
                            // middle sample): count it once, at the first zero of a run, when
                            // the signs on the two sides differ (a touch or an edge lying in
                            // the plane is not a crossing)
                            if i < N && prev != 0.0 {
                                let before = prev;
                                let after = vals[i + 1..].iter().copied().find(|v| *v != 0.0);
                                if after.is_some_and(|a| a * before < 0.0) {
                                    ts.push(t);
                                }
                            }
                        } else if prev != 0.0 && prev * val < 0.0 {
                            // The band decides whether the edge crosses; the crossing
                            // itself is the root of the raw distance. Bisecting the
                            // banded one stops at the band's edge, which a shallow
                            // crossing moves along the edge by the band over the
                            // crossing angle's sine (~1e-9: off the vertex snap of
                            // the other cuts through the same point).
                            let raw = |t: f64| n.dot(curve.eval(t) - plane.p0);
                            let mut lo = prev_t;
                            let mut hi = t;
                            let flo = prev;
                            for _ in 0..70 {
                                let mid = 0.5 * (lo + hi);
                                let fm = raw(mid);
                                if flo * fm <= 0.0 {
                                    hi = mid;
                                } else {
                                    lo = mid;
                                }
                            }
                            ts.push(0.5 * (lo + hi));
                        }
                    }
                }
            }
            for t in ts {
                let edge_len = (e.t1 - e.t0).abs().max(1e-12);
                if (t - e.t0).abs() <= 1e-9 * edge_len || (t - e.t1).abs() <= 1e-9 * edge_len {
                    continue;
                }
                let p = curve.eval(t);
                // The containment test runs in the face's *natural* uv. A
                // planar ruled face (line extrusion) is a plane here, but its
                // natural u is the normalized segment parameter, not world
                // distance, so projecting with the plane frame mixes units and
                // lets crossings far outside a small face test as inside.
                let Some(uv) = project_to_surface(ctx.surface(ctx.face(fid).surface), p) else {
                    continue;
                };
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

/// The boundary edges of a face (pole self-loops left out).
fn face_boundary_edges(ctx: &Context, f: FaceId) -> Vec<EdgeId> {
    let face = ctx.face(f);
    let mut out: Vec<EdgeId> = Vec::new();
    for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
        for &cid in &ctx.loop_(*lid).coedges {
            let eid = ctx.coedge(cid).edge;
            let e = ctx.edge(eid);
            if e.v0 != e.v1 && !out.contains(&eid) {
                out.push(eid);
            }
        }
    }
    out
}

/// The point of the edge's piece of curve nearest `p`: `(t, distance)`, with `t`
/// inside the edge's own range (a split edge is a sub-range of its curve, which
/// `Curve3::closest_point` doesn't know).
fn closest_on_edge(curve: &Curve3, t0: f64, t1: f64, p: Point3) -> (f64, f64) {
    const N: usize = 32;
    let (lo, hi) = (t0.min(t1), t0.max(t1));
    let mut best = (lo, f64::INFINITY);
    for k in 0..=N {
        let t = lo + (hi - lo) * k as f64 / N as f64;
        let d = curve.eval(t).distance(p);
        if d < best.1 {
            best = (t, d);
        }
    }
    let mut t = best.0;
    for _ in 0..30 {
        let d = curve.dt(t);
        let dd = d.dot(d);
        if dd <= 0.0 {
            break;
        }
        let step = (curve.eval(t) - p).dot(d) / dd;
        let next = (t - step).clamp(lo, hi);
        if (next - t).abs() <= 1e-15 * (hi - lo).max(1.0) {
            t = next;
            break;
        }
        t = next;
    }
    (t, curve.eval(t).distance(p))
}

/// The pcurve on `f` of the straight edge `new`, which takes the place of its coincident twin
/// `old` there. On a surface with an angular `u` the projection knows the angle only modulo
/// 2 pi, and the face may lie on another branch (the seam of a cylinder's second half is at
/// 2 pi, not 0): stay on the branch of `old`'s pcurve.
fn pcurve_in_place_of(
    ctx: &mut Context,
    new: EdgeId,
    f: FaceId,
    old: EdgeId,
    old_pcurve: Curve2Id,
) -> Result<Curve2Id> {
    let pc = pcurve_for_edge_on_face(ctx, new, f)?;
    let surface = *ctx.surface(ctx.face(f).surface);
    if !periodic_u(&surface) {
        return Ok(pc);
    }
    let e = ctx.edge(old);
    // a straight edge on such a surface is a ruling, of constant `u`
    let u = ctx.curve2(old_pcurve).eval(0.5 * (e.t0 + e.t1)).u;
    let tau = std::f64::consts::TAU;
    let line = ctx.curve2(pc);
    let (d0, d1) = line.domain();
    let on_branch = |q: Point2| Point2::new(q.u + tau * ((u - q.u) / tau).round(), q.v);
    let (q0, q1) = (on_branch(line.eval(d0)), on_branch(line.eval(d1)));
    Ok(ctx.add_curve2(Curve2::line(q0, q1)))
}

/// Edge-edge points (§3.3) between the boundaries of coplanar faces of the two
/// operands: a flush cap's or a stacked face's rim crosses the other's rim in their
/// common plane, where no edge crosses a plane and edge-face intersection finds
/// nothing. Each crossing splits both edges, and an endpoint of one edge on the
/// interior of the other splits that edge, so every rim piece lies wholly inside or
/// outside the other face and the pieces share vertices: `(edge, t, point)`.
///
/// Two edges on one carrier (equal rims, collinear sides) overlap along a range; only
/// their endpoints split them.
fn coplanar_edge_crossings(
    ctx: &Context,
    a_faces: &[FaceId],
    b_faces: &[FaceId],
    snap: f64,
) -> (Vec<(EdgeId, f64, Point3)>, Vec<VertexId>) {
    let mut out: Vec<(EdgeId, f64, Point3)> = Vec::new();
    let mut corners: Vec<VertexId> = Vec::new();
    let mut done: BTreeSet<(usize, usize)> = BTreeSet::new();
    for &fa in a_faces {
        let Some(pa) = plane_of(ctx, fa) else {
            continue;
        };
        for &fb in b_faces {
            let Some(pb) = plane_of(ctx, fb) else {
                continue;
            };
            if !planes_coincident(&pa, &pb, snap) {
                continue;
            }
            // Shared corners are welded only where the faces overlap with positive area:
            // solids that merely touch at a corner (cubes along an edge) stay separate.
            let mut shared: Vec<VertexId> = Vec::new();
            let ea = face_boundary_edges(ctx, fa);
            let eb = face_boundary_edges(ctx, fb);
            for &x in &ea {
                for &y in &eb {
                    if x == y || !done.insert((x.0, y.0)) {
                        continue;
                    }
                    edge_pair_crossings(ctx, &pa, x, y, snap, &mut out, &mut shared);
                }
            }
            if !shared.is_empty() && footprint_relation(ctx, fa, fb) != Footprints::Touch {
                corners.extend(shared);
            }
        }
    }
    (out, corners)
}

/// How far a curve can bulge out of its bounding box, relative to the box's diagonal: the box is
/// that of sample points, so an arc passes it by the sag between two of them (0.2% for a half
/// circle). Only a margin for skipping pairs of edges that are far apart.
const BOX_SAG_REL: f64 = 1e-2;

/// The crossings of edges `x` and `y`, both lying in `plane` (see
/// `coplanar_edge_crossings`), pushed onto `out` for whichever edge they are interior to.
fn edge_pair_crossings(
    ctx: &Context,
    plane: &Plane,
    x: EdgeId,
    y: EdgeId,
    snap: f64,
    out: &mut Vec<(EdgeId, f64, Point3)>,
    corners: &mut Vec<VertexId>,
) {
    let (ex, ey) = (*ctx.edge(x), *ctx.edge(y));
    let (cx, cy) = (ctx.curve3(ex.curve), ctx.curve3(ey.curve));
    if matches!(cx, Curve3::Numeric(_)) || matches!(cy, Curve3::Numeric(_)) {
        return;
    }
    let n = plane.normal();
    let in_plane = |c: &Curve3, e: &crate::brep::Edge| {
        (0..=4).all(|k| {
            let p = c.eval(e.t0 + (e.t1 - e.t0) * k as f64 / 4.0);
            n.dot(p - plane.p0).abs() <= snap
        })
    };
    if !in_plane(cx, &ex) || !in_plane(cy, &ey) {
        return;
    }
    let bx = cx.bbox();
    let by = cy.bbox();
    if !bbox_overlap(
        &bx,
        &by,
        snap + BOX_SAG_REL * (bx.diagonal() + by.diagonal()),
    ) {
        return;
    }
    let size = bx
        .diagonal()
        .max(by.diagonal())
        .max(crate::tolerance::MIN_SCALE);
    let interior = |e: &crate::brep::Edge, t: f64| {
        let span = (e.t1 - e.t0).abs();
        t > e.t0.min(e.t1) + 1e-9 * span && t < e.t0.max(e.t1) - 1e-9 * span
    };
    let mut push = |eid: EdgeId, e: &crate::brep::Edge, c: &Curve3, t: f64| {
        if !interior(e, t) {
            return;
        }
        let p = c.eval(t);
        // An end of the edge within the snap is that vertex, not a split.
        if p.distance(ctx.vertex(e.v0).point) <= snap || p.distance(ctx.vertex(e.v1).point) <= snap
        {
            return;
        }
        if !out
            .iter()
            .any(|(o, _, q)| *o == eid && q.distance(p) <= snap)
        {
            out.push((eid, t, p));
        }
    };
    // Edges on one carrier overlap along a range: their endpoints are the only splits.
    let overlapping = (1..8)
        .filter(|&k| {
            let p = cx.eval(ex.t0 + (ex.t1 - ex.t0) * k as f64 / 8.0);
            closest_on_edge(cy, ey.t0, ey.t1, p).1 <= snap
        })
        .count()
        >= 2;
    // A contact where the two edges are tangent (a circle inscribed in a square) is not
    // a crossing: `insert_touch_vertices` pinches the faces there. Transversal is a sine
    // of the angle between the tangents above 1e-4.
    let transversal = |a: Point3, b: Point3| a.cross(b).length() > 1e-4 * a.length() * b.length();
    // An endpoint of one edge on the other's interior.
    for (e_from, c_from, e_to, c_to, eid_to) in [(&ex, cx, &ey, cy, y), (&ey, cy, &ex, cx, x)] {
        for (v, t_end) in [(e_from.v0, e_from.t0), (e_from.v1, e_from.t1)] {
            let p = ctx.vertex(v).point;
            let (t, d) = closest_on_edge(c_to, e_to.t0, e_to.t1, p);
            if d <= snap && (overlapping || transversal(c_from.dt(t_end), c_to.dt(t))) {
                push(eid_to, e_to, c_to, t);
            }
        }
    }
    // A corner of both edges, two vertices at one point where the edges cross: they are
    // to be one vertex (tangent ends, as of equal rims, are welded with the rims).
    if !overlapping {
        for (v, tv) in [(ex.v0, ex.t0), (ex.v1, ex.t1)] {
            for (w, tw) in [(ey.v0, ey.t0), (ey.v1, ey.t1)] {
                if v != w
                    && ctx.vertex(v).point.distance(ctx.vertex(w).point) <= snap
                    && transversal(cx.dt(tv), cy.dt(tw))
                {
                    corners.push(v);
                    corners.push(w);
                }
            }
        }
    }
    if overlapping {
        return;
    }
    // Proper crossings: seeds from the two polylines in the plane, refined on the
    // curves by Gauss-Newton on x(s) - y(t).
    const N: usize = 64;
    let poly = |c: &Curve3, e: &crate::brep::Edge| -> Vec<(f64, Point2)> {
        (0..=N)
            .map(|k| {
                let t = e.t0 + (e.t1 - e.t0) * k as f64 / N as f64;
                (t, uv_of_point(plane, c.eval(t)))
            })
            .collect()
    };
    let (px, py) = (poly(cx, &ex), poly(cy, &ey));
    let cross2 = |a: Point2, b: Point2| a.u * b.v - a.v * b.u;
    for i in 0..N {
        let (s0, a0) = px[i];
        let (s1, a1) = px[i + 1];
        for j in 0..N {
            let (t0, b0) = py[j];
            let (t1, b1) = py[j + 1];
            let da = a1 - a0;
            let db = b1 - b0;
            let den = cross2(da, db);
            if den.abs() <= 1e-300 {
                continue;
            }
            let w = b0 - a0;
            let fa = cross2(w, db) / den;
            let fb = cross2(w, da) / den;
            // a little past the ends, so a crossing at a polyline vertex isn't lost
            let m = 1e-6;
            if !(-m..=1.0 + m).contains(&fa) || !(-m..=1.0 + m).contains(&fb) {
                continue;
            }
            let mut s = s0 + (s1 - s0) * fa;
            let mut t = t0 + (t1 - t0) * fb;
            for _ in 0..20 {
                let f = cx.eval(s) - cy.eval(t);
                let (de, dc) = (cx.dt(s), cy.dt(t));
                let a11 = de.dot(de);
                let a12 = -de.dot(dc);
                let a22 = dc.dot(dc);
                let b1 = -de.dot(f);
                let b2 = dc.dot(f);
                let det = a11 * a22 - a12 * a12;
                if det.abs() <= 1e-18 * a11 * a22 {
                    break;
                }
                let ds = (b1 * a22 - b2 * a12) / det;
                let dt = (a11 * b2 - a12 * b1) / det;
                s += ds;
                t += dt;
                if ds.abs() < 1e-15 && dt.abs() < 1e-15 {
                    break;
                }
            }
            if cx.eval(s).distance(cy.eval(t)) > 1e-9 * size || !transversal(cx.dt(s), cy.dt(t)) {
                continue;
            }
            push(x, &ex, cx, s);
            push(y, &ey, cy, t);
        }
    }
}

/// The plane of an edge that is a circular or elliptical arc.
fn arc_plane(ctx: &Context, e: EdgeId) -> Option<Plane> {
    let (center, normal, u_dir) = match ctx.curve3(ctx.edge(e).curve) {
        Curve3::Arc(a) => (a.center, a.axis, a.ref_dir),
        Curve3::Ssi(c) => match &c.kind {
            SsiKind::Ellipse(el) => (el.center, el.normal, el.ref_dir),
            _ => return None,
        },
        _ => return None,
    };
    Some(Plane {
        p0: center,
        u_dir,
        v_dir: normal.cross(u_dir),
    })
}

/// Edge-edge points (§3.3) between a circular or elliptical arc of one operand and any edge of
/// the other: `(edge, t, point)` for each edge the point is interior to. The operands' edges
/// may meet where no two plane faces are coplanar: a cap's rim crosses a sphere's equator, or
/// lies along it with its ends elsewhere; a cap's rim passes over the seam of the wall it lies
/// on. Unsplit, such edges would be cut, reused or joined only in part.
fn curved_edge_crossings(
    ctx: &Context,
    a_edges: &[EdgeId],
    b_edges: &[EdgeId],
    snap: f64,
) -> Vec<(EdgeId, f64, Point3)> {
    let mut out: Vec<(EdgeId, f64, Point3)> = Vec::new();
    let usable = |e: EdgeId| {
        let ed = ctx.edge(e);
        ed.v0 != ed.v1 && !matches!(ctx.curve3(ed.curve), Curve3::Numeric(_))
    };
    let info = |es: &[EdgeId]| -> Vec<(EdgeId, Aabb, Option<Plane>)> {
        es.iter()
            .copied()
            .filter(|&e| usable(e))
            .map(|e| (e, ctx.curve3(ctx.edge(e).curve).bbox(), arc_plane(ctx, e)))
            .collect()
    };
    let (ia, ib) = (info(a_edges), info(b_edges));
    let mut unused_corners: Vec<VertexId> = Vec::new();
    for &(x, bx, px) in &ia {
        for &(y, by, py) in &ib {
            // `arc` lies in `plane`; `other` may be any curve
            let (arc, plane, other) = match (px, py) {
                (Some(p), _) => (x, p, y),
                (None, Some(p)) => (y, p, x),
                (None, None) => continue,
            };
            let margin = snap + BOX_SAG_REL * (bx.diagonal() + by.diagonal());
            if x == y || !bbox_overlap(&bx, &by, margin) {
                continue;
            }
            let (ea, eo) = (*ctx.edge(arc), *ctx.edge(other));
            let (ca, co) = (ctx.curve3(ea.curve), ctx.curve3(eo.curve));
            let n = plane.normal();
            let height = |t: f64| n.dot(co.eval(t) - plane.p0);
            let at = |k: usize, m: usize| eo.t0 + (eo.t1 - eo.t0) * k as f64 / m as f64;
            if (0..=4).all(|k| height(at(k, 4)).abs() <= snap) {
                edge_pair_crossings(ctx, &plane, x, y, snap, &mut out, &mut unused_corners);
                continue;
            }
            // `other` leaves the plane: it meets the arc at one of its points in the plane.
            let samples = if matches!(co, Curve3::Line(_)) { 1 } else { 64 };
            let mut ts: Vec<f64> = Vec::new();
            for k in 0..samples {
                let (mut lo, mut hi) = (at(k, samples), at(k + 1, samples));
                let (h0, h1) = (height(lo), height(hi));
                for (t, h) in [(lo, h0), (hi, h1)] {
                    if h.abs() <= snap {
                        ts.push(t);
                    }
                }
                if h0.abs() > snap && h1.abs() > snap && (h0 > 0.0) != (h1 > 0.0) {
                    for _ in 0..70 {
                        let mid = 0.5 * (lo + hi);
                        if (height(mid) > 0.0) == (h0 > 0.0) {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    ts.push(0.5 * (lo + hi));
                }
            }
            for t in ts {
                let p = co.eval(t);
                let (s, d) = closest_on_edge(ca, ea.t0, ea.t1, p);
                if d > snap {
                    continue;
                }
                for (id, e, t) in [(arc, &ea, s), (other, &eo, t)] {
                    let at_end = [e.v0, e.v1]
                        .iter()
                        .any(|&v| ctx.vertex(v).point.distance(p) <= snap);
                    let known = out
                        .iter()
                        .any(|(o, _, q)| *o == id && q.distance(p) <= snap);
                    if !at_end && !known {
                        out.push((id, t, p));
                    }
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Edge splitting
// ---------------------------------------------------------------------------

/// The pcurve of a piece of a split edge. A piece that is a new edge on the parent curve
/// shares the parent's pcurve (same parameter); a piece that reuses an edge which already
/// existed (another curve, another parameter range) needs its own.
fn piece_pcurve(
    ctx: &mut Context,
    piece: EdgeId,
    lid: LoopId,
    parent_pcurve: Curve2Id,
    reused: &std::collections::HashSet<usize>,
    loop_face: &std::collections::HashMap<usize, FaceId>,
) -> Result<Curve2Id> {
    if !reused.contains(&piece.0) {
        return Ok(parent_pcurve);
    }
    let Some(&f) = loop_face.get(&lid.0) else {
        return Ok(parent_pcurve);
    };
    // The parent's pcurve is kept when it already traces the reused edge (a seam coedge
    // sits on a particular side of the chart and must keep its `u`).
    let e = *ctx.edge(piece);
    let surface = *ctx.surface(ctx.face(f).surface);
    let curve = ctx.curve3(e.curve).clone();
    let pc = ctx.curve2(parent_pcurve).clone();
    let scale = curve
        .eval(e.t0)
        .distance(curve.eval(e.t1))
        .max(crate::tolerance::MIN_SCALE);
    let consistent = [0.0, 0.5, 1.0].into_iter().all(|k| {
        let t = e.t0 + (e.t1 - e.t0) * k;
        let uv = pc.eval(t);
        surface.eval(uv.u, uv.v).distance(curve.eval(t)) <= 1e-9 * scale
    });
    if consistent {
        return Ok(parent_pcurve);
    }
    let fresh = pcurve_for_edge_on_face(ctx, piece, f)?;
    if matches!(surface, Surface::Plane(_) | Surface::Extrusion(_)) {
        return Ok(fresh);
    }
    // On an angular chart a seam edge lies at `u = 0` on one side and `u = 2 pi` on the other:
    // keep the side the parent's pcurve was on.
    let (Curve2::Line(_), p0, p1) = (ctx.curve2(fresh).clone(), pc.eval(e.t0), pc.eval(e.t1))
    else {
        return Ok(fresh);
    };
    let near = |u: f64, pu: f64| {
        let k = ((pu - u) / std::f64::consts::TAU).round();
        if k != 0.0 && (pu - u - k * std::f64::consts::TAU).abs() <= 1e-6 {
            u + k * std::f64::consts::TAU
        } else {
            u
        }
    };
    let (a, b) = (ctx.curve2(fresh).eval(0.0), ctx.curve2(fresh).eval(1.0));
    Ok(ctx.add_curve2(Curve2::line(
        Point2::new(near(a.u, p0.u), a.v),
        Point2::new(near(b.u, p1.u), b.v),
    )))
}

fn split_edges(
    ctx: &mut Context,
    splits: &BTreeMap<EdgeId, Vec<f64>>,
    snap: f64,
    tol: &Tolerance,
) -> Result<()> {
    let loop_face: std::collections::HashMap<usize, FaceId> = ctx
        .faces()
        .flat_map(|(fid, f)| {
            std::iter::once(f.outer)
                .chain(f.inners.iter().copied())
                .map(move |l| (l.0, fid))
        })
        .collect();
    for (&eid, ts) in splits {
        let e = *ctx.edge(eid);
        let mut reused: std::collections::HashSet<usize> = std::collections::HashSet::new();
        let mut flipped: std::collections::HashSet<usize> = std::collections::HashSet::new();
        let mut ts: Vec<f64> = ts.clone();
        let span = (e.t1 - e.t0).abs().max(1e-12);
        // The edge's parameter may run backwards (t1 < t0, e.g. a meridian arc).
        let (lo, hi) = (e.t0.min(e.t1), e.t0.max(e.t1));
        ts.retain(|t| *t > lo + 1e-9 * span && *t < hi - 1e-9 * span);
        ts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        ts.dedup_by(|a, b| (*a - *b).abs() <= tol.eps_rel * span.max(crate::tolerance::MIN_SCALE));
        if ts.is_empty() {
            continue;
        }
        if e.t1 < e.t0 {
            ts.reverse();
        }
        let curve = ctx.curve3(e.curve).clone();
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
                        // A curved edge can join the same two vertices as the
                        // straight piece (a cut arc and the chord below it).
                        let same = (x.v0 == verts[i] && x.v1 == verts[i + 1]
                            || x.v0 == verts[i + 1] && x.v1 == verts[i])
                            && matches!(ctx.curve3(x.curve), Curve3::Line(_));
                        if same { Some(id) } else { None }
                    })
                })
                .flatten();
            if let Some(id) = existing {
                reused.insert(id.0);
            }
            if let Some(id) = existing {
                // A reused edge may run the other way round.
                if ctx.edge(id).v0 != verts[i] {
                    flipped.insert(id.0);
                }
            }
            chain.push(match existing {
                Some(id) => id,
                None => ctx.add_edge(
                    e.curve,
                    verts[i],
                    verts[i + 1],
                    t_bounds[i],
                    t_bounds[i + 1],
                    e.class,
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
                        let pc = piece_pcurve(ctx, ne, lid, coedge.pcurve, &reused, &loop_face)?;
                        let o = if flipped.contains(&ne.0) {
                            Orientation::Reverse
                        } else {
                            Orientation::Forward
                        };
                        new_ids.push(ctx.add_coedge(ne, o, pc));
                    }
                }
                Orientation::Reverse => {
                    for &ne in chain.iter().rev() {
                        let pc = piece_pcurve(ctx, ne, lid, coedge.pcurve, &reused, &loop_face)?;
                        let o = if flipped.contains(&ne.0) {
                            Orientation::Forward
                        } else {
                            Orientation::Reverse
                        };
                        new_ids.push(ctx.add_coedge(ne, o, pc));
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
            let Profile2::Line(l) = e.profile else {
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
    if matches!(ext.profile, Profile2::Arc(_)) {
        return plane_arc_wall_cuts(ctx, fp, fe, plane, ext, snap, cuts);
    }
    if let Profile2::Ellipse(e) = ext.profile {
        return plane_ellipse_wall_cuts(ctx, fp, fe, plane, ext, &e, snap, cuts);
    }
    let n = plane.normal();
    let c = n.dot(ext.dir);
    if c.abs() <= 1e-12 {
        // The plane contains the extrusion direction: it meets the wall in
        // rulings through the crossings of its trace with the profile. The plane
        // goes in as a plane, not as its face's surface: a flat face may itself be
        // a wall swept along another direction (a box's side, extruded along its
        // height), and that direction is not the rulings' (`parallel_ruled_cuts`
        // takes the first wall's).
        let surf_e = *ctx.surface(ctx.face(fe).surface);
        return parallel_ruled_cuts(ctx, fp, fe, &Surface::Plane(*plane), &surf_e, snap, cuts);
    }
    let d = n.dot(plane.p0);
    let t_at = |q: Point2| (d - n.dot(ext.point2(q))) / c;
    let p3_at = |q: Point2| ext.point2(q) + ext.dir * t_at(q);
    let seg = ext.profile;
    let (s0, s1) = seg.domain();
    // The plane holds one of the wall's rims (a cap flush with the other operand's
    // face, or a shape stacked on it): the section is that rim, which exists as edges,
    // split where it crosses the plane face's boundary (`coplanar_edge_crossings`). The
    // pieces inside the plane face are the cut, with their own exact curves.
    let on_rim = |h: f64| {
        (0..=8).all(|k| {
            let q = seg.eval(s0 + (s1 - s0) * k as f64 / 8.0);
            ((t_at(q) - h) * c).abs() <= snap
        })
    };
    if on_rim(0.0) || on_rim(ext.height) {
        let surf_p = *ctx.surface(ctx.face(fp).surface);
        return attach_coplanar_boundary_edges(ctx, fp, fe, &surf_p, snap, cuts);
    }
    // Inside-or-on-the-boundary (`loose`), or strictly inside both faces. As in
    // `clip_line_to_faces`, a crossing with a face boundary is the middle of the
    // tolerance band (the mean of the two band edges), not its outer edge, which
    // lies up to 1e-9 of the face size outside the face: the cut's endpoint would
    // then fail the face-domain test on its own pcurve, and miss the vertex where
    // a ruling of a parallel wall meets the same boundary.
    let verdict = |s: f64, strict: bool| {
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
        let ok = |f: FaceId, uv: Point2| {
            let c = crate::brep::point_in_face(ctx, f, uv, &ctx.tolerance);
            if strict {
                c == Containment::Inside
            } else {
                c != Containment::Outside
            }
        };
        ok(fe, uv_r) && ok(fp, uv_p)
    };
    let inside = |s: f64| verdict(s, false);
    const N: usize = 256;
    let step = (s1 - s0) / N as f64;
    // Samples: N even steps of the profile, plus a pair just either side of each
    // point where a boundary edge of one face crosses the other's surface. A piece of
    // the cut shorter than a step (the profile crossing the plane 1e-4 from a corner
    // of the flat face) is found from its ends, as in `clip_ellipse_to_faces_with`.
    let mut samples: Vec<f64> = (0..=N)
        .map(|i| s0 + (s1 - s0) * i as f64 / N as f64)
        .collect();
    {
        let surf_p = *ctx.surface(ctx.face(fp).surface);
        let surf_e = *ctx.surface(ctx.face(fe).surface);
        let (lo, hi) = (s0.min(s1), s0.max(s1));
        let ds = 1e-6 * (hi - lo);
        for p in boundary_crossings(ctx, fp, &surf_e)
            .into_iter()
            .chain(boundary_crossings(ctx, fe, &surf_p))
        {
            let Some(uv) = project_to_surface(&surf_e, p) else {
                continue;
            };
            for s in [uv.u - ds, uv.u + ds] {
                if s > lo && s < hi {
                    samples.push(s);
                }
            }
        }
        samples.sort_by(f64::total_cmp);
        if s1 < s0 {
            samples.reverse();
        }
        samples.dedup();
    }
    let crossing = |lo0: f64, hi0: f64| {
        let bisect = |strict: bool, mut lo: f64, mut hi: f64| {
            let side = verdict(lo, strict);
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                if verdict(mid, strict) == side {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            0.5 * (lo + hi)
        };
        let loose = bisect(false, lo0, hi0);
        // widened by the bracket's own width (a step, between even samples): no
        // further, or it reaches past the close pair of samples at a short piece
        let w = step.min((hi0 - lo0).abs());
        let (slo, shi) = ((lo0 - w).max(s0), (hi0 + w).min(s1));
        if verdict(slo, true) != verdict(shi, true) {
            0.5 * (loose + bisect(true, slo, shi))
        } else {
            loose
        }
    };
    let mut intervals = Vec::new();
    let mut prev_s = s0;
    let mut prev = inside(s0);
    let mut start = if prev { Some(s0) } else { None };
    for &s in samples.iter().skip(1) {
        let cur = inside(s);
        if cur != prev {
            let boundary = crossing(prev_s, s);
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
    // The crossings were found by point-in-face, which tests a curved boundary as a
    // polygon: off the true crossing by up to its sagitta (~1e-4 on a cylinder's cap),
    // and the other cut ending at the same boundary point (a ruling of the wall
    // against the cylinder) is exact. Move each end onto the boundary edge it lies
    // on, as `plane_ellipse_clipped_cuts` does for a conic.
    let lin = |dq: Point2| {
        let dp = ext.u_dir * dq.u + ext.v_dir * dq.v;
        dp - ext.dir * (n.dot(dp) / c)
    };
    let size = {
        let pts: Vec<Point3> = (0..=8)
            .map(|k| p3_at(seg.eval(s0 + (s1 - s0) * k as f64 / 8.0)))
            .collect();
        crate::linalg::Aabb::from_points(&pts).diagonal()
    };
    let refine = |s: f64| {
        refine_curve_to_boundary(
            ctx,
            &|s| p3_at(seg.eval(s)),
            &|s| lin(seg.dt(s)),
            s,
            [fp, fe],
            size,
            0.05 * (s1 - s0),
        )
        .clamp(s0.min(s1), s0.max(s1))
    };
    let intervals: Vec<(f64, f64)> = intervals
        .into_iter()
        .map(|(a, b)| (refine(a), refine(b)))
        .collect();
    // The flat face's pcurve is in its own natural uv: a plane's frame, or for a
    // wall that is itself a line extrusion, the segment parameter and the height.
    let surf_p = *ctx.surface(ctx.face(fp).surface);
    for (a, b) in intervals {
        if (b - a).abs() <= 1e-12 {
            continue;
        }
        let lo = a.min(b);
        let hi = a.max(b);
        let sub = seg.as_curve2().subcurve(lo, hi);
        let (curve3, pc_plane, pc_ruled) =
            build_plane_extrusion_cut(&sub, lo, hi, &surf_p, ext, &t_at, &p3_at)?;
        let p_start = curve3.eval(0.0);
        let p_end = curve3.eval(1.0);
        add_curve_cut(
            ctx, fp, fe, curve3, pc_plane, pc_ruled, p_start, p_end, snap, cuts,
        )?;
    }
    Ok(())
}

/// A plane against an arc-profile wall (part of a cylinder): the same conics as
/// the plane-cylinder section, clipped to both face domains. The wall is
/// projected in its natural uv (the arc angle, unwrapped around the middle of
/// the wall's range).
fn plane_arc_wall_cuts(
    ctx: &mut Context,
    fp: FaceId,
    fe: FaceId,
    plane: &Plane,
    ext: &crate::geom::Extrusion,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    let wall = Surface::Extrusion(*ext);
    let Some(ProjectSurface::ArcWall(arc)) = ProjectSurface::from_surface(&wall) else {
        return unsupported("boolean: arc profile in plane-extrusion SSI");
    };
    let cyl = arc.cylinder();
    let n = plane.normal();
    if n.dot(cyl.axis).abs() <= PARALLEL_DOT {
        return plane_cylinder_rulings(ctx, fp, fe, plane, &cyl, snap, cuts);
    }
    let Some(ellipse) = plane_cylinder_ellipse(plane, &cyl) else {
        return Ok(());
    };
    plane_ellipse_clipped_cuts(ctx, fp, fe, &ellipse, snap, cuts)
}

/// The section of a plane with an elliptic cylinder (the wall of an elliptical
/// profile): `C0 + A cos t + B sin t` with conjugate semi-diameters, returned in
/// principal-axis form. `None` when the plane contains the extrusion direction.
fn plane_ellipse_wall_section(
    plane: &Plane,
    ext: &crate::geom::Extrusion,
    e: &crate::geom::Ellipse2,
) -> Option<Ellipse3> {
    let n = plane.normal();
    let c = n.dot(ext.dir);
    if c.abs() <= 1e-12 {
        return None;
    }
    let (ex, ey) = e.axes();
    let c3 = ext.point2(e.center);
    let a3 = (ext.u_dir * ex.u + ext.v_dir * ex.v) * e.rx;
    let b3 = (ext.u_dir * ey.u + ext.v_dir * ey.v) * e.ry;
    let d = n.dot(plane.p0);
    let c0 = c3 + ext.dir * ((d - n.dot(c3)) / c);
    let a = a3 - ext.dir * (n.dot(a3) / c);
    let b = b3 - ext.dir * (n.dot(b3) / c);
    let phi = 0.5 * (-2.0 * a.dot(b)).atan2(b.dot(b) - a.dot(a));
    let (sp, cp) = phi.sin_cos();
    let a2 = a * cp + b * sp;
    let b2 = a * (-sp) + b * cp;
    let ref_dir = a2.normalize()?;
    // `Ellipse3`'s second axis is `normal x ref_dir`: point the normal so it agrees
    // with `b2`.
    let normal = if n.cross(ref_dir).dot(b2) >= 0.0 {
        n
    } else {
        -n
    };
    Some(Ellipse3 {
        center: c0,
        normal,
        ref_dir,
        a: a2.length(),
        b: b2.length(),
    })
}

/// A plane against an elliptical-arc wall: the section is an ellipse (or two rulings
/// for a plane parallel to the extrusion direction), clipped to both faces like the
/// plane-cylinder section; the wall is projected in its natural uv.
#[allow(clippy::too_many_arguments)]
fn plane_ellipse_wall_cuts(
    ctx: &mut Context,
    fp: FaceId,
    fe: FaceId,
    plane: &Plane,
    ext: &crate::geom::Extrusion,
    e: &crate::geom::Ellipse2,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    if let Some(ellipse) = plane_ellipse_wall_section(plane, ext, e) {
        return plane_ellipse_clipped_cuts(ctx, fp, fe, &ellipse, snap, cuts);
    }
    // Parallel to the extrusion direction: up to two ruling lines where the plane
    // crosses the base ellipse.
    let n = plane.normal();
    let (ex, ey) = e.axes();
    let c3 = ext.point2(e.center);
    let a3 = (ext.u_dir * ex.u + ext.v_dir * ex.v) * e.rx;
    let b3 = (ext.u_dir * ey.u + ext.v_dir * ey.v) * e.ry;
    let (pa, pb) = (n.dot(a3), n.dot(b3));
    let dd = n.dot(plane.p0) - n.dot(c3);
    let r = pa.hypot(pb);
    let scale = e.rx.max(e.ry);
    if r <= 1e-12 * scale {
        return Ok(());
    }
    let phi = pb.atan2(pa);
    if (dd.abs() - r).abs() <= TANGENT_REL * scale {
        // Tangent: the plane touches the wall along the ruling where `cos(t - phi)`
        // is the sign of `dd`, a section edge.
        let t = if dd > 0.0 {
            phi
        } else {
            phi + std::f64::consts::PI
        };
        let origin = c3 + a3 * t.cos() + b3 * t.sin();
        return tangent_ruling_cut(ctx, fp, fe, origin, ext.dir, snap, cuts);
    }
    if dd.abs() > r {
        return Ok(());
    }
    let delta = (dd / r).acos();
    let scene = ctx
        .face_bbox(fp)
        .union(&ctx.face_bbox(fe))
        .diagonal()
        .max(crate::tolerance::MIN_SCALE);
    let tol = ctx.tolerance;
    for t in [phi + delta, phi - delta] {
        let origin = c3 + a3 * t.cos() + b3 * t.sin();
        for (ta, tb) in clip_ruling_to_faces(ctx, fp, fe, origin, ext.dir, scene, &tol) {
            let p0 = origin + ext.dir * ta;
            let p1 = origin + ext.dir * tb;
            if p0.distance(p1) <= snap * 1e-3 {
                continue;
            }
            add_cut_segment(ctx, fp, fe, p0, p1, snap, &tol, cuts)?;
        }
    }
    Ok(())
}

fn build_plane_extrusion_cut(
    sub: &Curve2,
    a: f64,
    b: f64,
    surf_p: &Surface,
    _ext: &crate::geom::Extrusion,
    t_at: &impl Fn(Point2) -> f64,
    p3_at: &impl Fn(Point2) -> Point3,
) -> Result<(Curve3, Curve2, Curve2)> {
    // Both a plane's uv and a line extrusion's are affine in the point, so the
    // projected control points give the exact pcurve.
    let proj = |q: Point2| project_to_surface(surf_p, p3_at(q)).unwrap_or(Point2::new(0.0, 0.0));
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
        Curve2::Ellipse(_) => unsupported("boolean: elliptical profile in plane-extrusion SSI"),
        Curve2::Ssi(_) => unsupported("boolean: SSI pcurve used as an extrusion profile"),
        Curve2::Numeric(_) => unsupported("boolean: numeric pcurve used as an extrusion profile"),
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
    let class = classify_edge_between_faces(ctx, fa, fb, &curve3, 0.0, 1.0);
    let c3 = ctx.add_curve3(curve3);
    let edge = ctx.add_edge(c3, va, vb, 0.0, 1.0, class);
    let pca = ctx.add_curve2(pc_a);
    let pcb = ctx.add_curve2(pc_b);
    cuts.push(CutSeg {
        edge,
        face_pcurves: vec![(fa, pca), (fb, pcb)],
    });
    Ok(())
}

/// Project a 3D point into a surface's natural uv coordinates.
pub(crate) fn project_to_surface(surface: &Surface, p: Point3) -> Option<Point2> {
    match surface {
        Surface::Plane(pl) => Some(project_to_plane(pl, p)),
        Surface::Extrusion(e) if matches!(e.profile, Profile2::Arc(_) | Profile2::Ellipse(_)) => {
            ProjectSurface::from_surface(surface)?.project_uv(p)
        }
        Surface::Extrusion(e) => {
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
            let v = s.latitude(local);
            if v.cos().abs() < 1e-12 {
                return Some(Point2::new(0.0, v));
            }
            Some(Point2::new(angle_uv(local, s.axis, s.ref_dir)?, v))
        }
        Surface::Nurbs(n) if n.is_cone() => {
            // as for a circular cone: none behind the apex or on the axis
            let q = n.local(p);
            if q.z <= 0.0 || q.x.hypot(q.y) < 1e-300 {
                return None;
            }
            n.project_uv(p)
        }
        Surface::Torus(_) | Surface::Nurbs(_) => surface.project_uv(p),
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
    if dir.length() <= 1e-10 * scale.max(crate::tolerance::MIN_SCALE) {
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

/// Parameters (along `origin + t*dir`) of the boundary vertices of `faces` that lie
/// on the line, sorted.
fn vertices_on_line(
    ctx: &Context,
    faces: &[FaceId],
    origin: Point3,
    dir: Point3,
    snap: f64,
) -> Vec<f64> {
    let mut ts: Vec<f64> = Vec::new();
    for &f in faces {
        let face = ctx.face(f);
        for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            for &cid in &ctx.loop_(*lid).coedges {
                let e = ctx.edge(ctx.coedge(cid).edge);
                for v in [e.v0, e.v1] {
                    let p = ctx.vertex(v).point;
                    let t = (p - origin).dot(dir);
                    if p.distance(origin + dir * t) <= snap {
                        ts.push(t);
                    }
                }
            }
        }
    }
    ts.sort_by(|a, b| a.total_cmp(b));
    ts.dedup_by(|a, b| (*a - *b).abs() <= snap);
    ts
}

/// `clip_line_to_faces` for a ruling of a curved wall, with each end moved onto
/// the exact crossing with a curved boundary edge near it (`refine_curve_to_boundary`).
/// The clip bisects on point-in-face, which tests a circular boundary as a polygon,
/// so an end there sits up to the polygon's sagitta off the circle (2e-4 on a puck's
/// rim of radius 0.5); the section that a marcher or a conic gives through the same
/// point is exact, and the two would never share a vertex (gap 1, 2026-12-17).
fn clip_ruling_to_faces(
    ctx: &Context,
    fa: FaceId,
    fb: FaceId,
    origin: Point3,
    dir: Point3,
    scene_scale: f64,
    tol: &Tolerance,
) -> Vec<(f64, f64)> {
    let eval = |t: f64| origin + dir * t;
    let deriv = |_t: f64| dir;
    clip_line_to_faces(ctx, fa, fb, origin, dir, scene_scale, tol)
        .into_iter()
        .map(|(ta, tb)| {
            let span = (tb - ta).abs();
            let refine = |t: f64| {
                refine_curve_to_boundary(ctx, &eval, &deriv, t, [fa, fb], scene_scale, 0.05 * span)
            };
            (refine(ta), refine(tb))
        })
        .collect()
}

/// The points where a boundary edge of either face passes through a plane, given as the signed
/// distance to it.
fn edges_through_plane(
    ctx: &Context,
    faces: [FaceId; 2],
    distance: &dyn Fn(Point3) -> f64,
) -> Vec<Point3> {
    const M: usize = 64;
    let mut out = Vec::new();
    for eid in faces.into_iter().flat_map(|f| face_boundary_edges(ctx, f)) {
        let e = ctx.edge(eid);
        let curve = ctx.curve3(e.curve);
        let n = if matches!(curve, Curve3::Line(_)) {
            1
        } else {
            M
        };
        let at = |k: usize| e.t0 + (e.t1 - e.t0) * k as f64 / n as f64;
        for k in 0..n {
            let (mut lo, mut hi) = (at(k), at(k + 1));
            let (d0, d1) = (distance(curve.eval(lo)), distance(curve.eval(hi)));
            if d0 == 0.0 || (d0 > 0.0) == (d1 > 0.0) {
                continue;
            }
            for _ in 0..60 {
                let mid = 0.5 * (lo + hi);
                if (distance(curve.eval(mid)) > 0.0) == (d0 > 0.0) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            out.push(curve.eval(0.5 * (lo + hi)));
        }
    }
    out
}

/// The parameters at which boundary edges of the faces cross, or end on, the line
/// `origin + t * dir`.
fn edge_crossings_of_line(
    ctx: &Context,
    faces: [FaceId; 2],
    origin: Point3,
    dir: Point3,
    size: f64,
) -> Vec<f64> {
    // Two planes through the line: an edge that crosses the line crosses one of them there, at
    // least (it can lie in the other, its own face's).
    let Some(first) = [
        Point3::new(1.0, 0.0, 0.0),
        Point3::new(0.0, 1.0, 0.0),
        Point3::new(0.0, 0.0, 1.0),
    ]
    .into_iter()
    .map(|axis| dir.cross(axis))
    .max_by(|a, b| a.length().total_cmp(&b.length()))
    .and_then(|n| n.normalize()) else {
        return Vec::new();
    };
    let second = dir.cross(first);
    // An edge that ends on the line doesn't pass through either plane: the edges have been split
    // where they meet the other solid's faces, so most of the crossings are ends.
    let ends = faces
        .into_iter()
        .flat_map(|f| face_boundary_edges(ctx, f))
        .flat_map(|id| {
            let e = ctx.edge(id);
            [ctx.vertex(e.v0).point, ctx.vertex(e.v1).point]
        });
    [first, second]
        .into_iter()
        .flat_map(|n| edges_through_plane(ctx, faces, &|p| (p - origin).dot(n)))
        .chain(ends)
        .filter_map(|p| {
            let t = (p - origin).dot(dir);
            ((origin + dir * t).distance(p) <= 1e-6 * size).then_some(t)
        })
        .collect()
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
    // Inside-or-on-the-boundary (`loose`), or strictly inside. A face boundary has
    // a tolerance band around it; the crossing is the middle of the band, i.e.
    // the mean of the two band edges, not the outer edge (which would put the
    // endpoint up to 1e-9 of the face size beyond the face and then fail the
    // same face-domain test on the cut's own pcurve).
    let verdict = |t: f64, strict: bool| {
        let p = origin + dir * t;
        [fa, fb].into_iter().all(|f| {
            let surface = ctx.surface(ctx.face(f).surface);
            project_to_surface(surface, p).is_some_and(|uv| {
                // a ruling along the seam is at `u` = 0 or 2 pi as rounding has it
                periodic_images(surface).iter().any(|shift| {
                    let c =
                        crate::brep::point_in_face(ctx, f, Point2::new(uv.u + shift, uv.v), tol);
                    if strict {
                        c == Containment::Inside
                    } else {
                        c != Containment::Outside
                    }
                })
            })
        })
    };
    let inside = |t: f64| verdict(t, false);
    let step = (tmax - tmin) / N as f64;
    // Even steps, plus a pair either side of each point where a boundary edge crosses the line:
    // a piece shorter than a step (by a box's corner just inside a cap's rim) is found from its
    // ends.
    let mut ts: Vec<f64> = (0..=N).map(|i| tmin + step * i as f64).collect();
    let near = 1e-6 * (tmax - tmin);
    for t in edge_crossings_of_line(ctx, [fa, fb], origin, dir, tmax - tmin) {
        ts.extend(
            [t - near, t + near]
                .into_iter()
                .filter(|&t| t > tmin && t < tmax),
        );
    }
    ts.sort_by(f64::total_cmp);
    let crossing = |i: usize| {
        let (lo0, hi0) = (ts[i - 1], ts[i]);
        let bisect = |strict: bool, mut lo: f64, mut hi: f64| {
            let s = verdict(lo, strict);
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                if verdict(mid, strict) == s {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            0.5 * (lo + hi)
        };
        let loose = bisect(false, lo0, hi0);
        let slo = if i > 1 { ts[i - 2] } else { lo0 - step };
        let shi = ts.get(i + 1).copied().unwrap_or(hi0 + step);
        if verdict(slo, true) != verdict(shi, true) {
            0.5 * (loose + bisect(true, slo, shi))
        } else {
            loose
        }
    };
    let mut intervals = Vec::new();
    let mut prev = inside(tmin);
    let mut start = if prev { Some(tmin) } else { None };
    for i in 1..ts.len() {
        let cur = inside(ts[i]);
        if cur != prev {
            let boundary = crossing(i);
            if cur {
                start = Some(boundary);
            } else if let Some(s) = start.take() {
                intervals.push((s, boundary));
            }
        }
        prev = cur;
    }
    if let Some(s) = start {
        intervals.push((s, tmax));
    }
    // A piece between two even steps has to be inside the faces, not only in their boundary's
    // band: a line that touches a cap's rim is in the band for a millionth of the radius. Or it
    // runs along a straight edge of the face, which is in the band for its whole length.
    let along_edge = |f: FaceId, s: f64, e: f64| {
        let slack = 1e-9 * (tmax - tmin);
        face_boundary_edges(ctx, f).into_iter().any(|id| {
            let edge = ctx.edge(id);
            if !matches!(ctx.curve3(edge.curve), Curve3::Line(_)) {
                return false;
            }
            let ends = [edge.v0, edge.v1].map(|v| ctx.vertex(v).point);
            let at = ends.map(|p| (p - origin).dot(dir));
            (0..2).all(|k| (origin + dir * at[k]).distance(ends[k]) <= slack)
                && at[0].min(at[1]) <= 0.5 * (s + e)
                && at[0].max(at[1]) >= 0.5 * (s + e)
                && (at[1] - at[0]).abs() > slack
        })
    };
    let strictly_in = |f: FaceId, t: f64| {
        let surface = ctx.surface(ctx.face(f).surface);
        project_to_surface(surface, origin + dir * t).is_some_and(|uv| {
            periodic_images(surface).iter().any(|shift| {
                crate::brep::point_in_face(ctx, f, Point2::new(uv.u + shift, uv.v), tol)
                    == Containment::Inside
            })
        })
    };
    intervals.retain(|&(s, e)| {
        tmin + step * ((s - tmin) / step).ceil() <= e
            || [fa, fb]
                .into_iter()
                .all(|f| strictly_in(f, 0.5 * (s + e)) || along_edge(f, s, e))
    });
    intervals
}

/// Plane x cylinder section as an exact ellipse. The cylinder parameter `u`
/// maps linearly to the ellipse's eccentric anomaly.
fn plane_cylinder_ellipse(plane: &Plane, cyl: &Cylinder) -> Option<Ellipse3> {
    let n = plane.normal();
    let denom = n.dot(cyl.axis);
    if denom.abs() <= PARALLEL_DOT {
        return None;
    }
    let d = n.dot(plane.p0);
    let perp = cyl.axis.cross(cyl.ref_dir);
    let center = cyl.p0 + cyl.axis * ((d - n.dot(cyl.p0)) / denom);
    let a_vec = cyl.ref_dir * cyl.radius - cyl.axis * (cyl.radius * n.dot(cyl.ref_dir) / denom);
    let b_vec = perp * cyl.radius - cyl.axis * (cyl.radius * n.dot(perp) / denom);

    let e1 = if a_vec.length() > 1e-12 {
        a_vec.normalize()?
    } else {
        b_vec.normalize()?
    };
    let e2 = n.cross(e1);
    let a1 = a_vec.dot(e1);
    let a2 = a_vec.dot(e2);
    let b1 = b_vec.dot(e1);
    let b2 = b_vec.dot(e2);
    let s11 = a1 * a1 + b1 * b1;
    let s12 = a1 * a2 + b1 * b2;
    let s22 = a2 * a2 + b2 * b2;
    let tr = s11 + s22;
    // Not `tr^2 / 4 - det`: that cancels for a near-circle (a plane across the axis of a turned
    // tube) and makes the rounding of the entries, 1e-16, an error of 5e-9 in the semi-axes.
    let disc = (0.5 * (s11 - s22)).hypot(s12);
    let l1 = (tr / 2.0 + disc).max(0.0);
    let l2 = (tr / 2.0 - disc).max(0.0);
    let a = l1.sqrt();
    let b = l2.sqrt();
    if a <= 1e-12 || b <= 1e-12 {
        return None;
    }
    // The major axis by its half angle. The eigenvector `(l1 - s22, s12)` is two rounding errors
    // when `e2` is nearly the major axis, and then points anywhere.
    let (vy, vx) = (0.5 * (2.0 * s12).atan2(s11 - s22)).sin_cos();
    let ref_dir = (e1 * vx + e2 * vy).normalize()?;
    Some(Ellipse3 {
        center,
        normal: n,
        ref_dir,
        a,
        b,
    })
}

fn ellipse_param(ellipse: &Ellipse3, p: Point3) -> f64 {
    let rel = p - ellipse.center;
    let x = rel.dot(ellipse.ref_dir) / ellipse.a;
    let y = rel.dot(ellipse.normal.cross(ellipse.ref_dir)) / ellipse.b;
    y.atan2(x)
}

fn cylinder_plane_point(plane: &Plane, cyl: &Cylinder, u: f64) -> Point3 {
    let n = plane.normal();
    let denom = n.dot(cyl.axis);
    let radial = cyl.ref_dir * u.cos() + cyl.axis.cross(cyl.ref_dir) * u.sin();
    let base = cyl.p0 + radial * cyl.radius;
    let v = (n.dot(plane.p0) - n.dot(base)) / denom;
    base + cyl.axis * v
}

fn add_ssi_cut(
    ctx: &mut Context,
    fa: FaceId,
    fb: FaceId,
    curve: SsiCurve3,
    surface_a: &Surface,
    surface_b: &Surface,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<bool> {
    let p0 = curve.eval(curve.t0);
    let p1 = curve.eval(curve.t1);
    let va = snap_vertex(ctx, p0, snap);
    let vb = snap_vertex(ctx, p1, snap);
    if va == vb {
        return Ok(false);
    }
    let a3 = ctx.vertex(va).point;
    let b3 = ctx.vertex(vb).point;
    if a3.distance(b3) <= snap * 1e-3 {
        return Ok(false);
    }
    let proj_a = ProjectSurface::from_surface(surface_a).ok_or_else(|| {
        JefScadError::Unsupported("boolean: cannot project SSI onto face A".into())
    })?;
    let proj_b = ProjectSurface::from_surface(surface_b).ok_or_else(|| {
        JefScadError::Unsupported("boolean: cannot project SSI onto face B".into())
    })?;
    let class = classify_edge_between_faces(ctx, fa, fb, &Curve3::Ssi(curve), curve.t0, curve.t1);
    let c3 = ctx.add_curve3(Curve3::Ssi(curve));
    let edge = ctx.add_edge(c3, va, vb, curve.t0, curve.t1, class);
    let pca = ctx.add_curve2(Curve2::Ssi(SsiPcurve2 {
        surface: proj_a,
        curve,
    }));
    let pcb = ctx.add_curve2(Curve2::Ssi(SsiPcurve2 {
        surface: proj_b,
        curve,
    }));
    cuts.push(CutSeg {
        edge,
        face_pcurves: vec![(fa, pca), (fb, pcb)],
    });
    if std::env::var("JEF_DEBUG").is_ok() {
        eprintln!(
            "OPEN CUT {:?}->{:?} edge {:?} va {:?} vb {:?}",
            p0, p1, edge, va, vb
        );
    }
    Ok(true)
}

fn attach_ssi_pcurve(
    ctx: &mut Context,
    face: FaceId,
    edge: EdgeId,
    curve: SsiCurve3,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    if face_has_edge(ctx, face, edge) {
        return Ok(());
    }
    let surface = *ctx.surface(ctx.face(face).surface);
    let proj = ProjectSurface::from_surface(&surface)
        .ok_or_else(|| JefScadError::Unsupported("boolean: cannot project SSI onto face".into()))?;
    let pc = ctx.add_curve2(Curve2::Ssi(SsiPcurve2 {
        surface: proj,
        curve,
    }));
    cuts.push(CutSeg {
        edge,
        face_pcurves: vec![(face, pc)],
    });
    Ok(())
}

fn face_uv_range(ctx: &Context, face: FaceId) -> (f64, f64, f64, f64) {
    let mut umin = f64::INFINITY;
    let mut umax = f64::NEG_INFINITY;
    let mut vmin = f64::INFINITY;
    let mut vmax = f64::NEG_INFINITY;
    for contour in crate::brep::face_uv_contours(ctx, face) {
        for p in contour {
            umin = umin.min(p.u);
            umax = umax.max(p.u);
            vmin = vmin.min(p.v);
            vmax = vmax.max(p.v);
        }
    }
    (umin, umax, vmin, vmax)
}

fn plane_cylinder_cuts(
    ctx: &mut Context,
    fp: FaceId,
    fc: FaceId,
    plane: &Plane,
    cyl: &Cylinder,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<bool> {
    let n = plane.normal();
    let denom = n.dot(cyl.axis);
    if denom.abs() <= PARALLEL_DOT {
        // Plane parallel to the axis: empty or one/two ruling lines.
        let dist = (n.dot(cyl.p0 - plane.p0)).abs();
        if dist > cyl.radius + snap {
            return Ok(true);
        }
        return Ok(false);
    }
    let Some(ellipse) = plane_cylinder_ellipse(plane, cyl) else {
        return Ok(true);
    };
    let (umin, umax, vmin, vmax) = face_uv_range(ctx, fc);
    if !umin.is_finite() || umax - umin <= 1e-12 {
        return Ok(true);
    }
    let u0 = umin;
    let u1 = umax;
    let um = 0.5 * (u0 + u1);
    let p0 = cylinder_plane_point(plane, cyl, u0);
    let pm = cylinder_plane_point(plane, cyl, um);
    let t0 = ellipse_param(&ellipse, p0);
    let tm = ellipse_param(&ellipse, pm);
    let mut dt = tm - t0;
    while dt > std::f64::consts::PI {
        dt -= std::f64::consts::TAU;
    }
    while dt < -std::f64::consts::PI {
        dt += std::f64::consts::TAU;
    }
    let slope = dt / (um - u0);
    let t1 = t0 + slope * (u1 - u0);
    // Reject a section that leaves the lateral face's axial range.
    let (va, vb) = if slope >= 0.0 { (t0, t1) } else { (t1, t0) };
    let mut outside = false;
    for k in 0..=16 {
        let t = va + (vb - va) * k as f64 / 16.0;
        let p = ellipse.eval(t);
        let v = (p - cyl.p0).dot(cyl.axis);
        if v < vmin - snap || v > vmax + snap {
            outside = true;
            break;
        }
    }
    if outside {
        // The ellipse runs off the lateral face (past a cap rim): not an
        // analytic whole-arc cut; the numeric marcher clips it to both faces.
        return Ok(false);
    }
    let curve = SsiCurve3 {
        kind: SsiKind::Ellipse(ellipse),
        t0,
        t1,
    };
    if !section_inside_plane_face(ctx, fp, &curve, snap) {
        return Ok(false);
    }
    // A section exactly on the top/bottom rim is not a transversal cut: the
    // rim edge already exists, and the plane face only needs a coedge on it
    // (the flush-cap case). Do not duplicate the edge.
    let p0 = curve.eval(t0);
    let p1 = curve.eval(t1);
    let mut vlo = f64::INFINITY;
    let mut vhi = f64::NEG_INFINITY;
    for k in 0..=16 {
        let p = curve.eval(t0 + (t1 - t0) * k as f64 / 16.0);
        let v = (p - cyl.p0).dot(cyl.axis);
        vlo = vlo.min(v);
        vhi = vhi.max(v);
    }
    let on_rim = vhi - vlo <= 1e-7 * (vmax - vmin).max(crate::tolerance::MIN_SCALE)
        && (((vlo - vmin).abs() <= snap) || ((vhi - vmax).abs() <= snap));
    if on_rim {
        let va = snap_vertex(ctx, p0, snap);
        let vb = snap_vertex(ctx, p1, snap);
        if va != vb {
            let mid = curve.eval(0.5 * (t0 + t1));
            let existing = ctx.edges().find_map(|(id, e)| {
                let same = (e.v0 == va && e.v1 == vb) || (e.v0 == vb && e.v1 == va);
                if !same {
                    return None;
                }
                let c3 = ctx.curve3(e.curve);
                let em = c3.eval(0.5 * (e.t0 + e.t1));
                (em.distance(mid) <= snap && edge_in_use(ctx, id, cuts)).then_some(id)
            });
            if let Some(eid) = existing {
                // The pcurve is the *existing edge's* curve over the edge's own
                // parameter range: the section's conic runs about the plane's
                // normal, which can point against the rim's axis (a tool below
                // the face), so its parameter would not match the edge's.
                let own = match ctx.curve3(ctx.edge(eid).curve) {
                    Curve3::Arc(a) => Some(SsiCurve3 {
                        kind: SsiKind::Ellipse(Ellipse3 {
                            center: a.center,
                            normal: a.axis,
                            ref_dir: a.ref_dir,
                            a: a.radius,
                            b: a.radius,
                        }),
                        t0: ctx.edge(eid).t0,
                        t1: ctx.edge(eid).t1,
                    }),
                    _ => None,
                };
                // A plane face with a rim of its own along this curve (a peg's cap
                // flush in the mouth of its hole) keeps it: the two coincident rims
                // are welded when the faces are resolved, not joined by a second
                // trace on one face.
                if !face_has_edge_like(ctx, fp, eid, snap) {
                    attach_ssi_pcurve(ctx, fp, eid, own.unwrap_or(curve), cuts)?;
                }
                return Ok(true);
            }
        }
    }
    if let Some(eid) = existing_edge_for_curve(ctx, &curve, cuts, snap)
        && attach_existing_edge(ctx, [fp, fc], eid, &curve, snap, cuts)?
    {
        return Ok(true);
    }
    if attach_section_along_rims(ctx, fp, fc, &curve, snap, cuts)? {
        return Ok(true);
    }
    let surf_plane = *ctx.surface(ctx.face(fp).surface);
    let surf_cyl = *ctx.surface(ctx.face(fc).surface);
    add_ssi_cut(ctx, fp, fc, curve, &surf_plane, &surf_cyl, snap, cuts)?;
    Ok(true)
}

/// The boundary edges of the two faces that lie along their section (rims). Each that lies
/// inside the other face cuts it there, as the edge it is.
fn cut_along_rims(
    ctx: &mut Context,
    fa: FaceId,
    fb: FaceId,
    ellipse: &Ellipse3,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<Vec<EdgeId>> {
    let mut rims = Vec::new();
    for (own, other) in [(fa, fb), (fb, fa)] {
        let surface = *ctx.surface(ctx.face(other).surface);
        for (eid, piece) in rim_edges_along_section(ctx, own, ellipse, snap) {
            rims.push(eid);
            let mid = piece.eval(0.5 * (piece.t0 + piece.t1));
            let inside = project_to_surface(&surface, mid).is_some_and(|uv| {
                crate::brep::point_in_face(ctx, other, uv, &ctx.tolerance) == Containment::Inside
            }) && !near_face_boundary(ctx, other, mid, snap);
            if inside {
                attach_existing_edge(ctx, [fa, fb], eid, &piece, snap, cuts)?;
            }
        }
    }
    Ok(rims)
}

/// Whether the piece `(t0, t1)` of a section runs along one of `rims`.
fn runs_along(
    ctx: &Context,
    rims: &[EdgeId],
    ellipse: &Ellipse3,
    (t0, t1): (f64, f64),
    snap: f64,
) -> bool {
    let mid = ellipse.eval(0.5 * (t0 + t1));
    rims.iter().any(|&eid| {
        let e = ctx.edge(eid);
        closest_on_edge(ctx.curve3(e.curve), e.t0, e.t1, mid).1 <= snap
    })
}

/// A section that runs along rims the two faces already have, in several pieces (the rim of a
/// cap is split where the other operand's seam or rim ends on it): each piece is the cut, given
/// to the other face where it lies inside that face, and no new curve is made. `false` when the
/// rims don't cover the whole section.
fn attach_section_along_rims(
    ctx: &mut Context,
    fp: FaceId,
    fc: FaceId,
    curve: &SsiCurve3,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<bool> {
    let SsiKind::Ellipse(ellipse) = curve.kind else {
        return Ok(false);
    };
    let on_plane_face = rim_edges_along_section(ctx, fp, &ellipse, snap);
    let on_wall = rim_edges_along_section(ctx, fc, &ellipse, snap);
    let covered = |rims: &[(EdgeId, SsiCurve3)]| {
        !rims.is_empty()
            && (0..=32).all(|k| {
                let p = curve.eval(curve.t0 + (curve.t1 - curve.t0) * k as f64 / 32.0);
                rims.iter().any(|(eid, _)| {
                    let e = ctx.edge(*eid);
                    closest_on_edge(ctx.curve3(e.curve), e.t0, e.t1, p).1 <= snap
                })
            })
    };
    if !covered(&on_plane_face) && !covered(&on_wall) {
        return Ok(false);
    }
    cut_along_rims(ctx, fp, fc, &ellipse, snap, cuts)?;
    Ok(true)
}

/// True when every sampled point of the analytic section `curve` lies in (or on
/// the boundary of) the planar face `fp`. The analytic plane-quadric cuts are
/// whole arcs; they are only valid when the plane face contains them. Otherwise
/// the section has to be clipped to the face (a tool wall smaller than the
/// section), which the numeric marcher does.
fn section_inside_plane_face(ctx: &Context, fp: FaceId, curve: &SsiCurve3, snap: f64) -> bool {
    let surface = ctx.surface(ctx.face(fp).surface);
    for k in 0..=32 {
        let t = curve.t0 + (curve.t1 - curve.t0) * k as f64 / 32.0;
        let p = curve.eval(t);
        let Some(uv) = surface.project_uv(p) else {
            return false;
        };
        // A section along the face's own rim (a cap of the same radius as the
        // cylinder) lies on the boundary only up to rounding: in a rotated frame its
        // samples fall either side of it. Within the snap of the boundary is on it.
        if !matches!(
            crate::brep::point_in_face(ctx, fp, uv, &ctx.tolerance),
            Containment::Inside | Containment::OnBoundary
        ) && !near_face_boundary(ctx, fp, p, snap)
        {
            return false;
        }
    }
    true
}

/// Whether `p` lies within `snap` of an edge of the face `f`.
fn near_face_boundary(ctx: &Context, f: FaceId, p: Point3, snap: f64) -> bool {
    let face = ctx.face(f);
    std::iter::once(&face.outer)
        .chain(face.inners.iter())
        .flat_map(|l| ctx.loop_(*l).coedges.iter())
        .any(|&c| {
            let e = *ctx.edge(ctx.coedge(c).edge);
            if e.v0 == e.v1 {
                return false;
            }
            let curve = ctx.curve3(e.curve);
            let (t, _) = curve.closest_point(p);
            let t = t.clamp(e.t0.min(e.t1), e.t0.max(e.t1));
            curve.eval(t).distance(p) <= snap
        })
}

/// Plane parallel to the cylinder's axis. A true plane face goes through the
/// numeric marcher (it also produces the curved arcs that meet these lines at a
/// singular crossing, and their endpoints are snapped together there). A planar
/// *wall* (a straight-profile extrusion, e.g. a tool side) is not supported by
/// the marcher's face-uv grid, so its rulings are computed directly.
#[allow(clippy::too_many_arguments)]
fn parallel_plane_cylinder_cuts(
    ctx: &mut Context,
    fp: FaceId,
    fc: FaceId,
    plane_surface: &Surface,
    plane: &Plane,
    cyl: &Cylinder,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    if matches!(plane_surface, Surface::Extrusion(_)) {
        return plane_cylinder_rulings(ctx, fp, fc, plane, cyl, snap, cuts);
    }
    let d = plane.normal().dot(cyl.p0 - plane.p0);
    if (cyl.radius - d.abs()).abs() <= TANGENT_REL * cyl.radius {
        return tangent_ruling_cut(
            ctx,
            fp,
            fc,
            cyl.p0 - plane.normal() * d,
            cyl.axis,
            snap,
            cuts,
        );
    }
    let surf_cyl = *ctx.surface(ctx.face(fc).surface);
    numeric_ssi_cuts(ctx, fp, fc, plane_surface, &surf_cyl, snap, cuts)
}

/// The base conic of a circular or elliptical extrusion wall as a 3D curve in the
/// plane through its centre perpendicular to the extrusion direction:
/// `(center, [(unit axis, radius); 2])`.
fn wall_conic(e: &crate::geom::Extrusion) -> Option<(Point3, [(Point3, f64); 2])> {
    use crate::geom::{Ellipse2, Profile2};
    let ell = match e.profile {
        Profile2::Arc(a) => Ellipse2 {
            center: a.center,
            rx: a.radius,
            ry: a.radius,
            rot: 0.0,
            t0: a.t0,
            t1: a.t1,
        },
        Profile2::Ellipse(el) => el,
        _ => return None,
    };
    let (ex, ey) = ell.axes();
    Some((
        e.point2(ell.center),
        [
            (e.u_dir * ex.u + e.v_dir * ex.v, ell.rx),
            (e.u_dir * ey.u + e.v_dir * ey.v, ell.ry),
        ],
    ))
}

/// A circular or elliptical wall of either kind (a cylinder or an extrusion of a
/// conic): its base conic and extrusion direction.
type ConicAxes = [(Point3, f64); 2];

/// A curved extrusion wall (gap 1) whose sections the marcher traces: an arc wall
/// (a piece of a cylinder), an elliptical wall (of an elliptic cylinder), or a
/// quadratic or cubic Bézier wall.
fn marched_wall(surface: &Surface) -> bool {
    matches!(surface, Surface::Extrusion(e) if !matches!(e.profile, Profile2::Line(_)))
}

/// A curved extrusion wall against a cylinder, cone or sphere, or two curved walls
/// whose directions cross: traced by the numeric march (`numeric_ssi_cuts`).
/// Extrusion × torus stays a named error.
/// An ellipsoid or an elliptic cone against a cylinder, a cone, a sphere, another
/// ellipsoid or elliptic cone, or a curved extrusion wall (an elliptic one included): the
/// pairs gap 4 marches through the implicit equation. An elliptic torus is marched only
/// against a plane; against a curved surface it has the affinely coaxial rule
/// (`affine_coaxial_sections`) or a named error.
fn nurbs_curved_pair(a: &Surface, b: &Surface) -> bool {
    let marched = |s: &Surface| matches!(s, Surface::Nurbs(n) if !n.is_torus());
    let curved = |s: &Surface| {
        matches!(
            s,
            Surface::Cylinder(_) | Surface::Cone(_) | Surface::Sphere(_)
        ) || marched(s)
            || marched_wall(s)
    };
    (marched(a) && curved(b)) || (marched(b) && curved(a))
}

fn curved_wall_pair(a: &Surface, b: &Surface) -> bool {
    let quadric = |s: &Surface| {
        matches!(
            s,
            Surface::Cylinder(_) | Surface::Cone(_) | Surface::Sphere(_)
        )
    };
    (marched_wall(a) && quadric(b))
        || (marched_wall(b) && quadric(a))
        || (marched_wall(a) && marched_wall(b))
}

fn conic_wall_of(surface: &Surface) -> Option<(Point3, ConicAxes, Point3)> {
    match surface {
        Surface::Cylinder(c) => Some((
            c.p0,
            [(c.ref_dir, c.radius), (c.axis.cross(c.ref_dir), c.radius)],
            c.axis,
        )),
        Surface::Extrusion(e) => wall_conic(e).map(|(c, a)| (c, a, e.dir)),
        _ => None,
    }
}

/// Two circular/elliptical walls with parallel axes meet in rulings, one through each
/// crossing of their base conics (at most four). The crossings are found on the
/// first conic (sign changes of the second's implicit function, bisected); each
/// ruling is clipped to both faces and added as a line cut. Tangent conics touch
/// along a ruling, which is contact, not a cut.
fn parallel_wall_rulings(
    ctx: &mut Context,
    fa: FaceId,
    fb: FaceId,
    surf_a: &Surface,
    surf_b: &Surface,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    let (Some((ca, [(xa, ra), (ya, sa)], dir)), Some((cb, [(xb, rb), (yb, sb)], _))) =
        (conic_wall_of(surf_a), conic_wall_of(surf_b))
    else {
        return unsupported("boolean: unsupported surface pair");
    };
    let on_a = |t: f64| ca + xa * (ra * t.cos()) + ya * (sa * t.sin());
    let implicit_b = |p: Point3| {
        let d = p - cb;
        let d = d - dir * d.dot(dir);
        let (u, v) = (d.dot(xb) / rb, d.dot(yb) / sb);
        u * u + v * v - 1.0
    };
    const N: usize = 720;
    let tau = std::f64::consts::TAU;
    let vals: Vec<f64> = (0..N)
        .map(|i| implicit_b(on_a(tau * i as f64 / N as f64)))
        .collect();
    let scene = ctx
        .face_bbox(fa)
        .union(&ctx.face_bbox(fb))
        .diagonal()
        .max(crate::tolerance::MIN_SCALE);
    let tol = ctx.tolerance;
    for i in 0..N {
        let (f0, f1) = (vals[i], vals[(i + 1) % N]);
        if (f0 > 0.0) == (f1 > 0.0) {
            continue;
        }
        let (mut lo, mut hi) = (tau * i as f64 / N as f64, tau * (i + 1) as f64 / N as f64);
        let flo = f0;
        for _ in 0..80 {
            let mid = 0.5 * (lo + hi);
            if (implicit_b(on_a(mid)) > 0.0) == (flo > 0.0) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let origin = on_a(0.5 * (lo + hi));
        for (t0, t1) in clip_line_to_faces(ctx, fa, fb, origin, dir, scene, &tol) {
            let p0 = origin + dir * t0;
            let p1 = origin + dir * t1;
            if p0.distance(p1) <= snap * 1e-3 {
                continue;
            }
            add_cut_segment(ctx, fa, fb, p0, p1, snap, &tol, cuts)?;
        }
    }
    Ok(())
}

/// The ruling direction of a wall swept along a line: an extrusion of any
/// profile or a cylinder. (A plane contains every direction in it; it enters
/// `parallel_ruled_cuts` from `plane_extrusion_cuts`.)
fn ruling_dir(surface: &Surface) -> Option<Point3> {
    match surface {
        Surface::Extrusion(e) => Some(e.dir),
        Surface::Cylinder(c) => Some(c.axis),
        _ => None,
    }
}

/// An orthonormal frame of the plane perpendicular to a ruling direction.
struct SectionFrame {
    origin: Point3,
    e1: Point3,
    e2: Point3,
}

impl SectionFrame {
    fn new(origin: Point3, dir: Point3) -> Option<Self> {
        let dir = dir.normalize()?;
        let probe = if dir.x.abs() < 0.9 {
            Point3::new(1.0, 0.0, 0.0)
        } else {
            Point3::new(0.0, 1.0, 0.0)
        };
        let e1 = (probe - dir * probe.dot(dir)).normalize()?;
        let e2 = dir.cross(e1);
        Some(Self { origin, e1, e2 })
    }

    fn point(&self, p: Point3) -> Point2 {
        let r = p - self.origin;
        Point2::new(r.dot(self.e1), r.dot(self.e2))
    }

    fn vector(&self, v: Point3) -> Point2 {
        Point2::new(v.dot(self.e1), v.dot(self.e2))
    }

    fn lift(&self, q: Point2) -> Point3 {
        self.origin + self.e1 * q.u + self.e2 * q.v
    }
}

/// The cross-section of a ruled wall (or of a plane containing the ruling
/// direction) in `frame`. Projection along the direction is affine: a Bézier
/// profile stays a Bézier, a circular or elliptical arc becomes a conic given
/// by conjugate semi-diameters.
fn ruled_section(surface: &Surface, frame: &SectionFrame, dir: Point3) -> Option<Section> {
    use crate::geom::Profile2;
    match surface {
        Surface::Plane(pl) => Some(Section::Line {
            p: frame.point(pl.p0),
            d: frame.vector(pl.normal().cross(dir)),
        }),
        Surface::Extrusion(e) => {
            let at = |q: Point2| frame.point(e.point2(q));
            let along = |q: Point2| frame.vector(e.u_dir * q.u + e.v_dir * q.v);
            Some(match e.profile {
                Profile2::Line(l) => Section::Bezier(vec![at(l.p0), at(l.p1)]),
                Profile2::Quad(q) => Section::Bezier(vec![at(q.p0), at(q.p1), at(q.p2)]),
                Profile2::Cubic(c) => Section::Bezier(vec![at(c.p0), at(c.p1), at(c.p2), at(c.p3)]),
                Profile2::Arc(a) => Section::Conic {
                    c: at(a.center),
                    a: along(Point2::new(a.radius, 0.0)),
                    b: along(Point2::new(0.0, a.radius)),
                },
                Profile2::Ellipse(el) => {
                    let (ex, ey) = el.axes();
                    Section::Conic {
                        c: at(el.center),
                        a: along(ex * el.rx),
                        b: along(ey * el.ry),
                    }
                }
            })
        }
        Surface::Cylinder(c) => Some(Section::Conic {
            c: frame.point(c.p0),
            a: frame.vector(c.ref_dir * c.radius),
            b: frame.vector(c.axis.cross(c.ref_dir) * c.radius),
        }),
        _ => None,
    }
}

/// Two ruled walls with a common direction (extrusions of any profile,
/// cylinders, or a plane containing the direction) meet only in rulings, one
/// through each transversal crossing of their cross-sections
/// (`section2d::crossings`). Each ruling is clipped to both faces and added as
/// a line cut. Tangent sections touch along a ruling, which is contact, not a
/// cut; sections that overlap along a stretch are coincident walls, not
/// implemented here (a named error).
fn parallel_ruled_cuts(
    ctx: &mut Context,
    fa: FaceId,
    fb: FaceId,
    surf_a: &Surface,
    surf_b: &Surface,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    let Some(dir) = ruling_dir(surf_a)
        .or_else(|| ruling_dir(surf_b))
        .and_then(|d| d.normalize())
    else {
        return unsupported("boolean: unsupported surface pair");
    };
    let boxes = ctx.face_bbox(fa).union(&ctx.face_bbox(fb));
    let scene = boxes.diagonal().max(crate::tolerance::MIN_SCALE);
    let Some(frame) = SectionFrame::new(boxes.min.lerp(boxes.max, 0.5), dir) else {
        return unsupported("boolean: unsupported surface pair");
    };
    let (Some(sa), Some(sb)) = (
        ruled_section(surf_a, &frame, dir),
        ruled_section(surf_b, &frame, dir),
    ) else {
        return unsupported("boolean: unsupported surface pair");
    };
    let Ok(points) = crate::section2d::crossings(&sa, &sb, scene) else {
        return unsupported(
            "boolean: coincident walls with curved profiles (parallel extrusions whose \
             profiles overlap along a stretch) are not implemented",
        );
    };
    let tol = ctx.tolerance;
    // A ruling on a curved wall can end on a curved boundary (a cylinder's rim):
    // refine its ends onto that boundary, as for a plane against an arc wall.
    let curved = marched_wall(surf_a) || marched_wall(surf_b);
    for q in points {
        let origin = frame.lift(q);
        let intervals = if curved {
            clip_ruling_to_faces(ctx, fa, fb, origin, dir, scene, &tol)
        } else {
            clip_line_to_faces(ctx, fa, fb, origin, dir, scene, &tol)
        };
        for (t0, t1) in intervals {
            let p0 = origin + dir * t0;
            let p1 = origin + dir * t1;
            if p0.distance(p1) <= snap * 1e-3 {
                continue;
            }
            add_cut_segment(ctx, fa, fb, p0, p1, snap, &tol, cuts)?;
        }
    }
    Ok(())
}

/// Two cylinders with parallel axes meet in at most two straight lines (the
/// intersection of two circles, swept along the axis). Each line is clipped to
/// both face domains and added as a line cut; tangent circles touch along a
/// contact line, which is not a cut.
fn parallel_cylinder_cuts(
    ctx: &mut Context,
    fa: FaceId,
    fb: FaceId,
    ca: &Cylinder,
    cb: &Cylinder,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    let axis = ca.axis;
    let d_vec = cb.p0 - ca.p0;
    let d_vec = d_vec - axis * d_vec.dot(axis);
    let d = d_vec.length();
    let (r1, r2) = (ca.radius, cb.radius);
    // Relative tolerance on tangency: dimensionless, against the radii.
    let eps = TANGENT_REL * r1.max(r2);
    if d <= eps {
        return Ok(());
    }
    let Some(dir) = d_vec.normalize() else {
        return Ok(());
    };
    // Tangent circles (externally, or one inside the other) touch along one
    // ruling, a section edge: on A's circle toward B, or away from it when B is
    // the larger circle around A.
    if (d - (r1 + r2)).abs() <= eps || (d - (r1 - r2).abs()).abs() <= eps {
        let toward = if (d - (r2 - r1)).abs() <= eps && r2 > r1 {
            -1.0
        } else {
            1.0
        };
        let origin = ca.p0 + dir * (toward * r1);
        return tangent_ruling_cut(ctx, fa, fb, origin, axis, snap, cuts);
    }
    if d >= r1 + r2 || d <= (r1 - r2).abs() {
        return Ok(());
    }
    let side = axis.cross(dir);
    // Circle-circle intersection in the cross-section plane.
    let x = (d * d + r1 * r1 - r2 * r2) / (2.0 * d);
    let h2 = r1 * r1 - x * x;
    if h2 <= 0.0 {
        return Ok(());
    }
    let h = h2.sqrt();
    let scene = ctx
        .face_bbox(fa)
        .union(&ctx.face_bbox(fb))
        .diagonal()
        .max(crate::tolerance::MIN_SCALE);
    let tol = ctx.tolerance;
    for sign in [-1.0, 1.0] {
        let origin = ca.p0 + dir * x + side * (sign * h);
        for (ta, tb) in clip_line_to_faces(ctx, fa, fb, origin, axis, scene, &tol) {
            let p0 = origin + axis * ta;
            let p1 = origin + axis * tb;
            if p0.distance(p1) <= snap * 1e-3 {
                continue;
            }
            add_cut_segment(ctx, fa, fb, p0, p1, snap, &tol, cuts)?;
        }
    }
    Ok(())
}

/// Two spheres meet in one circle, in the plane perpendicular to the line of
/// centres. Returned as an `Ellipse3` (a circle), or `None` when the spheres do
/// not cross transversally (disjoint, nested, concentric, tangent).
fn sphere_sphere_circle(a: &crate::geom::Sphere, b: &crate::geom::Sphere) -> Option<Ellipse3> {
    let delta = b.center - a.center;
    let d = delta.length();
    let scale = a.radius.max(b.radius).max(crate::tolerance::MIN_SCALE);
    // Relative to the radii: tangent spheres (d = ra + rb or |ra - rb|) touch.
    let eps = 1e-9 * scale;
    if d <= eps || d >= a.radius + b.radius - eps || d <= (a.radius - b.radius).abs() + eps {
        return None;
    }
    let n = delta / d;
    let x = (d * d + a.radius * a.radius - b.radius * b.radius) / (2.0 * d);
    let rho2 = a.radius * a.radius - x * x;
    if rho2 <= 0.0 {
        return None;
    }
    // Any direction perpendicular to n; an irrational mix keeps the circle's
    // half-arc split points off the spheres' seams and poles.
    let probe = Point3::new(0.5773502691896258, 0.3090169943749474, 0.754709580222772);
    let ref_dir = (probe - n * probe.dot(n)).normalize()?;
    Some(Ellipse3 {
        center: a.center + n * x,
        normal: n,
        ref_dir,
        a: rho2.sqrt(),
        b: rho2.sqrt(),
    })
}

/// The parameters of `ellipse` where the straight boundary edges of `f` meet it.
fn ruling_params_on_ellipse(ctx: &Context, f: FaceId, ellipse: &Ellipse3, snap: f64) -> Vec<f64> {
    let mut out = Vec::new();
    for eid in face_boundary_edges(ctx, f) {
        let e = ctx.edge(eid);
        let Curve3::Line(line) = ctx.curve3(e.curve) else {
            continue;
        };
        let d = line.p1 - line.p0;
        let slope = ellipse.normal.dot(d);
        if slope.abs() <= 1e-9 * d.length() {
            continue;
        }
        let p = line.p0 + d * (ellipse.normal.dot(ellipse.center - line.p0) / slope);
        let t = ellipse_param(ellipse, p);
        if ellipse.eval(t).distance(p) <= snap {
            out.push(t);
        }
    }
    out
}

/// Sphere against sphere: the exact circle, clipped to both faces.
fn sphere_sphere_cuts(
    ctx: &mut Context,
    fa: FaceId,
    fb: FaceId,
    circle: &Ellipse3,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    let tol = ctx.tolerance;
    let surf_a = *ctx.surface(ctx.face(fa).surface);
    let surf_b = *ctx.surface(ctx.face(fb).surface);
    let mut breaks = Vec::new();
    for surf in [&surf_a, &surf_b] {
        if let Surface::Sphere(sph) = surf {
            breaks.extend(sphere_boundary_params(circle, sph));
        }
        if let Surface::Nurbs(n) = surf {
            breaks.extend(nurbs_boundary_params(circle, n));
        }
    }
    if !breaks.is_empty() {
        // An end goes to the nearest break, so a tube's or cone's seam has to be one as well.
        for f in [fa, fb] {
            breaks.extend(ruling_params_on_ellipse(ctx, f, circle, snap));
        }
    }
    let mut ivs = clip_ellipse_to_faces_with(ctx, fa, fb, circle, &tol, &breaks);
    // A section along a rim (a dome tangent to its rod's wall) is the rim's own pieces.
    let rims = cut_along_rims(ctx, fa, fb, circle, snap, cuts)?;
    ivs.retain(|&iv| !runs_along(ctx, &rims, circle, iv, snap));
    if ivs.is_empty() {
        // The section may run along a boundary edge of one face (a cone through a
        // torus's equator circle): not strictly inside that face, so not clipped,
        // but it still cuts the other face along the existing edge.
        attach_boundary_edges_on_conic(ctx, fa, fb, circle, snap, cuts)?;
        attach_boundary_edges_on_conic(ctx, fb, fa, circle, snap, cuts)?;
        return Ok(());
    }
    for (t0, t1) in ivs {
        if t1 - t0 <= 1e-12 {
            continue;
        }
        let (t0, t1) = (
            refine_to_boundary(ctx, circle, t0, [fa, fb], snap),
            refine_to_boundary(ctx, circle, t1, [fa, fb], snap),
        );
        let curve = SsiCurve3 {
            kind: SsiKind::Ellipse(*circle),
            t0,
            t1,
        };
        if let Some(eid) = existing_edge_for_curve(ctx, &curve, cuts, snap)
            && attach_existing_edge(ctx, [fa, fb], eid, &curve, snap, cuts)?
        {
            continue;
        }
        add_ssi_cut(ctx, fa, fb, curve, &surf_a, &surf_b, snap, cuts)?;
    }
    Ok(())
}

/// The boundary edges of `f_on` that lie along the conic `section` of the two
/// faces' surfaces, attached as cuts to `f_other` where they pass strictly inside
/// it. Such a section is an existing edge of one face; on the other it is a cut
/// like any other (§3.2, sections along an existing edge).
fn attach_boundary_edges_on_conic(
    ctx: &mut Context,
    f_on: FaceId,
    f_other: FaceId,
    section: &Ellipse3,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    let tol = ctx.tolerance;
    let on_conic = |p: Point3| section.eval(ellipse_param(section, p)).distance(p) <= snap;
    let face = ctx.face(f_on).clone();
    let mut edges: Vec<EdgeId> = Vec::new();
    for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
        for &cid in &ctx.loop_(*lid).coedges {
            let eid = ctx.coedge(cid).edge;
            let e = *ctx.edge(eid);
            if e.v0 == e.v1 || edges.contains(&eid) {
                continue;
            }
            let c = ctx.curve3(e.curve);
            if (0..=4).all(|k| on_conic(c.eval(e.t0 + (e.t1 - e.t0) * k as f64 / 4.0))) {
                edges.push(eid);
            }
        }
    }
    let surf_other = *ctx.surface(ctx.face(f_other).surface);
    for eid in edges {
        let e = *ctx.edge(eid);
        let mid = ctx.curve3(e.curve).eval(0.5 * (e.t0 + e.t1));
        let inside = project_to_surface(&surf_other, mid).is_some_and(|uv| {
            crate::brep::point_in_face(ctx, f_other, uv, &tol) == Containment::Inside
        });
        if !inside {
            continue;
        }
        let Some(curve) = edge_ssi_curve(ctx, eid) else {
            continue;
        };
        attach_existing_edge(ctx, [f_on, f_other], eid, &curve, snap, cuts)?;
    }
    Ok(())
}

/// Relative gap below which two surfaces count as tangent along a curve (a plane at
/// distance `r` from a cylinder's axis, two conics touching): `1e-9` of the radius.
/// The same threshold as the existing "tangent planes touch" test.
const TANGENT_REL: f64 = 1e-9;

/// A plane is parallel to a cylinder's axis when `|n · axis|` (two unit vectors,
/// dimensionless) is at most this. It used to be `1e-12 × radius`, a length, so a
/// rotated axis's roundoff (~1e-16) read as oblique below a radius of 1e-4 and the
/// pair got no cut (R3, 2026-12-17).
const PARALLEL_DOT: f64 = 1e-12;

/// A tangent contact along the straight line through `origin` along `dir` is a
/// real section edge (§3.2, tangent sections): clipped to both faces and added as
/// a line cut, so that both faces get the contact as an edge.
fn tangent_ruling_cut(
    ctx: &mut Context,
    fa: FaceId,
    fb: FaceId,
    origin: Point3,
    dir: Point3,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    let scene = ctx
        .face_bbox(fa)
        .union(&ctx.face_bbox(fb))
        .diagonal()
        .max(crate::tolerance::MIN_SCALE);
    let tol = ctx.tolerance;
    for (ta, tb) in clip_line_to_faces(ctx, fa, fb, origin, dir, scene, &tol) {
        let p0 = origin + dir * ta;
        let p1 = origin + dir * tb;
        if p0.distance(p1) <= snap * 1e-3 {
            continue;
        }
        add_cut_segment(ctx, fa, fb, p0, p1, snap, &tol, cuts)?;
    }
    Ok(())
}

/// Plane parallel to a cylinder's axis: zero, one (tangent) or two straight
/// rulings, each clipped to both face domains and added as a line cut.
fn plane_cylinder_rulings(
    ctx: &mut Context,
    fp: FaceId,
    fc: FaceId,
    plane: &Plane,
    cyl: &Cylinder,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    let n = plane.normal();
    let d = n.dot(cyl.p0 - plane.p0);
    let r = cyl.radius;
    let gap = r * r - d * d;
    // A tangent plane touches along one ruling, which is a section edge; a plane
    // farther away misses. "Tangent" is relative to the radius; r*r - d*d cancels
    // catastrophically near tangency, so compare the distance itself.
    if (r - d.abs()).abs() <= TANGENT_REL * r {
        return tangent_ruling_cut(ctx, fp, fc, cyl.p0 - n * d, cyl.axis, snap, cuts);
    }
    if gap <= 0.0 {
        return Ok(());
    }
    let Some(w) = cyl.axis.cross(n).normalize() else {
        return Ok(());
    };
    let centre = cyl.p0 - n * d;
    let offset = gap.sqrt();
    let scene = ctx
        .face_bbox(fp)
        .union(&ctx.face_bbox(fc))
        .diagonal()
        .max(crate::tolerance::MIN_SCALE);
    let tol = ctx.tolerance;
    for sign in [-1.0, 1.0] {
        let origin = centre + w * (sign * offset);
        for (ta, tb) in clip_ruling_to_faces(ctx, fp, fc, origin, cyl.axis, scene, &tol) {
            let p0 = origin + cyl.axis * ta;
            let p1 = origin + cyl.axis * tb;
            if p0.distance(p1) <= snap * 1e-3 {
                continue;
            }
            add_cut_segment(ctx, fp, fc, p0, p1, snap, &tol, cuts)?;
        }
    }
    Ok(())
}

/// Sub-arcs `(t0, t1)` of the closed conic `ellipse` (parameter range one full
/// turn, an interval may extend past `2*pi`) whose points lie in both faces.
/// A section lying entirely in both faces is returned as two half arcs so that
/// no edge is a closed loop. Boundaries are found by bisection.
fn clip_ellipse_to_faces(
    ctx: &Context,
    fa: FaceId,
    fb: FaceId,
    ellipse: &Ellipse3,
    tol: &Tolerance,
) -> Vec<(f64, f64)> {
    clip_ellipse_to_faces_with(ctx, fa, fb, ellipse, tol, &[])
}

/// Parameters at which a circle crosses a sphere's equator and its seam plane
/// (the boundaries of its four faces, poles included: a pole lies on the seam
/// plane). Exact, unlike the crossing found on a polygon of the face.
fn sphere_boundary_params(ellipse: &Ellipse3, sphere: &crate::geom::Sphere) -> Vec<f64> {
    let e1 = ellipse.ref_dir;
    let e2 = ellipse.normal.cross(ellipse.ref_dir);
    let seam_normal = sphere.axis.cross(sphere.ref_dir);
    let mut out = Vec::new();
    for n in [sphere.axis, seam_normal] {
        let a = ellipse.a * n.dot(e1);
        let b = ellipse.b * n.dot(e2);
        let d = n.dot(sphere.center - ellipse.center);
        let r = a.hypot(b);
        if r <= 1e-14 * ellipse.a.max(ellipse.b) || d.abs() > r {
            continue;
        }
        let phi = b.atan2(a);
        let delta = (d / r).clamp(-1.0, 1.0).acos();
        out.push(phi + delta);
        out.push(phi - delta);
    }
    out
}

/// `sphere_boundary_params` for a NURBS surface: where the ellipse crosses the images of
/// the source's equator plane (`q.z = 0`) and its seam plane (`q.y = 0`, `u` = 0 or pi),
/// the planes its faces are split along.
fn nurbs_boundary_params(ellipse: &Ellipse3, s: &crate::nurbs::NurbsSurface) -> Vec<f64> {
    let e1 = ellipse.ref_dir;
    let e2 = ellipse.normal.cross(ellipse.ref_dir);
    let mut out = Vec::new();
    for g in [Point3::new(0.0, 0.0, 1.0), Point3::new(0.0, 1.0, 0.0)] {
        let Some(n) = s.world_covector(g).normalize() else {
            continue;
        };
        let a = ellipse.a * n.dot(e1);
        let b = ellipse.b * n.dot(e2);
        let d = n.dot(s.center - ellipse.center);
        let r = a.hypot(b);
        if r <= 1e-14 * ellipse.a.max(ellipse.b) || d.abs() > r {
            continue;
        }
        let phi = b.atan2(a);
        let delta = (d / r).clamp(-1.0, 1.0).acos();
        out.push(phi + delta);
        out.push(phi - delta);
    }
    out
}

/// A revolved surface (or a cylinder's or elliptic cylinder's wall) as the affine image of
/// a circular one: a sphere, cone or torus as a NURBS frame, a cylinder by its section's
/// centre, two conjugate semi-diameters and its direction.
enum AffineRevolved {
    Quadric(crate::nurbs::NurbsSurface),
    Wall {
        center: Point3,
        e1: Point3,
        e2: Point3,
        dir: Point3,
    },
}

impl AffineRevolved {
    fn of(s: &Surface) -> Option<Self> {
        use crate::nurbs::NurbsSurface;
        Some(match s {
            Surface::Nurbs(n) => Self::Quadric(*n),
            Surface::Sphere(sp) => {
                let perp = sp.axis.cross(sp.ref_dir);
                Self::Quadric(NurbsSurface::ellipsoid(
                    sp.center,
                    [
                        sp.ref_dir * sp.radius,
                        perp * sp.radius,
                        sp.axis * sp.radius,
                    ],
                ))
            }
            Surface::Cone(c) => {
                let (perp, k) = (c.axis.cross(c.ref_dir), c.half_angle.tan());
                Self::Quadric(NurbsSurface::cone(
                    c.apex,
                    [c.ref_dir * k, perp * k, c.axis],
                    (0.0, 1.0),
                ))
            }
            Surface::Torus(t) => {
                let (perp, r) = (t.axis.cross(t.ref_dir), t.major_radius);
                Self::Quadric(NurbsSurface::torus(
                    t.center,
                    [t.ref_dir * r, perp * r, t.axis * r],
                    t.minor_radius / r,
                    t.v_mid,
                ))
            }
            Surface::Cylinder(c) => Self::Wall {
                center: c.p0,
                e1: c.ref_dir * c.radius,
                e2: c.axis.cross(c.ref_dir) * c.radius,
                dir: c.axis,
            },
            Surface::Extrusion(e) => {
                let (center, [(a, ra), (b, rb)]) = wall_conic(e)?;
                Self::Wall {
                    center,
                    e1: a * ra,
                    e2: b * rb,
                    dir: e.dir,
                }
            }
            Surface::Plane(_) => return None,
        })
    }

    /// The image under `x -> frame.local(x)`, as a circular surface when it is one.
    fn circular_in(&self, frame: &crate::nurbs::NurbsSurface) -> Option<Surface> {
        use crate::nurbs::NurbsSource;
        let eq = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(b.abs());
        let perp = |a: Point3, b: Point3| a.dot(b).abs() <= 1e-9 * a.length() * b.length();
        match self {
            Self::Quadric(n) => {
                let c = frame.local(n.center);
                let [a0, a1, a2] = n.ax.map(|a| frame.local_vector(a));
                let (l0, l1, l2) = (a0.length(), a1.length(), a2.length());
                if !(perp(a0, a1) && perp(a0, a2) && perp(a1, a2) && eq(l0, l1)) {
                    return None;
                }
                let (axis, ref_dir) = (a2 / l2, a0 / l0);
                Some(match n.source {
                    NurbsSource::Sphere if eq(l0, l2) => Surface::Sphere(crate::geom::Sphere {
                        center: c,
                        axis,
                        ref_dir,
                        radius: l0,
                    }),
                    NurbsSource::Cone { .. } => Surface::Cone(crate::geom::Cone {
                        apex: c,
                        axis,
                        ref_dir,
                        half_angle: (l0 / l2).atan(),
                    }),
                    NurbsSource::Torus { minor, v_mid } if eq(l0, l2) => {
                        Surface::Torus(crate::geom::Torus {
                            center: c,
                            axis,
                            ref_dir,
                            major_radius: l0,
                            minor_radius: minor * l0,
                            v_mid,
                        })
                    }
                    _ => return None,
                })
            }
            Self::Wall {
                center,
                e1,
                e2,
                dir,
            } => {
                let d = frame.local_vector(*dir).normalize()?;
                // the section across the direction: the semi-diameters' components there
                let p1 = frame.local_vector(*e1);
                let p2 = frame.local_vector(*e2);
                let (p1, p2) = (p1 - d * p1.dot(d), p2 - d * p2.dot(d));
                if !(perp(p1, p2) && eq(p1.length(), p2.length())) {
                    return None;
                }
                Some(Surface::Cylinder(crate::geom::Cylinder {
                    p0: frame.local(*center),
                    axis: d,
                    ref_dir: p1.normalize()?,
                    radius: p1.length(),
                }))
            }
        }
    }
}

/// Gap 4 run 2, decision 4: two faces whose surfaces are the images of coaxial revolved
/// surfaces (cylinder, cone, sphere, torus) under one affine map meet in the images of
/// the circles the coaxial pair meets in (`coaxial_revolved_circles`), exact ellipses.
/// The test is on the two surfaces: in the local frame of the first NURBS surface of the
/// pair, both must be circular and coaxial. `None` when the pair is not such a pair (no
/// NURBS surface, or not affinely coaxial); `Some(empty)` when they don't cross.
fn affine_coaxial_sections(a: &Surface, b: &Surface, snap: f64) -> Option<Vec<Ellipse3>> {
    let (ra, rb) = (AffineRevolved::of(a)?, AffineRevolved::of(b)?);
    // The frame to pull both back by: a sphere's or a torus's is the map's image of an
    // orthonormal frame, uniformly scaled; a cone's also stretches the section against the
    // axis by tan(a), so a sphere or torus pulled back by it is not circular (an elliptic
    // cone against an elliptic torus failed so). Each NURBS surface's frame is tried, a
    // cone's last.
    let mut frames: Vec<crate::nurbs::NurbsSurface> = [a, b]
        .into_iter()
        .filter_map(|s| match s {
            Surface::Nurbs(n) => Some(*n),
            _ => None,
        })
        .collect();
    frames.sort_by_key(|n| n.is_cone());
    frames.into_iter().find_map(|frame| {
        let la = ra.circular_in(&frame)?;
        let lb = rb.circular_in(&frame)?;
        // lengths in the local frame are world lengths over the frame's stretch
        let stretch = frame.semi_axes()[0].max(f64::MIN_POSITIVE);
        let circles = coaxial_revolved_circles(&la, &lb, snap / stretch)?;
        Some(
            circles
                .iter()
                .filter_map(|c| affine_ellipse(&frame, c))
                .collect(),
        )
    })
}

/// `clip_ellipse_to_faces` with exact boundary parameters: a crossing found on
/// the polygon of a face is moved to the nearest of `breaks` (within a quarter
/// radian). The polygon of a face is wrong by up to the sagitta everywhere and
/// by much more at a pole, where its two corners are one point.
fn clip_ellipse_to_faces_with(
    ctx: &Context,
    fa: FaceId,
    fb: FaceId,
    ellipse: &Ellipse3,
    tol: &Tolerance,
    breaks: &[f64],
) -> Vec<(f64, f64)> {
    let tau = std::f64::consts::TAU;
    let snap_to_break = |t: f64| -> f64 {
        let mut best: Option<(f64, f64)> = None;
        for &b in breaks {
            // nearest image of b to t
            let bb = b + tau * ((t - b) / tau).round();
            let d = (bb - t).abs();
            if d <= 0.25 && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, bb));
            }
        }
        best.map_or(t, |(_, bb)| bb)
    };
    // A point's verdict has a tolerance band around each face boundary
    // (`OnBoundary`). The crossing with the boundary is the midpoint between the
    // two band edges: where the point stops being strictly inside, and where it
    // stops being inside-or-on-the-boundary. A band edge alone sits up to 1e-9 of
    // the face size from the boundary and the edge's endpoints would then not
    // match the boundary vertices.
    let verdict = |t: f64, strict: bool| {
        let p = ellipse.eval(t);
        [fa, fb].into_iter().all(|f| {
            let surface = ctx.surface(ctx.face(f).surface);
            let Some(uv) = project_to_surface(surface, p) else {
                return false;
            };
            // `u` of an angular surface is defined modulo 2*pi and projected
            // into [0, 2*pi): a point just under 2*pi is also just beside u = 0.
            // Test the periodic images so the tolerance band is symmetric
            // around a seam boundary.
            let images: &[f64] = if periodic_u(surface) {
                &[0.0, -tau, tau]
            } else {
                &[0.0]
            };
            images.iter().any(|shift| {
                let c = crate::brep::point_in_face(ctx, f, Point2::new(uv.u + shift, uv.v), tol);
                if strict {
                    c == Containment::Inside
                } else {
                    c != Containment::Outside
                }
            })
        })
    };
    // Samples: 720 even steps, plus a pair just either side of each point where a
    // boundary edge of one face crosses the other face's surface (which lies on the
    // section). A piece of the section shorter than a step (between a cone's seam and
    // the rim of a tube's cap, say) is found from its ends.
    const N: usize = 720;
    let mut ts: Vec<f64> = (0..N).map(|i| tau * i as f64 / N as f64).collect();
    let size = ellipse.a.max(ellipse.b);
    let surf_a = *ctx.surface(ctx.face(fa).surface);
    let surf_b = *ctx.surface(ctx.face(fb).surface);
    // Where the faces' surfaces only touch along the section (a ball in a tube of its radius) an
    // edge that crosses the section crosses neither surface: look for its crossing with the
    // section's plane as well.
    let plane = |p: Point3| (p - ellipse.center).dot(ellipse.normal);
    for p in boundary_crossings(ctx, fa, &surf_b)
        .into_iter()
        .chain(boundary_crossings(ctx, fb, &surf_a))
        .chain(edges_through_plane(ctx, [fa, fb], &plane))
    {
        let t = ellipse_param(ellipse, p);
        if ellipse.eval(t).distance(p) > 1e-6 * size {
            continue;
        }
        for dt in [-1e-6, 1e-6] {
            ts.push((t + dt).rem_euclid(tau));
        }
    }
    // The same at the faces' corners on the section: a short piece between a corner and a
    // crossing near it is found from either end.
    for f in [fa, fb] {
        for eid in face_boundary_edges(ctx, f) {
            let p = ctx.vertex(ctx.edge(eid).v0).point;
            let t = ellipse_param(ellipse, p);
            if ellipse.eval(t).distance(p) <= 1e-9 * size {
                ts.push((t - 1e-6).rem_euclid(tau));
                ts.push((t + 1e-6).rem_euclid(tau));
            }
        }
    }
    ts.sort_by(f64::total_cmp);
    ts.dedup();
    let n = ts.len();
    // the k-th sample, unwrapped past either end of [0, 2*pi)
    let t_at = |k: isize| {
        let m = n as isize;
        ts[k.rem_euclid(m) as usize] + tau * k.div_euclid(m) as f64
    };
    let states: Vec<bool> = ts.iter().map(|&t| verdict(t, true)).collect();
    if states.iter().all(|&b| b) {
        return vec![(0.0, std::f64::consts::PI), (std::f64::consts::PI, tau)];
    }
    if states.iter().all(|&b| !b) {
        return Vec::new();
    }
    // Crossing between sample i and i+1: bisect each band edge, take the middle.
    let boundary = |i: usize| {
        let bisect = |strict: bool, mut lo: f64, mut hi: f64| {
            let s = verdict(lo, strict);
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                if verdict(mid, strict) == s {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            0.5 * (lo + hi)
        };
        let i = i as isize;
        let strict_root = bisect(true, t_at(i), t_at(i + 1));
        // The tolerance band may already contain the sample before/after the
        // strict flip, so search the band edge in a wider bracket.
        let (lo, hi) = (t_at(i - 1), t_at(i + 2));
        let loose_root = if verdict(lo, false) != verdict(hi, false) {
            bisect(false, lo, hi)
        } else {
            strict_root
        };
        snap_to_break(0.5 * (strict_root + loose_root))
    };
    // Start at a sample that is outside so intervals never wrap.
    let first_out = states.iter().position(|&b| !b).unwrap_or(0);
    let mut out = Vec::new();
    let mut start: Option<f64> = None;
    for k in 0..n {
        let i = (first_out + k) % n;
        let j = (i + 1) % n;
        let base = if i < first_out { tau } else { 0.0 };
        if states[i] != states[j] {
            let b = boundary(i) + base;
            if states[j] {
                start = Some(b);
            } else if let Some(s) = start.take() {
                out.push((s, b));
            }
        }
    }
    out
}

/// A clipped section ends where it meets the boundary of a face, found by
/// bisection on a polygon of that boundary: off the true crossing by up to the
/// polygon's sagitta. The other cut that meets the same boundary point (an
/// analytic line, say) is exact, so the two endpoints would never merge.
/// Move `t` onto the exact intersection with the nearest circular or straight
/// boundary edge (Gauss-Newton on `E(t) - C(s)`); an endpoint that is not near
/// any such edge (an arbitrary split of a full circle) is left alone.
///
/// Where the section is tangent to the boundary at one of its corners, that crossing is a
/// double root, known only to about the square root of roundoff. The end would be snapped to
/// the corner's vertex anyway, so a corner within `snap` of it that lies on the section gives
/// the end's exact parameter.
///
/// A section that leaves a corner tangent to one of its sides is on that side, to within the
/// clip's tolerance, for a stretch much longer than `snap`, and the clip ends it somewhere in
/// the stretch. If the section stays within `snap` of the boundary all the way to a corner on
/// it, it ends at the corner.
fn refine_to_boundary(
    ctx: &Context,
    ellipse: &Ellipse3,
    t: f64,
    faces: [FaceId; 2],
    snap: f64,
) -> f64 {
    let size = ellipse.a.max(ellipse.b);
    let t = refine_curve_to_boundary(
        ctx,
        &|t| ellipse.eval(t),
        &|t| ellipse.dt(t),
        t,
        faces,
        size,
        0.05,
    );
    let end = ellipse.eval(t);
    for f in faces {
        for eid in face_boundary_edges(ctx, f) {
            let e = ctx.edge(eid);
            for v in [e.v0, e.v1] {
                let p = ctx.vertex(v).point;
                if p.distance(end) > snap {
                    continue;
                }
                let tv = ellipse_param(ellipse, p);
                if ellipse.eval(tv).distance(p) <= 1e-9 * size {
                    let tau = std::f64::consts::TAU;
                    return tv + tau * ((t - tv) / tau).round();
                }
            }
        }
    }
    for f in faces {
        for eid in face_boundary_edges(ctx, f) {
            let e = ctx.edge(eid);
            for v in [e.v0, e.v1] {
                let p = ctx.vertex(v).point;
                let tv = ellipse_param(ellipse, p);
                if ellipse.eval(tv).distance(p) > snap {
                    continue;
                }
                let tau = std::f64::consts::TAU;
                let tv = tv + tau * ((t - tv) / tau).round();
                if (tv - t).abs() <= 0.05
                    && (0..=8).all(|k| {
                        let q = ellipse.eval(t + (tv - t) * k as f64 / 8.0);
                        near_face_boundary(ctx, f, q, snap)
                    })
                {
                    return tv;
                }
            }
        }
    }
    t
}

/// `refine_to_boundary` for any curve `eval(t)` with derivative `deriv(t)`: `size`
/// is the curve's size (the reach and the miss scale with it) and `max_step` the
/// largest parameter move accepted.
fn refine_curve_to_boundary(
    ctx: &Context,
    eval: &dyn Fn(f64) -> Point3,
    deriv: &dyn Fn(f64) -> Point3,
    t: f64,
    faces: [FaceId; 2],
    size: f64,
    max_step: f64,
) -> f64 {
    let reach = 2e-3 * size;
    let p = eval(t);
    let mut best: Option<(Curve3, f64, f64)> = None;
    for f in faces {
        let face = ctx.face(f);
        for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            for &cid in &ctx.loop_(*lid).coedges {
                let e = ctx.edge(ctx.coedge(cid).edge);
                let curve = ctx.curve3(e.curve);
                // A Bézier boundary (a glyph or other curved outline) is tested by
                // point-in-face as a 16-chord polyline per segment, so the clipped
                // endpoint can sit a chord's sag away from it: reach that far.
                let reach = match curve {
                    Curve3::Arc(_) | Curve3::Line(_) | Curve3::Ssi(_) => reach,
                    Curve3::Quad(_) | Curve3::Cubic(_) => reach.max(1e-2 * curve.bbox().diagonal()),
                    Curve3::Numeric(_) => continue,
                };
                let (s, d) = curve.closest_point(p);
                if d <= reach && best.as_ref().is_none_or(|b| d < b.2) {
                    best = Some((curve.clone(), s, d));
                }
            }
        }
    }
    let Some((curve, mut s, _)) = best else {
        return t;
    };
    let mut tt = t;
    // A crossing converges in a few steps. Where the curve is tangent to the boundary (a
    // circle ending at the corner of the square around it) each step only halves the error.
    for step in 0..60 {
        let f = eval(tt) - curve.eval(s);
        let (de, dc) = (deriv(tt), curve.dt(s));
        // Normal equations of J = [de, -dc].
        let a11 = de.dot(de);
        let a12 = -de.dot(dc);
        let a22 = dc.dot(dc);
        let b1 = -de.dot(f);
        let b2 = dc.dot(f);
        let det = a11 * a22 - a12 * a12;
        if det.abs() <= 1e-18 * a11 * a22 {
            // parallel from the start: nothing to refine; or converged on a tangency
            if step == 0 {
                return t;
            }
            break;
        }
        let dt = (b1 * a22 - b2 * a12) / det;
        let ds = (a11 * b2 - a12 * b1) / det;
        tt += dt;
        s += ds;
        let done = if step < 7 { 1e-15 } else { 1e-12 };
        if dt.abs() < done && ds.abs() < done {
            break;
        }
    }
    let miss = (eval(tt) - curve.eval(s)).length();
    if miss <= 1e-9 * size && (tt - t).abs() <= max_step {
        tt
    } else {
        t
    }
}

/// Plane sections that the whole-arc analytic cuts cannot take (the section
/// leaves a face): clip the exact conic to both face domains and add each
/// sub-arc as an analytic cut.
fn plane_ellipse_clipped_cuts(
    ctx: &mut Context,
    fp: FaceId,
    fc: FaceId,
    ellipse: &Ellipse3,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    let tol = ctx.tolerance;
    let surf_plane = *ctx.surface(ctx.face(fp).surface);
    let surf_curved = *ctx.surface(ctx.face(fc).surface);
    // The section is a rim of the plane face itself (a mapped tube's inner rim, where the
    // other tube's wall on the same surface crosses the plane): it exists as edges.
    // Clipping it would test the conic against the face's boundary, which is the conic
    // itself, and the clip flickers in and out along the boundary's chords: pieces that
    // end off each other.
    let on_own_rim = matches!(surf_curved, Surface::Extrusion(_))
        && !rim_edges_on_ellipse(ctx, fp, ellipse, snap).is_empty();
    let mut intervals = if on_own_rim {
        Vec::new()
    } else {
        clip_ellipse_to_faces(ctx, fp, fc, ellipse, &tol)
    };
    if !matches!(surf_curved, Surface::Extrusion(_)) {
        // The same for a ball, a tube or a cone (a rod's end in the plane of its dome's
        // equator): what the clip found along a rim is flicker.
        let rims = cut_along_rims(ctx, fp, fc, ellipse, snap, cuts)?;
        intervals.retain(|&iv| !runs_along(ctx, &rims, ellipse, iv, snap));
    }
    if intervals.is_empty() && matches!(surf_curved, Surface::Extrusion(_)) {
        // The section may be exactly the rim of the plane's own face (a tool's cap
        // on the wall it was cut through): then it is that existing edge, and the
        // wall needs a trace of it.
        for (eid, curve) in rim_edges_on_ellipse(ctx, fp, ellipse, snap) {
            // Only the rim pieces that run along (or through) this wall face: a wall
            // half does not take the other half's rim.
            let mid = curve.eval(0.5 * (curve.t0 + curve.t1));
            let surface = *ctx.surface(ctx.face(fc).surface);
            let inside = project_to_surface(&surface, mid).is_some_and(|uv| {
                crate::brep::point_in_face(ctx, fc, uv, &ctx.tolerance) != Containment::Outside
            });
            if inside {
                attach_existing_edge(ctx, [fp, fc], eid, &curve, snap, cuts)?;
            }
        }
    }
    if intervals.is_empty() && !matches!(surf_curved, Surface::Extrusion(_)) {
        // The section runs along the rim of the curved face (a boss standing on the plane
        // and straddling the plane face's outline): the rim pieces lying inside the plane
        // face are the cut, and they exist as edges already.
        for (eid, curve) in rim_edges_on_ellipse(ctx, fc, ellipse, snap) {
            let mid = curve.eval(0.5 * (curve.t0 + curve.t1));
            let inside = project_to_surface(&surf_plane, mid).is_some_and(|uv| {
                crate::brep::point_in_face(ctx, fp, uv, &ctx.tolerance) == Containment::Inside
            });
            if inside {
                attach_existing_edge(ctx, [fp, fc], eid, &curve, snap, cuts)?;
            }
        }
    }
    for (t0, t1) in intervals {
        if t1 - t0 <= 1e-12 {
            continue;
        }
        let (mut t0, mut t1) = (
            refine_to_boundary(ctx, ellipse, t0, [fp, fc], snap),
            refine_to_boundary(ctx, ellipse, t1, [fp, fc], snap),
        );
        if let Some((poles, size)) = sphere_poles(&surf_curved) {
            t0 = snap_to_sphere_pole(ctx, fc, poles, size, ellipse, t0);
            t1 = snap_to_sphere_pole(ctx, fc, poles, size, ellipse, t1);
        }
        let curve = SsiCurve3 {
            kind: SsiKind::Ellipse(*ellipse),
            t0,
            t1,
        };
        if let Some(eid) = existing_edge_for_curve(ctx, &curve, cuts, snap)
            && attach_existing_edge(ctx, [fp, fc], eid, &curve, snap, cuts)?
        {
            continue;
        }
        add_ssi_cut(ctx, fp, fc, curve, &surf_plane, &surf_curved, snap, cuts)?;
    }
    attach_coplanar_boundary_edges(ctx, fp, fc, &surf_plane, snap, cuts)?;
    Ok(())
}

/// A section of a sphere that passes through a pole ends at the pole, but the clip finds its
/// end on a polygon of the face, where the pole is one point of a whole edge: a few clip steps
/// short of it. If the circle passes through a pole that is a vertex of the face and the end
/// is within a clip step or two of it, the end is the pole.
fn snap_to_sphere_pole(
    ctx: &Context,
    face: FaceId,
    poles: [Point3; 2],
    size: f64,
    ellipse: &Ellipse3,
    t: f64,
) -> f64 {
    let tau = std::f64::consts::TAU;
    let second = ellipse.normal.cross(ellipse.ref_dir);
    for pole in poles {
        let q = pole - ellipse.center;
        let t_pole = (q.dot(second) / ellipse.b).atan2(q.dot(ellipse.ref_dir) / ellipse.a);
        if ellipse.eval(t_pole).distance(pole) > 1e-9 * size {
            continue;
        }
        let tp = t_pole + tau * ((t - t_pole) / tau).round();
        if (tp - t).abs() > 0.15 {
            continue;
        }
        let f = ctx.face(face);
        let has_vertex = std::iter::once(f.outer)
            .chain(f.inners.iter().copied())
            .flat_map(|l| ctx.loop_(l).coedges.clone())
            .any(|c| {
                let e = ctx.edge(ctx.coedge(c).edge);
                [e.v0, e.v1]
                    .iter()
                    .any(|&v| ctx.vertex(v).point.distance(pole) <= 1e-6 * size)
            });
        if has_vertex {
            return tp;
        }
    }
    t
}

/// The poles of a sphere or an ellipsoid and its size (the radius, the longest semi-axis).
fn sphere_poles(surface: &Surface) -> Option<([Point3; 2], f64)> {
    match surface {
        Surface::Sphere(s) => Some((
            [s.center + s.axis * s.radius, s.center - s.axis * s.radius],
            s.radius,
        )),
        Surface::Nurbs(n) if n.is_ellipsoid() => {
            Some(([n.center + n.ax[2], n.center - n.ax[2]], n.scale()))
        }
        _ => None,
    }
}

/// Edges of the face `f` that lie on the conic `ellipse` (the rim of a cap that the
/// section coincides with): `(edge, its curve)`.
fn rim_edges_on_ellipse(
    ctx: &Context,
    f: FaceId,
    ellipse: &Ellipse3,
    snap: f64,
) -> Vec<(EdgeId, SsiCurve3)> {
    rim_edges_near_ellipse(ctx, f, ellipse, snap, 1e-9)
}

/// `rim_edges_on_ellipse` with the edges anywhere within `snap` of the section: a section
/// computed from a scaled and turned model is off its rim by rounding, a few 1e-9 of its size.
fn rim_edges_along_section(
    ctx: &Context,
    f: FaceId,
    ellipse: &Ellipse3,
    snap: f64,
) -> Vec<(EdgeId, SsiCurve3)> {
    rim_edges_near_ellipse(ctx, f, ellipse, snap, snap / ellipse.a.max(ellipse.b))
}

fn rim_edges_near_ellipse(
    ctx: &Context,
    f: FaceId,
    ellipse: &Ellipse3,
    snap: f64,
    off: f64,
) -> Vec<(EdgeId, SsiCurve3)> {
    let on_conic = |p: Point3| {
        let rel = p - ellipse.center;
        if rel.dot(ellipse.normal).abs() > snap {
            return false;
        }
        let a = rel.dot(ellipse.ref_dir) / ellipse.a;
        let b = rel.dot(ellipse.normal.cross(ellipse.ref_dir)) / ellipse.b;
        (a * a + b * b - 1.0).abs() <= off
    };
    let face = ctx.face(f);
    let mut out = Vec::new();
    for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
        for &cid in &ctx.loop_(*lid).coedges {
            let eid = ctx.coedge(cid).edge;
            if out.iter().any(|(e, _)| *e == eid) {
                continue;
            }
            let e = ctx.edge(eid);
            let Some(curve) = edge_ssi_curve(ctx, eid) else {
                continue;
            };
            let c3 = ctx.curve3(e.curve);
            if (0..=4).all(|k| on_conic(c3.eval(e.t0 + (e.t1 - e.t0) * k as f64 / 4.0))) {
                out.push((eid, curve));
            }
        }
    }
    out
}

/// Boundary edges of the curved face `fc` that already lie in the plane of `fp`
/// (a tool face flush with a sphere's equator, say) need a pcurve on the plane
/// face, not a new cut: the curve exists as an edge, only its trace on the plane
/// is missing.
fn attach_coplanar_boundary_edges(
    ctx: &mut Context,
    fp: FaceId,
    fc: FaceId,
    surf_plane: &Surface,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    let Some(plane) = planar_surface(surf_plane) else {
        return Ok(());
    };
    let n = plane.normal();
    let mut candidates: Vec<EdgeId> = Vec::new();
    let face = ctx.face(fc);
    for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
        for &cid in &ctx.loop_(*lid).coedges {
            let e = ctx.coedge(cid).edge;
            if !candidates.contains(&e) {
                candidates.push(e);
            }
        }
    }
    for eid in candidates {
        let e = *ctx.edge(eid);
        if e.v0 == e.v1 || face_has_edge(ctx, fp, eid) || face_has_edge_like(ctx, fp, eid, snap) {
            continue;
        }
        let curve = ctx.curve3(e.curve).clone();
        let samples = (0..=4).map(|k| curve.eval(e.t0 + (e.t1 - e.t0) * k as f64 / 4.0));
        let samples: Vec<Point3> = samples.collect();
        if !samples.iter().all(|p| n.dot(*p - plane.p0).abs() <= snap) {
            continue;
        }
        let plane_face_uv = |p: Point3| project_to_surface(surf_plane, p);
        if !samples.iter().all(|&p| {
            plane_face_uv(p).is_some_and(|uv| {
                !matches!(
                    crate::brep::point_in_face(ctx, fp, uv, &ctx.tolerance),
                    Containment::Outside
                )
            })
        }) {
            continue;
        }
        let pc = match &curve {
            Curve3::Arc(a) => {
                let ellipse = Ellipse3 {
                    center: a.center,
                    normal: a.axis,
                    ref_dir: a.ref_dir,
                    a: a.radius,
                    b: a.radius,
                };
                let ssi = SsiCurve3 {
                    kind: SsiKind::Ellipse(ellipse),
                    t0: e.t0,
                    t1: e.t1,
                };
                let Some(proj) = ProjectSurface::from_surface(surf_plane) else {
                    continue;
                };
                ctx.add_curve2(Curve2::Ssi(SsiPcurve2 {
                    surface: proj,
                    curve: ssi,
                }))
            }
            Curve3::Line(_) => pcurve_for_edge_on_face(ctx, eid, fp)?,
            // a rim that is itself an exact ellipse (an elliptical profile's cap edge)
            Curve3::Ssi(c) if matches!(c.kind, SsiKind::Ellipse(_)) => {
                let Some(proj) = ProjectSurface::from_surface(surf_plane) else {
                    continue;
                };
                ctx.add_curve2(Curve2::Ssi(SsiPcurve2 {
                    surface: proj,
                    curve: SsiCurve3 {
                        kind: c.kind,
                        t0: e.t0,
                        t1: e.t1,
                    },
                }))
            }
            // A planar Bézier rim: its image in the plane's affine uv is the Bézier of
            // its control points' images, at the same parameter.
            Curve3::Quad(q) => {
                let (Some(a), Some(b), Some(c)) = (
                    plane_face_uv(q.p0),
                    plane_face_uv(q.p1),
                    plane_face_uv(q.p2),
                ) else {
                    continue;
                };
                ctx.add_curve2(Curve2::Quad(crate::geom::QuadBezier2 {
                    p0: a,
                    p1: b,
                    p2: c,
                }))
            }
            Curve3::Cubic(q) => {
                let (Some(a), Some(b), Some(c), Some(d)) = (
                    plane_face_uv(q.p0),
                    plane_face_uv(q.p1),
                    plane_face_uv(q.p2),
                    plane_face_uv(q.p3),
                ) else {
                    continue;
                };
                ctx.add_curve2(Curve2::Cubic(crate::geom::CubicBezier2 {
                    p0: a,
                    p1: b,
                    p2: c,
                    p3: d,
                }))
            }
            _ => continue,
        };
        cuts.push(CutSeg {
            edge: eid,
            face_pcurves: vec![(fp, pc)],
        });
    }
    Ok(())
}

/// A plane through the cone's apex cuts it in zero, one or two generator lines
/// (or just the apex). Returns `true` when the plane passes through the apex (the
/// case is then fully handled here, including "no lines").
fn plane_cone_apex_lines(
    ctx: &mut Context,
    fp: FaceId,
    fc: FaceId,
    plane: &Plane,
    cone: &crate::geom::Cone,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<bool> {
    let n = plane.normal();
    let scene = ctx
        .face_bbox(fp)
        .union(&ctx.face_bbox(fc))
        .diagonal()
        .max(crate::tolerance::MIN_SCALE);
    if n.dot(cone.apex - plane.p0).abs() > 1e-9 * scene {
        return Ok(false);
    }
    // Generator direction w(u) = axis + k (cos u ref + sin u perp), n . w = 0.
    let k = cone.half_angle.tan();
    let perp = cone.axis.cross(cone.ref_dir);
    let na = n.dot(cone.axis);
    let (nr, np) = (n.dot(cone.ref_dir), n.dot(perp));
    let amp = (nr * nr + np * np).sqrt();
    if amp <= 1e-14 || k <= 0.0 {
        return Ok(true);
    }
    let c = -na / (k * amp);
    if c.abs() >= 1.0 - 1e-12 {
        // Tangent plane (one line) or no real section: contact only.
        return Ok(true);
    }
    let phi = np.atan2(nr);
    let delta = c.acos();
    let tol = ctx.tolerance;
    // The generators the plane contains are two lines; only those inside the face's angular
    // range belong to it (near the apex the uv chart collapses, so a generator outside the
    // range still looks inside there). `u` is taken on the branch the face lives on.
    let (u_lo, u_hi, v_lo, _) = face_uv_range(ctx, fc);
    let surf_plane = *ctx.surface(ctx.face(fp).surface);
    let tau = std::f64::consts::TAU;
    let slack = 1e-7;
    for u in [phi + delta, phi - delta] {
        let branch = (-2..=2)
            .map(|k| u + tau * k as f64)
            .find(|&v| v >= u_lo - slack && v <= u_hi + slack);
        let Some(u) = branch else { continue };
        let w = cone.axis + (cone.ref_dir * u.cos() + perp * u.sin()) * k;
        let Some(dir) = w.normalize() else {
            continue;
        };
        let ivs = clip_line_to_faces(ctx, fp, fc, cone.apex, dir, scene, &tol);
        for (ta, tb) in ivs {
            // The point-in-face test is unreliable in the apex's neighbourhood (the uv chart
            // collapses there), so an interval that starts near the apex of a face that has
            // one starts at it, if the plane face covers the way there.
            let covered = |t: f64| {
                project_to_surface(&surf_plane, cone.apex + dir * t).is_some_and(|uv| {
                    crate::brep::point_in_face(ctx, fp, uv, &tol) != Containment::Outside
                })
            };
            let from_apex = ta <= 0.1 * scene
                && v_lo <= 1e-9 * scene
                && (0..8).all(|k| covered(ta * (k as f64 + 0.5) / 8.0));
            let ta = if from_apex { 0.0 } else { ta };
            let tb = tb.max(0.0);
            let p0 = cone.apex + dir * ta;
            let p1 = cone.apex + dir * tb;
            if p0.distance(p1) <= snap * 1e-3 {
                continue;
            }
            let v_of = |p: Point3| (p - cone.apex).dot(cone.axis);
            let uv = (Point2::new(u, v_of(p0)), Point2::new(u, v_of(p1)));
            add_cut_segment_uv(ctx, fp, fc, p0, p1, Some(uv), snap, &tol, cuts)?;
        }
    }
    Ok(true)
}

/// Axis line (point, unit direction) of a surface of revolution, `None` for a sphere
/// (every line through its centre) and for non-revolved surfaces.
fn revolution_axis(s: &Surface) -> Option<(Point3, Option<Point3>, Point3)> {
    match s {
        Surface::Cylinder(c) => Some((c.p0, Some(c.axis), c.ref_dir)),
        Surface::Cone(c) => Some((c.apex, Some(c.axis), c.ref_dir)),
        Surface::Torus(t) => Some((t.center, Some(t.axis), t.ref_dir)),
        Surface::Sphere(sp) => Some((sp.center, None, sp.ref_dir)),
        _ => None,
    }
}

/// The meridian of a coaxial surface of revolution in the (r, z) half-plane.
enum Meridian {
    /// `r = alpha * z + beta`
    Line { alpha: f64, beta: f64 },
    /// `(r - cr)^2 + (z - cz)^2 = rho^2`
    Circle { cr: f64, cz: f64, rho: f64 },
}

/// Two coaxial surfaces of revolution (cylinder, cone, sphere centred on the axis, torus)
/// meet in circles about the axis: the crossings of their meridians in the (r, z)
/// half-plane. `None` when the pair is not such a pair (not coaxial, or another surface
/// kind, or two spheres, which have their own path); `Some(empty)` when the meridians do
/// not cross (or only touch).
fn coaxial_revolved_circles(a: &Surface, b: &Surface, snap: f64) -> Option<Vec<Ellipse3>> {
    let (pa, axa, refa) = revolution_axis(a)?;
    let (pb, axb, refb) = revolution_axis(b)?;
    let (origin, w, ref_hint) = match (axa, axb) {
        (Some(w), Some(wb)) => {
            if w.cross(wb).length() > 1e-9 {
                return None;
            }
            (pa, w, refa)
        }
        (Some(w), None) => (pa, w, refa),
        (None, Some(w)) => (pb, w, refb),
        (None, None) => return None,
    };
    // The circles' zero direction: the reference of the surface that owns the axis,
    // made perpendicular to it (a sphere's own reference may lie along the axis).
    let ref_dir = (ref_hint - w * ref_hint.dot(w)).normalize().or_else(|| {
        let probe = if w.x.abs() < 0.9 {
            Point3::new(1.0, 0.0, 0.0)
        } else {
            Point3::new(0.0, 1.0, 0.0)
        };
        (probe - w * probe.dot(w)).normalize()
    })?;
    let on_axis = |p: Point3| (p - origin).cross(w).length() <= 10.0 * snap;
    if !on_axis(pa) || !on_axis(pb) {
        return None;
    }
    let meridian = |s: &Surface| -> Option<Meridian> {
        Some(match s {
            Surface::Cylinder(c) => Meridian::Line {
                alpha: 0.0,
                beta: c.radius,
            },
            Surface::Cone(c) => {
                let k = c.half_angle.tan() * c.axis.dot(w).signum();
                let za = (c.apex - origin).dot(w);
                Meridian::Line {
                    alpha: k,
                    beta: -k * za,
                }
            }
            Surface::Sphere(sp) => Meridian::Circle {
                cr: 0.0,
                cz: (sp.center - origin).dot(w),
                rho: sp.radius,
            },
            Surface::Torus(t) => Meridian::Circle {
                cr: t.major_radius,
                cz: (t.center - origin).dot(w),
                rho: t.minor_radius,
            },
            _ => return None,
        })
    };
    let (ma, mb) = (meridian(a)?, meridian(b)?);
    let scale = [a, b]
        .iter()
        .map(|s| match s {
            Surface::Cylinder(c) => c.radius,
            Surface::Sphere(sp) => sp.radius,
            Surface::Torus(t) => t.major_radius + t.minor_radius,
            _ => 0.0,
        })
        .fold(snap * 1e3, f64::max);
    let eps = 1e-9 * scale;
    let line_circle = |alpha: f64, beta: f64, cr: f64, cz: f64, rho: f64| -> Vec<(f64, f64)> {
        let q = beta - cr;
        let roots = crate::geom::roots_quadratic(
            alpha * alpha + 1.0,
            2.0 * (alpha * q - cz),
            q * q + cz * cz - rho * rho,
        );
        roots.into_iter().map(|z| (alpha * z + beta, z)).collect()
    };
    let points: Vec<(f64, f64)> = match (&ma, &mb) {
        (
            Meridian::Line {
                alpha: a1,
                beta: b1,
            },
            Meridian::Line {
                alpha: a2,
                beta: b2,
            },
        ) => {
            if (a1 - a2).abs() <= 1e-12 {
                Vec::new()
            } else {
                let z = (b2 - b1) / (a1 - a2);
                vec![(a1 * z + b1, z)]
            }
        }
        (Meridian::Line { alpha, beta }, Meridian::Circle { cr, cz, rho })
        | (Meridian::Circle { cr, cz, rho }, Meridian::Line { alpha, beta }) => {
            line_circle(*alpha, *beta, *cr, *cz, *rho)
        }
        (
            Meridian::Circle {
                cr: r1,
                cz: z1,
                rho: p1,
            },
            Meridian::Circle {
                cr: r2,
                cz: z2,
                rho: p2,
            },
        ) => {
            let (dr, dz) = (r2 - r1, z2 - z1);
            let d = dr.hypot(dz);
            if d <= eps {
                Vec::new()
            } else {
                let x = (d * d + p1 * p1 - p2 * p2) / (2.0 * d);
                let h2 = p1 * p1 - x * x;
                if h2 <= (1e-9 * p1.max(*p2)).powi(2) {
                    Vec::new()
                } else {
                    let h = h2.sqrt();
                    let (ex, ez) = (dr / d, dz / d);
                    vec![
                        (r1 + x * ex - h * ez, z1 + x * ez + h * ex),
                        (r1 + x * ex + h * ez, z1 + x * ez - h * ex),
                    ]
                }
            }
        }
    };
    Some(
        points
            .into_iter()
            .filter(|&(r, _)| r > eps)
            .map(|(r, z)| Ellipse3 {
                center: origin + w * z,
                normal: w,
                ref_dir,
                a: r,
                b: r,
            })
            .collect(),
    )
}

/// A face's box for pair culling. A face's box comes from its loops, which bounds a
/// torus face only where its boundary reaches its bulge: a half torus whose corner
/// circles have radius 0.3 reaches 0.5 from its axis between them, and a plane there
/// was culled (gap 2). A torus face's box also holds a sample grid of its uv
/// rectangle, padded by the grid's largest spacing.
fn cull_bbox(ctx: &Context, f: FaceId) -> crate::linalg::Aabb {
    let mut bx = ctx.face_bbox(f);
    let surface = *ctx.surface(ctx.face(f).surface);
    if matches!(surface, Surface::Plane(_)) {
        return bx;
    }
    // the boxes of curved edges are those of sample points
    bx = bx.expand(BOX_SAG_REL * bx.diagonal());
    if let Surface::Sphere(s) = surface {
        // a patch of a tilted ball bulges out of the box of its edges: take the whole ball's
        let r = Point3::new(s.radius, s.radius, s.radius);
        return Aabb::from_points(&[s.center - r, s.center + r]);
    }
    if !matches!(surface, Surface::Torus(_) | Surface::Nurbs(_)) {
        return bx;
    }
    let (u0, u1, v0, v1) = face_uv_range(ctx, f);
    if !(u0.is_finite() && u1.is_finite() && v0.is_finite() && v1.is_finite()) {
        return bx;
    }
    const N: usize = 32;
    let at = |i: usize, j: usize| {
        surface.eval(
            u0 + (u1 - u0) * i as f64 / N as f64,
            v0 + (v1 - v0) * j as f64 / N as f64,
        )
    };
    let mut grid = crate::linalg::Aabb::empty();
    let mut spacing = 0.0_f64;
    for i in 0..=N {
        for j in 0..=N {
            let p = at(i, j);
            if i > 0 {
                spacing = spacing.max(p.distance(at(i - 1, j)));
            }
            if j > 0 {
                spacing = spacing.max(p.distance(at(i, j - 1)));
            }
            grid.grow(p);
        }
    }
    bx = bx.union(&grid.expand(spacing));
    bx
}

/// The circles in which a plane cuts a ring torus: a plane perpendicular to the axis
/// gives up to two concentric circles, a plane containing the axis two circles of the
/// minor radius, a plane that misses the torus none. `None` for every other plane (a
/// spiric or Villarceau section: not a circle, traced numerically).
fn plane_torus_circles(plane: &Plane, t: &crate::geom::Torus) -> Option<Vec<Ellipse3>> {
    let n = plane.normal();
    let (big, small) = (t.major_radius, t.minor_radius);
    let offset = (plane.p0 - t.center).dot(n);
    // The largest value of n . (P - centre) over the torus is R |n_perp| + r.
    let n_axial = n.dot(t.axis);
    let n_perp = (n - t.axis * n_axial).length();
    if offset.abs() > (big * n_perp + small) * (1.0 + 1e-9) {
        return Some(Vec::new());
    }
    if n.cross(t.axis).length() <= 1e-10 {
        let h = (plane.p0 - t.center).dot(t.axis);
        if h.abs() >= small * (1.0 - 1e-12) {
            // misses it, or touches along one circle (no transversal section)
            return Some(Vec::new());
        }
        let s = (small * small - h * h).sqrt();
        let center = t.center + t.axis * h;
        return Some(
            [big - s, big + s]
                .into_iter()
                .map(|radius| Ellipse3 {
                    center,
                    normal: t.axis,
                    ref_dir: t.ref_dir,
                    a: radius,
                    b: radius,
                })
                .collect(),
        );
    }
    if n_axial.abs() <= 1e-10 && offset.abs() <= 1e-9 * (big + small) {
        let e = t.axis.cross(n).normalize().unwrap_or(t.ref_dir);
        return Some(
            [big, -big]
                .into_iter()
                .map(|d| Ellipse3 {
                    center: t.center + e * d,
                    normal: n,
                    ref_dir: t.axis,
                    a: small,
                    b: small,
                })
                .collect(),
        );
    }
    None
}

fn plane_sphere_ellipse(plane: &Plane, sphere: &crate::geom::Sphere) -> Option<Ellipse3> {
    let n = plane.normal();
    let d = n.dot(plane.p0);
    let signed = d - n.dot(sphere.center);
    if signed.abs() >= sphere.radius - 1e-12 * sphere.radius.max(crate::tolerance::MIN_SCALE) {
        return None;
    }
    let radius = (sphere.radius * sphere.radius - signed * signed)
        .max(0.0)
        .sqrt();
    let center = sphere.center + n * signed;
    let ref_dir = section_dir(n, sphere.axis, sphere.ref_dir)?;
    Some(Ellipse3 {
        center,
        normal: n,
        ref_dir,
        a: radius,
        b: radius,
    })
}

/// The section of an ellipsoid by a plane: an exact ellipse, or `None` when the plane
/// misses it or touches it at a point. In the source sphere's frame the plane is
/// `m . q = h` (`m = L^T n`), its section the circle of radius `rho = sqrt(1 - delta^2)`
/// about `delta m/|m|`; mapped by `L`, two perpendicular radii of that circle are
/// conjugate semi-diameters of the ellipse, brought to its principal axes.
fn plane_ellipsoid_ellipse(plane: &Plane, e: &crate::nurbs::NurbsSurface) -> Option<Ellipse3> {
    let n = plane.normal();
    let m = Point3::new(n.dot(e.ax[0]), n.dot(e.ax[1]), n.dot(e.ax[2]));
    let mlen = m.length();
    if !(mlen > 0.0) {
        return None;
    }
    let mhat = m / mlen;
    let delta = n.dot(plane.p0 - e.center) / mlen;
    if delta.abs() >= 1.0 - 1e-12 {
        return None;
    }
    let rho = (1.0 - delta * delta).max(0.0).sqrt();
    // two perpendicular unit vectors in the circle's plane
    let seed = if mhat.x.abs() < 0.9 {
        Point3::new(1.0, 0.0, 0.0)
    } else {
        Point3::new(0.0, 1.0, 0.0)
    };
    let e1 = mhat.cross(seed).normalize()?;
    let e2 = mhat.cross(e1);
    let center = e.world(mhat * delta);
    let (a, b, _) =
        crate::geom::principal_axes3(e.world_vector(e1) * rho, e.world_vector(e2) * rho);
    let (la, lb) = (a.length(), b.length());
    let ref_dir = a.normalize()?;
    // the plane's own normal, so the curve lies in the plane exactly; `normal x ref` is
    // then `+-b`, the same point set
    let ref_dir = (ref_dir - n * ref_dir.dot(n)).normalize()?;
    Some(Ellipse3 {
        center: center - n * (center - plane.p0).dot(n),
        normal: n,
        ref_dir,
        a: la,
        b: lb,
    })
}

/// A plane against a NURBS surface (gap 4): the plane's face `fp`, the surface's `fn_`.
///
/// - An ellipsoid: the section is an exact ellipse.
/// - An elliptic cone: as for a circular cone (in the local frame, where the cone is
///   circular): a closed section is an exact ellipse, a plane through the apex cuts
///   generator lines, and a parabola or hyperbola is marched.
/// - An elliptic torus: a plane whose local image cuts the local torus in circles (one
///   across the axis, one through it) gives their images, exact ellipses; any other plane
///   is marched, as gap 2 marches a torus against a tilted plane.
#[allow(clippy::too_many_arguments)]
fn plane_nurbs_cuts(
    ctx: &mut Context,
    fp: FaceId,
    fn_: FaceId,
    plane: &Plane,
    e: &crate::nurbs::NurbsSurface,
    surf_p: &Surface,
    surf_n: &Surface,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    use crate::nurbs::NurbsSource;
    match e.source {
        NurbsSource::Sphere => {
            if let Some(ellipse) = plane_ellipsoid_ellipse(plane, e) {
                plane_ellipse_clipped_cuts(ctx, fp, fn_, &ellipse, snap, cuts)?;
            }
        }
        NurbsSource::Cone { .. } => {
            let Some(local) = local_plane(plane, e) else {
                return Ok(());
            };
            let cone = local_cone();
            if let Some(ellipse) =
                plane_cone_ellipse(&local, &cone).and_then(|el| ellipse_to_world(e, &el, plane))
            {
                plane_ellipse_clipped_cuts(ctx, fp, fn_, &ellipse, snap, cuts)?;
            } else if plane_elliptic_cone_apex_lines(ctx, fp, fn_, plane, e, snap, cuts)? {
                // handled as generator lines
            } else {
                numeric_ssi_cuts(ctx, fp, fn_, surf_p, surf_n, snap, cuts)?;
            }
        }
        NurbsSource::Torus { minor, v_mid } => {
            let circles = local_plane(plane, e)
                .and_then(|local| plane_torus_circles(&local, &local_torus(minor, v_mid)));
            match circles {
                Some(circles) => {
                    for c in circles {
                        if let Some(ellipse) = ellipse_to_world(e, &c, plane) {
                            plane_ellipse_clipped_cuts(ctx, fp, fn_, &ellipse, snap, cuts)?;
                        }
                    }
                }
                // marched; the torus face is sampled for seeds (it is bounded)
                None => numeric_ssi_cuts(ctx, fn_, fp, surf_n, surf_p, snap, cuts)?,
            }
        }
    }
    Ok(())
}

/// The local circular cone of an elliptic one: apex at the origin, axis `z`, half angle
/// `pi/4` (`crate::nurbs`).
fn local_cone() -> crate::geom::Cone {
    crate::geom::Cone {
        apex: Point3::ZERO,
        axis: Point3::new(0.0, 0.0, 1.0),
        ref_dir: Point3::new(1.0, 0.0, 0.0),
        half_angle: std::f64::consts::FRAC_PI_4,
    }
}

/// The local ring torus of an elliptic one: centre the origin, axis `z`, major radius 1.
fn local_torus(minor: f64, v_mid: f64) -> crate::geom::Torus {
    crate::geom::Torus {
        center: Point3::ZERO,
        axis: Point3::new(0.0, 0.0, 1.0),
        ref_dir: Point3::new(1.0, 0.0, 0.0),
        major_radius: 1.0,
        minor_radius: minor,
        v_mid,
    }
}

/// A plane's image in a NURBS surface's local frame (`L^-1 (p - centre)`), with an
/// orthonormal frame: the plane `n . p = n . p0` is `(L^T n) . q = n . (p0 - centre)`.
fn local_plane(plane: &Plane, e: &crate::nurbs::NurbsSurface) -> Option<Plane> {
    let n = plane.normal();
    let m = Point3::new(n.dot(e.ax[0]), n.dot(e.ax[1]), n.dot(e.ax[2]));
    let len = m.length();
    if !(len > 0.0) {
        return None;
    }
    let nn = m / len;
    let d = n.dot(plane.p0 - e.center) / len;
    let seed = if nn.x.abs() < 0.9 {
        Point3::new(1.0, 0.0, 0.0)
    } else {
        Point3::new(0.0, 1.0, 0.0)
    };
    let u = nn.cross(seed).normalize()?;
    let v = nn.cross(u);
    Some(Plane {
        p0: nn * d,
        u_dir: u,
        v_dir: v,
    })
}

/// The image of a local ellipse (or circle) under a NURBS surface's frame: an exact
/// ellipse with conjugate semi-diameters `L a ref`, `L b perp`, brought to its principal
/// axes. With `plane`, the curve is put in that world plane exactly (the plane the local
/// one is the image of); otherwise its own plane is the image of the local one's.
fn ellipse_to_world(
    e: &crate::nurbs::NurbsSurface,
    el: &Ellipse3,
    plane: &Plane,
) -> Option<Ellipse3> {
    let n = plane.normal();
    let world = affine_ellipse(e, el)?;
    let ref_dir = (world.ref_dir - n * world.ref_dir.dot(n)).normalize()?;
    Some(Ellipse3 {
        center: world.center - n * (world.center - plane.p0).dot(n),
        normal: n,
        ref_dir,
        a: world.a,
        b: world.b,
    })
}

/// The image of a local ellipse under a NURBS surface's frame, in its own plane.
fn affine_ellipse(e: &crate::nurbs::NurbsSurface, el: &Ellipse3) -> Option<Ellipse3> {
    let perp = el.normal.cross(el.ref_dir);
    let center = e.world(el.center);
    let (a, b, _) = crate::geom::principal_axes3(
        e.world_vector(el.ref_dir * el.a),
        e.world_vector(perp * el.b),
    );
    let normal = a.cross(b).normalize()?;
    Some(Ellipse3 {
        center,
        normal,
        ref_dir: a.normalize()?,
        a: a.length(),
        b: b.length(),
    })
}

/// A plane through an elliptic cone's apex cuts it in zero, one or two generator lines
/// (`plane_cone_apex_lines`, in the local frame where the cone is circular). Returns
/// `true` when the plane passes through the apex.
fn plane_elliptic_cone_apex_lines(
    ctx: &mut Context,
    fp: FaceId,
    fc: FaceId,
    plane: &Plane,
    e: &crate::nurbs::NurbsSurface,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<bool> {
    let n = plane.normal();
    let apex = e.center;
    let scene = ctx
        .face_bbox(fp)
        .union(&ctx.face_bbox(fc))
        .diagonal()
        .max(crate::tolerance::MIN_SCALE);
    if n.dot(apex - plane.p0).abs() > 1e-9 * scene {
        return Ok(false);
    }
    // the local generator w(u) = (cos u, sin u, 1); the local plane m . q = 0
    let m = Point3::new(n.dot(e.ax[0]), n.dot(e.ax[1]), n.dot(e.ax[2]));
    let amp = m.x.hypot(m.y);
    if amp <= 1e-14 * m.length() {
        return Ok(true);
    }
    let c = -m.z / amp;
    if c.abs() >= 1.0 - 1e-12 {
        // tangent plane (one line) or no real section: contact only
        return Ok(true);
    }
    let phi = m.y.atan2(m.x);
    let delta = c.acos();
    let tol = ctx.tolerance;
    let (u_lo, u_hi, _, _) = face_uv_range(ctx, fc);
    let tau = std::f64::consts::TAU;
    let slack = 1e-7;
    for u in [phi + delta, phi - delta] {
        let branch = (-2..=2)
            .map(|k| u + tau * k as f64)
            .find(|&v| v >= u_lo - slack && v <= u_hi + slack);
        let Some(u) = branch else { continue };
        let w = e.world_vector(Point3::new(u.cos(), u.sin(), 1.0));
        let Some(dir) = w.normalize() else {
            continue;
        };
        // v (the local z) grows by 1 / |w| per unit length along the generator
        let dv = 1.0 / w.length();
        let ivs = clip_line_to_faces(ctx, fp, fc, apex, dir, scene, &tol);
        for (ta, tb) in ivs {
            let ta = if ta <= 0.1 * scene { 0.0 } else { ta };
            let tb = tb.max(0.0);
            let p0 = apex + dir * ta;
            let p1 = apex + dir * tb;
            if p0.distance(p1) <= snap * 1e-3 {
                continue;
            }
            let uv = (Point2::new(u, ta * dv), Point2::new(u, tb * dv));
            add_cut_segment_uv(ctx, fp, fc, p0, p1, Some(uv), snap, &tol, cuts)?;
        }
    }
    Ok(true)
}

/// A unit direction in the plane of normal `n`, for the section of a surface of
/// revolution with `axis` and `ref_dir` (perpendicular unit vectors): `n x axis`,
/// or `n x ref_dir` when the plane is (nearly) perpendicular to the axis.
///
/// "Nearly" is a relative test on `|n x axis|` (the sine of the angle between the
/// normal and the axis), not a test for an exact zero: a plane perpendicular to an
/// axis gives an exact zero only in a frame aligned with both. In any other frame
/// (a rotated model) the cross product is rounding noise, and normalized it points
/// anywhere, out of the plane too, so the section drifts off the plane by its
/// radius times the noise's angle.
fn section_dir(n: Point3, axis: Point3, ref_dir: Point3) -> Option<Point3> {
    const MIN_SINE: f64 = 1e-3;
    let c = n.cross(axis);
    if c.length() >= MIN_SINE {
        c.normalize()
    } else {
        n.cross(ref_dir).normalize()
    }
}

fn plane_cone_ellipse(plane: &Plane, cone: &crate::geom::Cone) -> Option<Ellipse3> {
    let n = plane.normal();
    let k = cone.half_angle.tan();
    let fac = 1.0 + k * k;
    let e1 = section_dir(n, cone.axis, cone.ref_dir)?;
    let e2 = n.cross(e1);
    let x0 = plane.p0 - cone.apex;
    let a1 = e1.dot(cone.axis);
    let a2 = e2.dot(cone.axis);
    let xa = x0.dot(cone.axis);
    let m11 = 1.0 - fac * a1 * a1;
    let m12 = -fac * a1 * a2;
    let m22 = 1.0 - fac * a2 * a2;
    let b1 = x0.dot(e1) - fac * xa * a1;
    let b2 = x0.dot(e2) - fac * xa * a2;
    let c = x0.dot(x0) - fac * xa * xa;
    let det = m11 * m22 - m12 * m12;
    if det.abs() <= 1e-14 {
        return None;
    }
    let cu = -(m22 * b1 - m12 * b2) / det;
    let cv = -(-m12 * b1 + m11 * b2) / det;
    let k0 = c + b1 * cu + b2 * cv;
    if k0 >= -1e-12 {
        return None;
    }
    let tr = m11 + m22;
    // as in `plane_cylinder_ellipse`
    let disc = (0.5 * (m11 - m22)).hypot(m12);
    let lmax = tr / 2.0 + disc;
    let lmin = (tr / 2.0 - disc).max(0.0);
    if lmin <= 1e-14 {
        return None;
    }
    let a = (-k0 / lmin).sqrt();
    let b = (-k0 / lmax).sqrt();
    // The direction of the smaller eigenvalue, by its half angle, as in `plane_cylinder_ellipse`.
    let (vy, vx) = (0.5 * (-2.0 * m12).atan2(m22 - m11)).sin_cos();
    let ref_dir = (e1 * vx + e2 * vy).normalize()?;
    let center = cone.apex + x0 + e1 * cu + e2 * cv;
    // Reject the other nappe of the implicit double cone.
    for k in 0..=8 {
        let t = std::f64::consts::TAU * k as f64 / 8.0;
        let p = center + ref_dir * (a * t.cos()) + n.cross(ref_dir) * (b * t.sin());
        if (p - cone.apex).dot(cone.axis) <= 0.0 {
            return None;
        }
    }
    Some(Ellipse3 {
        center,
        normal: n,
        ref_dir,
        a,
        b,
    })
}

fn strict_inside_face(ctx: &Context, face: FaceId, uv: Point2) -> bool {
    matches!(
        crate::brep::point_in_face(ctx, face, uv, &ctx.tolerance),
        Containment::Inside
    )
}

fn find_numeric_seeds(
    ctx: &Context,
    fa: FaceId,
    fb: FaceId,
    surf_a: &Surface,
    surf_b: &Surface,
) -> Vec<(Point3, Point3)> {
    let (umin, umax, vmin, vmax) = face_uv_range(ctx, fa);
    if !umin.is_finite() || umax - umin <= 1e-12 || vmax - vmin <= 1e-12 {
        return Vec::new();
    }
    let n: usize = 24;
    // Sample positions are offset from the face's own rectangle, so the grid does
    // not line up with the natural round fractions of the domain: a section circle
    // at v = 60 degrees passed *exactly* through grid row 16 of 24 once, and the
    // "touching, skip" rule then dropped every sign change across it.
    let uv_at = |i: usize, j: usize| {
        Point2::new(
            umin + (umax - umin) * (i as f64 + 0.3141) / (n as f64 + 0.6283),
            vmin + (vmax - vmin) * (j as f64 + 0.2718) / (n as f64 + 0.5436),
        )
    };
    let mut grid: Vec<Vec<Option<(f64, Point3)>>> = vec![vec![None; n + 1]; n + 1];
    for j in 0..=n {
        for i in 0..=n {
            let uv = uv_at(i, j);
            if !strict_inside_face(ctx, fa, uv) {
                continue;
            }
            let p = surf_a.eval(uv.u, uv.v);
            if let Some(d) = crate::numeric::signed_distance(surf_b, p) {
                grid[j][i] = Some((d, p));
            }
        }
    }
    // Both are 3D distances (a signed distance and a seed spacing), so they come
    // from the face's 3D size. They used to come from the uv extents, where `u`
    // is an angle: 1e-6 * 2*pi exceeded a 1e-6-radius model and every seed after
    // the first was discarded as a duplicate.
    let length = ctx
        .face_bbox(fa)
        .union(&ctx.face_bbox(fb))
        .diagonal()
        .max(crate::tolerance::MIN_SCALE);
    let snap = 1e-9 * length;
    let mut out: Vec<(Point3, Point3)> = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            let Some((d0, _p0)) = grid[j][i] else {
                continue;
            };
            for &(di, dj) in &[(1usize, 0usize), (0usize, 1usize)] {
                if i + di > n || j + dj > n {
                    continue;
                }
                let Some((d1, _p1)) = grid[j + dj][i + di] else {
                    continue;
                };
                if d0.abs() <= snap || d1.abs() <= snap || (d0 > 0.0) == (d1 > 0.0) {
                    continue;
                }
                let uv0 = uv_at(i, j);
                let uv1 = uv_at(i + di, j + dj);
                let mut lo = 0.0;
                let mut hi = 1.0;
                let mut flo = d0;
                for _ in 0..60 {
                    let mid = 0.5 * (lo + hi);
                    let uv = uv0.lerp(uv1, mid);
                    let p = surf_a.eval(uv.u, uv.v);
                    let Some(d) = crate::numeric::signed_distance(surf_b, p) else {
                        continue;
                    };
                    if (d > 0.0) == (flo > 0.0) {
                        lo = mid;
                        flo = d;
                    } else {
                        hi = mid;
                    }
                }
                let uv = uv0.lerp(uv1, 0.5 * (lo + hi));
                let p = surf_a.eval(uv.u, uv.v);
                let Ok(seed) = crate::numeric::correct_point(*surf_a, *surf_b, p, &ctx.tolerance)
                else {
                    continue;
                };
                let Some(na) = crate::numeric::normal_at(surf_a, seed) else {
                    continue;
                };
                let Some(nb) = crate::numeric::normal_at(surf_b, seed) else {
                    continue;
                };
                let dir = na.cross(nb);
                if dir.length() <= ctx.tolerance.eps_rel {
                    continue;
                }
                let Some(uva) = surf_a.project_uv(seed) else {
                    continue;
                };
                let Some(uvb) = surf_b.project_uv(seed) else {
                    continue;
                };
                if !strict_inside_face(ctx, fa, uva) || !strict_inside_face(ctx, fb, uvb) {
                    continue;
                }
                let Some(dir) = dir.normalize() else {
                    continue;
                };
                if !out.iter().any(|(p, _)| p.distance(seed) <= 1e-6 * length) {
                    out.push((seed, dir));
                }
            }
        }
    }
    // Seeds at the face pair's boundary. An open piece of the section starts and ends
    // where it crosses a boundary edge of one face; a short piece in a corner of the
    // pair (between a cone's seam and a tube's cap) has no sign change on the grid
    // above, which spans the whole of `fa`, most of it outside `fb`. From each point
    // where a boundary edge of either face crosses the other surface, step a march
    // step along the section into the pair, and seed there.
    let step = 0.004 * length;
    let mut crossings: Vec<Point3> = boundary_crossings(ctx, fa, surf_b)
        .into_iter()
        .chain(boundary_crossings(ctx, fb, surf_a))
        .collect();
    // A boundary edge already split where it meets the other surface (a curved face's
    // edge against a plane) has its crossing at a vertex, where the signed distance is
    // exactly zero or a rounding either side of it: the sign-change scan finds it only
    // by luck. A piece of the section in a corner of the pair then lost its seed at one
    // scale and not another (gap 4 run 2, an elliptic torus cut by a tilted plane at
    // scale 10). Start from such vertices too; duplicates are dropped below.
    for (p, _) in vertices_on_surface(ctx, fa, surf_b, snap)
        .into_iter()
        .chain(vertices_on_surface(ctx, fb, surf_a, snap))
    {
        if !crossings.iter().any(|q| q.distance(p) <= snap) {
            crossings.push(p);
        }
    }
    for v in crossings {
        let (Some(na), Some(nb)) = (
            crate::numeric::normal_at(surf_a, v),
            crate::numeric::normal_at(surf_b, v),
        ) else {
            continue;
        };
        let Some(along) = na.cross(nb).normalize() else {
            continue;
        };
        for sign in [1.0, -1.0] {
            // A piece shorter than a step (a section that dips out of the pair and
            // back within 0.004 of the scene, on a wavy wall near a cap) is stepped
            // over: retry at a quarter and a sixteenth of the step (gap 1).
            let inside_seed = [1.0, 0.25, 0.0625].into_iter().find_map(|frac| {
                let q = v + along * (sign * step * frac);
                let seed =
                    crate::numeric::correct_point(*surf_a, *surf_b, q, &ctx.tolerance).ok()?;
                let uva = surf_a.project_uv(seed)?;
                let uvb = surf_b.project_uv(seed)?;
                (strict_inside_face(ctx, fa, uva) && strict_inside_face(ctx, fb, uvb))
                    .then_some(seed)
            });
            let Some(seed) = inside_seed else {
                continue;
            };
            let (Some(na), Some(nb)) = (
                crate::numeric::normal_at(surf_a, seed),
                crate::numeric::normal_at(surf_b, seed),
            ) else {
                continue;
            };
            let dir = na.cross(nb);
            if dir.length() <= ctx.tolerance.eps_rel {
                continue;
            }
            let Some(dir) = dir.normalize() else {
                continue;
            };
            if !out.iter().any(|(p, _)| p.distance(seed) <= 1e-6 * length) {
                out.push((seed, dir));
            }
        }
    }
    out
}

/// The points where the boundary edges of face `own` cross `other` (a surface of
/// the other operand), found from sign changes of the signed distance along each
/// edge, bisected. They bound every piece of the section of `own`'s surface with
/// `other` that lies in the face, so a piece shorter than a sampling step still has
/// its ends found. Edges of a curved face that cross a curved surface are not split
/// in the edge-face pass (only planes are), so these points are not vertices yet.
fn boundary_crossings(ctx: &Context, own: FaceId, other: &Surface) -> Vec<Point3> {
    boundary_crossings_on_edges(ctx, own, other)
        .into_iter()
        .map(|(p, _)| p)
        .collect()
}

/// The vertices of the face's boundary that lie on `other`, within `tol`, once for each edge that
/// ends there. An edge that was split where it meets the surface has its crossing at one.
fn vertices_on_surface(
    ctx: &Context,
    own: FaceId,
    other: &Surface,
    tol: f64,
) -> Vec<(Point3, EdgeId)> {
    face_boundary_edges(ctx, own)
        .into_iter()
        .flat_map(|eid| {
            let e = ctx.edge(eid);
            [e.v0, e.v1].map(|v| (ctx.vertex(v).point, eid))
        })
        .filter(|&(p, _)| signed_distance_to(other, p).is_some_and(|d| d.abs() <= tol))
        .collect()
}

/// `boundary_crossings`, each with the edge it lies on.
fn boundary_crossings_on_edges(
    ctx: &Context,
    own: FaceId,
    other: &Surface,
) -> Vec<(Point3, EdgeId)> {
    let face = ctx.face(own);
    let edges: Vec<EdgeId> = std::iter::once(face.outer)
        .chain(face.inners.iter().copied())
        .flat_map(|l| ctx.loop_(l).coedges.clone())
        .map(|c| ctx.coedge(c).edge)
        .collect();
    let mut out = Vec::new();
    for eid in edges {
        let e = ctx.edge(eid);
        let curve = ctx.curve3(e.curve);
        if matches!(curve, Curve3::Numeric(_)) {
            continue;
        }
        const M: usize = 64;
        let at = |k: f64| e.t0 + (e.t1 - e.t0) * k / M as f64;
        let dist = |t: f64| signed_distance_to(other, curve.eval(t));
        // A distance within rounding is zero, as in `edge_face_intersections`: an edge that
        // touches the surface to a high order (a ball's seam on a cylinder) has noise there,
        // and a change of its sign is no crossing.
        let band = 1e-14
            * (0..=4)
                .map(|k| curve.eval(at(k as f64 * M as f64 / 4.0)).length())
                .fold(curve.bbox().diagonal(), f64::max);
        let banded = |t: f64| dist(t).map(|d| if d.abs() <= band { 0.0 } else { d });
        let mut ts: Vec<f64> = (0..=M).map(|k| at(k as f64)).collect();
        // An edge that starts on the surface (a box's corner on a ball) can cross it again
        // before the first sample: step up to the end by halves.
        let halves = |from: f64, to: f64| {
            (1..=20)
                .map(|j| from + (to - from) * 0.5f64.powi(j))
                .collect::<Vec<f64>>()
        };
        if banded(ts[M]) == Some(0.0) {
            let near = halves(ts[M], ts[M - 1]);
            ts.splice(M..M, near);
        }
        if banded(ts[0]) == Some(0.0) {
            let near = halves(ts[0], ts[1]);
            ts.splice(1..1, near.into_iter().rev());
        }
        let vals: Vec<Option<f64>> = ts.iter().map(|&t| banded(t)).collect();
        // A sample exactly on the surface (round numbers put crossings there) is the crossing,
        // if the edge passes through and doesn't just touch.
        for k in 1..ts.len() - 1 {
            if vals[k] == Some(0.0)
                && let (Some(before), Some(after)) = (vals[k - 1], vals[k + 1])
                && before * after < 0.0
            {
                out.push((curve.eval(ts[k]), eid));
            }
        }
        for k in 0..ts.len() - 1 {
            let (Some(d0), Some(d1)) = (vals[k], vals[k + 1]) else {
                continue;
            };
            if d0 == 0.0 || d1 == 0.0 || (d0 > 0.0) == (d1 > 0.0) {
                continue;
            }
            let (mut lo, mut hi) = (ts[k], ts[k + 1]);
            for _ in 0..60 {
                let mid = 0.5 * (lo + hi);
                if dist(mid).is_some_and(|d| (d > 0.0) == (d0 > 0.0)) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            // A curved profile's distance jumps where the closest point passes the
            // end of the profile: a sign change there is not a crossing.
            let t = 0.5 * (lo + hi);
            let reach = 1e-9 * (1.0 + curve.eval(e.t0).distance(curve.eval(e.t1)));
            if dist(t).is_some_and(|d| d.abs() <= reach) {
                out.push((curve.eval(t), eid));
            }
        }
    }
    out
}

/// The signed distance from `p` to a surface, as `numeric::signed_distance`, and
/// for an extrusion of a curved profile the distance in the profile's plane to
/// the profile's closest point (signed by the profile's normal there, so it is
/// discontinuous where that point reaches an end of the profile).
fn signed_distance_to(surface: &Surface, p: Point3) -> Option<f64> {
    if let Surface::Extrusion(e) = surface
        && !matches!(e.profile, Profile2::Line(_))
    {
        let q = Point2::new((p - e.origin).dot(e.u_dir), (p - e.origin).dot(e.v_dir));
        let (s, _) = e.profile.closest_point(q);
        let tangent = e.profile.dt(s);
        let len = (tangent.u * tangent.u + tangent.v * tangent.v).sqrt();
        if len <= 0.0 {
            return None;
        }
        let normal = Point2::new(tangent.v / len, -tangent.u / len);
        return Some((q - e.profile.eval(s)).dot(normal));
    }
    crate::numeric::signed_distance(surface, p)
}

fn face_contains_3d(ctx: &Context, face: FaceId, surface: &Surface, p: Point3) -> bool {
    // A curved wall projects without clamping to its profile's range: a point
    // past the wall's end must read outside it, not on its end edge (gap 1).
    let uv = match surface {
        Surface::Extrusion(e) if !matches!(e.profile, Profile2::Line(_)) => {
            ProjectSurface::from_surface(surface).and_then(|s| s.project_uv(p))
        }
        _ => surface.project_uv(p),
    };
    let Some(uv) = uv else {
        return false;
    };
    matches!(
        crate::brep::point_in_face(ctx, face, uv, &ctx.tolerance),
        Containment::Inside | Containment::OnBoundary
    )
}

fn numeric_u_shift(ctx: &Context, face: FaceId) -> f64 {
    // Only angular `u` (cylinder, cone, sphere) is periodic. On a plane or an
    // extrusion `u` is a length (or a normalized parameter): shifting it by 2*pi
    // moves the pcurve 2*pi away from its 3D curve, and made models larger than
    // ~1.6 units fail ("pcurve is inconsistent", error exactly 6.283).
    if !matches!(
        ctx.surface(ctx.face(face).surface),
        Surface::Cylinder(_)
            | Surface::Cone(_)
            | Surface::Sphere(_)
            | Surface::Nurbs(_)
            | Surface::Torus(_)
    ) {
        return 0.0;
    }
    let (umin, _, _, _) = face_uv_range(ctx, face);
    if umin > std::f64::consts::FRAC_PI_2 {
        std::f64::consts::TAU
    } else {
        0.0
    }
}

fn add_numeric_closed_cut(
    ctx: &mut Context,
    fa: FaceId,
    fb: FaceId,
    curve: Arc<crate::numeric::NumericCurve>,
    surf_a: &Surface,
    surf_b: &Surface,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    let closed = curve.close_curve();
    let total = closed.domain().1;
    if total <= 1e-12 {
        return Ok(());
    }
    let half = 0.5 * total;
    let p0 = closed.eval(0.0);
    let ph = closed.eval(half);
    let va = snap_vertex(ctx, p0, snap);
    let vh = snap_vertex(ctx, ph, snap);
    if va == vh {
        // A closed curve within the vertex snap of one point: the surfaces touch
        // there (a plane tangent to a torus at a point of its equator, the edge
        // between its two faces, seeded from that edge: gap 2). Contact, not a cut.
        return Ok(());
    }
    let proj_a = ProjectSurface::from_surface(surf_a)
        .ok_or_else(|| JefScadError::Unsupported("boolean: numeric pcurve surface A".into()))?;
    let proj_b = ProjectSurface::from_surface(surf_b)
        .ok_or_else(|| JefScadError::Unsupported("boolean: numeric pcurve surface B".into()))?;
    let shift_a = numeric_u_shift(ctx, fa);
    let shift_b = numeric_u_shift(ctx, fb);
    for (a, b, v0, v1) in [(0.0, 0.5, va, vh), (0.5, 1.0, vh, va)] {
        let sub = Arc::new(closed.subcurve(a, b));
        let t1 = sub.domain().1;
        let class =
            classify_edge_between_faces(ctx, fa, fb, &Curve3::Numeric(sub.clone()), 0.0, t1);
        let c3 = ctx.add_curve3(Curve3::Numeric(sub.clone()));
        let edge = ctx.add_edge(c3, v0, v1, 0.0, t1, class);
        let pca = ctx.add_curve2(Curve2::Numeric(crate::geom::NumericPcurve2 {
            surface: proj_a,
            curve: sub.clone(),
            u_shift: shift_a,
        }));
        let pcb = ctx.add_curve2(Curve2::Numeric(crate::geom::NumericPcurve2 {
            surface: proj_b,
            curve: sub,
            u_shift: shift_b,
        }));
        cuts.push(CutSeg {
            edge,
            face_pcurves: vec![(fa, pca), (fb, pcb)],
        });
    }
    Ok(())
}

fn clip_numeric_to_pair(
    ctx: &Context,
    fa: FaceId,
    fb: FaceId,
    surf_a: &Surface,
    surf_b: &Surface,
    curve: &crate::numeric::NumericCurve,
    _step: f64,
) -> Vec<(crate::numeric::NumericCurve, bool)> {
    let closed = curve.close_curve();
    let total = closed.domain().1;
    if total <= 1e-12 {
        return Vec::new();
    }
    let inside = |t: f64| {
        let tt = if t >= total {
            t - total
        } else if t < 0.0 {
            t + total
        } else {
            t
        };
        let p = closed.eval(tt);
        face_contains_3d(ctx, fa, surf_a, p) && face_contains_3d(ctx, fb, surf_b, p)
    };
    let crossing = |t0: f64, t1: f64, in0: bool| {
        let mut lo = t0;
        let mut hi = t1;
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if inside(mid) == in0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi)
    };
    let nodes = &closed.nodes;
    let m = nodes.len() - 1;
    let flags: Vec<bool> = nodes[..m].iter().map(|n| inside(n.t)).collect();
    if flags.iter().all(|&b| b) {
        return vec![(closed, true)];
    }
    let Some(start) = flags.iter().position(|&b| !b) else {
        return Vec::new();
    };
    // Start the traversal at an outside node, so every inside run begins and
    // ends at a real boundary crossing and the parameter wrap is handled once.
    let mut seq: Vec<(f64, Point3)> = Vec::new();
    for i in start..=m {
        seq.push((nodes[i].t, nodes[i].point));
    }
    for i in 1..=start {
        seq.push((nodes[i].t + total, nodes[i].point));
    }
    let mut intervals: Vec<(f64, f64)> = Vec::new();
    let mut run_start: Option<f64> = None;
    for w in seq.windows(2) {
        let (t0, _) = w[0];
        let (t1, _) = w[1];
        let in0 = inside(t0);
        let in1 = inside(t1);
        match (in0, in1) {
            (true, true) => {
                if run_start.is_none() {
                    run_start = Some(t0);
                }
            }
            (true, false) => {
                let start = run_start.take().unwrap_or(t0);
                intervals.push((start, crossing(t0, t1, true)));
            }
            (false, true) => {
                run_start = Some(crossing(t0, t1, false));
            }
            (false, false) => {}
        }
    }
    let _ = run_start;
    let mut out = Vec::new();
    for (a, b) in intervals {
        if b - a <= 1e-9 {
            continue;
        }
        if a < total && b > total {
            for (lo, hi) in [(a, total), (0.0, b - total)] {
                if hi - lo > 1e-9 {
                    let sub = closed.subcurve(lo / total, hi / total);
                    if sub.domain().1 > 1e-12 {
                        out.push((sub, false));
                    }
                }
            }
        } else {
            let (lo, hi) = if a >= total {
                (a - total, b - total)
            } else {
                (a, b.min(total))
            };
            if hi - lo > 1e-9 {
                let sub = closed.subcurve(lo / total, hi / total);
                if sub.domain().1 > 1e-12 {
                    out.push((sub, false));
                }
            }
        }
    }
    out
}

fn numeric_ssi_cuts(
    ctx: &mut Context,
    fa: FaceId,
    fb: FaceId,
    surf_a: &Surface,
    surf_b: &Surface,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    let seeds = find_numeric_seeds(ctx, fa, fb, surf_a, surf_b);
    if std::env::var("JEF_DEBUG").is_ok() {
        eprintln!("NUMSSI {fa:?} {fb:?} seeds={}", seeds.len());
    }
    if seeds.is_empty() {
        return Ok(());
    }
    let scale = ctx
        .face_bbox(fa)
        .union(&ctx.face_bbox(fb))
        .diagonal()
        .max(crate::tolerance::MIN_SCALE);
    let step = 0.004 * scale;
    let mut covered: Vec<Point3> = Vec::new();
    // The traced curves as polylines: a seed on a curve already traced can lie
    // more than a step from its nodes, where the march took longer steps (gap 1:
    // a small closed loop of two near-tangent Bézier walls was traced twice).
    let mut traced: Vec<Vec<Point3>> = Vec::new();
    let mut segments: Vec<(crate::numeric::NumericCurve, bool)> = Vec::new();
    for (seed, dir) in seeds {
        if covered.iter().any(|p| p.distance(seed) <= step * 0.75)
            || on_traced(&traced, seed, step * 0.5)
        {
            continue;
        }
        let covered_by_edge = ctx.edges().any(|(id, e)| {
            if !matches!(ctx.curve3(e.curve), Curve3::Numeric(_)) {
                return false;
            }
            (face_has_edge(ctx, fa, id) || face_has_edge(ctx, fb, id))
                && ctx.curve3(e.curve).closest_point(seed).1 <= step * 0.5
        });
        if covered_by_edge {
            continue;
        }
        // The closed-curve path is exact and cheap when the SSI does not hit a
        // singular crossing or leave the face pair. Otherwise fall back to the
        // branch marcher, which handles open and singular-terminated arcs and starts
        // over from the seeds: at the first sign of one, as a march that met a cone's tip
        // goes round it to the step limit, and is slow to clip.
        let curve =
            match crate::numeric::march(*surf_a, *surf_b, seed, dir, step, 5000, &ctx.tolerance) {
                Ok(curve) if curve.closed => curve,
                _ => return numeric_branch_cuts(ctx, fa, fb, surf_a, surf_b, snap, cuts),
            };
        for n in &curve.nodes {
            covered.push(n.point);
        }
        let mut poly: Vec<Point3> = curve.nodes.iter().map(|n| n.point).collect();
        if curve.closed
            && let Some(&first) = poly.first()
        {
            poly.push(first);
        }
        traced.push(poly);
        let clipped = clip_numeric_to_pair(ctx, fa, fb, surf_a, surf_b, &curve, step);
        if clipped.iter().any(|(_, closed)| !closed) {
            return numeric_branch_cuts(ctx, fa, fb, surf_a, surf_b, snap, cuts);
        }
        segments.extend(clipped);
    }
    if !segments.is_empty() {
        for (curve, _closed) in segments {
            add_numeric_closed_cut(ctx, fa, fb, Arc::new(curve), surf_a, surf_b, snap, cuts)?;
        }
        return Ok(());
    }
    numeric_branch_cuts(ctx, fa, fb, surf_a, surf_b, snap, cuts)
}

/// Whether a point is within `tol` of one of the polylines.
fn on_traced(traced: &[Vec<Point3>], q: Point3, tol: f64) -> bool {
    traced.iter().any(|poly| {
        poly.windows(2).any(|w| {
            let d = w[1] - w[0];
            let len2 = d.dot(d);
            let t = if len2 > 0.0 {
                ((q - w[0]).dot(d) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (w[0] + d * t).distance(q) <= tol
        })
    })
}

fn numeric_branch_cuts(
    ctx: &mut Context,
    fa: FaceId,
    fb: FaceId,
    surf_a: &Surface,
    surf_b: &Surface,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    use crate::numeric::{BranchTrace, MarchStop, NumericCurve, NumericNode};

    let seeds = find_numeric_seeds(ctx, fa, fb, surf_a, surf_b);
    if seeds.is_empty() {
        return Ok(());
    }
    // The section lies in both faces, so its size is that of the box they share,
    // not of the larger face: a sphere against a cylinder 100 long had every seed
    // "covered" (within 0.03 of a 100-unit scale) by the first branch, and its
    // second loop was never traced.
    let (box_a, box_b) = (ctx.face_bbox(fa), ctx.face_bbox(fb));
    let shared = box_a.intersection(&box_b).diagonal();
    let scale = if shared > 0.0 {
        shared
    } else {
        box_a.union(&box_b).diagonal()
    }
    .max(crate::tolerance::MIN_SCALE);
    let step = 0.004 * scale;
    let covered_tol = 0.03 * scale;
    let cluster_tol = 0.03 * scale;
    let mut covered: Vec<Point3> = Vec::new();
    // the branches as polylines, as in `numeric_ssi_cuts`: where the pair shares little, the
    // march's steps are longer than `covered_tol`
    let mut traced: Vec<Vec<Point3>> = Vec::new();
    let mut open: Vec<NumericBranchSegment> = Vec::new();
    let mut closed: Vec<NumericCurve> = Vec::new();
    // A branch ends where bisection on face containment puts it, and a flat face
    // with a Bézier outline is tested as a polygon: a section crossing that outline
    // at a shallow angle ended 1e-3 from it (gap 1, a cylinder against a wavy cap).
    // The points where boundary edges cross the other surface are exact: an end
    // within a march step of one moves there, however near it is: an analytic section that ends
    // at the same point has it exactly, and an edge's ends have to match its vertices to 1e-9.
    // Only a crossing on the boundary edge the end stopped at counts: the edge
    // nearest the end, within 2e-3 of the scale or a chord's sag of a Bézier edge,
    // as in `refine_curve_to_boundary`.
    let crossings: Vec<(Point3, EdgeId)> = boundary_crossings_on_edges(ctx, fa, surf_b)
        .into_iter()
        .chain(boundary_crossings_on_edges(ctx, fb, surf_a))
        .chain(vertices_on_surface(ctx, fa, surf_b, 1e-9 * scale))
        .chain(vertices_on_surface(ctx, fb, surf_a, 1e-9 * scale))
        .collect();
    let boundary_edges: Vec<EdgeId> = [fa, fb]
        .into_iter()
        .flat_map(|f| {
            let face = ctx.face(f);
            std::iter::once(face.outer)
                .chain(face.inners.iter().copied())
                .flat_map(|l| ctx.loop_(l).coedges.clone())
                .map(|c| ctx.coedge(c).edge)
                .collect::<Vec<_>>()
        })
        .filter(|&e| !matches!(ctx.curve3(ctx.edge(e).curve), Curve3::Numeric(_)))
        .collect();
    let snap_end = |p: Point3| {
        let Some((near, dist)) = boundary_edges
            .iter()
            .map(|&e| (e, ctx.curve3(ctx.edge(e).curve).closest_point(p).1))
            .min_by(|a, b| a.1.total_cmp(&b.1))
        else {
            return p;
        };
        let curve = ctx.curve3(ctx.edge(near).curve);
        let reach = match curve {
            Curve3::Quad(_) | Curve3::Cubic(_) => {
                (2e-3 * scale).max(1e-2 * curve.bbox().diagonal())
            }
            _ => 2e-3 * scale,
        };
        if dist > reach {
            return p;
        }
        crossings
            .iter()
            .filter(|(c, eid)| *eid == near && c.distance(p) <= step)
            .map(|(c, _)| (c.distance(p), *c))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(p, |(_, c)| c)
    };

    for (seed, dir) in seeds {
        if covered.iter().any(|p| p.distance(seed) <= covered_tol)
            || on_traced(&traced, seed, step * 0.5)
        {
            continue;
        }
        let covered_by_edge = ctx.edges().any(|(id, e)| {
            if !matches!(ctx.curve3(e.curve), Curve3::Numeric(_)) {
                return false;
            }
            (face_has_edge(ctx, fa, id) || face_has_edge(ctx, fb, id))
                && ctx.curve3(e.curve).closest_point(seed).1 <= step * 0.5
        });
        if covered_by_edge {
            continue;
        }

        let inside_a = |p: Point3| face_contains_3d(ctx, fa, surf_a, p);
        let inside_b = |p: Point3| face_contains_3d(ctx, fb, surf_b, p);
        let mut back: Option<BranchTrace> = None;
        let mut fwd: Option<BranchTrace> = None;
        let mut closed_trace: Option<BranchTrace> = None;
        for (k, d) in [dir, -dir].into_iter().enumerate() {
            let trace = crate::numeric::march_branch(
                *surf_a,
                *surf_b,
                seed,
                d,
                step,
                5000,
                &ctx.tolerance,
                inside_a,
                inside_b,
            );
            if std::env::var("JEF_DEBUG").is_ok() {
                match &trace {
                    Ok(t) => eprintln!(
                        "BRANCH k={k} stop={:?} nodes={} first={:?} last={:?} seed={:?}",
                        t.stop,
                        t.curve.nodes.len(),
                        t.curve.nodes.first().map(|n| n.point),
                        t.curve.nodes.last().map(|n| n.point),
                        seed
                    ),
                    Err(e) => eprintln!("BRANCH k={k} err={e}"),
                }
            }
            let Ok(trace) = trace else {
                continue;
            };
            if trace.stop == MarchStop::Closed {
                closed_trace = Some(trace);
                break;
            }
            if k == 0 {
                back = Some(trace);
            } else {
                fwd = Some(trace);
            }
        }
        if let Some(trace) = closed_trace {
            let curve = trace.curve.close_curve();
            for n in &curve.nodes {
                covered.push(n.point);
            }
            closed.push(curve);
            continue;
        }
        let (Some(back), Some(fwd)) = (back, fwd) else {
            continue;
        };

        // `back` was marched along -dir, so reverse it to make both halves run
        // from the far end through the seed to the other far end.
        let mut nodes = back.curve.reversed().nodes;
        let shift = nodes.last().map(|n| n.t).unwrap_or(0.0);
        for n in fwd.curve.nodes.iter().skip(1) {
            nodes.push(NumericNode {
                t: shift + n.t,
                point: n.point,
            });
        }
        if nodes.len() >= 2 {
            let mut moved = false;
            for at_start in [true, false] {
                let stop = if at_start { back.stop } else { fwd.stop };
                if stop != MarchStop::Boundary {
                    continue;
                }
                if at_start {
                    nodes.reverse();
                }
                let last = nodes.len() - 1;
                let end = snap_end(nodes[last].point);
                if end != nodes[last].point {
                    moved = true;
                    nodes[last].point = end;
                    // A node the end moved past would turn the curve back on itself.
                    while nodes.len() > 2 {
                        let n = nodes.len();
                        let along = nodes[n - 2].point - nodes[n - 3].point;
                        if along.dot(end - nodes[n - 2].point) > 0.0 {
                            break;
                        }
                        nodes.remove(n - 2);
                    }
                }
                if at_start {
                    nodes.reverse();
                }
            }
            if moved {
                // `t` is the chord length along the nodes.
                let mut t = nodes[0].t;
                for i in 1..nodes.len() {
                    t += nodes[i].point.distance(nodes[i - 1].point);
                    nodes[i].t = t;
                }
            }
        }
        let curve = NumericCurve {
            surface_a: fwd.curve.surface_a,
            surface_b: fwd.curve.surface_b,
            seed: nodes.first().map(|n| n.point).unwrap_or(seed),
            closed: false,
            nodes,
        };
        let Some(start_point) = curve.nodes.first().map(|n| n.point) else {
            continue;
        };
        let Some(end_point) = curve.nodes.last().map(|n| n.point) else {
            continue;
        };
        let segment = NumericBranchSegment {
            curve,
            start_kind: match back.stop {
                MarchStop::Singular => NumericEndKind::Singular,
                _ => NumericEndKind::Boundary,
            },
            end_kind: match fwd.stop {
                MarchStop::Singular => NumericEndKind::Singular,
                _ => NumericEndKind::Boundary,
            },
            start_tangent: back.tangent,
            end_tangent: fwd.tangent,
            start_point,
            end_point,
        };
        for n in &segment.curve.nodes {
            covered.push(n.point);
        }
        traced.push(segment.curve.nodes.iter().map(|n| n.point).collect());
        open.push(segment);
    }

    // Multiple branches meet at a singular crossing. Their terminal points are
    // each close to the crossing but not identical; take the least-squares
    // intersection of the terminal tangent lines as one canonical point.
    let mut singular_ends: Vec<(usize, bool, Point3, Point3)> = Vec::new();
    for (i, s) in open.iter().enumerate() {
        if s.start_kind == NumericEndKind::Singular {
            singular_ends.push((i, true, s.start_point, s.start_tangent));
        }
        if s.end_kind == NumericEndKind::Singular {
            singular_ends.push((i, false, s.end_point, s.end_tangent));
        }
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for i in 0..singular_ends.len() {
        let mut found = None;
        for (g, group) in groups.iter().enumerate() {
            if group
                .iter()
                .any(|&j| singular_ends[j].2.distance(singular_ends[i].2) <= cluster_tol)
            {
                found = Some(g);
                break;
            }
        }
        match found {
            Some(g) => groups[g].push(i),
            None => groups.push(vec![i]),
        }
    }
    for group in groups {
        let lines: Vec<(Point3, Point3)> = group
            .iter()
            .map(|&i| (singular_ends[i].2, singular_ends[i].3))
            .collect();
        let Some(point) = line_intersection_ls(&lines) else {
            continue;
        };
        for &i in &group {
            let (seg, is_start, _, _) = singular_ends[i];
            if is_start {
                open[seg].start_point = point;
            } else {
                open[seg].end_point = point;
            }
        }
    }

    for curve in closed {
        add_numeric_closed_cut(ctx, fa, fb, Arc::new(curve), surf_a, surf_b, snap, cuts)?;
    }
    for mut segment in open {
        // A singular crossing is a degree-4 node. Give every cut that touches
        // one its singular endpoint as the edge start, so the DCEL orders all
        // four rays with the forward endpoint tangent.
        if segment.end_kind == NumericEndKind::Singular
            && segment.start_kind != NumericEndKind::Singular
        {
            segment.curve = segment.curve.reversed();
            std::mem::swap(&mut segment.start_point, &mut segment.end_point);
            std::mem::swap(&mut segment.start_kind, &mut segment.end_kind);
            std::mem::swap(&mut segment.start_tangent, &mut segment.end_tangent);
        }
        // A boundary end is where the section crosses a boundary edge of the pair. The
        // march finds it by point-in-face, which tests a curved boundary as a polygon,
        // so it can sit up to the polygon's sagitta off the true crossing, where another
        // cut's end lies exactly; the crossing itself is exact (`boundary_crossings`).
        // Only an end with no crossing near it is snapped to a vertex as before.
        let reach = 2e-3 * scale;
        let exact_end = |p: Point3| {
            crossings
                .iter()
                .map(|&(c, _)| (c.distance(p), c))
                .filter(|&(d, _)| d <= reach)
                .min_by(|x, y| x.0.total_cmp(&y.0))
                .map(|(_, c)| c)
        };
        if segment.start_kind == NumericEndKind::Boundary
            && let Some(c) = exact_end(segment.start_point)
        {
            segment.start_point = c;
        } else if segment.start_kind == NumericEndKind::Boundary {
            segment.start_point = snap_boundary_endpoint(
                ctx,
                surf_a,
                surf_b,
                segment.start_point,
                segment.start_tangent,
                0.01 * scale,
                1e-6 * scale,
            );
        }
        if segment.end_kind == NumericEndKind::Boundary
            && let Some(c) = exact_end(segment.end_point)
        {
            segment.end_point = c;
        } else if segment.end_kind == NumericEndKind::Boundary {
            segment.end_point = snap_boundary_endpoint(
                ctx,
                surf_a,
                surf_b,
                segment.end_point,
                segment.end_tangent,
                0.01 * scale,
                1e-6 * scale,
            );
        }
        if let Some(first) = segment.curve.nodes.first_mut() {
            first.point = segment.start_point;
        }
        if let Some(last) = segment.curve.nodes.last_mut() {
            last.point = segment.end_point;
        }
        segment.curve.seed = segment.start_point;
        add_numeric_open_cut(ctx, fa, fb, segment.curve, surf_a, surf_b, snap, cuts)?;
    }
    Ok(())
}

fn snap_boundary_endpoint(
    ctx: &Context,
    surf_a: &Surface,
    surf_b: &Surface,
    p: Point3,
    tangent: Point3,
    tol: f64,
    surface_tol: f64,
) -> Point3 {
    let dir = tangent.normalize();
    let mut best: Option<(f64, Point3)> = None;
    for (_, v) in ctx.vertices() {
        let d = v.point.distance(p);
        if d <= 1e-15 || d > tol {
            continue;
        }
        let (Some(da), Some(db)) = (
            crate::numeric::signed_distance(surf_a, v.point),
            crate::numeric::signed_distance(surf_b, v.point),
        ) else {
            continue;
        };
        if da.abs() > surface_tol || db.abs() > surface_tol {
            continue;
        }
        if let Some(dir) = dir {
            let along = (v.point - p).dot(dir);
            if along <= 0.0 || along < 0.9 * d {
                continue;
            }
        }
        if best.map(|(bd, _)| d < bd).unwrap_or(true) {
            best = Some((d, v.point));
        }
    }
    best.map(|(_, q)| q).unwrap_or(p)
}

fn line_intersection_ls(lines: &[(Point3, Point3)]) -> Option<Point3> {
    if lines.len() < 2 {
        return None;
    }
    let mut a = [[0.0_f64; 3]; 3];
    let mut b = [0.0_f64; 3];
    let mut used = 0usize;
    for &(q, d) in lines {
        let Some(d) = d.normalize() else {
            continue;
        };
        let qi = [q.x, q.y, q.z];
        let di = [d.x, d.y, d.z];
        let dq = d.dot(q);
        for i in 0..3 {
            for j in 0..3 {
                a[i][j] += if i == j { 1.0 } else { 0.0 } - di[i] * di[j];
            }
            b[i] += qi[i] - di[i] * dq;
        }
        used += 1;
    }
    if used < 2 {
        return None;
    }
    solve3x3(a, b).map(|x| Point3::new(x[0], x[1], x[2]))
}

fn solve3x3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<[f64; 3]> {
    for col in 0..3 {
        let mut pivot = col;
        for row in col + 1..3 {
            if a[row][col].abs() > a[pivot][col].abs() {
                pivot = row;
            }
        }
        if a[pivot][col].abs() <= 1e-14 {
            return None;
        }
        if pivot != col {
            a.swap(pivot, col);
            b.swap(pivot, col);
        }
        for row in col + 1..3 {
            let f = a[row][col] / a[col][col];
            for c in col..3 {
                a[row][c] -= f * a[col][c];
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = [0.0_f64; 3];
    for i in (0..3).rev() {
        let mut s = b[i];
        for j in i + 1..3 {
            s -= a[i][j] * x[j];
        }
        x[i] = s / a[i][i];
    }
    Some(x)
}

fn add_numeric_open_cut(
    ctx: &mut Context,
    fa: FaceId,
    fb: FaceId,
    mut curve: crate::numeric::NumericCurve,
    surf_a: &Surface,
    surf_b: &Surface,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    let (t0, t1) = curve.domain();
    if t1 - t0 <= 1e-12 || curve.nodes.len() < 2 {
        return Ok(());
    }
    // A numeric endpoint can sit a few ulps off a face boundary. Project it
    // onto the boundary edge first so the split vertex and the edge curve are
    // geometrically identical.
    let p0 = project_to_face_boundary(ctx, &[fa, fb], curve.eval(t0), snap);
    let p1 = project_to_face_boundary(ctx, &[fa, fb], curve.eval(t1), snap);
    let va = snap_vertex(ctx, p0, snap);
    let vb = snap_vertex(ctx, p1, snap);
    if va == vb {
        return Ok(());
    }
    // Snapping may have merged this terminal with another branch's terminal.
    // Make the curve endpoint exactly the shared vertex so the b-rep edge and
    // its vertices agree.
    let vp0 = ctx.vertex(va).point;
    let vp1 = ctx.vertex(vb).point;
    if let Some(first) = curve.nodes.first_mut() {
        first.point = vp0;
    }
    if let Some(last) = curve.nodes.last_mut() {
        last.point = vp1;
    }
    curve.seed = vp0;

    let proj_a = ProjectSurface::from_surface(surf_a)
        .ok_or_else(|| JefScadError::Unsupported("boolean: numeric pcurve surface A".into()))?;
    let proj_b = ProjectSurface::from_surface(surf_b)
        .ok_or_else(|| JefScadError::Unsupported("boolean: numeric pcurve surface B".into()))?;
    let shift_a = numeric_u_shift(ctx, fa);
    let shift_b = numeric_u_shift(ctx, fb);
    let arc = Arc::new(curve);

    let existing = ctx.edges().find_map(|(id, e)| {
        let same = (e.v0 == va && e.v1 == vb) || (e.v0 == vb && e.v1 == va);
        if !same {
            return None;
        }
        let c3 = ctx.curve3(e.curve);
        if !matches!(c3, Curve3::Numeric(_)) {
            return None;
        }
        let mid_old = c3.eval(0.5 * (e.t0 + e.t1));
        let mid_new = arc.eval(0.5 * (t0 + t1));
        (mid_old.distance(mid_new) <= snap * 10.0).then_some(id)
    });
    if let Some(edge) = existing {
        let mut face_pcurves = Vec::new();
        for (f, proj, shift) in [(fa, proj_a, shift_a), (fb, proj_b, shift_b)] {
            if !face_has_edge(ctx, f, edge) {
                let pc = ctx.add_curve2(Curve2::Numeric(crate::geom::NumericPcurve2 {
                    surface: proj,
                    curve: arc.clone(),
                    u_shift: shift,
                }));
                face_pcurves.push((f, pc));
            }
        }
        if !face_pcurves.is_empty() {
            cuts.push(CutSeg { edge, face_pcurves });
        }
        return Ok(());
    }

    let class = classify_edge_between_faces(ctx, fa, fb, &Curve3::Numeric(arc.clone()), 0.0, t1);
    let c3 = ctx.add_curve3(Curve3::Numeric(arc.clone()));
    let edge = ctx.add_edge(c3, va, vb, 0.0, t1, class);
    let pca = ctx.add_curve2(Curve2::Numeric(crate::geom::NumericPcurve2 {
        surface: proj_a,
        curve: arc.clone(),
        u_shift: shift_a,
    }));
    let pcb = ctx.add_curve2(Curve2::Numeric(crate::geom::NumericPcurve2 {
        surface: proj_b,
        curve: arc,
        u_shift: shift_b,
    }));
    cuts.push(CutSeg {
        edge,
        face_pcurves: vec![(fa, pca), (fb, pcb)],
    });
    Ok(())
}

pub(crate) fn project_to_face_boundary(
    ctx: &Context,
    faces: &[FaceId],
    p: Point3,
    snap: f64,
) -> Point3 {
    let mut best: Option<(f64, Point3)> = None;
    for &face in faces {
        for lid in std::iter::once(&ctx.face(face).outer).chain(ctx.face(face).inners.iter()) {
            for &cid in &ctx.loop_(*lid).coedges {
                let e = *ctx.edge(ctx.coedge(cid).edge);
                if e.v0 == e.v1 {
                    continue;
                }
                let curve = ctx.curve3(e.curve);
                // The distance to the *piece* of the curve this edge carries:
                // an edge split from a longer one shares its curve with its
                // neighbours, and the closest point of the whole curve may lie in
                // another piece.
                let (t, _) = curve.closest_point(p);
                let t = t.clamp(e.t0.min(e.t1), e.t0.max(e.t1));
                let q = curve.eval(t);
                let d = q.distance(p);
                if d <= snap && best.map(|(bd, _)| d < bd).unwrap_or(true) {
                    best = Some((d, q));
                }
            }
        }
    }
    best.map(|(_, q)| q).unwrap_or(p)
}

/// Splits each cut at the end vertices of other cuts that lie inside it, where the
/// two cuts share a face. The pieces keep the cut's curve, faces and pcurves (a
/// cut's pcurves are in the edge's own parameter).
fn split_cuts_at_cut_ends(ctx: &mut Context, cuts: &mut Vec<CutSeg>, snap: f64) {
    let ends: Vec<(VertexId, Vec<FaceId>)> = cuts
        .iter()
        .flat_map(|c| {
            let e = ctx.edge(c.edge);
            let faces: Vec<FaceId> = c.face_pcurves.iter().map(|(f, _)| *f).collect();
            [(e.v0, faces.clone()), (e.v1, faces)]
        })
        .collect();
    let mut i = 0;
    while i < cuts.len() {
        let eid = cuts[i].edge;
        let e = *ctx.edge(eid);
        if e.v0 == e.v1 {
            i += 1;
            continue;
        }
        let curve = ctx.curve3(e.curve).clone();
        let (lo, hi) = (e.t0.min(e.t1), e.t0.max(e.t1));
        let span = (hi - lo).max(1e-12);
        let mut hit: Option<(f64, VertexId)> = None;
        for (v, faces) in &ends {
            if *v == e.v0 || *v == e.v1 {
                continue;
            }
            if !faces
                .iter()
                .any(|f| cuts[i].face_pcurves.iter().any(|(g, _)| g == f))
            {
                continue;
            }
            let p = ctx.vertex(*v).point;
            let (t, _) = curve.closest_point(p);
            if t <= lo + 1e-6 * span || t >= hi - 1e-6 * span {
                continue;
            }
            if curve.eval(t).distance(p) <= snap {
                hit = Some((t, *v));
                break;
            }
        }
        let Some((t, v)) = hit else {
            i += 1;
            continue;
        };
        let first = ctx.add_edge(e.curve, e.v0, v, e.t0, t, e.class);
        let second = ctx.add_edge(e.curve, v, e.v1, t, e.t1, e.class);
        let face_pcurves = cuts[i].face_pcurves.clone();
        cuts[i].edge = first;
        cuts.push(CutSeg {
            edge: second,
            face_pcurves,
        });
        // `first` may hold another end vertex: look at it again.
    }
}

/// A straight cut that joins the two ends of an operand's straight edge is that edge: a piece of
/// a longer cut can run along it (a part whose lower edge rests on a floor, in line with the
/// front of a wall on that floor). With both in a face's arrangement, the face between them has
/// no area, and the regions on either side are traced as one.
fn use_operand_edges_for_cuts(
    ctx: &mut Context,
    a_faces: &[FaceId],
    b_faces: &[FaceId],
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    let ends = |ctx: &Context, id: EdgeId| {
        let e = ctx.edge(id);
        (e.v0 != e.v1 && matches!(ctx.curve3(e.curve), Curve3::Line(_)))
            .then(|| (e.v0.min(e.v1), e.v0.max(e.v1)))
    };
    let mut operand: BTreeMap<(VertexId, VertexId), EdgeId> = BTreeMap::new();
    let mut in_use: BTreeSet<EdgeId> = BTreeSet::new();
    for &f in a_faces.iter().chain(b_faces) {
        for id in face_boundary_edges(ctx, f) {
            in_use.insert(id);
            if let Some(key) = ends(ctx, id) {
                operand.entry(key).or_insert(id);
            }
        }
    }
    let mut out: Vec<CutSeg> = Vec::with_capacity(cuts.len());
    for cut in cuts.drain(..) {
        let twin = (!in_use.contains(&cut.edge))
            .then(|| ends(ctx, cut.edge).and_then(|key| operand.get(&key).copied()))
            .flatten();
        let Some(edge) = twin else {
            out.push(cut);
            continue;
        };
        let mut face_pcurves = Vec::new();
        for (f, _) in cut.face_pcurves {
            if !face_has_edge(ctx, f, edge) {
                face_pcurves.push((f, pcurve_for_edge_on_face(ctx, edge, f)?));
            }
        }
        if !face_pcurves.is_empty() {
            out.push(CutSeg { edge, face_pcurves });
        }
    }
    *cuts = out;
    Ok(())
}

/// A cut that runs along an operand's edge is that edge. If the edge has been split since (the
/// rim of a cylinder that just fits in a box, split where the walls touch), the cut becomes the
/// edge's pieces: otherwise the face it cuts keeps the whole edge and its neighbours the pieces.
fn follow_split_edges(
    ctx: &mut Context,
    a_faces: &[FaceId],
    b_faces: &[FaceId],
    cuts: &mut Vec<CutSeg>,
) {
    let mut in_use: BTreeSet<EdgeId> = BTreeSet::new();
    for &f in a_faces.iter().chain(b_faces) {
        in_use.extend(face_boundary_edges(ctx, f));
    }
    let mut out: Vec<CutSeg> = Vec::with_capacity(cuts.len());
    for cut in cuts.drain(..) {
        let e = *ctx.edge(cut.edge);
        let (lo, hi) = (e.t0.min(e.t1), e.t0.max(e.t1));
        let slack = 1e-9 * (hi - lo);
        let mut pieces: Vec<(f64, f64, EdgeId)> = Vec::new();
        if !in_use.contains(&cut.edge) {
            pieces.extend(in_use.iter().filter_map(|&id| {
                let x = ctx.edge(id);
                let (a, b) = (x.t0.min(x.t1), x.t0.max(x.t1));
                (x.curve == e.curve && a >= lo - slack && b <= hi + slack).then_some((a, b, id))
            }));
            pieces.sort_by(|x, y| x.0.total_cmp(&y.0));
        }
        // The pieces have to make up the whole edge: a piece that became another edge (a
        // straight one welded to its twin) isn't on this curve any more.
        let whole = pieces.len() > 1
            && (pieces[0].0 - lo).abs() <= slack
            && (pieces[pieces.len() - 1].1 - hi).abs() <= slack
            && pieces.windows(2).all(|w| (w[1].0 - w[0].1).abs() <= slack);
        if whole {
            out.extend(pieces.into_iter().map(|(_, _, edge)| CutSeg {
                edge,
                face_pcurves: cut.face_pcurves.clone(),
            }));
        } else {
            out.push(cut);
        }
    }
    *cuts = out;
}

fn split_face_boundary_at_many(
    ctx: &mut Context,
    face: FaceId,
    points: &[Point3],
    snap: f64,
    tol: &Tolerance,
) -> Result<Vec<VertexId>> {
    let mut splits: BTreeMap<EdgeId, Vec<f64>> = BTreeMap::new();
    for &p in points {
        let mut best: Option<(EdgeId, f64, f64)> = None;
        for lid in std::iter::once(&ctx.face(face).outer).chain(ctx.face(face).inners.iter()) {
            for &cid in &ctx.loop_(*lid).coedges {
                let edge = ctx.coedge(cid).edge;
                let e = *ctx.edge(edge);
                if e.v0 == e.v1 {
                    continue;
                }
                // Distance to the piece of the curve this edge carries (see
                // `project_to_face_boundary`).
                let curve = ctx.curve3(e.curve);
                let (t, _) = curve.closest_point(p);
                let t = t.clamp(e.t0.min(e.t1), e.t0.max(e.t1));
                let d = curve.eval(t).distance(p);
                if d <= snap && best.map(|(_, _, bd)| d < bd).unwrap_or(true) {
                    best = Some((edge, t, d));
                }
            }
        }
        if let Some((edge, t, _)) = best {
            let e = *ctx.edge(edge);
            let span = (e.t1 - e.t0).abs().max(1e-12);
            if (t - e.t0).abs() > 1e-9 * span && (t - e.t1).abs() > 1e-9 * span {
                splits.entry(edge).or_default().push(t);
            }
        }
    }
    if !splits.is_empty() {
        split_edges(ctx, &splits, snap, tol)?;
        ctx.rebuild_indices();
    }
    Ok(points.iter().map(|&p| snap_vertex(ctx, p, snap)).collect())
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
    add_cut_segment_uv(ctx, fa, fb, p0, p1, None, snap, tol, cuts)
}

/// `add_cut_segment` where the uv endpoints on face B may be given explicitly
/// (a generator line through a cone's apex: the apex has no unique `u`).
#[allow(clippy::too_many_arguments)]
fn add_cut_segment_uv(
    ctx: &mut Context,
    fa: FaceId,
    fb: FaceId,
    p0: Point3,
    p1: Point3,
    uv_b: Option<(Point2, Point2)>,
    snap: f64,
    tol: &Tolerance,
    cuts: &mut Vec<CutSeg>,
) -> Result<()> {
    // Clipping stops somewhere in the boundary's tolerance band. Where the other operand only
    // touches the boundary there is no vertex to snap to yet: end on the boundary itself.
    let [va, vb] = [p0, p1].map(|p| {
        let known = ctx.vertices().any(|(_, v)| v.point.distance(p) <= snap);
        let end = if known {
            p
        } else {
            project_to_face_boundary(ctx, &[fa, fb], p, snap)
        };
        snap_vertex(ctx, end, snap)
    });
    if va == vb {
        return Ok(());
    }
    let a3 = ctx.vertex(va).point;
    let b3 = ctx.vertex(vb).point;
    if a3.distance(b3) <= snap * 1e-3 {
        return Ok(());
    }

    // Reuse an existing edge with the same endpoints (flush/coincident case).
    // The edge must also *be* this straight segment: a circular rim arc can join
    // the same two vertices as the chord that cuts it off.
    let chord_mid = a3.lerp(b3, 0.5);
    let matches = |id: EdgeId| {
        let e = ctx.edge(id);
        let same = (e.v0 == va && e.v1 == vb) || (e.v0 == vb && e.v1 == va);
        if !same {
            return false;
        }
        let em = ctx.curve3(e.curve).eval(0.5 * (e.t0 + e.t1));
        em.distance(chord_mid) <= snap.max(1e-9 * a3.distance(b3))
    };
    // Several unused edges can join the same two vertices along the same segment (leftovers
    // of a builder, an axis edge made once per sweep step): prefer the one a face of either
    // operand actually uses, or the cut ends up on an edge no face has.
    let existing = ctx
        .edges()
        .map(|(id, _)| id)
        .filter(|&id| matches(id))
        .find(|&id| face_has_edge(ctx, fa, id) || face_has_edge(ctx, fb, id))
        .or_else(|| ctx.edges().map(|(id, _)| id).find(|&id| matches(id)));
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
    let (uva0, uva1) = project_ends(surf_a, a3, b3)
        .ok_or_else(|| JefScadError::Unsupported("boolean: cannot project onto face A".into()))?;
    let (uva0, uva1) = segment_uv_on_face(ctx, fa, uva0, uva1);
    let (uvb0, uvb1) = match uv_b {
        Some(pair) => pair,
        None => {
            let (uv0, uv1) = project_ends(surf_b, a3, b3).ok_or_else(|| {
                JefScadError::Unsupported("boolean: cannot project onto face B".into())
            })?;
            segment_uv_on_face(ctx, fb, uv0, uv1)
        }
    };
    let class = classify_edge_between_faces(ctx, fa, fb, &Curve3::line(a3, b3), 0.0, 1.0);
    let c3 = ctx.add_curve3(Curve3::line(a3, b3));
    let edge = ctx.add_edge(c3, va, vb, 0.0, 1.0, class);
    if std::env::var("JEF_DEBUG").is_ok() {
        eprintln!("NEWCUT edge {edge:?} {va:?}->{vb:?} faces {fa:?} {fb:?}");
    }
    let pca = ctx.add_curve2(Curve2::line(uva0, uva1));
    let pcb = ctx.add_curve2(Curve2::line(uvb0, uvb1));
    let _ = tol;
    cuts.push(CutSeg {
        edge,
        face_pcurves: vec![(fa, pca), (fb, pcb)],
    });
    Ok(())
}

/// The projections of a straight segment's two ends. A cone's apex has no angle of its own: a
/// segment on the cone that ends there is a piece of a generator and has its other end's.
fn project_ends(surface: &Surface, p0: Point3, p1: Point3) -> Option<(Point2, Point2)> {
    let at_apex = |p: Point3, other: Point3| {
        surface
            .cone_apex()
            .is_some_and(|apex| apex.distance(p) <= 1e-9 * p.distance(other))
    };
    if at_apex(p0, p1) {
        let uv1 = project_to_surface(surface, p1)?;
        return Some((Point2::new(uv1.u, 0.0), uv1));
    }
    if at_apex(p1, p0) {
        let uv0 = project_to_surface(surface, p0)?;
        return Some((uv0, Point2::new(uv0.u, 0.0)));
    }
    Some((
        project_to_surface(surface, p0)?,
        project_to_surface(surface, p1)?,
    ))
}

/// The turns to try for a projected `u`, which an angular surface gives in [0, 2 pi).
fn periodic_images(surface: &Surface) -> &'static [f64] {
    const TAU: f64 = std::f64::consts::TAU;
    if periodic_u(surface) {
        &[0.0, -TAU, TAU]
    } else {
        &[0.0]
    }
}

/// The ends of a straight cut on the face `f`, from their projections: on an angular surface,
/// where a point on the seam projects to either end of the turn, the images that lie on the
/// face, both on one branch.
fn segment_uv_on_face(ctx: &Context, f: FaceId, uv0: Point2, uv1: Point2) -> (Point2, Point2) {
    let surface = ctx.surface(ctx.face(f).surface);
    if !periodic_u(surface) {
        return (uv0, uv1);
    }
    let tau = std::f64::consts::TAU;
    // the same branch for both, then the branch of the face
    let uv1 = Point2::new(uv1.u + tau * ((uv0.u - uv1.u) / tau).round(), uv1.v);
    let mid = uv0.lerp(uv1, 0.5);
    let shift = periodic_images(surface).iter().copied().find(|&s| {
        crate::brep::point_in_face(ctx, f, Point2::new(mid.u + s, mid.v), &ctx.tolerance)
            != Containment::Outside
    });
    let s = shift.unwrap_or(0.0);
    (Point2::new(uv0.u + s, uv0.v), Point2::new(uv1.u + s, uv1.v))
}

fn snap_vertex(ctx: &mut Context, p: Point3, snap: f64) -> VertexId {
    crate::patch::snap_vertex(ctx, p, snap)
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
    let c = ctx.curve3(edge.curve).clone();
    // A straight edge may be a piece of a longer line (an edge split at a vertex): its
    // pcurve is the line's whole image, so that both are evaluated at the same parameter.
    let (p0, p1) = if matches!(c, Curve3::Line(_)) {
        let (d0, d1) = c.domain();
        (c.eval(d0), c.eval(d1))
    } else {
        (c.eval(edge.t0), c.eval(edge.t1))
    };
    let (uv0, uv1) = project_ends(&surface, p0, p1)
        .ok_or_else(|| JefScadError::Unsupported("boolean: cannot project onto face".into()))?;
    let (uv0, uv1) = segment_uv_on_face(ctx, f, uv0, uv1);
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
    color: Option<Color>,
    from_b: bool,
    outer_pts: Vec<Point2>,
    outer_hes: Vec<OutHalfEdge>,
    holes: Vec<(Vec<Point2>, Vec<OutHalfEdge>)>,
    hole_pts: Vec<Vec<Point2>>,
}

/// General face splitter: build a transient DCEL from the face boundary and
/// every cut edge on the face, enumerate the directed cycles, assign holes by
/// containment, and return one candidate per bounded region.
///
/// Preconditions (checked by the caller): every cut endpoint is already a
/// b-rep vertex, and every boundary edge is already split at those endpoints.
/// The DCEL itself is transient and may contain dangling half-edges.
/// True when `cut` is a straight edge lying along the straight boundary edges of
/// `face_id`: sample points along it (ends, quarter points, midpoint) each lie
/// on some straight boundary edge. The boundary may be split into several edges
/// at points where the cut is not, so each sample is matched independently.
fn cut_runs_along_boundary(ctx: &Context, face_id: FaceId, cut: EdgeId) -> bool {
    let line_chord = |e: &crate::brep::Edge| -> Option<(Point3, Point3)> {
        matches!(ctx.curve3(e.curve), Curve3::Line(_))
            .then(|| (ctx.vertex(e.v0).point, ctx.vertex(e.v1).point))
    };
    let Some((c0, c1)) = line_chord(ctx.edge(cut)) else {
        return false;
    };
    let eps = 1e-9
        * ctx
            .face_bbox(face_id)
            .diagonal()
            .max(crate::tolerance::MIN_SCALE);
    let face = ctx.face(face_id);
    let mut chords: Vec<(Point3, Point3)> = Vec::new();
    for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
        for &cid in &ctx.loop_(*lid).coedges {
            let be = ctx.coedge(cid).edge;
            if be != cut
                && let Some(chord) = line_chord(ctx.edge(be))
            {
                chords.push(chord);
            }
        }
    }
    let near_boundary = |p: Point3| {
        chords.iter().any(|&(b0, b1)| {
            let d = b1 - b0;
            let len2 = d.dot(d);
            len2 > 0.0 && {
                let t = ((p - b0).dot(d) / len2).clamp(0.0, 1.0);
                p.distance(b0 + d * t) <= eps
            }
        })
    };
    (0..=4).all(|k| near_boundary(c0 + (c1 - c0) * (k as f64 / 4.0)))
}

fn split_face_candidates(
    ctx: &Context,
    face_id: FaceId,
    cut_edges: &[(EdgeId, Curve2Id)],
    from_b: bool,
    tol: &Tolerance,
) -> Result<Vec<Candidate>> {
    use crate::dcel::Dcel;

    fn points_of(hes: &[OutHalfEdge]) -> Vec<Point2> {
        let mut pts: Vec<Point2> = Vec::new();
        // Duplicate-point distance: 1e-12 of the loop's extent per axis (uv is
        // anisotropic: each axis uses its own extent), so a few-1e-9 loop keeps its
        // corners and a loop 2e4 across still merges the two ends of a circle that
        // sin(pi) leaves 2e-12 apart.
        let (mut lo, mut hi) = (
            Point2::new(f64::INFINITY, f64::INFINITY),
            Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        );
        for h in hes {
            for p in &h.points {
                lo = Point2::new(lo.u.min(p.u), lo.v.min(p.v));
                hi = Point2::new(hi.u.max(p.u), hi.v.max(p.v));
            }
        }
        let axis = |lo: f64, hi: f64| 1e-12 * (hi - lo).max(crate::tolerance::MIN_SCALE);
        let (dup_u, dup_v) = (axis(lo.u, hi.u), axis(lo.v, hi.v));
        let is_dup =
            |a: Point2, b: Point2| (a.u - b.u).abs() <= dup_u && (a.v - b.v).abs() <= dup_v;
        for h in hes {
            for &p in &h.points {
                let keep = match pts.last() {
                    None => true,
                    Some(q) => !is_dup(*q, p),
                };
                if keep {
                    pts.push(p);
                }
            }
        }
        if pts.len() > 1 && is_dup(pts[0], *pts.last().unwrap()) {
            pts.pop();
        }
        pts
    }

    fn contiguous(hes: &[OutHalfEdge]) -> bool {
        if hes.is_empty() {
            return false;
        }
        (0..hes.len()).all(|i| hes[i].end == hes[(i + 1) % hes.len()].start)
    }

    let face = ctx.face(face_id).clone();
    let outer_sign = match face.sense {
        FaceSense::Aligned => 1.0,
        FaceSense::AntiAligned => -1.0,
    };

    // One pcurve per edge on this face. Boundary edges take precedence over
    // cut edges when the same edge is already part of the loop.
    let mut payloads: Vec<(EdgeId, Curve2Id)> = Vec::new();
    let mut seen: BTreeSet<usize> = BTreeSet::new();
    for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
        for &cid in &ctx.loop_(*lid).coedges {
            let c = *ctx.coedge(cid);
            let e = *ctx.edge(c.edge);
            // A pole edge is a constant self-loop; it carries no area and the
            // neighbouring meridian seams meet at the same pole vertex.
            if e.v0 == e.v1 {
                continue;
            }
            if seen.insert(c.edge.0) {
                payloads.push((c.edge, c.pcurve));
            }
        }
    }
    for &(edge, pc) in cut_edges {
        let e = *ctx.edge(edge);
        if e.v0 == e.v1 || seen.contains(&edge.0) {
            continue;
        }
        let curve2 = ctx.curve2(pc);
        for k in 0..=16 {
            let t = e.t0 + (e.t1 - e.t0) * k as f64 / 16.0;
            let uv = curve2.eval(t);
            // A cone's apex is a single point whose uv chart row is collapsed:
            // a cut ending there is on the face by construction.
            if ctx.surface(ctx.face(face_id).surface).cone_apex().is_some()
                && uv.v.abs() <= 1e-9 * ctx.face_bbox(face_id).diagonal()
            {
                continue;
            }
            if !matches!(
                crate::brep::point_in_face(ctx, face_id, uv, tol),
                Containment::Inside | Containment::OnBoundary
            ) {
                return topology(format!(
                    "boolean: cut pcurve leaves its face uv domain (cut {edge:?} on {face_id:?}, a {}, \
                     at uv ({:.6e}, {:.6e}), sample {k}/16, cut runs {} -> {})",
                    ctx.surface(ctx.face(face_id).surface).type_name(),
                    uv.u,
                    uv.v,
                    fmt_point(ctx.curve3(e.curve).eval(e.t0)),
                    fmt_point(ctx.curve3(e.curve).eval(e.t1))
                ));
            }
        }
        // A straight cut that runs along one of the face's own straight
        // boundary edges (a wall whose end sits within roundoff of the other
        // solid's face) adds no information; as a second, coincident half-edge
        // it makes the cycle enumeration traverse the boundary repeatedly and
        // the region unsampleable. Decided in 3D from the endpoints, because
        // the uv boundary test uses one isotropic tolerance for anisotropic uv.
        if cut_runs_along_boundary(ctx, face_id, edge) {
            if std::env::var("JEF_DEBUG").is_ok() {
                eprintln!("CUTSKIP {face_id:?} {edge:?} runs along boundary");
            }
            continue;
        }
        seen.insert(edge.0);
        payloads.push((edge, pc));
    }

    // A sphere's pole and a cone's apex are one vertex but a whole row of uv (and a boundary
    // corner of each u-half face at both of its ends). Nodes are per (vertex, uv) there: all the
    // edges that end there leave in the same uv direction, so one node could not order them.
    let is_sphere = matches!(ctx.surface(face.surface), Surface::Sphere(_))
        || matches!(ctx.surface(face.surface), Surface::Nurbs(n) if n.is_ellipsoid());
    let is_cone = ctx.surface(face.surface).cone_apex().is_some();
    let apex_eps = 1e-9 * ctx.face_bbox(face_id).diagonal();
    // which row a uv point is on: the sphere's south or north pole, or the cone's apex
    let pole_row = |uv: Point2| -> Option<f64> {
        if is_sphere && (uv.v.abs() - std::f64::consts::FRAC_PI_2).abs() <= 1e-9 {
            Some(uv.v.signum())
        } else if is_cone && uv.v.abs() <= apex_eps {
            Some(1.0)
        } else {
            None
        }
    };
    let pole_key = |uv: Point2| -> i64 {
        match pole_row(uv) {
            Some(_) => (uv.u * 1e6).round() as i64,
            None => 0,
        }
    };
    let mut dcel = Dcel::new();
    let mut node_of: BTreeMap<(VertexId, i64), crate::dcel::NodeId> = BTreeMap::new();
    let mut node_vertices: Vec<VertexId> = Vec::new();
    let mut pole_nodes: Vec<(f64, f64, crate::dcel::NodeId)> = Vec::new();
    for (idx, &(edge, pc)) in payloads.iter().enumerate() {
        let e = *ctx.edge(edge);
        let curve2 = ctx.curve2(pc);
        let (uv0, uv1) = (curve2.eval(e.t0), curve2.eval(e.t1));
        let mut node_for = |v: VertexId, uv: Point2| {
            let key = (v, pole_key(uv));
            *node_of.entry(key).or_insert_with(|| {
                let id = dcel.add_node(uv, ctx.vertex(v).point);
                node_vertices.push(v);
                if let Some(row) = pole_row(uv) {
                    pole_nodes.push((row, uv.u, id));
                }
                id
            })
        };
        let n0 = node_for(e.v0, uv0);
        let n1 = node_for(e.v1, uv1);
        // `Dcel` orders the rays leaving a node by these directions: `dir_a` leaves `a`
        // along the edge, `dir_b` leaves `b` back along it. An edge runs from `t0` to
        // `t1`, which may be a decreasing parameter, so the forward tangent is `dt` times
        // the sign of `t1 - t0`.
        let sgn = if e.t1 >= e.t0 { 1.0 } else { -1.0 };
        let dir_a = curve2
            .dt(e.t0)
            .normalize()
            .map(|d| Point2::new(sgn * d.u, sgn * d.v));
        let dir_b = curve2
            .dt(e.t1)
            .normalize()
            .map(|d| Point2::new(-sgn * d.u, -sgn * d.v));
        let de = dcel.add_edge_with_tangents(n0, n1, idx, dir_a, dir_b);
        // The bend at each end, from a point a small step along the edge: orders
        // edges that leave a node tangent to each other (§3.2, tangent sections).
        let bend = |dir: Option<Point2>, from: Point2, t: f64| {
            let (Some(d), c) = (dir, curve2.eval(t) - from) else {
                return 0.0;
            };
            let len2 = c.dot(c);
            if len2 > 0.0 { d.cross(c) / len2 } else { 0.0 }
        };
        let step = 1e-3 * (e.t1 - e.t0);
        dcel.set_bends(
            de,
            bend(dir_a, uv0, e.t0 + step),
            bend(dir_b, uv1, e.t1 - step),
        );
    }
    // The pole itself is not an edge of the face, but the arrangement needs the
    // segments of the pole row between its nodes to close the regions.
    let n_real = payloads.len();
    for sign in [-1.0, 1.0] {
        let mut row: Vec<(f64, crate::dcel::NodeId)> = pole_nodes
            .iter()
            .filter(|&&(row, _, _)| row == sign)
            .map(|&(_, u, id)| (u, id))
            .collect();
        row.sort_by(|a, b| a.0.total_cmp(&b.0));
        if std::env::var("JEF_DEBUG_DCEL").is_ok() {
            eprintln!(
                "  POLEROW {face_id:?} sign {sign} nodes {:?}",
                row.iter().map(|r| r.0).collect::<Vec<_>>()
            );
        }
        for (k, pair) in row.windows(2).enumerate() {
            if pair[1].0 - pair[0].0 <= 1e-9 {
                continue;
            }
            let forward = Some(Point2::new(1.0, 0.0));
            let backward = Some(Point2::new(-1.0, 0.0));
            dcel.add_edge_with_tangents(
                pair[0].1,
                pair[1].1,
                n_real + k + ((sign > 0.0) as usize) * 1000,
                forward,
                backward,
            );
        }
    }
    if std::env::var("JEF_DEBUG_DCEL").is_ok() {
        for (idx, &(edge, pc)) in payloads.iter().enumerate() {
            let e = *ctx.edge(edge);
            let c2 = ctx.curve2(pc);
            eprintln!(
                "  PAYLOAD {face_id:?} #{idx} edge {:?} v {:?}->{:?} t=[{:.4},{:.4}] uv {:?} -> {:?}",
                edge,
                e.v0,
                e.v1,
                e.t0,
                e.t1,
                c2.eval(e.t0),
                c2.eval(e.t1)
            );
        }
    }
    dcel.build();

    // Enumerate every directed cycle. Positive (`area * outer_sign > 0`) cycles
    // are bounded regions; negative ones are the reverse traversal of a loop
    // and may become holes of a containing positive cycle.
    let mut positives: Vec<(Vec<OutHalfEdge>, Vec<Point2>, f64)> = Vec::new();
    let mut negatives: Vec<(Vec<OutHalfEdge>, Vec<Point2>)> = Vec::new();
    for cycle in dcel.cycles() {
        let mut hes = Vec::with_capacity(cycle.half_edges.len());
        for &he in &cycle.half_edges {
            let h = *dcel.half_edge(he);
            let e = *dcel.edge(h.edge);
            if e.payload >= n_real {
                // a segment of the pole row: not an edge of the face
                continue;
            }
            let (edge, pc) = payloads[e.payload];
            let oe = *ctx.edge(edge);
            let origin = node_vertices[h.origin.0];
            let orientation = if oe.v0 == origin {
                Orientation::Forward
            } else {
                Orientation::Reverse
            };
            let (start, end) = match orientation {
                Orientation::Forward => (oe.v0, oe.v1),
                Orientation::Reverse => (oe.v1, oe.v0),
            };
            let curve2 = ctx.curve2(pc);
            let n = 16;
            let mut points = Vec::with_capacity(n + 1);
            for k in 0..=n {
                let f = k as f64 / n as f64;
                let t = match orientation {
                    Orientation::Forward => oe.t0 + (oe.t1 - oe.t0) * f,
                    Orientation::Reverse => oe.t1 + (oe.t0 - oe.t1) * f,
                };
                points.push(curve2.eval(t));
            }
            let angle = angle_of(&points);
            hes.push(OutHalfEdge {
                edge,
                pcurve: pc,
                orientation,
                start,
                end,
                points,
                angle,
            });
        }
        if !contiguous(&hes) {
            return topology("boolean: DCEL cycle emitted a non-contiguous loop");
        }
        // A cut that hangs in the face, joined to no other (a tool's edge that rests on the
        // face from inside): the walk goes along it and back, and encloses nothing. Its area
        // is rounding, which can be of a hole's sign. (A row of a pole is no edge, and a walk
        // along a seam, the row and the seam again does enclose the face.)
        if hes.len() == cycle.half_edges.len() {
            let mut open: BTreeSet<EdgeId> = BTreeSet::new();
            for h in &hes {
                if !open.remove(&h.edge) {
                    open.insert(h.edge);
                }
            }
            if open.is_empty() {
                continue;
            }
        }
        let mut pts = points_of(&hes);
        let mut area = polygon_area(&pts);
        // The arrangement walks bounded regions counter-clockwise in uv. An
        // `AntiAligned` face keeps its loops clockwise in uv, so its cycles are
        // reversed to that convention (`outer_sign` is the convention's sign).
        let bounded = area > 0.0;
        if outer_sign < 0.0 {
            hes = reverse_cycle(&hes);
            pts = points_of(&hes);
            area = polygon_area(&pts);
        }
        if std::env::var("JEF_DEBUG_DCEL").is_ok() {
            eprintln!(
                "  CYCLE {face_id:?} hes={} area={area:.6} edges={:?} npts={}",
                hes.len(),
                hes.iter()
                    .map(|h| (h.edge.0, h.orientation))
                    .collect::<Vec<_>>(),
                pts.len()
            );
        }
        if area.abs() <= uv_area_eps(&pts) {
            continue;
        }
        if bounded {
            positives.push((hes, pts, area));
        } else {
            negatives.push((hes, pts));
        }
    }

    if std::env::var("JEF_DEBUG").is_ok() {
        eprintln!(
            "  CYCLES {face_id:?} payloads={} positives={} negatives={} areas={:?}",
            payloads.len(),
            positives.len(),
            negatives.len(),
            positives.iter().map(|p| p.2).collect::<Vec<_>>()
        );
    }
    let mut out = Vec::new();
    for pi in 0..positives.len() {
        let (outer_hes, outer_pts, area) = positives[pi].clone();
        let mut holes = Vec::new();
        let mut hole_pts = Vec::new();
        for (neg_hes, neg_pts) in &negatives {
            let Some(probe) = neg_pts.first().copied() else {
                continue;
            };
            if std::env::var("JEF_DEBUG_DCEL").is_ok() {
                eprintln!(
                    "  HOLE? {face_id:?} probe {probe:?} vs outer#{pi} -> {:?} (outer npts {})",
                    pip2d::classify_sampled(probe, std::slice::from_ref(&outer_pts), tol),
                    outer_pts.len()
                );
            }
            if !matches!(
                pip2d::classify_sampled(probe, std::slice::from_ref(&outer_pts), tol),
                Ok(Containment::Inside)
            ) {
                continue;
            }
            // Only the smallest containing positive cycle claims the hole.
            let claimed = (0..positives.len()).any(|j| {
                j != pi
                    && positives[j].2.abs() < area.abs()
                    && matches!(
                        pip2d::classify_sampled(probe, std::slice::from_ref(&positives[j].1), tol),
                        Ok(Containment::Inside)
                    )
            });
            if !claimed {
                holes.push((neg_pts.clone(), neg_hes.clone()));
                hole_pts.push(neg_pts.clone());
            }
        }
        out.push(Candidate {
            parent: face_id,
            surface: face.surface,
            sense: face.sense,
            provenance: face.prov,
            color: face.color.clone(),
            from_b,
            outer_pts,
            outer_hes,
            holes,
            hole_pts,
        });
    }
    Ok(out)
}

/// The same closed cycle walked the other way round.
fn reverse_cycle(hes: &[OutHalfEdge]) -> Vec<OutHalfEdge> {
    hes.iter()
        .rev()
        .map(|h| {
            let mut points = h.points.clone();
            points.reverse();
            let angle = angle_of(&points);
            OutHalfEdge {
                edge: h.edge,
                pcurve: h.pcurve,
                orientation: match h.orientation {
                    Orientation::Forward => Orientation::Reverse,
                    Orientation::Reverse => Orientation::Forward,
                },
                start: h.end,
                end: h.start,
                points,
                angle,
            }
        })
        .collect()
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

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
struct UvSeg {
    a: Point2,
    b: Point2,
}

#[allow(dead_code)]
fn uv_intersection(a: UvSeg, b: UvSeg, tol: f64) -> Option<(f64, f64)> {
    let r = a.b - a.a;
    let s = b.b - b.a;
    let den = r.cross(s);
    if den.abs() <= tol {
        return None;
    }
    let q = b.a - a.a;
    let t = q.cross(s) / den;
    let u = q.cross(r) / den;
    if t > 0.0 && t < 1.0 && u > 0.0 && u < 1.0 {
        Some((t, u))
    } else {
        None
    }
}

/// Canonical 2D uv noding: split every segment at pairwise intersections and
/// return the shared crossing points plus the split segments.
#[allow(dead_code)]
fn node_uv_segments(segments: &[UvSeg], tol: f64) -> (Vec<UvSeg>, Vec<Point2>) {
    let mut crossings: Vec<Point2> = Vec::new();
    let mut cuts: Vec<Vec<f64>> = vec![Vec::new(); segments.len()];
    for i in 0..segments.len() {
        for j in (i + 1)..segments.len() {
            if let Some((t, u)) = uv_intersection(segments[i], segments[j], tol) {
                let p = segments[i].a + (segments[i].b - segments[i].a) * t;
                let cp = crossings
                    .iter()
                    .find(|q| q.distance(p) <= tol)
                    .copied()
                    .unwrap_or_else(|| {
                        crossings.push(p);
                        p
                    });
                cuts[i].push(t);
                cuts[j].push(u);
                let _ = cp;
            }
        }
    }
    let mut out = Vec::new();
    for (i, seg) in segments.iter().enumerate() {
        let mut ts = cuts[i].clone();
        ts.push(0.0);
        ts.push(1.0);
        ts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        ts.dedup_by(|a, b| (*a - *b).abs() <= 1e-12);
        for w in ts.windows(2) {
            let a = seg.a + (seg.b - seg.a) * w[0];
            let b = seg.a + (seg.b - seg.a) * w[1];
            if a.distance(b) > tol {
                out.push(UvSeg { a, b });
            }
        }
    }
    (out, crossings)
}

/// Emit the positive DCEL regions of one face as real b-rep faces.
///
/// `cut_edges` are edges already created for this face; the face boundary must
/// already contain the split vertices at every cut endpoint. The DCEL is
/// transient; every emitted loop is contiguity-checked before a Face is added.
#[allow(dead_code)] // used by the face-splitting gates and the numeric path
fn emit_face_pieces(
    ctx: &mut Context,
    face_id: FaceId,
    cut_edges: &[(EdgeId, Curve2Id)],
) -> Result<Vec<FaceId>> {
    let candidates = split_face_candidates(ctx, face_id, cut_edges, false, &ctx.tolerance)?;
    let mut faces = Vec::new();
    for c in candidates {
        let outer = emit_loop(ctx, &c.outer_hes, true);
        let inners = c
            .holes
            .iter()
            .map(|(_, hes)| emit_loop(ctx, hes, false))
            .collect();
        faces.push(ctx.add_face_with_color(
            c.surface,
            outer,
            inners,
            c.sense,
            c.provenance,
            c.color.clone(),
        ));
    }
    Ok(faces)
}

/// Split an outer loop into two loops with an open cut path./// Split an outer loop into two loops with an open cut path. The cut coedges
/// must form a contiguous path from one loop vertex to another. The cut is
/// inserted once in each direction; boundary chains keep their coedges.
#[allow(dead_code)] // wired into open numeric cuts in the next step
fn split_loop_with_cut(
    ctx: &mut Context,
    outer: LoopId,
    cut: &[CoEdgeId],
) -> Result<Option<(LoopId, LoopId)>> {
    if cut.is_empty() {
        return Ok(None);
    }
    let coedges = ctx.loop_(outer).coedges.clone();
    if coedges.len() < 3 {
        return Ok(None);
    }
    let start_of = |ctx: &Context, cid: CoEdgeId| {
        let c = ctx.coedge(cid);
        let e = ctx.edge(c.edge);
        match c.orientation {
            Orientation::Forward => e.v0,
            Orientation::Reverse => e.v1,
        }
    };
    let end_of = |ctx: &Context, cid: CoEdgeId| {
        let c = ctx.coedge(cid);
        let e = ctx.edge(c.edge);
        match c.orientation {
            Orientation::Forward => e.v1,
            Orientation::Reverse => e.v0,
        }
    };
    let a = start_of(ctx, cut[0]);
    let b = end_of(ctx, *cut.last().unwrap());
    if a == b {
        return Ok(None);
    }
    let starts: Vec<_> = coedges.iter().map(|&c| start_of(ctx, c)).collect();
    let Some(i) = starts.iter().position(|&v| v == a) else {
        return Ok(None);
    };
    let Some(j) = starts.iter().position(|&v| v == b) else {
        return Ok(None);
    };
    if i == j {
        return Ok(None);
    }
    let mut chain1 = Vec::new();
    let mut k = i;
    while k != j {
        chain1.push(coedges[k]);
        k = (k + 1) % coedges.len();
    }
    let mut chain2 = Vec::new();
    let mut k = j;
    while k != i {
        chain2.push(coedges[k]);
        k = (k + 1) % coedges.len();
    }
    let mut loop1 = chain1;
    for &cid in cut.iter().rev() {
        let c = *ctx.coedge(cid);
        loop1.push(ctx.add_coedge(c.edge, c.orientation.flipped(), c.pcurve));
    }
    let mut loop2 = chain2;
    for &cid in cut {
        let c = *ctx.coedge(cid);
        loop2.push(ctx.add_coedge(c.edge, c.orientation, c.pcurve));
    }
    let l1 = ctx.add_loop(loop1, true);
    let l2 = ctx.add_loop(loop2, true);
    Ok(Some((l1, l2)))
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
                && pair_overlap_area(ctx, fa, fb, &Tolerance::default())
                    > positive_overlap_area(ctx, fa, fb)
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
    let dedup = 1e-9 * ctx.face_bbox(f).diagonal().max(crate::tolerance::MIN_SCALE);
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
                if pts.last().map(|q| q.distance(p)).unwrap_or(f64::INFINITY) > dedup {
                    pts.push(p);
                }
            }
        }
        if pts.len() > 1 && pts.first().unwrap().distance(*pts.last().unwrap()) <= dedup {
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

/// What to do with a candidate region of a coplanar face that lies on the other
/// operand's coplanar face (a curved-outline contact, spec §7.1).
#[derive(Clone, Copy, Debug, PartialEq)]
enum OverlapAction {
    /// The region is interior contact or removed material: drop it.
    Drop,
    /// The region is part of the result as it is: keep it without classifying
    /// (a classification sample on the other boundary would be ambiguous).
    Keep,
}

/// A coplanar pair with a curved outline, resolved by whole-outline containment
/// rather than by outline algebra.
#[derive(Clone, Copy, Debug)]
struct OverlapRule {
    fa: FaceId,
    fb: FaceId,
    /// Action for A's candidate regions lying on `fb`.
    a: Option<OverlapAction>,
    /// Action for B's candidate regions lying on `fa`.
    b: Option<OverlapAction>,
}

/// Two quadric surfaces that are the same surface (same axis line and radius,
/// same centre and radius, same apex, axis and half-angle).
fn same_quadric(a: &Surface, b: &Surface, snap: f64) -> bool {
    let near =
        |x: f64, y: f64, scale: f64| (x - y).abs() <= 1e-9 * scale.max(crate::tolerance::MIN_SCALE);
    match (a, b) {
        (Surface::Cylinder(x), Surface::Cylinder(y)) => {
            if x.axis.cross(y.axis).length() > 1e-9 || !near(x.radius, y.radius, x.radius) {
                return false;
            }
            let d = y.p0 - x.p0;
            let off = d - x.axis * d.dot(x.axis);
            off.length() <= 10.0 * snap
        }
        (Surface::Sphere(x), Surface::Sphere(y)) => {
            x.center.distance(y.center) <= 10.0 * snap && near(x.radius, y.radius, x.radius)
        }
        (Surface::Torus(x), Surface::Torus(y)) => {
            x.center.distance(y.center) <= 10.0 * snap
                && x.axis.cross(y.axis).length() <= 1e-9
                && near(x.major_radius, y.major_radius, x.major_radius)
                && near(x.minor_radius, y.minor_radius, x.major_radius)
        }
        (Surface::Cone(x), Surface::Cone(y)) => {
            x.apex.distance(y.apex) <= 10.0 * snap
                && x.axis.cross(y.axis).length() <= 1e-9
                && x.axis.dot(y.axis) > 0.0
                && (x.half_angle - y.half_angle).abs() <= 1e-9
        }
        (Surface::Extrusion(x), Surface::Extrusion(y)) => {
            same_conic_wall(x, y, snap) || same_bezier_wall(x, y, snap)
        }
        (Surface::Nurbs(x), Surface::Nurbs(y)) if !(x.is_ellipsoid() && y.is_ellipsoid()) => {
            same_affine_revolved(x, y, snap)
        }
        (Surface::Nurbs(x), Surface::Nurbs(y)) => {
            // one ellipsoid: the same centre and the same quadric form L Lᵀ (the
            // frames may differ by a rotation of the unit sphere)
            let form = |n: &crate::nurbs::NurbsSurface| {
                let mut m = [[0.0; 3]; 3];
                for a in n.ax {
                    let v = [a.x, a.y, a.z];
                    for (i, row) in m.iter_mut().enumerate() {
                        for (j, e) in row.iter_mut().enumerate() {
                            *e += v[i] * v[j];
                        }
                    }
                }
                m
            };
            let (fx, fy) = (form(x), form(y));
            let r2 = x.scale() * x.scale();
            x.center.distance(y.center) <= 10.0 * snap
                && (0..3).all(|i| (0..3).all(|j| (fx[i][j] - fy[i][j]).abs() <= 1e-9 * r2))
        }
        _ => false,
    }
}

/// Two elliptic cones or tori that are one surface: the same centre, and frames that
/// differ by a rotation about the local axis (`L_x^-1 L_y` orthogonal and fixing the
/// axis; a torus's may turn it over), with the same local minor radius.
fn same_affine_revolved(
    x: &crate::nurbs::NurbsSurface,
    y: &crate::nurbs::NurbsSurface,
    snap: f64,
) -> bool {
    use crate::nurbs::NurbsSource;
    let either_way = match (x.source, y.source) {
        (NurbsSource::Cone { .. }, NurbsSource::Cone { .. }) => false,
        (NurbsSource::Torus { minor: a, .. }, NurbsSource::Torus { minor: b, .. })
            if (a - b).abs() <= 1e-9 * a.max(b) =>
        {
            true
        }
        _ => return false,
    };
    if x.center.distance(y.center) > 10.0 * snap {
        return false;
    }
    let m = y.ax.map(|a| x.local_vector(a));
    let orthonormal = (0..3)
        .all(|i| (0..3).all(|j| (m[i].dot(m[j]) - if i == j { 1.0 } else { 0.0 }).abs() <= 1e-9));
    let axis = Point3::new(0.0, 0.0, 1.0);
    orthonormal && (m[2].distance(axis) <= 1e-9 || (either_way && m[2].distance(-axis) <= 1e-9))
}

/// Two extrusion walls with circular or elliptical profiles that are the same
/// cylinder: the same axis line and the same cross-section (up to the choice of
/// semi-axes), whatever the parameterisation.
/// Two quadratic or cubic extrusion walls on one surface: parallel directions and the
/// same Bézier, its control points in the same order, once moved along the direction
/// onto one plane (a wall against itself, or a copy stacked on it). A reversed copy has a
/// reversed parameter and isn't taken: the coincident-face rules compare the faces' uv.
fn same_bezier_wall(x: &crate::geom::Extrusion, y: &crate::geom::Extrusion, snap: f64) -> bool {
    let ctrl = |e: &crate::geom::Extrusion| -> Option<Vec<Point3>> {
        let pts = match e.profile {
            Profile2::Quad(q) => vec![q.p0, q.p1, q.p2],
            Profile2::Cubic(c) => vec![c.p0, c.p1, c.p2, c.p3],
            _ => return None,
        };
        Some(pts.into_iter().map(|p| e.point2(p)).collect())
    };
    let (Some(px), Some(py)) = (ctrl(x), ctrl(y)) else {
        return false;
    };
    if px.len() != py.len() {
        return false;
    }
    let Some(dir) = x.dir.normalize() else {
        return false;
    };
    if dir.cross(y.dir).length() > 1e-9 * y.dir.length() || dir.dot(y.dir) <= 0.0 {
        return false;
    }
    let flat = |p: Point3| p - dir * p.dot(dir);
    px.iter()
        .zip(&py)
        .all(|(a, b)| flat(*a).distance(flat(*b)) <= 10.0 * snap)
}

fn same_conic_wall(x: &crate::geom::Extrusion, y: &crate::geom::Extrusion, snap: f64) -> bool {
    let conic = wall_conic;
    let (Some((cx, ax)), Some((cy, ay))) = (conic(x), conic(y)) else {
        return false;
    };
    if x.dir.cross(y.dir).length() > 1e-9 {
        return false;
    }
    let d = cy - cx;
    if (d - x.dir * d.dot(x.dir)).length() > 10.0 * snap {
        return false;
    }
    let near = |p: f64, q: f64| (p - q).abs() <= 1e-9 * p.abs().max(q.abs());
    let parallel = |p: Point3, q: Point3| p.cross(q).length() <= 1e-9;
    // same axes in the same order, or (a circle, or swapped semi-axes) swapped
    let direct = near(ax[0].1, ay[0].1)
        && near(ax[1].1, ay[1].1)
        && parallel(ax[0].0, ay[0].0)
        && parallel(ax[1].0, ay[1].0);
    let swapped = near(ax[0].1, ay[1].1)
        && near(ax[1].1, ay[0].1)
        && parallel(ax[0].0, ay[1].0)
        && parallel(ax[1].0, ay[0].0);
    direct || swapped
}

/// Outward normal of the face `f` at the 3D point `p` on its surface.
fn outward_normal_at(ctx: &Context, f: FaceId, p: Point3) -> Option<Point3> {
    let face = ctx.face(f);
    let surf = ctx.surface(face.surface);
    let uv = project_to_surface(surf, p)?;
    let n = surf.normal(uv.u, uv.v)?;
    Some(match face.sense {
        FaceSense::Aligned => n,
        FaceSense::AntiAligned => -n,
    })
}

/// How two coplanar faces' footprints relate.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Footprints {
    /// No area in common (they abut along a curve or at points).
    Touch,
    /// `fb`'s footprint lies inside `fa`'s.
    BInA,
    /// `fa`'s footprint lies inside `fb`'s.
    AInB,
    /// Both (the same outline).
    Equal,
    /// Neither contains the other.
    Partial,
    /// Neither contains the other, but both faces are split along the other's
    /// boundary.
    PartialSplit,
}

/// Boundary of a face sampled in 3D (finely along curved pcurves).
fn boundary_points_3d(ctx: &Context, f: FaceId) -> Vec<Point3> {
    let surf = ctx.surface(ctx.face(f).surface);
    face_uv_contours(ctx, f)
        .into_iter()
        .flatten()
        .map(|p| surf.eval(p.u, p.v))
        .collect()
}

/// Whether a surface's `u` is periodic with period 2π: an angular surface, or an
/// extrusion of a whole ellipse (a mapped cylinder, whose `u` is the eccentric anomaly
/// over `[t0, t0 + 2π]`), where a point on the seam projects to either end.
fn periodic_u(surface: &Surface) -> bool {
    match surface {
        Surface::Cylinder(_)
        | Surface::Cone(_)
        | Surface::Sphere(_)
        | Surface::Nurbs(_)
        | Surface::Torus(_) => true,
        Surface::Extrusion(e) => match e.profile {
            crate::geom::Profile2::Ellipse(el) => {
                ((el.t1 - el.t0).abs() - std::f64::consts::TAU).abs() <= 1e-9
            }
            _ => false,
        },
        _ => false,
    }
}

/// Containment of `pts` (on the same surface as `other`) in the face `other`:
/// `(none outside, any strictly inside)`. An angular `u` is only defined modulo
/// 2π, so its periodic images are tried and the best verdict is taken.
fn points_vs_face(ctx: &Context, pts: &[Point3], other: FaceId) -> (bool, bool) {
    let surf = ctx.surface(ctx.face(other).surface);
    let angular = periodic_u(surf);
    let tau = std::f64::consts::TAU;
    let shifts: &[f64] = if angular { &[0.0, -tau, tau] } else { &[0.0] };
    let mut none_outside = true;
    let mut any_inside = false;
    for &p in pts {
        let Some(uv) = project_to_surface(surf, p) else {
            // A cone's apex has no uv; it is on every face's boundary there.
            if let Some(apex) = surf.cone_apex()
                && p.distance(apex)
                    <= 1e-9
                        * ctx
                            .face_bbox(other)
                            .diagonal()
                            .max(crate::tolerance::MIN_SCALE)
            {
                continue;
            }
            return (false, false);
        };
        let mut best = Containment::Outside;
        for &shift in shifts {
            match crate::brep::point_in_face(
                ctx,
                other,
                Point2::new(uv.u + shift, uv.v),
                &ctx.tolerance,
            ) {
                Containment::Inside => {
                    best = Containment::Inside;
                    break;
                }
                Containment::OnBoundary => best = Containment::OnBoundary,
                Containment::Outside => {}
            }
        }
        match best {
            Containment::Inside => any_inside = true,
            Containment::OnBoundary => {}
            Containment::Outside => none_outside = false,
        }
    }
    (none_outside, any_inside)
}

fn footprint_relation(ctx: &Context, fa: FaceId, fb: FaceId) -> Footprints {
    let pa = boundary_points_3d(ctx, fa);
    let pb = boundary_points_3d(ctx, fb);
    let (b_none_out, b_any_in) = points_vs_face(ctx, &pb, fa);
    let (a_none_out, a_any_in) = points_vs_face(ctx, &pa, fb);
    // fb inside fa: every fb boundary point is in fa and fa's boundary does not
    // run through fb's interior (it could, around a hole of fa inside fb). When all of
    // fb's boundary lies *on* fa's boundary, that says nothing: fb may fill a hole of fa
    // (a peg's cap flush in the mouth of its hole) as well as cover fa. Then a point
    // inside fb decides.
    let interior_inside = |f: FaceId, other: FaceId| -> bool {
        let contours = face_uv_contours(ctx, f);
        let Some((outer, holes)) = contours.split_first() else {
            return true;
        };
        let Some(sample) = sample_region(outer, holes) else {
            return true;
        };
        let p = surface_point(ctx, f, sample);
        points_vs_face(ctx, &[p], other).1
    };
    let b_in_a = b_none_out && !a_any_in && (b_any_in || interior_inside(fb, fa));
    let a_in_b = a_none_out && !b_any_in && (a_any_in || interior_inside(fa, fb));
    match (b_in_a, a_in_b) {
        (true, true) => Footprints::Equal,
        (true, false) => Footprints::BInA,
        (false, true) => Footprints::AInB,
        (false, false) => {
            if !a_any_in && !b_any_in {
                Footprints::Touch
            } else {
                Footprints::Partial
            }
        }
    }
}

/// A curved pair's rule, the faces it skips, and whether the touching union welds the
/// two faces' rims (`Some(partial)`: `partial` welds only the pieces both have).
type CurvedOverlap = (OverlapRule, Vec<FaceId>, Option<bool>);

/// The rule for a coplanar pair with a curved outline in a union, an
/// intersection, or an anti-aligned difference (§7.1). `Ok(None)` means the pair
/// only touches. Returns the faces to drop whole alongside the rule, and whether
/// the rims must be welded so the operands share them: all of them for the same
/// outlines, the coincident pieces when one outline is inside the other (a touching
/// union).
fn curved_overlap_rule(
    ctx: &Context,
    fa: FaceId,
    fb: FaceId,
    aligned: bool,
    op: BoolOp,
    both_split: bool,
) -> Result<Option<CurvedOverlap>> {
    use OverlapAction::{Drop, Keep};
    let rel = footprint_relation(ctx, fa, fb);
    if rel == Footprints::Touch {
        return Ok(None);
    }
    let partial = || {
        unsupported(
            "boolean: coplanar faces with curved outlines that overlap only partly are not implemented",
        )
    };
    // Two faces on a shared quadric are cut along each other's boundary by the
    // other operand's caps, so every candidate region lies wholly on or off the
    // other face and a partial overlap resolves like the others (a coplanar
    // curved outline gets no such cuts where the outlines cross).
    let rel = if rel == Footprints::Partial && both_split {
        Footprints::PartialSplit
    } else {
        rel
    };
    let (a, b, skip): (Option<OverlapAction>, Option<OverlapAction>, Vec<FaceId>) =
        match (op, aligned) {
            // Touching (opposite normals): union fuses the faces, intersection has
            // no volume there, difference leaves A's face as it is.
            (BoolOp::Union, false) => match rel {
                Footprints::BInA => (Some(Drop), None, vec![fb]),
                Footprints::AInB => (None, Some(Drop), vec![fa]),
                Footprints::Equal => (None, None, vec![fa, fb]),
                Footprints::PartialSplit => (Some(Drop), Some(Drop), vec![]),
                _ => return partial(),
            },
            (BoolOp::Intersection, false) => (None, None, vec![fa, fb]),
            (BoolOp::Difference, false) => (Some(Keep), None, vec![fb]),
            // Same side (equal normals): union and intersection keep one copy of the
            // overlap.
            (BoolOp::Union | BoolOp::Intersection, true) => match rel {
                Footprints::BInA | Footprints::Equal => (Some(Keep), None, vec![fb]),
                Footprints::AInB => (None, Some(Keep), vec![fa]),
                Footprints::PartialSplit => (Some(Keep), Some(Drop), vec![]),
                _ => return partial(),
            },
            // The flush-tool rule handles this one.
            (BoolOp::Difference, true) => return Ok(None),
        };
    // A touching union fuses the two faces' rims where they coincide: all of them for
    // equal outlines, and the coincident pieces (a ring stacked on a disc of its outer
    // radius) when one outline is inside the other.
    let weld = (op == BoolOp::Union && !aligned)
        .then_some(rel)
        .and_then(|rel| match rel {
            Footprints::Equal => Some(false),
            Footprints::BInA | Footprints::AInB => Some(true),
            _ => None,
        });
    Ok(Some((OverlapRule { fa, fb, a, b }, skip, weld)))
}

/// An existing edge that is the same curve as the section `curve` (same two
/// vertices, same middle). A section that coincides with a rim of the plane's
/// own face (a cap of the other solid sitting on this wall) is that edge, not a
/// second edge between the same vertices.
///
/// Only an edge in use counts: splitting an edge leaves the whole one behind in the arena, used by
/// no face, and a cut on it would miss the vertices its pieces have.
fn existing_edge_for_curve(
    ctx: &Context,
    curve: &SsiCurve3,
    cuts: &[CutSeg],
    snap: f64,
) -> Option<EdgeId> {
    let (p0, p1) = (curve.eval(curve.t0), curve.eval(curve.t1));
    let mid = curve.eval(0.5 * (curve.t0 + curve.t1));
    ctx.edges().find_map(|(id, e)| {
        let (q0, q1) = (ctx.vertex(e.v0).point, ctx.vertex(e.v1).point);
        let ends = (q0.distance(p0) <= snap && q1.distance(p1) <= snap)
            || (q0.distance(p1) <= snap && q1.distance(p0) <= snap);
        if !ends || e.v0 == e.v1 {
            return None;
        }
        let em = ctx.curve3(e.curve).eval(0.5 * (e.t0 + e.t1));
        (em.distance(mid) <= snap && edge_in_use(ctx, id, cuts)).then_some(id)
    })
}

/// Whether a face's boundary or a cut uses the edge (see `existing_edge_for_curve`).
fn edge_in_use(ctx: &Context, e: EdgeId, cuts: &[CutSeg]) -> bool {
    cuts.iter().any(|c| c.edge == e)
        || ctx
            .loops()
            .any(|(_, l)| l.coedges.iter().any(|&c| ctx.coedge(c).edge == e))
}

/// Whether `f` already has an edge along the same curve as `eid` (a coincident
/// twin of it).
fn face_has_edge_like(ctx: &Context, f: FaceId, eid: EdgeId, snap: f64) -> bool {
    let e0 = ctx.edge(eid);
    let (p0, p1) = (ctx.vertex(e0.v0).point, ctx.vertex(e0.v1).point);
    let mid = ctx.curve3(e0.curve).eval(0.5 * (e0.t0 + e0.t1));
    let face = ctx.face(f);
    std::iter::once(&face.outer)
        .chain(face.inners.iter())
        .flat_map(|l| ctx.loop_(*l).coedges.iter())
        .any(|&c| {
            let e = ctx.edge(ctx.coedge(c).edge);
            let (q0, q1) = (ctx.vertex(e.v0).point, ctx.vertex(e.v1).point);
            let ends = (q0.distance(p0) <= snap && q1.distance(p1) <= snap)
                || (q0.distance(p1) <= snap && q1.distance(p0) <= snap);
            ends && e.v0 != e.v1
                && ctx.curve3(e.curve).eval(0.5 * (e.t0 + e.t1)).distance(mid) <= snap
        })
}

/// Whether the face already has an edge that is the same curve as `curve`.
fn face_has_matching_edge(ctx: &Context, f: FaceId, curve: &SsiCurve3, snap: f64) -> bool {
    let (p0, p1) = (curve.eval(curve.t0), curve.eval(curve.t1));
    let mid = curve.eval(0.5 * (curve.t0 + curve.t1));
    let face = ctx.face(f);
    std::iter::once(&face.outer)
        .chain(face.inners.iter())
        .flat_map(|l| ctx.loop_(*l).coedges.iter())
        .any(|&c| {
            let e = ctx.edge(ctx.coedge(c).edge);
            let (q0, q1) = (ctx.vertex(e.v0).point, ctx.vertex(e.v1).point);
            let ends = (q0.distance(p0) <= snap && q1.distance(p1) <= snap)
                || (q0.distance(p1) <= snap && q1.distance(p0) <= snap);
            ends && e.v0 != e.v1
                && ctx.curve3(e.curve).eval(0.5 * (e.t0 + e.t1)).distance(mid) <= snap
        })
}

/// Give both faces a trace of the existing edge `eid` (in the edge's own
/// parameter) where they have no edge along this curve yet. A face that already
/// bounds the curve with an edge of its own keeps it (the two operands' rims on
/// a shared surface are two coincident edges; the face that is dropped does not
/// need the other's).
fn attach_existing_edge(
    ctx: &mut Context,
    faces: [FaceId; 2],
    eid: EdgeId,
    curve: &SsiCurve3,
    snap: f64,
    cuts: &mut Vec<CutSeg>,
) -> Result<bool> {
    let mut face_pcurves = Vec::new();
    for f in faces {
        if face_has_edge(ctx, f, eid) || face_has_matching_edge(ctx, f, curve, snap) {
            continue;
        }
        let surface = *ctx.surface(ctx.face(f).surface);
        let Some(pc) = edge_trace_on_surface(ctx, eid, &surface) else {
            return Ok(false);
        };
        face_pcurves.push((f, ctx.add_curve2(pc)));
    }
    if !face_pcurves.is_empty() {
        cuts.push(CutSeg {
            edge: eid,
            face_pcurves,
        });
    }
    Ok(true)
}

/// An existing edge as an exact curve over its own parameter range, when it is an
/// arc, a line or an exact conic.
fn edge_ssi_curve(ctx: &Context, eid: EdgeId) -> Option<SsiCurve3> {
    let e = ctx.edge(eid);
    let kind = match ctx.curve3(e.curve) {
        Curve3::Arc(a) => SsiKind::Ellipse(Ellipse3 {
            center: a.center,
            normal: a.axis,
            ref_dir: a.ref_dir,
            a: a.radius,
            b: a.radius,
        }),
        Curve3::Line(l) => SsiKind::Line(*l),
        // a rim that is itself an exact conic (an elliptical profile's cap edge)
        Curve3::Ssi(c) => c.kind,
        _ => return None,
    };
    Some(SsiCurve3 {
        kind,
        t0: e.t0,
        t1: e.t1,
    })
}

/// The trace of edge `eid` on a surface, in the edge's own parameter.
/// The exact trace of a quadratic or cubic Bézier edge (a rim of a Bézier extrusion) on
/// a surface it lies in, at the edge's own parameter: on a plane, the Bézier of its control
/// points' images (the plane's uv is affine); on a wall swept from the same Bézier, the
/// line `(t, h)` of the wall's uv, checked at samples. `None` otherwise.
fn bezier_trace_on_surface(ctx: &Context, eid: EdgeId, surface: &Surface) -> Option<Curve2> {
    let e = ctx.edge(eid);
    let curve = ctx.curve3(e.curve);
    let ctrl: Vec<Point3> = match curve {
        Curve3::Quad(q) => vec![q.p0, q.p1, q.p2],
        Curve3::Cubic(c) => vec![c.p0, c.p1, c.p2, c.p3],
        _ => return None,
    };
    if let Some(plane) = planar_surface(surface) {
        if !matches!(surface, Surface::Plane(_)) {
            return None;
        }
        let uv: Vec<Point2> = ctrl.iter().map(|&p| project_to_plane(&plane, p)).collect();
        return Some(match uv.len() {
            3 => Curve2::Quad(crate::geom::QuadBezier2 {
                p0: uv[0],
                p1: uv[1],
                p2: uv[2],
            }),
            _ => Curve2::Cubic(crate::geom::CubicBezier2 {
                p0: uv[0],
                p1: uv[1],
                p2: uv[2],
                p3: uv[3],
            }),
        });
    }
    let Surface::Extrusion(ext) = surface else {
        return None;
    };
    if !matches!(ext.profile, Profile2::Quad(_) | Profile2::Cubic(_)) {
        return None;
    }
    let (q0, q1) = (
        project_to_surface(surface, curve.eval(0.0))?,
        project_to_surface(surface, curve.eval(1.0))?,
    );
    let line = Curve2::line(q0, q1);
    let size = curve.bbox().diagonal().max(crate::tolerance::MIN_SCALE);
    let exact = (1..8).all(|k| {
        let t = k as f64 / 8.0;
        let uv = line.eval(t);
        surface.eval(uv.u, uv.v).distance(curve.eval(t)) <= 1e-9 * size
    });
    exact.then_some(line)
}

fn edge_trace_on_surface(ctx: &Context, eid: EdgeId, surface: &Surface) -> Option<Curve2> {
    if let Some(trace) = bezier_trace_on_surface(ctx, eid, surface) {
        return Some(trace);
    }
    let curve = edge_ssi_curve(ctx, eid)?;
    let proj = ProjectSurface::from_surface(surface)?;
    Some(Curve2::Ssi(SsiPcurve2 {
        surface: proj,
        curve,
    }))
}

/// Make the rim edges of `fb` (coplanar, same outline as `fa`) the rim edges of
/// `fa`: vertices are merged and every other face that used a rim edge of `fb`
/// (its wall) now uses the matching edge of `fa`, with a trace recomputed in
/// the edge's own parameter. Both caps are about to be dropped, so the walls of
/// the two solids must share these edges.
/// Whether every edge of `f`'s loops has a coincident twin (same ends, same middle)
/// among the edges of `other`'s loops.
fn rim_lies_on(ctx: &Context, f: FaceId, other: FaceId, snap: f64) -> bool {
    let face = ctx.face(f);
    std::iter::once(&face.outer)
        .chain(face.inners.iter())
        .flat_map(|l| ctx.loop_(*l).coedges.iter())
        .all(|&c| {
            let e = ctx.coedge(c).edge;
            face_has_edge(ctx, other, e) || face_has_edge_like(ctx, other, e, snap)
        })
}

/// Weld `fb`'s rim edges onto their coincident twins in `fa`'s loops: the other faces
/// using them (the walls) are re-pointed to `fa`'s edges, and so is `fb` itself when
/// `keep_b` (it stays in the result beside `fa`; otherwise it is dropped whole).
fn weld_equal_rims(
    ctx: &mut Context,
    fa: FaceId,
    fb: FaceId,
    snap: f64,
    keep_b: bool,
    partial: bool,
) -> Result<()> {
    let rim = |ctx: &Context, f: FaceId| -> Vec<EdgeId> {
        let face = ctx.face(f);
        let mut out = Vec::new();
        for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            for &cid in &ctx.loop_(*lid).coedges {
                let e = ctx.coedge(cid).edge;
                if !out.contains(&e) {
                    out.push(e);
                }
            }
        }
        out
    };
    let edges_a = rim(ctx, fa);
    let edges_b = rim(ctx, fb);
    let cannot = || unsupported("boolean: cannot weld the rims of coincident coplanar faces");
    for eb in edges_b {
        let b = *ctx.edge(eb);
        let (pb0, pb1) = (ctx.vertex(b.v0).point, ctx.vertex(b.v1).point);
        let mid_b = ctx.curve3(b.curve).eval(0.5 * (b.t0 + b.t1));
        let found = edges_a.iter().copied().find(|&ea| {
            let a = ctx.edge(ea);
            let (pa0, pa1) = (ctx.vertex(a.v0).point, ctx.vertex(a.v1).point);
            let ends = (pa0.distance(pb0) <= snap && pa1.distance(pb1) <= snap)
                || (pa0.distance(pb1) <= snap && pa1.distance(pb0) <= snap);
            ends && ctx
                .curve3(a.curve)
                .eval(0.5 * (a.t0 + a.t1))
                .distance(mid_b)
                <= snap
        });
        let Some(ea) = found else {
            // `partial`: only the rim pieces both faces have are welded (the inner rim
            // of a ring stacked on a disc stays the ring's).
            if partial {
                continue;
            }
            return cannot();
        };
        if ea == eb {
            continue;
        }
        let a = *ctx.edge(ea);
        let (pa0, pa1) = (ctx.vertex(a.v0).point, ctx.vertex(a.v1).point);
        let same_dir = pa0.distance(pb0) <= snap && pa1.distance(pb1) <= snap;
        let (to_v0, to_v1) = if same_dir { (a.v0, a.v1) } else { (a.v1, a.v0) };
        // Merge the vertices.
        let edge_ids: Vec<EdgeId> = ctx.edges().map(|(id, _)| id).collect();
        for id in edge_ids {
            let e = ctx.edge_mut(id);
            if e.v0 == b.v0 {
                e.v0 = to_v0;
            } else if e.v0 == b.v1 {
                e.v0 = to_v1;
            }
            if e.v1 == b.v0 {
                e.v1 = to_v0;
            } else if e.v1 == b.v1 {
                e.v1 = to_v1;
            }
        }
        // Re-point the walls' coedges.
        let mut work: Vec<(CoEdgeId, FaceId)> = Vec::new();
        for (lid, l) in ctx.loops() {
            let Some(face) = ctx.face_of_loop(lid) else {
                continue;
            };
            if (face == fb && !keep_b) || face == fa {
                continue;
            }
            for &cid in &l.coedges {
                if ctx.coedge(cid).edge == eb {
                    work.push((cid, face));
                }
            }
        }
        for (cid, face) in work {
            let start_point = match ctx.coedge(cid).orientation {
                Orientation::Forward => pb0,
                Orientation::Reverse => pb1,
            };
            let orientation = if pa0.distance(start_point) <= snap {
                Orientation::Forward
            } else {
                Orientation::Reverse
            };
            let surface = *ctx.surface(ctx.face(face).surface);
            let Some(pc) = edge_trace_on_surface(ctx, ea, &surface) else {
                return cannot();
            };
            let pcid = ctx.add_curve2(pc);
            let c = ctx.coedge_mut(cid);
            c.edge = ea;
            c.orientation = orientation;
            c.pcurve = pcid;
        }
    }
    ctx.rebuild_indices();
    Ok(())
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

/// The §7.1 table for two coplanar faces whose cells lie wholly on or off each other:
/// what happens to A's cells on B's face (`a`) and B's cells on A's face (`b`). Cells
/// off the other face are classified against the other solid as usual.
fn partial_cell_rule(fa: FaceId, fb: FaceId, op: BoolOp, aligned: bool) -> OverlapRule {
    use OverlapAction::{Drop, Keep};
    let (a, b) = match (op, aligned) {
        // Same side: one copy of the overlap (A's), B's is dropped.
        (BoolOp::Union | BoolOp::Intersection, true) => (Some(Keep), Some(Drop)),
        // Touching, opposite sides: A's face stays as it is, B's is removed.
        (BoolOp::Difference, false) => (Some(Keep), Some(Drop)),
        // Union fuses the faces (both vanish into the interior), an intersection has no
        // volume there, and a flush aligned tool removes A's patch.
        _ => (Some(Drop), Some(Drop)),
    };
    OverlapRule { fa, fb, a, b }
}

/// True when a cell of `fa` or `fb` that lies outside the other face's outline is
/// inside the other solid. The whole-face outline algebra assumes it is outside.
fn remainder_inside_other(
    ctx: &Context,
    fa: FaceId,
    fb: FaceId,
    cuts: &[CutSeg],
    a: SolidSetId,
    b: SolidSetId,
    tol: &Tolerance,
) -> Result<bool> {
    for (f, from_b, other_face, other_set) in [(fa, false, fb, b), (fb, true, fa, a)] {
        let face_cuts: Vec<(EdgeId, Curve2Id)> = cuts
            .iter()
            .flat_map(|c| {
                c.face_pcurves
                    .iter()
                    .filter(|(ff, _)| *ff == f)
                    .map(|(_, pc)| (c.edge, *pc))
            })
            .collect();
        for c in split_face_candidates(ctx, f, &face_cuts, from_b, tol)? {
            let Some(sample) = sample_region(&c.outer_pts, &c.hole_pts) else {
                continue;
            };
            if !point_in_face_domain(ctx, c.parent, sample) {
                continue;
            }
            let p3 = surface_point(ctx, c.parent, sample);
            if point_on_face(ctx, other_face, p3) {
                continue;
            }
            if pis::classify_set(p3, ctx, other_set, tol)? == Containment::Inside {
                return Ok(true);
            }
        }
    }
    Ok(false)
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
    // The result as `(region, source face, wound)` pieces. A union of faces
    // with opposite normals is *two* pieces — what is left of each face outside
    // the contact patch — because one face cannot carry both normals. `wound`
    // means the loops are the source face's own, already running the way the
    // face does; the others come from `combine` and are oriented below.
    let mut pieces: Vec<(crate::coplanar::Region, FaceId, bool)> = Vec::new();
    if matches!((op, aligned), (BoolOp::Difference, false)) {
        // A's footprint is untouched by an anti-aligned neighbour (§7.1).
        pieces.push((
            crate::coplanar::Region {
                loops: loops_a.clone(),
                crossings: Vec::new(),
            },
            fa,
            true,
        ));
    } else if matches!((op, aligned), (BoolOp::Union, false)) {
        let only_a = crate::coplanar::combine(
            &loops_a,
            &loops_b,
            crate::coplanar::RegionOp::Difference,
            tol,
        )?;
        let only_b = crate::coplanar::combine(
            &loops_b,
            &loops_a,
            crate::coplanar::RegionOp::Difference,
            tol,
        )?;
        pieces.push((only_a, fa, false));
        pieces.push((only_b, fb, false));
    } else {
        let region_op = match (op, aligned) {
            (BoolOp::Difference, true) => crate::coplanar::RegionOp::Difference,
            (BoolOp::Union, true) => crate::coplanar::RegionOp::Union,
            (BoolOp::Intersection, true) => crate::coplanar::RegionOp::Intersection,
            // Anti-aligned intersection: contact only, no volume, no face.
            _ => return Ok(MergeOutcome::Done(Vec::new())),
        };
        pieces.push((
            crate::coplanar::combine(&loops_a, &loops_b, region_op, tol)?,
            fa,
            false,
        ));
    }
    pieces.retain(|(r, _, _)| !r.loops.is_empty());
    if pieces.is_empty() {
        return Ok(MergeOutcome::Done(Vec::new()));
    }
    // `combine` returns outer loops counter-clockwise in `plane`'s frame. A piece whose
    // face points against the plane's normal runs the other way round (§7.1, a loop is
    // counter-clockwise seen from outside): `fb`'s piece of an anti-aligned union, and
    // either face when the plane's chart is the mirror image of the face's, as after a
    // reflection (the face's sense is then anti-aligned with its own surface).
    for (region, source, wound) in &mut pieces {
        if *wound {
            continue;
        }
        let outward = outward_normal(ctx, *source);
        if outward.dot(plane.normal()) < 0.0 {
            for l in &mut region.loops {
                l.reverse();
            }
        }
    }

    // ── build the identity table ──────────────────────────────────────────
    let surface = ctx.face(fa).surface;
    let mut table =
        crate::patch::SurfaceTable::new(crate::patch::SurfaceMap::new(surface, None), snap);
    // Crossings first: they decide where member edges get split.
    for (region, _, _) in &pieces {
        for p in &region.crossings {
            table.vertex(plane_point(&plane, *p));
        }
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
    #[allow(clippy::type_complexity)]
    let resolved: Vec<(Vec<Vec<usize>>, Vec<Vec<usize>>)> = pieces
        .iter()
        .map(|(region, _, _)| {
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
            (loop_verts, loop_edges)
        })
        .collect();

    // ── commit, then emit ─────────────────────────────────────────────────
    let ids = table.commit(ctx)?;
    let mut faces = Vec::new();
    for ((region, source, _wound), (loop_verts, loop_edges)) in pieces.iter().zip(&resolved) {
        let face = ctx.face(*source).clone();
        faces.extend(emit_patch_face(
            ctx,
            face.surface,
            face.sense,
            face.prov,
            face.color.clone(),
            &plane,
            &region.loops,
            loop_verts,
            loop_edges,
            &ids,
            tol,
        )?);
    }
    Ok(MergeOutcome::Done(faces))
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
    color: Option<Color>,
    plane: &Plane,
    loops_uv: &[Vec<Point2>],
    loop_verts: &[Vec<usize>],
    loop_edges: &[Vec<usize>],
    ids: &crate::patch::Committed,
    tol: &Tolerance,
) -> Result<Vec<FaceId>> {
    let surf = *ctx.surface(surface);
    // Outer loops wind counter-clockwise in `plane`'s frame when the face's
    // outward normal agrees with the plane's normal.
    let outward = match sense {
        FaceSense::Aligned => surf.normal(0.0, 0.0),
        FaceSense::AntiAligned => surf.normal(0.0, 0.0).map(|n| -n),
    };
    let ccw = outward.is_none_or(|n| n.dot(plane.normal()) > 0.0);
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
            let c3 = ctx.curve3(e.curve).clone();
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
        faces.push(ctx.add_face_with_color(
            surface,
            *outer_lid,
            inners,
            sense,
            prov,
            color.clone(),
        ));
    }
    let _ = plane;
    Ok(faces)
}

fn fmt_point(p: Point3) -> String {
    format!("({:.6e}, {:.6e}, {:.6e})", p.x, p.y, p.z)
}

fn fmt_bbox(b: &Aabb) -> String {
    if b.is_empty() {
        "empty".to_string()
    } else {
        format!("{} .. {}", fmt_point(b.min), fmt_point(b.max))
    }
}

fn surface_label(ctx: &Context, f: FaceId) -> String {
    match ctx.surface(ctx.face(f).surface) {
        Surface::Plane(p) => format!("plane n={}", fmt_point(p.normal())),
        Surface::Extrusion(_) => "extrusion wall".to_string(),
        Surface::Cylinder(_) => "cylinder".to_string(),
        Surface::Cone(_) => "cone".to_string(),
        Surface::Sphere(_) => "sphere".to_string(),
        Surface::Torus(_) => "torus".to_string(),
        Surface::Nurbs(n) => n.kind_name().to_string(),
    }
}

/// Where an unmatched edge is and which faces use it, so an "open result"
/// can be traced back to a region of the model instead of an arena index.
fn describe_bad_edge(ctx: &Context, edge: usize, users: &[FaceId], bad_count: usize) -> String {
    let Some((_, e)) = ctx.edges().find(|(id, _)| id.0 == edge) else {
        return String::new();
    };
    let curve = ctx.curve3(e.curve);
    let mut text = format!(
        "; the edge runs from {} to {}",
        fmt_point(curve.eval(e.t0)),
        fmt_point(curve.eval(e.t1))
    );
    let shown: Vec<String> = users
        .iter()
        .take(4)
        .map(|&f| format!("{f:?} ({})", surface_label(ctx, f)))
        .collect();
    text.push_str(&format!(", used by {}", shown.join(", ")));
    if users.len() > 4 {
        text.push_str(&format!(" and {} more", users.len() - 4));
    }
    if bad_count > 1 {
        text.push_str(&format!("; {} edges are unmatched in total", bad_count));
    }
    text.push_str(
        ". Common causes: a cut tool leaves the solid through another face, is tangent or \
         coincident with a face, or is very small or thin relative to the model",
    );
    text
}

/// Angle below which two faces leave an edge in the same direction (radians).
const RADIAL_TIE: f64 = 1e-6;

/// Angle below which two tangent faces still tie a small step into each
/// (radians): the second-order tie-break of §7.5.
const RADIAL_TIE_SECOND: f64 = 1e-7;

/// The direction from an edge into a face at `p`, square to the edge's forward
/// tangent `t`: `n × t_c`, with `n` the face's outward normal and `t_c` the
/// coedge's direction of travel (spec `boolean-ops.md` §7.5).
fn into_face_direction(
    ctx: &Context,
    face: FaceId,
    orientation: Orientation,
    p: Point3,
    t: Point3,
) -> Option<Point3> {
    let f = ctx.face(face);
    let surface = ctx.surface(f.surface);
    let uv = project_to_surface(surface, p)?;
    let mut n = surface.normal(uv.u, uv.v)?;
    if f.sense == FaceSense::AntiAligned {
        n = n * -1.0;
    }
    let tc = if orientation == Orientation::Forward {
        t
    } else {
        t * -1.0
    };
    let d = n.cross(tc);
    (d - t * d.dot(t)).normalize()
}

/// Spec `boolean-ops.md` §7.5, "Contact made by the operation": an edge used by
/// 2k kept faces (k ≥ 2) is split into k edges. The faces are sorted by the
/// angle of their into-face directions about the edge; with `n × t_c` as that
/// direction, a face's material lies toward increasing angle exactly when its
/// coedge is `Reverse`, so the orientations must alternate around the edge and
/// each (Reverse, next Forward) pair bounds one wedge of material and keeps one
/// edge. The extra edges' end vertices are then split per fan of faces. Where
/// the pairing is ambiguous, the result is the named "non-manifold result"
/// error.
fn split_non_manifold_edges(ctx: &mut Context, faces: &[FaceId]) -> Result<()> {
    let mut uses: BTreeMap<usize, Vec<(CoEdgeId, FaceId)>> = BTreeMap::new();
    for &f in faces {
        let face = ctx.face(f);
        for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            for &cid in &ctx.loop_(*lid).coedges {
                uses.entry(ctx.coedge(cid).edge.0)
                    .or_default()
                    .push((cid, f));
            }
        }
    }
    let mut split_vertices: BTreeSet<usize> = BTreeSet::new();
    for (&e, list) in &uses {
        if list.len() < 4 || list.len() % 2 != 0 {
            continue;
        }
        let eid = ctx
            .edges()
            .find(|(id, _)| id.0 == e)
            .map(|(id, _)| id)
            .expect("edge in use");
        let edge = *ctx.edge(eid);
        let curve = ctx.curve3(edge.curve).clone();
        let tm = 0.5 * (edge.t0 + edge.t1);
        let h = 1e-4 * (edge.t1 - edge.t0);
        let p = curve.eval(tm);
        let t = (curve.eval(tm + h) - curve.eval(tm - h)).normalize();
        let mut entries: Vec<(f64, CoEdgeId, FaceId, Orientation, Point3)> = Vec::new();
        let mut frame: Option<(Point3, Point3)> = None;
        let mut ok = t.is_some();
        if let Some(t) = t {
            for &(cid, f) in list {
                let o = ctx.coedge(cid).orientation;
                let Some(d) = into_face_direction(ctx, f, o, p, t) else {
                    ok = false;
                    break;
                };
                let (e1, e2) = *frame.get_or_insert((d, t.cross(d)));
                entries.push((d.dot(e2).atan2(d.dot(e1)), cid, f, o, d));
            }
        }
        if !ok {
            return non_manifold_error(ctx, eid, list, "no direction into a face");
        }
        let (t, (e1, e2)) = (t.expect("checked"), frame.expect("n >= 4"));
        entries.sort_by(|a, b| a.0.total_cmp(&b.0));
        let n = entries.len();
        // Start after the largest gap, so that ties are runs of the list.
        let tau = std::f64::consts::TAU;
        let gap = |i: usize| {
            let a = entries[i].0;
            let b = entries[(i + 1) % n].0 + if i + 1 == n { tau } else { 0.0 };
            b - a
        };
        let widest = (0..n)
            .max_by(|&i, &j| gap(i).total_cmp(&gap(j)))
            .expect("n >= 4");
        entries.rotate_left((widest + 1) % n);
        // Second order: faces that leave the edge in one direction are ordered by
        // a point a small step into each (§7.5, "The pairing rule").
        let reach = p
            .distance(curve.eval(edge.t0))
            .max(p.distance(curve.eval(edge.t1)));
        let step = 1e-3 * reach;
        let mut i = 0;
        while i < n {
            let mut j = i + 1;
            while j < n && (entries[j].0 - entries[j - 1].0).rem_euclid(tau) < RADIAL_TIE {
                j += 1;
            }
            if j - i > 1 {
                let base = entries[i].0;
                let mut keyed: Vec<(f64, usize)> = Vec::new();
                for k in i..j {
                    let (_, _, f, _, d) = entries[k];
                    let surface = ctx.surface(ctx.face(f).surface);
                    let Some(uv) = project_to_surface(surface, p + d * step) else {
                        return non_manifold_error(ctx, eid, list, "no point into a face");
                    };
                    let w = surface.eval(uv.u, uv.v) - p;
                    let w = w - t * w.dot(t);
                    let a = w.dot(e2).atan2(w.dot(e1)) - base;
                    keyed.push((a - tau * (a / tau).round(), k));
                }
                keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
                if keyed
                    .windows(2)
                    .any(|w| (w[1].0 - w[0].0).abs() < RADIAL_TIE_SECOND)
                {
                    return non_manifold_error(
                        ctx,
                        eid,
                        list,
                        "two faces leave it tangent to each other and stay tangent",
                    );
                }
                let run: Vec<_> = keyed.iter().map(|&(_, k)| entries[k]).collect();
                entries[i..j].copy_from_slice(&run);
            }
            i = j;
        }
        // Start at a Reverse coedge; the orientations must alternate.
        let Some(start) = entries.iter().position(|x| x.3 == Orientation::Reverse) else {
            return non_manifold_error(ctx, eid, list, "every face runs it the same way");
        };
        let mut pairs: Vec<(CoEdgeId, CoEdgeId)> = Vec::new();
        for j in 0..n / 2 {
            let r = entries[(start + 2 * j) % n];
            let f = entries[(start + 2 * j + 1) % n];
            if r.3 != Orientation::Reverse || f.3 != Orientation::Forward {
                return non_manifold_error(
                    ctx,
                    eid,
                    list,
                    "the faces' orientations don't alternate",
                );
            }
            pairs.push((r.1, f.1));
        }
        for &(r, f) in pairs.iter().skip(1) {
            let ne = ctx.add_edge(edge.curve, edge.v0, edge.v1, edge.t0, edge.t1, edge.class);
            ctx.coedge_mut(r).edge = ne;
            ctx.coedge_mut(f).edge = ne;
        }
        split_vertices.insert(edge.v0.0);
        split_vertices.insert(edge.v1.0);
    }
    if !split_vertices.is_empty() {
        split_vertex_fans(ctx, faces, &split_vertices);
    }
    Ok(())
}

/// Gives each fan of faces around a vertex its own vertex: the edges at a
/// vertex are grouped by the faces' corners there (two edges meeting at a
/// corner of one face are in one fan), and every fan after the first gets a
/// new vertex at the same point.
fn split_vertex_fans(ctx: &mut Context, faces: &[FaceId], vertices: &BTreeSet<usize>) {
    // Union–find over edge ids at each vertex.
    let mut parent: BTreeMap<(usize, usize), (usize, usize)> = BTreeMap::new();
    fn find(p: &mut BTreeMap<(usize, usize), (usize, usize)>, x: (usize, usize)) -> (usize, usize) {
        let mut r = x;
        while let Some(&q) = p.get(&r) {
            if q == r {
                break;
            }
            r = q;
        }
        p.insert(x, r);
        r
    }
    let mut edge_ids: BTreeMap<usize, EdgeId> = BTreeMap::new();
    for &f in faces {
        let face = ctx.face(f);
        for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            let cs = &ctx.loop_(*lid).coedges;
            for i in 0..cs.len() {
                let a = ctx.coedge(cs[i]);
                let b = ctx.coedge(cs[(i + 1) % cs.len()]);
                // The vertex between a and b: a's end.
                let ea = ctx.edge(a.edge);
                let v = if a.orientation == Orientation::Forward {
                    ea.v1
                } else {
                    ea.v0
                };
                if !vertices.contains(&v.0) {
                    continue;
                }
                edge_ids.insert(a.edge.0, a.edge);
                edge_ids.insert(b.edge.0, b.edge);
                let ka = (v.0, a.edge.0);
                let kb = (v.0, b.edge.0);
                parent.entry(ka).or_insert(ka);
                parent.entry(kb).or_insert(kb);
                let ra = find(&mut parent, ka);
                let rb = find(&mut parent, kb);
                if ra != rb {
                    parent.insert(ra, rb);
                }
            }
        }
    }
    let keys: Vec<(usize, usize)> = parent.keys().copied().collect();
    let mut fans: BTreeMap<usize, BTreeMap<(usize, usize), Vec<usize>>> = BTreeMap::new();
    for k in keys {
        let r = find(&mut parent, k);
        fans.entry(k.0).or_default().entry(r).or_default().push(k.1);
    }
    for (v, groups) in fans {
        if groups.len() < 2 {
            continue;
        }
        let vid = VertexId(v);
        let point = ctx.vertex(vid).point;
        for edges in groups.values().skip(1) {
            let nv = ctx.add_vertex(point);
            for e in edges {
                let em = ctx.edge_mut(edge_ids[e]);
                if em.v0 == vid {
                    em.v0 = nv;
                }
                if em.v1 == vid {
                    em.v1 = nv;
                }
            }
        }
    }
}

/// The named fallback of §7.5: an edge where 2k faces meet that can't be
/// paired into manifold solids.
fn non_manifold_error(
    ctx: &Context,
    e: EdgeId,
    list: &[(CoEdgeId, FaceId)],
    why: &str,
) -> Result<()> {
    let edge = ctx.edge(e);
    let curve = ctx.curve3(edge.curve);
    let shown: Vec<String> = list
        .iter()
        .take(4)
        .map(|&(_, f)| format!("{f:?} ({})", surface_label(ctx, f)))
        .collect();
    topology(format!(
        "non-manifold result: {} faces meet along the edge from {} to {} and can't be \
         paired into manifold solids ({why}); used by {}",
        list.len(),
        fmt_point(curve.eval(edge.t0)),
        fmt_point(curve.eval(edge.t1)),
        shown.join(", ")
    ))
}

/// Relative distance below which two loops of one face touch (kind 4 of §7.5).
const LOOP_TOUCH_REL: f64 = 1e-9;

/// The closest approach of two edges' curves: (distance, t on a, t on b).
fn closest_approach(ctx: &Context, a: EdgeId, b: EdgeId) -> (f64, f64, f64) {
    let (ea, eb) = (*ctx.edge(a), *ctx.edge(b));
    let (ca, cb) = (ctx.curve3(ea.curve), ctx.curve3(eb.curve));
    let n = 48;
    let mut best = (f64::INFINITY, ea.t0, eb.t0);
    for i in 0..=n {
        let ta = ea.t0 + (ea.t1 - ea.t0) * i as f64 / n as f64;
        let pa = ca.eval(ta);
        for j in 0..=n {
            let tb = eb.t0 + (eb.t1 - eb.t0) * j as f64 / n as f64;
            let d = pa.distance(cb.eval(tb));
            if d < best.0 {
                best = (d, ta, tb);
            }
        }
    }
    let (mut wa, mut wb) = ((ea.t1 - ea.t0) / n as f64, (eb.t1 - eb.t0) / n as f64);
    let clamp = |t: f64, t0: f64, t1: f64| t.clamp(t0.min(t1), t0.max(t1));
    for _ in 0..60 {
        let (_, ta0, tb0) = best;
        for i in -4..=4 {
            let ta = clamp(ta0 + wa * i as f64 / 4.0, ea.t0, ea.t1);
            let pa = ca.eval(ta);
            for j in -4..=4 {
                let tb = clamp(tb0 + wb * j as f64 / 4.0, eb.t0, eb.t1);
                let d = pa.distance(cb.eval(tb));
                if d < best.0 {
                    best = (d, ta, tb);
                }
            }
        }
        wa *= 0.5;
        wb *= 0.5;
    }
    best
}

/// Splits edge `e` at parameter `ts`, with a new vertex there, in every loop of
/// `faces` that uses it.
pub(crate) fn split_edge_at(ctx: &mut Context, faces: &[FaceId], e: EdgeId, ts: f64) -> VertexId {
    let edge = *ctx.edge(e);
    let point = ctx.curve3(edge.curve).eval(ts);
    let v = ctx.add_vertex(point);
    split_edge_at_vertex(ctx, faces, e, ts, v);
    v
}

/// Split `e` at `ts` through the vertex `v` (which may be another edge's).
fn split_edge_at_vertex(ctx: &mut Context, faces: &[FaceId], e: EdgeId, ts: f64, v: VertexId) {
    let edge = *ctx.edge(e);
    let e2 = ctx.add_edge(edge.curve, v, edge.v1, ts, edge.t1, edge.class);
    {
        let em = ctx.edge_mut(e);
        em.t1 = ts;
        em.v1 = v;
    }
    let mut loops: Vec<LoopId> = Vec::new();
    for &f in faces {
        let face = ctx.face(f);
        for &lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            if !loops.contains(&lid) {
                loops.push(lid);
            }
        }
    }
    for lid in loops {
        let cs = ctx.loop_(lid).coedges.clone();
        let mut out = Vec::with_capacity(cs.len() + 1);
        let mut changed = false;
        for cid in cs {
            let c = *ctx.coedge(cid);
            if c.edge != e {
                out.push(cid);
                continue;
            }
            changed = true;
            let c2 = ctx.add_coedge(e2, c.orientation, c.pcurve);
            if c.orientation == Orientation::Forward {
                out.push(cid);
                out.push(c2);
            } else {
                out.push(c2);
                out.push(cid);
            }
        }
        if changed {
            ctx.loop_mut(lid).coedges = out;
        }
    }
}

/// Kind 4 of §7.5: where two loops of one face touch at a point inside an edge
/// of each, both edges are split there, each with its own vertex (distinct
/// objects at one position), so the loops meet at coincident vertices. Where one
/// loop touches itself, at two of its edges that share no vertex (a circle
/// inscribed in a square, coplanar: the square minus the disc is pinched at the
/// tangent points; G-8, 2026-12-18), both edges are split through one new vertex:
/// the loop becomes a figure eight that visits it twice, each lobe's corner
/// bounded by one half of each edge, which meshes (kind 2).
fn insert_touch_vertices(ctx: &mut Context, faces: &[FaceId], tol: &Tolerance) {
    for &f in faces {
        let scale = ctx.face_bbox(f).diagonal();
        let touch = LOOP_TOUCH_REL * scale.max(tol.abs_floor);
        for _ in 0..8 {
            let face = ctx.face(f);
            let loops: Vec<LoopId> = std::iter::once(face.outer)
                .chain(face.inners.iter().copied())
                .collect();
            let edges_of = |ctx: &Context, lid: LoopId| -> Vec<EdgeId> {
                ctx.loop_(lid)
                    .coedges
                    .iter()
                    .map(|&c| ctx.coedge(c).edge)
                    .collect()
            };
            let edge_box = |ctx: &Context, e: EdgeId| -> Aabb {
                let ed = ctx.edge(e);
                let c = ctx.curve3(ed.curve);
                let pts: Vec<Point3> = (0..=16)
                    .map(|i| c.eval(ed.t0 + (ed.t1 - ed.t0) * i as f64 / 16.0))
                    .collect();
                let b = Aabb::from_points(&pts);
                b.expand(0.05 * b.diagonal() + touch)
            };
            let boxes: Vec<Vec<(EdgeId, Aabb)>> = loops
                .iter()
                .map(|&l| {
                    edges_of(ctx, l)
                        .into_iter()
                        .map(|e| (e, edge_box(ctx, e)))
                        .collect()
                })
                .collect();
            let mut found = None;
            // One loop touching itself is a pinch only on a plane: on a periodic
            // surface a loop meets itself through its seam's two visits and its
            // poles, which the uv chart separates.
            let planar = matches!(ctx.surface(face.surface), Surface::Plane(_));
            let share_vertex = |ctx: &Context, a: EdgeId, b: EdgeId| {
                let (ea, eb) = (ctx.edge(a), ctx.edge(b));
                ea.v0 == eb.v0 || ea.v0 == eb.v1 || ea.v1 == eb.v0 || ea.v1 == eb.v1
            };
            'search: for i in 0..loops.len() {
                for j in i..loops.len() {
                    for (ia, &(a, ba)) in boxes[i].iter().enumerate() {
                        for (ib, &(b, bb)) in boxes[j].iter().enumerate() {
                            if i == j && (!planar || ib <= ia || share_vertex(ctx, a, b)) {
                                continue;
                            }
                            if a == b || ba.intersection(&bb).is_empty() {
                                continue;
                            }
                            let (d, ta, tb) = closest_approach(ctx, a, b);
                            if d > touch {
                                continue;
                            }
                            let (ea, eb) = (ctx.edge(a), ctx.edge(b));
                            let inside = |t: f64, t0: f64, t1: f64| {
                                let w = (t1 - t0).abs();
                                (t - t0).abs() > 1e-6 * w && (t - t1).abs() > 1e-6 * w
                            };
                            if inside(ta, ea.t0, ea.t1) && inside(tb, eb.t0, eb.t1) {
                                found = Some((i == j, a, ta, b, tb));
                                break 'search;
                            }
                        }
                    }
                }
            }
            let Some((same_loop, a, ta, b, tb)) = found else {
                break;
            };
            let v = split_edge_at(ctx, faces, a, ta);
            if same_loop {
                split_edge_at_vertex(ctx, faces, b, tb, v);
            } else {
                split_edge_at(ctx, faces, b, tb);
            }
        }
    }
}

/// An inner loop that runs along each of its edges once each way encloses
/// nothing: a slit, left where a section along an existing edge ends inside a
/// face (a prism's flat wall standing on a cap, its bottom edge inside the cap's
/// outline; G-8, 2026-12-18). It isn't a boundary, and the mesher can't
/// triangulate it. Dropped, unless another kept face uses one of its edges.
fn drop_slit_loops(ctx: &mut Context, faces: &[FaceId]) {
    let mut users: BTreeMap<EdgeId, BTreeSet<FaceId>> = BTreeMap::new();
    for &f in faces {
        let face = ctx.face(f);
        for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            for &cid in &ctx.loop_(*lid).coedges {
                users.entry(ctx.coedge(cid).edge).or_default().insert(f);
            }
        }
    }
    for &f in faces {
        let inners = ctx.face(f).inners.clone();
        let keep: Vec<LoopId> = inners
            .iter()
            .copied()
            .filter(|&lid| {
                let mut uses: BTreeMap<EdgeId, (usize, usize)> = BTreeMap::new();
                for &cid in &ctx.loop_(lid).coedges {
                    let c = ctx.coedge(cid);
                    let u = uses.entry(c.edge).or_default();
                    if c.orientation == Orientation::Forward {
                        u.0 += 1;
                    } else {
                        u.1 += 1;
                    }
                }
                let slit = uses.values().all(|&(fw, bw)| fw == 1 && bw == 1)
                    && uses.keys().all(|e| users[e].len() == 1);
                !slit
            })
            .collect();
        if keep.len() != inners.len() {
            ctx.face_mut(f).inners = keep;
        }
        let face = ctx.face(f).clone();
        for lid in std::iter::once(face.outer).chain(face.inners) {
            drop_slits_of_loop(ctx, lid, &users);
        }
    }
}

/// Takes out of a loop the edges it walks out along and straight back, used by no other face:
/// they bound nothing (the line where a cylinder that just fits in a box touches the box's wall,
/// in their union). A seam is walked both ways too, but along two lines in uv.
fn drop_slits_of_loop(ctx: &mut Context, lid: LoopId, users: &BTreeMap<EdgeId, BTreeSet<FaceId>>) {
    loop {
        let ids = ctx.loop_(lid).coedges.clone();
        let n = ids.len();
        if n < 4 {
            return;
        }
        let back = |i: usize| {
            let (c, d) = (*ctx.coedge(ids[i]), *ctx.coedge(ids[(i + 1) % n]));
            if c.edge != d.edge || c.orientation == d.orientation || users[&c.edge].len() != 1 {
                return false;
            }
            let e = ctx.edge(c.edge);
            let mid = 0.5 * (e.t0 + e.t1);
            let (p, q) = (
                ctx.curve2(c.pcurve).eval(mid),
                ctx.curve2(d.pcurve).eval(mid),
            );
            p.distance(q) <= 1e-6 * (1.0 + p.u.abs().max(p.v.abs()))
        };
        let Some(i) = (0..n).find(|&i| back(i)) else {
            return;
        };
        let j = (i + 1) % n;
        ctx.loop_mut(lid).coedges = (0..n)
            .filter(|&k| k != i && k != j)
            .map(|k| ids[k])
            .collect();
    }
}

/// The kept faces' coedges by edge.
fn edge_uses(ctx: &Context, faces: &[FaceId]) -> BTreeMap<EdgeId, Vec<(CoEdgeId, FaceId)>> {
    let mut uses: BTreeMap<EdgeId, Vec<(CoEdgeId, FaceId)>> = BTreeMap::new();
    for &f in faces {
        let face = ctx.face(f);
        for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            for &cid in &ctx.loop_(*lid).coedges {
                uses.entry(ctx.coedge(cid).edge).or_default().push((cid, f));
            }
        }
    }
    uses
}

/// Whether edges `a` and `b` are the same piece of curve: the same ends (either way round) and
/// the same points between them, within `snap`.
fn edges_coincide(ctx: &Context, a: EdgeId, b: EdgeId, snap: f64) -> bool {
    let (ea, eb) = (*ctx.edge(a), *ctx.edge(b));
    if ea.v0 == ea.v1 || eb.v0 == eb.v1 {
        return false;
    }
    let (pa0, pa1) = (ctx.vertex(ea.v0).point, ctx.vertex(ea.v1).point);
    let (pb0, pb1) = (ctx.vertex(eb.v0).point, ctx.vertex(eb.v1).point);
    let ends = (pa0.distance(pb0) <= snap && pa1.distance(pb1) <= snap)
        || (pa0.distance(pb1) <= snap && pa1.distance(pb0) <= snap);
    ends && [0.25, 0.5, 0.75].into_iter().all(|k| {
        let p = ctx.curve3(eb.curve).eval(eb.t0 + (eb.t1 - eb.t0) * k);
        closest_on_edge(ctx.curve3(ea.curve), ea.t0, ea.t1, p).1 <= snap
    })
}

/// `new`, the trace over `t` of an edge that takes another's place, on the side of a seam where
/// the `old` trace is. The seam of a ball or a tube is a boundary of two faces, at `u` = 0 of
/// one and 2 pi of the other, and the projection gives either. Only a trace along the seam can
/// be on the wrong side, and that one is straight in uv. `None` if it isn't.
fn trace_on_branch(
    new: Curve2,
    t: (f64, f64),
    old: &Curve2,
    old_t: (f64, f64),
    surface: &Surface,
) -> Option<Curve2> {
    if !periodic_u(surface) {
        return Some(new);
    }
    let tau = std::f64::consts::TAU;
    let at = |k: f64| new.eval(t.0 + (t.1 - t.0) * k);
    let turns = ((old.eval(0.5 * (old_t.0 + old_t.1)).u - at(0.5).u) / tau).round();
    if turns == 0.0 {
        return Some(new);
    }
    let (q0, q1) = (at(0.0), at(1.0));
    let straight = [0.25, 0.5, 0.75]
        .iter()
        .all(|&k| (at(k) - q0.lerp(q1, k)).length() <= 1e-9);
    if !straight {
        return None;
    }
    // as a line over the edge's own parameter
    let slope = (q1 - q0) * (1.0 / (t.1 - t.0));
    let start = q0 - slope * t.0 + Point2::new(turns * tau, 0.0);
    Some(Curve2::line(start, start + slope))
}

/// Give the edge `a` the place of its coincident twin `b` in `users` (`b`'s coedges): the ends
/// are merged and each coedge gets `a`'s trace on its face. `false`, with nothing changed, when
/// `a` has no exact trace on one of the faces.
fn weld_twin(
    ctx: &mut Context,
    a: EdgeId,
    b: EdgeId,
    users: &[(CoEdgeId, FaceId)],
    snap: f64,
) -> bool {
    let (ea, eb) = (*ctx.edge(a), *ctx.edge(b));
    let (ca, cb) = (ctx.curve3(ea.curve).clone(), ctx.curve3(eb.curve).clone());
    let (pa0, pa1) = (ca.eval(ea.t0), ca.eval(ea.t1));
    // Closed pairs (two half circles) share both ends: the direction is decided by the ends,
    // which differ since neither edge is closed.
    let same_dir =
        pa0.distance(cb.eval(eb.t0)) <= 2.0 * snap && pa1.distance(cb.eval(eb.t1)) <= 2.0 * snap;
    let mut traces: Vec<Curve2> = Vec::new();
    for &(cid, f) in users {
        let surface = *ctx.surface(ctx.face(f).surface);
        // The twin's own trace serves when it runs along `a` at `a`'s parameter.
        let own = ctx.curve2(ctx.coedge(cid).pcurve).clone();
        let size = ca.bbox().diagonal().max(crate::tolerance::MIN_SCALE);
        let fits = same_dir
            && (0..=4).all(|k| {
                let t = ea.t0 + (ea.t1 - ea.t0) * k as f64 / 4.0;
                let uv = own.eval(t);
                surface.eval(uv.u, uv.v).distance(ca.eval(t)) <= 1e-9 * size
            });
        if fits {
            traces.push(own);
        } else if matches!(ca, Curve3::Line(_)) {
            let Ok(pc) = pcurve_in_place_of(ctx, a, f, b, ctx.coedge(cid).pcurve) else {
                return false;
            };
            traces.push(ctx.curve2(pc).clone());
        } else if let Some(trace) = edge_trace_on_surface(ctx, a, &surface)
            .and_then(|new| trace_on_branch(new, (ea.t0, ea.t1), &own, (eb.t0, eb.t1), &surface))
        {
            traces.push(trace);
        } else {
            return false;
        }
    }
    let (to_v0, to_v1) = if same_dir {
        (ea.v0, ea.v1)
    } else {
        (ea.v1, ea.v0)
    };
    let ids: Vec<EdgeId> = ctx.edges().map(|(id, _)| id).collect();
    let root = |v: VertexId| {
        if v == eb.v0 {
            to_v0
        } else if v == eb.v1 {
            to_v1
        } else {
            v
        }
    };
    for id in ids {
        let e = ctx.edge_mut(id);
        (e.v0, e.v1) = (root(e.v0), root(e.v1));
    }
    for (&(cid, _), trace) in users.iter().zip(traces) {
        let pcurve = ctx.add_curve2(trace);
        let c = ctx.coedge_mut(cid);
        c.edge = a;
        c.pcurve = pcurve;
        if !same_dir {
            c.orientation = match c.orientation {
                Orientation::Forward => Orientation::Reverse,
                Orientation::Reverse => Orientation::Forward,
            };
        }
    }
    true
}

/// Join the operands' coincident edges that the kept faces use once each (spec §9): a rim of
/// one operand along a rim or an equator of the other is one edge of the result, but no cut runs
/// there to say so. Only edges that would leave the result open are joined.
fn weld_open_twins(ctx: &mut Context, faces: &[FaceId], snap: f64) {
    let uses = edge_uses(ctx, faces);
    let open: Vec<EdgeId> = uses
        .iter()
        .filter(|(_, u)| u.len() % 2 == 1)
        .map(|(&e, _)| e)
        .collect();
    let mut joined: BTreeSet<EdgeId> = BTreeSet::new();
    for (i, &a) in open.iter().enumerate() {
        if joined.contains(&a) {
            continue;
        }
        for &b in &open[i + 1..] {
            if !joined.contains(&b)
                && edges_coincide(ctx, a, b, snap)
                && weld_twin(ctx, a, b, &uses[&b], snap)
            {
                joined.extend([a, b]);
                break;
            }
        }
    }
}

/// Connected components of faces sharing an edge.
fn face_components(ctx: &Context, faces: &[FaceId]) -> Vec<Vec<FaceId>> {
    let mut adjacency: BTreeMap<usize, Vec<FaceId>> = BTreeMap::new();
    for &f in faces {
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
    for &f in faces {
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
    components
}

/// Join the edges of a cavity that lie along edges of another component (§9): a cone cut from a
/// sphere it is inscribed in meets it along its whole base circle. The cavity's boundary then
/// isn't separate from the outside: pairing the faces around the joined edges
/// (`split_non_manifold_edges`) gives the pieces the cut leaves. Returns whether any were joined.
fn weld_cavity_rims(
    ctx: &mut Context,
    components: &[Vec<FaceId>],
    is_void: &[bool],
    snap: f64,
) -> bool {
    let uses: Vec<BTreeMap<EdgeId, Vec<(CoEdgeId, FaceId)>>> =
        components.iter().map(|c| edge_uses(ctx, c)).collect();
    let mut joined = false;
    for (i, inner) in uses.iter().enumerate() {
        if !is_void[i] {
            continue;
        }
        for (&b, users) in inner {
            let twin = uses
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != i)
                .flat_map(|(_, u)| u.keys().copied())
                .find(|&a| a != b && edges_coincide(ctx, a, b, snap));
            if let Some(a) = twin {
                joined |= weld_twin(ctx, a, b, users, snap);
            }
        }
    }
    joined
}

/// Which of the outer shells the cavity `inner` is in: the smallest one that has it
/// inside, decided by a point of the cavity's boundary that is off the shell's.
/// (Not by bounding boxes: a tilted ball's is that of sample points, a little too small, and the
/// cavity of a box near its surface was dropped without an error.)
fn solid_around_cavity(
    ctx: &Context,
    outers: &[(ShellId, f64)],
    inner: ShellId,
    tol: &Tolerance,
) -> Result<Option<usize>> {
    if outers.len() == 1 {
        return Ok(Some(0));
    }
    let mut points: Vec<Point3> = Vec::new();
    for &f in &ctx.shell(inner).faces {
        for e in face_boundary_edges(ctx, f) {
            let e = ctx.edge(e);
            for k in [0.5, 0.25, 0.75, 0.0] {
                points.push(ctx.curve3(e.curve).eval(e.t0 + (e.t1 - e.t0) * k));
            }
        }
    }
    let mut order: Vec<usize> = (0..outers.len()).collect();
    order.sort_by(|&i, &j| outers[i].1.total_cmp(&outers[j].1));
    for i in order {
        let faces = &ctx.shell(outers[i].0).faces;
        for &p in points.iter().take(64) {
            match pis::classify_shell(p, ctx, faces, tol)? {
                Containment::OnBoundary => continue,
                Containment::Inside => return Ok(Some(i)),
                Containment::Outside => break,
            }
        }
    }
    Ok(None)
}

fn reassemble(
    mut ctx: Context,
    faces: Vec<FaceId>,
    snap: f64,
    tol: &Tolerance,
) -> Result<(Context, SolidSetId)> {
    if faces.is_empty() {
        let set = ctx.add_solid_set(Vec::new(), 0);
        return Ok((ctx, set));
    }
    drop_slit_loops(&mut ctx, &faces);
    insert_touch_vertices(&mut ctx, &faces, tol);
    weld_open_twins(&mut ctx, &faces, snap);
    split_non_manifold_edges(&mut ctx, &faces)?;
    // Where two solids touch along a line, each now has its own copy of it, and in a face the
    // line runs through that copy is a slit.
    drop_slit_loops(&mut ctx, &faces);

    // Every edge referenced by the new faces must have exactly two coedges.
    let mut edge_coedges: BTreeMap<usize, usize> = BTreeMap::new();
    let mut edge_faces: BTreeMap<usize, Vec<FaceId>> = BTreeMap::new();
    for &f in &faces {
        let face = ctx.face(f);
        for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            for &cid in &ctx.loop_(*lid).coedges {
                let e = ctx.coedge(cid).edge.0;
                *edge_coedges.entry(e).or_insert(0) += 1;
                let users = edge_faces.entry(e).or_default();
                if !users.contains(&f) {
                    users.push(f);
                }
            }
        }
    }
    let bad: Vec<(usize, usize)> = edge_coedges
        .iter()
        .filter(|(_, c)| **c != 2)
        .map(|(e, c)| (*e, *c))
        .collect();
    if let Some(&(e, count)) = bad.first() {
        return topology(format!(
            "open result: edge {e} has {count} coedges{}",
            describe_bad_edge(&ctx, e, &edge_faces[&e], bad.len())
        ));
    }

    let mut components = face_components(&ctx, &faces);
    let is_void: Vec<bool> = components
        .iter()
        .map(|comp| component_volume(&ctx, comp) < 0.0)
        .collect();
    if is_void.contains(&true) {
        // Kept only if the result stays closed: otherwise the cavity is left as it is.
        let mut trial = ctx.clone();
        if weld_cavity_rims(&mut trial, &components, &is_void, snap)
            && split_non_manifold_edges(&mut trial, &faces).is_ok()
            && edge_uses(&trial, &faces).values().all(|u| u.len() == 2)
        {
            ctx = trial;
            components = face_components(&ctx, &faces);
        }
    }

    // Shell sign from the divergence-theorem volume.
    let mut outers: Vec<(ShellId, f64)> = Vec::new();
    let mut inners: Vec<ShellId> = Vec::new();
    for comp in &components {
        let vol = component_volume(&ctx, comp);
        let shell = ctx.add_shell(comp.clone(), vol >= 0.0);
        if vol >= 0.0 {
            outers.push((shell, vol));
        } else {
            inners.push(shell);
        }
    }

    let mut voids: Vec<Vec<ShellId>> = vec![Vec::new(); outers.len()];
    for &inner in &inners {
        let Some(owner) = solid_around_cavity(&ctx, &outers, inner, tol)? else {
            return topology("a cavity of the result lies in none of its solids");
        };
        voids[owner].push(inner);
    }
    let mut solids = Vec::new();
    for ((shell, _), voids) in outers.iter().zip(voids) {
        solids.push(ctx.add_solid(*shell, voids));
    }
    let set = ctx.add_solid_set(solids, 0);
    Ok((ctx, set))
}

/// Smallest uv-polygon area treated as non-degenerate: 1e-15 for loops whose
/// uv bounding box has unit area or more (the historical absolute value), and
/// proportionally smaller for smaller loops, so a face a few 1e-8 across is not
/// dropped as a zero-area region.
fn uv_area_eps(pts: &[Point2]) -> f64 {
    let Some(first) = pts.first() else {
        return 0.0;
    };
    let (mut lo, mut hi) = (*first, *first);
    for p in pts {
        lo = Point2::new(lo.u.min(p.u), lo.v.min(p.v));
        hi = Point2::new(hi.u.max(p.u), hi.v.max(p.v));
    }
    1e-15 * ((hi.u - lo.u) * (hi.v - lo.v)).min(1.0)
}

/// The signed volume a closed component of faces encloses, by the divergence theorem: a third
/// of the flux of `p - c` through its faces. Only its sign is used (a shell or a void), but the
/// sign must be right wherever the component is: `c` is the component's own centre, since
/// from a far origin the faces' errors are multiplied by the distance and swamp the volume.
fn component_volume(ctx: &Context, faces: &[FaceId]) -> f64 {
    let mut bbox = Aabb::empty();
    for &f in faces {
        bbox = bbox.union(&ctx.face_bbox(f));
    }
    let centre = bbox.min.lerp(bbox.max, 0.5);
    faces.iter().map(|&f| face_flux(ctx, f, centre) / 3.0).sum()
}

/// The flux of `p - centre` through a face, along its outward normal. The face's region is
/// integrated in uv by Green's theorem, `∬ F du dv = ∮ (∫ F du) dv`, over its loops' sampled
/// outlines, with a Gauss rule across.
fn face_flux(ctx: &Context, f: FaceId, centre: Point3) -> f64 {
    // 5-point Gauss-Legendre on [-1, 1]
    const GAUSS: [(f64, f64); 5] = [
        (-0.906_179_845_938_664, 0.236_926_885_056_189_1),
        (-0.538_469_310_105_683, 0.478_628_670_499_366_5),
        (0.0, 0.568_888_888_888_888_9),
        (0.538_469_310_105_683, 0.478_628_670_499_366_5),
        (0.906_179_845_938_664, 0.236_926_885_056_189_1),
    ];
    let face = ctx.face(f);
    let surface = ctx.surface(face.surface);
    let flux_density = |u: f64, v: f64| {
        // no normal at a pole or an apex: no area there either
        surface.normal(u, v).map_or(0.0, |n| {
            let jac = surface.du(u, v).cross(surface.dv(u, v)).length();
            (surface.eval(u, v) - centre).dot(n) * jac
        })
    };
    let planar = planar_surface(surface).is_some();
    let mut flux = 0.0;
    for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
        let pts = loop_points_uv(ctx, *lid);
        let area = polygon_area(&pts);
        if area.abs() <= uv_area_eps(&pts) {
            continue;
        }
        let through = if planar {
            flux_density(pts[0].u, pts[0].v) * area.abs()
        } else {
            let u0 = pts[0].u;
            let mut sum = 0.0;
            for (i, &p) in pts.iter().enumerate() {
                let q = pts[(i + 1) % pts.len()];
                let (half, v) = (0.5 * (0.5 * (p.u + q.u) - u0), 0.5 * (p.v + q.v));
                let across: f64 = GAUSS
                    .iter()
                    .map(|&(x, w)| w * flux_density(u0 + half * (1.0 + x), v))
                    .sum();
                sum += half * across * (q.v - p.v);
            }
            sum * area.signum()
        };
        flux += if ctx.loop_(*lid).is_outer {
            through
        } else {
            -through
        };
    }
    match face.sense {
        FaceSense::Aligned => flux,
        FaceSense::AntiAligned => -flux,
    }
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

fn sample_region_candidates(outer: &[Point2], holes: &[Vec<Point2>]) -> Vec<Point2> {
    if outer.len() < 3 {
        return Vec::new();
    }
    let mut vs: Vec<f64> = outer.iter().map(|p| p.v).collect();
    for h in holes {
        vs.extend(h.iter().map(|p| p.v));
    }
    vs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    vs.dedup();
    if vs.len() < 2 {
        return Vec::new();
    }
    let tol = Tolerance::default();
    let contours: Vec<Vec<Point2>> = std::iter::once(outer.to_vec())
        .chain(holes.iter().cloned())
        .collect();
    let (mut u_lo, mut u_hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in outer {
        u_lo = u_lo.min(p.u);
        u_hi = u_hi.max(p.u);
    }
    let u_extent = (u_hi - u_lo).max(crate::tolerance::MIN_SCALE);
    let v_extent = (vs[vs.len() - 1] - vs[0]).max(crate::tolerance::MIN_SCALE);
    let mut found: Vec<(f64, Point2)> = Vec::new();
    for w in vs.windows(2) {
        let v = 0.5 * (w[0] + w[1]);
        let mut xs = Vec::new();
        for contour in &contours {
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
                // The middle of the span first; the quarter points are fallbacks
                // (the middle can lie on the other solid's boundary, as a face
                // half way round a cylinder does for a tangent cylinder).
                for (rank, frac) in [0.5, 0.25, 0.75].into_iter().enumerate() {
                    let p = Point2::new(pair[0] + frac * (pair[1] - pair[0]), v);
                    if !matches!(
                        pip2d::classify_sampled(p, &contours, &tol),
                        Ok(Containment::Inside)
                    ) {
                        continue;
                    }
                    // Prefer the sample farthest from every contour. Thin lobes
                    // otherwise put the scanline midpoint right on a corner, where
                    // PIS can misclassify a point that is actually interior.
                    // Distances in the uv box scaled to a unit square: u is an angle
                    // and v a length on an angular surface, so a raw Euclidean
                    // distance favours whichever axis has the smaller unit.
                    let mut clearance = f64::INFINITY;
                    let norm = |q: Point2| Point2::new(q.u / u_extent, q.v / v_extent);
                    for contour in &contours {
                        for i in 0..contour.len() {
                            let a = contour[i];
                            let b = contour[(i + 1) % contour.len()];
                            clearance =
                                clearance.min(point_segment_distance(norm(p), norm(a), norm(b)));
                        }
                    }
                    // Off-centre points rank below every centred one.
                    let key = if rank == 0 {
                        clearance
                    } else {
                        clearance * 1e-6
                    };
                    found.push((key, p));
                }
            }
        }
    }
    // Farthest from every contour first; the rest are fallbacks for a sample
    // that happens to lie on the other solid's boundary.
    found.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    found.into_iter().map(|(_, p)| p).collect()
}

fn sample_region(outer: &[Point2], holes: &[Vec<Point2>]) -> Option<Point2> {
    sample_region_candidates(outer, holes).into_iter().next()
}

fn point_segment_distance(p: Point2, a: Point2, b: Point2) -> f64 {
    let ab = b - a;
    let len2 = ab.dot(ab);
    if len2 <= 1e-30 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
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
    // The faces are coplanar to within the snap distance, so their boxes can
    // miss each other by rounding (a rotated tool cap sits ~1e-17 off the die
    // face). A zero margin made that depend on the face's orientation.
    let (box_a, box_b) = (ctx.face_bbox(fa), ctx.face_bbox(fb));
    let margin = 1e-9
        * box_a
            .diagonal()
            .max(box_b.diagonal())
            .max(crate::tolerance::MIN_SCALE);
    if !bbox_overlap(&box_a, &box_b, margin) {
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
    let Some(uv) = project_to_surface(surf, p) else {
        return false;
    };
    // `project_uv` returns parameters even for a point far off the surface.
    // Check the actual surface distance before treating the projection as a
    // coincidence.
    let scale = ctx.face_bbox(f).diagonal().max(crate::tolerance::MIN_SCALE);
    if surf.eval(uv.u, uv.v).distance(p) > 10.0 * ctx.tolerance.eps_rel * scale {
        return false;
    }
    inside_face(ctx, f, uv)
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

/// Smallest coplanar overlap area that counts as area contact (as opposed to
/// edge or point contact): a fixed fraction of the smaller face's extent
/// squared, so the decision does not depend on the model's units.
fn positive_overlap_area(ctx: &Context, fa: FaceId, fb: FaceId) -> f64 {
    let scale = ctx
        .face_bbox(fa)
        .diagonal()
        .min(ctx.face_bbox(fb).diagonal())
        .max(crate::tolerance::MIN_SCALE);
    1e-9 * scale * scale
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
    use crate::brep::EdgeClass;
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
    fn the_reference_length_follows_the_booleans_imports_and_transforms() {
        // a 20-cube minus a box reaching z = 20 + 10: the scene is [0, 20]^2 x [0, 30]
        let (ctx, a, b) = merged_cube_box((5.0, 5.0, 20.0), Mat4::translation(0.0, 0.0, 10.0));
        assert_eq!(ctx.reference_length, 0.0);
        let (ctx, set) = boolean(ctx, a, b, BoolOp::Difference).unwrap();
        let scene = (20.0f64 * 20.0 + 20.0 * 20.0 + 30.0 * 30.0).sqrt();
        assert!((ctx.reference_length - scene).abs() <= 1e-12 * scene);
        // the result's own box is smaller; the snap length keeps the scene's
        assert!(ctx.solid_set_bbox(set).diagonal() < scene);
        assert!((ctx.vertex_snap_length(set) - 1e-6 * scene).abs() <= 1e-18 * scene);
        // an import keeps the larger reference
        let mut outer = Context::new(Tolerance::default());
        let map = outer.import_context(&ctx);
        assert_eq!(outer.reference_length, ctx.reference_length);
        // a uniform scale scales it; a rotation keeps it
        let set = map.solid_set(set);
        outer
            .transform_set(set, &Mat4::scaling(2.0, 2.0, 2.0))
            .unwrap();
        assert!((outer.reference_length - 2.0 * scene).abs() <= 1e-12 * scene);
        outer.transform_set(set, &Mat4::rotation_z(0.4)).unwrap();
        assert!((outer.reference_length - 2.0 * scene).abs() <= 1e-12 * scene);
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

    /// Cuboids as separate solids, combined into one solid set per call.
    fn solid_set_of_cubes(ctx: &mut Context, cubes: &[(f64, f64)]) -> SolidSetId {
        let mut solids = Vec::new();
        for &(size, x) in cubes {
            let set = build_cuboid(ctx, size, size, size, Mat4::translation(x, 0.0, 0.0)).unwrap();
            solids.extend(ctx.solid_set(set).solids.iter().copied());
        }
        ctx.add_solid_set(solids, 0)
    }

    fn set_volume(ctx: &mut Context, set: SolidSetId) -> (usize, f64) {
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = mesh_solid_set(ctx, set, &MeshParams::default()).unwrap();
        assert!(mesh.is_watertight() && mesh.is_manifold());
        (ctx.solid_set(set).solids.len(), mesh.volume())
    }

    /// Run the no-op guard as if the boolean had returned operand A unchanged.
    fn unchanged_difference_guard(a_size: f64, b: (f64, f64)) -> Result<()> {
        let mut ctx = Context::new(Tolerance::default());
        let a = solid_set_of_cubes(&mut ctx, &[(a_size, 0.0)]);
        let b = solid_set_of_cubes(&mut ctx, &[b]);
        ctx.rebuild_indices();
        let before = shape_counts(&ctx, a);
        ensure_not_silent_noop(&mut ctx, b, a, BoolOp::Difference, before)
    }

    #[test]
    fn guard_rejects_an_unchanged_result_when_the_tool_is_inside() {
        // B's vertices (4..6, 2, 2) etc. lie strictly inside A.
        let err = unchanged_difference_guard(10.0, (2.0, 4.0)).unwrap_err();
        assert!(
            err.to_string().contains("had no effect"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn guard_allows_legitimate_no_ops() {
        // Tool outside, touching a face, and touching along a face region:
        // no vertex strictly inside A.
        for tool in [(10.0, 100.0), (10.0, 10.0), (2.0, 10.0)] {
            let r = unchanged_difference_guard(10.0, tool);
            assert!(r.is_ok(), "tool {tool:?} wrongly rejected: {r:?}");
        }
    }

    #[test]
    fn guard_ignores_union_and_intersection() {
        let mut ctx = Context::new(Tolerance::default());
        let a = solid_set_of_cubes(&mut ctx, &[(10.0, 0.0)]);
        let b = solid_set_of_cubes(&mut ctx, &[(2.0, 4.0)]);
        ctx.rebuild_indices();
        let before = shape_counts(&ctx, a);
        for op in [BoolOp::Union, BoolOp::Intersection] {
            assert!(ensure_not_silent_noop(&mut ctx, b, a, op, before).is_ok());
        }
    }

    #[test]
    fn real_differences_pass_the_guard() {
        // Notch (changes topology), outside tool, touching tool, containing tool.
        for (tool, volume) in [
            ((2.0, 4.0), 1000.0 - 8.0),
            ((10.0, 100.0), 1000.0),
            ((10.0, 10.0), 1000.0),
        ] {
            let mut ctx = Context::new(Tolerance::default());
            let a = solid_set_of_cubes(&mut ctx, &[(10.0, 0.0)]);
            let b = solid_set_of_cubes(&mut ctx, &[tool]);
            let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Difference)
                .unwrap_or_else(|e| panic!("tool {tool:?}: {e}"));
            let (_, v) = set_volume(&mut ctx, set);
            assert!((v - volume).abs() < 1e-6 * volume, "tool {tool:?}: {v}");
        }
    }

    #[test]
    fn disjoint_solids_are_not_run_through_the_pipeline() {
        let mut ctx = Context::new(Tolerance::default());
        let a = solid_set_of_cubes(&mut ctx, &[(10.0, 0.0), (10.0, 100.0)]);
        let b = solid_set_of_cubes(&mut ctx, &[(10.0, 200.0)]);
        let faces_before = ctx.faces().count();
        let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Union).unwrap();
        // No face was split, created or copied: the operands are passed through.
        assert_eq!(ctx.faces().count(), faces_before);
        let (solids, volume) = set_volume(&mut ctx, set);
        assert_eq!(solids, 3);
        assert!((volume - 3000.0).abs() < 1e-9);
    }

    #[test]
    fn partitioned_difference_only_cuts_the_overlapping_group() {
        let mut ctx = Context::new(Tolerance::default());
        let a = solid_set_of_cubes(&mut ctx, &[(10.0, 0.0), (10.0, 100.0)]);
        // One subtractor overlaps the first cube, one is far from everything.
        let b = solid_set_of_cubes(&mut ctx, &[(10.0, 5.0), (10.0, 300.0)]);
        let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Difference).unwrap();
        let (solids, volume) = set_volume(&mut ctx, set);
        assert_eq!(solids, 2);
        assert!((volume - 1500.0).abs() < 1e-6 * 1500.0, "volume {volume}");
    }

    #[test]
    fn partitioned_intersection_drops_unmatched_solids() {
        let mut ctx = Context::new(Tolerance::default());
        let a = solid_set_of_cubes(&mut ctx, &[(10.0, 0.0), (10.0, 100.0)]);
        let b = solid_set_of_cubes(&mut ctx, &[(10.0, 5.0), (10.0, 300.0)]);
        let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Intersection).unwrap();
        let (solids, volume) = set_volume(&mut ctx, set);
        assert_eq!(solids, 1);
        assert!((volume - 500.0).abs() < 1e-6 * 500.0, "volume {volume}");
    }

    #[test]
    fn partitioned_union_merges_only_the_overlapping_group() {
        let mut ctx = Context::new(Tolerance::default());
        let a = solid_set_of_cubes(&mut ctx, &[(10.0, 0.0), (10.0, 100.0)]);
        let b = solid_set_of_cubes(&mut ctx, &[(10.0, 5.0), (10.0, 300.0)]);
        let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Union).unwrap();
        let (solids, volume) = set_volume(&mut ctx, set);
        // (cube0 U cube@5) is one solid of volume 1500, plus two untouched cubes.
        assert_eq!(solids, 3);
        assert!((volume - 3500.0).abs() < 1e-6 * 3500.0, "volume {volume}");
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

    #[test]
    fn plane_cylinder_section_is_a_circle() {
        let plane = Plane {
            p0: Point3::new(0.0, 0.0, 5.0),
            u_dir: Point3::new(1.0, 0.0, 0.0),
            v_dir: Point3::new(0.0, 1.0, 0.0),
        };
        let cyl = Cylinder {
            p0: Point3::ZERO,
            axis: Point3::new(0.0, 0.0, 1.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            radius: 3.0,
        };
        let e = plane_cylinder_ellipse(&plane, &cyl).unwrap();
        assert!((e.a - 3.0).abs() < 1e-9 && (e.b - 3.0).abs() < 1e-9);
        assert!((e.center.z - 5.0).abs() < 1e-9);
    }

    #[test]
    fn plane_sphere_section_is_a_circle() {
        let plane = Plane {
            p0: Point3::new(0.0, 0.0, 3.0),
            u_dir: Point3::new(1.0, 0.0, 0.0),
            v_dir: Point3::new(0.0, 1.0, 0.0),
        };
        let sphere = crate::geom::Sphere {
            center: Point3::ZERO,
            axis: Point3::new(0.0, 0.0, 1.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            radius: 5.0,
        };
        let e = plane_sphere_ellipse(&plane, &sphere).unwrap();
        assert!((e.a - 4.0).abs() < 1e-9 && (e.b - 4.0).abs() < 1e-9);
        assert!((e.center.z - 3.0).abs() < 1e-9);
    }

    #[test]
    fn plane_cone_section_is_an_ellipse() {
        let plane = Plane {
            p0: Point3::new(0.0, 0.0, 5.0),
            u_dir: Point3::new(1.0, 0.0, 0.0),
            v_dir: Point3::new(0.0, 1.0, 0.0),
        };
        let cone = crate::geom::Cone {
            apex: Point3::new(0.0, 0.0, 10.0),
            axis: Point3::new(0.0, 0.0, -1.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            half_angle: (3.0_f64 / 10.0).atan(),
        };
        let e = plane_cone_ellipse(&plane, &cone).unwrap();
        assert!((e.a - 1.5).abs() < 1e-7 && (e.b - 1.5).abs() < 1e-7);
        assert!(e.a >= e.b);
    }

    /// A plane perpendicular to a sphere's or a cone's axis, in an oblique frame: the
    /// normal and the axis are parallel only up to rounding, so `n x axis` is noise.
    /// The section must still lie in the plane and on the surface (the grid's
    /// `box:sphere:*:overlap:rotate`, backlog G-1).
    #[test]
    fn plane_sections_perpendicular_to_an_oblique_axis_stay_on_both_surfaces() {
        let m = Mat4::rotation_axis(Point3::new(1.0, 2.0, 3.0), 0.7).unwrap();
        let (ex, ey, ez) = (m.axis_x(), m.axis_y(), m.axis_z());
        let plane = Plane {
            p0: m.transform_point(Point3::new(0.0, 0.0, 0.33)),
            u_dir: ex,
            v_dir: ey,
        };
        let n = plane.normal();
        let sphere = crate::geom::Sphere {
            center: m.transform_point(Point3::ZERO),
            axis: ez,
            ref_dir: ex,
            radius: 0.5,
        };
        let cone = crate::geom::Cone {
            apex: m.transform_point(Point3::new(0.0, 0.0, 1.0)),
            axis: -ez,
            ref_dir: ex,
            half_angle: 0.4,
        };
        let e = plane_sphere_ellipse(&plane, &sphere).unwrap();
        for k in 0..16 {
            let p = e.eval(std::f64::consts::TAU * k as f64 / 16.0);
            assert!(
                (p - plane.p0).dot(n).abs() < 1e-14,
                "sphere section leaves the plane"
            );
            assert!(
                (p.distance(sphere.center) - 0.5).abs() < 1e-14,
                "and the sphere"
            );
        }
        let e = plane_cone_ellipse(&plane, &cone).unwrap();
        for k in 0..16 {
            let p = e.eval(std::f64::consts::TAU * k as f64 / 16.0);
            assert!(
                (p - plane.p0).dot(n).abs() < 1e-14,
                "cone section leaves the plane"
            );
            let q = p - cone.apex;
            let along = q.dot(cone.axis);
            let off = (q - cone.axis * along).length();
            assert!(
                (off - along * cone.half_angle.tan()).abs() < 1e-12,
                "and the cone"
            );
        }
    }

    #[test]
    fn cylinder_cut_in_two_is_two_watertight_solids() {
        let mut ctx = Context::new(Tolerance::default());
        let cyl =
            crate::compiler::build_cylinder_exact(&mut ctx, 5.0, 20.0, Mat4::identity()).unwrap();
        let block = build_cuboid(
            &mut ctx,
            20.0,
            20.0,
            2.0,
            Mat4::translation(-10.0, -10.0, 9.0),
        )
        .unwrap();
        let (mut ctx, set) = boolean(ctx, cyl, block, BoolOp::Difference).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        assert_eq!(ctx.solid_set(set).solids.len(), 2);
        let params = MeshParams::defaults_for(&ctx.solid_set_bbox(set));
        let mesh = mesh_solid_set(&ctx, set, &params).unwrap();
        assert!(mesh.is_watertight() && mesh.is_manifold());
        let expected = std::f64::consts::PI * 25.0 * 18.0;
        assert!((mesh.volume() - expected).abs() / expected < 0.01);
    }

    #[test]
    fn plane_curved_pcurves_round_trip() {
        let plane = Plane {
            p0: Point3::new(0.0, 0.0, 5.0),
            u_dir: Point3::new(1.0, 0.0, 0.0),
            v_dir: Point3::new(0.0, 1.0, 0.0),
        };
        let cyl = Cylinder {
            p0: Point3::ZERO,
            axis: Point3::new(0.0, 0.0, 1.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            radius: 3.0,
        };
        let sphere = crate::geom::Sphere {
            center: Point3::ZERO,
            axis: Point3::new(0.0, 0.0, 1.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            radius: 5.0,
        };
        let cone = crate::geom::Cone {
            apex: Point3::new(0.0, 0.0, 10.0),
            axis: Point3::new(0.0, 0.0, -1.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            half_angle: (3.0_f64 / 10.0).atan(),
        };
        let cases: Vec<(Ellipse3, ProjectSurface, ProjectSurface)> = vec![
            (
                plane_cylinder_ellipse(&plane, &cyl).unwrap(),
                ProjectSurface::Plane(plane),
                ProjectSurface::Cylinder(cyl),
            ),
            (
                {
                    let p = Plane {
                        p0: Point3::new(0.0, 0.0, 3.0),
                        u_dir: Point3::new(1.0, 0.0, 0.0),
                        v_dir: Point3::new(0.0, 1.0, 0.0),
                    };
                    plane_sphere_ellipse(&p, &sphere).unwrap()
                },
                ProjectSurface::Plane(Plane {
                    p0: Point3::new(0.0, 0.0, 3.0),
                    u_dir: Point3::new(1.0, 0.0, 0.0),
                    v_dir: Point3::new(0.0, 1.0, 0.0),
                }),
                ProjectSurface::Sphere(sphere),
            ),
            (
                plane_cone_ellipse(
                    &Plane {
                        p0: Point3::new(0.0, 0.0, 5.0),
                        u_dir: Point3::new(1.0, 0.0, 0.0),
                        v_dir: Point3::new(0.0, 1.0, 0.0),
                    },
                    &cone,
                )
                .unwrap(),
                ProjectSurface::Plane(plane),
                ProjectSurface::Cone(cone),
            ),
        ];
        for (ellipse, pa, pb) in cases {
            let curve = SsiCurve3 {
                kind: SsiKind::Ellipse(ellipse),
                t0: 0.0,
                t1: std::f64::consts::TAU,
            };
            for k in 0..=16 {
                let t = std::f64::consts::TAU * k as f64 / 16.0;
                let p = curve.eval(t);
                for surf in [pa, pb] {
                    let uv = Curve2::Ssi(SsiPcurve2 {
                        surface: surf,
                        curve,
                    })
                    .eval(t);
                    let q = match surf {
                        ProjectSurface::Plane(s) => s.p0 + s.u_dir * uv.u + s.v_dir * uv.v,
                        ProjectSurface::Cylinder(c) => {
                            c.p0 + c.ref_dir * (c.radius * uv.u.cos())
                                + c.axis.cross(c.ref_dir) * (c.radius * uv.u.sin())
                                + c.axis * uv.v
                        }
                        ProjectSurface::Cone(c) => {
                            let k = c.half_angle.tan();
                            c.apex
                                + c.axis * uv.v
                                + c.ref_dir * (uv.v * k * uv.u.cos())
                                + c.axis.cross(c.ref_dir) * (uv.v * k * uv.u.sin())
                        }
                        ProjectSurface::Sphere(s) => {
                            s.center
                                + s.ref_dir * (s.radius * uv.v.cos() * uv.u.cos())
                                + s.axis.cross(s.ref_dir) * (s.radius * uv.v.cos() * uv.u.sin())
                                + s.axis * (s.radius * uv.v.sin())
                        }
                        ProjectSurface::LineWall(w) => {
                            let q2 = w.p0 + (w.p1 - w.p0) * uv.u;
                            w.origin + w.u_dir * q2.u + w.v_dir * q2.v + w.dir * uv.v
                        }
                        ProjectSurface::EllipseWall(w) => {
                            let (ex, ey) = w.ellipse.axes();
                            let p2 = w.ellipse.center
                                + ex * (w.ellipse.rx * uv.u.cos())
                                + ey * (w.ellipse.ry * uv.u.sin());
                            w.origin + w.u_dir * p2.u + w.v_dir * p2.v + w.dir * uv.v
                        }
                        ProjectSurface::ArcWall(w) => {
                            let c = w.cylinder();
                            c.p0 + c.ref_dir * (c.radius * uv.u.cos())
                                + c.axis.cross(c.ref_dir) * (c.radius * uv.u.sin())
                                + c.axis * uv.v
                        }
                        ProjectSurface::Torus(t) => Surface::Torus(t).eval(uv.u, uv.v),
                        ProjectSurface::BezierWall(w) => {
                            let p2 = w.profile.eval(uv.u);
                            w.origin + w.u_dir * p2.u + w.v_dir * p2.v + w.dir * uv.v
                        }
                        ProjectSurface::Nurbs(n) => n.eval(uv.u, uv.v),
                    };
                    assert!(q.distance(p) < 1e-8, "pcurve round-trip failed");
                }
            }
        }
    }

    #[test]
    fn a_plane_section_of_an_ellipsoid_lies_on_both() {
        let rot = Mat4::rotation_axis(Point3::new(1.0, 2.0, 3.0), 0.7).unwrap();
        for s in [1e-3, 1.0, 1e3] {
            for m in [
                Mat4::scaling(1.0, 1.3, 0.7),
                Mat4::scaling(1.0, 1.3, 0.7) * rot,
            ] {
                let sphere = Surface::Sphere(crate::geom::Sphere {
                    center: Point3::new(0.1, -0.2, 0.05) * s,
                    axis: Point3::new(0.0, 0.0, 1.0),
                    ref_dir: Point3::new(1.0, 0.0, 0.0),
                    radius: 0.9 * s,
                });
                let Surface::Nurbs(e) = sphere.transformed(&m).unwrap().0 else {
                    panic!()
                };
                let n = Point3::new(1.0, 1.0, 0.0).normalize().unwrap();
                let plane = Plane {
                    p0: n * (0.15 * s),
                    u_dir: Point3::new(0.0, 0.0, 1.0),
                    v_dir: Point3::new(0.0, 0.0, 1.0).cross(n),
                };
                let ell = plane_ellipsoid_ellipse(&plane, &e).unwrap();
                for k in 0..64 {
                    let p = ell.eval(std::f64::consts::TAU * k as f64 / 64.0);
                    assert!(e.implicit(p).abs() <= 1e-12, "{}", e.implicit(p));
                    assert!((p - plane.p0).dot(n).abs() <= 1e-12 * s);
                }
            }
        }
    }

    /// Gap 4 run 1, decision 7: an ellipsoid minus an unscaled box that takes everything
    /// above `z = z0`, under each map of a sphere, at 3 scales. The remainder is the unit
    /// sphere minus the cap beyond the pulled-back plane, times `|det|`.
    #[test]
    fn an_ellipsoid_minus_an_unscaled_box_is_a_capped_ellipsoid() {
        use crate::compiler::{build_cuboid, build_sphere_exact};
        let rot = Mat4::rotation_axis(Point3::new(1.0, 2.0, 3.0), 0.7).unwrap();
        let mut shear = Mat4::identity();
        shear.0[4] = 0.4;
        shear.0[9] = -0.3;
        let maps = [
            ("scale", Mat4::scaling(1.0, 1.3, 0.7)),
            ("rotate-scale", Mat4::scaling(1.0, 1.3, 0.7) * rot),
            ("shear", shear * Mat4::scaling(0.8, 1.1, 1.0)),
        ];
        for s in [1e-3, 1.0, 1e3] {
            for (name, m) in maps {
                let r = 0.9 * s;
                let z0 = 0.17 * s;
                let mut ctx = Context::new(Tolerance::default());
                let a = build_sphere_exact(&mut ctx, r, m).unwrap();
                let b = build_cuboid(
                    &mut ctx,
                    4.0 * s,
                    4.0 * s,
                    2.0 * s,
                    Mat4::translation(-2.0 * s, -2.0 * s, z0),
                )
                .unwrap();
                let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Difference).unwrap();
                ctx.rebuild_indices();
                ctx.validate_set(set).unwrap();
                assert_eq!(ctx.solid_set(set).solids.len(), 1, "{name} {s}");
                let params = MeshParams::defaults_for(&ctx.solid_set_bbox(set));
                let mesh = mesh_solid_set(&ctx, set, &params).unwrap();
                assert!(mesh.is_watertight() && mesh.is_manifold(), "{name} {s}");
                // the plane z = z0 in the unit sphere's frame: (L^T e_z) . q = z0, L = r M
                let lt = Point3::new(m.axis_x().z, m.axis_y().z, m.axis_z().z) * r;
                let delta = z0 / lt.length();
                let cap = std::f64::consts::PI * (1.0 - delta).powi(2) * (2.0 + delta) / 3.0;
                let det = crate::geom::AffineInfo::of(&m).det.abs() * r.powi(3);
                let expected = det * (4.0 / 3.0 * std::f64::consts::PI - cap);
                let err = (mesh.volume() - expected).abs() / expected;
                assert!(
                    err < 0.01,
                    "{name} {s}: {} vs {expected} ({err})",
                    mesh.volume()
                );
            }
        }
    }

    #[test]
    fn sphere_sphere_numeric_intersection_is_one_solid() {
        use crate::compiler::build_sphere_exact;
        let mut ctx = Context::new(Tolerance::default());
        let a = build_sphere_exact(&mut ctx, 8.0, Mat4::identity()).unwrap();
        let b = build_sphere_exact(&mut ctx, 4.0, Mat4::translation(1.0, 2.5, 3.0)).unwrap();
        let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Intersection).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        assert_eq!(ctx.solid_set(set).solids.len(), 1);
        let params = MeshParams::defaults_for(&ctx.solid_set_bbox(set));
        let mesh = mesh_solid_set(&ctx, set, &params).unwrap();
        assert!(mesh.is_watertight() && mesh.is_manifold());
        assert!(
            mesh.quality().triangle_count < 10_000,
            "sphere-sphere triangle count {} should stay bounded",
            mesh.quality().triangle_count
        );
        let d = 16.25_f64.sqrt();
        let expected =
            std::f64::consts::PI * (12.0 - d).powi(2) * (d * d + 24.0 * d - 48.0) / (12.0 * d);
        assert!(
            (mesh.volume() - expected).abs() / expected < 0.01,
            "volume {} expected {} err {}%",
            mesh.volume(),
            expected,
            (mesh.volume() - expected).abs() / expected * 100.0
        );
        let bbox = mesh.bbox();
        assert!((bbox.min.x + 3.0).abs() < 1e-6);
        assert!((bbox.min.y + 1.5).abs() < 1e-6);
        assert!((bbox.min.z + 1.0).abs() < 1e-6);
        assert!((bbox.max.x - 5.0).abs() < 1e-6);
        assert!((bbox.max.y - 6.5).abs() < 1e-6);
        assert!((bbox.max.z - 7.0).abs() < 1e-6);
    }

    #[test]
    fn cube_minus_cylinder_at_top_face() {
        use crate::compiler::build_cylinder_exact;
        let mut ctx = Context::new(Tolerance::default());
        let cube = build_cuboid(&mut ctx, 20.0, 20.0, 20.0, Mat4::identity()).unwrap();
        let cyl =
            build_cylinder_exact(&mut ctx, 3.0, 5.0, Mat4::translation(10.0, 10.0, 15.0)).unwrap();
        let (mut ctx, set) = boolean(ctx, cube, cyl, BoolOp::Difference).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        assert!(mesh.is_watertight() && mesh.is_manifold());
        let expected = 8000.0 - 45.0 * std::f64::consts::PI;
        assert!((mesh.volume() - expected).abs() / expected < 0.01);

        let result_faces = ctx.faces_of_set(set);
        let mut plane_cylinder = 0;
        let mut cylinder_cylinder = 0;
        for e in ctx.edges_of_set(set) {
            let faces: Vec<_> = ctx
                .faces_of_edge(e)
                .iter()
                .copied()
                .filter(|f| result_faces.contains(f))
                .collect();
            if faces.len() != 2 {
                continue;
            }
            let a = ctx.surface(ctx.face(faces[0]).surface);
            let b = ctx.surface(ctx.face(faces[1]).surface);
            let plane_cyl = (matches!(a, Surface::Plane(_)) && matches!(b, Surface::Cylinder(_)))
                || (matches!(a, Surface::Cylinder(_)) && matches!(b, Surface::Plane(_)));
            let cyl_cyl = matches!(a, Surface::Cylinder(_)) && matches!(b, Surface::Cylinder(_));
            if plane_cyl {
                assert!(
                    ctx.edge(e).class.is_feature(),
                    "plane/cylinder cut edge must be a feature"
                );
                plane_cylinder += 1;
            }
            if cyl_cyl {
                assert!(
                    !ctx.edge(e).class.is_feature(),
                    "cylinder/cylinder seam must stay smooth"
                );
                cylinder_cylinder += 1;
            }
        }
        assert!(plane_cylinder > 0, "expected plane/cylinder cut edges");
        assert!(cylinder_cylinder > 0, "expected cylinder seam edges");
    }

    /// Gap 2: a ring torus (R 1, r 0.4) minus the half space below a plane tilted
    /// 0.25 rad from its equator plane, 0.1 above its centre (two closed sections).
    /// The volume left, 1.1428152769, is the integral of the solid of revolution above
    /// the plane (`tests/test_gap2_torus_plane.py`'s oracle). The b-rep and the mesh
    /// are the same at 1 and 1e3, to roundoff and to the triangle.
    fn torus_minus_tilted_half_space(s: f64) -> (usize, f64, usize) {
        use std::f64::consts::PI;
        let mut ctx = Context::new(Tolerance::default());
        let circle = PathData::new()
            .start_contour(1.4, 0.0)
            .unwrap()
            .arc_to(1.0, 0.0, 0.4, 0.0, PI)
            .unwrap()
            .arc_to(1.0, 0.0, 0.4, PI, 2.0 * PI)
            .unwrap()
            .close()
            .unwrap()
            .finish()
            .unwrap();
        let scale = Mat4::scaling(s, s, s);
        let torus = crate::revolve::build_revolve(&mut ctx, &circle, 2.0 * PI, scale).unwrap();
        let (theta, d) = (0.25_f64, 0.1);
        let place = scale
            * Mat4::translation(0.0, -theta.sin() * d, theta.cos() * d)
            * Mat4::rotation_x(theta)
            * Mat4::translation(-2.0, -2.0, -4.0);
        let tool = build_cuboid(&mut ctx, 4.0, 4.0, 4.0, place).unwrap();
        let (mut ctx, set) = boolean(ctx, torus, tool, BoolOp::Difference).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let params = MeshParams::defaults_for(&ctx.solid_set_bbox(set));
        let mesh = mesh_solid_set(&ctx, set, &params).unwrap();
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        (
            ctx.solid_set(set).solids.len(),
            mesh.volume() / s.powi(3),
            mesh.face_count(),
        )
    }

    #[test]
    fn a_tilted_plane_cuts_a_torus_the_same_at_every_scale() {
        let (solids, volume, triangles) = torus_minus_tilted_half_space(1.0);
        assert_eq!(solids, 1);
        let expected = 1.142_815_276_9;
        assert!(
            (volume - expected).abs() / expected < 0.01,
            "volume {volume} expected {expected}"
        );
        let (solids_k, volume_k, triangles_k) = torus_minus_tilted_half_space(1e3);
        assert_eq!(solids_k, 1);
        assert!(
            (volume_k - volume).abs() / volume < 1e-9,
            "{volume_k} vs {volume}"
        );
        assert_eq!(triangles_k, triangles);
    }

    /// G-8 (2026-12-18): a cylinder of radius 0.5 stood on a unit box's top face.
    /// Its bottom circle is inscribed in the square, so the union's top face is
    /// the square minus the disc, a loop that touches itself at the tangent points.
    #[test]
    fn a_circle_inscribed_in_a_coplanar_square_meshes() {
        for s in [1e-3, 1.0, 1e3] {
            for op in [BoolOp::Union, BoolOp::Difference] {
                let scale = Mat4::scaling(s, s, s);
                let mut ctx = Context::new(Tolerance::default());
                let a = build_cuboid(
                    &mut ctx,
                    1.0,
                    1.0,
                    1.0,
                    scale * Mat4::translation(-0.5, -0.5, -0.5),
                )
                .unwrap();
                let b = crate::compiler::build_cylinder_exact(
                    &mut ctx,
                    0.5,
                    1.0,
                    scale * Mat4::translation(0.0, 0.0, 0.5),
                )
                .unwrap();
                let (mut ctx, set) = boolean(ctx, a, b, op).unwrap();
                ctx.rebuild_indices();
                ctx.validate_set(set).unwrap();
                let params = MeshParams::defaults_for(&ctx.solid_set_bbox(set));
                let mesh = mesh_solid_set(&ctx, set, &params).unwrap();
                assert!(mesh.is_watertight() && mesh.is_manifold(), "{op:?} at {s}");
                let expected = if op == BoolOp::Union {
                    1.0 + std::f64::consts::PI / 4.0
                } else {
                    1.0
                };
                let v = mesh.signed_volume() / s.powi(3);
                assert!((v - expected).abs() < 0.01 * expected, "{op:?} at {s}: {v}");
            }
        }
    }

    #[test]
    fn steinmetz_centered_intersection_is_one_solid() {
        use crate::compiler::build_cylinder_exact;
        let mut ctx = Context::new(Tolerance::default());
        let a =
            build_cylinder_exact(&mut ctx, 1.0, 4.0, Mat4::translation(0.0, 0.0, -2.0)).unwrap();
        let b = build_cylinder_exact(
            &mut ctx,
            1.0,
            4.0,
            Mat4::translation(-2.0, 0.0, 0.0) * Mat4::rotation_y(std::f64::consts::FRAC_PI_2),
        )
        .unwrap();
        let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Intersection).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        assert_eq!(ctx.solid_set(set).solids.len(), 1);
        let params = MeshParams::defaults_for(&ctx.solid_set_bbox(set));
        let mesh = mesh_solid_set(&ctx, set, &params).unwrap();
        assert!(mesh.is_watertight(), "Steinmetz mesh not watertight");
        assert!(mesh.is_manifold(), "Steinmetz mesh not manifold");
        let quality = mesh.quality();
        assert!(
            (quality.total_area - 16.0).abs() / 16.0 < 0.01,
            "Steinmetz area {} expected 16",
            quality.total_area
        );
        assert!(
            quality.triangle_count < 1000,
            "Steinmetz triangle count {} should be bounded by deflection",
            quality.triangle_count
        );
        let expected = 16.0 / 3.0;
        assert!(
            (mesh.volume() - expected).abs() / expected < 0.01,
            "volume {} expected {expected} err {}%",
            mesh.volume(),
            (mesh.volume() - expected).abs() / expected * 100.0
        );
        let bbox = mesh.bbox();
        assert!((bbox.min.x + 1.0).abs() < 1e-6, "bbox {bbox:?}");
        assert!((bbox.min.y + 1.0).abs() < 1e-6, "bbox {bbox:?}");
        assert!((bbox.min.z + 1.0).abs() < 1e-6, "bbox {bbox:?}");
        assert!((bbox.max.x - 1.0).abs() < 1e-6, "bbox {bbox:?}");
        assert!((bbox.max.y - 1.0).abs() < 1e-6, "bbox {bbox:?}");
        assert!((bbox.max.z - 1.0).abs() < 1e-6, "bbox {bbox:?}");
    }

    #[test]
    fn steinmetz_corner_normals_are_independent_per_face() {
        use crate::compiler::build_cylinder_exact;
        let mut ctx = Context::new(Tolerance::default());
        let a =
            build_cylinder_exact(&mut ctx, 1.0, 4.0, Mat4::translation(0.0, 0.0, -2.0)).unwrap();
        let b = build_cylinder_exact(
            &mut ctx,
            1.0,
            4.0,
            Mat4::translation(-2.0, 0.0, 0.0) * Mat4::rotation_y(std::f64::consts::FRAC_PI_2),
        )
        .unwrap();
        let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Intersection).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let params = MeshParams::defaults_for(&ctx.solid_set_bbox(set));
        let mesh = mesh_solid_set(&ctx, set, &params).unwrap();
        let indexed = mesh.to_indexed();
        let corners = indexed
            .corner_normals
            .as_ref()
            .expect("Steinmetz corner normals missing");
        assert_eq!(corners.len(), indexed.triangles.len() * 3);

        let mut by_vertex: BTreeMap<u32, Vec<Point3>> = BTreeMap::new();
        for (i, tri) in indexed.triangles.iter().enumerate() {
            for k in 0..3 {
                let normal = corners[i * 3 + k];
                assert!((normal.length() - 1.0).abs() < 1e-9);
                by_vertex.entry(tri[k]).or_default().push(normal);
            }
        }

        // At least one shared vertex must keep different normals for different
        // incident faces. Top/bottom normals are allowed to coincide; the
        // requirement is independent storage, not distinctness everywhere.
        let has_distinct = by_vertex.values().any(|normals| {
            normals
                .iter()
                .any(|a| normals.iter().any(|b| a.dot(*b) < 1.0 - 1e-9))
        });
        assert!(has_distinct, "Steinmetz corner normals appear averaged");
    }

    #[test]
    fn steinmetz_deflection_refinement_converges_area() {
        use crate::compiler::build_cylinder_exact;

        let mut ctx = Context::new(Tolerance::default());
        let a =
            build_cylinder_exact(&mut ctx, 1.0, 4.0, Mat4::translation(0.0, 0.0, -2.0)).unwrap();
        let b = build_cylinder_exact(
            &mut ctx,
            1.0,
            4.0,
            Mat4::translation(-2.0, 0.0, 0.0) * Mat4::rotation_y(std::f64::consts::FRAC_PI_2),
        )
        .unwrap();
        let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Intersection).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let params = MeshParams::defaults_for(&ctx.solid_set_bbox(set));
        let coarse = mesh_solid_set(&ctx, set, &params).unwrap();
        let fine_params = MeshParams {
            linear_deflection: params.linear_deflection * 0.5,
            ..params
        };
        let fine = mesh_solid_set(&ctx, set, &fine_params).unwrap();
        let coarse_error = (coarse.quality().total_area - 16.0).abs();
        let fine_error = (fine.quality().total_area - 16.0).abs();
        assert!(
            fine.quality().triangle_count > coarse.quality().triangle_count,
            "finer deflection did not add triangles"
        );
        assert!(
            fine_error <= coarse_error + 1e-9,
            "finer area error {fine_error} worse than coarse {coarse_error}"
        );
    }

    #[test]
    fn steinmetz_truncated_intersection_is_one_solid() {
        use crate::compiler::build_cylinder_exact;
        let mut ctx = Context::new(Tolerance::default());
        let a =
            build_cylinder_exact(&mut ctx, 1.0, 1.0, Mat4::translation(0.0, 0.0, -0.5)).unwrap();
        let b = build_cylinder_exact(
            &mut ctx,
            1.0,
            4.0,
            Mat4::translation(-2.0, 0.0, 0.0) * Mat4::rotation_y(std::f64::consts::FRAC_PI_2),
        )
        .unwrap();
        let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Intersection).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        assert_eq!(ctx.solid_set(set).solids.len(), 1);
        let params = MeshParams::defaults_for(&ctx.solid_set_bbox(set));
        let mesh = mesh_solid_set(&ctx, set, &params).unwrap();
        assert!(
            mesh.is_watertight(),
            "truncated Steinmetz mesh not watertight"
        );
        assert!(mesh.is_manifold(), "truncated Steinmetz mesh not manifold");
        assert!(
            mesh.quality().triangle_count < 2000,
            "truncated Steinmetz triangle count {} should be bounded by deflection",
            mesh.quality().triangle_count
        );
        let expected = 3.097_601_416_8;
        assert!(
            (mesh.volume() - expected).abs() / expected < 0.01,
            "volume {} expected {expected} err {}%",
            mesh.volume(),
            (mesh.volume() - expected).abs() / expected * 100.0
        );
        let expected_area = 8.0 * std::f64::consts::PI / 3.0 + 16.0 - 7.0 * 3.0_f64.sqrt();
        let area = mesh.quality().total_area;
        assert!(
            (area - expected_area).abs() / expected_area < 0.01,
            "area {area} expected {expected_area} err {}%",
            (area - expected_area).abs() / expected_area * 100.0
        );
        let bbox = mesh.bbox();
        assert!((bbox.min.x + 1.0).abs() < 1e-6, "bbox {bbox:?}");
        assert!((bbox.min.y + 1.0).abs() < 1e-6, "bbox {bbox:?}");
        assert!((bbox.min.z + 0.5).abs() < 1e-6, "bbox {bbox:?}");
        assert!((bbox.max.x - 1.0).abs() < 1e-6, "bbox {bbox:?}");
        assert!((bbox.max.y - 1.0).abs() < 1e-6, "bbox {bbox:?}");
        assert!((bbox.max.z - 0.5).abs() < 1e-6, "bbox {bbox:?}");
    }

    #[test]
    fn loop_split_with_cut_keeps_two_coedges_and_contiguity() {
        use crate::compiler::build_cuboid;
        let mut ctx = Context::new(Tolerance::default());
        let set = build_cuboid(&mut ctx, 10.0, 10.0, 10.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        let top = ctx
            .faces_of_set(set)
            .into_iter()
            .find(|&f| {
                matches!(ctx.surface(ctx.face(f).surface), Surface::Plane(p) if (p.p0.z - 10.0).abs() < 1e-9)
            })
            .unwrap();
        let face = ctx.face(top).clone();
        let coedges = ctx.loop_(face.outer).coedges.clone();
        assert_eq!(coedges.len(), 4);
        let start_of = |ctx: &Context, cid: CoEdgeId| -> VertexId {
            let c = ctx.coedge(cid);
            let e = ctx.edge(c.edge);
            match c.orientation {
                Orientation::Forward => e.v0,
                Orientation::Reverse => e.v1,
            }
        };
        let a = start_of(&ctx, coedges[0]);
        let b = start_of(&ctx, coedges[2]);
        let pa = ctx.vertex(a).point;
        let pb = ctx.vertex(b).point;
        let plane = match ctx.surface(face.surface) {
            Surface::Plane(p) => *p,
            _ => unreachable!(),
        };
        let uv = |p: Point3| {
            Point2::new(
                (p - plane.p0).dot(plane.u_dir),
                (p - plane.p0).dot(plane.v_dir),
            )
        };
        let c3 = ctx.add_curve3(Curve3::line(pa, pb));
        let edge = ctx.add_edge(c3, a, b, 0.0, 1.0, EdgeClass::Feature);
        let pc = ctx.add_curve2(Curve2::line(uv(pa), uv(pb)));
        let cut = ctx.add_coedge(edge, Orientation::Forward, pc);
        let (l1, l2) = split_loop_with_cut(&mut ctx, face.outer, &[cut])
            .unwrap()
            .unwrap();
        ctx.rebuild_indices();
        let c1 = ctx.loop_(l1).coedges.clone();
        let c2 = ctx.loop_(l2).coedges.clone();
        assert_eq!(c1.len(), 3);
        assert_eq!(c2.len(), 3);
        let end_of = |ctx: &Context, cid: CoEdgeId| -> VertexId {
            let c = ctx.coedge(cid);
            let e = ctx.edge(c.edge);
            match c.orientation {
                Orientation::Forward => e.v1,
                Orientation::Reverse => e.v0,
            }
        };
        for loop_ in [&c1, &c2] {
            for i in 0..loop_.len() {
                let j = (i + 1) % loop_.len();
                assert_eq!(end_of(&ctx, loop_[i]), start_of(&ctx, loop_[j]));
            }
        }
        let cut_uses: Vec<_> = c1
            .iter()
            .chain(c2.iter())
            .filter(|&&cid| ctx.coedge(cid).edge == edge)
            .map(|&cid| ctx.coedge(cid).orientation)
            .collect();
        assert_eq!(cut_uses.len(), 2);
        assert_ne!(cut_uses[0], cut_uses[1]);
    }

    #[test]
    fn uv_crossing_chords_node_to_four_regions() {
        let rect = [
            UvSeg {
                a: Point2::new(0.0, 0.0),
                b: Point2::new(4.0, 0.0),
            },
            UvSeg {
                a: Point2::new(4.0, 0.0),
                b: Point2::new(4.0, 3.0),
            },
            UvSeg {
                a: Point2::new(4.0, 3.0),
                b: Point2::new(0.0, 3.0),
            },
            UvSeg {
                a: Point2::new(0.0, 3.0),
                b: Point2::new(0.0, 0.0),
            },
        ];
        let chords = [
            UvSeg {
                a: Point2::new(0.0, 0.0),
                b: Point2::new(4.0, 3.0),
            },
            UvSeg {
                a: Point2::new(0.0, 3.0),
                b: Point2::new(4.0, 0.0),
            },
        ];
        let mut segs = rect.to_vec();
        segs.extend_from_slice(&chords);
        let (noded, crossings) = node_uv_segments(&segs, 1e-9);
        assert_eq!(crossings.len(), 1);
        assert!(crossings[0].distance(Point2::new(2.0, 1.5)) < 1e-9);
        // 4 boundary + 4 chord halves.
        assert_eq!(noded.len(), 8);
        // V = 4 corners + 1 crossing; E = 8; interior faces = E - V + 1.
        let v = 5usize;
        let e = noded.len();
        assert_eq!(e - v + 1, 4);
        assert!(noded.iter().all(|s| s.a.distance(s.b) > 1e-9));
    }

    #[test]
    fn planar_crossing_emits_four_faces_from_dcel() {
        use crate::compiler::build_cuboid;
        use crate::dcel::Dcel;
        use std::collections::BTreeMap;

        let mut ctx = Context::new(Tolerance::default());
        let set = build_cuboid(&mut ctx, 10.0, 10.0, 10.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        let top = ctx
            .faces_of_set(set)
            .into_iter()
            .find(|&f| {
                matches!(ctx.surface(ctx.face(f).surface), Surface::Plane(p) if (p.p0.z - 10.0).abs() < 1e-9)
            })
            .unwrap();
        let face = ctx.face(top).clone();
        let plane = match ctx.surface(face.surface) {
            Surface::Plane(p) => *p,
            _ => unreachable!(),
        };
        let uv = |p: Point3| {
            Point2::new(
                (p - plane.p0).dot(plane.u_dir),
                (p - plane.p0).dot(plane.v_dir),
            )
        };
        let coedges = ctx.loop_(face.outer).coedges.clone();
        let mut nodes: BTreeMap<VertexId, crate::dcel::NodeId> = BTreeMap::new();
        let mut node_vertices: Vec<VertexId> = Vec::new();
        let mut dcel = Dcel::new();
        let mut payloads: Vec<(EdgeId, Curve2Id)> = Vec::new();
        let node_for = |ctx: &Context,
                        dcel: &mut Dcel,
                        v: VertexId,
                        nodes: &mut BTreeMap<VertexId, crate::dcel::NodeId>,
                        node_vertices: &mut Vec<VertexId>| {
            *nodes.entry(v).or_insert_with(|| {
                let p = ctx.vertex(v).point;
                let id = dcel.add_node(uv(p), p);
                node_vertices.push(v);
                id
            })
        };
        for &cid in &coedges {
            let c = *ctx.coedge(cid);
            let e = *ctx.edge(c.edge);
            payloads.push((c.edge, c.pcurve));
            let idx = payloads.len() - 1;
            let n0 = node_for(&ctx, &mut dcel, e.v0, &mut nodes, &mut node_vertices);
            let n1 = node_for(&ctx, &mut dcel, e.v1, &mut nodes, &mut node_vertices);
            dcel.add_edge(n0, n1, idx);
        }
        let center = ctx.add_vertex(plane.p0 + plane.u_dir * 5.0 + plane.v_dir * 5.0);
        let center_node = dcel.add_node(Point2::new(5.0, 5.0), ctx.vertex(center).point);
        node_vertices.push(center);
        nodes.insert(center, center_node);
        let corners: Vec<VertexId> = coedges
            .iter()
            .map(|&cid| {
                let c = ctx.coedge(cid);
                let e = ctx.edge(c.edge);
                match c.orientation {
                    Orientation::Forward => e.v0,
                    Orientation::Reverse => e.v1,
                }
            })
            .collect();
        let center_uv = Point2::new(5.0, 5.0);
        for &corner in &corners {
            let pc = ctx.vertex(corner).point;
            let c3 = ctx.add_curve3(Curve3::line(ctx.vertex(center).point, pc));
            let edge = ctx.add_edge(c3, center, corner, 0.0, 1.0, EdgeClass::Feature);
            let pcurve = ctx.add_curve2(Curve2::line(center_uv, uv(pc)));
            payloads.push((edge, pcurve));
            let idx = payloads.len() - 1;
            let cn = node_for(&ctx, &mut dcel, corner, &mut nodes, &mut node_vertices);
            dcel.add_edge(center_node, cn, idx);
        }
        dcel.build();
        let positive = dcel.positive_cycles();
        assert_eq!(positive.len(), 4);
        let start_of = |ctx: &Context, cid: CoEdgeId| {
            let c = ctx.coedge(cid);
            let e = ctx.edge(c.edge);
            match c.orientation {
                Orientation::Forward => e.v0,
                Orientation::Reverse => e.v1,
            }
        };
        let end_of = |ctx: &Context, cid: CoEdgeId| {
            let c = ctx.coedge(cid);
            let e = ctx.edge(c.edge);
            match c.orientation {
                Orientation::Forward => e.v1,
                Orientation::Reverse => e.v0,
            }
        };
        let mut total_area = 0.0;
        let mut cut_uses: BTreeMap<usize, Vec<Orientation>> = BTreeMap::new();
        for cycle in &positive {
            let mut loop_coedges = Vec::new();
            for &he in &cycle.half_edges {
                let h = *dcel.half_edge(he);
                let e = *dcel.edge(h.edge);
                let (edge, pcurve) = payloads[e.payload];
                let origin = node_vertices[h.origin.0];
                let oe = *ctx.edge(edge);
                let orientation = if oe.v0 == origin {
                    Orientation::Forward
                } else {
                    Orientation::Reverse
                };
                cut_uses.entry(edge.0).or_default().push(orientation);
                loop_coedges.push(ctx.add_coedge(edge, orientation, pcurve));
            }
            let lid = ctx.add_loop(loop_coedges.clone(), true);
            for i in 0..loop_coedges.len() {
                let j = (i + 1) % loop_coedges.len();
                assert_eq!(
                    end_of(&ctx, loop_coedges[i]),
                    start_of(&ctx, loop_coedges[j])
                );
            }
            let area = crate::brep::face_area_in_uv(&ctx, lid);
            assert!(area > 0.0);
            total_area += area;
        }
        assert!((total_area - 100.0).abs() < 1e-9);
        for (eid, uses) in cut_uses {
            if eid >= coedges.len() && ctx.edge(EdgeId(eid)).v0 == center {
                assert_eq!(uses.len(), 2);
                assert_ne!(uses[0], uses[1]);
            }
        }
    }

    #[test]
    fn cylinder_face_splits_both_points_on_each_seam() {
        use crate::compiler::build_cylinder_exact;
        let mut ctx = Context::new(Tolerance::default());
        let set =
            build_cylinder_exact(&mut ctx, 1.0, 4.0, Mat4::translation(0.0, 0.0, -2.0)).unwrap();
        ctx.rebuild_indices();
        let face = ctx
            .faces_of_set(set)
            .into_iter()
            .find(|&f| {
                matches!(ctx.surface(ctx.face(f).surface), Surface::Cylinder(_)) && {
                    let (_, u1, _, _) = face_uv_range(&ctx, f);
                    u1 <= std::f64::consts::PI + 1e-6
                }
            })
            .unwrap();
        let tol = Tolerance::default();
        let pts = [
            Point3::new(1.0, 0.0, 1.0),
            Point3::new(1.0, 0.0, -1.0),
            Point3::new(-1.0, 0.0, 1.0),
            Point3::new(-1.0, 0.0, -1.0),
        ];
        let verts = split_face_boundary_at_many(&mut ctx, face, &pts, 1e-6, &tol).unwrap();
        assert_eq!(verts.len(), 4);
        let unique: std::collections::BTreeSet<_> = verts.iter().copied().collect();
        assert_eq!(unique.len(), 4);
        assert_eq!(ctx.loop_(ctx.face(face).outer).coedges.len(), 8);
    }

    #[test]
    fn cylinder_half_face_dcel_emits_four_faces() {
        use crate::compiler::build_cylinder_exact;
        use crate::geom::{NumericPcurve2, ProjectSurface};
        use crate::numeric::{NumericCurve, NumericNode};
        use std::sync::Arc;

        let mut ctx = Context::new(Tolerance::default());
        let set =
            build_cylinder_exact(&mut ctx, 1.0, 4.0, Mat4::translation(0.0, 0.0, -2.0)).unwrap();
        ctx.rebuild_indices();
        let face = ctx
            .faces_of_set(set)
            .into_iter()
            .find(|&f| {
                matches!(ctx.surface(ctx.face(f).surface), Surface::Cylinder(_)) && {
                    let (_, u1, _, _) = face_uv_range(&ctx, f);
                    u1 <= std::f64::consts::PI + 1e-6
                }
            })
            .unwrap();
        let a_surf = *ctx.surface(ctx.face(face).surface);
        let b_surf = Surface::Cylinder(Cylinder {
            p0: Point3::ZERO,
            axis: Point3::new(1.0, 0.0, 0.0),
            ref_dir: Point3::new(0.0, 1.0, 0.0),
            radius: 1.0,
        });
        let proj = ProjectSurface::from_surface(&a_surf).unwrap();
        let p = Point3::new(0.0, 1.0, 0.0);
        let tol = Tolerance::default();
        let root2 = 2.0_f64.sqrt();
        let branches = [
            Point3::new(1.0, 0.0, 1.0) * (1.0 / root2),
            Point3::new(1.0, 0.0, -1.0) * (1.0 / root2),
            Point3::new(-1.0, 0.0, -1.0) * (1.0 / root2),
            Point3::new(-1.0, 0.0, 1.0) * (1.0 / root2),
        ];
        let inside = |q: Point3| {
            let Some(uv) = proj.project_uv(q) else {
                return false;
            };
            uv.u >= -1e-9
                && uv.u <= std::f64::consts::PI + 1e-9
                && uv.v >= -1e-9
                && uv.v <= 4.0 + 1e-9
        };
        let mut curves = Vec::new();
        let mut ends = Vec::new();
        for t in branches {
            let q = crate::numeric::continue_from(a_surf, b_surf, p, t, 1e-3, &tol).unwrap();
            let trace = crate::numeric::march_segment(
                a_surf,
                b_surf,
                q,
                t,
                0.01,
                5000,
                &tol,
                inside,
                |_| true,
            )
            .unwrap();
            let end = trace.nodes.last().unwrap().point;
            ends.push(end);
            let gap = p.distance(q);
            let mut nodes = vec![NumericNode { t: 0.0, point: p }];
            for n in &trace.nodes {
                nodes.push(NumericNode {
                    t: n.t + gap,
                    point: n.point,
                });
            }
            curves.push(NumericCurve {
                surface_a: a_surf,
                surface_b: b_surf,
                seed: p,
                closed: false,
                nodes,
            });
        }
        let snap = 1e-6;
        let endpoints = split_face_boundary_at_many(&mut ctx, face, &ends, snap, &tol).unwrap();
        let p_vertex = ctx.add_vertex(p);
        let mut cut_edges = Vec::new();
        for (curve, &end_vertex) in curves.into_iter().zip(&endpoints) {
            let arc = Arc::new(curve.clone());
            let c3 = ctx.add_curve3(Curve3::Numeric(arc.clone()));
            let edge = ctx.add_edge(
                c3,
                p_vertex,
                end_vertex,
                0.0,
                curve.domain().1,
                EdgeClass::Feature,
            );
            let pc = ctx.add_curve2(Curve2::Numeric(NumericPcurve2 {
                surface: proj,
                curve: arc,
                u_shift: 0.0,
            }));
            cut_edges.push((edge, pc));
        }
        ctx.rebuild_indices();
        let faces = emit_face_pieces(&mut ctx, face, &cut_edges).unwrap();
        assert_eq!(faces.len(), 4);
        let mut total = 0.0;
        let mut uses: std::collections::BTreeMap<EdgeId, Vec<Orientation>> =
            std::collections::BTreeMap::new();
        for &f in &faces {
            let cf = ctx.face(f).clone();
            total += crate::brep::face_area_in_uv(&ctx, cf.outer);
            for lid in std::iter::once(&cf.outer).chain(cf.inners.iter()) {
                for &cid in &ctx.loop_(*lid).coedges {
                    let c = *ctx.coedge(cid);
                    if cut_edges.iter().any(|(ce, _)| *ce == c.edge) {
                        uses.entry(c.edge).or_default().push(c.orientation);
                    }
                }
            }
        }
        assert!(
            (total - std::f64::consts::PI * 4.0).abs() < 1e-3,
            "area {total}"
        );
        assert_eq!(uses.len(), 4);
        for (_, o) in uses {
            assert_eq!(o.len(), 2);
            assert_ne!(o[0], o[1]);
        }
    }

    #[test]
    fn cylinder_pair_shares_crossing_vertices_and_cut_edges() {
        use crate::compiler::build_cylinder_exact;
        use crate::geom::{NumericPcurve2, ProjectSurface};
        use crate::numeric::{NumericCurve, NumericNode};
        use std::sync::Arc;

        let mut ctx = Context::new(Tolerance::default());
        let a_set =
            build_cylinder_exact(&mut ctx, 1.0, 4.0, Mat4::translation(0.0, 0.0, -2.0)).unwrap();
        let b_set = build_cylinder_exact(
            &mut ctx,
            1.0,
            4.0,
            Mat4::translation(-2.0, 0.0, 0.0) * Mat4::rotation_y(std::f64::consts::FRAC_PI_2),
        )
        .unwrap();
        ctx.rebuild_indices();
        let p = Point3::new(0.0, 1.0, 0.0);
        let find_face = |ctx: &Context, set| {
            ctx.faces_of_set(set)
                .into_iter()
                .find(|&f| {
                    if !matches!(ctx.surface(ctx.face(f).surface), Surface::Cylinder(_)) {
                        return false;
                    }
                    let surf = ctx.surface(ctx.face(f).surface);
                    let uv = surf.project_uv(p).unwrap();
                    matches!(
                        crate::brep::point_in_face(ctx, f, uv, &ctx.tolerance),
                        Containment::Inside | Containment::OnBoundary
                    )
                })
                .unwrap()
        };
        let a_face = find_face(&ctx, a_set);
        let b_face = find_face(&ctx, b_set);
        let a_surf = *ctx.surface(ctx.face(a_face).surface);
        let b_surf = Surface::Cylinder(Cylinder {
            p0: Point3::ZERO,
            axis: Point3::new(1.0, 0.0, 0.0),
            ref_dir: Point3::new(0.0, 1.0, 0.0),
            radius: 1.0,
        });
        let proj_a = ProjectSurface::from_surface(&a_surf).unwrap();
        let b_face_surf = *ctx.surface(ctx.face(b_face).surface);
        let proj_b = ProjectSurface::from_surface(&b_face_surf).unwrap();
        let tol = Tolerance::default();
        let root2 = 2.0_f64.sqrt();
        let branches = [
            Point3::new(1.0, 0.0, 1.0) * (1.0 / root2),
            Point3::new(1.0, 0.0, -1.0) * (1.0 / root2),
            Point3::new(-1.0, 0.0, -1.0) * (1.0 / root2),
            Point3::new(-1.0, 0.0, 1.0) * (1.0 / root2),
        ];
        let inside = |q: Point3| {
            let Some(uv) = proj_a.project_uv(q) else {
                return false;
            };
            uv.u >= -1e-9
                && uv.u <= std::f64::consts::PI + 1e-9
                && uv.v >= -1e-9
                && uv.v <= 4.0 + 1e-9
        };
        let mut curves = Vec::new();
        let mut ends = Vec::new();
        for t in branches {
            let q = crate::numeric::continue_from(a_surf, b_surf, p, t, 1e-3, &tol).unwrap();
            let tr = crate::numeric::march_segment(
                a_surf,
                b_surf,
                q,
                t,
                0.01,
                5000,
                &tol,
                inside,
                |_| true,
            )
            .unwrap();
            let end = tr.nodes.last().unwrap().point;
            ends.push(end);
            let gap = p.distance(q);
            let mut nodes = vec![NumericNode { t: 0.0, point: p }];
            for n in &tr.nodes {
                nodes.push(NumericNode {
                    t: n.t + gap,
                    point: n.point,
                });
            }
            curves.push(NumericCurve {
                surface_a: a_surf,
                surface_b: b_surf,
                seed: p,
                closed: false,
                nodes,
            });
        }
        let snap = 1e-6;
        let av = split_face_boundary_at_many(&mut ctx, a_face, &ends, snap, &tol).unwrap();
        let bv = split_face_boundary_at_many(&mut ctx, b_face, &ends, snap, &tol).unwrap();
        assert_eq!(av, bv, "A and B must reuse the same crossing vertices");
        let unique: std::collections::BTreeSet<_> = av.iter().copied().collect();
        assert_eq!(unique.len(), 4);
        let pv = ctx.add_vertex(p);
        let mut cuts_a = Vec::new();
        let mut cuts_b0 = Vec::new();
        for (curve, &end_vertex) in curves.into_iter().zip(&av) {
            let arc = Arc::new(curve.clone());
            let c3 = ctx.add_curve3(Curve3::Numeric(arc.clone()));
            let edge = ctx.add_edge(
                c3,
                pv,
                end_vertex,
                0.0,
                curve.domain().1,
                EdgeClass::Feature,
            );
            let e = ctx.edge(edge);
            assert_eq!(e.v0, pv);
            assert_eq!(e.v1, end_vertex);
            cuts_a.push((
                edge,
                ctx.add_curve2(Curve2::Numeric(NumericPcurve2 {
                    surface: proj_a,
                    curve: arc.clone(),
                    u_shift: 0.0,
                })),
            ));
            cuts_b0.push((
                edge,
                ctx.add_curve2(Curve2::Numeric(NumericPcurve2 {
                    surface: proj_b,
                    curve: arc.clone(),
                    u_shift: 0.0,
                })),
            ));
        }
        ctx.rebuild_indices();
        let mut cand = Vec::new();
        cand.extend(
            emit_face_pieces(&mut ctx, a_face, &cuts_a)
                .unwrap()
                .into_iter()
                .map(|f| (f, b_set)),
        );
        cand.extend(
            emit_face_pieces(&mut ctx, b_face, &cuts_b0)
                .unwrap()
                .into_iter()
                .map(|f| (f, a_set)),
        );
        let keep = |ctx: &Context, face: FaceId, other| {
            let contours = crate::brep::face_uv_contours(ctx, face);
            let Some(sample) = sample_region(&contours[0], &contours[1..]) else {
                return false;
            };
            let p3 = ctx.surface(ctx.face(face).surface).eval(sample.u, sample.v);
            matches!(
                pis::classify_set(p3, ctx, other, &ctx.tolerance),
                Ok(Containment::Inside)
            )
        };
        let kept: Vec<_> = cand
            .into_iter()
            .filter(|&(f, other)| keep(&ctx, f, other))
            .map(|(f, _)| f)
            .collect();
        assert!(!kept.is_empty());
        let cut_ids: std::collections::BTreeSet<_> = cuts_a.iter().map(|(e, _)| *e).collect();
        let mut uses: std::collections::BTreeMap<EdgeId, Vec<Orientation>> =
            std::collections::BTreeMap::new();
        for &f in &kept {
            let cf = ctx.face(f).clone();
            for lid in std::iter::once(&cf.outer).chain(cf.inners.iter()) {
                for &cid in &ctx.loop_(*lid).coedges {
                    let c = *ctx.coedge(cid);
                    if cut_ids.contains(&c.edge) {
                        uses.entry(c.edge).or_default().push(c.orientation);
                    }
                }
            }
        }
        assert_eq!(uses.len(), 4);
        for (_, o) in uses {
            assert_eq!(o.len(), 2);
            assert_ne!(o[0], o[1]);
        }
    }

    #[test]
    fn diagnose_b1_boundary_split() {
        use crate::compiler::build_cylinder_exact;
        let mut ctx = Context::new(Tolerance::default());
        let _a =
            build_cylinder_exact(&mut ctx, 1.0, 4.0, Mat4::translation(0.0, 0.0, -2.0)).unwrap();
        let b = build_cylinder_exact(
            &mut ctx,
            1.0,
            4.0,
            Mat4::translation(-2.0, 0.0, 0.0) * Mat4::rotation_y(std::f64::consts::FRAC_PI_2),
        )
        .unwrap();
        ctx.rebuild_indices();
        let cyl: Vec<_> = ctx
            .faces_of_set(b)
            .into_iter()
            .filter(|&f| matches!(ctx.surface(ctx.face(f).surface), Surface::Cylinder(_)))
            .collect();
        assert_eq!(cyl.len(), 2);
        let pts = [
            Point3::new(1.0, 0.0, 1.0),
            Point3::new(1.0, 0.0, -1.0),
            Point3::new(-1.0, 0.0, 1.0),
            Point3::new(-1.0, 0.0, -1.0),
        ];
        for f in cyl {
            let before = ctx.loop_(ctx.face(f).outer).coedges.len();
            let _ = split_face_boundary_at_many(&mut ctx, f, &pts, 1e-6, &Tolerance::default());
            let after = ctx.loop_(ctx.face(f).outer).coedges.len();
            eprintln!(
                "B face {:?} uv {:?} coedges {} -> {}",
                f,
                face_uv_range(&ctx, f),
                before,
                after
            );
        }
    }

    #[test]
    fn diagnose_ssi_side_classification() {
        use crate::compiler::build_cylinder_exact;
        let mut ctx = Context::new(Tolerance::default());
        let a =
            build_cylinder_exact(&mut ctx, 1.0, 4.0, Mat4::translation(0.0, 0.0, -2.0)).unwrap();
        let b = build_cylinder_exact(
            &mut ctx,
            1.0,
            4.0,
            Mat4::translation(-2.0, 0.0, 0.0) * Mat4::rotation_y(std::f64::consts::FRAC_PI_2),
        )
        .unwrap();
        ctx.rebuild_indices();
        let p = Point3::new(0.5, 0.75_f64.sqrt(), 0.5);
        let find = |ctx: &Context, set| {
            ctx.faces_of_set(set)
                .into_iter()
                .find(|&f| {
                    if !matches!(ctx.surface(ctx.face(f).surface), Surface::Cylinder(_)) {
                        return false;
                    }
                    let uv = ctx.surface(ctx.face(f).surface).project_uv(p).unwrap();
                    matches!(
                        crate::brep::point_in_face(ctx, f, uv, &ctx.tolerance),
                        Containment::Inside | Containment::OnBoundary
                    )
                })
                .unwrap()
        };
        for (label, set, other) in [("A", a, b), ("B", b, a)] {
            let mut inside = 0;
            let mut outside = 0;
            let f = find(&ctx, set);
            let surf = *ctx.surface(ctx.face(f).surface);
            let uv = surf.project_uv(p).unwrap();
            for (du, dv) in [(0.02, 0.0), (-0.02, 0.0), (0.0, 0.02), (0.0, -0.02)] {
                let q = surf.eval(uv.u + du, uv.v + dv);
                let c = pis::classify_set(q, &ctx, other, &ctx.tolerance).unwrap();
                match c {
                    Containment::Inside => inside += 1,
                    Containment::Outside => outside += 1,
                    _ => {}
                }
            }
            assert!(inside > 0 && outside > 0, "{label} should have both sides");
        }
    }

    // ── coincident unions built in a rotated frame ─────────────────────────────

    fn placed_box(r: Mat4, lo: [f64; 3], hi: [f64; 3]) -> (Context, SolidSetId) {
        let mut c = Context::new(Tolerance::default());
        let xform = r * Mat4::translation(lo[0], lo[1], lo[2]);
        let s = build_cuboid(&mut c, hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2], xform).unwrap();
        (c, s)
    }

    /// Each operand compiled in its own context and imported, as the Python API does.
    fn union_of(a: &(Context, SolidSetId), b: &(Context, SolidSetId)) -> (Context, SolidSetId) {
        let mut ctx = Context::new(Tolerance::default());
        let ma = ctx.import_context(&a.0);
        let mb = ctx.import_context(&b.0);
        let (mut ctx, set) =
            boolean(ctx, ma.solid_set(a.1), mb.solid_set(b.1), BoolOp::Union).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        (ctx, set)
    }

    fn assert_closed_volume(ctx: &Context, set: SolidSetId, volume: f64) {
        let mesh = mesh_solid_set(ctx, set, &MeshParams::default()).unwrap();
        assert!(mesh.is_watertight() && mesh.is_manifold());
        assert!(
            (mesh.volume() - volume).abs() < 1e-9 * volume,
            "volume {}",
            mesh.volume()
        );
    }

    #[test]
    fn an_obliquely_rotated_box_unioned_with_itself_meshes() {
        // A corner at the cap plane's chart origin came back as (-1.9e-17, -2.0e-17): the
        // mesher kept it twice and reported "loop 0 has a zero-length edge".
        let r = Mat4::rotation_axis(Point3::new(1.0, 2.0, 3.0), 0.9).unwrap();
        let a = placed_box(r, [0.0; 3], [2.0, 1.0, 1.0]);
        let (ctx, set) = union_of(&a, &a);
        assert_eq!(ctx.faces_of_set(set).len(), 6);
        assert_closed_volume(&ctx, set, 2.0);
    }

    #[test]
    fn a_rotated_stack_unioned_onto_a_merged_wall_reuses_its_vertices() {
        // B ∪ C merges their x = 0 walls and leaves C's welded-away corner in the arena,
        // 4e-16 from the live one. A ∪ (B ∪ C) merged the walls again and snapped to that
        // orphan: "open result".
        let r = Mat4::rotation_x(0.4);
        let a = placed_box(r, [0.0, 0.0, 0.0], [3.0, 1.0, 1.0]);
        let b = placed_box(r, [0.0, 0.0, 1.0], [2.0, 1.0, 2.0]);
        let c = placed_box(r, [0.0, 0.0, 2.0], [1.0, 1.0, 3.0]);
        let bc = union_of(&b, &c);
        let (ctx, set) = union_of(&a, &bc);
        assert_eq!(ctx.faces_of_set(set).len(), 10);
        assert_closed_volume(&ctx, set, 6.0);
    }

    // ── coincident unions of mirrored primitives ───────────────────────────────

    /// A box built in place, then mapped by the mirror x -> -x as a b-rep transform (how
    /// the Python API builds a reflected primitive): every face's sense is anti-aligned.
    fn mirrored_box(dx: f64, dy: f64, dz: f64) -> (Context, SolidSetId) {
        let mut c = Context::new(Tolerance::default());
        let s = build_cuboid(&mut c, dx, dy, dz, Mat4::identity()).unwrap();
        c.rebuild_indices();
        c.transform_set(s, &Mat4::scaling(-1.0, 1.0, 1.0)).unwrap();
        (c, s)
    }

    #[test]
    fn a_union_of_mirrored_boxes_keeps_its_merged_faces() {
        // The merged coplanar faces were emitted with every loop as a hole (their outward
        // normal is against the plane's), so the result had none of them: "open result".
        let (ctx, set) = union_of(&mirrored_box(2.0, 1.0, 1.0), &mirrored_box(1.0, 2.0, 1.0));
        assert_eq!(ctx.faces_of_set(set).len(), 8);
        assert_closed_volume(&ctx, set, 3.0);
    }

    // ── the "open result" message ──────────────────────────────────────────────

    #[test]
    fn an_open_result_names_the_edge_its_location_and_its_faces() {
        // No input fails this way by design (the cases that do are non-manifold results,
        // which a later policy may resolve), so the message is checked on a shell with a
        // face left out: the box's four top edges each have one coedge.
        let mut ctx = Context::new(Tolerance::default());
        let set = build_cuboid(&mut ctx, 2.0, 1.0, 1.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        let top = Point3::new(0.0, 0.0, 1.0);
        let faces: Vec<FaceId> = ctx
            .faces_of_set(set)
            .into_iter()
            .filter(|&f| outward_normal(&ctx, f).dot(top) < 0.5)
            .collect();
        assert_eq!(faces.len(), 5);
        let tol = ctx.tolerance;
        let err = reassemble(ctx, faces, 1e-6, &tol).unwrap_err();
        let message = err.to_string();
        assert!(message.contains("open result: edge "), "{message}");
        assert!(
            message.contains(" has 1 coedges; the edge runs from ("),
            "{message}"
        );
        assert!(message.contains("e0) to ("), "{message}");
        assert!(message.contains("used by FaceId("), "{message}");
        assert!(
            message.contains("4 edges are unmatched in total"),
            "{message}"
        );
        assert!(message.contains("Common causes"), "{message}");
    }

    #[test]
    fn an_unpairable_edge_is_a_named_non_manifold_result() {
        // §7.5's fallback. No input found reaches it (the second-order tie-break
        // pairs every tangent contact in the grid and the tests), so it is checked
        // on a box's faces given twice: each edge has four coedges from faces that
        // coincide, which tie at every order.
        let mut ctx = Context::new(Tolerance::default());
        let set = build_cuboid(&mut ctx, 2.0, 1.0, 1.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        let mut faces: Vec<FaceId> = ctx.faces_of_set(set);
        faces.extend(ctx.faces_of_set(set));
        let tol = ctx.tolerance;
        let err = reassemble(ctx, faces, 1e-6, &tol).unwrap_err();
        let message = err.to_string();
        assert!(
            message.contains("non-manifold result: 4 faces meet along the edge from ("),
            "{message}"
        );
        assert!(message.contains("e0) to ("), "{message}");
        assert!(
            message.contains("can't be paired into manifold solids (two faces leave it tangent"),
            "{message}"
        );
        assert!(message.contains("used by FaceId("), "{message}");
        assert!(!message.contains("open result"), "{message}");
    }

    // ── flush unions (2026-12-24) ──────────────────────────────────────────────

    /// The union of boxes given as (size, corner), one after the other.
    fn boxes_united(boxes: &[([f64; 3], [f64; 3])]) -> (Context, SolidSetId) {
        let mut ctx = Context::new(Tolerance::default());
        let mut sets = Vec::new();
        for (s, at) in boxes {
            let xform = Mat4::translation(at[0], at[1], at[2]);
            sets.push(build_cuboid(&mut ctx, s[0], s[1], s[2], xform).unwrap());
        }
        let mut set = sets[0];
        for &next in &sets[1..] {
            (ctx, set) = boolean(ctx, set, next, BoolOp::Union).unwrap();
        }
        (ctx, set)
    }

    #[test]
    fn a_ray_hits_a_merged_face_beyond_its_surfaces_own_extent() {
        // The L's ends are one face each, on the wall of the operand given first: 1 high for the
        // floor, 1 deep for the upright. The face reaches 4 both ways, whichever it is.
        let floor = ([6.0, 4.0, 1.0], [0.0, 0.0, 0.0]);
        let upright = ([6.0, 1.0, 4.0], [0.0, 3.0, 0.0]);
        for order in [[floor, upright], [upright, floor]] {
            let (ctx, set) = boxes_united(&order);
            let tol = ctx.tolerance;
            for i in 0..12 {
                for j in 0..9 {
                    for k in 0..9 {
                        let p = Point3::new(
                            0.27 + 0.5 * f64::from(i),
                            0.21 + 0.43 * f64::from(j),
                            0.13 + 0.42 * f64::from(k),
                        );
                        let inside = p.z < 1.0 || p.y > 3.0;
                        let want = if inside {
                            Containment::Inside
                        } else {
                            Containment::Outside
                        };
                        assert_eq!(
                            pis::classify_set(p, &ctx, set, &tol).unwrap(),
                            want,
                            "{p:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn abutting_faces_are_not_merged_over_the_other_solids_inside() {
        // A block with a bar through its end, and a second block flush with the end: the blocks'
        // tops share a border, but part of the second one's top is inside the bar.
        for bar in [
            ([2.0, 1.0, 0.5], [2.0, 1.0, 0.75]),
            // only against the end: its foot shares a plane with both blocks' ends
            ([1.0, 1.0, 1.0], [3.0, 1.0, 0.5]),
        ] {
            let block = ([3.0, 4.0, 1.0], [0.0, 0.0, 0.0]);
            let next = ([3.0, 4.0, 1.0], [3.0, 0.0, 0.0]);
            let (mut ctx, set) = boxes_united(&[block, bar, next]);
            assert_eq!(ctx.solid_set(set).solids.len(), 1);
            ctx.rebuild_indices();
            let faces = ctx.faces_of_set(set);
            let above = bar.0[0] * bar.0[1] * (bar.0[2] + bar.1[2] - 1.0);
            let volume = component_volume(&ctx, &faces);
            assert!((volume - 24.0 - above).abs() < 1e-9, "{volume}");
        }
    }

    /// The volume of the union, in order, of the hulls of point sets.
    fn hulls_united(parts: &[Vec<[f64; 3]>]) -> f64 {
        let mut ctx = Context::new(Tolerance::default());
        let mut set: Option<SolidSetId> = None;
        for part in parts {
            let points: Vec<Point3> = part.iter().map(|p| Point3::new(p[0], p[1], p[2])).collect();
            let next = crate::hull::build_convex_hull(&mut ctx, &points, Mat4::identity()).unwrap();
            ctx.rebuild_indices();
            set = Some(match set {
                None => next,
                Some(prev) => {
                    let united;
                    (ctx, united) = boolean(ctx, prev, next, BoolOp::Union).unwrap();
                    united
                }
            });
            ctx.rebuild_indices();
        }
        let mesh = mesh_solid_set(&ctx, set.unwrap(), &MeshParams::default()).unwrap();
        assert!(mesh.is_watertight() && mesh.is_manifold());
        mesh.volume()
    }

    fn block(size: [f64; 3], at: [f64; 3]) -> Vec<[f64; 3]> {
        (0..8)
            .map(|c| std::array::from_fn(|k| at[k] + if c >> k & 1 == 1 { size[k] } else { 0.0 }))
            .collect()
    }

    #[test]
    fn a_cut_along_an_operands_edge_is_that_edge() {
        // The wedge's lower edge rests on the floor, in line with the wall's front, and ends
        // outside the wall.
        let wedge = [4.5, 6.0]
            .into_iter()
            .flat_map(|x| [[x, 1.0, 1.5], [x, 2.0, 2.5], [x, 3.0, 1.0]])
            .collect();
        let floor = block([6.0, 4.0, 1.0], [0.0; 3]);
        let wall = block([5.0, 2.0, 4.0], [0.5, 3.0, -0.5]);
        assert!((hulls_united(&[wedge, floor, wall]) - 60.875).abs() < 1e-9);
    }

    #[test]
    fn a_short_cut_between_split_edges_is_found() {
        // The hull leaves through the box's lower edge: 0.002 of its section with the box's
        // bottom is inside the box, between two edges that were already split there.
        let hull = vec![
            [1.528152327566409, 0.5792731320899618, 0.8302201479523772],
            [2.9945645482288796, -0.8437132054035792, 2.0393432839481083],
            [4.772020576997605, 3.58035774715687, -0.026949131051936748],
            [5.2515978480142875, 0.8435075520197364, 2.2329361940711747],
        ];
        let box_ = block(
            [8.13051889578265, 3.486972833873049, 0.7826605522217968],
            [0.0; 3],
        );
        let volume = hulls_united(&[hull, box_]);
        assert!((volume - 22.918790092560144).abs() < 1e-9, "{volume}");
    }

    #[test]
    fn a_short_cut_along_a_faces_edge_is_found() {
        // The wedge's edge at the floor's top runs out of the hull after 0.0075.
        let wedge = [1.5, 2.5]
            .into_iter()
            .flat_map(|x| [[x, -0.5, 2.5], [x, 0.5, 0.0], [x, 2.0, 1.0]])
            .collect();
        let hull = vec![
            [-1.0, 2.5, 2.5],
            [-1.0, 5.0, -0.5],
            [5.0, 1.0, -0.5],
            [6.5, 1.5, 1.5],
            [7.0, -1.0, 0.0],
            [7.0, 4.5, 3.5],
        ];
        let volume = hulls_united(&[wedge, hull, block([6.0, 4.0, 1.0], [0.0; 3])]);
        assert!((volume - 53.59214823128612).abs() < 1e-9, "{volume}");
    }

    #[test]
    fn a_tools_edge_that_rests_on_a_face_makes_no_hole_in_it() {
        // a pocket whose edge reaches the plate's front from inside, off the face's middle
        for (from, to) in [(0.5, 1.5), (2.5, 3.5), (4.0, 5.5)] {
            let mut ctx = Context::new(Tolerance::default());
            let plate = build_cuboid(&mut ctx, 6.0, 4.0, 1.0, Mat4::identity()).unwrap();
            let points: Vec<Point3> = [from, to]
                .into_iter()
                .flat_map(|x| {
                    [(0.0, 0.5), (2.0, 2.5), (2.0, 0.5)].map(|(y, z)| Point3::new(x, y, z))
                })
                .collect();
            let tool = crate::hull::build_convex_hull(&mut ctx, &points, Mat4::identity()).unwrap();
            let (mut ctx, set) = boolean(ctx, plate, tool, BoolOp::Difference).unwrap();
            ctx.rebuild_indices();
            let mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
            assert!(mesh.is_watertight() && mesh.is_manifold());
            // the pocket's section: the triangle below z = 1, 0.5 high, cut off at y = 2
            assert!((mesh.volume() - (24.0 - 0.875 * (to - from))).abs() < 1e-9);
        }
    }
}
