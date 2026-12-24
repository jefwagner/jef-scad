//! Mesh refinement stages.
//!
//! R1 implements the topology-only legalization stage: flip interior edges
//! until each planar source patch is surface-Delaunay. No vertices are added
//! here; size-field grading and circumcenter insertion belong to the later
//! refinement stage.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::brep::{Context, EdgeId as BrepEdgeId, FaceId as BrepFaceId, VertexId as BrepVertexId};
use crate::error::Result;
use crate::linalg::{Point2, Point3};
use crate::mesh::{HalfEdgeId, Mesh, MeshEdgeId, MeshFaceId, MeshVertexId};
use crate::predicates::{Sign, incircle2d};
use crate::quality::{TriangleQuality, triangle_quality};

/// Maximum relative out-of-plane distance for a patch to count as planar.
const PLANAR_TOLERANCE: f64 = 1e-9;

#[derive(Clone, Copy, Debug)]
pub struct LegalizeOptions {
    /// Worklist budget multiplier: the queue may be processed up to
    /// `max_passes * initial_candidate_count` times before stopping.
    pub max_passes: usize,
    pub max_flips: usize,
    /// R1 safety gate: only legalize patches whose triangles are coplanar.
    /// Curved-face legalization is a later stage.
    pub planar_only: bool,
    /// Multiplier on `u` when legalizing in a uv chart (`DelaunayChart::Uv`): the
    /// chart is anisotropic (a cylinder's `u` is an angle, its `v` a length), so
    /// the circle test must see `(radius * u, v)`. 1.0 leaves the raw chart.
    pub uv_u_scale: f64,
}

