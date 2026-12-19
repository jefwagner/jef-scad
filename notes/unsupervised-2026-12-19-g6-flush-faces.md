# Unsupervised run: G-6, flush and stacked faces, to the ≥95% gate (order item 10c)

**Status: done.** Branch `agent/2026-12-19-g6-flush-faces`, from `dev` 84edca5; goal
`notes/goal-2026-12-19-g6-flush-faces.md` (approved by jef, 2026-12-19). Claude Code on
jef's plan: no spend tracking (the goal's countable limits apply instead).

Other placements in the grid's matrix went from 2783 to **3493 of 3498 (79.6% → 99.9%)**,
past the beta's 95% gate (3324). The clear overlaps stay 1956 of 1956. Five causes of
G-6 were fixed, each in its own commit with a test at three scales, and so was G-7, the
stretch. 668 of G-6's 673 cells pass, and all 42 of G-7's. The other 5 cells, mapped
revolves whose walls coincide, are recorded in `backlog.md` with their evidence, after
the stall rule's two attempts. No cell or test that passed at the base fails, at any
commit, by script against the base's per-cell results and both suites' JUnit cases.

## Results

| | Base (84edca5) | After (the G-7 commit, the last code change) |
|---|---|---|
| grid cells passing | 7673 of 8388 | **8383 of 8388** |
| clear overlaps | 1956 of 1956 (100%) | 1956 of 1956 (100%) |
| other placements | 2783 of 3498 (79.6%) | **3493 of 3498 (99.9%)** |
| out of the matrix | 2934 of 2934 | 2934 of 2934 |
| G-6 / G-7 xfail lines | 673 / 42 | 5 / 0 |
| `pytest` | 3586 passed, 23 skipped, 12 xfailed (751 s) | 3685 passed, 23 skipped, 0 xfailed (741 s) |
| `pytest -m grid` | 7673 passed, 715 xfailed (772 s) | 8383 passed, 5 xfailed (794 s) |
| `cargo test --release` | 281 passed, 2 ignored | 281 passed, 2 ignored |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | clean | clean |

Each fix, its cells, and where the grid stood after it (`notes/g6-causes.md`):

| # | Cause, and its fix | Commit | Cells | Other placements after |
|---|---|---|---|---|
| 1 | Coplanar rims weren't split where they cross. Phase 1 now has an in-plane edge-edge pass (spec §3.3). | `57069ae` | 284 | 3067 (87.7%) |
| 2 | A flush Bézier rim was rebuilt as a sampled cut. It is now its own cut, with an exact Bézier pcurve (§7.6). | `6d2d4e6` | 353 | **3420 (97.8%): the gate** |
| 3 | A stacked ring's equal outer rim wasn't welded. A touching union now welds the shared rim pieces (§7.6). | `c842c42` | 18 | 3438 (98.3%) |
| 4 | Two rims sharing corners kept two vertices at each. The corners are welded where the faces overlap (§3.3). | `9f84478` | 9 | 3447 (98.5%) |
| 5 | A plane face's own elliptic rim was clipped as a section. It is now taken as that rim (§7.6); partial fix. | `45235eb` | 4 | 3451 (98.7%) |
| G-7 | Walls swept from one Bézier weren't seen as one surface. Now they are, and Bézier rims have exact traces (§7.6). | `93a8b8f` | 42 | 3493 (99.9%) |

