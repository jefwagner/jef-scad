# Coverage matrices

Status: v1.2, 2026-12-13: stale cells corrected from `notes/state-2026-12.md`, item 6 (each marked "(state 6)"). v1.1, 2026-11-25. Audited from `src/` and `tests/` at `main` 6ef3b37; probe results and the arc-extrusion rows updated by the 2026-11-25 `agent/arc-extrusion` run.
Purpose: one place that answers "what can the kernel build, what can it
intersect, and what proves it?" Each run's `goal.md` should name cells from
these tables. `notes/remaining-work.md` stays the roadmap; this is the map.

| File | Layer | Question |
|---|---|---|
| `01-paths-to-surfaces.md` | 2D path segments → surfaces | What does extrude / revolve produce? |
| `02-primitives-transforms.md` | primitives, transforms | Which surfaces does each solid contain, and which survive each transform? |
| `03-surface-pairs.md` | surface × surface → curve | **The core table.** Which intersections exist, how are they computed? |
| `04-edges-pcurves.md` | edge and pcurve types | What can an edge be, and does every edge have a pcurve on every surface? |
| `05-special-cases.md` | degeneracies | Coincidence, tangency, seams, poles, scale |

## Legend

| Mark | Meaning |
|---|---|
| ✅ | implemented and covered by a named test |
| 🟡 | partial: works for some configurations (stated) |
| ❌ | known unsupported; fails with a clear error or an xfail |
| ➖ | not applicable or impossible by construction |
| ❓ | **unverified**: code suggests an answer but no test or probe confirms it |
| ⬜ | not started, not yet needed |

Test references are `file::name` (`pytest`) or `module::name` (`cargo test`).
Scale column: ✅ means also tested at scales other than 1 (the sweep files
`test_scale_robust.py`, `test_scale_curved.py`, or the scaled half of
`test_plane_curved.py`).

## How to keep this current

Update the cell in the same commit that changes the behaviour. Never tick a
cell without a test reference; use ❓ instead. When a run's `goal.md` is
drafted, list the cell IDs (e.g. `S-PL-CY`) it targets; the run report records
which cells moved.

**Measured source (2026-12-15): the geometry grid.** `tests/test_grid.py`
enumerates shape × shape × op × placement × transform (8388 cells), reads every
result back through OCP and pins each failing cell in `tests/grid_xfail.toml`
with the order item or backlog entry it waits on and these tables' pair ids
(`S-PL-SP`, `S-EX-CY`, …; placements as `X-KISS`, `X-COPL-C`, `X-COCY`,
`X-IDEM`, `T-INNER`). Where a table's ✅ and the grid disagree, the grid wins:
the rows it contradicted are marked 🟡 or ❌ with the failing cell
(`notes/grid-2026-12.md`). To see a pair's state, grep the xfail file for its id;
a cell not in it passes.

Future automation (partly done by the grid): tag the hand-written tests with a
cell ID (pytest marker) and generate the status column from a test run so it
cannot go stale.

## Biggest gaps (2026-12-13, from `notes/state-2026-12.md`)

In the roadmap's Suggested order (`notes/remaining-work.md`):

1. Extrusion × extrusion with curved profiles (03, S-EX-EX) and a plane parallel
   to a quad/cubic extrusion (S-PL-EXP): two glyph tools on one face fail, so
   multi-digit dice labels do (state 2, the MVP blocker).
2. Five bugs with minimal cases in `backlog.md`: cubic Bézier signed area (01),
   a repeated glyph nested as a hole, a mesher panic, unions of mirrored
   primitives, coincident unions built in a rotated frame (02) (state 1d, 2, 5).
3. Mesh quality: every die's caps mesh closed but with minimum angles near 0°
   (state 2).
4. Non-manifold contact: pinched results of internally tangent cylinders
   (S-CY-CY-ST) pass since 2026-12-17 (R3), mesh included; the sweep wedges
   touching along the axis (S-CP-SWEEP) since 2026-12-16 (state 1c).
5. Tangency and the cone apex: a section tangent to a sphere's seam
   (S-SP-CY-X), a tool through or near the apex (S-CO-CY-Z), a plane tangent
   to an elliptical wall (S-PL-EXE): all pass since 2026-12-17 (R3,
   state 1c).
6. Extrusion × cylinder / cone / sphere (03, S-EX-CY / CO / SP): a named error
   (state 3).
7. General `Revolution` surface and the NURBS fallback (01 P-BZ-RV, P-EL-RV; 02)
   (state 4).
8. Non-uniform scale of a sphere or cone (02): named errors, no ellipsoid or
   elliptic cone (state 4).

The beta's supported matrix (R6, decided 2026-12-15) says which of these are
in: items 6 and 8 are in (gaps 1 and 4), and of item 7 the `Revolution`
surface is out (gap 3) while the NURBS fallback is in only for non-uniform
scale (gap 4). See `notes/remaining-work.md`, "Supported matrix (R6)".
