# Unsupervised run 2026-11-25 — coincident faces

Branch `agent/coincident-faces` (from `main` a990636). Goal: `goal.md`. Budget: 6 steps,
14 commits, 4 h; used 6 steps, 7 commits (incl. the goal commit), about 1 h.

## What changed

- **Failure matrix** (`tests/test_coincident.py`, 48 cases × 3 scales, plus two
  end-to-end tests × 3 scales): touching curved-outline faces, coincident quadrics,
  tangent contact, controls. 34 of the first 41 cases failed at unit scale.
- **Curved-outline coplanar faces** (spec §7.6): footprint relation + per-operation rules;
  rim welding for equal outlines. Boss unions/intersections/differences, stacked
  equal cylinders, a boss below the plate, stadium and rounded-rectangle bosses.
- **Coincident quadrics**: no SSI cut between faces on the same cylinder/sphere/cone;
  resolved as coincident pairs (partial overlap too, since both faces are split).
  Identical solids and coaxial equal-radius cylinders (longer, shorter, sub-range,
  overlapping, half of itself).
- **Tangent contact**: ranked fallback samples; internal tangent cylinders
  intersect, tangent boxes/spheres/external cylinders pass.
- The union of opposite-normal coplanar faces now emits *two* faces (it used to emit
  one, with one normal): this also fixes the **straight** partial overlap (a cube
  stacked on a shifted cube).

## Matrix before/after (unit scale)

| Group | Cases | Before | After |
|---|---|---|---|
| A. touching curved outline, union/intersection | 12 | ❌ not implemented | ✅ 11, ❌ 1 (stadiums shifted: partial) |
| B. touching curved outline, difference | 2 | ❌ | ✅ |
| C. coincident quadric surface | 14 | ❌ | ✅ |
| D. coaxial equal-radius cylinders, overlapping ranges | 2 | ❌ | ✅ |
| E. tangent contact line | 5 | ❌ | ✅ 3 (+ the new controls), ❌ 2 (pinched) |
| F. straight partial-overlap union | 1 | ❌ | ✅ |
| G. boss beyond the plate edge | 1 | ❌ | ❌ (partial curved overlap; clear error) |

## Root causes found (all fixed; none an epsilon)

1. `roots_quadratic` dropped the far root whenever `4ac << b²`, conflating a negligible
   `a` with a negligible `c`: a ray starting on a surface lost its exit hit, so every
   point-in-solid query from a point on an *extended* cylinder surface was wrong. This
   alone fixed the external tangent cylinders and the cylinder against a box face.
2. Rim traces used the *section's* conic parameter instead of the existing edge's
   (wrong direction for a rim seen from the other side).
3. Edge-face splits were not snapped to existing vertices (unless a straight coplanar
   group existed): a seam crossing the other operand's rim made a second vertex, the
   cut dangled and the wall was never split.
4. A section coinciding with an existing edge made a second edge between the same
   vertices; boundary edges attached to the plane face duplicated its own rim.
5. A ray through the rim of a curved outline hit one face and missed its neighbour
   (polygon chords inside the curve): parity errors on axis sample points.
6. A region's centre sample can lie on the other boundary in tangent contact:
   region samples now have ranked fallbacks.
7. The coplanar union of opposite-normal faces emitted a single face.

## Decisions

- **Rules by footprint relation instead of curved outline algebra** (the stall-rule
  fallback the goal allowed, and the working answer for everything but crossing
  outlines). Partial overlap of two *coplanar curved* outlines is an explicit error
  ("overlap only partly are not implemented"); partial overlap on a *quadric* works
  because the other operand's caps split both faces along each other's boundary.
- **Weld equal rims, don't unify during emission**: the walls' coedges are re-pointed
  to the first solid's rim edges, traces recomputed in the edge's own parameter.
- **Placements through a seam or join vertex are not covered** (two tangent cylinders
  with their contact on both seams give an edge with 4 coedges); the tests moved the
  contact off the seam.

## Stalls

None. Step 4's pinched cases were not attempted twice: they are not representable
(see below), so they are a documented limit rather than a stalled sub-problem.

## Open

- Partial overlap of two coplanar faces with curved outlines (`boss-overhanging-union`,
  `stacked-stadiums-shifted-union`).
- Internally tangent cylinders in difference/union: a cap face whose hole touches the
  outer loop at a point, and a solid that touches itself along a line (non-manifold).
- Test time grew from 5m25s to 6m55s (the 256-sample ray polygons; more cases).
- Carried over: cone − parallel cylinder, pyramid − symmetric cube, `d-hole-at-edge` at
  1e-3, plane through a cone apex at 1e3, cylinder − parallel cylinder, sphere −
  crossing cylinder, symmetric sphere(5) − sphere(3).

## Suggested next work

1. Curved-curved leftovers, now that two of the old xfails were repaired by earlier
   fixes: cylinder − parallel cylinder, sphere − crossing cylinder, cone − parallel
   cylinder.
2. Elliptical-arc segments and non-uniform scale of extrusions (elliptic cylinders).
3. Partial overlap of curved coplanar outlines (curved outline algebra).
4. Test-suite speed: cache the ray polygons per face, or share compiled operands.