All the fixes are in `src/boolean.rs`; the tests are in `tests/test_g6_flush_faces.py`
(87 tests, every case at 1e-3, 1 and 1e3, with the oracle, OCP's read-back and `mesh()`).

**The mesh's volume against the oracle (`mesh_off`, not gated).** On the 4203 cells
meshed both before and after:

| | Median | p95 | Max |
|---|---|---|---|
| Base | 9.63e-4 | 4.42e-3 | 5.63e-2 |
| After | 9.69e-4 | 4.42e-3 | 5.63e-2 |

Over all 4865 meshes after: median 9.77e-4, p95 4.37e-3, max 5.63e-2.

Full summary: `notes/unsupervised-2026-12-19-g6-flush-faces.md`.

## What was done

- **Step 0** (`4a21bed`, `notes/g6-flush-faces-base.md`). The base: both suites' JUnit
  results, the runner's per-cell verdicts with the mesh check, the run times,
  `mesh_off`, and G-6's 673 cells by message.
- **Step 1** (`26293be`, `notes/g6-causes.md`, committed before any fix). The cells
  were grouped by cause, not by message:
  - each cell was run and its failure read;
  - prototypes of the first two fixes were run over all 204 groups holding a G-6 or
    G-7 cell, separately and together. Cause 1 alone fixes 284 cells, cause 2 alone
    162, and together 637, of which 210 need both;
  - the three smaller causes were reduced to minimal cases.

  Several messages shared one cause. "Cut pcurve leaves its face uv domain", "open
  result", "classification sample on the boundary" and "edge endpoints off its
  vertices" were mostly causes 1 and 2, the missing in-plane rim crossings.
- **Step 2**, the fixes, largest group first:
  1. **Coplanar rims.** Phase 1 split an edge only where it crosses a plane face. An
     edge lying in that plane never does, and §3.3's edge-edge points were never
     built. The new pass handles coplanar pairs of planar faces, one face from each
     operand, and splits each boundary edge in two places:
     - where it crosses the other face's boundary edges (polyline seeds, refined by
       Gauss–Newton on the exact curves);
     - where an endpoint of the other face's edge lies on its interior.

     Both apply only where the edges cross transversally. Edges on one carrier split
     only at their endpoints.
  2. **Flush Bézier rims.** When a plane holds a Bézier wall's rim, the cut is that
     rim's existing edges, split by cause 1. On the plane, a Bézier rim's pcurve is
     the Bézier of its control points' images.
  3. **Stacked rings.** A touching union whose footprint is `BInA` or `AInB` welds the
     rim pieces the two faces share. `Equal` stays strict.
  4. **Shared corners.** The ends of two in-plane edges that meet at one point, where
     the edges cross transversally, are welded. This happens only when the two faces
     overlap with positive area.
  5. **Mapped tubes on one elliptic wall.** For an elliptic-extrusion wall, a section
     that has rim edges on the plane face takes those edges and isn't clipped.
- **Step 3**, G-7. `same_bezier_wall` treats two walls as one surface when they are
  swept along parallel directions from the same Bézier: the same control points, in
  order, after projecting along the direction. The coincident-face rules then resolve
  them as they do arc walls. `bezier_trace_on_surface` gives a Bézier rim an exact
  trace on a plane and on a wall of the same Bézier, which the stacked union's rim
  weld needed.
- **Step 4** (`76ba98c`), the docs:
  - `notes/remaining-work.md`: 10c done, and a Completed entry;
  - `notes/grid-2026-12.md`: tables regenerated with `report`, a dated note, and
    `mesh_off` before and after;
  - `notes/state-2026-12.md` and `notes/coverage/03`, `05`: the rows the fixes change;
  - `backlog.md`: G-7 closed, the 48 + 18 re-pins closed, G-6 down to its 5 cells
    with evidence;
  - `AGENTS.md`: the status.

  `a6adc1f` fixed only the stale comment in `tests/test_step_pcurves.py` (decision 7).
  Being a comment-only change, it didn't need the suites rerun.
- Every code change is in `spec/boolean-ops.md` and has its own entry in
  `notes/spec-decisions.md`. The new constants, all relative or dimensionless, are in
  `notes/tolerance-audit.md` ("G-6 flush faces").

## What was learned

