# Unsupervised run: gap 1, curved extrusion walls (2026-12-17)

Goal: `notes/goal-2026-12-17-gap1-extrusion.md` (approved by jef 2026-12-17).
Branch `agent/2026-12-17-gap1-extrusion` from `dev` at `e6a4546`; 8 commits;
first commit 17:14 UTC, last ~19:20 UTC (about 2 h of the 10 h limit). Spend:
not tracked (Claude Code on jef's plan; the goal omits `--spend`).

**Status: done.** Every item of the goal's done table holds:

| Check | Bar | Result |
|---|---|---|
| `cargo test` | ≥ 251 + new | 252 passed, 2 ignored |
| `cargo clippy --all-targets -- -D warnings` | clean | clean |
| `cargo fmt --check` | clean | clean |
| `pytest` | 0 failed, < 10 min | 2981 passed, 34 skipped, 47 xfailed, 0 failed; 520 s |
| grid (`grid_runner.py run --all`) | 0 failed, ≥ 5825 + 348 = 6173 | 6327 of 8388 pass; every failing cell pinned, no stale line |
| extrusion × torus | still a named error, tested | `test_a_curved_wall_against_a_torus_is_a_named_error` (4 kinds), `test_ellipse_pairs::test_unsupported_pair_is_a_clear_error` (3 ops) |

No regression at any code commit: each commit's suites were compared test by
test and cell by cell with the base (`notes/gap1-extrusion-base.md`). The only
tests that passed at the base and don't exist now are the three
`test_ellipse_pairs` unsupported-pair inputs, replaced under decision 9.

## What was done

1. **Step 0** (`dc545f0`): the base recorded (pytest 2911 / 34 / 59, grid 5825)
   and gap 1's 564 cells broken down by wall kind and surface
   (`notes/gap1-extrusion-base.md`); §3.2's equator/seam sentence fixed.
2. **Arc walls** (`5dfb5ed`): the marcher (`numeric_ssi_cuts`) measures a
   curved wall by the closest point on its profile's *unbounded* curve
   (`Profile2::closest_unbounded`); points are classified against a curved wall
   by an unclamped projection; rulings that end on a curved boundary are refined
   onto it (`clip_ruling_to_faces`).
3. **Elliptical walls** (`dd70a24`), and two conic walls crossing (the grid's
   stretched cylinders are elliptical walls). **Mesher change:**
   `edge_split_metrics` no longer wraps an extrusion wall's `u` by 2π, and a
   projected midpoint within 0.1% of an edge's span from its end falls back to
   the uv midpoint: a crossing wall cuts a hole in a half-circle arc wall, and
   the edge joining its two ends got its midpoint on an end (zero-area
   triangle). Tested by the crossing cases; spec `meshing-export.md` §4.3.
4. **Quadratic and cubic walls** (`895d56e`). Three fixes: plane rulings on a
   curved wall refined onto curved boundaries (`parallel_ruled_cuts`); a
   marched branch's end at a boundary moves to the exact crossing of the
   boundary edge nearest it (`boundary_crossings_on_edges`), dropping nodes it
   passed; a boundary seed retries at 1/4 and 1/16 of the step.
5. **Crossing extrusions** (`b15e259`): any two curved walls whose directions
   cross. A seed within half a step of a traced curve's polyline starts no new
   trace (a small closed loop was traced twice). Line walls are planes and
   needed nothing.
6. **Docs** (`2c84aef`): roadmap, grid report, state §3, coverage 03, AGENTS.md
   status; spec and `spec-decisions.md` went in with each step's code; new
   thresholds in `tolerance-audit.md`; backlog entries.

No STEP writer change, no new STEP entity, no global tolerance changed.

## Tests changed in `tests/`, all within the goal's allowance

- `grid_xfail.toml`: 568 lines deleted (498 gap-1 cells and 4 gap-4
  `cylinder:cylinder:*:cross:scale` cells that pass), 66 re-pinned on G-6.
- `test_ellipse_pairs.py`: the unsupported-pair inputs (oval against a sphere,
  a crossing cylinder, a cone) work now; per decision 9 they are an oval against
  a torus (difference, union, intersection). Docstring updated to match.
- `test_gap1_extrusion.py` (new): 4 wall kinds × crossing cylinder, cone,
  sphere; every kind crossing a stadium and the Bézier kinds crossing a pillow;
  each at 3 scales with 4 ops: watertight manifold mesh, solid count, STEP
  export, OCP valid with the same solid count, inclusion–exclusion volume
  (54 cases), plus 4 torus named-error tests.
- `test_boolean_errors.py`: unchanged; its two tests stay skipped. The inputs
  the goal allows (extrusion × torus, a Bézier revolve) raise `ValueError`, and
  the file's `failure()` catches `RuntimeError` only.

The crossing tool in `test_gap1_extrusion.py` moved from y = 0.1 to 0.13 in
step 4 (it was committed at 0.1 in step 1): at 0.1 the pillow tool touched the
pillow wall's apex and the stadium left a 0.008 sliver under the wavy bump, both
degenerate contacts the test didn't mean to cover. Both are in `backlog.md`.

## What was learned

- The wall's distance must come from its *unbounded* profile curve: clamped, a
  point past the profile's end measures to the end, the sign flips there, and
  the marcher sees a false section.
- Most failures weren't the new pair but chord sag. Point-in-face tests curved
  outlines as polygons, so anything found by bisecting on it (ruling clips,
  branch ends) sits up to a sag off the boundary; another cut reaching the same
  boundary exactly then misses it. The cure each time was to move the end to an
  exact boundary crossing.
- The grid doesn't mesh (it checks STEP through OCP), so a cell can pass the grid
  and fail `mesh()`: `sphere:ex-cubic:a-b:cross:rotate` does (backlog).

## Current state, next steps

Gap 1 names no cell. Clear overlaps in the matrix: 1380 of 1956 pass; the 576
left are gap 2 (64), gap 4 (488) and G-5 (24). Next per the roadmap: gap 2 (a
torus against a tilted plane), gap 4 (NURBS), docs (R7), CI wheels (R8a).
G-6 is now 527 cells and the largest backlog item for other placements.

Environment note: early in the run `uv sync` in the worktree (with
`UV_PROJECT_ENVIRONMENT=/workspace/.venv` set) uninstalled jefscad from the main
checkout's venv; it was reinstalled there with `maturin develop` from `e6a4546`.
The worktree has its own `.venv`.

## For the catalog

- **Cells flipped by kind and surface** (of the base's 564 gap-1 cells; "CO"
  includes the cone-like `rv-angled`, `rv-par`, `rv-perp`, `rv-arc-on`):

  | Kind | Surface | Clear passing | Other passing | Other re-pinned (G-6) |
  |---|---|---|---|---|
  | arc | CY | 24 / 24 | — | — |
  | arc | CO | 32 / 32 | 26 / 44 | 18 |
  | arc | SP | 32 / 32 | 28 / 28 | 0 |
  | elliptical | CY | 4 / 4 | — | — |
  | quadratic | CY | 28 / 28 | — | — |
  | quadratic | CO | 32 / 32 | 20 / 44 | 24 |
  | quadratic | SP | 32 / 32 | 28 / 28 | 0 |
  | cubic | CY | 28 / 28 | — | — |
  | cubic | CO | 32 / 32 | 20 / 44 | 24 |
  | cubic | SP | 32 / 32 | 28 / 28 | 0 |
  | crossing | EX | 72 / 72 | — | — |
  | **total** | | **348 / 348** | **150 / 216** | **66** |

  Plus 4 gap-4 cells (two stretched cylinders crossing) that pass.
- **Re-pins and reasons:** 66 other-placement cells, all G-6 ("flush or stacked
  faces with curved outlines"): cone × arc/quad/cubic `coincident`, and
  arc/quad/cubic × `rv-angled` `coincident` and `touch`. They now reach the
  boolean and fail with G-6's messages ("cut pcurve leaves its face uv domain",
  "open result: edge has N coedges", "classification sample lies on the other
  solid's boundary"). G-6: 461 → 527.
- **Before/after:** grid 5825 → 6327 of 8388 (69.4% → 75.4%); clear overlaps in
  the matrix 1028 → 1380 of 1956 (52.6% → 70.6%; without the gaps 97.7% →
  98.3%); other placements 1863 → 2013 of 3498 (53.3% → 57.5%; without the
  gaps 78.7% → 78.0%, because the 66 re-pinned cells now count); pytest 2911 →
  2981 passed, 59 → 47 xfailed; cargo test 251 → 252.
- **Mesher change:** `edge_split_metrics` treats an extrusion wall's `u` as
  non-periodic and falls back to the uv midpoint near an end (step 2).
  **STEP writer:** unchanged.
- **New backlog:** two-face slivers don't mesh (the grid passes them; `mesh()`
  fails); an edge touching a wall's apex fails at 1e-3 and 1e3; the 66 G-6
  re-pins.
