# Wall shading and planar triangulation slivers

> **Superseded in part, 2026-12-13:** cap slivers remain (min angle
> 0.000–0.021° on every die). See `notes/state-2026-12.md`, item 2.

Status: complete — per-face-vertex normals and planar cap-sliver cleanup are
implemented and validated
Reported: during WebGL viewer acceptance (V2)  
Related: `notes/viewer-plan.md`, `notes/mesh-refinement-plan.md`,
`spec/meshing-export.md` §4.1 and §5, `notes/mesh-dcel-plan.md` Phase 5

## Symptom

In the engraved `Q` die pocket, the **ruled/extruded walls** shade
non-uniformly: visible bands/facets along a wall that should look smooth. The
original report focused on long thin triangles in the full-triangle debug
wireframe, but that is not the same defect. The cap slivers below are real, but
they are not the cause of the wall banding.

## Corrected cause: per-face normals, not per-face-vertex normals

The mesher and viewer currently use **one normal per triangle**:

- `Mesh::face_normals()` computes a geometric facet normal from the triangle
  winding (`src/mesh.rs`).
- `src/py.rs` ships that as `face_normals` (three floats per triangle).
- `python/jefscad/viewers.py` uses it as a single flat normal for the whole
  triangle.

On a ruled/extruded wall the profile is sampled into a strip of quads; each quad
is split into two triangles whose facet normals differ as the profile curves.
The result is per-triangle flat shading, which reads as non-uniform shading along
the wall.

The fix is **per-face-vertex (per-corner) normals**, not one shared normal per
geometric vertex and not a normal averaged across all incident faces.

Precision:

- A geometric mesh vertex is shared by its incident faces (b-rep bookkeeping
  still uses one vertex ID for watertightness).
- A shading normal belongs to a **face corner**: one triangle's use of that
  vertex.
- A shared vertex has an independent normal slot for each incident face. The
  values may differ, but they are not required to: at the Steinmetz solid's
  top/bottom vertex the four faces may all evaluate to the same up/down normal,
  and that is valid. The requirement is independence, not distinctness.
- Within one smooth face, adjacent corners may evaluate to the same normal; at a
  sharp feature edge they usually differ. Curved surfaces meeting at a shared
  vertex do not have to agree there.
- The DCEL already has the right slot: `HalfEdge.normal: Option<Point3>` is one
  per face corner. It is currently never populated. `MeshFace.normal` is also
  unused, and `IndexedMesh.normals` is always `None`.

The normal for each corner should come from the generating surface, not from the
triangle:

- evaluate the surface normal at the corner's `(u,v)`;
- apply `FaceSense::AntiAligned` by negating it;
- for planar faces, all corners use the face's outward normal;
- never average across a sharp b-rep edge.

This is a display/OBJ concern. STL stays facet-normal (`spec/meshing-export.md`
§5). Refinement will change the triangle layout but should not change the rule:
new corners get their normal from the surface evaluation at their own `(u,v)`.

### Degenerate corner normals: cone apex

A cone apex is a legitimate mesh vertex where the surface normal is ill-defined.
`Surface::normal` returns `None` there because `du` vanishes at `v = 0`, and the
cone mesh is a fan of triangles from the apex to the base ring.

Requirement: **do not fall back to the triangle's facet normal at the cone
apex.** That makes each fan triangle use a different apex normal and renders as
a star/faceted spike. Instead:

- For each apex-to-base triangle, define the apex corner normal as the
  normalized sum of that triangle's two base corner normals, i.e. the limiting
  direction *between* the two base normals.
- Keep this value per face corner. Do not average normals across all triangles
  meeting at the apex; the fan is intentionally allowed to have different apex
  normals per triangle.
- If the two base normals are unavailable or cancel, fall back to the triangle
  facet normal.

This is the same general idea as the sphere-pole radial fallback already in
`compute_corner_normals`, but cones need the adjacent base normals because the
limiting normal depends on the angular sector. Sphere poles already use the
radial normal.

## Idea 1 work tracking

- [x] **N1 — mesher corner normals.** Populate `HalfEdge.normal` for every face
  corner during/after meshing, using the source b-rep surface and each corner's
  `uv`, flipped by face sense. Generated interior vertices without `uv` are
  projected with `Surface::project_uv`; sphere poles fall back to the radial
  normal. Implemented in `compute_corner_normals` (`src/mesher.rs`); `Mesh` now
  has `set_face_corner_normals`, `face_corner_normals`, and `corner_normals`.
  Tests: cube per-face normals, cylinder varying lateral normals, sphere pole
  normals.
- [x] **N2 — indexed output.** `IndexedMesh` now has
  `corner_normals: Option<Vec<Point3>>` (three per triangle in triangle order),
  populated by `to_indexed()` only when every DCEL corner has a normal. The
  existing shared-vertex `normals` field is unchanged for OBJ/import use.
  Tests check DCEL/indexed agreement and that imported meshes return `None`.
- [x] **N3 — viewer payload.** Payload version bumped to 2; `src/py.rs` now
  ships flat `corner_normals` (9 floats per triangle) plus a Python
  `Mesh.corner_normals` getter. `sceneFromPayload` validates the count, and
  `triangleData` uses per-corner normals in the WebGL path, falling back to
  `face_normals` when absent or malformed. The canvas fallback keeps its flat
  per-triangle shading. Tests updated for version 2, corner-normal count, unit
  length, JSON fallback, and `node --check`. Manual visual check still pending
  (N5).