- **The two regressions were caught and finished before their commits, never pinned.**
  - Cause 1's first version split a tangent contact as a crossing. That lost the grid's
    12 inscribed-circle cells (`box:{cylinder,rv-par,rv-perp}:{union,a-b}:touch:{none,rotate}`)
    and `test_a_circle_inscribed_in_a_coplanar_square` ×6. A tangent contact is the
    pinch that `insert_touch_vertices` makes after Phase 4, so the pass now takes
    transversal contacts only.
  - Cause 4's first version welded the corners of two cubes touching along an edge,
    and lost `test_curve_and_point_contact[offset0]`. Solids kept separate keep their
    own vertices (§7.4), so corners are now welded only where the faces' footprints
    overlap.
- **The flush cases reuse machinery that was already there.** The arc and ellipse rim
  paths (`rim_edges_on_ellipse`, `attach_coplanar_boundary_edges`, the `on_rim` branch of
  `plane_cylinder_cuts`) were right all along. They only needed rims split where they
  cross, and Bézier pcurves.
- **The 5 cells left share one symptom.** A mapped revolve's elliptic wall half reports
  a uv range of a whole turn (`face_uv_range` from 0 to 2π for a half). So a rim's
  midpoint on the other half tests as on its boundary, and the rim attaches to both
  halves; or a rim's pcurve misses the half and the half isn't split. The cause is
  probably the half's pcurves at the seam.
- **Exactness held.** Every new cut is an existing edge, or a piece of an operand's own
  line, circle, ellipse or Bézier, split at a point refined on the exact curves. No
  sampled approximation was added (decision 3).

## Current state, and next steps

- The beta's kernel gates are met: clear overlaps 100%, other placements 99.9%. Next on
  the roadmap: R7 (README quickstart, `.pyi` stubs), R8a (CI wheels, a fast/full split
  of the tests) and R8b (the release).
- G-6's 5 cells (`backlog.md`):
  - `rv-angled:rv-angled:*:equal-radii:scale` (4);
  - `rv-arc-off:rv-arc-off:union:equal-radii:scale` (1).

  Minimal case: the stepped revolve scaled (1, 1.3, 0.7), unioned with itself moved
  up 0.3. Start with why a mapped wall half's uv loop reaches both ends of the turn.
- The section headers in `tests/grid_xfail.toml` still say "673 cells" for G-6 and
  "42 cells" for G-7. They're comments, and decision 7 allows only deleting cell lines
  and changing reasons, so they were left; `grid_runner.py report` counts the lines
  themselves.

## Test results and run times

Both full suites (`pytest`, then `pytest -m grid`, preceded by the runner's `run --all`
for the per-cell comparison) ran at every code commit and after the last code change,
with nothing else running. Every run was compared by script (`compare.py`) against the
base, with 0 losses at each committed state. `cargo test --release`, clippy and fmt ran
before each code commit.

| State | Runner | `pytest -m grid` | `pytest` | Result |
|---|---|---|---|---|
| Base 84edca5 | 786 s | 772 s | 751 s | 7673 cells; 3586 passed |
| Cause 1, first version (not committed) | 787 s | 798 s | 742 s | 12 cells and 6 tests lost; finished |
| Cause 1 `57069ae` | 784 s | 797 s | 737 s | 7957; 0 lost |
| Cause 2 `6d2d4e6` | 791 s | 803 s | 736 s | 8310; 0 lost |
| Cause 3 `c842c42` | 793 s | 799 s | 746 s | 8328; 0 lost |
| Cause 4, first version (not committed) | 797 s | 811 s | 763 s | 1 test lost; finished |
| Cause 4 `9f84478` | 807 s | 804 s | 750 s | 8337; 0 lost |
| Cause 5 `45235eb` | 785 s | 798 s | 741 s | 8341; 0 lost |
| G-7 `93a8b8f` (the last code change) | 784 s | 794 s | 741 s | 8383; 3685 passed; 0 lost |

All are under the 15-minute bar (900 s). `pytest -m grid` grew by about 25 s (772 → 794
to 811 s), because cells that now pass take longer than they took to fail.

