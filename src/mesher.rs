//! B-rep to half-edge mesh.
//!
//! Boundary edges are sampled once and reused by both adjacent faces, so a mesh
//! is watertight by construction. Triangulation happens in the face's uv domain;
//! triangles are emitted into the internal DCEL, and an indexed triangle list is
//! produced only at output boundaries.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::brep::{CoEdgeId, Context, EdgeId, FaceId, FaceSense, LoopId, SolidSetId, VertexId};
use crate::error::{Result, degenerate, topology};
use crate::linalg::{Aabb, Point2, Point3};
use crate::mesh::{Mesh, MeshBuilder as DcelMeshBuilder, MeshEdgeId, MeshFaceId};
use crate::predicates::{Sign, orient2d};
use crate::refine::{LegalizeOptions, delaunayize_face_uv};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshParams {
    pub linear_deflection: f64,
    pub angular_deflection: f64,
}

const DEFAULT_ANGULAR_DEFLECTION_RAD: f64 = std::f64::consts::PI / 12.0;

impl MeshParams {
    pub fn defaults_for(bbox: &Aabb) -> Self {
        Self {
            linear_deflection: bbox.diagonal().max(1e-9) * 1e-3,
            angular_deflection: DEFAULT_ANGULAR_DEFLECTION_RAD,
        }
    }
}

impl Default for MeshParams {
    fn default() -> Self {
        Self {
            linear_deflection: 1e-3,
            angular_deflection: DEFAULT_ANGULAR_DEFLECTION_RAD,
        }
    }
}

/// Mesh every solid in a solid set into one indexed triangle mesh.
fn edges_of_set_faces(ctx: &Context, set: SolidSetId) -> std::collections::HashSet<EdgeId> {
    let mut out = std::collections::HashSet::new();
    for &sid in &ctx.solid_set(set).solids {
        let solid = ctx.solid(sid);
        for shell in std::iter::once(solid.outer).chain(solid.inners.iter().copied()) {
            for fid in &ctx.shell(shell).faces {
                let face = ctx.face(*fid);
                for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
                    for &cid in &ctx.loop_(*lid).coedges {
                        out.insert(ctx.coedge(cid).edge);
                    }
                }
            }
        }
    }
    out
}

pub fn mesh_solid_set(ctx: &Context, set: SolidSetId, params: &MeshParams) -> Result<Mesh> {
    if params.linear_deflection <= 0.0 {
        return degenerate("linear deflection must be positive");
    }
    let mut builder = MeshBuilder::new(params);
    // Only sample edges that the selected faces actually use. Sampling every
    // edge in the context emits vertices for geometry dropped by a boolean,
    // which inflates the mesh bounding box (and per-solid bboxes).
    let wanted_edges = edges_of_set_faces(ctx, set);
    builder.sample_edges(ctx, &wanted_edges);
    let solid_ids: Vec<_> = ctx.solid_set(set).solids.clone();
    for sid in solid_ids {
        let solid = ctx.solid(sid);
        let shells: Vec<_> = std::iter::once(solid.outer)
            .chain(solid.inners.iter().copied())
            .collect();
        for shell in shells {
            for fid in ctx.shell(shell).faces.clone() {
                builder.mesh_face(ctx, fid)?;
            }
        }
    }
    let mut mesh = builder.finish();
    compute_corner_normals(ctx, &mut mesh)?;
    mesh.validate_closed()?;
    if !mesh.is_watertight() {
        return topology("mesh is not watertight");
    }
    if !mesh.is_manifold() {
        return topology("mesh has inconsistent orientation");
    }
    Ok(mesh)
}

/// Populate per-face-vertex (corner) normals from the source b-rep surfaces.
///
/// Each half-edge belongs to exactly one face, so a geometric vertex shared by
/// several faces can carry a distinct normal in each one. The normal is
/// evaluated at the corner's `(u, v)` when available; generated interior
/// vertices fall back to projecting their position onto the surface.
pub(crate) fn compute_face_corner_normals(
    ctx: &Context,
    mesh: &mut Mesh,
    face_id: MeshFaceId,
) -> Result<()> {
    let face = mesh.face(face_id).clone();
    let Some(source_face) = face.source else {
        return Ok(());
    };
    let brep_face = ctx.face(source_face);
    let surface = ctx.surface(brep_face.surface);

    let mut corners = [(Point3::ZERO, None); 3];
    let mut half_edge = face.half_edge;
    for corner in &mut corners {
        let he = mesh.half_edge(half_edge);
        *corner = (mesh.vertex(he.origin).position, he.uv);
        half_edge = he.next;
    }
    let geometric = (corners[1].0 - corners[0].0)
        .cross(corners[2].0 - corners[0].0)
        .normalize()
        .unwrap_or(Point3::ZERO);

    let mut normals = [Point3::ZERO; 3];
    for (i, (position, uv)) in corners.iter().enumerate() {
        let uv = (*uv).or_else(|| surface.project_uv(*position));
        let normal = uv
            .and_then(|uv| surface.normal(uv.u, uv.v))
            .or_else(|| match surface {
                // A sphere pole has no `du`; its normal is still radial.
                crate::geom::Surface::Sphere(s) => (*position - s.center).normalize(),
                // An ellipsoid's too: its implicit equation's gradient.
                crate::geom::Surface::Nurbs(n) => n.normal_at(*position),
                _ => None,
            })
            .map(|n| match brep_face.sense {
                FaceSense::Aligned => n,
                FaceSense::AntiAligned => -n,
            })
            .unwrap_or(geometric);
        normals[i] = normal;
    }

    // A cone apex has no surface normal because `du` vanishes there. Its
    // limiting normal depends on the angular sector, so use the direction
    // between the two base normals of this triangle rather than the facet
    // normal. Keep the result per corner; the fan deliberately varies.
    let apex = match surface {
        crate::geom::Surface::Cone(cone) => Some(cone.apex),
        crate::geom::Surface::Nurbs(n) if n.is_cone() => Some(n.center),
        _ => None,
    };
    if let Some(apex) = apex {
        let scale = corners[0]
            .0
            .distance(corners[1].0)
            .max(corners[1].0.distance(corners[2].0))
            .max(corners[2].0.distance(corners[0].0));
        let tol = ctx.tolerance.dist(scale);
        let mut apex_corner = None;
        let mut apex_count = 0;
        for (i, (position, _)) in corners.iter().enumerate() {
            if position.distance(apex) <= tol {
                apex_corner = Some(i);
                apex_count += 1;
            }
        }
        if apex_count == 1 {
            let ai = apex_corner.unwrap();
            let (b0, b1) = match ai {
                0 => (1, 2),
                1 => (0, 2),
                _ => (0, 1),
            };
            if let Some(normal) = (normals[b0] + normals[b1]).normalize() {
                normals[ai] = normal;
            }
        }
    }
    mesh.set_face_corner_normals(face_id, normals)
}

fn compute_corner_normals(ctx: &Context, mesh: &mut Mesh) -> Result<()> {
    let face_ids: Vec<MeshFaceId> = mesh.faces().map(|(id, _)| id).collect();
    for face_id in face_ids {
        compute_face_corner_normals(ctx, mesh, face_id)?;
    }
    Ok(())
}

#[cfg(test)]
#[derive(Clone, Debug)]
struct FaceMeshDiagnostics {
    source: FaceId,
    surface: &'static str,
    loop_coedges: usize,
    boundary_samples: usize,
    outer_uv_area: f64,
    coarse_triangles: usize,
    coarse_uv_area: f64,
    coarse_3d_area: f64,
    coarse_min_angle: f64,
    coarse_max_aspect: f64,
    coarse_min_edge: f64,
    coarse_max_edge: f64,
    final_triangles: usize,
}

struct MeshBuilder<'a> {
    params: &'a MeshParams,
    dcel: DcelMeshBuilder,
    vertex_ids: HashMap<VertexId, u32>,
    edge_samples: HashMap<EdgeId, Vec<(f64, u32)>>,
    /// Interior diagonals already used by a previous face. Reusing one would
    /// make the same mesh edge belong to two different faces' interiors.
    used_diagonals: std::collections::HashSet<(u32, u32)>,
    /// Every edge's sample segments, `(min id, max id)`: mesh edges a b-rep edge
    /// owns. A face's bridge or diagonal must not run along one that isn't its own.
    boundary_segments: std::collections::HashSet<(u32, u32)>,
    /// UVs for vertices created by the standard curved-patch grid.
    curved_patch_uvs: HashMap<u32, Point2>,
    #[cfg(test)]
    diagnostics: Vec<FaceMeshDiagnostics>,
}

impl<'a> MeshBuilder<'a> {
    fn new(params: &'a MeshParams) -> Self {
        Self {
            params,
            dcel: DcelMeshBuilder::new(),
            vertex_ids: HashMap::new(),
            edge_samples: HashMap::new(),
            used_diagonals: std::collections::HashSet::new(),
            boundary_segments: std::collections::HashSet::new(),
            curved_patch_uvs: HashMap::new(),
            #[cfg(test)]
            diagnostics: Vec::new(),
        }
    }

    fn push_vertex(&mut self, p: Point3) -> u32 {
        self.dcel.add_vertex(p, None)
    }

    fn brep_vertex_id(&mut self, ctx: &Context, v: VertexId) -> u32 {
        if let Some(&id) = self.vertex_ids.get(&v) {
            return id;
        }
        let id = self.dcel.add_vertex(ctx.vertex(v).point, Some(v));
        self.vertex_ids.insert(v, id);
        id
    }

    fn sample_edges(&mut self, ctx: &Context, wanted: &std::collections::HashSet<EdgeId>) {
        let edges: Vec<_> = ctx
            .edges()
            .filter(|(id, _)| wanted.contains(id))
            .map(|(id, e)| (id, e.curve, e.t0, e.t1, e.v0, e.v1, e.class))
            .collect();
        // The parameters of every edge first. Coaxial circular arcs over the same angular range (the
        // two rims of a torus or cone face) must share their number of segments: a structured
        // patch needs the same count on both rows, and the bisection above would give the larger
        // circle more segments than the smaller one.
        let mut sampled: Vec<Vec<f64>> = Vec::with_capacity(edges.len());
        for &(_, curve_id, t0, t1, _, _, _) in &edges {
            let curve = ctx.curve3(curve_id);
            let mut ts = Vec::new();
            let mut depth = 0;
            sample_curve(curve, t0, t1, self.params, &mut ts, &mut depth);
            if ts.is_empty() {
                ts = vec![t0, t1];
            }
            sampled.push(ts);
        }
        let arc_key = |i: usize| -> Option<(Point3, Point3, f64, f64)> {
            let (_, curve_id, t0, t1, ..) = edges[i];
            match ctx.curve3(curve_id) {
                crate::geom::Curve3::Arc(a) => {
                    let axis = a.axis.normalize()?;
                    // the axis line is identified by its direction and the foot of the origin on it
                    let foot = a.center - axis * a.center.dot(axis);
                    // a direction and its opposite are the same axis line
                    let (axis, t0, t1) = (axis, t0, t1);
                    Some((axis, foot, t0, t1))
                }
                _ => None,
            }
        };
        let keys: Vec<Option<(Point3, Point3, f64, f64)>> = (0..edges.len()).map(arc_key).collect();
        let arcs: Vec<usize> = (0..edges.len()).filter(|&i| keys[i].is_some()).collect();
        let mut best: Vec<usize> = vec![0; edges.len()];
        for &i in &arcs {
            let Some((ai, fi, a0, a1)) = keys[i] else {
                continue;
            };
            let mut n = sampled[i].len();
            for &j in &arcs {
                let Some((aj, fj, b0, b1)) = keys[j] else {
                    continue;
                };
                let tol = 1e-9 * (1.0 + fi.length());
                if (ai.cross(aj)).length() <= 1e-9
                    && fi.distance(fj) <= tol
                    && (a0 - b0).abs() <= 1e-9
                    && (a1 - b1).abs() <= 1e-9
                {
                    n = n.max(sampled[j].len());
                }
            }
            best[i] = n;
        }
        // The same for ellipses (gap 4 run 2): the rims and meridians of an elliptic torus's
        // face are one map's images of coaxial circles, similar ellipses in parallel planes
        // over the same span of their parameter, which the bisection samples unequally; the
        // structured patch failed on them and the face fell back to a refined Delaunay mesh
        // nine times larger. Only the count is shared, each edge keeps its own range.
        let ellipse_key = |i: usize| -> Option<(Point3, Point3, f64, f64)> {
            let (_, curve_id, t0, t1, ..) = edges[i];
            match ctx.curve3(curve_id) {
                crate::geom::Curve3::Ssi(crate::geom::SsiCurve3 {
                    kind: crate::geom::SsiKind::Ellipse(e),
                    ..
                }) if e.b > 0.0 => Some((e.normal, e.ref_dir, e.a / e.b, (t1 - t0).abs())),
                _ => None,
            }
        };
        let ekeys: Vec<Option<(Point3, Point3, f64, f64)>> =
            (0..edges.len()).map(ellipse_key).collect();
        let ellipses: Vec<usize> = (0..edges.len()).filter(|&i| ekeys[i].is_some()).collect();
        for &i in &ellipses {
            let Some((ni, ri, ki, si)) = ekeys[i] else {
                continue;
            };
            let mut n = sampled[i].len();
            for &j in &ellipses {
                let Some((nj, rj, kj, sj)) = ekeys[j] else {
                    continue;
                };
                if ni.cross(nj).length() <= 1e-9
                    && ri.cross(rj).length() <= 1e-9
                    && (ki - kj).abs() <= 1e-9 * ki
                    && (si - sj).abs() <= 1e-9
                {
                    n = n.max(sampled[j].len());
                }
            }
            best[i] = best[i].max(n);
        }
        for (i, ts) in sampled.iter_mut().enumerate() {
            let n = best[i];
            if n > ts.len() {
                let (_, _, t0, t1, ..) = edges[i];
                *ts = (0..n)
                    .map(|k| t0 + (t1 - t0) * k as f64 / (n - 1) as f64)
                    .collect();
            }
        }
        // Edges with the same ends that sample to those ends alone would be one mesh edge: the
        // two sides of a line where a cavity touches a wall, or a line and an arc so flat that
        // its chord is within the deflection. All but one get a vertex in their middle; a
        // straight one goes without, since only the curve's middle is off the chord.
        let mut same_ends: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
        for (i, &(_, _, _, _, v0, v1, _)) in edges.iter().enumerate() {
            if sampled[i].len() == 2 && v0 != v1 {
                let key = (v0.0.min(v1.0), v0.0.max(v1.0));
                same_ends.entry(key).or_default().push(i);
            }
        }
        for group in same_ends.values().filter(|g| g.len() > 1) {
            let straight =
                |i: usize| matches!(ctx.curve3(edges[i].1), crate::geom::Curve3::Line(_));
            let without = group
                .iter()
                .copied()
                .find(|&i| straight(i))
                .unwrap_or(group[0]);
            for &i in group.iter().filter(|&&i| i != without) {
                let (t0, t1) = (edges[i].2, edges[i].3);
                sampled[i].insert(1, 0.5 * (t0 + t1));
            }
        }
        for (i, &(eid, curve_id, _, _, v0, v1, class)) in edges.iter().enumerate() {
            let curve = ctx.curve3(curve_id);
            let ts = std::mem::take(&mut sampled[i]);
            let mut samples = Vec::with_capacity(ts.len());
            for (i, &t) in ts.iter().enumerate() {
                let vid = if i == 0 {
                    self.brep_vertex_id(ctx, v0)
                } else if i == ts.len() - 1 {
                    self.brep_vertex_id(ctx, v1)
                } else {
                    let p = curve.eval(t);
                    self.push_vertex(p)
                };
                samples.push((t, vid));
            }
            for pair in samples.windows(2) {
                let (a, b) = (pair[0].1, pair[1].1);
                if a != b {
                    self.dcel.mark_boundary_edge(a, b, class, Some(eid));
                    self.boundary_segments
                        .insert(if a < b { (a, b) } else { (b, a) });
                }
            }
            self.edge_samples.insert(eid, samples);
        }
    }

