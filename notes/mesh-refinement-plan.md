# Mesh refinement: size field + surface Delaunay quality

Status: R0–R6 complete; R7 (dice quality: Ruppert refinement that splits b-rep
edges, 2026-12-14) complete
Related: `spec/meshing-export.md` §4, `notes/mesh-dcel-plan.md`,
`notes/mesh-triangulation-slivers.md`, `notes/viewer-plan.md`

## Goal

Produce quality triangle meshes on the full 3D b-rep surface, not just in each
face's `uv` parameter domain. Refinement is driven by a **size field** so the
same machinery can later be called by a FEM/BEM solver that returns a local error
estimate.

The intended algorithm family is Chew/Ruppert-style Delaunay refinement
("Chew's second"): insert circumcenters of bad triangles, enforce a
radius-edge/quality bound, and handle boundary encroachment. The Delaunay
predicates and circumcenters are evaluated on the **3D surface**, using `uv`
only as the surface parameterization, never as the quality space.

The work is split into two explicit stages: a topology-only
**legalization** stage (flips only) that reaches a surface-Delaunay
triangulation, followed by a **grading/insertion** stage that adds vertices
according to the size field.

## Non-goals for the first pass

- Anisotropic size tensors (start isotropic scalar `h`).
- Global remeshing across sharp feature edges.
- Tet/hex meshing.
- Actual solver coupling; only the interface shape is designed now.
- Coarsening (refinement only, until a later track).

## Design sketch

### 1. Size field

Start with an isotropic target edge length:

```rust
pub trait SizeField {
    fn target_edge_length(&self, p: Point3) -> f64;
}
```

First implementation: a constant `h`, or a small sampled field interpolated over
the mesh. Later: per-face or per-element target sizes, then a metric tensor.

Source of the field:

- `MeshParams` deflection (uniform baseline);
- explicit user request (`refine(...)` with `target_size`/region);
- a solver adapter that maps element error estimates to desired edge length.

The kernel should not contain solver-specific marking logic. Marking (Dörfler,
fixed fraction, etc.) belongs to the adapter; the kernel consumes the resulting
size field.

### 2. Constraints

- Boundary vertices/edges of each b-rep face are already sampled once and shared
  with adjacent faces (`spec/meshing-export.md` §3). They stay locked by default.
- Feature and source b-rep edges keep their `feature`/`locked`/`source` flags.
- Interior cap diagonals are free to flip/split.
- Refinement must preserve watertightness, manifoldness, orientation, and the
  no-zero-area invariant.

### 3. Predicate seam

All topological/geometric **decisions** must call the `src/predicates.rs`
interface and consume a `Sign`. Callers must never read a determinant magnitude
or substitute an ad-hoc comparison. Quality metrics (lengths, angles, radii,
areas) may use ordinary floating point, but the yes/no decisions that drive
flips, insertions, convexity, and orientation go through the predicate seam.

Start with the existing naive `orient2d`/`orient3d` and add at least
`incircle2d(a, b, c, d) -> Sign` for the local chart. Local charts turn surface
triangles into 2D coordinates; the refinement code then expresses every decision
through this interface. A later switch to Shewchuk-style adaptive exact
predicates must be a drop-in replacement with no algorithm changes. Keep
naive-vs-exact comparison tests ready for that switch.

### 4. Two-stage operation

Keep the two mutating stages separate in both the implementation and the public
API. `refine_*` runs legalization first by default.

#### 4.1 Stage 1 — surface-Delaunay legalization (flips only)

Goal: turn the existing boundary-constrained triangulation into a
"surface-Delaunay" triangulation without changing the vertex set.

- Work per source face; locked b-rep boundary/feature edges remain constraints.
- Consider only interior edges whose incident quad is flippable.
- No size field, no grading, no new vertices.
- Idempotent: legalizing an already-legal face is a no-op.
- Independently useful for the deferred planar cap-sliver cleanup.

"Delaunay" is deliberately in quotes on curved patches. The conceptual
definition is Chew/restricted-Delaunay-like: a triangle is acceptable when its
3D circumsphere center, projected onto the surface, defines an empty surface
ball. Two practical tests are available, equivalent in the plane:

- **Triangle-level:** compute the triangle's 3D circumcenter in its supporting
  plane, project that point to the surface (`project_uv` / closest point), build
  a tangent basis there from the surface normal, and test the opposite vertex
  against the circumcircle in that chart.
