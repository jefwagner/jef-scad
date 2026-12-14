//! Mesh refinement stages.
//!
//! R1 implements the topology-only legalization stage: flip interior edges
//! until each planar source patch is surface-Delaunay. No vertices are added
//! here; size-field grading and circumcenter insertion belong to the later
//! refinement stage.

use std::collections::{HashSet, VecDeque};

use crate::brep::Context;
use crate::error::Result;
use crate::linalg::{Point2, Point3};
use crate::mesh::{Mesh, MeshEdgeId, MeshFaceId};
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
}

impl RefineStats {
    fn add(&mut self, other: Self) {
        self.inserted += other.inserted;
        self.boundary_splits += other.boundary_splits;
        self.flipped += other.flipped;
        self.rejected += other.rejected;
        self.remaining_bad += other.remaining_bad;
        self.skipped_patches += other.skipped_patches;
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
pub(crate) fn delaunayize_face_uv(
    mesh: &mut Mesh,
    face: MeshFaceId,
    opts: &LegalizeOptions,
) -> Result<LegalizeStats> {
    let patch = collect_patch(mesh, face);
    legalize_patch_with_chart(mesh, &patch, opts, DelaunayChart::Uv)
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
    legalize_patch_with_chart(mesh, patch, opts, DelaunayChart::Surface3D)
}

fn legalize_patch_with_chart(
    mesh: &mut Mesh,
    patch: &[MeshFaceId],
    opts: &LegalizeOptions,
    chart: DelaunayChart,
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
        let stats =
            delaunayize_face_uv(&mut mesh, MeshFaceId(0), &LegalizeOptions::default()).unwrap();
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
        delaunayize_face_uv(&mut mesh, MeshFaceId(0), &opts).unwrap();
        let stats = delaunayize_face_uv(&mut mesh, MeshFaceId(0), &opts).unwrap();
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