    fn mesh_face(&mut self, ctx: &Context, face_id: FaceId) -> Result<()> {
        let face = ctx.face(face_id);
        let surface = ctx.surface(face.surface);
        let mut all_loops: Vec<Vec<(Point2, u32)>> = Vec::new();
        let mut loop_ids: Vec<LoopId> = Vec::with_capacity(1 + face.inners.len());
        loop_ids.push(face.outer);
        loop_ids.extend(face.inners.iter().copied());
        for &lid in &loop_ids {
            let pts = self.loop_points(ctx, lid);
            if pts.len() < 3 {
                return topology("face loop has fewer than three samples");
            }
            all_loops.push(pts);
        }
        if std::env::var("JEF_DEBUG_MESH").is_ok() {
            for (k, l) in all_loops.iter().enumerate() {
                let umin = l.iter().map(|p| p.0.u).fold(f64::INFINITY, f64::min);
                let umax = l.iter().map(|p| p.0.u).fold(f64::NEG_INFINITY, f64::max);
                let vmin = l.iter().map(|p| p.0.v).fold(f64::INFINITY, f64::min);
                let vmax = l.iter().map(|p| p.0.v).fold(f64::NEG_INFINITY, f64::max);
                eprintln!(
                    "MESHFACE {face_id:?} {} loop {k}: n={} u=[{umin:.4},{umax:.4}] v=[{vmin:.4},{vmax:.4}] ids={:?}",
                    ctx.surface(face.surface).type_name(),
                    l.len(),
                    l.iter()
                        .filter(|p| (p.0.v.abs() - std::f64::consts::FRAC_PI_2).abs() < 1e-9)
                        .map(|p| (p.1, p.0.u))
                        .collect::<Vec<_>>()
                );
            }
        }
        self.curved_patch_uvs.clear();
        let curved = self.try_mesh_curved_patch(ctx, face_id)?;
        let used_standard_patch = curved.is_some();
        let ruled = if curved.is_none() {
            match self.try_mesh_ruled(ctx, face_id)? {
                Some(t) => Some(t),
                None => self.try_mesh_strip(ctx, face_id)?,
            }
        } else {
            None
        };
        let used_strip = ruled.is_some();
        let mut tris = match curved.or(ruled) {
            Some(t) => t,
            None => {
                normalize_face_domain(ctx, face_id, surface, &mut all_loops)?;
                let (tris, steiners) = {
                    let dcel = &self.dcel;
                    // A chord across a sphere between two rims is the one place
                    // another face can pick the same pair of vertices.
                    let avoid_chords = matches!(surface, crate::geom::Surface::Sphere(_))
                        || matches!(surface, crate::geom::Surface::Nurbs(n) if n.is_ellipsoid());
                    triangulate_with_holes(
                        &all_loops,
                        &mut self.used_diagonals,
                        &self.boundary_segments,
                        &|id| dcel.vertex_position(id),
                        &|uv| surface.eval(uv.u, uv.v),
                        avoid_chords,
                    )?
                };
                // the Steiner vertices of split bridges, made real: a point of the
                // surface at its uv, which refinement and normals use as any other
                let ids: Vec<u32> = steiners
                    .iter()
                    .map(|&uv| {
                        let id = self.push_vertex(surface.eval(uv.u, uv.v));
                        self.curved_patch_uvs.insert(id, uv);
                        id
                    })
                    .collect();
                let real = |id: u32| match steiner_index(id) {
                    Some(k) => ids[k],
                    None => id,
                };
                let tris: Vec<[u32; 3]> = tris
                    .iter()
                    .map(|t| [real(t[0]), real(t[1]), real(t[2])])
                    .collect();
                // ear clipping recorded its diagonals with the placeholders; the
                // triangles below record the real ones
                if !ids.is_empty() {
                    self.used_diagonals
                        .retain(|&(a, b)| steiner_index(a).is_none() && steiner_index(b).is_none());
                }
                tris
            }
        };
        if std::env::var("JEF_DEBUG_MESH").is_ok() {
            for t in &tris {
                if t.contains(&27) && t.contains(&24)
                    || std::env::var("JEF_DEBUG_MESH_FACE")
                        .is_ok_and(|v| v.parse::<usize>().ok().is_some_and(|i| face_id.0 == i))
                    || std::env::var("JEF_DEBUG_MESH_ID")
                        .is_ok_and(|v| v.parse::<u32>().ok().is_some_and(|i| t.contains(&i)))
                {
                    eprintln!(
                        "MESHTRI {face_id:?} {:?} uv {:?}",
                        t,
                        t.iter()
                            .map(|id| all_loops
                                .iter()
                                .flatten()
                                .find(|p| p.1 == *id)
                                .map(|p| (p.0.u, p.0.v)))
                            .collect::<Vec<_>>()
                    );
                }
            }
        }
        if face.sense == FaceSense::AntiAligned {
            for t in &mut tris {
                t.swap(1, 2);
            }
        }
        let mut uv_by_vertex: HashMap<u32, Point2> = HashMap::new();
        for loop_ in &all_loops {
            for &(p, id) in loop_ {
                uv_by_vertex.insert(id, p);
            }
        }
        for (id, uv) in self.curved_patch_uvs.drain() {
            uv_by_vertex.insert(id, uv);
        }
        #[cfg(test)]
        let mut face_diag = face_mesh_diagnostics(
            ctx,
            face_id,
            surface,
            &loop_ids,
            &all_loops,
            &tris,
            &uv_by_vertex,
            |id| self.dcel.vertex_position(id),
        );
        let mut added_faces = Vec::with_capacity(tris.len());
        for tri in tris {
            // Every chord a face's triangles take is one another face on the same
            // vertices must not take again; the patch grid, ruled and strip paths
            // don't ear clip, so record theirs here (gap 2: a half torus's cylinder
            // wall's strip diagonal ended on the torus face's boundary too).
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                self.used_diagonals
                    .insert(if a < b { (a, b) } else { (b, a) });
            }
            let uvs = [
                uv_by_vertex.get(&tri[0]).copied(),
                uv_by_vertex.get(&tri[1]).copied(),
                uv_by_vertex.get(&tri[2]).copied(),
            ];
            let fid = self
                .dcel
                .add_triangle(tri, Some(face_id), face.color.clone())?;
            if uvs.iter().all(|uv| uv.is_some()) {
                self.dcel.set_face_uvs(fid, uvs)?;
            }
            added_faces.push(fid);
        }
        // A trimmed curved face cannot use the standard patch grid. Ear
        // clipping gives a coarse triangulation; first clean its diagonals in
        // the face UV chart, then split those faces at their uv centroids,
        // leaving shared boundary edges untouched.
        // A curved-profile wall (arc, ellipse, quadratic or cubic) is treated
        // like a cylinder when it is trimmed (a partial-height region, or a
        // hole where a parallel wall crossed it): ear clipping alone would
        // leave chords across the curved wall.
        let trimmed_arc_wall = !used_strip
            && matches!(
                surface,
                crate::geom::Surface::Extrusion(e) if !matches!(e.profile, crate::geom::Profile2::Line(_))
            );
        if !used_standard_patch
            && (trimmed_arc_wall
                || matches!(
                    surface,
                    crate::geom::Surface::Cylinder(_)
                        | crate::geom::Surface::Cone(_)
                        | crate::geom::Surface::Sphere(_)
                        | crate::geom::Surface::Nurbs(_)
                        | crate::geom::Surface::Torus(_)
                ))
        {
            if let Some(&seed) = added_faces.first() {
                // A cylinder's `u` is an angle and its `v` a length: legalize in
                // (radius * u, v), the arc-length chart.
                let uv_u_scale = match surface {
                    crate::geom::Surface::Cylinder(c) => c.radius.abs(),
                    crate::geom::Surface::Extrusion(e) => match e.profile {
                        crate::geom::Profile2::Arc(a) => a.radius.abs(),
                        // mean radius of the ellipse: the chart's u is the eccentric anomaly
                        crate::geom::Profile2::Ellipse(e) => 0.5 * (e.rx + e.ry),
                        // u is the Bézier parameter in [0, 1]: scale by the length.
                        crate::geom::Profile2::Quad(_) | crate::geom::Profile2::Cubic(_) => {
                            e.profile.as_curve2().length_estimate()
                        }
                        crate::geom::Profile2::Line(_) => 1.0,
                    },
                    // A cone's circumference grows with `v`: use its mean radius.
                    crate::geom::Surface::Cone(c) => {
                        let (sum, n) = all_loops
                            .iter()
                            .flatten()
                            .fold((0.0, 0usize), |(s, n), p| (s + p.0.v.abs(), n + 1));
                        (sum / n.max(1) as f64) * c.half_angle.tan().abs()
                    }
                    // `u` and `v` are both angles: the arc-length chart is
                    // (R u, r v), so scale `u` by R / r. Scaling it by R alone made
                    // the chart's aspect grow with the model's size, and a trimmed
                    // torus face at 1e3 was legalized into slivers that refinement
                    // never finished (gap 2, 2026-12-17).
                    crate::geom::Surface::Torus(t) => t.major_radius / t.minor_radius,
                    // the elliptic cone and torus: their local cone's mean radius and
                    // local torus's R / r (the map's own stretch is left to refinement)
                    crate::geom::Surface::Nurbs(n) => match n.source {
                        crate::nurbs::NurbsSource::Cone { .. } => {
                            let (sum, k) = all_loops
                                .iter()
                                .flatten()
                                .fold((0.0, 0usize), |(s, k), p| (s + p.0.v.abs(), k + 1));
                            sum / k.max(1) as f64
                        }
                        crate::nurbs::NurbsSource::Torus { minor, .. } => 1.0 / minor,
                        crate::nurbs::NurbsSource::Sphere => 1.0,
                    },
                    _ => 1.0,
                };
                let uv_u_scale = if uv_u_scale > 0.0 { uv_u_scale } else { 1.0 };
                let opts = LegalizeOptions {
                    uv_u_scale,
                    ..LegalizeOptions::default()
                };
                let stats = delaunayize_face_uv(
                    self.dcel.mesh_mut(),
                    seed,
                    &opts,
                    &self.boundary_segments,
                )?;
                let _ = stats;
            }
            let refined_faces = self.refine_curved_faces(face_id, *surface)?;
            // The uv Delaunay pass and refinement make edges ear clipping never
            // chose. One between two vertices of the face's boundary is a chord
            // another face on those vertices could pick too (a plane face on a
            // torus's section curve, gap 2): record them all as used.
            {
                let mesh = self.dcel.mesh_mut();
                let mut edges = Vec::new();
                for f in faces_for_source(mesh, face_id) {
                    let h0 = mesh.face(f).half_edge;
                    let mut h = h0;
                    loop {
                        let he = mesh.half_edge(h);
                        let next = mesh.half_edge(he.next);
                        let (a, b) = (he.origin.0 as u32, next.origin.0 as u32);
                        edges.push(if a < b { (a, b) } else { (b, a) });
                        h = he.next;
                        if h == h0 {
                            break;
                        }
                    }
                }
                self.used_diagonals.extend(edges);
            }
            #[cfg(test)]
            {
                added_faces = refined_faces;
            }
            #[cfg(not(test))]
            {
                let _ = refined_faces;
            }
        }
        #[cfg(test)]
        {
            face_diag.final_triangles = added_faces.len();
            self.diagnostics.push(face_diag);
        }
        Ok(())
    }

    /// Deflection-driven longest-edge bisection for a trimmed curved face.
    ///
    /// The face has already been cleaned by a UV Delaunay pass. Each pass
    /// selects the longest UV edge of every current triangle and splits it at
    /// the exact surface midpoint when either the chord deviation or the
    /// adjacent facet-normal angle exceeds the mesh parameters. Shared b-rep
    /// boundary/feature edges are never split.
    fn refine_curved_faces(
        &mut self,
        source_face: FaceId,
        surface: crate::geom::Surface,
    ) -> Result<Vec<MeshFaceId>> {
        const MAX_PASSES: usize = 20;

        let params = *self.params;
        let mesh = self.dcel.mesh_mut();
        let mut faces = faces_for_source(mesh, source_face);
        let rim = FaceRim::new(mesh, &faces, surface, params.linear_deflection);
        for _ in 0..MAX_PASSES {
            let mut to_split: BTreeMap<MeshEdgeId, (Point3, Point2)> = BTreeMap::new();
            for &face in &faces {
                for edge in face_edges(mesh, face) {
                    if let Some((position, uv)) =
                        edge_split_data(mesh, edge, surface, &params, &rim)
                    {
                        to_split.entry(edge).or_insert((position, uv));
                    }
                }
            }
            if std::env::var("JEF_DEBUG").is_ok() {
                eprintln!(
                    "REFINE {source_face:?} pass faces={} to_split={}",
                    faces.len(),
                    to_split.len()
                );
            }
            if to_split.is_empty() {
                return Ok(faces);
            }
            for (edge, (position, uv)) in to_split {
                mesh.split_edge(edge, position, [Some(uv), Some(uv)])?;
            }
            faces = faces_for_source(mesh, source_face);
        }

        // Parameter singularities such as a sphere pole can leave a small set
        // of near-singular edges that do not converge under UV bisection. Stop
        // at the cap and keep the structurally valid mesh; explicit singular
        // patch handling is follow-up work (A2b).
        Ok(faces)
    }

    /// §4.3 step 0: standard patch mesh for an untrimmed curved face.
    ///
    /// The boundary rows/columns are exactly the §3 edge samples; only interior
    /// rows are created here. A pole or cone apex is a collapsed row and
    /// contributes a single vertex, so no zero-area triangle is emitted.
    fn try_mesh_curved_patch(
        &mut self,
        ctx: &Context,
        face_id: FaceId,
    ) -> Result<Option<Vec<[u32; 3]>>> {
        let face = ctx.face(face_id);
        if !face.inners.is_empty() {
            return Ok(None);
        }
        let surface = *ctx.surface(face.surface);
        if !matches!(
            surface,
            crate::geom::Surface::Cylinder(_)
                | crate::geom::Surface::Cone(_)
                | crate::geom::Surface::Sphere(_)
                | crate::geom::Surface::Nurbs(_)
                | crate::geom::Surface::Torus(_)
        ) {
            return Ok(None);
        }
        let coedge_ids = ctx.loop_(face.outer).coedges.clone();
        if coedge_ids.len() < 3 {
            return Ok(None);
        }
        let lines: Vec<Vec<(Point2, u32)>> = coedge_ids
            .iter()
            .map(|&cid| self.coedge_points(ctx, cid))
            .collect();
        if lines.iter().any(|l| l.is_empty()) {
            return Ok(None);
        }
        let mut umin = f64::INFINITY;
        let mut umax = f64::NEG_INFINITY;
        let mut vmin = f64::INFINITY;
        let mut vmax = f64::NEG_INFINITY;
        for line in &lines {
            for &(p, _) in line {
                umin = umin.min(p.u);
                umax = umax.max(p.u);
                vmin = vmin.min(p.v);
                vmax = vmax.max(p.v);
            }
        }
        // Per-axis: uv is anisotropic (extrusion walls have u in [0, 1] and v
        // in model units), so a line is horizontal/vertical relative to the
        // extent of its own axis.
        let uspan = (umax - umin).max(crate::tolerance::MIN_SCALE);
        let vspan = (vmax - vmin).max(crate::tolerance::MIN_SCALE);
        let tol_u = 1e-7 * uspan;
        let tol_v = 1e-7 * vspan;

        let mut horiz: Vec<Vec<(Point2, u32)>> = Vec::new();
        let mut vert: Vec<Vec<(Point2, u32)>> = Vec::new();
        for line in lines {
            let lv_min = line.iter().map(|p| p.0.v).fold(f64::INFINITY, f64::min);
            let lv_max = line.iter().map(|p| p.0.v).fold(f64::NEG_INFINITY, f64::max);
            let lu_min = line.iter().map(|p| p.0.u).fold(f64::INFINITY, f64::min);
            let lu_max = line.iter().map(|p| p.0.u).fold(f64::NEG_INFINITY, f64::max);
            if lv_max - lv_min <= tol_v {
                horiz.push(line);
            } else if lu_max - lu_min <= tol_u {
                vert.push(line);
            } else {
                return Ok(None);
            }
        }

        // Every edge has to lie on the outline of the uv rectangle. One inside it bounds a notch
        // (a cone with a box's corner cut out at its tip), which the grid would mesh over.
        let on_outline = |x: f64, lo: f64, hi: f64, tol: f64| x - lo <= tol || hi - x <= tol;
        if horiz
            .iter()
            .any(|l| !on_outline(l[0].0.v, vmin, vmax, tol_v))
            || vert
                .iter()
                .any(|l| !on_outline(l[0].0.u, umin, umax, tol_u))
        {
            return Ok(None);
        }

        // Combine same-level horizontal lines into full rows.
        let level_rows = |filter: &dyn Fn(f64) -> bool| -> Option<Vec<(Point2, u32)>> {
            let mut parts: Vec<Vec<(Point2, u32)>> =
                horiz.iter().filter(|l| filter(l[0].0.v)).cloned().collect();
            if parts.is_empty() {
                return None;
            }
            for part in &mut parts {
                part.sort_by(|a, b| a.0.u.partial_cmp(&b.0.u).unwrap());
            }
            parts.sort_by(|a, b| a[0].0.u.partial_cmp(&b[0].0.u).unwrap());
            let mut out: Vec<(Point2, u32)> = Vec::new();
            for part in parts {
                for p in part {
                    if out.last().map(|q| q.1) != Some(p.1) {
                        out.push(p);
                    }
                }
            }
            Some(out)
        };
        let row_lo = level_rows(&|v| (v - vmin).abs() <= tol_v);
        let row_hi = level_rows(&|v| (v - vmax).abs() <= tol_v);

        let mut cols: Vec<Vec<(Point2, u32)>> = vert
            .into_iter()
            .map(|mut line| {
                line.sort_by(|a, b| a.0.v.partial_cmp(&b.0.v).unwrap());
                line
            })
            .collect();
        cols.sort_by(|a, b| a[0].0.u.partial_cmp(&b[0].0.u).unwrap());
        let col_lo = cols.iter().find(|c| (c[0].0.u - umin).abs() <= tol_u);
        let col_hi = cols.iter().find(|c| (c[0].0.u - umax).abs() <= tol_u);
        let (Some(col_lo), Some(col_hi)) = (col_lo, col_hi) else {
            return Ok(None);
        };

        // u coordinates come from a non-collapsed horizontal row, v coordinates
        // from a side column. A collapsed row contributes one vertex only.
        let u_source = [row_lo.as_ref(), row_hi.as_ref()]
            .into_iter()
            .flatten()
            .find(|r| r.len() > 1 && !r.iter().all(|p| p.1 == r[0].1));
        let Some(u_source) = u_source else {
            return Ok(None);
        };
        let u_coords: Vec<f64> = u_source.iter().map(|p| p.0.u).collect();
        let n_u = u_coords.len() - 1;
        if n_u == 0 {
            return Ok(None);
        }

        let (v_coords, n_v) = {
            let c = if col_lo.len() >= col_hi.len() {
                col_lo
            } else {
                col_hi
            };
            if c.len() < 2 {
                return Ok(None);
            }
            (c.iter().map(|p| p.0.v).collect::<Vec<_>>(), c.len() - 1)
        };

        let sentinel = u32::MAX;
        let mut grid = vec![vec![sentinel; n_u + 1]; n_v + 1];

        let fill_row = |grid: &mut Vec<Vec<u32>>, j: usize, row: &[(Point2, u32)]| -> bool {
            let collapsed = row.iter().all(|p| p.1 == row[0].1);
            if collapsed {
                for i in 0..=n_u {
                    grid[j][i] = row[0].1;
                }
                return true;
            }
            if row.len() != n_u + 1 {
                if std::env::var("JEF_DEBUG_MESH").is_ok() {
                    eprintln!(
                        "PATCH rows differ: row {} points, grid {}",
                        row.len(),
                        n_u + 1
                    );
                }
                return false;
            }
            for (i, p) in row.iter().enumerate() {
                grid[j][i] = p.1;
            }
            true
        };
        if let Some(row) = row_lo.as_ref()
            && !fill_row(&mut grid, 0, row)
        {
            return Ok(None);
        }
        if let Some(row) = row_hi.as_ref()
            && !fill_row(&mut grid, n_v, row)
        {
            return Ok(None);
        }
        // Both side columns must carry the same v samples as the grid; a face
        // whose sides are sampled differently (a short edge on one side, a
        // pole-to-equator meridian on the other) is not a structured patch.
        if col_lo.len() != n_v + 1 || col_hi.len() != n_v + 1 {
            return Ok(None);
        }
        // A cone apex has no horizontal edge of its own: the collapsed row is
        // implied by the two seam endpoints.
        if row_lo.is_none() {
            let id = col_lo[0].1;
            if col_hi[0].1 != id {
                return Ok(None);
            }
            for i in 0..=n_u {
                grid[0][i] = id;
            }
        }
        if row_hi.is_none() {
            let id = col_lo[n_v].1;
            if col_hi[n_v].1 != id {
                return Ok(None);
            }
            for i in 0..=n_u {
                grid[n_v][i] = id;
            }
        }
        let fill_col = |grid: &mut Vec<Vec<u32>>, i: usize, col: &[(Point2, u32)]| -> bool {
            if col.len() != n_v + 1 {
                return false;
            }
            for (j, p) in col.iter().enumerate() {
                if grid[j][i] != sentinel && grid[j][i] != p.1 {
                    return false;
                }
                grid[j][i] = p.1;
            }
            true
        };
        if !fill_col(&mut grid, 0, col_lo) || !fill_col(&mut grid, n_u, col_hi) {
            return Ok(None);
        }

        // Interior vertices are free; boundary rows stay exactly the §3 samples.
        for (j, &v) in v_coords.iter().enumerate() {
            for (i, &u) in u_coords.iter().enumerate() {
                if grid[j][i] == sentinel {
                    grid[j][i] = self.push_vertex(surface.eval(u, v));
                }
            }
        }
        if grid.iter().any(|row| row.contains(&sentinel)) {
            return Ok(None);
        }

        let collapsed_row = |j: usize| grid[j].iter().all(|&id| id == grid[j][0]);
        let mut tris = Vec::with_capacity(n_u * n_v * 2);
        for j in 0..n_v {
            let lo_collapsed = collapsed_row(j);
            let hi_collapsed = collapsed_row(j + 1);
            for i in 0..n_u {
                let a = grid[j][i];
                let b = grid[j][i + 1];
                let c = grid[j + 1][i + 1];
                let d = grid[j + 1][i];
                if lo_collapsed && hi_collapsed {
                    continue;
                } else if lo_collapsed {
                    push_triangle(&mut tris, a, c, d);
                } else if hi_collapsed {
                    push_triangle(&mut tris, a, b, c);
                } else {
                    push_triangle(&mut tris, a, b, c);
                    push_triangle(&mut tris, a, c, d);
                }
            }
        }
        for (j, &v) in v_coords.iter().enumerate() {
            for (i, &u) in u_coords.iter().enumerate() {
                let id = grid[j][i];
                if id != sentinel {
                    self.curved_patch_uvs.entry(id).or_insert(Point2::new(u, v));
                }
            }
        }
        Ok(Some(tris))
    }

    /// A single-segment-thick ruled face is triangulated as a strip between
    /// paired bottom/top samples. Generic ear clipping across the strip can
    /// connect mismatched profile parameters and cut through the surface.
    fn try_mesh_ruled(&self, ctx: &Context, face_id: FaceId) -> Result<Option<Vec<[u32; 3]>>> {
        let face = ctx.face(face_id);
        if !face.inners.is_empty() {
            return Ok(None);
        }
        let crate::geom::Surface::Extrusion(ext) = ctx.surface(face.surface) else {
            return Ok(None);
        };
        let lid = face.outer;
        let coedges = ctx.loop_(lid).coedges.clone();
        if coedges.len() != 4 {
            return Ok(None);
        }
        let h = ext.height;
        let eps = h.abs().max(crate::tolerance::MIN_SCALE) * 1e-9;
        let mut bottom: Option<Vec<(Point2, u32)>> = None;
        let mut top: Option<Vec<(Point2, u32)>> = None;
        for cid in coedges {
            let pts = self.coedge_points(ctx, cid);
            if pts.len() < 2 {
                return Ok(None);
            }
            let v0 = pts[0].0.v;
            let v1 = pts[pts.len() - 1].0.v;
            if v0.abs() <= eps && v1.abs() <= eps {
                bottom = Some(pts);
            } else if (v0 - h).abs() <= eps && (v1 - h).abs() <= eps {
                top = Some(pts);
            } else if pts.len() != 2 {
                // a side with samples between its ends is a curve, not a ruling
                // (a marched section ending on both rims): the strip would skip them
                return Ok(None);
            }
        }
        let (Some(b), Some(t)) = (bottom, top) else {
            return Ok(None);
        };
        if b.len() != t.len() || b.len() < 2 {
            return Ok(None);
        }
        let n = b.len();
        // The strip is built counter-clockwise in uv; a clockwise loop (an
        // `AntiAligned` wall, such as a hole drawn with a backwards arc) is
        // flipped so the caller's `AntiAligned` swap yields the outward winding.
        let outline: Vec<(Point2, u32)> = b.iter().chain(t.iter()).copied().collect();
        let clockwise = polygon_area_loop(&outline) < 0.0;
        let mut tris = Vec::with_capacity((n - 1) * 2);
        for i in 0..n - 1 {
            let b0 = b[i].1;
            let b1 = b[i + 1].1;
            let t0 = t[n - 1 - i].1;
            let t1 = t[n - 2 - i].1;
            if clockwise {
                tris.push([b0, t1, b1]);
                tris.push([b0, t0, t1]);
            } else {
                tris.push([b0, b1, t1]);
                tris.push([b0, t1, t0]);
            }
        }
        Ok(Some(tris))
    }

    /// A wall region between two curves that are functions of the profile
    /// parameter `u` (a partial-height wall: the lower chain is the bottom edge
    /// or a cut, the upper chain a cut or the top edge, the sides are
    /// constant-`u` verticals or degenerate). The two chains are merged into a
    /// triangle strip. Ear clipping would fan across the wall and cut through
    /// a curved (arc) wall.
    fn try_mesh_strip(&self, ctx: &Context, face_id: FaceId) -> Result<Option<Vec<[u32; 3]>>> {
        let face = ctx.face(face_id);
        if !face.inners.is_empty()
            || !matches!(
                ctx.surface(face.surface),
                crate::geom::Surface::Extrusion(_)
            )
        {
            return Ok(None);
        }
        let coedges = ctx.loop_(face.outer).coedges.clone();
        if !(3..=4).contains(&coedges.len()) {
            return Ok(None);
        }
        let chains: Vec<Vec<(Point2, u32)>> = coedges
            .iter()
            .map(|&cid| self.coedge_points(ctx, cid))
            .collect();
        if chains.iter().any(|c| c.len() < 2) {
            return Ok(None);
        }
        let (mut umin, mut umax) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in chains.iter().flatten() {
            umin = umin.min(p.0.u);
            umax = umax.max(p.0.u);
        }
        let du = umax - umin;
        if !(du > 0.0) {
            return Ok(None);
        }
        let eps = 1e-9 * du;
        let mut curves: Vec<Vec<(Point2, u32)>> = Vec::new();
        let mut sides: Vec<f64> = Vec::new();
        for c in chains {
            let first = c[0].0.u;
            if c.iter().all(|p| (p.0.u - first).abs() <= eps) {
                // A vertical side: no triangle of the strip uses it. One with a vertex between
                // its ends (two edges, where a flush operand's corner was) needs that vertex.
                if c.len() > 2 || sides.iter().any(|u| (u - first).abs() <= eps) {
                    return Ok(None);
                }
                sides.push(first);
                continue;
            }
            let mut c = c;
            if c[0].0.u > c[c.len() - 1].0.u {
                c.reverse();
            }
            if c.windows(2).any(|w| w[1].0.u < w[0].0.u - eps)
                || (c[0].0.u - umin).abs() > eps
                || (c[c.len() - 1].0.u - umax).abs() > eps
            {
                return Ok(None);
            }
            curves.push(c);
        }
        if curves.len() != 2 {
            return Ok(None);
        }
        let v_at = |c: &[(Point2, u32)], u: f64| {
            for w in c.windows(2) {
                let (a, b) = (w[0].0, w[1].0);
                if u >= a.u - eps && u <= b.u + eps && b.u > a.u {
                    return a.v + (b.v - a.v) * ((u - a.u) / (b.u - a.u)).clamp(0.0, 1.0);
                }
            }
            c[0].0.v
        };
        let um = 0.5 * (umin + umax);
        let (lower, upper) = if v_at(&curves[0], um) <= v_at(&curves[1], um) {
            (&curves[0], &curves[1])
        } else {
            (&curves[1], &curves[0])
        };
        let (mut i, mut j) = (0usize, 0usize);
        let mut tris = Vec::with_capacity(lower.len() + upper.len());
        while i + 1 < lower.len() || j + 1 < upper.len() {
            let advance_lower = if i + 1 >= lower.len() {
                false
            } else if j + 1 >= upper.len() {
                true
            } else {
                lower[i + 1].0.u <= upper[j + 1].0.u
            };
            if advance_lower {
                push_triangle(&mut tris, lower[i].1, lower[i + 1].1, upper[j].1);
                i += 1;
            } else {
                push_triangle(&mut tris, lower[i].1, upper[j + 1].1, upper[j].1);
                j += 1;
            }
        }
        Ok(Some(tris))
    }

    fn loop_points(&self, ctx: &Context, lid: LoopId) -> Vec<(Point2, u32)> {
        let mut out: Vec<(Point2, u32)> = Vec::new();
        for &cid in &ctx.loop_(lid).coedges {
            let list = self.coedge_points(ctx, cid);
            for (i, item) in list.into_iter().enumerate() {
                if i == 0
                    && out
                        .last()
                        .is_some_and(|l| l.1 == item.1 && same_uv(l.0, item.0))
                {
                    continue;
                }
                out.push(item);
            }
        }
        if out.len() > 1
            && out.first().map(|p| p.1) == out.last().map(|p| p.1)
            && same_uv(out[0].0, out[out.len() - 1].0)
        {
            out.pop();
        }
        out
    }

    fn coedge_points(&self, ctx: &Context, cid: CoEdgeId) -> Vec<(Point2, u32)> {
        let c = ctx.coedge(cid);
        let samples = &self.edge_samples[&c.edge];
        let pcurve = ctx.curve2(c.pcurve);
        let mut out = Vec::with_capacity(samples.len());
        let iter: Box<dyn Iterator<Item = &(f64, u32)>> = match c.orientation {
            crate::brep::Orientation::Forward => Box::new(samples.iter()),
            crate::brep::Orientation::Reverse => Box::new(samples.iter().rev()),
        };
        for &(t, vid) in iter {
            out.push((pcurve.eval(t), vid));
        }
        out
    }

    fn finish(self) -> Mesh {
        self.dcel.finish()
    }

    #[cfg(test)]
    fn finish_with_diagnostics(self) -> (Mesh, Vec<FaceMeshDiagnostics>) {
        (self.dcel.finish(), self.diagnostics)
    }
}

