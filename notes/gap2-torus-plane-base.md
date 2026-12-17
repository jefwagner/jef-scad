# Gap 2 run: the base (2026-12-17)

Step 0 of `notes/goal-2026-12-17-gap2-torus-plane.md` (branch
`agent/2026-12-17-gap2-torus-plane`, from `dev` at `986a569`). Recorded before any
kernel change, with the extension built from `986a569` (`maturin develop --release`)
in the worktree's own `.venv`.

## Suites

| | Base |
|---|---|
| `pytest` (JUnit) | 2981 passed, 34 skipped, 47 xfailed (526 s in the JUnit, 8 min 47 s wall) |
| grid runner (`run --all`) | 6327 of 8388 cells pass (7 min 17 s) |

By class: clear overlaps 1380 pass, 576 fail; other placements 2013 pass, 1485 fail;
out of the matrix 2934, all named errors. The per-test JUnit results and the grid
runner's per-cell JSON are kept outside the tree (`worktree/gap2-run/base.*`,
gitignored, too large to commit). Every code commit is compared with them by script
(decision 7): each test that passed at the base must pass, each cell that passed must
pass, and the xfail file must be consistent (no failing cell without a line, no line
for a passing cell).

## Gap 2's 88 cells

Every one failed with `ValueError: boolean: unsupported surface pair (a plane cuts a
torus only when it is perpendicular to the axis or contains it)`. The tool is the face
that is the plane: a box face, or a pentagon extrusion's flat wall (`ex-line`). The
torus kinds in the grid are the ring torus (`torus`: the outer and inner halves of a
tube, R 0.35, r 0.15) and the half torus on a tube (`rv-arc-off`: the outer half only,
R 0.3, r 0.2, on a cylinder of radius 0.3). Both are convex torus faces; the grid has no
concave one (the regression tests add it).

| Tool | Torus | Transform | Clear overlaps | Other placements | All |
|---|---|---|---|---|---|
| box | torus | none | 8 | 0 | 8 |
| box | torus | rotate | 8 | 4 | 12 |
| box | rv-arc-off | none | 8 | 0 | 8 |
| box | rv-arc-off | rotate | 8 | 4 | 12 |
| ex-line | torus | none | 8 | 4 | 12 |
| ex-line | torus | rotate | 8 | 4 | 12 |
| ex-line | rv-arc-off | none | 8 | 4 | 12 |
| ex-line | rv-arc-off | rotate | 8 | 4 | 12 |
| **all** | | | **64** | **24** | **88** |

- By placement: cross 32 and overlap 32 (clear); touch 24 (other).
- No `scale` cells: a torus under non-uniform scale is gap 4.
- A box's faces are parallel or perpendicular to the torus's axis under `none`: the
  side faces are planes parallel to the axis but not through it, which are "tilted" in
  gap 2's sense (neither perpendicular to the axis nor containing it). The 8 box
  `touch:none` cells passed at the base: the side faces' boxes don't reach the torus
  there. Under `rotate` the boxes are looser and the side planes meet the torus face's
  box, so `touch:rotate` reached the error.
