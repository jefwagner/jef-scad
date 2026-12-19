# The G-6 flush-faces run's base (2026-12-19, step 0)

The base of `agent/2026-12-19-g6-flush-faces` (goal: `notes/goal-2026-12-19-g6-flush-faces.md`,
order item 10c), measured at `dev` 84edca5 before any change. Every later code commit is
diffed against these results by script (the runner's per-cell verdicts and both suites'
JUnit cases); a loss is reverted or finished, never pinned.

## Suites

Run one after another with nothing else running (12 cores).

| Suite | Tests | Passed | Failed | Skipped | Xfailed | Time |
|---|---|---|---|---|---|---|
| `pytest` | 3621 | 3586 | 0 | 23 | 12 | 751 s |
| `pytest -m grid` | 8388 | 7673 | 0 | — | 715 | 772 s |
| `grid_runner.py run --all` | 8388 cells | 7673 | — | — | — | 786 s |

## The grid

By class: clear 1956 of 1956 (100%), other 2783 of 3498 (79.6%), out of the matrix
2934 of 2934 (named errors). Runner kinds: ok 4203, empty 560, error 3625.

The 715 xfails: G-6 673, G-7 42. The gate (other placements ≥95%) needs 3324 of 3498:
541 more cells.

G-6's 673 by message (numbers taken out):

| Cells | Message |
|---|---|
| 460 | boolean: cut pcurve leaves its face uv domain |
| 85 | open result: edge has 1 coedges … used by an extrusion wall |
| 73 | open result: edge has 1 coedges … used by a plane |
| 27 | open result: edge has 1 coedges … used by a cylinder |
| 16 | classification sample lies on the other solid's boundary (difference 8, intersection 4, union 4) |
| 6 | open result … used by a cone |
| 4 | open result … used by an elliptic cone |
| 2 | edge endpoints do not match its vertices |

## The mesh's volume against the oracle (`mesh_off`, not gated)

Over the 4203 cells whose mesh is measured: median 9.63e-4, p95 4.42e-3, max 5.63e-2.