- [x] **N4 — tests.**
  - Corner-normal count = `3 * triangle_count`, all unit length.
  - Cube: each corner normal equals its face's outward normal; a shared cube
    corner carries three distinct normals (no averaging).
  - Cylinder lateral face: normals vary smoothly around the circumference.
  - Sphere: pole corners are populated and radial.
  - Steinmetz: all corners populated and unit length, and at least one shared
    vertex keeps different normals for different faces. The test deliberately
    does **not** require the top/bottom normals to differ — coincident normals
    at a shared vertex are valid; the property under test is independent
    per-face storage. Covered in `src/boolean.rs`.
    (While adding this test, Steinmetz was also found to contain near-collinear
    cap/sliver triangles; facet normals there are unreliable, so the test does
    not compare corner normals to facet normals.)
  - Payload tests and `node --check` for the viewer module.
- [x] **N5 — visual acceptance.** Engraved-`Q` walls show no flat-shading bands;
  Steinmetz curved faces look smooth while feature edges stay sharp; wireframe
  modes unchanged. Validated with the combined
  `examples/jefscad-examples.py` notebook (including the cone case).
- [x] **N6 — cone-apex corner normals.** Implemented in
  `compute_corner_normals`: when exactly one corner of a cone triangle lies at
  the apex, its normal is the normalized sum of the two base corner normals;
  the generic facet-normal fallback is no longer used there. Test checks
  finite/unit apex normals, exact agreement with the mean of the two base
  normals, and variation around the fan. Cone meshing itself was already
  present.

## Original separate issue: long planar cap triangles (now resolved)

The rest of this note preserves the original planar-cap observation so it is not
lost. It is collateral to the shading defect, not its cause. The planar
cap-sliver cleanup has since been completed; this section is historical.

### Original symptom

In the engraved `Q` die pocket, long thin triangles are visible in the
full-triangle debug wireframe. Around the `O` part of the `Q`, a triangle
connects the top of the outer vertical edge near 12 o'clock to the lower part of
the `Q` near 1–2 o'clock.

### Evidence

Analyzed mesh: `cuboid(20,20,20) - extrude(Q glyph, depth=1)` with the glyph
centered on the top face, using `target_size=20`, `margin=0.15`.

Mesh statistics:

- 146 vertices
- 288 triangles
- 154 feature edges
- watertight and manifold
- volume checks pass

Triangle-quality scan:

- 20 triangles have aspect ratio > 20.
- All 20 are horizontal planar triangles at `z=19` (pocket floor) or `z=20`
  (die top face).
- All have normal `(0, 0, 1)`.
- None are on the vertical pocket walls.

Examples:

| face | aspect | z | vertices |
|---:|---:|---|---|
| 84 | 827.7 | 19 | (6.06,15.35), (9.19,15.63), (10.01,15.71) |
| 83 | 189.6 | 19 | (6.06,15.35), (10.01,15.71), (13.15,16.07) |
| 14 | 108.0 | 20 | (0,0), (10.27,4.85), (10.01,4.84) |
| 13 | 81.8 | 20 | (0,0), (10.67,4.88), (10.27,4.85) |
| 22 | 60.8 | 20 | (0,20), (4.95,8.43), (4.67,9.6) |

The long diagonals are not feature edges; they are interior cap-triangulation
edges. Feature-only wireframe hides them. Full debug wireframe exposes them.

Screenshots from the manual viewer check are committed alongside this note as
evidence for the cleanup pass:

![Die mesh with cap triangulation slivers](die-mesh.png)

![Steinmetz mesh for comparison](steinmetz-mesh.png)

### Original root cause

The planar path in `src/mesher.rs` uses:

1. bridge each hole to the outer loop by choosing visible outer vertices;
2. ear-clip the resulting simple polygon in uv.

For the die top face, the outer loop is the square and the hole is the glyph.
Bridging to a cube corner produces very long triangles spanning the face. For the
pocket floor, ear clipping around the `Q` contour and its counter produces long
slivers along contour sections and around the bridge.

Topology, watertightness, and volume are still correct; this is a mesh-quality
and debug-visualization issue, not a b-rep or WebGL correctness issue.

### Proposed fix (deferred)

Add a planar triangulation quality pass after the initial ear-clipped mesh:

- Work per planar/source face using the half-edge DCEL.
- Consider interior, non-locked edges only.
- Use per-half-edge uv coordinates.
- Flip an edge when the Delaunay/min-angle criterion improves and the resulting
  quad is convex in uv.
- Never flip feature, locked, or b-rep boundary edges.
- Preserve watertightness, manifoldness, volume, and feature classification.
- Add an acceptance test on the `Q` die: no cap triangle above a chosen aspect
  ratio (or a maximum-angle threshold), while existing topology/volume checks
  remain green.

`Mesh::flip_edge()` is the intended primitive. It currently rejects b-rep
boundary edges and requires uv-space convexity, so the quality pass should
operate on interior cap diagonals only.

This overlapped with the refinement track (`notes/mesh-refinement-plan.md`) and
was subsequently resolved by the landed planar triangulation cleanup.

## Resolution

Idea 1 (N1–N6) is complete, and the planar cap-sliver cleanup has also landed.
This note is complete and is retained for its design history; future mesh
quality work is tracked in `notes/remaining-work.md`.