/// Two uv points that are the same point of the chart. A shared vertex can have
/// *different* uv on its two sides (a sphere pole or cone apex: one 3D point, a
/// whole row of uv), and then both points belong in the polygon.
fn same_uv(a: Point2, b: Point2) -> bool {
    let scale = a.u.abs().max(a.v.abs()).max(b.u.abs()).max(b.v.abs());
    a.distance(b) <= 1e-9 * scale.max(crate::tolerance::MIN_SCALE)
}

/// Whether `uv` is so close to a parameter singularity (sphere pole, cone apex)
/// that uv bisection stops converging. `length_scale` is the model size: a cone's
/// circle of latitude is "small" relative to it (the test used to compare a length
/// with the absolute number 0.15, so every cone of a few thousandths was
/// singular everywhere).
fn uv_is_parameter_singularity(
    surface: &crate::geom::Surface,
    uv: Point2,
    length_scale: f64,
) -> bool {
    match surface {
        crate::geom::Surface::Sphere(_) => uv.v.cos().abs() <= 0.15,
        crate::geom::Surface::Nurbs(n) if n.is_ellipsoid() => uv.v.cos().abs() <= 0.15,
        crate::geom::Surface::Nurbs(n) if n.is_torus() => false,
        // The elliptic cone's `v` is its source's axial distance, so `dv` is a world
        // length and the ratio below would be dimensionless: compare `du`, the section's
        // world radius per radian, with the length scale itself (it treated the whole
        // cone as its apex at scale 1e3 and refined to the pass cap, gap 4 run 2).
        crate::geom::Surface::Nurbs(n) if n.is_cone() => {
            surface.du(uv.u, uv.v).length() <= 0.15 * length_scale
        }
        // a cone's apex (its `dv` has unit length)
        crate::geom::Surface::Cone(_) | crate::geom::Surface::Nurbs(_) => {
            let du = surface.du(uv.u, uv.v).length();
            let dv = surface.dv(uv.u, uv.v).length();
            du <= 0.15 * dv.max(1e-12) * length_scale
        }
        _ => false,
    }
}

