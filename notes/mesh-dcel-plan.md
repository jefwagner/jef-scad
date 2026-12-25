# Internal half-edge mesh + b-rep edge classification

Status: finished (Phases 0–5 complete; Phase 6 deferred)  
Branch: `mesh-dcel`  
Related: `spec/meshing-export.md`, `spec/architecture.md`,
`notes/design-decisions.md`, `notes/handoff-run7.md`, `notes/run-status.md`

## Goal

Make the internal Rust mesh a real half-edge DCEL. The indexed triangle list is
only an output/view representation, never the persistent mesh.

Also add `EdgeClass` to b-rep edges so feature classification is explicit and
does not depend on a mesh dihedral threshold.

## Non-negotiable decisions

- `Mesh` is a half-edge mesh internally.
- No persistent `Vec<[u32; 3]>` lives inside `Mesh`.
- `IndexedMesh` / triangle soup exists only at export, Python accessor, viewer
  payload, and reader boundaries.
- Mesh refinement is first-class; the data structure must make split/flip
  operations local and safe.
- Feature classification is not dihedral-only. Dihedral thresholding is a
  fallback for meshes without b-rep provenance.
- A b-rep `Edge` carries an `EdgeClass` (`Feature` or `Smooth`).
- Smooth seams and tangent continuations are `Smooth`; real creases are
  `Feature`, regardless of whether the crease angle is small.
- `MeshEdge.feature` inherits from the source b-rep edge.
- `MeshEdge.locked` is separate from `feature`; it is the “cannot flip”
  constraint and is a superset of feature edges, boundaries, non-manifold
  edges, and face/UV constraints.

## Why not dihedral-only

A 20-gon prism has adjacent side-face normals differing by 18°. A 30° feature
threshold would classify those hard edges as smooth. A 10° threshold would make
a coarsely meshed cylinder look like it has hard side edges. Mesh resolution and
model continuity are different things.

The b-rep already knows the difference:

- 20-gon side edge: distinct planar faces, tangent discontinuity → `Feature`.
- cylinder half-face seam: same surface, tangent continuation → `Smooth`.
- cap rim: plane vs cylinder → `Feature`.
- tangent fillet: normals agree within tangency tolerance → `Smooth`.
- coplanar split between two faces: `Smooth` by default, unless explicitly
  marked later.

Classification should use exact surface continuity at the b-rep edge, with a
tight geometric tangency tolerance, not a display threshold.

## Current state

- `src/mesher.rs` currently returns a triangle-soup `Mesh` with
  `vertices`, `triangles`, optional `normals`, and optional `uvs`.
- `is_watertight` / `is_manifold` rebuild edge incidence from the triangle list.
- `MeshBuilder` has no edge table; `used_diagonals` is a workaround for
  avoiding reused interior diagonals across faces.
- `src/export.rs` writes and reads `Mesh` directly.
- `src/py.rs` exposes `vertices`, `triangles`, and normals from the stored mesh.
- `python/jefscad/viewers.py` derives rendering from `vertices`/`triangles` and
  currently strokes every triangle edge.
- `spec/meshing-export.md` describes an internal `MeshDcel`, but the code does
  not implement one yet.
- `goal.md` was stale and has been removed.

## Proposed b-rep model

```rust
pub enum EdgeClass {
    Feature, // hard crease / tangent discontinuity
    Smooth,  // same surface or tangent continuation, including seams
}

pub struct Edge {
    pub curve: Curve3Id,
    pub v0: VertexId,
    pub v1: VertexId,
    pub t0: f64,
    pub t1: f64,
    pub class: EdgeClass,
}
```

Rules:

- Primitive builders set `EdgeClass` explicitly.
- Splitting an edge inherits the parent class.
- Boolean-created edges are classified from adjacent surfaces with a tight
  tangency tolerance; do not use mesh facet normals.
- Reused/coincident edges keep their existing class.
- `Context::validate` may later assert class consistency where it can be
  checked cheaply, but `EdgeClass` is authoritative model data.

Likely constructor change:

```rust
ctx.add_edge(curve, v0, v1, t0, t1, class)
```

All call sites in `compiler.rs`, `boolean.rs`, and tests need updating. Add small
helpers only if they make the primitive builders clearer.

## Proposed mesh DCEL

New module: `src/mesh.rs`.

