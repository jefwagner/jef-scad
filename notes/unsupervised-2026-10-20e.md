# Unsupervised run 11 — 2026-10-20 (loop-split primitive only; blocked)

**Tier: 2 retained. The Steinmetz open/seam acceptance did not land.**
The explicit face-loop splitting primitive is implemented and tested, but it is
not yet wired to the numeric open segments.

- Branch `agent/run-2026-10-20`, start `4110e1b`, final spend **$1.41** of the
  $6.00 cap (cumulative ≈$6.75). Stopped on remaining integration scope and
  context, not a test failure.

## What landed

- `split_loop_with_cut(ctx, outer_loop, cut_path)`: locates the two boundary
  endpoints, splits the boundary into two chains, and inserts the cut path in
  both directions. Boundary chains keep their coedges/pcurves; the cut edge
  appears once per new loop with opposite orientation.
- Planar invariant test: cuboid top face split by a diagonal; two contiguous
  3-coedge loops, exactly two oppositely oriented coedges on the cut edge.

## What did not land

- Grouping clipped open numeric segments into per-face boundary-to-boundary
  paths, splitting the boundary edges at their endpoints, and feeding the
  resulting loops through `Candidate`/classification.
- The open numeric boolean still returns `Unsupported`; both Steinmetz cases
  (closed seam-crossing and truncated/open) are not green.
- No polyline fallback or broken shell is emitted.

## Tests

- `cargo test`: **89 passed, 0 failed, 0 ignored**.
- `pytest`: **68 passed, 0 xfailed**.
- fmt clean; clippy warning-free.

## Next step

Wire the numeric open paths into `split_loop_with_cut`:
1. re-add endpoint boundary splitting (find edge, split parameter, reuse vertex);
2. group open cut edges per face into ordered boundary-to-boundary paths;
3. split the face loops, build `Candidate`s from the resulting coedge lists,
   classify/emit through the existing pipeline;
4. then enable the two Steinmetz tests.
The primitive itself should not need redesign.