fn periodic_u_period(surface: &crate::geom::Surface) -> Option<f64> {
    let ((u0, u1), _) = surface.domain();
    let span = u1 - u0;
    if !span.is_finite() {
        return None;
    }
    let scale = span.abs().max(1.0).max(u0.abs()).max(u1.abs());
    ((span - std::f64::consts::TAU).abs() <= 1e-9 * scale).then_some(std::f64::consts::TAU)
}

fn wrap_periodic(delta: f64, period: f64) -> f64 {
    (delta + period * 0.5).rem_euclid(period) - period * 0.5
}

fn unwrap_loop_u(points: &mut [(Point2, u32)], period: f64) {
    for i in 1..points.len() {
        let previous = points[i - 1].0.u;
        let mut u = points[i].0.u;
        let ratio = (previous - u) / period;
        // A jump of exactly half a period is a pole traversal (the pole is one
        // point whose `u` is arbitrary): it is not a seam crossing, so keep the
        // value as is instead of letting `round` pick +1 period.
        if (ratio.abs() - 0.5).abs() > 1e-9 {
            u += period * ratio.round();
        }
        points[i].0.u = u;
    }
}

/// Consecutive points that differ by less than the tolerance in `u` (or `v`) lie
/// on a constant-`u` (constant-`v`) line: a latitude circle or a meridian
/// evaluated through trigonometry carries 1e-16 noise, which makes a straight
/// run of the polygon a sequence of microscopic reflex and convex corners that
/// ear clipping cannot work with. Snap each point to its predecessor's value.
fn snap_axis_runs(points: &mut [(Point2, u32)], eps_u: f64, eps_v: f64) {
    for i in 1..points.len() {
        let prev = points[i - 1].0;
        let cur = &mut points[i].0;
        if (cur.u - prev.u).abs() <= eps_u {
            cur.u = prev.u;
        }
        if (cur.v - prev.v).abs() <= eps_v {
            cur.v = prev.v;
        }
    }
}

fn dedupe_loop(points: &mut Vec<(Point2, u32)>, eps_u: f64, eps_v: f64) {
    points.dedup_by(|a, b| {
        a.1 == b.1 && (a.0.u - b.0.u).abs() <= eps_u && (a.0.v - b.0.v).abs() <= eps_v
    });
    // The closing duplicate of the start vertex goes, unless it is the *other*
    // uv image of a pole / apex (same vertex, different uv): then it is a corner.
    // "Same uv" is judged with the loop's own per-axis tolerances, as above, not
    // relative to the two points' coordinates: a corner at the chart's origin,
    // reached through a rotated frame, comes back as (1e-17, -2e-17), which is
    // not "the same" as (0, 0) relative to its own size.
    if points.len() > 1 && points.first().map(|p| p.1) == points.last().map(|p| p.1) {
        let (a, b) = (points[0].0, points[points.len() - 1].0);
        if (a.u - b.u).abs() <= eps_u && (a.v - b.v).abs() <= eps_v {
            points.pop();
        }
    }
}

fn segments_conflict(a: Point2, b: Point2, c: Point2, d: Point2) -> bool {
    // Segments whose boxes are apart can't meet. Exact, and it keeps the signs of
    // `orient2d` (plain floating point) out of it for two collinear pieces of one
    // line, where roundoff can put each on either side of the other.
    if a.u.max(b.u) < c.u.min(d.u)
        || c.u.max(d.u) < a.u.min(b.u)
        || a.v.max(b.v) < c.v.min(d.v)
        || c.v.max(d.v) < a.v.min(b.v)
    {
        return false;
    }
    let o1 = orient2d(a, b, c);
    let o2 = orient2d(a, b, d);
    let o3 = orient2d(c, d, a);
    let o4 = orient2d(c, d, b);
    if o1 == Sign::Zero && point_on_segment(c, a, b) {
        return true;
    }
    if o2 == Sign::Zero && point_on_segment(d, a, b) {
        return true;
    }
    if o3 == Sign::Zero && point_on_segment(a, c, d) {
        return true;
    }
    if o4 == Sign::Zero && point_on_segment(b, c, d) {
        return true;
    }
    o1 != o2 && o3 != o4
}

/// Spec `boolean-ops.md` §7.5 (R2, kind 4): loops may meet at coincident but
/// distinct vertices. True when two boundary segments touch only at such a
/// point: an endpoint of each at one position, without overlapping.
fn meet_at_coincident_vertices(a: Point2, b: Point2, c: Point2, d: Point2) -> bool {
    let close = |p: Point2, q: Point2| p.distance(q) <= 1e-12 * (1.0 + p.u.abs().max(p.v.abs()));
    let (p, q1, q2) = if close(a, c) {
        (a, b, d)
    } else if close(a, d) {
        (a, b, c)
    } else if close(b, c) {
        (b, a, d)
    } else if close(b, d) {
        (b, a, c)
    } else {
        return false;
    };
    !(orient2d(p, q1, q2) == Sign::Zero
        && (point_on_segment(q2, p, q1) || point_on_segment(q1, p, q2)))
}

/// Whether the loop's segments `i` and `j` are the two sides of a slit: it goes out along a line
/// and straight back (a cut that touches the wall along a line). All the points on the loop
/// between them, one way round or the other, are then on that line.
fn walks_a_slit(loop_: &[(Point2, u32)], i: usize, j: usize) -> bool {
    let n = loop_.len();
    let at = |k: usize| loop_[k % n].0;
    let d = at(i + 1) - at(i);
    let e = at(j + 1) - at(j);
    if d.u * e.u + d.v * e.v >= 0.0 {
        return false;
    }
    let len = d.u.hypot(d.v);
    let on_line = |p: Point2| {
        let w = p - at(i);
        d.cross(w).abs() <= 1e-12 * len * (1.0 + p.u.abs().max(p.v.abs()))
    };
    (i + 2..=j + 1).all(|k| on_line(at(k))) || (j..=i + n).all(|k| on_line(at(k)))
}