Limits:
- 13 commits of the 30 allowed (with the summary, close-chunk and PR record commits).
- Wall clock from the first commit (14:15) to the summary: about 6 h of the 10 h.
- The stall rule was hit once, by cause 5's mapped wall halves.
- Spend: not tracked (Claude Code on jef's plan; the goal says `spend.py` doesn't apply).

## Worktrees

The run made its checkout `worktree/agent-2026-12-19-g6-flush-faces` and the scratch
directory `worktree/g6-run` (scripts, results, logs), both under the gitignored
`worktree/`. The scratch directory was deleted after the PR opened. The checkout is
removed with `git worktree remove` right after this record is pushed and jef is
notified (it holds this commit until then); the branch stays, pushed.

## For the catalog

- **jefscad, order item 10c (2026-12-19), done.** Other placements in the grid's matrix
  are 3493 of 3498 (99.9%), past the beta's 95% gate; clear overlaps 1956 of 1956; the
  grid as a whole 7673 → 8383 of 8388.
- **G-6's causes, each with its fix and cell count:**
  1. Rims of coplanar faces weren't split where they cross (284 cells). Fixed by an
     in-plane edge-edge pass in Phase 1, spec §3.3.
  2. A flush Bézier rim was rebuilt as a sampled cut (353 more cells). Now the rim's
     own edges are the cut, with exact Bézier pcurves.
  3. A stacked ring's equal outer rim wasn't welded (18 cells). Fixed with a partial
     rim weld in touching unions.
  4. Coplanar outlines sharing corners had two vertices at each corner (9 cells).
     Fixed by welding them, only where the faces overlap.
  5. A plane face's own elliptic rim was clipped as a section on a mapped wall (4
     cells). It is now taken as that rim.

  Messages that shared a cause: "cut pcurve leaves its face uv domain", "open result",
  "classification sample lies on the other solid's boundary" and "edge endpoints do
  not match its vertices" were mostly causes 1 and 2.
- **The stretch:**
  - all 42 of G-7's cells pass: two walls swept from the same Bézier along parallel
    directions are one surface;
  - 5 of G-6's cells are left: mapped revolves whose walls coincide
    (`equal-radii:scale`), where a wall half's uv spans a whole turn.
- **Before and after, by class:**
  - clear: 1956 of 1956 → 1956 of 1956;
  - other: 2783 of 3498 (79.6%) → 3493 of 3498 (99.9%);
  - out: 2934 of 2934 → 2934 of 2934.
- **`mesh_off`** on the shared cells: median 9.63e-4 → 9.69e-4, p95 4.42e-3, max 5.63e-2.
- **Run times after:** `pytest` 741 s, `pytest -m grid` 794 s, both under the
  15-minute bar.
- **Kernel changes** (all in `src/boolean.rs`; no API change):
  - `coplanar_edge_crossings`, `edge_pair_crossings`, `closest_on_edge`,
    `face_boundary_edges` (Phase 1);
  - the on-rim branch of `plane_extrusion_cuts`;
  - Bézier pcurves in `attach_coplanar_boundary_edges`;
  - the `partial` flag of `weld_equal_rims`, and the `CurvedOverlap` weld mode;
  - the own-rim branch of `plane_ellipse_clipped_cuts`;
  - `same_bezier_wall` in `same_quadric`;
  - `bezier_trace_on_surface` in `edge_trace_on_surface`.
- **Spec:** `spec/boolean-ops.md` §3.3 ("Coplanar rims") and §7.6 ("Flush and stacked
  rims", the partial rim weld, same-Bézier walls).
- **The wiki** wasn't consulted for this run. Nothing in it was checked against
  `spec/` or the code.

## PR

Opened by the run with `gh pr create`, into `dev`: https://github.com/jefwagner/jefscad/pull/32
(title "G-6 to the gate: other placements 99.9% (3493/3498), G-7 closed"; body: this
summary's opening and Results, with a link here). Not merged.