```rust
pub struct Mesh {
    vertices: Vec<MeshVertex>,
    half_edges: Vec<HalfEdge>,
    edges: Vec<MeshEdge>,
    faces: Vec<MeshFace>,
}

pub struct MeshVertex {
    pub position: Point3,
    pub outgoing: Option<HalfEdgeId>,
    pub source: Option<BrepVertexId>,
}

pub struct HalfEdge {
    pub origin: MeshVertexId,
    pub twin: Option<HalfEdgeId>, // None only on an open boundary
    pub next: HalfEdgeId,
    pub prev: HalfEdgeId,
    pub face: Option<MeshFaceId>, // None for a boundary half-edge
    pub edge: MeshEdgeId,
    pub uv: Option<Point2>,       // uv of origin in this face
    pub normal: Option<Point3>,   // optional face-corner normal
}

pub struct MeshEdge {
    pub half_edge: HalfEdgeId,    // canonical representative
    pub feature: bool,            // inherited from BrepEdge.class
    pub locked: bool,             // cannot flip
    pub source: Option<BrepEdgeId>,
}

pub struct MeshFace {
    pub half_edge: HalfEdgeId,
    pub source: Option<BrepFaceId>,
    pub normal: Option<Point3>,
}
```

Key choices:

- Store `prev`, not just `next`; split/flip operations need it.
- UV is per half-edge, not per vertex. Shared seam vertices can have different
  UVs on their incident faces.
- `twin: Option<_>` supports imported/open meshes. Solid meshing should still
  require a closed manifold.
- Provenance is optional and diagnostic; feature classification comes from
  `EdgeClass`, not from `BrepEdgeId` lookup at render time.

## Output-only indexed mesh

```rust
pub struct IndexedMesh {
    pub vertices: Vec<Point3>,
    pub triangles: Vec<[u32; 3]>,
    pub normals: Option<Vec<Point3>>,
    pub uvs: Option<Vec<[f64; 2]>>,
}

impl Mesh {
    pub fn to_indexed(&self) -> IndexedMesh;
    pub fn from_indexed(vertices: &[Point3], triangles: &[[u32; 3]]) -> Result<Self>;
}
```

- `export_stl` / `export_obj` call `to_indexed()`.
- Python `Mesh.vertices` / `Mesh.triangles` getters call `to_indexed()`.
- `MeshViewer` payload uses `to_indexed()`.
- `read_stl` / `read_obj` parse a temporary triangle soup and immediately build
  a DCEL.
- Local ear-clipping/standard-patch/ruled-strip code may still produce temporary
  triangle lists; the persistent mesh is never a triangle list. If desired,
  convert those algorithms to emit directly through `add_triangle`.

## Builder and invariants

`MeshBuilder` should own an edge map:

```rust
struct MeshBuilder {
    mesh: Mesh,
    edge_map: HashMap<(MeshVertexId, MeshVertexId), HalfEdgeId>,
}
```

`add_triangle(corners, source_face, source_edge_classes)` should:

1. Create three half-edges in CCW order.
2. Link `next` / `prev`.
3. Look up reverse directed edges in `edge_map`.
4. Link twins and reuse `MeshEdge` where present.
5. Create a new `MeshEdge` and insert the directed edge otherwise.
6. Reject a third incident triangle on the same undirected edge as
   non-manifold.
7. Reject same-direction duplicate half-edges as an orientation error.

This replaces `used_diagonals` and gives watertightness by construction.

DCEL invariants:

- every face cycle has exactly three half-edges;
- `next.prev == self`;
- `twin.twin == self`;
- twin half-edges share an edge and run in opposite directions;
- every edge has one or two half-edges;
- closed meshes have exactly two per edge;
- no degenerate or zero-area faces;
- no dangling vertices;
- optional source/provenance consistency.

Keep `is_watertight()` as an independent oracle that calls `to_indexed()` and
rebuilds incidence from the triangle list, so it can catch a DCEL bug rather
than trusting the DCEL.

## Core operations

```rust
fn split_face(&mut self, face: MeshFaceId, position: Point3, uv: Option<Point2>)
    -> Result<MeshVertexId>;

fn split_edge(&mut self, edge: MeshEdgeId, position: Point3,
              uv: [Option<Point2>; 2]) -> Result<MeshVertexId>;

fn flip_edge(&mut self, edge: MeshEdgeId) -> Result<()>;

fn recompute_features_from_dihedral(&mut self, angle_rad: f64);
```

