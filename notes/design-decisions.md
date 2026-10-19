# Design decisions made during the run

- **`Extrusion.profile` stores the profile `Curve2` inline** rather than a
  `Curve2Id`. This keeps `geom` independent of the b-rep arenas; the compiler
  still registers pcurves separately when needed. `geometry.md` names a
  `Curve2Id`, but the observable behaviour is identical.
- **Bottom caps use a mirrored plane basis** (`u, -v`) with `FaceSense::Aligned`
  so that authored CCW contours remain CCW in the surface's natural uv frame,
  as invariant 6 requires. This makes the bottom pcurve a mirror of the profile.
- **Arc profile segments in extrusions are `Unsupported` in Tier 1.** Mirroring
  an arc reparameterizes it (`t -> -t`), which `Curve2::Arc` cannot express
  while preserving the edge's t-domain. Tier 1 (dice) needs only lines and
  quadratics; an arc-capable mirrored curve is deferred.
- **Ruled lateral faces are triangulated as a strip** between paired bottom/top
  edge samples. Generic ear clipping connects mismatched profile parameters and
  cuts through the ruled surface, producing percent-level volume errors.
- **Transform of a Boolean/Select node is `Unsupported` before M2.** Tier 1
  acceptance only transforms primitives (translate/rotate the cuboid, translate
  the glyph extrusion), and applying an affine map to a finished b-rep needs the
  surface-substitution rules from `geometry.md` §5.
- **STL/OBJ readers weld identical vertex coordinates** on import. Export is
  indexed from shared samples; the formats are not, so welding is needed for
  the round-trip watertightness oracle.
- **Cavity faces reverse both sense and loop order.** For difference, B faces
  kept inside A get `FaceSense::AntiAligned` *and* their loops are traversed in
  reverse, so shared edges pair with the opposite orientation. The validator
  therefore checks winding against the outward normal (Aligned: outer CCW;
  AntiAligned: outer CW) rather than against the raw surface frame. This is the
  geometrically consistent reading of `boolean-ops.md` §8.3.
- **Boolean validation is per solid set.** A working context keeps the operand
  sets; `validate_set` checks only entities reachable from the result set.
- **Planar ruled surfaces participate in plane SSI.** Cuboid side faces are
  `Surface::Extrusion` of a line profile; `planar_surface` treats them as planes
  for the intersection line, while pcurves/domain tests use the surface's
  natural `(s,t)` coordinates (unclamped line projection so off-segment points
  are outside the face).
- **Union/intersection with coplanar faces is deferred.** Overlapping boxes that
  share a face plane need the Phase 4.5 coincidence rules; M2 tests only
  difference (and disjoint union/intersection).
- **Spec inconsistency (box placement).** `acceptance.md` says
  `cuboid(5,5,10).translate(0,0,5)` spans z=0..10 and removes 125, but that box
  is 10 deep inside the cube (250). The tests use `translate(0,0,10)` (box spans
  z=5..15, sunk 5), matching the stated oracle 7875 and `boolean-ops.md`'s
  "centered on the top face".
- **Plane–extrusion SSI reparameterizes the clipped profile segment.** The
  intersection curve is an affine image of the profile; after clipping we take
  the sub-curve on [0,1] (de Casteljau) so the edge curve and both pcurves share
  one t-domain. Ruled pcurves are built from the sub-curve's control points,
  which an affine height map carries directly (no chord sampling).
- **Ruled strip triangulation only for Aligned faces.** For reversed
  (AntiAligned) ruled faces the strip pairing traverses edges opposite to the
  stored loop, so the mesher falls back to uv ear clipping there; this keeps
  cap/wall orientation consistent.
- **Flush coincidence is difference-only.** Union/intersection with coincident
  faces still returns `Unsupported`; the Tier 1 flush case (aligned difference)
  and the anti-aligned touch rule are handled. A-cells whose sample lies inside
  the coincident B face are dropped by the shared-patch rule, not by PIS
  (which would report OnBoundary).
- **Viewer payloads are plain Python dicts.** `Path2D.to_payload()` exposes
  segment types and control points so the JS renderer can emit analytic SVG
  (`A`/`Q`/`C` commands). Mesh payloads use the existing `Mesh` getters; no
  numpy. This keeps anywidget serialization portable and offline.
- **The 2D-canvas MeshViewer uses painter sorting, not a z-buffer.** Adequate
  for inspection and avoids WebGL/three.js; the manual checklist is the only
  visual acceptance.
- **M5.c blocked: partial coincident patches + boundary-terminating SSI.** Union
  and intersection of two cubes offset along one axis are not implemented. The
  operands share four face planes over only part of their area, so the shared
  patch must be trimmed: one side keeps the whole planar face, the other keeps
  only its non-overlapping part. Trimming requires cuts whose endpoints land on
  the face rim (and, for difference, cuts along lines where the partner's
  neighbouring faces meet the plane — SSI segments that lie on a face boundary,
  which the current clipper and arrangement do not consume). Attempts that add
  those chords and split rim edges reduced to a single candidate cell or left
  orphan/duplicated edges; `mesher`'s watertight check then rejected the result.
  Both acceptance tests are committed as `xfail(strict=True)` in
  `tests/test_tier2.py` and the two inline Rust tests remain `#[ignore]`d with
  the same rationale. Nothing was weakened or deleted.
- **Difference of faceted solids already covers the Tier 2 curved acceptance.**
  `cylinder()`/`cone()` are 64-gon extrusions/pyramids, so cube−cylinder and
  cylinder-cut-in-two are planar booleans. That meets the 1% volume oracles and
  is recorded here as a deliberate approximation, not an analytic surface result.
- **Sphere is a subdivided icosahedron.** `build_sphere(radius, subdiv=3)` emits
  1280 planar triangles (0.86% volume error at r=5); analytic `Surface::Sphere`
  exists in `geom.rs` but no builder or mesher path consumes it yet.
- **`mesh_solid_set` samples only edges used by the selected faces.** Previously
  every edge in the context was sampled, so a boolean result carried vertices
  from discarded geometry and its mesh bounding box was too large (e.g. a cut
  cylinder still reported x,y ∈ ±10 from the removed block). This also fixes
  per-solid bboxes used by `select_closest_to`.
- **Selection operators.** `select_largest` ranks by meshed volume,
  `select_closest_to` by AABB distance, `select_contains` by PIS (Inside or
  OnBoundary). `select_contains` on a point outside every solid returns an empty
  solid set, and `Node.mesh()` on an empty set raises `RuntimeError`.
