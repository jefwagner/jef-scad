# Mesh refinement: size field + surface Delaunay quality

Status: draft — basics captured, detail TBD  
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

### 3. Surface Delaunay refinement (per face)

Per face, starting from the existing boundary-constrained triangulation:

1. Compute each triangle's circumcenter **in 3D** and its
   circumradius-to-shortest-edge ratio.
2. Mark a triangle "bad" if its ratio exceeds the quality bound or its
   circumradius/target edge length is too large for the local size field.
3. Insert the circumcenter as a new mesh vertex:
   - For a planar or developable/ruled patch, work in the local 3D plane.
   - For a general curved patch, build a local tangent-plane chart at the
     circumcenter, perform the planar insertion there, then project the new
     point back onto the surface (`eval` / closest-point) and re-evaluate its
     normal.
4. Re-triangulate the cavity around the inserted point and restore the Delaunay
   criterion with edge flips. Reject flips across locked/feature edges.
5. Boundary encroachment: if the circumcenter would encroach a locked boundary
   segment, do not split that segment. Reject the insertion, or refine the
   boundary only when the caller explicitly allows it.
6. Iterate until no bad triangles remain or a hard insertion/depth limit is hit.
   Return `Degenerate` if quality cannot be met under the constraints.

Open detail: the exact Chew/Ruppert boundary rules in 3D, and whether the local
tangent chart is enough on strongly curved faces or whether a closest-point
projection loop is needed for robustness.

### 4. API shape (tentative)

```rust
pub struct RefineOptions {
    pub target_edge_length: Option<f64>,
    pub size_field: Option<Box<dyn SizeField>>,
    pub min_angle_deg: f64,      // e.g. 25
    pub max_radius_edge: f64,    // e.g. 2.0
    pub max_insertions: usize,
    pub allow_boundary_split: bool,
}

pub struct RefineStats {
    pub inserted: usize,
    pub flipped: usize,
    pub rejected: usize,
    pub remaining_bad: usize,
}

pub fn refine_mesh(mesh: &mut Mesh, opts: &RefineOptions) -> Result<RefineStats>;
```

Face-local entry point later for solver adapters:

```rust
pub fn refine_face(
    mesh: &mut Mesh,
    face: MeshFaceId,
    opts: &RefineOptions,
) -> Result<RefineStats>;
```

Python surface: start with simple parameters (`target_size`, region/face
selection, quality bound). A true per-point Python callback is optional and
should be added only if the sampled size-field path is insufficient.

### 5. Solver adapter contract

A FEM/BEM solver should be able to:

1. receive the current triangles/elements with stable IDs;
2. return a per-element error estimate plus a tolerance;
3. let the adapter convert that to a size field (e.g.
   `h_new = h_old * (tol / error)^(1/p)`, clamped);
4. call the same `refine_mesh`/`refine_face` path.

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

## Phases

- **R0** — quality metrics + baseline snapshot (die, Steinmetz, sphere).
- **R1** — size-field plumbing and uniform-`h` insertion on planar faces.
- **R2** — Chew-style Delaunay refinement on planar faces: flips, circumcenters,
  boundary rejection, stats.
- **R3** — ruled/extrusion faces: 3D local charts, project new points.
- **R4** — curved faces (cylinder/cone/sphere): tangent chart + projection,
  corner-normal evaluation after refinement.
- **R5** — Python API, viewer payload integration, acceptance tests.
- **R6** — FEM/BEM adapter prototype: error estimate → size field → refine.

## Open questions

- Locked b-rep boundary vs. quality: when may a smooth seam be split?
- How to handle trimmed/non-convex faces whose local Delaunay cavity crosses a
  hole or the boundary.
- Exact 3D Delaunay predicate on curved patches: tangent-chart approximation vs.
  intrinsic metric.
- Whether `Mesh` needs a persistent refinement provenance (source edge/face per
  new vertex/edge) for solver-element ID mapping.
- Anisotropic sizing and boundary-layer refinement later.
