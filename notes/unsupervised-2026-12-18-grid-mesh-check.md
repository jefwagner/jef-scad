# Unsupervised run: the grid meshes its cells (2026-12-18)

Branch `agent/2026-12-18-grid-mesh-check` from `dev` (5374dd5). Goal:
`notes/goal-2026-12-18-grid-mesh-check.md`. **Status: partial.** The grid
meshes every non-empty cell. Of the 37 cells that exported but didn't mesh,
35 pass after three root-cause fixes. Two clear-overlap cells,
`ex-line:rv-arc-on:b-a:cross:{none,rotate}`, stay pinned on backlog G-8:
their cause stalled after three attempts (stall rule), so "no clear cell
pinned on G-8" isn't met. Every other check of the done table passes.

## What was done

- **Step 0** (857501c, `notes/grid-mesh-check-base.md`): the first base.
  pytest 3184 passed / 32 skipped / 47 xfailed (9 min 16 s), `pytest -m grid`
  6415 passed (7 min 46 s), the runner's full grid 6415 cells in 447 s, cargo
  test 253.
- **Step 1** (68ff5f7): the mesh check in the grid's judge
  (`tests/grid_runner.py`, decisions 1 and 2).
  - Every non-empty result is meshed with `mesh()`'s defaults after the
    existing checks, and must be watertight, manifold and outward (a positive
    signed volume).
  - A failure is the kind `mesh`, with the mesher's message. Its OCP volume
    still counts in the group's inclusion–exclusion, so no other op's verdict
    changes.
  - `mesh_off`, the mesh's volume off the oracle as a fraction of the larger
    operand, is recorded per cell. `report <results.json>` summarizes it with
    the mesh failures by class.
  - `propose` pins mesh failures on G-8.
  - 37 cells newly failed (6 clear, 31 other, 0 out) and were pinned. That
    run is the second base: 6378 cells; pytest unchanged (9 min 44 s);
    `pytest -m grid` 8 min 30 s.
- **Step 2** (887beb8): three causes fixed, 35 cells.
  1. **A planar loop that touches itself** (22 other cells, `box` with a
     cylinder, cone or revolve stood on it). A cylinder of radius 0.5 on a
     unit box has its bottom circle inscribed in the top square; the square
     minus the disc is pinched at the tangent points, two of which lay inside
     edges. The fix has two parts:
     - Kernel: `insert_touch_vertices` also searches two edges of one loop
       with no common vertex, on planar faces, and splits both through one
       vertex, making a figure eight.
     - Mesher: `ear_clip` drops the spike a repeated vertex leaves once the
       region between its visits is clipped. Without that, an ear repeated
       the spike's edge.

     A first version also searched curved faces and didn't match uv in the
     spike test. It regressed 50 grid cells and 22 tests (cones' apexes,
     spheres' poles: a seam's samples share ids on both sides). Both are
     fixed; that build was never committed.
  2. **An S-shaped cubic sampled as its chord** (4 clear,
     `ex-cubic:rv-arc-on:{union,a-b}:cross`). `sample_curve` judged flatness
     by the midpoint, which an inflected cubic has on its chord, with parallel
     end tangents. A sphere's section circle inside the true outline crossed
     the chord. The deviation is now also measured at the quarter points, as
     a distance to the chord.
  3. **Slits** (9 other: `cylinder:ex-arc:a-b:touch`, `ex-arc:rv-*:b-a:touch`).
     A stadium prism stood on a cap it overhangs: the sections along its flat
     walls' bottom edges ended inside the cap and became inner loops along one
     edge and back. These are dropped at reassembly (`drop_slit_loops`),
     unless another kept face uses their edges.

  Regression tests: `tests/test_grid_mesh_check.py`, one per cause, at 3
  scales, union and difference where both apply (15 tests); also a Rust test
  of the inscribed circle. Spec: `boolean-ops.md` §7.5 (a loop that touches
  itself, slits), `meshing-export.md` §3 (quarter points) and §4.1 (spikes).
  Also `notes/spec-decisions.md` and `notes/tolerance-audit.md`.
- **Step 3** (d635a71): docs.

## The open cause (backlog G-8, cause 4)

`ex-line:rv-arc-on:b-a:cross:{none,rotate}`: a sphere minus the pentagon
prism, crossing. "mesh edge has more than two incident faces".

- The prism's corner line (wall ∩ cap) pierces the sphere at two points. The
  straight b-rep edge between them is one mesh segment, of the cap and its
  neighbour.
- The sphere face has one piercing point on its outer loop and the other on a
  hole. It bridges the hole along that same segment, the nearest visible
  outer vertex.