Rules:

- `split_face` replaces the current centroid 1-to-3 refinement.
- `split_edge` splits both incident triangles so the mesh stays closed.
- New sub-edges of a `Feature` edge inherit `feature` and `locked`.
- `flip_edge` rejects `locked` edges, checks uv-space convexity of the quad,
  checks that the new diagonal does not already exist, and updates `edge_map`.
- `recompute_features_from_dihedral` is for imported/unstructured meshes only;
  authored meshes inherit `EdgeClass`.

## Work breakdown

### Phase 0 — setup

- [x] Create `mesh-dcel` branch.
- [x] Remove stale `goal.md`.
- [x] Write this plan note.

### Phase 1 — b-rep `EdgeClass`

- [x] Add `EdgeClass` enum and `Edge.class` field.
- [x] Update `Context::add_edge` and all call sites.
- [x] Set classes explicitly in primitive builders.
- [x] Implement boolean-edge classification from exact surface continuity.
- [x] Inherit class when splitting edges; preserve class on reuse.
- [x] Add unit tests for 20-gon, cylinder, sphere, cone, and boolean cuts.

### Phase 2 — DCEL core

- [x] Add `src/mesh.rs` with `Mesh`, `MeshVertex`, `HalfEdge`, `MeshEdge`,
  `MeshFace`, and typed IDs.
- [x] Implement `from_indexed`, `to_indexed`, `validate`, `volume`,
  `signed_volume`, `bbox`, `is_watertight`, `is_manifold`.
- [x] Implement feature-edge query from `MeshEdge.feature`.
- [x] Add DCEL unit tests for cube, open mesh, non-manifold rejection, and
  indexed round-trip.

### Phase 3 — mesher builder

- [x] Replace `MeshBuilder`'s triangle vector with the DCEL builder.
- [x] Add `add_triangle` with edge-map linking.
- [ ] Remove `used_diagonals`.
- [x] Make ear clipping, standard patches, and ruled strips emit through the
  builder.
- [x] Set `MeshEdge.feature` from source b-rep `EdgeClass`; interior edges are
  not features.

`used_diagonals` remains for now: removing it made the truncated Steinmetz
mesh produce a cross-face interior diagonal with more than two incident faces.
It is still a triangulation-selection guard, not the DCEL edge table. Revisit
when refinement can reserve/reject cross-face interior diagonals explicitly.

### Phase 4 — output/consumers

- [x] Switch `export_stl` / `export_obj` to `to_indexed()`.
- [x] Switch Python `Mesh` getters to `to_indexed()`.
- [x] Switch `MeshViewer` payload to `to_indexed()` via the Python getters.
- [x] Switch `read_stl` / `read_obj` to build a DCEL.
- [x] Update Rust tests that currently inspect `m.triangles` / `m.vertices`.
- [x] Keep the full existing `cargo test` suite green.
- [x] Keep the `pytest` suite green after the extension rebuild.

### Phase 5 — refinement

- [x] Implement `split_face`; replace `refine_curved_interior`.
- [x] Implement `split_edge` and tests.
- [x] Implement `flip_edge` with `locked`/convexity/duplicate-edge checks.
- [x] Add feature-preservation tests across split and flip.
- [x] Decide whether per-face refinement locks all face-boundary edges for now;
  revisit smooth-seam flips only in a global remeshing mode.

Current policy: per-face refinement splits interior faces only; `flip_edge`
rejects any edge with b-rep source provenance, plus locked/feature edges. A
future global remeshing mode can relax the smooth-seam case deliberately.

### Phase 6 — viewer (deferred)

Moved to a separate `viewer-webgl` track. The new plan covers WebGL-primary
rendering with a canvas fallback, msgpack payloads with compact JSON fallback,
and DCEL feature edges. The items below are retained as input to that plan.

- [ ] Draw only feature edges when the mesh has provenance.
- [ ] For imported meshes, fall back to a configurable dihedral threshold.
- [ ] Add `feature_angle` as a radian-valued viewer parameter.
- [ ] Keep the wireframe toggle; default should show feature edges, not all
  triangulation diagonals.

## Test targets

