# The mesher-causes run's base (2026-12-18, step 0)

The base of `agent/2026-12-18-mesher-causes` (goal: `notes/goal-2026-12-18-mesher-causes.md`,
order item 10b), measured at `dev` e4b10b1 before any change. Every later code commit is
diffed against these results by script; a loss is reverted or finished, never pinned.

## Suites

| Suite | Tests | Passed | Failed | Skipped | Xfailed | Time |
|---|---|---|---|---|---|---|
| `pytest -v` | 3567 | 3532 | 0 | 23 | 12 | 684 s |
| `pytest -m grid` | 8388 | 7670 | 0 | — | 718 | 758 s |
| `grid_runner.py run --all` | 8388 cells | 7670 | — | — | — | 748 s |

Both suites are under the 15-minute bar. The pytest time is an upper bound: light
single-process reproductions ran beside it for a few minutes (12 cores); the grid and
the runner ran with nothing else.

Grid verdicts by class: clear 1953 of 1956 (the 3 left are G-8), other 2783 of 3498,
out of the matrix 2934 of 2934 (named errors). Runner kinds: ok 4200, empty 560,
error 3625, mesh 3.

## The mesh's volume against the oracle (`mesh_off`, not gated)

Over the 4200 cells whose mesh is measured: median 9.63e-4, p95 4.44e-3, max 5.63e-2.

## The six items, reproduced at scales 1e-3, 1 and 1e3

| Item | Case | At the base |
|---|---|---|
| (a) | `ex-line:rv-arc-on:b-a:cross:{none,rotate,scale}` | all 9: "mesh edge (62, 61) has more than two incident faces" ((67, 66) under `scale`) |
| (b) | `difference(cyl_z(1.0), cyl_x(0.6))` | all 3: "mesh edge (145, 144) has more than two incident faces", on the bore's seam line from (−1, 0, −0.6) to (1, 0, −0.6) (scaled) |
| (c) | the wavy extrusion minus the half-size stadium tool at y = 0.1 | passes at all 3 (and at y from 0.08 to 0.12): an earlier run fixed it |
| (c) | `sphere:ex-cubic:a-b:cross:rotate` | passes at 1e-3 and 1; at 1e3 `mesh()` fails "face FaceId(16) pcurve disagrees with its 3D edge" at the sphere's south pole |
| (d) | the torus (0.6, 0.25) at (0.1, −0.2, 0.05) ∩ the half space below the plane with normal (0.3, 0.2, 1), offset 0.05 in the torus's frame | fails at ±0.05: "coedge pcurve is inconsistent with its 3D curve" (error 1.4e-6, tolerance 6.4e-8); ±0.045 and ±0.06 pass |
| (e) | a one-arc torus minus the half space through its centre | all 3: "open result: edge 26 has 1 coedges" |
| (e) | a one-segment ellipse extrusion, the same cut | all 3: "boolean: cut pcurve leaves its face uv domain" |
| (f) | `Node.faces()` on an extruded one-arc circle | all 3: "cannot compute center for face 2" |
