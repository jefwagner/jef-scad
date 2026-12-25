# Unsupervised run 2026-11-26 — gap close-out

Branch `agent/gap-closeout` (from `main` abfabec). Budget 6 steps / 14 commits / 3 h.

## What changed
Three failures left by the earlier runs are closed, and two more bugs found on the way:
1. **Conic parameter shift.** A rotation followed by a non-uniform scale of circles, cylinders, arc extrusions and
   revolves on boolean results is exact (it was a named error): the image conic's principal axes are not the circle's, so
   the edge parameter shifts; the curve rules return the shift and `transform_set` moves edges and pcurves with it
   (spec `geometry.md` §5).
2. **A disc / boss centred on a plate's wall.** One root cause in `edge_face_intersections`: a circle crossing a plane
   exactly at a sample point (a zero) had no sign change, so the rim was never split. Also closes the 1e-3 failures.
3. **Sweeps cut through the axis.** The 80-cell matrix at four sweep angles and four cutters, which the previous run only
   sampled twice, had three more causes than the one diagnosed: a curved face inside the other face's outline was skipped
   whole although it crosses the rest of the solid; a cone cut through its axis made a spurious cut for a generator outside
   the face's angular range; a sphere section through a pole ended short of it; plus an edge lookup that took an unused duplicate.
   62 of 64 cells pass.
4. **Found on the way (pre-existing, silent):** torus and frustum faces swept by an angle in (pi/2, pi) or (3 pi/2, 2 pi)
   meshed to a wrong volume (a torus at 0.6 pi came out at half) because the two rims had different numbers of segments and
   the structured patch was refused. Fixed in `sample_edges`; tested at ten angles.

## Matrix before / after
xfail 35 -> 22; the new tests: 36 conic-shift cells, 36 centred-boss cells, 64 sweep cells, 20 torus/frustum volume cells,
4 STEP corpus parts (x3 scales). Remaining xfail from this run: cone and sphere at 1.83 pi with `x<0` (two wedges that touch along
the axis: a non-manifold edge with four coedges) and one revolve cell at scale 1000 (the mesher's loop self-intersection check
fires at that scale exactly).

## Decisions
- The shift is carried by the edge parameter (and pcurves), not hidden in the curve: an edge's `t0`, `t1` move with it.
- Item 3's earlier attempt (exact sphere break parameters) was not needed; the cell rule for curved `AInB` pairs was the root.
- Coaxial arcs over the same range are sampled with the same segment count (mesher), a general rule, not a torus special case.

## Open / stalls
- Two wedges that touch along a line (the axis): the b-rep has no shared-edge representation for it.
- Sheared cylinder axes, ellipsoid / elliptic cone / torus under non-uniform scale, a numeric curve on an elliptic wall (NURBS fallback).
- The mesher self-intersection check at exactly scale 1000 for one rotated-stretched revolve.

## Suggested next
Solids touching along an edge (a non-manifold-edge policy: separate vertices per solid), the NURBS fallback, or the documentation / stubs track.