- **Edge-level:** build one tangent chart at the edge midpoint projected to the
  surface, map the two incident triangles into it, check quad convexity, and
  compare the opposite-angle sum / Delaunay diagonal. This is symmetric for the
  two incident triangles and is the preferred first implementation for flips.

Use the triangle-level projected-circumcenter test for insertion decisions in
stage 2. Planar and ruled/extrusion patches are exact under a local chart;
curved patches are approximate and should improve as edges shorten.

All sign decisions in both stages go through `crate::predicates`: for example,
the edge-level test uses `orient2d` for convexity and `incircle2d` for the
diagonal choice. No refinement code compares determinant values directly.

Stage 1 should not need edge splits for our meshes: the constrained b-rep
boundary/feature edges already exist, so interior flips are enough to reach the
constrained Delaunay triangulation. Splits belong to stage 2, boundary
encroachment, or a future from-scratch/global remesh where constrained edges must
first be recovered.

#### 4.2 Stage 2 — grading and insertion

Starting from the legalized mesh, per face:

1. Compute each triangle's 3D circumcenter and its
   circumradius-to-shortest-edge ratio.
2. Mark a triangle "bad" if its ratio exceeds the quality bound or its
   circumradius/target edge length is too large for the local size field.
3. Insert the circumcenter as a new mesh vertex:
   - For a planar or developable/ruled patch, work in the local 3D plane.
   - For a general curved patch, build a local tangent-plane chart at the
     projected circumcenter, perform the planar insertion there, then project
     the new point back onto the surface (`eval` / closest-point) and
     re-evaluate its normal.
4. Re-triangulate the cavity around the inserted point and restore the Delaunay
   criterion locally with edge flips. Reject flips across locked/feature edges.
5. Boundary encroachment: if the circumcenter would encroach a locked boundary
   segment, do not split that segment. Reject the insertion, or refine the
   boundary only when the caller explicitly allows it.
6. Iterate until no bad triangles remain or a hard insertion/depth limit is hit.
   Return `Degenerate` if quality cannot be met under the constraints.

The end state must satisfy both surface-Delaunay and the size/quality target, not
just one of them.

### 5. API shape (tentative)

Stage entry points are explicit:

```rust
pub struct LegalizeOptions {
    pub max_passes: usize,
    pub max_flips: usize,
    pub planar_only: bool,       // R1 safety gate; false for curved-face work
}

pub struct LegalizeStats {
    pub flips: usize,
    pub rejected: usize,
    pub illegal_remaining: usize,
    pub skipped_patches: usize,
}

pub fn delaunayize_mesh(
    mesh: &mut Mesh,
    opts: &LegalizeOptions,
) -> Result<LegalizeStats>;

pub fn delaunayize_face(
    mesh: &mut Mesh,
    face: MeshFaceId,
    opts: &LegalizeOptions,
) -> Result<LegalizeStats>;
```

`delaunayize_*` changes topology only: no size field, no grading, no new
vertices. It is idempotent and safe to call on an already-legal mesh. A caller
that only wants quality improvement without adding vertices calls this directly
(e.g. the planar cap-sliver cleanup). Implementation lives in `src/refine.rs`;
R1 legalizes connected planar patches, separated by locked/feature/source
edges. Non-planar patches are skipped while `planar_only` is true.

```rust
pub struct RefineOptions {
    pub target_edge_length: Option<f64>,
    pub size_field: Option<Box<dyn SizeField>>,
    pub min_angle: f64,          // radians, e.g. 5π/36 (25°)
    pub max_radius_edge: f64,    // e.g. 2.0
    pub max_insertions: usize,
    pub allow_boundary_split: bool,
    pub legalize_first: bool,    // default true
}

pub struct RefineStats {
    pub legalize: Option<LegalizeStats>,
    pub inserted: usize,
    pub boundary_splits: usize,
    pub flipped: usize,
    pub rejected: usize,
    pub remaining_bad: usize,
    pub skipped_patches: usize,
}

pub fn refine_mesh(mesh: &mut Mesh, opts: &RefineOptions) -> Result<RefineStats>;

pub fn refine_face(
    mesh: &mut Mesh,
    face: MeshFaceId,
    opts: &RefineOptions,
) -> Result<RefineStats>;

// Surface-aware variants for non-planar b-rep patches. New points are
// projected back onto the source surface and carry its exact surface uv.
pub fn refine_face_with_context(
    ctx: &Context,
    mesh: &mut Mesh,
    face: MeshFaceId,
    opts: &RefineOptions,
) -> Result<RefineStats>;

pub fn refine_mesh_with_context(
    ctx: &Context,
    mesh: &mut Mesh,
    opts: &RefineOptions,
) -> Result<RefineStats>;
```

