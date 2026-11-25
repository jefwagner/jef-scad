# Unsupervised run 2026-11-25 — arc-profile extrusions and coverage probes

Branch `agent/arc-extrusion` (from `main` 598502c). Goal: `goal.md` (approved
2026-11-25 14:45). Budget: 6 steps, 14 commits, 4 h; used 6 steps, 6 commits (incl. the
goal commit), about 1 h 10 min.

## What changed

- **Probe pass** (`tests/test_probes.py`, 35 probes): every ❓ cell of
  `notes/coverage/` now has a test or an xfail with the observed error.
- **Arc-profile extrusions build and mesh**: stadium, D, rounded rectangle, a circle
  from two arcs, a ring (hole drawn with clockwise arcs), rotated, uniformly scaled.
- **Plane × arc-profile wall** (S-PL-EXA): the section is the plane–cylinder conic
  clipped to both faces (`plane_arc_wall_cuts`), with the wall projected in its natural
  uv (`ProjectSurface::ArcWall`).
- **Meshing of partial-height arc walls** (`try_mesh_strip`, and the cylinder
  refinement path for trimmed arc walls).
- Matrices: 21 plane-tool cases × 3 scales; 11 arc-extrusion-as-tool cases × 3 scales;
  a label engraved into a D solid × 3 scales; three arc cases over 1e-6 … 1e6.

## Probe pass: before/after

| Cell | Before | After |
|---|---|---|
| arc-profile extrusion builds (6 probes) | ❌ pcurve inconsistent | ✅ |
| plane × arc wall | ❌ unsupported | ✅ (matrix) |
| pyramid volume/rotated/booleans | ❓ | ✅ (symmetric cube ❌: coincident diagonals) |
| plane tangent to a sphere | ❓ | ✅ |
| cone − sphere, sphere − cone, cone − cone, cone ∩ inverted cone | ❓ | ✅ |
| cone − cylinder, parallel axes | ❓ | ❌ edge with 3 coedges |
| cone − crossing cylinder | ❓ | ✅ (after the bbox fix; was ❌ pcurve inconsistent) |
| cylinder − crossing cylinder (known xfail) | ❌ | ✅ (same fix) |
| tangent spheres | ❓ | ✅ |
| tangent cylinders (internal, external union) | ❓ | ❌ classification sample on boundary / open result |
| identical / coaxial equal-radius cylinder, sphere, cone | ❓ | ❌ all fail: classification sample on the other boundary |
| stacked equal cylinders (touching union) | ❓ | ❌ coincident faces not implemented |
| hull non-uniform scale / shear / reflection | ❓ | ✅ |

## Decisions

- **Reversed-parameter bottom edge** instead of a new arc curve type: the bottom cap's
  chart is the mirror image of the profile and `Curve2::Arc` cannot express `t -> -t`.
  An arc's bottom edge is an `Arc3` about `-w` with `s = -t`, running v1→v0. Lines and
  Béziers are untouched. The cylinder's way (a non-mirrored `AntiAligned` cap plane)
  was tried first and broke every planar boolean, because cuboids are built by the
  extrusion builder.
- **The wall is the cylinder** for the section: one conic code path, one clipper.
- **Tools through a join/seam vertex are not covered**: two matrix cases that put a
  tool face exactly through the line-arc join or a hole's seam vertex were moved off
  the vertex (degenerate; same family as the symmetric-sphere xfail).

## Defects found by the matrix (all fixed, none an epsilon)

See `notes/run-status.md` Step 3 and `notes/tolerance-audit.md`. In short: arc bbox
(`angle_in_range`), 16-sample polygon of face domains, edge reuse by endpoints,
ear-clipping of partial-height walls (up to 10% volume), endpoint tolerance, closing
roundoff of arcs. The bbox and polygon fixes also repaired two curved–curved probes.

## Stalls

None under the stall rule. One approach was reverted (the AntiAligned bottom plane).

## Open

- Touching union/intersection of coplanar faces with curved outlines (`boss-on-top`,
  stacked cylinders): `coincident faces in union/intersection are not implemented`.
- Coincident curved surfaces (identical, coaxial equal radius) and tangent cylinders.
- Cone − parallel cylinder (3 coedges); pyramid − symmetric cube.
- `d-hole-at-edge` at 1e-3 (absolute `1e-12` zero-length test in the mesher).
- Arc wall × curved surfaces; elliptical-arc segments; non-uniform scale of extrusions.
- Carried over: plane through a cone apex / seam at 1e3; cylinder − parallel cylinder;
  sphere − crossing cylinder; symmetric sphere(5) − sphere(3).

## Suggested next work

1. Coincident faces with curved outlines (touching union, identical or coaxial solids):
   the most common remaining user failure (a boss on a plate; copies of a part).
2. Elliptical-arc segments + non-uniform scale of extrusions (elliptic cylinders).
3. Curved–curved leftovers, now with cone pairs mapped.