Tried, each with a Rust reproduction and each reverted:
1. Recording every boundary segment as used before any face is meshed. No
   effect: the bridge, not ear clipping, takes it.
2. Also banning boundary segments from ear-clip diagonals, and giving a curved
   edge that shares both ends with another two segments. No effect.
3. Banning them from bridges. The bridge moves, then ear clipping stalls in
   the narrow neck between the hole and the outer loop.

A fix likely needs the neck split by a vertex, or the hole bridged across the
neck at a third point. The attempts' diff isn't in the tree.

## Tests

| check | base | end |
|---|---|---|
| `cargo test --release` | 253 passed, 2 ignored | 254 passed, 2 ignored |
| clippy, fmt | clean | clean |
| `pytest` | 3184 passed, 32 skipped, 47 xfailed (9 min 16 s) | 3199 passed, 32 skipped, 47 xfailed, 0 failed (10 min 5 s, while I built in parallel; bar 15 min) |
| `pytest -m grid` | 6415 passed, 1973 xfailed (7 min 46 s) | 6413 passed, 1975 xfailed, 0 failed (8 min 19 s; bar 15 min) |
| runner, full grid | 6415 cells, 447 s | 6413 cells, 506 s (with the mesh check) |

- **Comparisons.** No test passing at the base fails. No cell passing at the
  second base fails. Against the first base, the only cells lost are the two
  G-8 cells.
- **Per-commit checks.** Both code commits ran both suites and were compared
  by script: 68ff5f7 (s1) and 887beb8 (s3). Steps 0 and 3 change no code.
- **`git diff 5374dd5 -- tests/`:**
  - `grid_runner.py`: the mesh check and its reporting (decision 8);
  - `grid_xfail.toml`: 37 G-8 lines, 35 deleted (decisions 3 and 7);
  - the new `test_grid_mesh_check.py`.

  `test_gap2_torus_plane::test_gap2_grid_cell_meshes` is kept. The grid now
  covers it, but it is cheap and runs in the default `pytest`.
- **The goal's example.** It names `sphere:ex-cubic:a-b:cross:rotate` as a
  cell that doesn't mesh, but it meshed at this base. The gap-2 run's "record
  every face's mesh edges" change had probably already fixed it.

## For the catalog

- **Cells that newly failed** under the mesh check (37):

  | cause | clear | other |
  |---|---|---|
  | a planar loop touching itself | 0 | 22 |
  | an S-shaped cubic sampled as its chord | 4 | 0 |
  | slits | 0 | 9 |
  | a hole bridged along another edge's segment | 2 | 0 |

  The step-1 backlog entry grouped them by message: "self-intersecting" 26,
  "fewer than three samples" 9, "more than two incident faces" 2. The first
  message turned out to have two causes.
- **Causes fixed:** the first three in the table, 35 cells. **Left on G-8:**
  2 clear cells.
- **Counts:**

  | | first base | second base | end |
  |---|---|---|---|
  | all cells | 6415 | 6378 | 6413 |
  | clear overlaps in the matrix | 1444 of 1956 (73.8%) | | 1442 (73.7%); 98.2% without gap 4 |
  | other placements | 2037 of 3498 (58.2%) | | 2037 (58.2%); 78.2% without the gaps |
- **Mesh volume against the oracle**, as a fraction of the larger operand;
  recorded, not judged:

  | class | median | 95th percentile | max |
  |---|---|---|---|
  | clear | 8.1e-4 | 3.5e-3 | 0.056 (`torus:ex-line:b-a:cross:rotate`, a coarse mesh of a thin piece) |
  | other | 1.2e-3 | 6.4e-3 | 0.021 |
- **Run times** (container, 10 workers): full grid 447 s → 506 s with the
  mesh check; `pytest -m grid` 7 min 46 s → 8 min 19–30 s; `pytest` about
  10 min.
- **Mesher changes:**
  - ear clipping drops spikes (a repeated vertex at one uv point);
  - edge sampling measures the quarter points too.
- **Kernel changes:**
  - a planar loop touching itself is split into a figure eight through one
    vertex;
  - slit inner loops are dropped at reassembly.
- **STEP writer:** unchanged.
- **Lessons:**
  - On a periodic face a seam's samples share mesh ids on both sides, so any
    "same vertex twice" rule in the mesher must also compare uv.
  - A loop "touching itself" on a curved face is usually its seam or a pole,
    not a pinch.
- **Wiki and spec:** no disagreement met.

## Next steps

- G-8's last cause (above).
- Gap 4, docs (R7), CI wheels (R8a), the release.

Spend: not tracked (Claude Code on jef's plan; the goal says to omit it).