`refine_*` runs `delaunayize_*` first unless `legalize_first == false`, then
grades and inserts. `refine_face` is the workhorse (one source face, local
charts, locked boundary); `refine_mesh` loops faces, applies the size field, and
aggregates stats. The no-context variants are planar-only; non-planar patches
require a context for surface projection.

Python surface (implemented R5):

```python
mesh.quality(sharp_corner=None) -> dict  # triangle_count, angles (radians), aspect, edges, area
mesh.legalize(max_passes=64, max_flips=1_000_000, planar_only=True) -> dict
mesh.refine(target_size=None, min_angle=5*pi/36, max_radius_edge=2.0,
            max_insertions=100_000, allow_boundary_split=False,
            legalize_first=True, planar_only=True,
            legalize_curved=False, split_brep_edges=False) -> dict
```

Refinement mutates the `Mesh` in place. Meshes produced from a `Node` retain the
b-rep context needed for surface-aware refinement; imported STL/OBJ meshes can
use the planar path but reject non-planar refinement. A true per-point Python
size callback is optional and should be added only if the constant/sampled
size-field path is insufficient.

### 6. Solver adapter contract

A FEM/BEM solver should be able to:

1. receive the current triangles/elements as `MeshFaceId`s;
2. return `ElementError { element, error }` values plus a tolerance;
3. let `ErrorAdapter` convert them to a `SampledSizeField`
   (`h_new = h_old * (tol / error)^(1/p)`, clamped, with optional Dörfler
   marking);
4. call `refine_from_errors`, which feeds the same `refine_mesh` /
   `refine_face` path.

This keeps error estimation, marking, and solver state out of the kernel while
making one refinement engine serve display meshing and analysis meshing.


## Invariants and acceptance

- Watertight, manifold, correctly oriented after every refinement step.
- Locked boundary/feature edges unchanged (unless explicitly allowed).
- No zero-area or inverted triangles.
- Deterministic output for the same input, options, and size field.
- Quality metric reported before/after: min angle, radius-edge ratio, aspect
  ratio, max edge length vs. local target.
- Refining an already-adequate mesh is a no-op.
- The engraved-die walls and the Steinmetz mesh remain valid and improve in
  triangle quality without changing feature edges.

## R0 baseline (default MeshParams)

Captured by `quality::tests::baseline_quality_snapshot`; run it with
`cargo test baseline_quality_snapshot -- --nocapture`.

| Mesh | Tris | Min angle° | Max R/edge | Max aspect | Min edge | Max edge | Total area |
|---|---:|---:|---:|---:|---:|---:|---:|
| die-Q | 288 | 0.087 | 328.047 | 827.720 | 0.263009 | 28.284271 | 2480.312931 |
| Steinmetz bicylinder (r=1) | 60,264 | 0.025 | 1135.661 | 4106.984 | 0.000052 | 2.000000 | 119.514914 |
| sphere (r=5) | 3,968 | 5.565 | 5.156 | 10.866 | 0.048095 | 0.693086 | 313.528841 |

Notes:

- The die-Q max aspect (~827) matches the earlier planar-sliver observation.
- Sphere area is close to analytic `4*pi*25 = 314.159` (about 0.2% low).
- Steinmetz volume/topology are correct (`16/3`, watertight, manifold), but its
  total area is about **7.5x** the analytic bicylinder area (~16). Per-source
  face areas are each ~14.94 across 8 faces, so this is a real folded/sliver-area
  meshing anomaly on the trimmed curved faces, not a metric bug. Investigate in
  R3/R4; do not treat the baseline area as ground truth.
- The predicate conformance harness in `src/predicates.rs` uses exact integer
  determinant references for the current naive `orient2d`/`orient3d`; the same
  cases will exercise the exact predicates later.

## R2 progress (complete)

The planar insertion path is implemented in `src/refine.rs`:

- `SizeField` + `ConstantSizeField`, `RefineOptions`, `RefineStats`.
- Bad-triangle marking by `min_angle` (radians; `min_angle_deg` until
  2026-12-14), `max_radius_edge`, and target edge
  length.
- Projected circumcenter insertion by splitting the containing triangle, then
  re-legalizing the patch. This uses a one-triangle cavity split rather than
  full Bowyer-Watson; the following legalization restores the Delaunay state.
- Diametral-circle boundary encroachment detection. Unlocked boundary edges can
  be split when `allow_boundary_split` is set; locked/feature/source edges are
  rejected and counted.
- `legalize_first` on `refine_face` / `refine_mesh`, with aggregated stats.
- Non-insertable circumcenters (outside the planar patch) are rejected and
  counted.

Validation:

- Open equilateral patch with target `h=0.35`: 4 interior insertions, 9 boundary
  splits, 13 re-legalization flips, 0 remaining bad, max edge 0.2887.
- Locked-boundary variant: no splits/insertions, rejections reported, geometry
  unchanged.
- Annulus: locked b-rep boundary edges are longer than the requested target, so
  it reports 32 rejected / 0 inserted while preserving topology, watertightness,
  and volume. That is expected until a mode allows source-boundary resampling.

## R3 progress (complete)

Ruled/extrusion patches now use the surface-aware path:

- `refine_face_with_context` / `refine_mesh_with_context` accept `&Context`.
- `planar_only` may be disabled for b-rep meshes with a context.
- The circumcenter is projected through `Surface::project_uv` and re-evaluated
  with `Surface::eval`; the new vertex carries the exact surface uv.
- Boundary samples remain locked: b-rep source edges are never split here.
- The existing 3D triangle-plane chart drives legalization and insertion on ruled
  patches.

Validation:

- Curved-profile extrusion: 63 insertions and a 14.142 -> 12.083 max-edge
  reduction; watertight/manifold, volume shift <0.1%.
- Engraved `Q` glyph wall patch, target 1.0: legalization flips the wall and
  inserts 4 interior points; watertight/manifold, volume shift <0.1%.
- Corner normals are not re-evaluated after non-planar refinement yet; that is
  R4 work. Newly split faces therefore temporarily lack populated corner normals.

## R4 progress (complete)

Curved faces now use the surface-aware path:

- Insertion containment uses a per-triangle tangent chart; the projected
  circumcenter is projected to the surface with `Surface::project_uv` and
  re-evaluated with `Surface::eval`.
- `compute_face_corner_normals` was factored out of the mesher so refined faces
  can re-evaluate per-corner normals from their source surface. This preserves
  sphere-pole radial normals and the cone-apex "between the base normals" rule.
- `legalize_curved` is opt-in and defaults to false. Full flips-only legalization
  of curved patches remains approximate and expensive; R4 uses projection,
  insertion, and normal refresh without forcing curved legalization.

Validation:

- Cylinder r=3 h=10: 40 insertions; watertight/manifold; lateral corner normals
  stay radial and unit.
- Sphere r=5: 80 insertions; watertight/manifold; all corner normals unit and
  radial, including pole vertices.
- Cone r=3 h=5: refinement inserts at least one point; apex corner normals are
  unit and equal to the mean of the two base normals.
- Steinmetz bicylinder, one curved patch: 2 insertions; watertight/manifold;
  all corner normals populated and unit.

## R5 progress (complete)

- `Mesh.quality()` exposes triangle count, min/max angles, radius-edge ratio,
  aspect ratio, min/max edge lengths, and total area.
- `Mesh.legalize()` exposes the flips-only stage and returns a stats dict.
- `Mesh.refine(...)` exposes size/quality refinement and returns a stats dict,
  including nested legalization stats.
- `PyMesh` retains its source `Context` when created from a `Node`; imported
  STL/OBJ meshes have no context and reject surface-aware refinement.
- The existing viewer payload already carries per-corner normals; the refined
  mesh payload is covered by `tests/test_refine.py`.
- Acceptance tests cover quality metrics, legalize stats, sphere refinement
  with target size, corner-normal payload length, invalid target size, and the
  imported-mesh context error.

## R6 progress (complete)

`src/refine.rs` remains the geometry engine; the adapter lives in
`src/solver.rs`:

