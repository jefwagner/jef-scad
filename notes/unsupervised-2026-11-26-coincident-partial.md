# Unsupervised run 2026-11-26 — coplanar partial overlap

Branch `agent/coincident-partial` (from `main` d3ed714). Budget 6 steps / 16 commits / 4 h.

## What changed
Booleans of solids with coplanar faces that overlap only partly (flush cutters against L/T
shapes, steps, pockets, chained unions, bosses and discs over a plate edge, partial-sweep revolves
cut flush with a cap) used to give open results or `Unsupported`. See `notes/run-status.md` for
the diagnosis table (Step 1) and fixes (Steps 2-5): split cut lines at boundary vertices, a per-cell
§7.1 rule for groups the whole-face outline algebra cannot decide, vertex/edge welding of shared
corners, and correct direction/pcurve for split pieces that reuse an existing edge.

## Matrix before / after
`tests/test_coincident_partial.py` (new): 27 pairs x 4 ops. Baseline: 48 of the 108 unit-scale
cells failed. After: the planar groups all pass at 1e-6..1e6; the curved pairs pass except a disc
centred on the plate's wall (2 ops), the plate-edge disc at 1e-3 (2 ops) and sphere/torus sweeps
through an axis plane. `test_revolve::test_partial_tube_cut_flush_with_a_cap_plane` (was xfail) passes.

## Decisions
- Per-cell rules rather than extending the merged-face algebra: the cells already exist (every
  coplanar face is cut by the other operand's walls), and classification of the remainder is what
  the algebra could not do. The merged-face path stays for the cases it handles (one merged face).
- Welding is limited to coplanar pairs with positive overlap area: touching solids along a line
  must keep distinct vertices (`cylinders-external-union`).

## Open / stalls
Disc centred on a wall (rim arc not split at the wall), disc/plate-edge at 1e-3 (absolute
tolerance), sphere/torus partial sweeps cut by a plane through the axis (pole / span-boundary meridian;
exact sphere break parameters were tried and broke sphere box cuts), the earlier open items
(Bézier revolve, tilted plane x torus, non-coaxial torus pairs).

## Suggested next
Split rim arcs at coplanar-face boundary crossings (closes the disc cases), then the torus/sphere
sweep meridians, then the general `Revolution` surface or STEP export.
