# R3 tangency run: the base (2026-12-17)

Step 0 of `notes/goal-2026-12-17-r3-tangency.md` (branch
`agent/2026-12-17-r3-tangency`, from `dev` at `72dc9bf`). Recorded before any
kernel change, with the extension built from `72dc9bf`
(`maturin develop --release`).

## Suites

| | Base |
|---|---|
| `pytest` | 2882 passed, 32 skipped, 73 xfailed, 1 xpassed (7 min 27 s) |
| `pytest -m grid` | 5817 passed, 2571 xfailed (6 min 44 s) |
| grid runner (`run --all`) | 5817 of 8388 cells pass |

The per-test JUnit results and the grid runner's per-cell JSON are kept outside
the tree (`worktree/r3-run/base.*`, gitignored, too large to commit); every code
commit of the run is compared with them by script (decision 5).

## The 8 R3 grid cells

All are two half tori on tubes (`rv-arc-off`), B moved 0.3 up A's axis: each
torus's corner circle (r 0.3) lies on the other's tube, where the torus is tangent
to it.

| Cell | Error at the base |
|---|---|
| `rv-arc-off:rv-arc-off:a-b:equal-radii:none` | open result: edge 2 has 1 coedges (from (0.3, 0, 0.2)) |
| `rv-arc-off:rv-arc-off:a-b:equal-radii:rotate` | open result: edge 2 has 1 coedges |
| `rv-arc-off:rv-arc-off:b-a:equal-radii:none` | open result: edge 0 has 1 coedges (from (0.3, 0, 0.1)) |
| `rv-arc-off:rv-arc-off:b-a:equal-radii:rotate` | open result: edge 0 has 1 coedges |
| `rv-arc-off:rv-arc-off:intersection:equal-radii:none` | open result: edge 2 has 1 coedges |
| `rv-arc-off:rv-arc-off:intersection:equal-radii:rotate` | open result: edge 2 has 1 coedges |
| `rv-arc-off:rv-arc-off:union:equal-radii:none` | open result: edge 2 has 1 coedges |
| `rv-arc-off:rv-arc-off:union:equal-radii:rotate` | open result: edge 2 has 1 coedges |

## The 14 xfail tests, under `--runxfail`

| Group | Test | Error at the base |
|---|---|---|
| 1 tangent | `test_plane_tool_on_elliptical_extrusion[ell-tangent-top]` | open result: edge 0 has 1 coedges (the bottom cap's half rim) |
| 1 tangent | `[ell-tangent-top-1000]` | the same, scaled |
| 1 tangent | `[ell-tangent-top-0.001]` | passes (roundoff; the known xpass) |
| 1 tangent | `test_cone_through_a_torus_equator_circle` | open result: edge 2 has 1 coedges (the torus's inner equator, r 2) |
| 2 kind 4 | `test_coincident[cylinder-in-cylinder-difference]`, `-0.001`, `-1000` | mesh edge 178 is on an open boundary (the cap's pinch at (0, 2, 2)) |
| 2 kind 4 | `test_coincident[cylinder-in-cylinder-union]`, `-0.001`, `-1000` | the same |
| 4 apex | `test_curved_curved[cone-bore-through-apex]`, `-0.001`, `-1000` | open result: edge 6 has 1 coedges (from (0.2, 0, 3) to (0, 0, 3), the bore's cap) |
| 5 scale | `test_rotate_then_stretch_a_boolean_result[revolve-with-a-cut-rz05-sx2-1000.0]` | face 15 loop 0 is self-intersecting |
| 5 scale | `test_curved_boolean_scale[steinmetz-trunc-1e-06]` | open result: edge 12 has 1 coedges (12 unmatched) |

## The half-cylinders probe

The R2 run's probe ("two half-cylinders back to back") wasn't recorded exactly.
Reconstructed as two upright half-cylinders (r 1, z 0..1) bulging toward +y, one
standing on the other's crown: A's crown line (0, 1) touches B's flat back
(y = 1) along a ruling inside both faces. At the base the union, both differences
and the intersection fail with "open result: edge 0 has 1 coedges". The cause is
classification, not the section: the section finds no cut, and A's wall's sample
point (the middle of its u range) lands exactly on the contact line and reads
`Inside` B. It fails only when the tangent ruling is at the face's middle (a
cylinder minus a box tangent at 90° or 270° fails, at 0°, 30°, 45°, 60°, 120°,
180° and 300° passes), which is why it looked like roundoff.

`tests/test_r3_tangency.py::test_half_cylinders_back_to_back_touch_along_a_ruling`
(union and difference) is a strict xfail at this commit.