- `solver::ElementError` / `ErrorAdapter` / `SampledSizeField`.
- `ErrorAdapter::size_field(mesh, errors)` computes `h` targets from error
  estimates, applies a Dörfler-style marking fraction, and clamps to
  `[min_size, max_size]`.
- `refine_from_errors(ctx, mesh, errors, adapter, opts)` builds the field and
  runs the existing surface-aware refinement path.
- The nearest-sample field is deliberately a prototype; interpolation can
  replace it without changing the contract.

R6 validation:

- Synthetic planar patch: high-error elements get smaller target sizes; a
  low-error element keeps its current edge length.
- Synthetic refinement loop: marked elements are refined (`inserted > 0`) and
  the mesh remains structurally valid.
- Element-ID check: old `MeshFaceId`s remain valid handles after refinement, but
  an old ID may now represent one child of a split element. The solver must
  rebuild its element table after each refinement pass. Persistent
  parent/child provenance is still future work.

Follow-on integration:

- `Node.mesh(delaunay=False)` now exposes flips-only constrained
  surface-Delaunay legalization for the generated mesh. It uses
  `planar_only = false`, keeps b-rep boundary/feature edges locked, changes only
  edge connectivity, and refreshes corner normals through the source context.
## R7 — dice quality (2026-12-14, run `agent/2026-12-14-print-ready-dice`)

**What the dice showed.** R2–R4 had never been tried on a die. On the 28 dice of
the probe (`notes/dice-2026-12-print-ready.md`, first table) it inserted nothing
at a bound of π/180 rad and left 184–2882 bad triangles at π/9: every bad
triangle's circumcenter encroaches a b-rep edge (glyph outline, wall rim, face
edge), and those are locked. At π/9 two dice ended with a degenerate triangle.
The per-patch design (§4.2 step 5, "reject the insertion") cannot reach any
quality bound on engraved faces.

**What changed.**

- Units (decision 3): `min_angle_deg` → `min_angle` (radians), and
  `Mesh.quality()` reports `min_angle` / `max_angle` in radians. The metric was
  always radians in Rust; only the Python surface converted.
- `RefineOptions::split_brep_edges` (`Mesh.refine(split_brep_edges=True)`):
  whole-mesh Ruppert refinement (`QualityRefiner` in `src/refine.rs`, spec
  `meshing-export.md` §4.4). Segments are mesh edges on b-rep edges. Encroached
  segments, and segments that block the walk to a circumcenter or that it
  encroaches, are split with `Mesh::split_edge`, which splits both incident
  faces' triangles and shares the vertex, placed on the b-rep curve. This
  answers the first open question below for this mode: a shared b-rep edge may
  be split when both faces are split together. Concentric-shell splits at acute
  input corners; triangles inside the shell of a corner narrower than π/3, or
  whose smallest angle is a whole input corner, are exempt (stat `exempt`).
- Refinement is on planes and extrusions only. On a cylinder, walking to a
  sliver's far circumcenter through tangent charts cascaded into 1e-6
  triangles; quadrics and tori are left as meshed.
- Point location is a walk across unconstrained edges in each triangle's
  tangent chart. On a curved wall two neighbours' charts can disagree about the
  side of their shared edge; a point within 2% of the edge's length is taken
  as on it. A walk in the face's uv chart was tried and dropped: it made the
  refinement cascade (the Q die, the small d100s).
- `Mesh.quality(sharp_corner=θ)` gives the target's measure: the smallest
  angle away from input corners sharper than θ.
- `jefscad.dice.print_mesh` is the dice workflow's opt-in; `mesh()` is unchanged.

**Result.** All 28 dice and the 4 real d4s reach the floor π/180; all but the
two small-text d100s reach π/9 (they stop at 0.034 and 0.198 rad: a few
circumcenters on curved glyph walls cannot be located). Refinement takes
0.01–0.1 s per die and roughly doubles the triangle count.

**Open.** Point location on curved walls (the two d100s); refinement on
quadrics and tori; the per-patch refiner's degenerate triangles at π/9 (R3/R4,
not used by the dice).

## Implementation phases

Checkbox the tasks; tick a phase when all its sub-items are done.

