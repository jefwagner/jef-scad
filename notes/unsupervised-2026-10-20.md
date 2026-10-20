# Unsupervised run 7 — 2026-10-20 (exact curved primitives)

**Tier: 1.5.** "Tier 2 re-earned on exact surfaces: pending." All Step 1–4
acceptance in `goal.md` is met; curved booleans are cleanly `Unsupported`, so the
seven §8 curved CSG/select cases are strict `xfail`s.

- Branch `agent/run-2026-10-19`, starting commit `d288bfd`, final spend
  **$0.19** of the $4.00 session cap (cumulative ≈$5.68). Stopped on completion,
  not budget or context.

## Steps completed

1. **Exact cylinder and cone.** `build_cylinder_exact`: two lateral half-faces
   on `Surface::Cylinder` (`u in [0,pi]`, `[pi,2pi]`) plus planar caps, 4 faces /
   6 edges. `build_cone_exact`: two lateral half-faces on `Surface::Cone` plus
   the base cap, 3 faces / 4 edges; apex is a shared vertex, not an edge. Python
   `cylinder()`/`cone()` call these builders; the 64-gon wrappers are gone.
2. **Standard patch grid (§4.3 step 0).** Curved faces mesh as a structured uv
   grid whose boundary rows/columns are exactly the §3 edge samples. Only
   interior rows are new. Collapsed cone-apex and sphere-pole rows become fans.
   Planar and extrusion faces keep the old ear-clipping/ruled paths.
3. **Exact sphere.** Two full-`u` hemispheres on `Surface::Sphere`, sharing the
   two equator half-arcs. Each pole is a degenerate edge (constant 3D curve,
   full-`u` pcurve) used Forward and Reverse in the loop; every edge still has two
   coedges and each pole meshes as exactly one vertex.
4. **Curved-surface tests.** PIS inside/outside/on-boundary, raycast
   hit/miss/tangent for cylinder and sphere (plus cone hit/miss), `project_uv`
   and `distance_to_face_surface` sanity, builder face/edge counts and the
   two-coedge invariant. Curved `project_to_surface` round-trips (Step 5, the
   SSI prerequisite) also landed.
5. **Optional Step 5:** seam-aware `project_to_surface` for cylinder, cone and
   sphere. Curved SSI itself was not started.

## What works

- `cargo test`: **75 passed, 0 failed, 0 ignored**.
- `pytest`: **60 passed, 7 xfailed**. The xfails are the sanctioned curved-CSG
  cases, strict so they fail when curved SSI lands.
- fmt clean; clippy warning-free.
- Volumes/bboxes (Python and Rust): cylinder `90π`, cone `30π`, sphere
  `4/3π125`, all within 1%, watertight and manifold, with the exact bboxes.
- Deflection sweep: tightening deflection adds triangles; halving the linear
  deflection does not increase sphere volume error.
- No tessellated builder remains; no 64-gon or icosahedral path in `src/` or
  `python/`.

## What does not work (known and deliberate)

- Any boolean with an exact curved operand returns `Unsupported("boolean: exact
  curved surfaces require curved SSI ...")`. No silent tessellation.
- Plane–curved and curved–curved SSI, curved-face splitting, curved coincident
  groups, `revolve`, NURBS, M6/STEP remain out of scope.
- Cylinder/cone caps are planar by design, so "every face on
  `Surface::Cylinder`" was interpreted as every *lateral* face; caps are Plane.

## Surprises and decisions

- The sphere pole edge must appear twice in its face loop. One coedge would
  violate the two-coedge invariant (each pole belongs to only one hemisphere);
  Forward + Reverse gives the required pair while the mesher still sees a
  single collapsed row.
- The cone apex needs no edge: the two seam edges meet at one vertex, and the
  collapsed uv row is implicit. Adding an edge would have produced a degenerate
  edge with no second coedge.
- The cube-minus-box Rust test was **intermittently** non-watertight under
  parallel test execution. The cause was randomized `HashMap` iteration in the
  boolean pipeline, not run-7 geometry; switching to `BTreeMap`/`BTreeSet` made
  the suite deterministic.
- The new cone raycast test exposed an old ray-cone quadratic bug (a duplicated
  linear term); it is fixed.
- `solid_set_bbox` only looks at b-rep vertices, so curved-edge extents must be
  checked on the mesh bbox. Tests now do that.

## Next steps (run 8)

1. Plane–cylinder / plane–cone / plane–sphere SSI producing analytic
   `SsiKind::Ellipse` / `Line` curves and pcurves on both faces.
2. Curved-face splitting and the §7.1 coincident logic for curved faces; then
   re-enable the seven strict `xfail`s and re-earn Tier 2.
3. Curved–curved numeric SSI (`spec/geometry.md` §6.1) after the analytic cases.

## Wiki proposal (not written; wiki read-only)

Exact curved b-rep builders and the standard patch grid can land before curved
SSI, but only if two topology details are decided up front: a pole is an edge
used twice (not a vertex), and an apex is a vertex with an implicit collapsed uv
row (not an edge). Meshing must be part of the same step as the builder, because
the generic ear-clipping path cannot triangulate a collapsed uv side.