- **20-gon extrusion:** all 20 vertical side edges are `Feature` despite 18°
  normals; cap rims are `Feature`; coplanar face diagonals are not.
- **Cylinder:** cap rims are `Feature`; the two lateral seams are `Smooth`.
- **Sphere:** equator/pole seams are `Smooth`; no feature edges on a closed
  smooth sphere.
- **Cone:** base rim `Feature`; lateral seam `Smooth`; apex has no feature edge.
- **Cube:** 12 feature edges, not the 6 triangulation diagonals.
- **Glyph die:** glyph outline and pocket rim are feature edges; flat-face
  diagonals are not.
- **Boolean cut:** sharp intersection edges `Feature`; tangent/coincident
  continuations `Smooth`.
- **DCEL:** cube has 8 vertices, 12 faces, 18 edges; watertight, manifold,
  volume preserved.
- **Refinement:** split/flip preserve watertightness, manifoldness, volume
  tolerance, and feature classification.
- **Viewer:** cube payload has 12 feature edges; 20-gon side edges visible;
  cylinder seam not visible; sphere feature list empty.

## Open questions

- Should `EdgeClass` ever be `Unknown` for imported/procedural edges, or should
  every b-rep edge be classified at construction?
- What exact tangency tolerance distinguishes `Feature` from `Smooth`? It should
  be a geometric continuity tolerance, not the viewer threshold.
- Do we need explicit feature overrides for coplanar authored faces, or is
  `Smooth` the right default?
- Should open imported meshes be accepted by `read_stl` / `read_obj`, or should
  those require a closed manifold? If accepted, `twin: Option` and boundary
  half-edges are required.
- Do we want per-vertex output normals/UVs later, or only per-half-edge internal
  data with output-time averaging?

## Progress log

- Phase 0 complete: branch created, stale `goal.md` removed, plan captured.
- Phase 1 complete: `EdgeClass` added to b-rep edges; primitive builders set
  classes explicitly; booleans classify new cut edges from exact surface
  normals; split edges inherit class; tests cover 20-gon, cylinder, cone,
  sphere, smooth profile seams, and a plane/cylinder boolean cut. Synthetic
  coplanar patch pieces default to `Smooth`; existing outer feature edges keep
  their original class.
- Phase 2 complete: added `src/mesh.rs` with the internal half-edge DCEL,
  output-only `IndexedMesh`, structural validation, independent
  watertight/manifold oracles, volume/bbox, and feature-edge queries. The old
  mesher still returns the legacy triangle-soup `Mesh`; switching consumers is
  Phase 3/4.
- Phase 3 complete except `used_diagonals`: `MeshBuilder` now emits triangles
  into the DCEL, links edges through the builder edge map, records source-face
  provenance, and inherits feature/locked state from b-rep `EdgeClass`.
  `mesh_solid_set_dcel` was the new internal-DCEL path; the legacy triangle-soup
  wrapper was removed in Phase 4. Removing `used_diagonals` was attempted and
  reverted after the truncated Steinmetz case produced a non-manifold cross-face
  diagonal.
- Phase 4 complete: `mesh::Mesh` is now the return type of `mesh_solid_set`.
  Export, Python `Mesh` accessors, and viewer payloads use `to_indexed()`;
  `read_stl` / `read_obj` build a DCEL immediately. The legacy `mesher::Mesh`
  triangle-soup type has been removed.
- Phase 5 complete: `split_face`, `split_edge`, and `flip_edge` are implemented
  on the DCEL. Trimmed curved faces now refine by DCEL face splits. Split
  sub-edges inherit feature/locked/source; new interior diagonals are
  unfeatured. Flips reject locked/feature/b-rep-boundary edges, require uv-space
  convexity, and reject an already-existing replacement diagonal.
- Phase 6 deferred: viewer work moved to a separate `viewer-webgl` track. The
  new plan will cover WebGL-primary rendering, canvas fallback, msgpack payloads
  with compact JSON fallback, and DCEL feature edges.

## Risks

- This touches b-rep constructors, booleans, meshing, export, Python, viewers,
  and tests. Keep each phase independently green.
- Feature classification must not regress to mesh dihedral for authored models.
- The DCEL builder must reject non-manifold/duplicate directed edges early;
  otherwise invalid meshes become hard to debug.
- Per-half-edge UV is necessary for curved-face refinement; per-vertex UV is not
  sufficient at seams.