- [x] **R0 — quality metrics and baseline**
  - [x] Add mesh quality metrics: min angle, radius-edge ratio, aspect ratio,
        min/max edge length, and area (`src/quality.rs`).
  - [x] Capture baseline metrics for the engraved die, Steinmetz, and sphere
        (table above; known Steinmetz area anomaly recorded).
  - [x] Add a predicate conformance test harness (naive now, exact later) in
        `src/predicates.rs`.

- [x] **R1 — predicates and flips-only legalization (planar)**
  - [x] Extend `src/predicates.rs` with `incircle2d`, returning `Sign`, plus an
        exact-integer conformance test.
  - [x] Build a local 3D chart (triangle plane) and 2D coordinates for the
        quad; no uv-space Delaunay decision.
  - [x] Implement `delaunayize_face`: Delaunay test via `incircle2d`,
        locked-edge rejection, planar-only gate, and max-pass/flip limits.
  - [x] Implement `delaunayize_mesh` as the connected-patch loop plus stats.
  - [x] Tests: non-Delaunay diagonal flips, constrained diagonal preserved,
        non-convex quad rejected, idempotence, non-planar skip, and a closed
        planar solid with a hole preserved.
  - [x] Every legalization decision uses `incircle2d`; `flip_edge` uses
        `orient2d` for convexity. No raw determinant comparisons.

- [x] **R2 — size field and insertion refinement (planar)**
  - [x] Add `SizeField` plumbing and constant-`h` options.
  - [x] Mark bad triangles by quality bound and local target size.
  - [x] Insert projected circumcenters by splitting the containing triangle and
        re-legalizing. Full Bowyer-Watson is not used; the one-triangle cavity
        plus legalization is the chosen path.
  - [x] Re-legalize locally after each insertion using the predicate seam.
  - [x] Detect diametral-circle encroachment; reject locked/feature/source
        boundaries and split unlocked boundaries when `allow_boundary_split` is
        set.
  - [x] Wire `legalize_first` into `refine_face` / `refine_mesh` and aggregate
        stats.
  - [x] Tests: uniform-`h` grading on an open planar patch, no-op on an adequate
        mesh, locked-boundary rejection, and watertightness/volume preservation
        on a closed planar solid. Annulus remains target-limited by its locked
        b-rep boundary edges.

- [x] **R3 — ruled/extrusion faces**
  - [x] Use the 3D local chart on extrusion/ruled patches, with a context-aware
        non-planar path (`planar_only = false`).
  - [x] Project inserted points back through `Surface::project_uv` /
        `Surface::eval`; keep boundary samples locked.
  - [x] Tests on a curved-profile extrusion and the engraved glyph wall.

- [x] **R4 — curved faces**
  - [x] Per-triangle tangent chart and surface projection for cylinder, cone,
        and sphere; `legalize_curved` is an opt-in gate for curved flips.
  - [x] Re-evaluate corner normals after refinement via
        `compute_face_corner_normals`, including sphere poles and the cone-apex
        rule.
  - [x] Tests: cylinder/sphere/cone refinement, Steinmetz single-patch
        refinement, radial/pole/apex normals, and topology/volume preservation.

- [x] **R5 — Python API and viewer**
  - [x] Expose legalize-only and refine entry points in Python.
  - [x] Include refined mesh payload with corner normals.
  - [x] Add acceptance tests for target size and quality metrics.

- [x] **R6 — FEM/BEM adapter prototype**
  - [x] Define `ElementError` / `ErrorAdapter` / `SampledSizeField` and the
        `refine_from_errors` contract.
  - [x] Prototype a synthetic error loop on a planar patch; marked elements
        refine and the mesh remains valid.
  - [x] Check element IDs: old IDs stay valid but may become child elements;
        solver tables must be rebuilt after refinement. Parent/child provenance
        remains future work.

## Open questions

- Locked b-rep boundary vs. quality: when may a smooth seam be split?
- How to handle trimmed/non-convex faces whose local Delaunay cavity crosses a
  hole or the boundary.
- Exact 3D Delaunay predicate on curved patches: edge-midpoint quad test vs.
  projected-circumcenter incircle test, and whether either can oscillate.
- When stage 1 might need edge splits: not for our already-constrained meshes,
  but possibly for from-scratch remeshing or a mode that unlocks smooth seams.
- Whether `Mesh` needs a persistent refinement provenance (source edge/face per
  new vertex/edge) for solver-element ID mapping.
- Anisotropic sizing and boundary-layer refinement later.