fn validate_domain_loops(
    loops: &[Vec<(Point2, u32)>],
    face_id: FaceId,
    check_intersections: bool,
) -> Result<()> {
    if loops.is_empty() || loops[0].len() < 3 {
        return topology(format!("face {face_id:?} has an empty or tiny outer loop"));
    }
    for (loop_index, loop_) in loops.iter().enumerate() {
        if loop_.len() < 3 {
            return topology(format!(
                "face {face_id:?} loop {loop_index} has fewer than three samples"
            ));
        }
        let n = loop_.len();
        for i in 0..n {
            let a = loop_[i];
            let b = loop_[(i + 1) % n];
            if a.1 == b.1 && a.0.distance(b.0) <= 1e-12 {
                return topology(format!(
                    "face {face_id:?} loop {loop_index} has a zero-length edge"
                ));
            }
            if check_intersections {
                for j in (i + 1)..n {
                    if j == i || (j + 1) % n == i || (i + 1) % n == j {
                        continue;
                    }
                    let c = loop_[j];
                    let d = loop_[(j + 1) % n];
                    if a.1 == c.1 || a.1 == d.1 || b.1 == c.1 || b.1 == d.1 {
                        continue;
                    }
                    if meet_at_coincident_vertices(a.0, b.0, c.0, d.0) {
                        continue;
                    }
                    if walks_a_slit(loop_, i, j) {
                        continue;
                    }
                    if segments_conflict(a.0, b.0, c.0, d.0) {
                        return topology(format!(
                            "face {face_id:?} loop {loop_index} is self-intersecting"
                        ));
                    }
                }
            }
        }
    }

    let outer: Vec<Point2> = loops[0].iter().map(|p| p.0).collect();
    let tol = crate::tolerance::Tolerance::default();
    if check_intersections {
        for (loop_index, loop_) in loops.iter().enumerate().skip(1) {
            let hole: Vec<Point2> = loop_.iter().map(|p| p.0).collect();
            match crate::pip2d::classify_sampled(hole[0], std::slice::from_ref(&outer), &tol) {
                Ok(crate::pip2d::Containment::Inside) => {}
                Ok(_) => {
                    return topology(format!(
                        "face {face_id:?} hole {loop_index} is not inside the outer loop"
                    ));
                }
                Err(_) => {
                    return topology(format!(
                        "face {face_id:?} hole {loop_index} containment could not be classified"
                    ));
                }
            }
        }
    }

    // Cross-loop crossings. Hole containment above catches most cases, but a
    // hole can still cross the outer loop twice; check all non-shared edges.
    if check_intersections {
        for i in 0..loops.len() {
            for j in (i + 1)..loops.len() {
                for ai in 0..loops[i].len() {
                    let a = loops[i][ai];
                    let b = loops[i][(ai + 1) % loops[i].len()];
                    for bi in 0..loops[j].len() {
                        let c = loops[j][bi];
                        let d = loops[j][(bi + 1) % loops[j].len()];
                        if a.1 == c.1 || a.1 == d.1 || b.1 == c.1 || b.1 == d.1 {
                            continue;
                        }
                        if meet_at_coincident_vertices(a.0, b.0, c.0, d.0) {
                            continue;
                        }
                        if segments_conflict(a.0, b.0, c.0, d.0) {
                            return topology(format!(
                                "face {face_id:?} loops {i} and {j} intersect"
                            ));
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

fn validate_face_pcurves(
    ctx: &Context,
    face_id: FaceId,
    surface: &crate::geom::Surface,
    period: Option<f64>,
    scale: f64,
) -> Result<()> {
    let face = ctx.face(face_id);
    let tol = 1e-7 * scale.max(crate::tolerance::MIN_SCALE);
    // The same-point test compares 3D points, so its tolerance is the face's 3D
    // size, not its uv's: at a sphere's pole under a 1e3 scale the projection's
    // 1.5e-8 rad of v is 7.5e-6 in 3D, which a uv-sized 6e-7 rejected.
    let tol_3d = 1e-7
        * ctx
            .face_bbox(face_id)
            .diagonal()
            .max(crate::tolerance::MIN_SCALE);
    for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
        for &cid in &ctx.loop_(*lid).coedges {
            let coedge = ctx.coedge(cid);
            let edge = ctx.edge(coedge.edge);
            if edge.v0 == edge.v1 {
                continue;
            }
            let curve = ctx.curve3(edge.curve);
            let pcurve = ctx.curve2(coedge.pcurve);
            for k in 0..=8 {
                let t = edge.t0 + (edge.t1 - edge.t0) * k as f64 / 8.0;
                let projected = surface.project_uv(curve.eval(t)).ok_or_else(|| {
                    crate::error::JefScadError::Topology(format!(
                        "face {face_id:?} pcurve has no surface projection"
                    ))
                })?;
                let uv = pcurve.eval(t);
                let mut du = uv.u - projected.u;
                if let Some(period) = period {
                    du = wrap_periodic(du, period);
                }
                let dv = uv.v - projected.v;
                let uv_error = du.hypot(dv);
                // At a pole every u maps to the same surface point, so also
                // accept a pcurve/projection pair that evaluates to the same
                // 3D location.
                let same_point = surface
                    .eval(uv.u, uv.v)
                    .distance(surface.eval(projected.u, projected.v))
                    <= tol_3d;
                if uv_error > tol && !same_point {
                    return topology(format!(
                        "face {face_id:?} pcurve disagrees with its 3D edge: {uv:?} vs {projected:?}"
                    ));
                }
            }
        }
    }
    Ok(())
}

fn normalize_face_domain(
    ctx: &Context,
    face_id: FaceId,
    surface: &crate::geom::Surface,
    loops: &mut Vec<Vec<(Point2, u32)>>,
) -> Result<()> {
    // Per-axis tolerances: uv is anisotropic, so each axis is scaled by the
    // magnitude of its own coordinates.
    let axis_scale = |pick: fn(&Point2) -> f64| {
        loops
            .iter()
            .flat_map(|l| l.iter())
            .fold(crate::tolerance::MIN_SCALE, |scale, p| {
                scale.max(pick(&p.0).abs())
            })
    };
    let eps_u = 1e-11 * axis_scale(|p| p.u);
    let eps_v = 1e-11 * axis_scale(|p| p.v);
    let eps_area = eps_u * eps_v;
    for loop_ in loops.iter_mut() {
        dedupe_loop(loop_, eps_u, eps_v);
        snap_axis_runs(loop_, eps_u, eps_v);
    }

    let period = periodic_u_period(surface);
    if let Some(period) = period {
        // Unwrapping a multi-loop periodic chart can change the hole winding
        // relative to the outer loop. Keep the legacy pcurve branch for those
        // faces until the full periodic PSLG builder lands; single-loop
        // trimmed pieces benefit immediately.
        if loops.len() == 1 {
            unwrap_loop_u(&mut loops[0], period);
        }
    }

    let outer_area = polygon_area_loop(&loops[0]);
    if outer_area.abs() <= eps_area {
        return topology(format!("face {face_id:?} outer loop has zero area"));
    }
    if outer_area < 0.0 {
        for loop_ in loops.iter_mut() {
            loop_.reverse();
        }
    }
    for (hole_index, loop_) in loops.iter_mut().enumerate().skip(1) {
        let area = polygon_area_loop(loop_);
        if area.abs() <= eps_area {
            return topology(format!("face {face_id:?} hole {hole_index} has zero area"));
        }
        if area > 0.0 {
            loop_.reverse();
        }
    }

    // Self-intersection in a periodic UV chart can be a legitimate seam
    // representation. Full seam unwrapping is still follow-up work; keep the
    // strict check for non-periodic domains and validate pcurves for both.
    validate_domain_loops(loops, face_id, period.is_none())?;
    // Validation compares uv errors of both axes against one tolerance; it only
    // flags gross pcurve/edge disagreement, so the larger axis scale is used.
    let scale = eps_u.max(eps_v) / 1e-11;
    validate_face_pcurves(ctx, face_id, surface, period, scale)?;
    Ok(())
}

#[cfg(test)]
fn face_mesh_diagnostics(
    ctx: &Context,
    face_id: FaceId,
    surface: &crate::geom::Surface,
    loop_ids: &[LoopId],
    all_loops: &[Vec<(Point2, u32)>],
    tris: &[[u32; 3]],
    uv_by_vertex: &HashMap<u32, Point2>,
    position: impl Fn(u32) -> Point3,
) -> FaceMeshDiagnostics {
    use crate::quality::triangle_quality;

    let loop_coedges = loop_ids
        .iter()
        .map(|&lid| ctx.loop_(lid).coedges.len())
        .sum();
    let boundary_samples = all_loops.iter().map(Vec::len).sum();
    let outer_uv_area = all_loops
        .first()
        .map(|loop_| polygon_area_loop(loop_).abs())
        .unwrap_or(0.0);

    let mut coarse_uv_area = 0.0;
    let mut coarse_3d_area = 0.0;
    let mut coarse_min_angle = f64::INFINITY;
    let mut coarse_max_aspect: f64 = 0.0;
    let mut coarse_min_edge = f64::INFINITY;
    let mut coarse_max_edge: f64 = 0.0;
    for tri in tris {
        let [a, b, c] = [position(tri[0]), position(tri[1]), position(tri[2])];
        let quality = triangle_quality(a, b, c);
        coarse_3d_area += quality.area;
        coarse_min_angle = coarse_min_angle.min(quality.min_angle_rad);
        coarse_max_aspect = coarse_max_aspect.max(quality.aspect_ratio);
        coarse_min_edge = coarse_min_edge.min(quality.min_edge_length);
        coarse_max_edge = coarse_max_edge.max(quality.max_edge_length);

        if let (Some(ua), Some(ub), Some(uc)) = (
            uv_by_vertex.get(&tri[0]).copied(),
            uv_by_vertex.get(&tri[1]).copied(),
            uv_by_vertex.get(&tri[2]).copied(),
        ) {
            coarse_uv_area += 0.5 * (ub - ua).cross(uc - ua).abs();
        }
    }

    FaceMeshDiagnostics {
        source: face_id,
        surface: surface.type_name(),
        loop_coedges,
        boundary_samples,
        outer_uv_area,
        coarse_triangles: tris.len(),
        coarse_uv_area,
        coarse_3d_area,
        coarse_min_angle,
        coarse_max_aspect,
        coarse_min_edge,
        coarse_max_edge,
        final_triangles: 0,
    }
}

fn faces_for_source(mesh: &Mesh, source_face: FaceId) -> Vec<MeshFaceId> {
    mesh.faces()
        .filter_map(|(face_id, face)| (face.source == Some(source_face)).then_some(face_id))
        .collect()
}

fn face_normal(mesh: &Mesh, face: MeshFaceId) -> Option<Point3> {
    let [a, b, c] = mesh.triangle_positions(face);
    (b - a).cross(c - a).normalize()
}

fn face_edges(mesh: &Mesh, face: MeshFaceId) -> [MeshEdgeId; 3] {
    let start = mesh.face(face).half_edge;
    let h0 = mesh.half_edge(start);
    let h1 = mesh.half_edge(h0.next);
    let h2 = mesh.half_edge(h1.next);
    [h0.edge, h1.edge, h2.edge]
}

fn edge_is_splittable(mesh: &Mesh, edge: MeshEdgeId) -> bool {
    let data = mesh.edge(edge);
    !data.locked
        && !data.feature
        && data.source.is_none()
        && mesh.half_edge(data.half_edge).twin.is_some()
}

/// The sampled boundary of a ball's or an ellipsoid's face; empty for the other surfaces.
struct FaceRim {
    vertices: HashSet<crate::mesh::MeshVertexId>,
    segments: Vec<(Point3, Point3)>,
    /// How far the true boundary may be from the segments.
    deflection: f64,
}

impl FaceRim {
    fn new(
        mesh: &Mesh,
        faces: &[MeshFaceId],
        surface: crate::geom::Surface,
        deflection: f64,
    ) -> Self {
        let mut rim = Self {
            vertices: HashSet::new(),
            segments: Vec::new(),
            deflection,
        };
        let ball = match surface {
            crate::geom::Surface::Sphere(_) => true,
            crate::geom::Surface::Nurbs(n) => n.is_ellipsoid(),
            _ => false,
        };
        if !ball {
            return rim;
        }
        for edge in faces.iter().flat_map(|&f| face_edges(mesh, f)) {
            if edge_is_splittable(mesh, edge) {
                continue;
            }
            if let Some((a, b)) = mesh.edge_endpoints(edge) {
                rim.vertices.extend([a, b]);
                rim.segments
                    .push((mesh.vertex(a).position, mesh.vertex(b).position));
            }
        }
        rim
    }

    fn is_near(&self, p: Point3) -> bool {
        self.segments.iter().any(|&(a, b)| {
            let ab = b - a;
            let t = ((p - a).dot(ab) / ab.dot(ab)).clamp(0.0, 1.0);
            p.distance(a + ab * t) <= self.deflection
        })
    }
}

fn edge_split_metrics(
    mesh: &Mesh,
    edge: MeshEdgeId,
    surface: crate::geom::Surface,
    rim: &FaceRim,
) -> Option<(Point3, Point2, f64, f64)> {
    if !edge_is_splittable(mesh, edge) {
        return None;
    }
    let h0 = mesh.edge(edge).half_edge;
    let h1 = mesh.half_edge(h0).twin?;
    let h0_next = mesh.half_edge(h0).next;
    let (uv0, uv1) = (mesh.half_edge(h0).uv?, mesh.half_edge(h0_next).uv?);
    // An extrusion wall's `u` is its profile's parameter over the face's own
    // range, never periodic: an arc wall of exactly half a circle has edges whose
    // ends differ by pi in `u`, and wrapping put their midpoint on the back of the
    // circle (gap 1, 2026-12-17).
    let wall = matches!(surface, crate::geom::Surface::Extrusion(_));
    // Periodic faces can store the two endpoints on different u branches.
    // Interpolate in the branch closest to the first endpoint.
    let mut u1 = uv1.u;
    while !wall && u1 - uv0.u > std::f64::consts::PI {
        u1 -= std::f64::consts::TAU;
    }
    while !wall && u1 - uv0.u < -std::f64::consts::PI {
        u1 += std::f64::consts::TAU;
    }
    // A torus's `v` (the tube angle) is periodic too: a face that reaches the inner
    // equator (v = pi) has midpoints that project onto the -pi branch (gap 2).
    let elliptic_torus = matches!(surface, crate::geom::Surface::Nurbs(n) if n.is_torus());
    let torus = matches!(surface, crate::geom::Surface::Torus(_)) || elliptic_torus;
    // An edge from the outer equator to the inner one has ends exactly pi apart, up to
    // rounding: on the elliptic torus a rounding past pi must not wrap it onto the
    // other half of the tube (gap 4 run 2; the circular torus projects its midpoints).
    let half = std::f64::consts::PI * if elliptic_torus { 1.0 + 1e-9 } else { 1.0 };
    let wrap_v = |mut v: f64| {
        // Strictly beyond pi, as for `u`: an edge from the outer equator (v = 0) to
        // the inner one (v = pi) keeps its ends.
        while torus && v - uv0.v > half {
            v -= std::f64::consts::TAU;
        }
        while torus && v - uv0.v < -half {
            v += std::f64::consts::TAU;
        }
        v
    };
    let v1 = wrap_v(uv1.v);
    let uv_mid = Point2::new((uv0.u + u1) * 0.5, (uv0.v + v1) * 0.5);
    let p0 = mesh.vertex(mesh.half_edge(h0).origin).position;
    let p1 = mesh.vertex(mesh.half_edge(h0_next).origin).position;
    let chord_mid = (p0 + p1) * 0.5;

    // Project the 3D chord midpoint when possible. This is more robust than a
    // UV midpoint at parameter singularities such as a sphere pole, where the
    // pole has an arbitrary u and a straight UV line does not follow the
    // surface between the endpoints. Keep the result on the face's u branch.
    let mut mid_uv = surface
        .project_uv(chord_mid)
        .map(|mut p| {
            while !wall && p.u - uv0.u > std::f64::consts::PI {
                p.u -= std::f64::consts::TAU;
            }
            while !wall && p.u - uv0.u < -std::f64::consts::PI {
                p.u += std::f64::consts::TAU;
            }
            p.v = wrap_v(p.v);
            p
        })
        .unwrap_or(uv_mid);
    if !mid_uv.u.is_finite() || !mid_uv.v.is_finite() {
        mid_uv = uv_mid;
    }
    // On a wall, the chord between the two ends of a half-circle arc passes through
    // the arc's axis, where every point of the arc is closest: the projection lands
    // on an end, a vertex of the edge. The midpoint lies between the ends in `u`.
    let margin = 1e-3 * (u1 - uv0.u).abs();
    if wall
        && margin > 0.0
        && !(mid_uv.u > uv0.u.min(u1) + margin && mid_uv.u < uv0.u.max(u1) - margin)
    {
        mid_uv = uv_mid;
    }
    // The same between the opposite seams of a half cylinder or cone: the chord meets the axis,
    // or its midpoint lies over one of the ends. Not at a cone's tip, which has no angle.
    let ruled = match surface {
        crate::geom::Surface::Cylinder(_) | crate::geom::Surface::Cone(_) => true,
        crate::geom::Surface::Nurbs(n) => n.is_cone(),
        _ => false,
    };
    if ruled && ((u1 - uv0.u).abs() - std::f64::consts::PI).abs() <= 1e-6 {
        let (r0, r1) = (
            surface.du(uv0.u, uv0.v).length(),
            surface.du(uv1.u, uv1.v).length(),
        );
        if r0.min(r1) > 1e-6 * r0.max(r1) {
            mid_uv = uv_mid;
        }
    }
    // On a ball, an edge that joins two samples of a rim and skips one between them has its
    // midpoint on the rim, if that is a great circle: at the skipped sample, which would then
    // have a second vertex. The uv midpoint is inside the face. (A pole has no `u`.)
    if rim.vertices.contains(&mesh.half_edge(h0).origin)
        && rim.vertices.contains(&mesh.half_edge(h0_next).origin)
        && uv0.v.cos().abs().min(uv1.v.cos().abs()) > 1e-9
        && rim.is_near(surface.eval(mid_uv.u, mid_uv.v))
    {
        mid_uv = uv_mid;
    }
    // On a torus, a chord across the tube (from the outer equator to the inner one)
    // passes near the core circle, where every tube angle is about as close: the
    // projection lands anywhere around the tube, off the face (gap 2). Within half
    // the tube radius of the core, the midpoint is the uv midpoint.
    if let crate::geom::Surface::Torus(t) = surface {
        let local = chord_mid - t.center;
        let h = local.dot(t.axis);
        let radial = (local - t.axis * h).length();
        let to_core = ((radial - t.major_radius).powi(2) + h * h).sqrt();
        if to_core < 0.5 * t.minor_radius.abs() {
            mid_uv = uv_mid;
        }
    }
    if let crate::geom::Surface::Nurbs(n) = surface
        && n.is_torus()
    {
        // An elliptic torus has no singular point, so the uv midpoint is always on the
        // surface and on the face's branch; projecting a chord across its stretched tube
        // could land on the far side of the tube, off the face (gap 4 run 2).
        mid_uv = uv_mid;
    }
    let surface_mid = surface.eval(mid_uv.u, mid_uv.v);
    let deviation = surface_mid.distance(chord_mid);

    // Prefer exact surface normals at the edge endpoints: facet normals on a
    // near-degenerate triangle are noisy and can keep an edge "bad" forever.
    let angle = match (surface.normal(uv0.u, uv0.v), surface.normal(uv1.u, uv1.v)) {
        (Some(a), Some(b)) => a.cross(b).length().atan2(a.dot(b)),
        _ => match (
            mesh.half_edge(h0)
                .face
                .and_then(|face| face_normal(mesh, face)),
            mesh.half_edge(h1)
                .face
                .and_then(|face| face_normal(mesh, face)),
        ) {
            (Some(a), Some(b)) => a.cross(b).length().atan2(a.dot(b)),
            _ => 0.0,
        },
    };
    Some((surface_mid, mid_uv, deviation, angle))
}

/// Return the exact surface midpoint and its UV when the edge needs a split.
fn edge_split_data(
    mesh: &Mesh,
    edge: MeshEdgeId,
    surface: crate::geom::Surface,
    params: &MeshParams,
    rim: &FaceRim,
) -> Option<(Point3, Point2)> {
    let (surface_mid, mid_uv, deviation, angle) = edge_split_metrics(mesh, edge, surface, rim)?;
    let h0 = mesh.edge(edge).half_edge;
    let h0_next = mesh.half_edge(h0).next;
    let uv0 = mesh.half_edge(h0).uv?;
    let uv1 = mesh.half_edge(h0_next).uv?;
    // The mesh deflection is 1e-3 of the bbox diagonal; a diagonal of 3 is the
    // reference (a unit cone) at which the historical absolute 0.15 was tuned.
    let length_scale = params.linear_deflection * 1e3 / 3.0;
    let cone = match surface {
        crate::geom::Surface::Cone(_) => true,
        crate::geom::Surface::Nurbs(n) => n.is_cone(),
        _ => false,
    };
    if cone {
        // An edge that reaches the tip is a ruling, which is straight. (Its own angle there is
        // arbitrary, so the normals say nothing.) Everywhere else on a cone the deviation and
        // the angle are exact, however near the tip: they don't need the length target below,
        // which cut a slender cone's rulings into thousands of pieces.
        let at_tip = |v: f64, other: f64| v.abs() <= 1e-9 * other.abs();
        if at_tip(uv0.v, uv1.v) || at_tip(uv1.v, uv0.v) {
            return None;
        }
        return (deviation > params.linear_deflection || angle > params.angular_deflection)
            .then_some((surface_mid, mid_uv));
    }
    if uv_is_parameter_singularity(&surface, uv0, length_scale)
        || uv_is_parameter_singularity(&surface, uv1, length_scale)
    {
        // Near a pole the UV chart is singular, so use a 3D edge-length target
        // derived from the deflection instead of the recursive UV variance.
        let target = match surface {
            crate::geom::Surface::Sphere(s) => (8.0 * s.radius * params.linear_deflection).sqrt(),
            // the smallest radius of curvature anywhere on the ellipsoid
            crate::geom::Surface::Nurbs(n) => {
                let v = uv0.v.abs().max(uv1.v.abs());
                let radius = n.min_curvature_radius_at(v).max(1e-12);
                (8.0 * radius * params.linear_deflection).sqrt()
            }
            _ => return None,
        };
        let p0 = mesh.vertex(mesh.half_edge(h0).origin).position;
        let p1 = mesh.vertex(mesh.half_edge(h0_next).origin).position;
        return (p0.distance(p1) > target).then_some((surface_mid, mid_uv));
    }
    (deviation > params.linear_deflection || angle > params.angular_deflection)
        .then_some((surface_mid, mid_uv))
}

fn sample_curve(
    curve: &crate::geom::Curve3,
    t0: f64,
    t1: f64,
    params: &MeshParams,
    out: &mut Vec<f64>,
    depth: &mut usize,
) {
    if out.is_empty() {
        out.push(t0);
    }
    if *depth >= 20 {
        out.push(t1);
        return;
    }
    let p0 = curve.eval(t0);
    let p1 = curve.eval(t1);
    let tm = 0.5 * (t0 + t1);
    let pm = curve.eval(tm);
    let chord_mid = p0.lerp(p1, 0.5);
    // The midpoint alone misses an S-shaped piece (a cubic with an inflection):
    // its midpoint can lie on the chord, with parallel end tangents, while its
    // quarter points stand off it on either side. Their distance to the chord
    // counts too; for a convex piece (an arc) it is below the midpoint's, so
    // those sample as before (G-8, 2026-12-18: a wavy cubic cap's sides were
    // chords that a section circle inside the true outline crossed).
    let off_chord = |t: f64| {
        let p = curve.eval(t);
        let d = p1 - p0;
        let len2 = d.dot(d);
        let s = if len2 > 0.0 {
            ((p - p0).dot(d) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        p.distance(p0 + d * s)
    };
    let deviation = pm
        .distance(chord_mid)
        .max(off_chord(t0 + 0.25 * (t1 - t0)))
        .max(off_chord(t0 + 0.75 * (t1 - t0)));
    let d0 = curve.dt(t0);
    let d1 = curve.dt(t1);
    let angle = match (d0.normalize(), d1.normalize()) {
        (Some(a), Some(b)) => a.cross(b).length().atan2(a.dot(b)),
        _ => 0.0,
    };
    // A numeric section edge gets at least four segments: one that is nearly straight
    // in 3D can still bound a thin region of a curved face, and with its two ends
    // alone the face's uv loop collapsed onto its other edge (gap 2: a plane cutting
    // a groove's lip next to its corner circle).
    let numeric_min = matches!(curve, crate::geom::Curve3::Numeric(_)) && *depth < 2;
    let need_split =
        deviation > params.linear_deflection || angle > params.angular_deflection || numeric_min;
    if need_split && (t1 - t0).abs() > 1e-12 {
        *depth += 1;
        sample_curve(curve, t0, tm, params, out, depth);
        sample_curve(curve, tm, t1, params, out, depth);
        *depth -= 1;
    } else {
        out.push(t1);
    }
}

// ---------------------------------------------------------------------------
// uv triangulation
// ---------------------------------------------------------------------------

fn push_triangle(tris: &mut Vec<[u32; 3]>, a: u32, b: u32, c: u32) {
    if a != b && b != c && c != a {
        tris.push([a, b, c]);
    }
}

fn polygon_area_loop(pts: &[(Point2, u32)]) -> f64 {
    let mut a = 0.0;
    for i in 0..pts.len() {
        a += 0.5 * pts[i].0.cross(pts[(i + 1) % pts.len()].0);
    }
    a
}

#[derive(Clone, Copy)]
enum BridgeMode {
    OuterThenAny,
    Any,
    OuterOnly,
}

/// Placeholder mesh ids for Steiner vertices made while triangulating one face,
/// counting down from `u32::MAX`; the caller makes them real vertices.
const STEINER_BASE: u32 = u32::MAX;
const MAX_STEINERS: u32 = 1 << 20;

fn steiner_id(k: usize) -> u32 {
    STEINER_BASE - k as u32
}

fn steiner_index(id: u32) -> Option<usize> {
    (id > STEINER_BASE - MAX_STEINERS).then(|| (STEINER_BASE - id) as usize)
}

/// Triangulate a face's loops (the outer first) by bridging each hole into the
/// outer polygon and ear clipping. Returns the triangles and the uv of each
/// Steiner vertex they use (ids from `steiner_id`): a bridge that would run along
/// a mesh segment another face owns (a b-rep edge's sample segment, or another
/// face's diagonal) goes through a new vertex at its uv midpoint instead, so the
/// segment never gains a third triangle (G-8, the hole's neck; 2026-12-18).
fn triangulate_with_holes(
    loops: &[Vec<(Point2, u32)>],
    used_diagonals: &mut std::collections::HashSet<(u32, u32)>,
    boundary_segments: &std::collections::HashSet<(u32, u32)>,
    position: &dyn Fn(u32) -> Point3,
    surface_point: &dyn Fn(Point2) -> Point3,
    avoid_chords: bool,
) -> Result<(Vec<[u32; 3]>, Vec<Point2>)> {
    if loops.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let outer_ids: std::collections::HashSet<u32> = loops[0].iter().map(|p| p.1).collect();
    let holes = loops[1..].to_vec();

    let mut orders: Vec<Vec<Vec<(Point2, u32)>>> = Vec::new();
    let mut right_to_left = holes.clone();
    right_to_left.sort_by(|a, b| hole_max_u(b).total_cmp(&hole_max_u(a)));
    orders.push(right_to_left);
    let mut left_to_right = holes.clone();
    left_to_right.sort_by(|a, b| hole_max_u(a).total_cmp(&hole_max_u(b)));
    orders.push(left_to_right);
    let mut area_desc = holes.clone();
    area_desc.sort_by(|a, b| hole_bbox_area(b).total_cmp(&hole_bbox_area(a)));
    orders.push(area_desc);
    let mut area_asc = holes;
    area_asc.sort_by(|a, b| hole_bbox_area(a).total_cmp(&hole_bbox_area(b)));
    orders.push(area_asc);

    for ordered in orders {
        for mode in [
            BridgeMode::OuterThenAny,
            BridgeMode::Any,
            BridgeMode::OuterOnly,
        ] {
            let mut poly = loops[0].clone();
            let mut steiners: Vec<Point2> = Vec::new();
            let mut ok = true;
            for hole in &ordered {
                match bridge_hole(
                    &poly,
                    hole,
                    &outer_ids,
                    mode,
                    used_diagonals,
                    boundary_segments,
                    &mut steiners,
                ) {
                    Ok(next) => poly = next,
                    Err(_) => {
                        ok = false;
                        break;
                    }
                }
            }
            if !ok {
                continue;
            }
            let steiner_uvs = steiners.clone();
            let position_with = |id: u32| match steiner_index(id) {
                Some(k) => surface_point(steiner_uvs[k]),
                None => position(id),
            };
            // A diagonal along a b-rep edge's sample segment would give that
            // segment a third triangle whichever face is meshed first (a chord
            // across a cylinder half between two seam vertices is the bore's
            // seam line: item (b), 2026-12-18), so it is avoided as a used one.
            // The polygon's own sides are never diagonals.
            let mut attempt_used = used_diagonals.clone();
            let own: std::collections::HashSet<(u32, u32)> = (0..poly.len())
                .map(|i| {
                    let (a, b) = (poly[i].1, poly[(i + 1) % poly.len()].1);
                    if a < b { (a, b) } else { (b, a) }
                })
                .collect();
            let borrowed: Vec<(u32, u32)> = boundary_segments
                .iter()
                .filter(|pair| !own.contains(pair) && !used_diagonals.contains(pair))
                .copied()
                .collect();
            attempt_used.extend(borrowed.iter().copied());
            match ear_clip_avoiding_used(&poly, &mut attempt_used, &position_with, avoid_chords) {
                Ok(tris) => {
                    for pair in &borrowed {
                        attempt_used.remove(pair);
                    }
                    *used_diagonals = attempt_used;
                    return Ok((tris, steiners));
                }
                Err(e) => {
                    if std::env::var("JEF_DEBUG").is_ok() {
                        eprintln!("EARFAIL n={} {e}", poly.len());
                    }
                }
            }
        }
    }
    if std::env::var("JEF_DEBUG").is_ok() {
        for (i, l) in loops.iter().enumerate() {
            eprintln!(
                "TRIFAIL loop {i} ({} pts): {:?}",
                l.len(),
                l.iter()
                    .step_by(1)
                    .map(|p| (p.0.u, p.0.v, p.1))
                    .collect::<Vec<_>>()
            );
        }
    }
    degenerate("failed to triangulate face with holes")
}

fn hole_max_u(hole: &[(Point2, u32)]) -> f64 {
    hole.iter().map(|p| p.0.u).fold(f64::NEG_INFINITY, f64::max)
}

fn hole_bbox_area(hole: &[(Point2, u32)]) -> f64 {
    let mut lo = Point2::new(f64::INFINITY, f64::INFINITY);
    let mut hi = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in hole {
        lo = Point2::new(lo.u.min(p.0.u), lo.v.min(p.0.v));
        hi = Point2::new(hi.u.max(p.0.u), hi.v.max(p.0.v));
    }
    (hi.u - lo.u) * (hi.v - lo.v)
}

fn bridge_hole(
    poly: &[(Point2, u32)],
    hole: &[(Point2, u32)],
    outer_ids: &std::collections::HashSet<u32>,
    mode: BridgeMode,
    used_diagonals: &std::collections::HashSet<(u32, u32)>,
    boundary_segments: &std::collections::HashSet<(u32, u32)>,
    steiners: &mut Vec<Point2>,
) -> Result<Vec<(Point2, u32)>> {
    if hole.len() < 3 {
        return degenerate("hole has fewer than three vertices");
    }
    // Rightmost hole vertex.
    let h = hole
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| {
            a.0.u
                .partial_cmp(&b.0.u)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(
                    a.0.v
                        .partial_cmp(&b.0.v)
                        .unwrap_or(std::cmp::Ordering::Equal),
                )
        })
        .map(|(i, _)| i)
        .unwrap();
    let hp = hole[h].0;
    // A bridge is an edge of the mesh between two boundary vertices: one another
    // face already has (a chord of a curved face on the same section curves, gap 2)
    // is taken only when no other bridge is visible.
    let hid = hole[h].1;
    let used = |id: u32| used_diagonals.contains(&if hid < id { (hid, id) } else { (id, hid) });
    // A bridge through a third vertex (corners of an outline and a hole on one line, as in many
    // letters) leaves that vertex on the side of a later ear, which then folds the polygon over
    // itself and loses a triangle: it too is taken only when there is no other.
    let find_with = |restrict_outer: bool, avoid_used: bool, clear: bool| -> Option<(usize, f64)> {
        let mut best: Option<(usize, f64)> = None;
        for (k, &(c, _)) in poly.iter().enumerate() {
            if restrict_outer && !outer_ids.contains(&poly[k].1) {
                continue;
            }
            if avoid_used && used(poly[k].1) {
                continue;
            }
            if c.u + 1e-12 < hp.u {
                continue;
            }
            if c.distance(hp) <= 0.0 {
                continue;
            }
            if !bridge_visible(hp, c, poly, hole, k) {
                continue;
            }
            if clear && passes_through_a_vertex(hp, c, poly, hole) {
                continue;
            }
            let d = c.distance(hp);
            if best.map(|(_, bd)| d < bd).unwrap_or(true) {
                best = Some((k, d));
            }
        }
        best
    };
    let find = |clear: bool| {
        let to = |restrict_outer: bool| {
            find_with(restrict_outer, true, clear)
                .or_else(|| find_with(restrict_outer, false, clear))
        };
        match mode {
            BridgeMode::OuterThenAny => to(true).or_else(|| to(false)),
            BridgeMode::Any => to(false),
            BridgeMode::OuterOnly => to(true),
        }
    };
    let best = find(true).or_else(|| find(false));
    let k = match best {
        Some((k, _)) => k,
        None => return degenerate("no visible bridge from hole to outer loop"),
    };
    let rotated: Vec<(Point2, u32)> = hole[h..].iter().chain(hole[..h].iter()).copied().collect();
    // A bridge along a segment another face owns (the hole's neck spanned by a
    // b-rep edge of two other faces: G-8) goes through a Steiner vertex at its
    // middle; the face then never has that segment as a triangle edge.
    let kid = poly[k].1;
    let pair = if hid < kid { (hid, kid) } else { (kid, hid) };
    let split = (boundary_segments.contains(&pair) || used_diagonals.contains(&pair))
        && steiners.len() < MAX_STEINERS as usize;
    let mid = split.then(|| {
        let uv = Point2::new(0.5 * (hp.u + poly[k].0.u), 0.5 * (hp.v + poly[k].0.v));
        steiners.push(uv);
        (uv, steiner_id(steiners.len() - 1))
    });
    let mut out = Vec::with_capacity(poly.len() + rotated.len() + 4);
    out.extend_from_slice(&poly[..=k]);
    out.extend(mid);
    out.extend_from_slice(&rotated);
    out.push(hole[h]);
    out.extend(mid);
    out.push(poly[k]);
    out.extend_from_slice(&poly[k + 1..]);
    Ok(out)
}

fn bridge_visible(
    a: Point2,
    b: Point2,
    poly: &[(Point2, u32)],
    hole: &[(Point2, u32)],
    bridge_index: usize,
) -> bool {
    let n = poly.len();
    for i in 0..n {
        let j = (i + 1) % n;
        if i == bridge_index || j == bridge_index {
            continue; // shares endpoint b
        }
        if segments_properly_intersect(a, b, poly[i].0, poly[j].0) {
            return false;
        }
    }
    for i in 0..hole.len() {
        let j = (i + 1) % hole.len();
        if segments_properly_intersect(a, b, hole[i].0, hole[j].0) {
            return false;
        }
    }
    true
}

/// Whether a vertex of either loop lies on the open segment `a`-`b`, to rounding. Another copy of
/// an end (an earlier bridge starts or ends there) is no third vertex.
fn passes_through_a_vertex(
    a: Point2,
    b: Point2,
    poly: &[(Point2, u32)],
    hole: &[(Point2, u32)],
) -> bool {
    let tol = 1e-12 * a.distance(b);
    poly.iter().chain(hole).any(|&(p, _)| {
        p.distance(a) > tol && p.distance(b) > tol && point_near_segment(p, a, b, tol)
    })
}

fn segments_properly_intersect(a: Point2, b: Point2, c: Point2, d: Point2) -> bool {
    let o1 = orient2d(a, b, c);
    let o2 = orient2d(a, b, d);
    let o3 = orient2d(c, d, a);
    let o4 = orient2d(c, d, b);
    if o1 == Sign::Zero || o2 == Sign::Zero || o3 == Sign::Zero || o4 == Sign::Zero {
        return false;
    }
    o1 != o2 && o3 != o4
}

/// A triangle whose three points are collinear in 3D (height ≪ longest edge).
fn flat_in_3d(a: Point3, b: Point3, c: Point3) -> bool {
    let (ab, ac, bc) = ((b - a).length(), (c - a).length(), (c - b).length());
    let longest = ab.max(ac).max(bc);
    if longest <= 0.0 {
        return true;
    }
    (b - a).cross(c - a).length() <= 1e-9 * longest * longest
}

/// Ear clipping that reuses another face's diagonal only when it must. Ears are
/// taken in index order, so where the first pass could only finish on a diagonal
/// another face already has (both of its sides taken: a third face on that edge),
/// it is retried from other starting vertices (gap 2: the lune between the two
/// Villarceau circles, bounded by the same section edges in the plane face and the
/// torus face, left the torus face one quad whose only free ear was the plane's
/// diagonal).
fn ear_clip_avoiding_used(
    poly: &[(Point2, u32)],
    used_diagonals: &mut std::collections::HashSet<(u32, u32)>,
    position: &dyn Fn(u32) -> Point3,
    avoid_chords: bool,
) -> Result<Vec<[u32; 3]>> {
    let mut first_used = used_diagonals.clone();
    let (tris, reused) = ear_clip(poly, &mut first_used, position, avoid_chords)?;
    if !reused {
        *used_diagonals = first_used;
        return Ok(tris);
    }
    const MAX_STARTS: usize = 64;
    let n = poly.len();
    let step = n.div_ceil(MAX_STARTS).max(1);
    for start in (1..n).step_by(step) {
        let rotated: Vec<(Point2, u32)> = poly[start..]
            .iter()
            .chain(&poly[..start])
            .copied()
            .collect();
        let mut attempt = used_diagonals.clone();
        if let Ok((t, false)) = ear_clip(&rotated, &mut attempt, position, avoid_chords) {
            *used_diagonals = attempt;
            return Ok(t);
        }
    }
    *used_diagonals = first_used;
    Ok(tris)
}

/// The vertices whose images in the polygon make two or more separate rows (stretches of `u` at
/// one `v`), with those rows. A vertex with images at one uv point only is no tip.
fn split_rows(poly: &[(Point2, u32)], tol: f64) -> HashMap<u32, Vec<(f64, f64)>> {
    let mut rows: HashMap<u32, Vec<(f64, f64)>> = HashMap::new();
    let n = poly.len();
    for i in 0..n {
        let ((p, id), (q, next)) = (poly[i], poly[(i + 1) % n]);
        if id == next && (p.u - q.u).abs() > tol && (p.v - q.v).abs() <= tol {
            rows.entry(id)
                .or_default()
                .push((p.u.min(q.u), p.u.max(q.u)));
        }
    }
    for &(p, id) in poly {
        if let Some(rows) = rows.get_mut(&id)
            && !rows.iter().any(|r| p.u >= r.0 - tol && p.u <= r.1 + tol)
        {
            rows.push((p.u, p.u));
        }
    }
    for rows in rows.values_mut() {
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        rows.dedup_by(|b, a| {
            let touch = b.0 <= a.1 + tol;
            if touch {
                a.1 = a.1.max(b.1);
            }
            touch
        });
    }
    rows.retain(|_, r| r.len() > 1);
    rows
}

/// Ear clipping in uv. Also says whether it had to take a diagonal another face
/// already used.
fn ear_clip(
    poly: &[(Point2, u32)],
    used_diagonals: &mut std::collections::HashSet<(u32, u32)>,
    position: &dyn Fn(u32) -> Point3,
    avoid_chords: bool,
) -> Result<(Vec<[u32; 3]>, bool)> {
    let mut reused = false;
    let mut idx: Vec<usize> = (0..poly.len()).collect();
    // Smallest triangle area (in uv) that still counts as non-degenerate. The
    // historical absolute 1e-16 is kept for polygons of unit extent or larger,
    // but shrinks with the square of the extent for smaller ones so that a
    // face a few 1e-9 across is not rejected wholesale.
    let area_eps = {
        let (mut lo, mut hi) = (poly[0].0, poly[0].0);
        for (p, _) in poly {
            lo = Point2::new(lo.u.min(p.u), lo.v.min(p.v));
            hi = Point2::new(hi.u.max(p.u), hi.v.max(p.v));
        }
        let extent = (hi.u - lo.u)
            .max(hi.v - lo.v)
            .max(crate::tolerance::MIN_SCALE);
        1e-16 * extent.min(1.0).powi(2)
    };
    let near_tol = {
        let (mut lo, mut hi) = (poly[0].0, poly[0].0);
        for (p, _) in poly {
            lo = Point2::new(lo.u.min(p.u), lo.v.min(p.v));
            hi = Point2::new(hi.u.max(p.u), hi.v.max(p.v));
        }
        1e-12 * (hi.u - lo.u).max(hi.v - lo.v)
    };
    // 3D extent of the polygon.
    let diameter = {
        let mut lo = position(poly[0].1);
        let mut hi = lo;
        for (_, id) in poly {
            let p = position(*id);
            lo = Point3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = Point3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        (hi - lo).length().max(crate::tolerance::MIN_SCALE)
    };
    let mut tris = Vec::new();
    let mut local: std::collections::HashSet<(u32, u32)> = std::collections::HashSet::new();
    let mut guard = 0usize;
    // A face that reaches a tip or pole in several stretches (a cone with a notch at its tip)
    // has several rows of images of that one point.
    let tips = split_rows(poly, near_tol);
    let tip_row = |k: usize| {
        let (p, id) = poly[k];
        let rows = tips.get(&id)?;
        rows.iter()
            .copied()
            .find(|r| p.u >= r.0 - near_tol && p.u <= r.1 + near_tol)
    };
    // The segment from a tip to a vertex is the vertex's own meridian, whichever image of the
    // tip it starts at. From an image in another stretch it would cross the notch.
    let crosses_notch = |a: usize, b: usize| {
        [(a, b), (b, a)].into_iter().any(|(tip, k)| {
            poly[tip].1 != poly[k].1
                && tip_row(tip).is_some_and(|(lo, hi)| {
                    poly[k].0.u < lo - near_tol || poly[k].0.u > hi + near_tol
                })
        })
    };
    while idx.len() > 3 {
        guard += 1;
        if guard > poly.len() * poly.len() + 16 {
            return degenerate("ear clipping failed");
        }
        let n = idx.len();
        // A loop that visits one vertex twice (a figure eight, or a hole's bridge)
        // leaves, once the region between the visits is clipped, a spike: a vertex
        // whose neighbours are that one vertex at one uv point, or two copies of it
        // side by side. Neither bounds any area: drop it without a triangle. An ear
        // there would repeat the spike's edge, already a side of a triangle (G-8,
        // 2026-12-18). The uv point matters: a seam's samples carry one mesh id on
        // both of its sides (u = 0 and 2π), and a pole between them is no spike.
        let same = |a: usize, b: usize| {
            let (p, q) = (poly[idx[a % n]], poly[idx[b % n]]);
            p.1 == q.1 && p.0.distance(q.0) <= near_tol
        };
        if let Some(i) = (0..n).find(|&i| same(i, i + 1) || same(i + n - 1, i + 1)) {
            idx.remove(i);
            continue;
        }
        let scan = |forbid_used: bool,
                    avoid_flat: bool,
                    short_only: bool|
         -> Option<(usize, (u32, u32))> {
            for i in 0..n {
                let prev = idx[(i + n - 1) % n];
                let cur = idx[i];
                let next = idx[(i + 1) % n];
                let a = poly[prev].0;
                let b = poly[cur].0;
                let c = poly[next].0;
                if orient2d(a, b, c) != Sign::Pos {
                    continue;
                }
                // A triangle that is flat in 3D (a parameter singularity: three
                // points on one meridian next to a pole) is a valid ear in uv but
                // doubles the surface's edge there; take any other ear first.
                // A diagonal about as long as the whole polygon is a chord straight
                // across the surface (between two holes' rims, through the part).
                // Another face on the same vertices would pick the same chord.
                if short_only
                    && avoid_chords
                    && (position(poly[prev].1) - position(poly[next].1)).length() > 0.6 * diameter
                {
                    continue;
                }
                if avoid_flat
                    && flat_in_3d(
                        position(poly[prev].1),
                        position(poly[cur].1),
                        position(poly[next].1),
                    )
                {
                    continue;
                }
                if (b - a).cross(c - a).abs() <= area_eps || crosses_notch(prev, next) {
                    continue;
                }
                let mut contains = false;
                for &other in &idx {
                    if other == prev || other == cur || other == next {
                        continue;
                    }
                    // Duplicated bridge vertices carry the same mesh id.
                    if !tips.contains_key(&poly[other].1)
                        && (poly[other].1 == poly[prev].1
                            || poly[other].1 == poly[cur].1
                            || poly[other].1 == poly[next].1)
                    {
                        continue;
                    }
                    let p = poly[other].0;
                    // Vertices on the two polygon edges are harmless; one on
                    // the closing diagonal would create a T-junction.
                    if point_in_triangle(p, a, b, c)
                        || point_on_segment(p, a, c)
                        || point_near_segment(p, a, c, near_tol)
                    {
                        contains = true;
                        break;
                    }
                }
                if contains {
                    continue;
                }
                let p = poly[prev].1;
                let q = poly[next].1;
                let diag = if p < q { (p, q) } else { (q, p) };
                if forbid_used && used_diagonals.contains(&diag) && !local.contains(&diag) {
                    continue;
                }
                return Some((i, diag));
            }
            None
        };
        let Some((i, diag)) = scan(true, true, true)
            .or_else(|| scan(true, true, false))
            .or_else(|| scan(false, true, false))
            .or_else(|| scan(true, false, false))
            .or_else(|| scan(false, false, false))
        else {
            return degenerate("ear clipping stalled (no valid ear)");
        };
        let prev = idx[(i + n - 1) % n];
        let cur = idx[i];
        let next = idx[(i + 1) % n];
        tris.push([poly[prev].1, poly[cur].1, poly[next].1]);
        if used_diagonals.contains(&diag) && !local.contains(&diag) {
            reused = true;
        }
        if diag.0 != diag.1 {
            local.insert(diag);
            used_diagonals.insert(diag);
        }
        idx.remove(i);
    }
    if idx.len() == 3 {
        let a = poly[idx[0]].0;
        let b = poly[idx[1]].0;
        let c = poly[idx[2]].0;
        if orient2d(a, b, c) == Sign::Pos && (b - a).cross(c - a).abs() > area_eps {
            tris.push([poly[idx[0]].1, poly[idx[1]].1, poly[idx[2]].1]);
        }
    }
    // A triangle that repeats a vertex id (the two uv images of a pole, one 3D
    // point) is degenerate in 3D. Its other two sides fold onto one mesh edge
    // that the neighbouring triangles already share, so dropping it keeps the
    // mesh closed.
    tris.retain(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]);
    Ok((tris, reused))
}

fn point_in_triangle(p: Point2, a: Point2, b: Point2, c: Point2) -> bool {
    orient2d(a, b, p) == Sign::Pos
        && orient2d(b, c, p) == Sign::Pos
        && orient2d(c, a, p) == Sign::Pos
}

/// Whether `p` lies within `tol` of the open segment `a`-`b`. Samples of an arc end
/// a rounding error off the straight line through its neighbours (`sin(pi)` is not
/// zero), and an exact predicate then calls a vertex "off the diagonal" that the
/// triangle's edge would step over, leaving a T-junction.
fn point_near_segment(p: Point2, a: Point2, b: Point2, tol: f64) -> bool {
    let d = b - a;
    let len2 = d.dot(d);
    if len2 <= 0.0 {
        return false;
    }
    let t = (p - a).dot(d) / len2;
    if t <= 0.0 || t >= 1.0 {
        return false;
    }
    let foot = a + d * t;
    p.distance(foot) <= tol
}

fn point_on_segment(p: Point2, a: Point2, b: Point2) -> bool {
    orient2d(a, b, p) == Sign::Zero
        && p.u >= a.u.min(b.u)
        && p.u <= a.u.max(b.u)
        && p.v >= a.v.min(b.v)
        && p.v <= a.v.max(b.v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::{build_cuboid, build_extrusion};
    use crate::linalg::Mat4;
    use crate::path::PathData;
    use crate::tolerance::Tolerance;

    fn cube_mesh() -> Mesh {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_cuboid(&mut ctx, 20.0, 20.0, 20.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate().unwrap();
        mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap()
    }

    #[test]
    fn cube_is_watertight_with_expected_volume() {
        let m = cube_mesh();
        assert!(m.is_watertight());
        assert!(m.is_manifold());
        assert!((m.volume() - 8000.0).abs() < 1e-6);
        let b = m.bbox();
        assert!(b.min.distance(Point3::new(0.0, 0.0, 0.0)) < 1e-9);
        assert!(b.max.distance(Point3::new(20.0, 20.0, 20.0)) < 1e-9);
        assert_eq!(m.face_count(), 12);
    }

    #[test]
    fn prism_is_watertight() {
        let mut ctx = Context::new(Tolerance::default());
        let path = PathData::new()
            .start_contour(0.0, 0.0)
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
        ctx.validate().unwrap();
        let m = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        assert!(m.is_watertight());
        assert!((m.volume() - 500.0).abs() < 1e-6);
    }

    #[test]
    fn annulus_is_watertight_with_expected_volume() {
        let mut ctx = Context::new(Tolerance::default());
        let path = PathData::new()
            .start_contour(-5.0, -5.0)
            .unwrap()
            .line_to(5.0, -5.0)
            .unwrap()
            .line_to(5.0, 5.0)
            .unwrap()
            .line_to(-5.0, 5.0)
            .unwrap()
            .close()
            .unwrap()
            .start_contour(-2.0, -2.0)
            .unwrap()
            .line_to(-2.0, 2.0)
            .unwrap()
            .line_to(2.0, 2.0)
            .unwrap()
            .line_to(2.0, -2.0)
            .unwrap()
            .close()
            .unwrap()
            .finish()
            .unwrap();
        let set = build_extrusion(&mut ctx, &path, 5.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate().unwrap();
        let m = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        assert!(m.is_watertight(), "not watertight");
        assert!(m.is_manifold());
        assert!((m.volume() - 420.0).abs() < 1e-6);
    }

    #[test]
    fn quadratic_profile_mesh_is_watertight() {
        let mut ctx = Context::new(Tolerance::default());
        let path = PathData::new()
            .start_contour(0.0, 0.0)
            .unwrap()
            .line_to(10.0, 0.0)
            .unwrap()
            .quad_to(12.0, 5.0, 10.0, 10.0)
            .unwrap()
            .line_to(0.0, 10.0)
            .unwrap()
            .close()
            .unwrap()
            .finish()
            .unwrap();
        let set = build_extrusion(&mut ctx, &path, 4.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate().unwrap();
        let m = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        assert!(m.is_watertight());
    }

    #[test]
    fn dcel_mesh_inherits_brep_edge_classes() {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_cuboid(&mut ctx, 20.0, 20.0, 20.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        assert_eq!(mesh.feature_edges().len(), 12);
        for (_, edge) in mesh.edges() {
            if let Some(source) = edge.source {
                let class = ctx.edge(source).class;
                assert_eq!(edge.feature, class.is_feature());
                assert_eq!(edge.locked, class.is_feature());
            } else {
                assert!(!edge.feature);
            }
        }

        let mut ctx = Context::new(Tolerance::default());
        let set =
            crate::compiler::build_cylinder_exact(&mut ctx, 3.0, 10.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        let mut feature = 0;
        let mut smooth_boundary = 0;
        for (_, edge) in mesh.edges() {
            if let Some(source) = edge.source {
                let class = ctx.edge(source).class;
                assert_eq!(edge.feature, class.is_feature());
                if class.is_feature() {
                    feature += 1;
                } else {
                    smooth_boundary += 1;
                }
            }
        }
        assert!(feature > 0, "expected feature rim edges");
        assert!(smooth_boundary > 0, "expected smooth seam edges");
    }

    fn distinct_normal_count(normals: &[Point3]) -> usize {
        let mut out: Vec<Point3> = Vec::new();
        for &n in normals {
            if out.iter().all(|m| m.dot(n) < 1.0 - 1e-9) {
                out.push(n);
            }
        }
        out.len()
    }

    #[test]
    fn cube_corner_normals_are_per_face() {
        let mesh = cube_mesh();
        let indexed = mesh.to_indexed();
        let corners = mesh.corner_normals();
        assert_eq!(corners.len(), indexed.triangles.len() * 3);
        assert_eq!(
            indexed.corner_normals,
            Some(corners.iter().map(|normal| normal.unwrap()).collect()),
            "indexed corner normals must match the DCEL corners"
        );

        let mut by_vertex: HashMap<u32, Vec<Point3>> = HashMap::new();
        for (i, tri) in indexed.triangles.iter().enumerate() {
            let a = indexed.vertices[tri[0] as usize];
            let b = indexed.vertices[tri[1] as usize];
            let c = indexed.vertices[tri[2] as usize];
            let geometric = (b - a).cross(c - a).normalize().unwrap();
            for k in 0..3 {
                let normal = corners[i * 3 + k].expect("cube corner normal");
                assert!((normal.length() - 1.0).abs() < 1e-9);
                assert!(
                    normal.dot(geometric) > 1.0 - 1e-9,
                    "corner normal {normal:?} disagrees with face normal {geometric:?}"
                );
                by_vertex.entry(tri[k]).or_default().push(normal);
            }
        }

        assert!(
            by_vertex
                .values()
                .any(|normals| distinct_normal_count(normals) >= 3),
            "cube corner vertices must keep one normal per incident face"
        );
    }

    #[test]
    fn cylinder_corner_normals_vary_around_the_lateral_surface() {
        let mut ctx = Context::new(Tolerance::default());
        let set =
            crate::compiler::build_cylinder_exact(&mut ctx, 3.0, 10.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();

        let corners: Vec<Point3> = mesh
            .corner_normals()
            .into_iter()
            .map(|n| n.expect("cylinder corner normal"))
            .collect();
        for normal in &corners {
            assert!((normal.length() - 1.0).abs() < 1e-9);
        }
        assert!(
            distinct_normal_count(&corners) > 4,
            "lateral corner normals should vary smoothly"
        );
    }

    #[test]
    fn cone_corner_normals_use_base_normals_at_the_apex() {
        let mut ctx = Context::new(Tolerance::default());
        let set = crate::compiler::build_cone_exact(&mut ctx, 3.0, 5.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        let indexed = mesh.to_indexed();
        let corners = indexed
            .corner_normals
            .as_ref()
            .expect("cone corner normals missing");
        let apex = Point3::new(0.0, 0.0, 5.0);
        let mut apex_normals = Vec::new();

        for (i, tri) in indexed.triangles.iter().enumerate() {
            let positions = [
                indexed.vertices[tri[0] as usize],
                indexed.vertices[tri[1] as usize],
                indexed.vertices[tri[2] as usize],
            ];
            let apex_corners: Vec<usize> = (0..3)
                .filter(|&k| positions[k].distance(apex) < 1e-9)
                .collect();
            if apex_corners.len() != 1 {
                continue;
            }
            let ai = apex_corners[0];
            let (b0, b1) = match ai {
                0 => (1, 2),
                1 => (0, 2),
                _ => (0, 1),
            };
            let expected = (corners[i * 3 + b0] + corners[i * 3 + b1])
                .normalize()
                .expect("cone base normals cancel");
            let actual = corners[i * 3 + ai];
            assert!((actual.length() - 1.0).abs() < 1e-9);
            assert!(
                actual.distance(expected) < 1e-9,
                "apex normal {actual:?} is not between base normals (expected {expected:?})"
            );
            apex_normals.push(actual);
        }

        assert!(
            apex_normals.len() > 8,
            "expected a cone fan at the apex, found {}",
            apex_normals.len()
        );
        assert!(
            distinct_normal_count(&apex_normals) > 1,
            "cone apex normals should vary around the fan"
        );
    }

    #[test]
    fn sphere_corner_normals_are_defined_at_poles() {
        let mut ctx = Context::new(Tolerance::default());
        let set = crate::compiler::build_sphere_exact(&mut ctx, 5.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        let indexed = mesh.to_indexed();
        let corners = mesh.corner_normals();

        for (i, tri) in indexed.triangles.iter().enumerate() {
            for k in 0..3 {
                let normal = corners[i * 3 + k].expect("sphere corner normal");
                assert!((normal.length() - 1.0).abs() < 1e-9);
                let radial = indexed.vertices[tri[k] as usize]
                    .normalize()
                    .expect("sphere vertex is not at the center");
                assert!(
                    normal.dot(radial) > 1.0 - 1e-9,
                    "sphere corner normal is not radial"
                );
            }
        }
    }

    fn mesh_with_diagnostics(
        ctx: &Context,
        set: SolidSetId,
        params: &MeshParams,
    ) -> Result<(Mesh, Vec<FaceMeshDiagnostics>)> {
        let mut builder = MeshBuilder::new(params);
        let wanted_edges = edges_of_set_faces(ctx, set);
        builder.sample_edges(ctx, &wanted_edges);
        let solid_ids: Vec<_> = ctx.solid_set(set).solids.clone();
        for sid in solid_ids {
            let solid = ctx.solid(sid);
            let shells: Vec<_> = std::iter::once(solid.outer)
                .chain(solid.inners.iter().copied())
                .collect();
            for shell in shells {
                for fid in ctx.shell(shell).faces.clone() {
                    builder.mesh_face(ctx, fid)?;
                }
            }
        }
        Ok(builder.finish_with_diagnostics())
    }

    fn steinmetz_case(truncated: bool) -> (Context, SolidSetId) {
        use crate::boolean::{BoolOp, boolean};
        use crate::compiler::build_cylinder_exact;

        let mut ctx = Context::new(Tolerance::default());
        let (a_height, a_z) = if truncated { (1.0, -0.5) } else { (4.0, -2.0) };
        let a = build_cylinder_exact(&mut ctx, 1.0, a_height, Mat4::translation(0.0, 0.0, a_z))
            .unwrap();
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
        (ctx, set)
    }

    fn pcurve_max_uv_error(ctx: &Context, face_id: FaceId) -> f64 {
        let face = ctx.face(face_id);
        let surface = ctx.surface(face.surface);
        let mut max_error: f64 = 0.0;
        for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            for &cid in &ctx.loop_(*lid).coedges {
                let coedge = ctx.coedge(cid);
                let edge = ctx.edge(coedge.edge);
                if edge.v0 == edge.v1 {
                    continue;
                }
                let pcurve = ctx.curve2(coedge.pcurve);
                let curve = ctx.curve3(edge.curve);
                for k in 0..=8 {
                    let t = edge.t0 + (edge.t1 - edge.t0) * k as f64 / 8.0;
                    let Some(projected) = surface.project_uv(curve.eval(t)) else {
                        continue;
                    };
                    let uv = pcurve.eval(t);
                    let du = (uv.u - projected.u + std::f64::consts::PI)
                        .rem_euclid(std::f64::consts::TAU)
                        - std::f64::consts::PI;
                    let dv = uv.v - projected.v;
                    max_error = max_error.max((du * du + dv * dv).sqrt());
                }
            }
        }
        max_error
    }

    fn final_face_stats(mesh: &Mesh, source: FaceId) -> (usize, f64) {
        let mut count = 0;
        let mut area = 0.0;
        for (face_id, face) in mesh.faces() {
            if face.source == Some(source) {
                count += 1;
                let [a, b, c] = mesh.triangle_positions(face_id);
                area += crate::quality::triangle_quality(a, b, c).area;
            }
        }
        (count, area)
    }

    #[test]
    #[ignore = "A0 diagnostics; run with --ignored --nocapture"]
    fn a0_trimmed_curved_face_diagnostics() {
        for (case_name, truncated) in [("bicylinder", false), ("truncated", true)] {
            let (ctx, set) = steinmetz_case(truncated);
            let base = MeshParams::defaults_for(&ctx.solid_set_bbox(set));
            let variants = if truncated {
                vec![("default", base)]
            } else {
                vec![
                    ("default", base),
                    (
                        "half-linear",
                        MeshParams {
                            linear_deflection: base.linear_deflection * 0.5,
                            ..base
                        },
                    ),
                    (
                        "half-angular",
                        MeshParams {
                            angular_deflection: base.angular_deflection * 0.5,
                            ..base
                        },
                    ),
                    (
                        "half-both",
                        MeshParams {
                            linear_deflection: base.linear_deflection * 0.5,
                            angular_deflection: base.angular_deflection * 0.5,
                        },
                    ),
                ]
            };

            for (label, params) in variants {
                let (mesh, diagnostics) = mesh_with_diagnostics(&ctx, set, &params).unwrap();
                assert!(mesh.is_watertight());
                assert!(mesh.is_manifold());
                let quality = mesh.quality();
                eprintln!(
                    "[{case_name} {label}] linear={:.6} angular={:.6} final_tris={} final_area={:.6} min_angle={:.6} max_aspect={:.3}",
                    params.linear_deflection,
                    params.angular_deflection,
                    quality.triangle_count,
                    quality.total_area,
                    quality.min_angle_rad,
                    quality.max_aspect_ratio,
                );
                for diagnostic in &diagnostics {
                    let (final_count, final_area) = final_face_stats(&mesh, diagnostic.source);
                    assert_eq!(diagnostic.final_triangles, final_count);
                    let expected = if !truncated && diagnostic.surface == "cylinder" {
                        Some(2.0)
                    } else {
                        None
                    };
                    eprintln!(
                        "  face={:?} surface={} coedges={} samples={} outer_uv={:.6} coarse_tris={} coarse_uv={:.6} coarse_3d={:.6} min_angle={:.6} max_aspect={:.3} edges=[{:.6},{:.6}] final_tris={} final_3d={:.6} expected={:?} pcurve_uv_err={:.3e}",
                        diagnostic.source,
                        diagnostic.surface,
                        diagnostic.loop_coedges,
                        diagnostic.boundary_samples,
                        diagnostic.outer_uv_area,
                        diagnostic.coarse_triangles,
                        diagnostic.coarse_uv_area,
                        diagnostic.coarse_3d_area,
                        diagnostic.coarse_min_angle,
                        diagnostic.coarse_max_aspect,
                        diagnostic.coarse_min_edge,
                        diagnostic.coarse_max_edge,
                        final_count,
                        final_area,
                        expected,
                        pcurve_max_uv_error(&ctx, diagnostic.source),
                    );
                }
            }
        }
    }

    #[test]
    fn periodic_uv_unwrap_keeps_seam_continuous() {
        let mut points = vec![
            (Point2::new(6.2, 0.0), 0u32),
            (Point2::new(0.1, 0.0), 1),
            (Point2::new(6.3, 0.0), 2),
        ];
        let original: Vec<f64> = points.iter().map(|p| p.0.u).collect();
        unwrap_loop_u(&mut points, std::f64::consts::TAU);
        for pair in points.windows(2) {
            assert!((pair[1].0.u - pair[0].0.u).abs() <= std::f64::consts::PI + 1e-12);
        }
        for (point, u) in points.iter().zip(original) {
            assert!(wrap_periodic(point.0.u - u, std::f64::consts::TAU).abs() <= 1e-12);
        }
    }

    #[test]
    fn dedupe_closes_a_loop_whose_start_carries_rounding_noise() {
        // A cap face of an obliquely rotated box: the last pcurve ends at the chart's
        // origin as (-1.9e-17, -2.0e-17). Tolerances follow the loop's size, not the two
        // points' own coordinates, which are 0 at the origin.
        let mut points = vec![
            (Point2::new(0.0, 0.0), 1u32),
            (Point2::new(2.0, -1.7e-16), 3),
            (Point2::new(2.0, 1.0), 5),
            (Point2::new(-5.6e-17, 1.0), 7),
            (Point2::new(-1.9e-17, -2.0e-17), 1),
        ];
        dedupe_loop(&mut points, 2e-11, 1e-11);
        assert_eq!(points.len(), 4);
        validate_domain_loops(&[points], FaceId(0), true).unwrap();
        // The other uv image of a pole (same vertex, far away in u) stays a corner.
        let mut pole = vec![
            (Point2::new(0.0, 1.0), 9u32),
            (Point2::new(0.0, 0.0), 2),
            (Point2::new(3.0, 0.0), 4),
            (Point2::new(3.0, 1.0), 9),
        ];
        dedupe_loop(&mut pole, 3e-11, 1e-11);
        assert_eq!(pole.len(), 4);
    }

    #[test]
    fn domain_validation_rejects_self_intersection() {
        let bow_tie = vec![
            (Point2::new(0.0, 0.0), 0u32),
            (Point2::new(1.0, 1.0), 1),
            (Point2::new(0.0, 1.0), 2),
            (Point2::new(1.0, 0.0), 3),
        ];
        let err = validate_domain_loops(&[bow_tie], FaceId(0), true).unwrap_err();
        assert!(format!("{err:?}").contains("self-intersecting"));
    }

    /// A square with a triangular hole whose bridge runs from the hole's corner 6 to
    /// the outer vertex 8, and the same with segments owned by other faces.
    type NeckResult = (
        Vec<[u32; 3]>,
        Vec<Point2>,
        std::collections::HashSet<(u32, u32)>,
    );

    fn neck_case(owned: &[(u32, u32)]) -> NeckResult {
        let outer = vec![
            (Point2::new(0.0, 0.0), 0u32),
            (Point2::new(4.0, 0.0), 1),
            (Point2::new(4.0, 2.0), 8),
            (Point2::new(4.0, 4.0), 2),
            (Point2::new(0.0, 4.0), 3),
        ];
        // clockwise
        let hole = vec![
            (Point2::new(2.0, 1.0), 4u32),
            (Point2::new(2.0, 3.0), 5),
            (Point2::new(3.0, 2.0), 6),
        ];
        let uv: std::collections::HashMap<u32, Point2> = outer
            .iter()
            .chain(hole.iter())
            .map(|&(p, id)| (id, p))
            .collect();
        let position = |id: u32| {
            let p = uv[&id];
            Point3::new(p.u, p.v, 0.0)
        };
        let surface_point = |p: Point2| Point3::new(p.u, p.v, 0.0);
        let boundary: std::collections::HashSet<(u32, u32)> = owned.iter().copied().collect();
        let mut used = std::collections::HashSet::new();
        let (tris, steiners) = triangulate_with_holes(
            &[outer, hole],
            &mut used,
            &boundary,
            &position,
            &surface_point,
            false,
        )
        .unwrap();
        (tris, steiners, used)
    }

    fn has_edge(tris: &[[u32; 3]], a: u32, b: u32) -> bool {
        tris.iter().any(|t| t.contains(&a) && t.contains(&b))
    }

    #[test]
    fn a_free_bridge_needs_no_steiner_vertex() {
        let (tris, steiners, _) = neck_case(&[]);
        assert!(steiners.is_empty());
        // the square less the hole: 5 + 3 vertices, one hole, 5 + 3 + 2 * 1 - 2 = 8
        assert_eq!(tris.len(), 8);
    }

    #[test]
    fn a_bridge_along_another_faces_segment_goes_through_a_steiner_vertex() {
        // G-8: the segment from the hole to the outer loop is a b-rep edge's sample
        // segment, two other faces' side already
        let (tris, steiners, used) = neck_case(&[(6, 8)]);
        assert_eq!(steiners, vec![Point2::new(3.5, 2.0)]);
        assert!(!has_edge(&tris, 6, 8), "{tris:?}");
        let s = steiner_id(0);
        assert!(has_edge(&tris, 6, s) && has_edge(&tris, s, 8), "{tris:?}");
        // the borrowed segment is not left in the used set
        assert!(!used.contains(&(6, 8)));
        // the triangles cover the square less the hole: 16 - 1
        let area: f64 = tris
            .iter()
            .map(|t| {
                let p = |id: u32| match steiner_index(id) {
                    Some(k) => steiners[k],
                    None => [
                        (0, 0.0, 0.0),
                        (1, 4.0, 0.0),
                        (8, 4.0, 2.0),
                        (2, 4.0, 4.0),
                        (3, 0.0, 4.0),
                        (4, 2.0, 1.0),
                        (5, 2.0, 3.0),
                        (6, 3.0, 2.0),
                    ]
                    .iter()
                    .find(|e| e.0 == id)
                    .map(|e| Point2::new(e.1, e.2))
                    .unwrap(),
                };
                let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
                0.5 * ((b.u - a.u) * (c.v - a.v) - (c.u - a.u) * (b.v - a.v))
            })
            .sum();
        assert!((area - 15.0).abs() < 1e-12, "{area}");
    }

    #[test]
    fn a_diagonal_along_another_faces_segment_is_avoided() {
        // item (b): a chord between two of the face's boundary vertices that is a
        // b-rep edge of other faces; the square has two diagonals, one is owned
        let square = vec![
            (Point2::new(0.0, 0.0), 0u32),
            (Point2::new(1.0, 0.0), 1),
            (Point2::new(1.0, 1.0), 2),
            (Point2::new(0.0, 1.0), 3),
        ];
        let position = |id: u32| {
            let p = square[id as usize].0;
            Point3::new(p.u, p.v, 0.0)
        };
        let surface_point = |p: Point2| Point3::new(p.u, p.v, 0.0);
        for owned in [(0u32, 2u32), (1, 3)] {
            let boundary: std::collections::HashSet<(u32, u32)> = [owned].into_iter().collect();
            let mut used = std::collections::HashSet::new();
            let (tris, _) = triangulate_with_holes(
                std::slice::from_ref(&square),
                &mut used,
                &boundary,
                &position,
                &surface_point,
                false,
            )
            .unwrap();
            assert_eq!(tris.len(), 2);
            assert!(!has_edge(&tris, owned.0, owned.1), "{owned:?}: {tris:?}");
        }
    }

    #[test]
    fn domain_validation_accepts_square_with_hole() {
        let outer = vec![
            (Point2::new(0.0, 0.0), 0u32),
            (Point2::new(4.0, 0.0), 1),
            (Point2::new(4.0, 4.0), 2),
            (Point2::new(0.0, 4.0), 3),
        ];
        let hole = vec![
            (Point2::new(1.0, 1.0), 4u32),
            (Point2::new(1.0, 3.0), 5),
            (Point2::new(3.0, 3.0), 6),
            (Point2::new(3.0, 1.0), 7),
        ];
        validate_domain_loops(&[outer, hole], FaceId(0), true).unwrap();
    }

    #[test]
    fn domain_validation_rejects_hole_outside_outer() {
        let outer = vec![
            (Point2::new(0.0, 0.0), 0u32),
            (Point2::new(4.0, 0.0), 1),
            (Point2::new(4.0, 4.0), 2),
            (Point2::new(0.0, 4.0), 3),
        ];
        let hole = vec![
            (Point2::new(10.0, 10.0), 4u32),
            (Point2::new(10.0, 12.0), 5),
            (Point2::new(12.0, 12.0), 6),
            (Point2::new(12.0, 10.0), 7),
        ];
        let err = validate_domain_loops(&[outer, hole], FaceId(0), true).unwrap_err();
        assert!(format!("{err:?}").contains("not inside"));
    }

    #[test]
    fn sphere_pole_uv_is_singular() {
        use crate::geom::{Sphere, Surface};

        let sphere = Surface::Sphere(Sphere {
            center: Point3::ZERO,
            axis: Point3::new(0.0, 0.0, 1.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            radius: 4.0,
        });
        assert!(uv_is_parameter_singularity(
            &sphere,
            Point2::new(0.0, std::f64::consts::FRAC_PI_2),
            1.0
        ));
        assert!(!uv_is_parameter_singularity(
            &sphere,
            Point2::new(0.0, 0.0),
            1.0
        ));
    }

    fn plate(outline: &[(f64, f64)], hole: &[(f64, f64)]) -> Mesh {
        let mut path = PathData::new();
        for contour in [outline, hole] {
            if contour.is_empty() {
                continue;
            }
            path = path.start_contour(contour[0].0, contour[0].1).unwrap();
            for &(u, v) in &contour[1..] {
                path = path.line_to(u, v).unwrap();
            }
            path = path.close().unwrap();
        }
        let mut ctx = Context::new(Tolerance::default());
        let set = build_extrusion(&mut ctx, &path, 1.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap()
    }

    #[test]
    fn a_holes_bridge_does_not_run_through_a_third_corner() {
        // One side of the hole, prolonged, ends in a corner of the outline: from the hole's far
        // corner on that side, the way there runs through its near one.
        let outline = [(3.0, 3.9), (-3.3, 4.3), (2.5, -3.3)];
        let hole = [(0.9, 0.0), (2.5, 0.0), (2.5, -0.3)];
        let mesh = plate(&outline, &hole);
        assert!(mesh.is_watertight() && mesh.is_manifold());
        assert!(
            (mesh.volume() - (22.78 - 0.24)).abs() < 1e-9,
            "{}",
            mesh.volume()
        );
    }
}
