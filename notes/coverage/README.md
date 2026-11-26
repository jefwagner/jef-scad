# Coverage matrices

Status: v1.1, 2026-11-25. Audited from `src/` and `tests/` at `main` 6ef3b37; probe results and the arc-extrusion rows updated by the 2026-11-25 `agent/arc-extrusion` run.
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

Future automation (not done): tag tests with a cell ID (pytest marker) and
generate the status column from a test run so it cannot go stale.

## Biggest gaps (as of this draft)

1. Curved × curved surface pairs (03): sphere/cylinder/cone with cylinders and
   spheres in the everyday positions work; open: a section tangent to a sphere's
   equator or seam, a tool through the cone's apex, curved extrusion walls.
2. Plane through a cone apex at large scale; cone seam (03, S-PL-CO).
3. Non-uniform scale of a sphere or cone (02): named errors, so no ellipsoid or
   elliptic cone exists (extrusions and cylinders are done 2026-11-26).
4. Revolve of Bézier / elliptical profiles (general `Revolution` surface), tilted planes against a torus, non-coaxial torus pairs, partial-sweep end caps flush with a cutter that also crosses the interior (a planar limitation, 03); elliptical walls against sphere/cone/crossing cylinder.
5. Extrusion × extrusion with curved profiles (03, S-EX-EX).
6. Partial overlap of two coplanar faces with curved outlines (05, X-COPL-C: a
   boss over the plate edge) needs curved outline algebra.
7. Pinched results of internally tangent cylinders (03, S-CY-CY-ST).
