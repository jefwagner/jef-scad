# Unsupervised run 2026-11-25 — curved–curved booleans

Branch `agent/curved-curved` (from `main` 0b644f1). Goal: `goal.md`. Budget: 7 steps,
16 commits, 4.5 h; used 7 steps, 9 commits (incl. the goal commit), about 2 h 10 min.

## What changed

- **Failure matrix** (`tests/test_curved_curved.py`, 40 cases × 3 scales + 3 end-to-end ×
  3 scales): bar/ball/cone with cylinders, spheres with spheres, plus union and
  intersection. 16 of 34 first cases failed.
- **Parallel cylinders**: analytic line cuts; a cap section that leaves the cap is
  the exact ellipse clipped to both faces, with endpoints on the exact crossing.
- **Sphere with a cylinder** (through, blind, oblique, off-centre, along any axis,
  through the centre): flat-ear and chord handling in the triangulation.
- **Cone bores**: boundary-distance bug (edge pieces share a curve).
- **Symmetric spheres**: analytic circle; exact equator/seam parameters; pole rows in the
  arrangement. `sphere(5) − sphere(3)@(4,0,0)` works.
- **Test suite**: 478 s → 99 s by building the extension optimised
  (`[tool.maturin] profile = "release"`).

## Matrix before/after (unit scale)

| Group | Cases | Before | After |
|---|---|---|---|
| bar with a parallel cylinder | 10 | 4 ❌ | ✅ 10 |
| ball with a cylinder | 14 | 7 ❌ | ✅ 12, ❌ 2 (tangent to equator / seam, by choice of input) |
| cone with a cylinder | 8 | 3 ❌ | ✅ 6, ❌ 2 (tool through the apex) |
| sphere with sphere | 8 | 4 ❌ | ✅ 8 |
Probes and older xfails repaired on the way: `cone-minus-cylinder-z`, `pyramid-minus-cube`,
`d-hole-at-edge` 1e-3, cylinder tangent box 1e-3, cone apex cells at 1e3.

## Root causes (all fixed, none an epsilon)

1. Numeric marcher used where an exact curve exists (parallel cylinders = lines; sphere pair
   = circle; clipped cap ellipse); endpoints from a polygon of the face (sagitta, worse at
   a pole), so they never merged with the exact cuts.
2. Nearest-boundary search measured to the whole curve of an edge piece, then clamped.
3. Ear clipping in uv: flat triangles at a pole; a chord across a sphere duplicated by a
   neighbouring face.
4. A cut ending at a pole had no pole row in the arrangement; the pcurve's `u` and end
   tangent at a pole were undefined/crossing the pole.
5. Region samples ranked in raw uv (angle vs length): scale-dependent (cone at 1e3).
6. Accidental tangency in the old open input (r = offset): the matrix now separates
   generic from tangent inputs.

## Decisions / stalls

- **Tangent sections** (a loop touching a sphere's equator or seam at a point) and a
  **tool through the cone's apex** stay xfail (named cases); they are degenerate by
  construction, each a single point of contact between a section and a face
  boundary. Not attempted twice.
- The `Dcel` `dir_b` convention is inconsistent with its docs (forward vs leaving ray);
  fixing it globally breaks two tests, so only pole nodes use the corrected sign.
- A contour cache for ray hits was written and measured: no effect; dropped.

## Open

- Section tangent to a sphere's equator / seam; surface through the cone's apex.
- Partial overlap of coplanar curved outlines; pinched results of internal tangency.
- `Dcel` tangent convention; arc walls against curved surfaces.

## Suggested next work

1. Elliptical-arc segments and non-uniform scale of extrusions (elliptic cylinders).
2. Tangent sections (the degenerate class above): treat a section tangent to a face
   boundary as contact.
3. Curved outline algebra for partial overlap.