impl Default for LegalizeOptions {
    fn default() -> Self {
        Self {
            max_passes: 64,
            max_flips: 1_000_000,
            planar_only: true,
            uv_u_scale: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LegalizeStats {
    pub flips: usize,
    pub rejected: usize,
    pub illegal_remaining: usize,
    pub skipped_patches: usize,
}

impl LegalizeStats {
    fn add(&mut self, other: Self) {
        self.flips += other.flips;
        self.rejected += other.rejected;
        self.illegal_remaining += other.illegal_remaining;
        self.skipped_patches += other.skipped_patches;
    }
}

/// Isotropic target edge length for refinement.
pub trait SizeField {
    fn target_edge_length(&self, p: Point3) -> f64;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConstantSizeField {
    pub edge_length: f64,
}

impl ConstantSizeField {
    pub fn new(edge_length: f64) -> Self {
        Self { edge_length }
    }
}

impl SizeField for ConstantSizeField {
    fn target_edge_length(&self, _p: Point3) -> f64 {
        self.edge_length
    }
}

pub struct RefineOptions {
    pub target_edge_length: Option<f64>,
    pub size_field: Option<Box<dyn SizeField>>,
    /// Smallest acceptable triangle angle, in radians.
    pub min_angle: f64,
    pub max_radius_edge: f64,
    pub max_insertions: usize,
    pub allow_boundary_split: bool,
    pub legalize_first: bool,
    pub planar_only: bool,
    /// Whether to run the full flips-only legalization on non-planar patches.
    /// Curved legalization is still approximate and can be expensive.
    pub legalize_curved: bool,
    /// Refine the whole mesh with Ruppert's algorithm, splitting b-rep edges
    /// (both incident faces at once, the new vertex on the edge's curve)
    /// where a circumcenter encroaches them. Needs a context. Off by default:
    /// the per-patch refiner keeps every b-rep edge locked.
    pub split_brep_edges: bool,
}

impl Default for RefineOptions {
    fn default() -> Self {
        Self {
            target_edge_length: None,
            size_field: None,
            // 25 degrees.
            min_angle: 5.0 * std::f64::consts::PI / 36.0,
            max_radius_edge: 2.0,
            max_insertions: 100_000,
            allow_boundary_split: false,
            legalize_first: true,
            planar_only: true,
            legalize_curved: false,
            split_brep_edges: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RefineStats {
    /// Initial legalization pass, when `legalize_first` is set.
    pub legalize: Option<LegalizeStats>,
    pub inserted: usize,
    pub boundary_splits: usize,
    /// Flips performed by the post-insertion re-legalization passes.
    pub flipped: usize,
    pub rejected: usize,
    pub remaining_bad: usize,
    pub skipped_patches: usize,
    /// Bad triangles left alone because they sit in a sharp input corner
    /// (`split_brep_edges` only; not counted in `remaining_bad`).
    pub exempt: usize,
}

impl RefineStats {
    fn add(&mut self, other: Self) {
        self.inserted += other.inserted;
        self.boundary_splits += other.boundary_splits;
        self.flipped += other.flipped;
        self.rejected += other.rejected;
        self.remaining_bad += other.remaining_bad;
        self.skipped_patches += other.skipped_patches;
        self.exempt += other.exempt;
        match (self.legalize.as_mut(), other.legalize) {
            (Some(a), Some(b)) => a.add(b),
            (None, Some(b)) => self.legalize = Some(b),
            _ => {}
        }
    }
}

/// Legalize the connected patch containing `face`.
///
/// Patches are separated by locked/feature/source edges, so a b-rep source
/// face stays independent from its neighbours. The patch is skipped when
/// `planar_only` is set and its triangles are not coplanar.
pub fn delaunayize_face(
    mesh: &mut Mesh,
    face: MeshFaceId,
    opts: &LegalizeOptions,
) -> Result<LegalizeStats> {
    let patch = collect_patch(mesh, face);
    legalize_patch(mesh, &patch, opts)
}

/// Legalize the connected patch containing `face` in its UV chart.
///
/// This is the initial-mesh cleaning pass for trimmed faces: the face already
/// carries per-half-edge UVs from its pcurves, and all boundary/feature edges
/// stay locked. It adds no vertices and does not depend on the 3D metric.
///
/// `taken` holds vertex pairs that may not become an edge (smaller first): the boundary segments
/// of faces that aren't meshed yet, as the straight side of a sliver whose other side is an arc
/// of this face.
pub(crate) fn delaunayize_face_uv(
    mesh: &mut Mesh,
    face: MeshFaceId,
    opts: &LegalizeOptions,
    taken: &HashSet<(u32, u32)>,
) -> Result<LegalizeStats> {
    let patch = collect_patch(mesh, face);
    legalize_patch_with_chart(mesh, &patch, opts, DelaunayChart::Uv, taken)
}

/// Surface-aware legalization for b-rep meshes.
///
/// Runs the flips-only constrained surface-Delaunay stage and then refreshes
/// per-corner normals from the source surfaces.
pub fn delaunayize_mesh_with_context(
    ctx: &Context,
    mesh: &mut Mesh,
    opts: &LegalizeOptions,
) -> Result<LegalizeStats> {
    let stats = delaunayize_mesh(mesh, opts)?;
    refresh_all_corner_normals(ctx, mesh)?;
    Ok(stats)
}

/// Surface-aware legalization for the patch containing `face`.
pub fn delaunayize_face_with_context(
    ctx: &Context,
    mesh: &mut Mesh,
    face: MeshFaceId,
    opts: &LegalizeOptions,
) -> Result<LegalizeStats> {
    let stats = delaunayize_face(mesh, face, opts)?;
    refresh_all_corner_normals(ctx, mesh)?;
    Ok(stats)
}

fn refresh_all_corner_normals(ctx: &Context, mesh: &mut Mesh) -> Result<()> {
    let faces: Vec<MeshFaceId> = mesh.faces().map(|(face, _)| face).collect();
    for face in faces {
        crate::mesher::compute_face_corner_normals(ctx, mesh, face)?;
    }
    Ok(())
}

/// Legalize every connected patch in the mesh.
pub fn delaunayize_mesh(mesh: &mut Mesh, opts: &LegalizeOptions) -> Result<LegalizeStats> {
    let mut visited = HashSet::new();
    let mut totals = LegalizeStats::default();
    let seeds: Vec<MeshFaceId> = mesh.faces().map(|(id, _)| id).collect();
    for seed in seeds {
        if visited.contains(&seed) {
            continue;
        }
        let patch = collect_patch(mesh, seed);
        for &face in &patch {
            visited.insert(face);
        }
        let stats = legalize_patch(mesh, &patch, opts)?;
        totals.add(stats);
    }
    Ok(totals)
}

fn is_flippable_edge(mesh: &Mesh, edge: MeshEdgeId) -> bool {
    let edge = mesh.edge(edge);
    !edge.locked && !edge.feature && edge.source.is_none()
}

fn collect_patch(mesh: &Mesh, seed: MeshFaceId) -> Vec<MeshFaceId> {
    let mut seen = HashSet::new();
    let mut stack = vec![seed];
    let mut faces = Vec::new();
    while let Some(face_id) = stack.pop() {
        if !seen.insert(face_id) {
            continue;
        }
        faces.push(face_id);
        let face = mesh.face(face_id);
        let mut half_edge = face.half_edge;
        for _ in 0..3 {
            let he = mesh.half_edge(half_edge);
            if is_flippable_edge(mesh, he.edge)
                && let Some(twin) = he.twin
                && let Some(neighbor) = mesh.half_edge(twin).face
                && !seen.contains(&neighbor)
            {
                stack.push(neighbor);
            }
            half_edge = he.next;
        }
    }
    faces
}

fn patch_is_planar(mesh: &Mesh, patch: &[MeshFaceId]) -> bool {
    let mut reference: Option<(Point3, Point3, f64)> = None;
    for &face in patch {
        let [a, b, c] = mesh.triangle_positions(face);
        let ab = b - a;
        let ac = c - a;
        let Some(normal) = ab.cross(ac).normalize() else {
            return false;
        };
        let scale = ab
            .length()
            .max((c - b).length())
            .max((a - c).length())
            .max(crate::tolerance::MIN_SCALE);
        match reference {
            None => reference = Some((a, normal, scale)),
            Some((p0, n0, s0)) => {
                if normal.dot(n0) < 1.0 - 1e-9 {
                    return false;
                }
                let distance = (a - p0)
                    .dot(n0)
                    .abs()
                    .max((b - p0).dot(n0).abs())
                    .max((c - p0).dot(n0).abs());
                if distance > PLANAR_TOLERANCE * scale.max(s0) {
                    return false;
                }
            }
        }
    }
    true
}

fn candidate_edges(
    mesh: &Mesh,
    patch: &[MeshFaceId],
    patch_set: &HashSet<MeshFaceId>,
) -> Vec<MeshEdgeId> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for &face in patch {
        let start = mesh.face(face).half_edge;
        let mut half_edge = start;
        for _ in 0..3 {
            let edge_id = mesh.half_edge(half_edge).edge;
            if seen.insert(edge_id) && is_flippable_edge(mesh, edge_id) {
                let h0 = mesh.edge(edge_id).half_edge;
                if let Some(twin) = mesh.half_edge(h0).twin
                    && let (Some(f0), Some(f1)) =
                        (mesh.half_edge(h0).face, mesh.half_edge(twin).face)
                    && patch_set.contains(&f0)
                    && patch_set.contains(&f1)
                {
                    out.push(edge_id);
                }
            }
            half_edge = mesh.half_edge(half_edge).next;
        }
    }
    out
}

/// The two vertices the edge would join after a flip, smaller first.
fn flipped_ends(mesh: &Mesh, edge: MeshEdgeId) -> Option<(u32, u32)> {
    let h0 = mesh.edge(edge).half_edge;
    let h1 = mesh.half_edge(h0).twin?;
    let across = |h: HalfEdgeId| mesh.half_edge(mesh.half_edge(h).prev).origin.0 as u32;
    let (a, b) = (across(h0), across(h1));
    Some((a.min(b), a.max(b)))
}

fn edge_incident_faces(mesh: &Mesh, edge: MeshEdgeId) -> Option<(MeshFaceId, MeshFaceId)> {
    let h0 = mesh.edge(edge).half_edge;
    let twin = mesh.half_edge(h0).twin?;
    Some((mesh.half_edge(h0).face?, mesh.half_edge(twin).face?))
}

fn enqueue_face_edges(
    mesh: &Mesh,
    face: MeshFaceId,
    skip: MeshEdgeId,
    queue: &mut VecDeque<MeshEdgeId>,
    in_queue: &mut HashSet<MeshEdgeId>,
) {
    let start = mesh.face(face).half_edge;
    let mut half_edge = start;
    for _ in 0..3 {
        let edge = mesh.half_edge(half_edge).edge;
        if edge != skip && is_flippable_edge(mesh, edge) && in_queue.insert(edge) {
            queue.push_back(edge);
        }
        half_edge = mesh.half_edge(half_edge).next;
    }
}

#[derive(Clone, Copy)]
struct LocalChart {
    origin: Point3,
    e1: Point3,
    e2: Point3,
}

impl LocalChart {
    fn from_triangle(a: Point3, b: Point3, c: Point3) -> Option<Self> {
        let ab = b - a;
        let ac = c - a;
        let e1 = ab.normalize()?;
        let normal = ab.cross(ac).normalize()?;
        let mut e2 = normal.cross(e1);
        if ac.dot(e2) < 0.0 {
            e2 = -e2;
        }
        if !(ac.dot(e2) > 0.0) {
            return None;
        }
        Some(Self { origin: a, e1, e2 })
    }

    fn project(&self, p: Point3) -> Point2 {
        let d = p - self.origin;
        Point2::new(d.dot(self.e1), d.dot(self.e2))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DelaunayChart {
    /// Local tangent chart built from the incident 3D triangle.
    Surface3D,
    /// The face parameter chart carried by the half-edge UVs.
    Uv,
}

/// True when the opposite vertex lies inside the current triangle's
/// circumcircle in a local 3D chart.
fn should_flip_surface(mesh: &Mesh, edge: MeshEdgeId) -> Result<bool> {
    let edge = mesh.edge(edge);
    let h0 = edge.half_edge;
    let Some(h1) = mesh.half_edge(h0).twin else {
        return Ok(false);
    };
    let a = mesh.vertex(mesh.half_edge(h0).origin).position;
    let b = mesh
        .vertex(mesh.half_edge(mesh.half_edge(h0).next).origin)
        .position;
    let c = mesh
        .vertex(mesh.half_edge(mesh.half_edge(h0).prev).origin)
        .position;
    let d = mesh
        .vertex(mesh.half_edge(mesh.half_edge(h1).prev).origin)
        .position;

    let Some(chart) = LocalChart::from_triangle(a, b, c) else {
        return Ok(false);
    };
    let qa = chart.project(a);
    let qb = chart.project(b);
    let qc = chart.project(c);
    let qd = chart.project(d);
    Ok(incircle2d(qa, qb, qc, qd) == Sign::Pos)
}

/// True when the opposite vertex lies inside the current triangle's
/// circumcircle in the face's UV chart.
fn should_flip_uv(mesh: &Mesh, edge: MeshEdgeId, u_scale: f64) -> Result<bool> {
    let edge = mesh.edge(edge);
    let h0 = edge.half_edge;
    let Some(h1) = mesh.half_edge(h0).twin else {
        return Ok(false);
    };
    let h0_next = mesh.half_edge(h0).next;
    let h0_prev = mesh.half_edge(h0).prev;
    let h1_prev = mesh.half_edge(h1).prev;
    let (Some(a), Some(b), Some(c), Some(d)) = (
        mesh.half_edge(h0).uv,
        mesh.half_edge(h0_next).uv,
        mesh.half_edge(h0_prev).uv,
        mesh.half_edge(h1_prev).uv,
    ) else {
        return Ok(false);
    };
    let scaled = |p: Point2| Point2::new(p.u * u_scale, p.v);
    let (a, b, c, d) = (scaled(a), scaled(b), scaled(c), scaled(d));

    // `incircle2d` is defined for a CCW triangle. Faces with anti-aligned
    // sense can carry clockwise UV triangles, so orient the test explicitly.
    let orientation = crate::predicates::orient2d(a, b, c);
    let inside = match orientation {
        Sign::Pos => incircle2d(a, b, c, d),
        Sign::Neg => incircle2d(a, c, b, d),
        Sign::Zero => return Ok(false),
    };
    Ok(inside == Sign::Pos)
}

fn should_flip(
    mesh: &Mesh,
    edge: MeshEdgeId,
    chart: DelaunayChart,
    opts: &LegalizeOptions,
) -> Result<bool> {
    match chart {
        DelaunayChart::Surface3D => should_flip_surface(mesh, edge),
        DelaunayChart::Uv => should_flip_uv(mesh, edge, opts.uv_u_scale),
    }
}

fn legalize_patch(
    mesh: &mut Mesh,
    patch: &[MeshFaceId],
    opts: &LegalizeOptions,
) -> Result<LegalizeStats> {
    legalize_patch_with_chart(mesh, patch, opts, DelaunayChart::Surface3D, &HashSet::new())
}

fn legalize_patch_with_chart(
    mesh: &mut Mesh,
    patch: &[MeshFaceId],
    opts: &LegalizeOptions,
    chart: DelaunayChart,
    taken: &HashSet<(u32, u32)>,
) -> Result<LegalizeStats> {
    let mut stats = LegalizeStats::default();
    if patch.is_empty() {
        return Ok(stats);
    }
    if chart == DelaunayChart::Surface3D && opts.planar_only && !patch_is_planar(mesh, patch) {
        stats.skipped_patches = 1;
        return Ok(stats);
    }

    let patch_set: HashSet<MeshFaceId> = patch.iter().copied().collect();
    let seeds = candidate_edges(mesh, patch, &patch_set);
    let mut queue: VecDeque<MeshEdgeId> = seeds.iter().copied().collect();
    let mut in_queue: HashSet<MeshEdgeId> = seeds.iter().copied().collect();
    let max_pops = opts
        .max_passes
        .saturating_mul(seeds.len().max(1))
        .max(seeds.len());
    let mut pops = 0usize;
    while let Some(edge) = queue.pop_front() {
        in_queue.remove(&edge);
        pops += 1;
        if pops > max_pops || stats.flips >= opts.max_flips {
            break;
        }
        if !is_flippable_edge(mesh, edge) || !should_flip(mesh, edge, chart, opts)? {
            continue;
        }
        if !taken.is_empty() && flipped_ends(mesh, edge).is_some_and(|e| taken.contains(&e)) {
            stats.rejected += 1;
            continue;
        }
        match mesh.flip_edge(edge) {
            Ok(()) => {
                stats.flips += 1;
                if let Some((f0, f1)) = edge_incident_faces(mesh, edge) {
                    enqueue_face_edges(mesh, f0, edge, &mut queue, &mut in_queue);
                    enqueue_face_edges(mesh, f1, edge, &mut queue, &mut in_queue);
                }
            }
            Err(_) => stats.rejected += 1,
        }
    }

    for edge in candidate_edges(mesh, patch, &patch_set) {
        if is_flippable_edge(mesh, edge) && should_flip(mesh, edge, chart, opts)? {
            stats.illegal_remaining += 1;
        }
    }
    if chart == DelaunayChart::Surface3D && opts.planar_only {
        // Planar corner normals are exactly the facet normals. Refresh them once
        // at the end rather than after every individual flip.
        for &face in patch {
            mesh.set_face_flat_normals(face)?;
        }
    }
    Ok(stats)
}

pub fn refine_face(mesh: &mut Mesh, face: MeshFaceId, opts: &RefineOptions) -> Result<RefineStats> {
    let patch = collect_patch(mesh, face);
    refine_patch(mesh, &patch, opts, None)
}

/// Surface-aware refinement for b-rep meshes. New points are projected back
/// onto the source surface and carry its exact surface uv.
pub fn refine_face_with_context(
    ctx: &Context,
    mesh: &mut Mesh,
    face: MeshFaceId,
    opts: &RefineOptions,
) -> Result<RefineStats> {
    let patch = collect_patch(mesh, face);
    refine_patch(mesh, &patch, opts, Some(ctx))
}

pub fn refine_mesh(mesh: &mut Mesh, opts: &RefineOptions) -> Result<RefineStats> {
    refine_mesh_inner(None, mesh, opts)
}

pub fn refine_mesh_with_context(
    ctx: &Context,
    mesh: &mut Mesh,
    opts: &RefineOptions,
) -> Result<RefineStats> {
    refine_mesh_inner(Some(ctx), mesh, opts)
}

fn refine_mesh_inner(
    ctx: Option<&Context>,
    mesh: &mut Mesh,
    opts: &RefineOptions,
) -> Result<RefineStats> {
    if opts.split_brep_edges {
        let Some(ctx) = ctx else {
            return crate::error::invalid("split_brep_edges needs a mesh with its b-rep context");
        };
        return refine_mesh_splitting_brep_edges(ctx, mesh, opts);
    }
    let mut visited = HashSet::new();
    let mut totals = RefineStats::default();
    let seeds: Vec<MeshFaceId> = mesh.faces().map(|(id, _)| id).collect();
    for seed in seeds {
        if visited.contains(&seed) {
            continue;
        }
        let patch = collect_patch(mesh, seed);
        for &face in &patch {
            visited.insert(face);
        }
        let stats = refine_patch(mesh, &patch, opts, ctx)?;
        totals.add(stats);
    }
    Ok(totals)
}

fn legalize_options(opts: &RefineOptions) -> LegalizeOptions {
    LegalizeOptions {
        planar_only: opts.planar_only,
        ..LegalizeOptions::default()
    }
}

fn target_size(opts: &RefineOptions, p: Point3) -> Option<f64> {
    opts.size_field
        .as_ref()
        .map(|field| field.target_edge_length(p))
        .or(opts.target_edge_length)
        .filter(|h| *h > 0.0)
}

fn is_bad(q: &TriangleQuality, center: Point3, opts: &RefineOptions) -> bool {
    let skinny =
        q.min_angle_rad < opts.min_angle || q.circumradius_to_shortest_edge > opts.max_radius_edge;
    let too_large = target_size(opts, center)
        .map(|h| q.max_edge_length > h)
        .unwrap_or(false);
    skinny || too_large
}

fn count_bad(mesh: &Mesh, patch: &[MeshFaceId], opts: &RefineOptions) -> usize {
    patch
        .iter()
        .filter(|&&face| {
            let [a, b, c] = mesh.triangle_positions(face);
            let q = triangle_quality(a, b, c);
            is_bad(&q, (a + b + c) * (1.0 / 3.0), opts)
        })
        .count()
}

fn circumcenter(a: Point3, b: Point3, c: Point3) -> Option<Point3> {
    let u = b - a;
    let v = c - a;
    let n = u.cross(v);
    let n2 = n.dot(n);
    if !(n2 > 0.0) {
        return None;
    }
    let offset = (v * u.dot(u) - u * v.dot(v)).cross(n) * (0.5 / n2);
    Some(a + offset)
}

fn barycentric(a: Point2, b: Point2, c: Point2, p: Point2) -> Option<[f64; 3]> {
    let area = (b - a).cross(c - a);
    if area.abs() <= 1e-30 {
        return None;
    }
    Some([
        (b - p).cross(c - p) / area,
        (c - p).cross(a - p) / area,
        (a - p).cross(b - p) / area,
    ])
}

fn containing_triangle(
    mesh: &Mesh,
    patch: &[MeshFaceId],
    point: Point3,
) -> Option<(MeshFaceId, [f64; 3])> {
    const MARGIN: f64 = 1e-9;
    for &face in patch {
        let [a, b, c] = mesh.triangle_positions(face);
        let Some(chart) = LocalChart::from_triangle(a, b, c) else {
            continue;
        };
        let qa = chart.project(a);
        let qb = chart.project(b);
        let qc = chart.project(c);
        let qp = chart.project(point);
        let Some(weights) = barycentric(qa, qb, qc, qp) else {
            continue;
        };
        if !weights.iter().all(|w| *w > MARGIN && *w < 1.0 - MARGIN) {
            continue;
        }
        // Reject a triangle whose plane is far from the point; on a curved
        // patch the tangent plane is only a local chart.
        let normal = (b - a).cross(c - a).normalize()?;
        let scale = (b - a)
            .length()
            .max((c - b).length())
            .max((a - c).length())
            .max(1e-12);
        if (point - a).dot(normal).abs() > 0.5 * scale {
            continue;
        }
        return Some((face, weights));
    }
    None
}

fn interpolate_uv(mesh: &Mesh, face: MeshFaceId, weights: [f64; 3]) -> Result<Option<Point2>> {
    let [Some(a), Some(b), Some(c)] = mesh.face_uvs(face)? else {
        return Ok(None);
    };
    Ok(Some(a * weights[0] + b * weights[1] + c * weights[2]))
}

struct Insertion {
    face: MeshFaceId,
    position: Point3,
    uv: Option<Point2>,
}

enum RefineAction {
    Insert(Insertion),
    SplitBoundary {
        edge: MeshEdgeId,
        position: Point3,
        uv: [Option<Point2>; 2],
    },
}

fn can_split_boundary(mesh: &Mesh, edge: MeshEdgeId) -> bool {
    let edge_data = mesh.edge(edge);
    mesh.half_edge(edge_data.half_edge).twin.is_none()
        && !edge_data.locked
        && !edge_data.feature
        && edge_data.source.is_none()
}

fn boundary_edges(mesh: &Mesh, patch: &[MeshFaceId]) -> Vec<MeshEdgeId> {
    let patch_set: HashSet<MeshFaceId> = patch.iter().copied().collect();
    let mut out = Vec::new();
    for (edge_id, edge) in mesh.edges() {
        let h0 = edge.half_edge;
        let f0 = mesh.half_edge(h0).face;
        let f1 = mesh
            .half_edge(h0)
            .twin
            .and_then(|twin| mesh.half_edge(twin).face);
        let incident = f0.map(|f| patch_set.contains(&f)).unwrap_or(false)
            || f1.map(|f| patch_set.contains(&f)).unwrap_or(false);
        if !incident {
            continue;
        }
        let is_boundary = mesh.half_edge(h0).twin.is_none() || !is_flippable_edge(mesh, edge_id);
        if is_boundary {
            out.push(edge_id);
        }
    }
    out
}

type BoundaryEdgeGeometry = ((Point3, Point3), (Option<Point2>, Option<Point2>));

fn boundary_edge_geometry(mesh: &Mesh, edge: MeshEdgeId) -> Option<BoundaryEdgeGeometry> {
    let h0 = mesh.edge(edge).half_edge;
    let he = mesh.half_edge(h0);
    let next = mesh.half_edge(he.next);
    Some((
        (
            mesh.vertex(he.origin).position,
            mesh.vertex(next.origin).position,
        ),
        (he.uv, next.uv),
    ))
}

fn encroached_boundary(mesh: &Mesh, patch: &[MeshFaceId], point: Point3) -> Option<MeshEdgeId> {
    for edge in boundary_edges(mesh, patch) {
        let Some(((a, b), _)) = boundary_edge_geometry(mesh, edge) else {
            continue;
        };
        let midpoint = (a + b) * 0.5;
        let half_length = (b - a).length() * 0.5;
        if half_length > 0.0 && point.distance(midpoint) < half_length {
            return Some(edge);
        }
    }
    None
}

fn project_surface_point(
    ctx: &Context,
    mesh: &Mesh,
    face: MeshFaceId,
    point: Point3,
) -> Option<(Point3, Point2)> {
    let source = mesh.face(face).source?;
    let brep_face = ctx.face(source);
    let surface = ctx.surface(brep_face.surface);
    let uv = surface.project_uv(point)?;
    Some((surface.eval(uv.u, uv.v), uv))
}

fn find_action(
    mesh: &Mesh,
    patch: &[MeshFaceId],
    opts: &RefineOptions,
    ctx: Option<&Context>,
    rejected_faces: &mut HashSet<MeshFaceId>,
    stats: &mut RefineStats,
) -> Result<Option<RefineAction>> {
    for &face in patch {
        if rejected_faces.contains(&face) {
            continue;
        }
        let [a, b, c] = mesh.triangle_positions(face);
        let q = triangle_quality(a, b, c);
        let center = (a + b + c) * (1.0 / 3.0);
        if !is_bad(&q, center, opts) {
            continue;
        }
        let Some(mut point) = circumcenter(a, b, c) else {
            rejected_faces.insert(face);
            stats.rejected += 1;
            continue;
        };
        let mut surface_uv = None;
        if let Some(ctx) = ctx {
            let Some((projected, uv)) = project_surface_point(ctx, mesh, face, point) else {
                rejected_faces.insert(face);
                stats.rejected += 1;
                continue;
            };
            point = projected;
            surface_uv = Some(uv);
        }

        if let Some(edge) = encroached_boundary(mesh, patch, point) {
            if !can_split_boundary(mesh, edge) {
                // A locked b-rep boundary cannot be split here. Reject the
                // insertion rather than silently violating the constraint.
                rejected_faces.insert(face);
                stats.rejected += 1;
                continue;
            }
            if opts.allow_boundary_split {
                let Some(((ea, eb), (ua, ub))) = boundary_edge_geometry(mesh, edge) else {
                    rejected_faces.insert(face);
                    stats.rejected += 1;
                    continue;
                };
                let midpoint = (ea + eb) * 0.5;
                let uv = match (ua, ub) {
                    (Some(ua), Some(ub)) => Some((ua + ub) * 0.5),
                    _ => None,
                };
                return Ok(Some(RefineAction::SplitBoundary {
                    edge,
                    position: midpoint,
                    uv: [uv, None],
                }));
            }
            // Unlocked boundary and splitting not allowed: fall through to an
            // interior insertion when the circumcenter lies inside the patch.
        }

        let Some((container, weights)) = containing_triangle(mesh, patch, point) else {
            rejected_faces.insert(face);
            stats.rejected += 1;
            continue;
        };
        let uv = match surface_uv {
            Some(uv) => Some(uv),
            None => interpolate_uv(mesh, container, weights)?,
        };
        return Ok(Some(RefineAction::Insert(Insertion {
            face: container,
            position: point,
            uv,
        })));
    }
    Ok(None)
}

fn refresh_patch_normals(
    ctx: Option<&Context>,
    mesh: &mut Mesh,
    patch: &[MeshFaceId],
    planar_only: bool,
) -> Result<()> {
    if let Some(ctx) = ctx {
        for &face in patch {
            crate::mesher::compute_face_corner_normals(ctx, mesh, face)?;
        }
    } else if planar_only {
        for &face in patch {
            mesh.set_face_flat_normals(face)?;
        }
    }
    Ok(())
}

fn refine_patch(
    mesh: &mut Mesh,
    patch: &[MeshFaceId],
    opts: &RefineOptions,
    ctx: Option<&Context>,
) -> Result<RefineStats> {
    let mut stats = RefineStats::default();
    if patch.is_empty() {
        return Ok(stats);
    }
    let planar = patch_is_planar(mesh, patch);
    if (opts.planar_only && !planar) || (!planar && ctx.is_none()) {
        stats.skipped_patches = 1;
        return Ok(stats);
    }
    let do_legalize = planar || opts.legalize_curved;

    let seed = patch[0];
    let legalize_opts = legalize_options(opts);
    if opts.legalize_first && do_legalize {
        stats.legalize = Some(legalize_patch(mesh, patch, &legalize_opts)?);
        refresh_patch_normals(ctx, mesh, patch, opts.planar_only)?;
    }

    let mut rejected_faces = HashSet::new();
    while stats.inserted + stats.boundary_splits < opts.max_insertions {
        let current = collect_patch(mesh, seed);
        if current.is_empty() {
            break;
        }
        let Some(action) = find_action(mesh, &current, opts, ctx, &mut rejected_faces, &mut stats)?
        else {
            break;
        };
        match action {
            RefineAction::Insert(insertion) => {
                mesh.split_face(insertion.face, insertion.position, insertion.uv)?;
                stats.inserted += 1;
            }
            RefineAction::SplitBoundary { edge, position, uv } => {
                mesh.split_edge(edge, position, uv)?;
                stats.boundary_splits += 1;
            }
        }

        let refreshed = collect_patch(mesh, seed);
        if do_legalize {
            let post = legalize_patch(mesh, &refreshed, &legalize_opts)?;
            stats.flipped += post.flips;
            stats.rejected += post.rejected;
        }
        refresh_patch_normals(ctx, mesh, &refreshed, opts.planar_only)?;
    }

    let final_patch = collect_patch(mesh, seed);
    stats.remaining_bad = count_bad(mesh, &final_patch, opts);
    Ok(stats)
}

// ---------------------------------------------------------------------------
// Delaunay refinement that may split b-rep edges (goal 2026-12-14)
// ---------------------------------------------------------------------------
//
// The R2-R4 refiner above works patch by patch and never splits a b-rep
// boundary edge, so on a die almost every bad triangle is rejected: its
// circumcenter encroaches a locked glyph or face edge. This refiner is
// Ruppert's algorithm on the whole mesh (Shewchuk's formulation, as in
// Triangle):
//
// - Every b-rep edge is a chain of *segments* (constrained mesh edges). A
//   segment is *encroached* when the apex of an adjacent triangle sees it at
//   an angle above π/2 (lies inside its diametral ball). Encroached segments
//   are split first.
// - A bad triangle's circumcenter (in its plane, then projected onto the
//   source surface) is located by walking from the triangle. If the walk is
//   blocked by a segment, or the circumcenter encroaches a segment of its
//   cavity, that segment is split instead; otherwise the circumcenter is
//   inserted and the triangles around it are re-legalized by flips.
// - A segment split puts the new vertex on the b-rep edge's own curve, and
//   `Mesh::split_edge` splits the triangles on *both* sides at once (the two
//   b-rep faces that share the edge), so the mesh stays watertight and both
//   faces keep the same vertex (spec/meshing-export.md §3 and §4.4).
// - Next to an input vertex where segments meet at an acute angle, segments
//   are split on concentric shells (power-of-two distances from the vertex),
//   and a triangle whose shortest edge spans two segments of an input angle
//   below π/3 is not refined: no refinement can beat a sharp input corner,
//   and trying makes Ruppert's algorithm cascade forever.

/// Input angles (radians) at or above this are treated as smooth when
/// deciding where to apply concentric-shell splitting.
const SHELL_ANGLE: f64 = std::f64::consts::FRAC_PI_2;
/// Wedges narrower than this are exempt from refinement (Shewchuk's rule).
const SKIP_WEDGE_ANGLE: f64 = std::f64::consts::FRAC_PI_3;
/// Upper bound on triangles visited when collecting a circumcenter's cavity.
const MAX_CAVITY: usize = 256;

fn is_constrained(mesh: &Mesh, edge: MeshEdgeId) -> bool {
    if !is_flippable_edge(mesh, edge) {
        return true;
    }
    match edge_incident_faces(mesh, edge) {
        Some((f0, f1)) => mesh.face(f0).source != mesh.face(f1).source,
        None => true,
    }
}

/// Outgoing half-edges of `v`, walking its (closed) fan.
fn outgoing_half_edges(mesh: &Mesh, v: MeshVertexId) -> Vec<HalfEdgeId> {
    let mut out = Vec::new();
    let Some(start) = mesh.vertex(v).outgoing else {
        return out;
    };
    let mut h = start;
    loop {
        out.push(h);
        let prev = mesh.half_edge(h).prev;
        let Some(twin) = mesh.half_edge(prev).twin else {
            break;
        };
        h = twin;
        if h == start || out.len() > 4096 {
            break;
        }
    }
    out
}

/// Angle of the triangle of `h` at `h`'s origin.
fn corner_angle(mesh: &Mesh, h: HalfEdgeId) -> f64 {
    let he = mesh.half_edge(h);
    let o = mesh.vertex(he.origin).position;
    let a = mesh.vertex(mesh.half_edge(he.next).origin).position;
    let b = mesh.vertex(mesh.half_edge(he.prev).origin).position;
    let (u, v) = (a - o, b - o);
    let (lu, lv) = (u.length(), v.length());
    if !(lu > 0.0 && lv > 0.0) {
        return 0.0;
    }
    (u.dot(v) / (lu * lv)).clamp(-1.0, 1.0).acos()
}

/// The angle of each b-rep vertex inside each b-rep face that contains it:
/// the sum of that face's triangle corners at the vertex. This is the input
/// angle of the face's boundary at that corner.
pub(crate) fn input_angles(mesh: &Mesh) -> HashMap<(MeshVertexId, BrepFaceId), f64> {
    let mut out: HashMap<(MeshVertexId, BrepFaceId), f64> = HashMap::new();
    for (v, vertex) in mesh.vertices() {
        if vertex.source.is_none() {
            continue;
        }
        for h in outgoing_half_edges(mesh, v) {
            let Some(face) = mesh.half_edge(h).face else {
                continue;
            };
            let Some(source) = mesh.face(face).source else {
                continue;
            };
            *out.entry((v, source)).or_insert(0.0) += corner_angle(mesh, h);
        }
    }
    out
}

/// The quality target's measure (goal 2026-12-14, decision 2): the smallest
/// triangle angle over the mesh, leaving out every triangle incident to an
/// input vertex (a b-rep vertex: a glyph-outline or face corner) whose own
/// angle in that triangle's b-rep face is below `sharp` radians. Returns the
/// minimum (`f64::INFINITY` if every triangle is left out), the number of
/// triangles left out, and the number of (vertex, face) corners below `sharp`.
pub fn min_angle_away_from_sharp_corners(mesh: &Mesh, sharp: f64) -> (f64, usize, usize) {
    let angles = input_angles(mesh);
    let corners = angles.values().filter(|&&a| a < sharp).count();
    let mut min = f64::INFINITY;
    let mut left_out = 0;
    for (face, data) in mesh.faces() {
        let hs = face_half_edge_ids(mesh, face);
        let near_sharp = data.source.is_some_and(|source| {
            hs.iter().any(|&h| {
                angles
                    .get(&(mesh.half_edge(h).origin, source))
                    .is_some_and(|&a| a < sharp)
            })
        });
        if near_sharp {
            left_out += 1;
            continue;
        }
        let [a, b, c] = mesh.triangle_positions(face);
        min = min.min(triangle_quality(a, b, c).min_angle_rad);
    }
    (min, left_out, corners)
}

enum Located {
    Inside(MeshFaceId),
    OnEdge(MeshEdgeId),
    Blocked(MeshEdgeId),
}

struct QualityRefiner<'a> {
    ctx: &'a Context,
    opts: &'a RefineOptions,
    input_angle: HashMap<(MeshVertexId, BrepFaceId), f64>,
    brep_vertex: HashMap<BrepVertexId, MeshVertexId>,
    min_segment: f64,
    tri_queue: VecDeque<MeshFaceId>,
    seg_queue: VecDeque<MeshEdgeId>,
    rejected: HashSet<[MeshVertexId; 3]>,
    stats: RefineStats,
}

fn triangle_key(mesh: &Mesh, face: MeshFaceId) -> [MeshVertexId; 3] {
    let h0 = mesh.face(face).half_edge;
    let h1 = mesh.half_edge(h0).next;
    let h2 = mesh.half_edge(h1).next;
    let mut key = [
        mesh.half_edge(h0).origin,
        mesh.half_edge(h1).origin,
        mesh.half_edge(h2).origin,
    ];
    key.sort();
    key
}

fn face_half_edge_ids(mesh: &Mesh, face: MeshFaceId) -> [HalfEdgeId; 3] {
    let h0 = mesh.face(face).half_edge;
    let h1 = mesh.half_edge(h0).next;
    let h2 = mesh.half_edge(h1).next;
    [h0, h1, h2]
}

fn u_period(surface: &crate::geom::Surface) -> Option<f64> {
    use crate::geom::Surface;
    match surface {
        Surface::Cylinder(_)
        | Surface::Cone(_)
        | Surface::Sphere(_)
        | Surface::Nurbs(_)
        | Surface::Torus(_) => Some(std::f64::consts::TAU),
        _ => None,
    }
}

/// Shift a projected `uv` by whole periods so it lands next to `near`.
fn unwrap_uv(uv: Point2, near: Point2, period: Option<f64>) -> Point2 {
    let Some(p) = period else {
        return uv;
    };
    let k = ((near.u - uv.u) / p).round();
    Point2::new(uv.u + k * p, uv.v)
}

impl<'a> QualityRefiner<'a> {
    fn new(ctx: &'a Context, mesh: &Mesh, opts: &'a RefineOptions) -> Self {
        let mut brep_vertex = HashMap::new();
        for (v, vertex) in mesh.vertices() {
            if let Some(source) = vertex.source {
                brep_vertex.insert(source, v);
            }
        }
        let diag = mesh.bbox().diagonal();
        Self {
            ctx,
            opts,
            input_angle: input_angles(mesh),
            brep_vertex,
            min_segment: 1e-7 * diag.max(crate::tolerance::MIN_SCALE),
            tri_queue: VecDeque::new(),
            seg_queue: VecDeque::new(),
            rejected: HashSet::new(),
            stats: RefineStats::default(),
        }
    }

    fn surface_of(&self, mesh: &Mesh, face: MeshFaceId) -> Option<&'a crate::geom::Surface> {
        let source = mesh.face(face).source?;
        Some(self.ctx.surface(self.ctx.face(source).surface))
    }

    /// Triangles are refined on planes and extrusions (developable, so the
    /// triangle-plane charts are exact up to the profile's curvature). On a
    /// quadric or torus the far circumcenters of slivers cannot be located
    /// reliably through tangent charts, and the walk cascades into ever
    /// smaller triangles; those faces are left as meshed (their b-rep edges
    /// may still be split for a neighbour) and count in `remaining_bad`.
    fn refinable(&self, mesh: &Mesh, face: MeshFaceId) -> bool {
        matches!(
            self.surface_of(mesh, face),
            Some(crate::geom::Surface::Plane(_) | crate::geom::Surface::Extrusion(_))
        )
    }

    fn is_bad(&self, mesh: &Mesh, face: MeshFaceId) -> bool {
        let [a, b, c] = mesh.triangle_positions(face);
        let q = triangle_quality(a, b, c);
        is_bad(&q, (a + b + c) * (1.0 / 3.0), self.opts)
    }

    /// The b-rep edges a mesh vertex lies on (sources of its constrained
    /// edges), and the b-rep vertex it is, if any.
    fn chains(&self, mesh: &Mesh, v: MeshVertexId) -> Vec<BrepEdgeId> {
        let mut out = Vec::new();
        for h in outgoing_half_edges(mesh, v) {
            if let Some(src) = mesh.edge(mesh.half_edge(h).edge).source
                && !out.contains(&src)
            {
                out.push(src);
            }
        }
        out
    }

    fn brep_edge_ends(&self, e: BrepEdgeId) -> [BrepVertexId; 2] {
        let edge = self.ctx.edge(e);
        [edge.v0, edge.v1]
    }

    /// Shewchuk's rule: a bad triangle whose shortest edge joins two
    /// segments that meet at an input vertex with a narrow wedge (in this
    /// face) is left alone. So is a triangle whose smallest angle is a whole
    /// input corner (both of its edges there are segments).
    fn exempt(&self, mesh: &Mesh, face: MeshFaceId) -> bool {
        let Some(source) = mesh.face(face).source else {
            return false;
        };
        let hs = face_half_edge_ids(mesh, face);
        // Corner rule.
        let mut min_corner = (f64::INFINITY, hs[0]);
        for &h in &hs {
            let angle = corner_angle(mesh, h);
            if angle < min_corner.0 {
                min_corner = (angle, h);
            }
        }
        let h = min_corner.1;
        let he = mesh.half_edge(h);
        if mesh.vertex(he.origin).source.is_some()
            && is_constrained(mesh, he.edge)
            && is_constrained(mesh, mesh.half_edge(he.prev).edge)
        {
            return true;
        }
        // Shortest-edge rule.
        let mut shortest = (f64::INFINITY, hs[0]);
        for &h in &hs {
            let he = mesh.half_edge(h);
            let a = mesh.vertex(he.origin).position;
            let b = mesh.vertex(mesh.half_edge(he.next).origin).position;
            let len = a.distance(b);
            if len < shortest.0 {
                shortest = (len, h);
            }
        }
        let p = mesh.half_edge(shortest.1).origin;
        let q = mesh.half_edge(mesh.half_edge(shortest.1).next).origin;
        let ends = |v: MeshVertexId| -> Vec<(Option<BrepEdgeId>, BrepVertexId)> {
            let mut out = Vec::new();
            if let Some(bv) = mesh.vertex(v).source {
                out.push((None, bv));
            }
            for e in self.chains(mesh, v) {
                for bv in self.brep_edge_ends(e) {
                    out.push((Some(e), bv));
                }
            }
            out
        };
        let ep = ends(p);
        let eq = ends(q);
        for &(edge_p, vp) in &ep {
            for &(edge_q, vq) in &eq {
                if vp != vq {
                    continue;
                }
                // Both on the same single segment chain is not a wedge.
                if edge_p.is_some() && edge_p == edge_q {
                    continue;
                }
                let Some(&apex) = self.brep_vertex.get(&vp) else {
                    continue;
                };
                if !self
                    .input_angle
                    .get(&(apex, source))
                    .is_some_and(|&angle| angle < SKIP_WEDGE_ANGLE)
                {
                    continue;
                }
                // Only inside the shell through p and q: a triangle that
                // reaches further out than its shortest edge can be refined
                // without cascading towards the apex.
                let o = mesh.vertex(apex).position;
                let shell = o
                    .distance(mesh.vertex(p).position)
                    .max(o.distance(mesh.vertex(q).position));
                let third = hs
                    .iter()
                    .map(|&h| mesh.half_edge(h).origin)
                    .find(|&v| v != p && v != q)
                    .expect("triangle has a third vertex");
                if o.distance(mesh.vertex(third).position) <= 1.01 * shell {
                    return true;
                }
            }
        }
        false
    }

    fn segment_length(&self, mesh: &Mesh, edge: MeshEdgeId) -> f64 {
        let (a, b) = mesh.edge_endpoints(edge).expect("edge endpoints");
        mesh.vertex(a).position.distance(mesh.vertex(b).position)
    }

    fn splittable(&self, mesh: &Mesh, edge: MeshEdgeId) -> bool {
        self.segment_length(mesh, edge) > 2.0 * self.min_segment
    }

    /// True when the apex of a triangle next to `edge` lies inside its
    /// diametral ball (sees it at more than a right angle).
    fn encroached(&self, mesh: &Mesh, edge: MeshEdgeId) -> bool {
        let h0 = mesh.edge(edge).half_edge;
        let mut sides = vec![h0];
        if let Some(t) = mesh.half_edge(h0).twin {
            sides.push(t);
        }
        for h in sides {
            let he = mesh.half_edge(h);
            if he.face.is_none() {
                continue;
            }
            let a = mesh.vertex(he.origin).position;
            let b = mesh.vertex(mesh.half_edge(he.next).origin).position;
            let apex = mesh.vertex(mesh.half_edge(he.prev).origin).position;
            let (u, v) = (a - apex, b - apex);
            if u.dot(v) < -1e-12 * u.length() * v.length() {
                return true;
            }
        }
        false
    }

    /// Where to split segment `edge`: the chord fraction measured from its
    /// first endpoint. Concentric shells next to an acute input vertex.
    fn split_fraction(&self, mesh: &Mesh, edge: MeshEdgeId) -> f64 {
        let (a, b) = mesh.edge_endpoints(edge).expect("edge endpoints");
        let acute = |v: MeshVertexId| -> bool {
            mesh.vertex(v).source.is_some()
                && self
                    .input_angle
                    .iter()
                    .any(|(&(w, _), &angle)| w == v && angle < SHELL_ANGLE)
        };
        let (from_a, apex_is_a) = match (acute(a), acute(b)) {
            (true, false) => (true, true),
            (false, true) => (true, false),
            _ => (false, false),
        };
        if !from_a {
            return 0.5;
        }
        let len = self.segment_length(mesh, edge);
        let d = 2f64.powf((2.0 * len / 3.0).log2().floor());
        let f = (d / len).clamp(1.0 / 3.0, 2.0 / 3.0);
        if apex_is_a { f } else { 1.0 - f }
    }

    /// The uv of a new point `p` on the side of half-edge `h` (from `a` to
    /// `b`, fraction `f`): the surface projection, unwrapped next to the
    /// linear interpolation and checked against it.
    fn side_uv(&self, mesh: &Mesh, h: HalfEdgeId, f: f64, p: Point3) -> Option<Point2> {
        let he = mesh.half_edge(h);
        let face = he.face?;
        let ua = he.uv?;
        let ub = mesh.half_edge(he.next).uv?;
        let lin = ua + (ub - ua) * f;
        let Some(surface) = self.surface_of(mesh, face) else {
            return Some(lin);
        };
        let Some(proj) = surface.project_uv(p) else {
            return Some(lin);
        };
        let proj = unwrap_uv(proj, lin, u_period(surface));
        let span = (ub - ua).length().max(1e-300);
        if (proj - lin).length() <= span {
            Some(proj)
        } else {
            Some(lin)
        }
    }

    fn split_segment(&mut self, mesh: &mut Mesh, edge: MeshEdgeId) -> Result<()> {
        let f = self.split_fraction(mesh, edge);
        let h0 = mesh.edge(edge).half_edge;
        let a = mesh.vertex(mesh.half_edge(h0).origin).position;
        let b = mesh
            .vertex(mesh.half_edge(mesh.half_edge(h0).next).origin)
            .position;
        let chord = a + (b - a) * f;
        let len = a.distance(b);
        let mut p = chord;
        if let Some(src) = mesh.edge(edge).source {
            let curve = self.ctx.curve3(self.ctx.edge(src).curve);
            let (t, _) = curve.closest_point(chord);
            let on = curve.eval(t);
            if on.distance(chord) <= 0.25 * len
                && on.distance(a) > 0.1 * len
                && on.distance(b) > 0.1 * len
            {
                p = on;
            }
        }
        let uv0 = self.side_uv(mesh, h0, f, p);
        let uv1 = match mesh.half_edge(h0).twin {
            // The twin runs from b to a.
            Some(t) => self.side_uv(mesh, t, 1.0 - f, p),
            None => None,
        };
        let m = mesh.split_edge(edge, p, [uv0, uv1])?;
        self.stats.boundary_splits += 1;
        self.after_insert(mesh, m)
    }

    fn legalize_around(&mut self, mesh: &mut Mesh, m: MeshVertexId) -> Result<()> {
        let mut stack: Vec<MeshEdgeId> = outgoing_half_edges(mesh, m)
            .into_iter()
            .map(|h| mesh.half_edge(mesh.half_edge(h).next).edge)
            .collect();
        let mut budget = 64 * stack.len() + 1024;
        while let Some(edge) = stack.pop() {
            if budget == 0 {
                break;
            }
            budget -= 1;
            if is_constrained(mesh, edge) || !should_flip_surface(mesh, edge)? {
                continue;
            }
            if mesh.flip_edge(edge).is_ok() {
                self.stats.flipped += 1;
                if let Some((f0, f1)) = edge_incident_faces(mesh, edge) {
                    for face in [f0, f1] {
                        for h in face_half_edge_ids(mesh, face) {
                            let he = mesh.half_edge(h);
                            let e = he.edge;
                            let touches_m = he.origin == m || mesh.half_edge(he.next).origin == m;
                            if e != edge && !touches_m {
                                stack.push(e);
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn after_insert(&mut self, mesh: &mut Mesh, m: MeshVertexId) -> Result<()> {
        self.legalize_around(mesh, m)?;
        for h in outgoing_half_edges(mesh, m) {
            let he = mesh.half_edge(h);
            if let Some(face) = he.face {
                self.tri_queue.push_back(face);
                for h2 in face_half_edge_ids(mesh, face) {
                    let e = mesh.half_edge(h2).edge;
                    if is_constrained(mesh, e) {
                        self.seg_queue.push_back(e);
                    }
                }
            }
        }
        Ok(())
    }

    /// Walk from `start` towards `p` across unconstrained edges.
    fn locate(&self, mesh: &Mesh, start: MeshFaceId, p: Point3) -> Option<Located> {
        let mut face = start;
        let mut previous: Option<MeshFaceId> = None;
        for _ in 0..(4 * mesh.face_count()).clamp(64, 4096) {
            let hs = face_half_edge_ids(mesh, face);
            let [a, b, c] = mesh.triangle_positions(face);
            let chart = LocalChart::from_triangle(a, b, c)?;
            let w = barycentric(
                chart.project(a),
                chart.project(b),
                chart.project(c),
                chart.project(p),
            )?;
            // The edge opposite vertex i is the half-edge starting at i+1.
            let opposite = |i: usize| hs[(i + 1) % 3];
            let min_i = (0..3)
                .min_by(|&i, &j| w[i].partial_cmp(&w[j]).unwrap_or(std::cmp::Ordering::Equal))
                .unwrap();
            const ON_EDGE: f64 = 1e-9;
            if w[min_i] >= -ON_EDGE {
                let tiny: Vec<usize> = (0..3).filter(|&i| w[i].abs() <= ON_EDGE).collect();
                return match tiny.len() {
                    0 => Some(Located::Inside(face)),
                    1 => Some(Located::OnEdge(mesh.half_edge(opposite(tiny[0])).edge)),
                    // On (or next to) an existing vertex: nothing to insert.
                    _ => None,
                };
            }
            // Cross the edge with the most negative weight, but never straight
            // back to where we came from.
            let mut order = [0usize, 1, 2];
            order.sort_by(|&i, &j| w[i].partial_cmp(&w[j]).unwrap_or(std::cmp::Ordering::Equal));
            let mut moved = false;
            let mut back_edge = None;
            for i in order {
                if w[i] >= -ON_EDGE {
                    break;
                }
                let h = opposite(i);
                let edge = mesh.half_edge(h).edge;
                if is_constrained(mesh, edge) {
                    return Some(Located::Blocked(edge));
                }
                let next = mesh.half_edge(mesh.half_edge(h).twin?).face?;
                if Some(next) == previous {
                    // Only a point within a sliver of the edge counts as on
                    // it: 2% of the edge's length from it, in 3D (a
                    // barycentric margin is too tight in an obtuse triangle,
                    // whose heights are short).
                    let (e0, e1) = mesh.edge_endpoints(edge)?;
                    let (e0, e1) = (mesh.vertex(e0).position, mesh.vertex(e1).position);
                    let d = e1 - e0;
                    let t = ((p - e0).dot(d) / d.dot(d)).clamp(0.0, 1.0);
                    if p.distance(e0 + d * t) <= 0.02 * d.length() {
                        back_edge = Some(edge);
                    }
                    continue;
                }
                previous = Some(face);
                face = next;
                moved = true;
                break;
            }
            if !moved {
                // On a curved patch the two triangles' tangent charts can each
                // put a point just across their shared edge: it is on that
                // edge, up to the surface's curvature.
                return back_edge.map(Located::OnEdge);
            }
        }
        None
    }

    /// A segment of `p`'s cavity (the triangles whose circumcircles contain
    /// `p`, reached across unconstrained edges) that `p` encroaches.
    fn cavity_encroached(&self, mesh: &Mesh, start: MeshFaceId, p: Point3) -> Option<MeshEdgeId> {
        let mut seen = HashSet::new();
        let mut stack = vec![start];
        while let Some(face) = stack.pop() {
            if !seen.insert(face) || seen.len() > MAX_CAVITY {
                continue;
            }
            for h in face_half_edge_ids(mesh, face) {
                let edge = mesh.half_edge(h).edge;
                if is_constrained(mesh, edge) {
                    let (a, b) = mesh.edge_endpoints(edge)?;
                    let (a, b) = (mesh.vertex(a).position, mesh.vertex(b).position);
                    if p.distance((a + b) * 0.5) < 0.5 * a.distance(b) {
                        return Some(edge);
                    }
                    continue;
                }
                let Some(twin) = mesh.half_edge(h).twin else {
                    continue;
                };
                let Some(next) = mesh.half_edge(twin).face else {
                    continue;
                };
                if seen.contains(&next) {
                    continue;
                }
                let [a, b, c] = mesh.triangle_positions(next);
                if let Some(cc) = circumcenter(a, b, c)
                    && p.distance(cc) < cc.distance(a)
                {
                    stack.push(next);
                }
            }
        }
        None
    }

    fn reject(&mut self, mesh: &Mesh, face: MeshFaceId) {
        self.rejected.insert(triangle_key(mesh, face));
        self.stats.rejected += 1;
    }

    fn refine_triangle(&mut self, mesh: &mut Mesh, face: MeshFaceId) -> Result<()> {
        let [a, b, c] = mesh.triangle_positions(face);
        let Some(center) = circumcenter(a, b, c) else {
            self.reject(mesh, face);
            return Ok(());
        };
        let Some(surface) = self.surface_of(mesh, face) else {
            self.reject(mesh, face);
            return Ok(());
        };
        let Some(uv) = surface.project_uv(center) else {
            self.reject(mesh, face);
            return Ok(());
        };
        let point = surface.eval(uv.u, uv.v);
        match self.locate(mesh, face, point) {
            None => self.reject(mesh, face),
            Some(Located::Blocked(edge)) => {
                if self.splittable(mesh, edge) {
                    self.split_segment(mesh, edge)?;
                    self.tri_queue.push_back(face);
                } else {
                    self.reject(mesh, face);
                }
            }
            Some(Located::OnEdge(edge)) if is_constrained(mesh, edge) => {
                if self.splittable(mesh, edge) {
                    self.split_segment(mesh, edge)?;
                    self.tri_queue.push_back(face);
                } else {
                    self.reject(mesh, face);
                }
            }
            Some(Located::OnEdge(edge)) => {
                if let Some(seg) = self.cavity_encroached(
                    mesh,
                    mesh.half_edge(mesh.edge(edge).half_edge)
                        .face
                        .unwrap_or(face),
                    point,
                ) {
                    if self.splittable(mesh, seg) {
                        self.split_segment(mesh, seg)?;
                        self.tri_queue.push_back(face);
                    } else {
                        self.reject(mesh, face);
                    }
                    return Ok(());
                }
                let h0 = mesh.edge(edge).half_edge;
                let near = mesh.half_edge(h0).uv.unwrap_or(uv);
                let uv = unwrap_uv(uv, near, u_period(surface));
                let twin_uv = mesh.half_edge(h0).twin.map(|_| uv);
                let m = mesh.split_edge(edge, point, [Some(uv), twin_uv])?;
                self.stats.inserted += 1;
                self.after_insert(mesh, m)?;
            }
            Some(Located::Inside(container)) => {
                if let Some(seg) = self.cavity_encroached(mesh, container, point) {
                    if self.splittable(mesh, seg) {
                        self.split_segment(mesh, seg)?;
                        self.tri_queue.push_back(face);
                    } else {
                        self.reject(mesh, face);
                    }
                    return Ok(());
                }
                let [ua, ub, uc] = mesh.face_uvs(container)?;
                let near = match (ua, ub, uc) {
                    (Some(ua), Some(ub), Some(uc)) => (ua + ub + uc) * (1.0 / 3.0),
                    _ => uv,
                };
                let uv = unwrap_uv(uv, near, u_period(surface));
                let split = mesh.split_face(container, point, Some(uv))?;
                self.stats.inserted += 1;
                self.after_insert(mesh, split.vertex)?;
            }
        }
        Ok(())
    }

    fn run(&mut self, mesh: &mut Mesh) -> Result<()> {
        for (edge, _) in mesh.edges() {
            if is_constrained(mesh, edge) {
                self.seg_queue.push_back(edge);
            }
        }
        for (face, _) in mesh.faces() {
            self.tri_queue.push_back(face);
        }
        loop {
            if self.stats.inserted + self.stats.boundary_splits >= self.opts.max_insertions {
                break;
            }
            if let Some(edge) = self.seg_queue.pop_front() {
                if is_constrained(mesh, edge)
                    && self.encroached(mesh, edge)
                    && self.splittable(mesh, edge)
                {
                    self.split_segment(mesh, edge)?;
                }
                continue;
            }
            let Some(face) = self.tri_queue.pop_front() else {
                break;
            };
            if !self.is_bad(mesh, face)
                || !self.refinable(mesh, face)
                || self.rejected.contains(&triangle_key(mesh, face))
                || self.exempt(mesh, face)
            {
                continue;
            }
            self.refine_triangle(mesh, face)?;
        }
        let mut remaining = 0;
        let mut exempt = 0;
        for (face, _) in mesh.faces() {
            if self.is_bad(mesh, face) {
                if self.exempt(mesh, face) {
                    exempt += 1;
                } else {
                    remaining += 1;
                }
            }
        }
        self.stats.remaining_bad = remaining;
        self.stats.exempt = exempt;
        Ok(())
    }
}

/// Refine the whole mesh to the quality bound, splitting b-rep edges where
/// Ruppert's algorithm needs to (`RefineOptions::split_brep_edges`).
fn refine_mesh_splitting_brep_edges(
    ctx: &Context,
    mesh: &mut Mesh,
    opts: &RefineOptions,
) -> Result<RefineStats> {
    let mut legalize = None;
    if opts.legalize_first {
        let lopts = LegalizeOptions {
            planar_only: false,
            ..LegalizeOptions::default()
        };
        legalize = Some(delaunayize_mesh(mesh, &lopts)?);
    }
    let mut refiner = QualityRefiner::new(ctx, mesh, opts);
    refiner.run(mesh)?;
    refresh_all_corner_normals(ctx, mesh)?;
    let mut stats = refiner.stats;
    stats.legalize = legalize;
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linalg::Point3;

    fn p2(x: f64, y: f64) -> Point2 {
        Point2::new(x, y)
    }

    fn quad_mesh(positions: [Point3; 4], triangles: [[u32; 3]; 2], uvs: [[Point2; 3]; 2]) -> Mesh {
        let mut mesh = Mesh::from_indexed(&positions, &triangles).unwrap();
        let boundary = [(0u32, 1u32), (1, 2), (2, 3), (3, 0)];
        let edge_ids: Vec<_> = mesh.edges().map(|(edge_id, _)| edge_id).collect();
        for edge_id in edge_ids {
            if let Some((a, b)) = mesh.edge_endpoints(edge_id) {
                let pair = if a.0 < b.0 {
                    (a.0 as u32, b.0 as u32)
                } else {
                    (b.0 as u32, a.0 as u32)
                };
                if boundary.contains(&pair) {
                    mesh.set_edge_locked(edge_id, true);
                }
            }
        }
        for (face, uv) in uvs.iter().enumerate() {
            mesh.set_face_uvs(MeshFaceId(face), [Some(uv[0]), Some(uv[1]), Some(uv[2])])
                .unwrap();
        }
        mesh
    }

    fn has_edge(mesh: &Mesh, a: u32, b: u32) -> bool {
        mesh.edges().any(|(edge_id, _)| {
            mesh.edge_endpoints(edge_id)
                .map(|(x, y)| {
                    (x.0 == a as usize && y.0 == b as usize)
                        || (x.0 == b as usize && y.0 == a as usize)
                })
                .unwrap_or(false)
        })
    }

    fn find_edge(mesh: &Mesh, a: u32, b: u32) -> MeshEdgeId {
        mesh.edges()
            .find(|(edge_id, _)| {
                mesh.edge_endpoints(*edge_id)
                    .map(|(x, y)| {
                        (x.0 == a as usize && y.0 == b as usize)
                            || (x.0 == b as usize && y.0 == a as usize)
                    })
                    .unwrap_or(false)
            })
            .map(|(edge_id, _)| edge_id)
            .unwrap()
    }

    fn non_delaunay_quad() -> Mesh {
        quad_mesh(
            [
                Point3::new(0.0, 0.0, 0.0),
                Point3::new(4.0, 0.0, 0.0),
                Point3::new(4.0, 2.0, 0.0),
                Point3::new(0.0, 1.0, 0.0),
            ],
            [[0, 1, 2], [0, 2, 3]],
            [
                [p2(0.0, 0.0), p2(4.0, 0.0), p2(4.0, 2.0)],
                [p2(0.0, 0.0), p2(4.0, 2.0), p2(0.0, 1.0)],
            ],
        )
    }

    #[test]
    fn flips_a_non_delaunay_diagonal() {
        let mut mesh = non_delaunay_quad();
        assert!(has_edge(&mesh, 0, 2));
        let stats =
            delaunayize_face(&mut mesh, MeshFaceId(0), &LegalizeOptions::default()).unwrap();
        assert_eq!(stats.flips, 1);
        assert_eq!(stats.illegal_remaining, 0);
        assert!(has_edge(&mesh, 1, 3));
        assert!(!has_edge(&mesh, 0, 2));
        mesh.validate().unwrap();
        assert!(mesh.corner_normals().iter().all(Option::is_some));
    }

    #[test]
    fn uv_legalization_flips_a_non_delaunay_diagonal() {
        let mut mesh = non_delaunay_quad();
        assert!(has_edge(&mesh, 0, 2));
        let stats = delaunayize_face_uv(
            &mut mesh,
            MeshFaceId(0),
            &LegalizeOptions::default(),
            &HashSet::new(),
        )
        .unwrap();
        assert_eq!(stats.flips, 1);
        assert_eq!(stats.illegal_remaining, 0);
        assert!(has_edge(&mesh, 1, 3));
        assert!(!has_edge(&mesh, 0, 2));
        mesh.validate().unwrap();
    }

    #[test]
    fn uv_legalization_is_idempotent() {
        let mut mesh = non_delaunay_quad();
        let opts = LegalizeOptions::default();
        delaunayize_face_uv(&mut mesh, MeshFaceId(0), &opts, &HashSet::new()).unwrap();
        let stats = delaunayize_face_uv(&mut mesh, MeshFaceId(0), &opts, &HashSet::new()).unwrap();
        assert_eq!(stats.flips, 0);
        assert_eq!(stats.illegal_remaining, 0);
    }

    #[test]
    fn legalize_is_idempotent() {
        let mut mesh = non_delaunay_quad();
        let opts = LegalizeOptions::default();
        delaunayize_face(&mut mesh, MeshFaceId(0), &opts).unwrap();
        let stats = delaunayize_face(&mut mesh, MeshFaceId(0), &opts).unwrap();
        assert_eq!(stats.flips, 0);
        assert_eq!(stats.illegal_remaining, 0);
    }

    #[test]
    fn locked_diagonal_is_preserved() {
        let mut mesh = non_delaunay_quad();
        let diagonal = find_edge(&mesh, 0, 2);
        mesh.set_edge_locked(diagonal, true);
        let stats =
            delaunayize_face(&mut mesh, MeshFaceId(0), &LegalizeOptions::default()).unwrap();
        assert_eq!(stats.flips, 0);
        assert!(has_edge(&mesh, 0, 2));
        assert!(!has_edge(&mesh, 1, 3));
    }

    #[test]
    fn non_planar_patch_is_skipped_by_default() {
        let mut mesh = quad_mesh(
            [
                Point3::new(0.0, 0.0, 0.0),
                Point3::new(4.0, 0.0, 0.0),
                Point3::new(4.0, 2.0, 0.0),
                Point3::new(0.0, 1.0, 1.0),
            ],
            [[0, 1, 2], [0, 2, 3]],
            [
                [p2(0.0, 0.0), p2(4.0, 0.0), p2(4.0, 2.0)],
                [p2(0.0, 0.0), p2(4.0, 2.0), p2(0.0, 1.0)],
            ],
        );
        let stats =
            delaunayize_face(&mut mesh, MeshFaceId(0), &LegalizeOptions::default()).unwrap();
        assert_eq!(stats.skipped_patches, 1);
        assert_eq!(stats.flips, 0);
        assert!(has_edge(&mesh, 0, 2));
    }

    #[test]
    fn mesh_legalization_visits_all_patches() {
        let mut mesh = non_delaunay_quad();
        let stats = delaunayize_mesh(&mut mesh, &LegalizeOptions::default()).unwrap();
        assert_eq!(stats.flips, 1);
        assert!(has_edge(&mesh, 1, 3));
    }

    fn square_quad() -> Mesh {
        quad_mesh(
            [
                Point3::new(0.0, 0.0, 0.0),
                Point3::new(1.0, 0.0, 0.0),
                Point3::new(1.0, 1.0, 0.0),
                Point3::new(0.0, 1.0, 0.0),
            ],
            [[0, 1, 2], [0, 2, 3]],
            [
                [p2(0.0, 0.0), p2(1.0, 0.0), p2(1.0, 1.0)],
                [p2(0.0, 0.0), p2(1.0, 1.0), p2(0.0, 1.0)],
            ],
        )
    }

    fn equilateral_mesh() -> Mesh {
        let positions = vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.5, 3.0_f64.sqrt() / 2.0, 0.0),
        ];
        let triangles = vec![[0, 1, 2]];
        let mut mesh = Mesh::from_indexed(&positions, &triangles).unwrap();
        mesh.set_face_uvs(
            MeshFaceId(0),
            [
                Some(Point2::new(0.0, 0.0)),
                Some(Point2::new(1.0, 0.0)),
                Some(Point2::new(0.5, 3.0_f64.sqrt() / 2.0)),
            ],
        )
        .unwrap();
        mesh
    }

    #[test]
    fn adequate_mesh_gets_no_insertions() {
        let mut mesh = square_quad();
        let opts = RefineOptions {
            target_edge_length: Some(100.0),
            min_angle: 0.0,
            max_radius_edge: 100.0,
            ..RefineOptions::default()
        };
        let stats = refine_face(&mut mesh, MeshFaceId(0), &opts).unwrap();
        assert_eq!(stats.inserted, 0);
        assert_eq!(stats.remaining_bad, 0);
    }

    #[test]
    fn inserts_an_inside_circumcenter_for_a_size_bad_triangle() {
        let mut mesh = equilateral_mesh();
        let opts = RefineOptions {
            size_field: Some(Box::new(ConstantSizeField::new(0.8))),
            min_angle: 0.0,
            max_radius_edge: 100.0,
            max_insertions: 10,
            ..RefineOptions::default()
        };
        let stats = refine_face(&mut mesh, MeshFaceId(0), &opts).unwrap();
        assert!(stats.inserted >= 1, "expected at least one insertion");
        assert!(mesh.face_count() > 1);
        mesh.validate().unwrap();
        assert!(stats.remaining_bad >= 1);
    }

    #[test]
    fn boundary_splitting_grades_an_open_planar_patch() {
        let mut mesh = equilateral_mesh();
        let opts = RefineOptions {
            size_field: Some(Box::new(ConstantSizeField::new(0.35))),
            min_angle: 0.0,
            max_radius_edge: 100.0,
            max_insertions: 500,
            allow_boundary_split: true,
            ..RefineOptions::default()
        };
        let stats = refine_face(&mut mesh, MeshFaceId(0), &opts).unwrap();
        let q = mesh.quality();
        eprintln!(
            "boundary split stats: {stats:?}; max_edge={}",
            q.max_edge_length
        );
        assert!(stats.boundary_splits > 0, "expected boundary splits");
        assert!(stats.inserted > 0, "expected interior insertions");
        assert!(
            q.max_edge_length <= 0.35 + 1e-9,
            "max edge {} exceeds target",
            q.max_edge_length
        );
        mesh.validate().unwrap();
    }

    #[test]
    fn locked_boundary_encroachment_is_rejected_not_split() {
        let mut mesh = equilateral_mesh();
        let edges: Vec<_> = mesh.edges().map(|(edge_id, _)| edge_id).collect();
        for edge in edges {
            let half_edge = mesh.edge(edge).half_edge;
            if mesh.half_edge(half_edge).twin.is_none() {
                mesh.set_edge_locked(edge, true);
            }
        }
        let opts = RefineOptions {
            size_field: Some(Box::new(ConstantSizeField::new(0.35))),
            min_angle: 0.0,
            max_radius_edge: 100.0,
            max_insertions: 50,
            allow_boundary_split: true,
            ..RefineOptions::default()
        };
        let stats = refine_face(&mut mesh, MeshFaceId(0), &opts).unwrap();
        assert_eq!(stats.boundary_splits, 0);
        assert_eq!(stats.inserted, 0);
        assert!(stats.rejected > 0);
        assert_eq!(mesh.face_count(), 1);
        mesh.validate().unwrap();
    }

    #[test]
    fn refines_a_curved_profile_extrusion() {
        use crate::brep::Context;
        use crate::compiler::build_extrusion;
        use crate::linalg::Mat4;
        use crate::mesher::{MeshParams, mesh_solid_set};
        use crate::path::PathData;
        use crate::tolerance::Tolerance;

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
        ctx.validate_set(set).unwrap();
        let mut mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        let volume = mesh.volume();
        let before = mesh.quality();

        let opts = RefineOptions {
            target_edge_length: Some(1.0),
            min_angle: 0.0,
            max_radius_edge: 1000.0,
            max_insertions: 2000,
            planar_only: false,
            ..RefineOptions::default()
        };
        let stats = refine_mesh_with_context(&ctx, &mut mesh, &opts).unwrap();
        let after = mesh.quality();
        eprintln!(
            "curved extrusion stats: {stats:?}; max_edge {:.6} -> {:.6}; volume {:.9} -> {:.9}",
            before.max_edge_length,
            after.max_edge_length,
            volume,
            mesh.volume()
        );
        assert_eq!(stats.skipped_patches, 0);
        assert!(stats.inserted > 0, "expected curved-wall insertions");
        mesh.validate_closed().unwrap();
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        assert!(
            (mesh.volume() - volume).abs() / volume < 1e-3,
            "volume changed by more than 0.1%"
        );
        assert!(after.max_edge_length <= before.max_edge_length + 1e-12);
    }

    #[test]
    fn refines_an_engraved_glyph_wall() {
        use crate::brep::Context;
        use crate::compiler::build_cuboid;
        use crate::compiler::build_extrusion;
        use crate::linalg::Mat4;
        use crate::mesher::{MeshParams, mesh_solid_set};

        let mut ctx = Context::new(crate::tolerance::Tolerance::default());
        let font =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/DejaVuSans.ttf");
        let path = crate::font::glyph_path(&font, 'Q')
            .unwrap()
            .prepare_glyph(20.0, 0.15)
            .unwrap();
        let engraving =
            build_extrusion(&mut ctx, &path, 1.0, Mat4::translation(10.0, 10.0, 19.0)).unwrap();
        let block = build_cuboid(&mut ctx, 20.0, 20.0, 20.0, Mat4::identity()).unwrap();
        let (mut ctx, set) =
            crate::boolean::boolean(ctx, block, engraving, crate::boolean::BoolOp::Difference)
                .unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mut mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        let volume = mesh.volume();

        let seed = mesh
            .faces()
            .find(|(_, face)| {
                face.source
                    .map(|source| {
                        matches!(
                            ctx.surface(ctx.face(source).surface),
                            crate::geom::Surface::Extrusion(_)
                        )
                    })
                    .unwrap_or(false)
            })
            .map(|(face_id, _)| face_id)
            .expect("expected an extrusion wall face");

        let opts = RefineOptions {
            target_edge_length: Some(1.0),
            min_angle: 0.0,
            max_radius_edge: 1000.0,
            max_insertions: 300,
            planar_only: false,
            ..RefineOptions::default()
        };
        let stats = refine_face_with_context(&ctx, &mut mesh, seed, &opts).unwrap();
        eprintln!("engraved wall stats: {stats:?}");
        assert_eq!(stats.skipped_patches, 0);
        assert!(stats.inserted > 0, "expected wall insertions");
        mesh.validate_closed().unwrap();
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        assert!(
            (mesh.volume() - volume).abs() / volume < 1e-3,
            "volume changed by more than 0.1%"
        );
    }

    // ---- Delaunay refinement that splits b-rep edges ----------------------

    fn engraved_q_die() -> (Context, Mesh) {
        use crate::compiler::{build_cuboid, build_extrusion};
        use crate::linalg::Mat4;
        use crate::mesher::{MeshParams, mesh_solid_set};

        let mut ctx = Context::new(crate::tolerance::Tolerance::default());
        let font =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/DejaVuSans.ttf");
        let path = crate::font::glyph_path(&font, 'Q')
            .unwrap()
            .prepare_glyph(20.0, 0.15)
            .unwrap();
        let engraving =
            build_extrusion(&mut ctx, &path, 1.0, Mat4::translation(10.0, 10.0, 19.0)).unwrap();
        let block = build_cuboid(&mut ctx, 20.0, 20.0, 20.0, Mat4::identity()).unwrap();
        let (mut ctx, set) =
            crate::boolean::boolean(ctx, block, engraving, crate::boolean::BoolOp::Difference)
                .unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        (ctx, mesh)
    }

    fn quality_opts(min_angle: f64) -> RefineOptions {
        RefineOptions {
            min_angle,
            max_radius_edge: 1.0 / (2.0 * min_angle.sin()),
            max_insertions: 200_000,
            planar_only: false,
            split_brep_edges: true,
            ..RefineOptions::default()
        }
    }

    /// Every vertex of a mesh edge that lies on a b-rep edge is on that edge's
    /// curve: the splits put new vertices on the curve, not on the chord.
    fn assert_split_vertices_on_curves(ctx: &Context, mesh: &Mesh) {
        let scale = mesh.bbox().diagonal();
        for (edge, data) in mesh.edges() {
            let Some(src) = data.source else { continue };
            let curve = ctx.curve3(ctx.edge(src).curve);
            let (a, b) = mesh.edge_endpoints(edge).unwrap();
            for v in [a, b] {
                let p = mesh.vertex(v).position;
                let (_, dist) = curve.closest_point(p);
                assert!(
                    dist <= 1e-9 * scale,
                    "vertex {v:?} is {dist:e} off its b-rep curve"
                );
            }
        }
    }

    #[test]
    fn splitting_brep_edges_refines_an_engraved_die_to_pi_over_9() {
        let (ctx, mut mesh) = engraved_q_die();
        let volume = mesh.volume();
        let before = mesh.quality().min_angle_rad;
        let theta = std::f64::consts::PI / 9.0;
        let stats = refine_mesh_with_context(&ctx, &mut mesh, &quality_opts(theta)).unwrap();
        mesh.validate_closed().unwrap();
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        assert!(stats.boundary_splits > 0, "{stats:?}");
        assert_eq!(stats.remaining_bad, 0, "{stats:?}");
        let after = mesh.quality().min_angle_rad;
        // The Q has no input corner sharper than π/3, so nothing is exempt.
        assert_eq!(stats.exempt, 0, "{stats:?}");
        assert!(after >= theta, "min angle {before} -> {after}");
        assert!((mesh.volume() - volume).abs() / volume < 1e-4);
        assert_split_vertices_on_curves(&ctx, &mesh);
        assert!(mesh.corner_normals().iter().all(|n| n.is_some()));
    }

    #[test]
    fn splitting_brep_edges_is_deterministic_and_idempotent() {
        let theta = std::f64::consts::PI / 9.0;
        let (ctx, mut a) = engraved_q_die();
        let (_, mut b) = engraved_q_die();
        refine_mesh_with_context(&ctx, &mut a, &quality_opts(theta)).unwrap();
        refine_mesh_with_context(&ctx, &mut b, &quality_opts(theta)).unwrap();
        assert_eq!(a.to_indexed().triangles, b.to_indexed().triangles);
        let faces = a.face_count();
        let again = refine_mesh_with_context(&ctx, &mut a, &quality_opts(theta)).unwrap();
        assert_eq!(again.inserted + again.boundary_splits, 0, "{again:?}");
        assert_eq!(a.face_count(), faces);
    }

    #[test]
    fn splitting_brep_edges_needs_a_context() {
        let (_, mut mesh) = engraved_q_die();
        let err = refine_mesh(&mut mesh, &quality_opts(0.1)).unwrap_err();
        assert!(err.to_string().contains("context"), "{err}");
    }

    #[test]
    fn splitting_brep_edges_refines_cylinder_caps_and_keeps_the_side_watertight() {
        let (ctx, mut mesh) = refined_cylinder();
        let volume = mesh.volume();
        let theta = std::f64::consts::PI / 9.0;
        let stats = refine_mesh_with_context(&ctx, &mut mesh, &quality_opts(theta)).unwrap();
        mesh.validate_closed().unwrap();
        assert!(mesh.is_manifold());
        assert!((mesh.volume() - volume).abs() / volume < 1e-3);
        // Only the planar caps are refined (the lateral face is a quadric);
        // every cap triangle meets the bound.
        assert!(stats.inserted > 0, "{stats:?}");
        for (face, data) in mesh.faces() {
            let surface = ctx.surface(ctx.face(data.source.unwrap()).surface);
            if matches!(surface, crate::geom::Surface::Plane(_)) {
                let [a, b, c] = mesh.triangle_positions(face);
                assert!(triangle_quality(a, b, c).min_angle_rad >= theta);
            }
        }
        assert_split_vertices_on_curves(&ctx, &mesh);
        // Lateral vertices stay on the cylinder.
        for (_, v) in mesh.vertices() {
            let p = v.position;
            let r = (p.x * p.x + p.y * p.y).sqrt();
            if p.z > 1e-9 && p.z < 10.0 - 1e-9 {
                assert!((r - 3.0).abs() < 1e-9, "off the cylinder: {p:?}");
            }
        }
    }

    #[test]
    fn a_sharp_input_corner_is_exempt_and_refinement_terminates() {
        use crate::compiler::build_extrusion;
        use crate::linalg::Mat4;
        use crate::mesher::{MeshParams, mesh_solid_set};
        use crate::path::PathData;

        // A prism over a triangle with a 10-degree tip.
        let tip = 10f64.to_radians();
        let path = PathData::new()
            .start_contour(0.0, 0.0)
            .unwrap()
            .line_to(10.0, 0.0)
            .unwrap()
            .line_to(10.0 * tip.cos(), 10.0 * tip.sin())
            .unwrap()
            .close()
            .unwrap()
            .finish()
            .unwrap();
        let mut ctx = Context::new(crate::tolerance::Tolerance::default());
        let set = build_extrusion(&mut ctx, &path, 2.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        let mut mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        let volume = mesh.volume();
        let theta = std::f64::consts::PI / 9.0;
        let stats = refine_mesh_with_context(&ctx, &mut mesh, &quality_opts(theta)).unwrap();
        mesh.validate_closed().unwrap();
        assert!(mesh.is_manifold());
        assert!(stats.inserted + stats.boundary_splits < 20_000, "{stats:?}");
        assert_eq!(stats.remaining_bad, 0, "{stats:?}");
        assert!(stats.exempt > 0, "{stats:?}");
        assert!((mesh.volume() - volume).abs() / volume < 1e-9);
        // Away from the two 10-degree corners, every triangle meets the bound.
        let angles = input_angles(&mesh);
        let indexed = mesh.to_indexed();
        for (face, tri) in mesh.faces().zip(indexed.triangles.iter()) {
            let p = tri.map(|i| indexed.vertices[i as usize]);
            let q = triangle_quality(p[0], p[1], p[2]);
            if q.min_angle_rad >= theta {
                continue;
            }
            let source = face.1.source.unwrap();
            let sharp = face_half_edge_ids(&mesh, face.0).iter().any(|&h| {
                let v = mesh.half_edge(h).origin;
                angles.get(&(v, source)).is_some_and(|&a| a < theta)
            });
            assert!(sharp, "bad triangle away from a sharp corner: {p:?}");
        }
    }

    fn refined_cylinder() -> (Context, Mesh) {
        use crate::compiler::build_cylinder_exact;
        use crate::linalg::Mat4;
        use crate::mesher::{MeshParams, mesh_solid_set};

        let mut ctx = Context::new(crate::tolerance::Tolerance::default());
        let set = build_cylinder_exact(&mut ctx, 3.0, 10.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        (ctx, mesh)
    }

    #[test]
    fn refines_a_cylinder_and_keeps_radial_normals() {
        let (ctx, mut mesh) = refined_cylinder();
        let volume = mesh.volume();
        let opts = RefineOptions {
            target_edge_length: Some(1.0),
            min_angle: 0.0,
            max_radius_edge: 1000.0,
            max_insertions: 20,
            planar_only: false,
            ..RefineOptions::default()
        };
        let stats = refine_mesh_with_context(&ctx, &mut mesh, &opts).unwrap();
        eprintln!("cylinder refine stats: {stats:?}");
        assert_eq!(stats.skipped_patches, 0);
        assert!(stats.inserted > 0);
        mesh.validate_closed().unwrap();
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        assert!((mesh.volume() - volume).abs() / volume < 1e-3);

        let corners = mesh.corner_normals();
        assert!(corners.len() == mesh.face_count() * 3);
        assert!(corners.iter().all(Option::is_some));
        for (face_id, face) in mesh.faces() {
            let source = face.source.unwrap();
            if !matches!(
                ctx.surface(ctx.face(source).surface),
                crate::geom::Surface::Cylinder(_)
            ) {
                continue;
            }
            let normals = mesh.face_corner_normals(face_id).unwrap();
            let mut h = face.half_edge;
            for normal in normals {
                let normal = normal.unwrap();
                let p = mesh.vertex(mesh.half_edge(h).origin).position;
                assert!((normal.length() - 1.0).abs() < 1e-9);
                assert!(normal.z.abs() < 1e-9, "cylinder wall normal is not radial");
                let radial = Point3::new(p.x, p.y, 0.0).normalize().unwrap();
                assert!(normal.dot(radial) > 1.0 - 1e-9);
                h = mesh.half_edge(h).next;
            }
        }
    }

    #[test]
    fn refines_a_sphere_and_keeps_radial_normals_at_poles() {
        use crate::compiler::build_sphere_exact;
        use crate::linalg::Mat4;
        use crate::mesher::{MeshParams, mesh_solid_set};

        let mut ctx = Context::new(crate::tolerance::Tolerance::default());
        let set = build_sphere_exact(&mut ctx, 5.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let params = MeshParams::defaults_for(&ctx.solid_set_bbox(set));
        let mut mesh = mesh_solid_set(&ctx, set, &params).unwrap();
        let volume = mesh.volume();
        let target = mesh.quality().max_edge_length * 0.8;

        let opts = RefineOptions {
            target_edge_length: Some(target),
            min_angle: 0.0,
            max_radius_edge: 1000.0,
            max_insertions: 20,
            planar_only: false,
            ..RefineOptions::default()
        };
        let stats = refine_mesh_with_context(&ctx, &mut mesh, &opts).unwrap();
        eprintln!("sphere refine stats: {stats:?}");
        assert_eq!(stats.skipped_patches, 0);
        assert!(stats.inserted > 0);
        mesh.validate_closed().unwrap();
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        assert!((mesh.volume() - volume).abs() / volume < 1e-3);

        let corners = mesh.corner_normals();
        assert!(corners.iter().all(Option::is_some));
        for (face_id, _) in mesh.faces() {
            let normals = mesh.face_corner_normals(face_id).unwrap();
            let mut h = mesh.face(face_id).half_edge;
            for normal in normals {
                let normal = normal.unwrap();
                let p = mesh.vertex(mesh.half_edge(h).origin).position;
                assert!((normal.length() - 1.0).abs() < 1e-9);
                let radial = p.normalize().unwrap();
                assert!(normal.dot(radial) > 1.0 - 1e-9);
                h = mesh.half_edge(h).next;
            }
        }
    }

    #[test]
    fn refines_a_cone_and_preserves_apex_normals() {
        use crate::compiler::build_cone_exact;
        use crate::linalg::Mat4;
        use crate::mesher::{MeshParams, mesh_solid_set};

        let mut ctx = Context::new(crate::tolerance::Tolerance::default());
        let set = build_cone_exact(&mut ctx, 3.0, 5.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let params = MeshParams::defaults_for(&ctx.solid_set_bbox(set));
        let mut mesh = mesh_solid_set(&ctx, set, &params).unwrap();
        let volume = mesh.volume();
        let target = mesh.quality().max_edge_length * 0.8;
        let opts = RefineOptions {
            target_edge_length: Some(target),
            min_angle: 0.0,
            max_radius_edge: 1000.0,
            max_insertions: 20,
            planar_only: false,
            ..RefineOptions::default()
        };
        let stats = refine_mesh_with_context(&ctx, &mut mesh, &opts).unwrap();
        eprintln!("cone refine stats: {stats:?}");
        assert!(stats.inserted > 0);
        mesh.validate_closed().unwrap();
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        assert!((mesh.volume() - volume).abs() / volume < 1e-3);

        let apex = Point3::new(0.0, 0.0, 5.0);
        let mut apex_normals = Vec::new();
        for (_, face) in mesh.faces() {
            let mut h = face.half_edge;
            let mut positions = [Point3::ZERO; 3];
            let mut normals = [Point3::ZERO; 3];
            for k in 0..3 {
                let he = mesh.half_edge(h);
                positions[k] = mesh.vertex(he.origin).position;
                normals[k] = mesh
                    .half_edge(h)
                    .normal
                    .expect("cone corner normal missing");
                h = he.next;
            }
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
            let expected = (normals[b0] + normals[b1]).normalize().unwrap();
            assert!((normals[ai].length() - 1.0).abs() < 1e-9);
            assert!(normals[ai].distance(expected) < 1e-9);
            apex_normals.push(normals[ai]);
        }
        assert!(apex_normals.len() > 4);
    }

    #[test]
    fn refines_one_steinmetz_patch_and_keeps_normals() {
        use crate::boolean::{BoolOp, boolean};
        use crate::compiler::build_cylinder_exact;
        use crate::linalg::Mat4;
        use crate::mesher::{MeshParams, mesh_solid_set};

        let mut ctx = Context::new(crate::tolerance::Tolerance::default());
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
        let mut mesh = mesh_solid_set(&ctx, set, &params).unwrap();
        let volume = mesh.volume();

        let seed = mesh
            .faces()
            .find(|(_, face)| {
                face.source
                    .map(|source| {
                        matches!(
                            ctx.surface(ctx.face(source).surface),
                            crate::geom::Surface::Cylinder(_)
                        )
                    })
                    .unwrap_or(false)
            })
            .map(|(face_id, _)| face_id)
            .expect("expected a curved Steinmetz face");

        let opts = RefineOptions {
            target_edge_length: Some(0.05),
            min_angle: 0.0,
            max_radius_edge: 1000.0,
            max_insertions: 2,
            planar_only: false,
            ..RefineOptions::default()
        };
        let stats = refine_face_with_context(&ctx, &mut mesh, seed, &opts).unwrap();
        eprintln!("steinmetz patch stats: {stats:?}");
        assert!(stats.inserted > 0);
        mesh.validate_closed().unwrap();
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        assert!((mesh.volume() - volume).abs() / volume < 1e-3);
        let corners = mesh.corner_normals();
        assert!(corners.iter().all(Option::is_some));
        assert!(corners.iter().all(|normal| {
            normal
                .map(|n| (n.length() - 1.0).abs() < 1e-9)
                .unwrap_or(false)
        }));
    }

    #[test]
    fn context_legalization_refreshes_corner_normals() {
        use crate::compiler::build_cylinder_exact;
        use crate::linalg::Mat4;
        use crate::mesher::{MeshParams, mesh_solid_set};

        let mut ctx = Context::new(crate::tolerance::Tolerance::default());
        let set = build_cylinder_exact(&mut ctx, 3.0, 10.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let params = MeshParams::defaults_for(&ctx.solid_set_bbox(set));
        let mut mesh = mesh_solid_set(&ctx, set, &params).unwrap();
        let opts = LegalizeOptions {
            planar_only: false,
            ..LegalizeOptions::default()
        };
        let _stats = delaunayize_mesh_with_context(&ctx, &mut mesh, &opts).unwrap();
        mesh.validate_closed().unwrap();
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        assert!(mesh.corner_normals().iter().all(Option::is_some));
    }

    #[test]
    fn curved_legalization_flips_sphere_triangles() {
        use crate::compiler::build_sphere_exact;
        use crate::linalg::Mat4;
        use crate::mesher::{MeshParams, mesh_solid_set};

        let mut ctx = Context::new(crate::tolerance::Tolerance::default());
        let set = build_sphere_exact(&mut ctx, 5.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let params = MeshParams::defaults_for(&ctx.solid_set_bbox(set));
        let mut mesh = mesh_solid_set(&ctx, set, &params).unwrap();
        let opts = LegalizeOptions {
            planar_only: false,
            ..LegalizeOptions::default()
        };
        let stats = delaunayize_mesh_with_context(&ctx, &mut mesh, &opts).unwrap();
        assert!(stats.flips > 0, "expected curved flips: {stats:?}");
        assert_eq!(stats.rejected, 0, "unexpected flip rejection: {stats:?}");
        assert!(
            stats.illegal_remaining < 200,
            "too many unresolved curved edges: {stats:?}"
        );
        mesh.validate_closed().unwrap();
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        assert!(mesh.corner_normals().iter().all(Option::is_some));
    }

    #[test]
    fn refine_preserves_a_closed_planar_solid() {
        use crate::brep::Context;
        use crate::compiler::build_extrusion;
        use crate::linalg::Mat4;
        use crate::mesher::{MeshParams, mesh_solid_set};
        use crate::path::PathData;
        use crate::tolerance::Tolerance;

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
        ctx.validate_set(set).unwrap();
        let mut mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        let volume = mesh.volume();

        let opts = RefineOptions {
            target_edge_length: Some(3.0),
            max_insertions: 25,
            ..RefineOptions::default()
        };
        let stats = refine_mesh(&mut mesh, &opts).unwrap();
        eprintln!("refine annulus stats: {stats:?}");
        mesh.validate_closed().unwrap();
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        assert!((mesh.volume() - volume).abs() < 1e-9);
    }

    #[test]
    fn legalize_preserves_a_closed_planar_solid() {
        use crate::brep::Context;
        use crate::compiler::build_extrusion;
        use crate::linalg::Mat4;
        use crate::mesher::{MeshParams, mesh_solid_set};
        use crate::path::PathData;
        use crate::tolerance::Tolerance;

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
        ctx.validate_set(set).unwrap();
        let mut mesh = mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap();
        let volume = mesh.volume();

        let stats = delaunayize_mesh(&mut mesh, &LegalizeOptions::default()).unwrap();
        assert_eq!(stats.skipped_patches, 0);
        mesh.validate_closed().unwrap();
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        assert!((mesh.volume() - volume).abs() < 1e-9);
    }

    fn benchmark_mesh_from_context(ctx: &mut Context, set: crate::brep::SolidSetId) -> Mesh {
        use crate::mesher::{MeshParams, mesh_solid_set};

        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let params = MeshParams::defaults_for(&ctx.solid_set_bbox(set));
        mesh_solid_set(ctx, set, &params).unwrap()
    }

    fn benchmark_die_mesh() -> Mesh {
        use crate::boolean::{BoolOp, boolean};
        use crate::compiler::{build_cuboid, build_extrusion};
        use crate::linalg::Mat4;
        use crate::tolerance::Tolerance;

        let font =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/DejaVuSans.ttf");
        let path = crate::font::glyph_path(&font, 'Q')
            .unwrap()
            .prepare_glyph(20.0, 0.15)
            .unwrap();
        let mut ctx = Context::new(Tolerance::default());
        let engraving =
            build_extrusion(&mut ctx, &path, 1.0, Mat4::translation(10.0, 10.0, 19.0)).unwrap();
        let block = build_cuboid(&mut ctx, 20.0, 20.0, 20.0, Mat4::identity()).unwrap();
        let (mut ctx, set) = boolean(ctx, block, engraving, BoolOp::Difference).unwrap();
        benchmark_mesh_from_context(&mut ctx, set)
    }

    fn benchmark_sphere_mesh() -> Mesh {
        use crate::compiler::build_sphere_exact;
        use crate::linalg::Mat4;
        use crate::tolerance::Tolerance;

        let mut ctx = Context::new(Tolerance::default());
        let set = build_sphere_exact(&mut ctx, 5.0, Mat4::identity()).unwrap();
        benchmark_mesh_from_context(&mut ctx, set)
    }

    fn benchmark_steinmetz_mesh() -> Mesh {
        use crate::boolean::{BoolOp, boolean};
        use crate::compiler::build_cylinder_exact;
        use crate::linalg::Mat4;
        use crate::tolerance::Tolerance;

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
        benchmark_mesh_from_context(&mut ctx, set)
    }

    fn benchmark_planar_grid(cells: usize) -> Mesh {
        let mut positions = Vec::with_capacity((cells + 1) * (cells + 1));
        for j in 0..=cells {
            for i in 0..=cells {
                let x = i as f64 / cells as f64;
                let y = j as f64 / cells as f64;
                positions.push(Point3::new(x, y, 0.0));
            }
        }
        let mut triangles = Vec::with_capacity(cells * cells * 2);
        let row = (cells + 1) as u32;
        for j in 0..cells as u32 {
            for i in 0..cells as u32 {
                let a = j * row + i;
                let b = a + 1;
                let d = a + row;
                let c = d + 1;
                triangles.push([a, b, c]);
                triangles.push([a, c, d]);
            }
        }
        let mut mesh = Mesh::from_indexed(&positions, &triangles).unwrap();
        for (face, tri) in triangles.iter().enumerate() {
            let uvs = tri.map(|v| {
                let p = positions[v as usize];
                Some(Point2::new(p.x, p.y))
            });
            mesh.set_face_uvs(MeshFaceId(face), uvs).unwrap();
        }
        mesh
    }

    #[test]
    #[ignore = "timing benchmark; run with --ignored --nocapture"]
    fn legalize_timing_benchmark() {
        use std::time::Instant;

        let cases = [
            ("die-Q", benchmark_die_mesh(), LegalizeOptions::default()),
            (
                "sphere-r5",
                benchmark_sphere_mesh(),
                LegalizeOptions {
                    planar_only: false,
                    ..LegalizeOptions::default()
                },
            ),
            (
                "steinmetz-bicylinder",
                benchmark_steinmetz_mesh(),
                LegalizeOptions {
                    planar_only: false,
                    ..LegalizeOptions::default()
                },
            ),
            (
                "planar-grid-40",
                benchmark_planar_grid(40),
                LegalizeOptions::default(),
            ),
        ];

        for (name, mut mesh, opts) in cases {
            let patch: Vec<MeshFaceId> = mesh.faces().map(|(face, _)| face).collect();
            let patch_set: HashSet<MeshFaceId> = patch.iter().copied().collect();
            let candidates = candidate_edges(&mesh, &patch, &patch_set).len();
            let vertices = mesh.vertex_count();
            let half_edges = mesh.half_edge_count();
            let edges = mesh.edge_count();
            let faces = mesh.face_count();
            let started = Instant::now();
            let stats = delaunayize_mesh(&mut mesh, &opts).unwrap();
            let elapsed = started.elapsed();
            eprintln!(
                "{name}: V={vertices} H={half_edges} E={edges} F={faces} candidates={candidates} flips={} rejected={} illegal_remaining={} skipped={} time_ms={:.3}",
                stats.flips,
                stats.rejected,
                stats.illegal_remaining,
                stats.skipped_patches,
                elapsed.as_secs_f64() * 1000.0,
            );
        }
    }
}
