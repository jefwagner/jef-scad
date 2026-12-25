# Unsupervised run 2026-12-16: the grid's kernel bugs G-1 to G-3

Goal: `notes/goal-2026-12-16-grid-kernel-bugs.md` (approved by jef
2026-12-16). Branch `agent/2026-12-16-grid-kernel-bugs` from `dev` at
`8be1603`. Status: **blocked, on two test decisions for jef.** The goal's
measure is met: G-1, G-2 and G-3 reach 0 cells, and G-4 falls out too, with
no grid regression. But `pytest` has 4 failures, against the definition of
done's 0. Both causes need a change to `tests/`, which the goal forbids, so
they are jef's call (see "Decisions for jef"). I didn't revert the commits
that expose them: one makes the kernel correct where the test is wrong, and
the other leaves the b-rep unchanged to 5e-16.

## Decisions for jef

1. **`test_curved_curved[cone-apex-clip]` (3 scales) expects 1 solid; the
   right answer is 2.** The bore at z = 1.8 cuts the cone's tip clean off.
   From `b1fab76` the kernel returns the tip as its own solid; OCP measures
   3.38e-5 for it, against 3.27e-5 for the analytic cone above z = 1.95.
   Before, the result stopped at z = 1.732 and the tip was lost; the test's
   1% volume check can't see a 3e-5 piece. Proposed: `solids=2` for this
   case.
2. **`test_refined_die_is_above_the_floor[d12-oblique-small]`:**
   `print_mesh` reaches 0.138 rad away from sharp corners, against the
   target π/9 = 0.349 (the floor π/180 holds). This starts at `e6cf67e`,
   which leaves vertices identical and curves within 5e-16. Before, the die
   met the target by 8e-5 rad. The bad triangles are a fan on a glyph wall,
   which looks like the documented limit in
   `notes/dice-2026-12-print-ready.md` ("Where the target stops"). Proposed:
   the developed-chart walk that note suggests (mesher work, outside this
   goal), or `d12-oblique-small` into `BELOW_TARGET` meanwhile.

Both are in `backlog.md` ("From the grid-kernel-bugs run").

## What was done

Eight commits, one per cause, each with a regression test outside the grid
(`tests/test_grid_kernel_causes.py`, 10 tests: commit `b1fab76` has three,
one per shape it fixed). Cells are newly passing grid cells, measured on the
full grid at each commit's state; no commit regressed a cell.

| commit | cause | cells | by tag |
|---|---|---|---|
| `3aa86a9` | A plane square to an oblique sphere's or cone's axis: the section's in-plane direction `n × axis` was rounding noise, pointing out of the plane. Fallback to `n × ref_dir` below a sine of 1e-3. | 132 | G-1 56, G-3 12, R3 57, R2 5, G-6 2 |
| `d132c7c` | A flat face that contains a ruled wall's direction went into `parallel_ruled_cuts` as its own surface; a box's side is itself a wall swept along another direction, so the rulings were taken along the wrong one. | 24 | G-1 24 |
| `e6cf67e` | A flat face's cut across an extrusion ended where the polygon test said, up to its sagitta off the boundary. Ends are refined onto the exact boundary edge (`refine_curve_to_boundary`). | 116 | G-1 76, G-3 40 |
| `b0a6823` | The pcurve of that cut on a flat face was built in the plane's frame; a flat face that is a line extrusion has its own uv (segment parameter, height). | 4 | G-3 4 |
| `b1fab76` | Pieces of a section shorter than a sampling step were missed: boundary-edge × surface crossings now seed the march, add samples to the conic clip, and are where numeric branch ends go. With it, the `pip2d` polygon closes the uv gap at a cone's apex along the singular side (it cut a wedge off the face). Neither part was green alone: each failed `cone:rv-angled:b-a:cross`, which passes with both. | 264 | G-1 93, G-2 83, G-3 76, G-4 2, R3 8, G-6 2 |
| `ad51a58` | An edge's crossing with a plane was bisected on the banded distance and stopped at the band's edge: 7e-10 off the line where two planes meet, past the validator's end tolerance. Now the raw distance's root. | 24 | G-2 16, G-1 8 |
| `251e51d` | A flat face against a curved wall: `boundary_crossings` had no distance to a curved-profile extrusion, and the clip's 256 even samples missed a 1e-4 piece past a pentagon's corner. | 12 | G-1 8, G-3 4 |
| `7c144c3` | A numeric section's scale was the box around both faces: a cylinder 100 long made every seed "covered" by the first loop. Now the box the faces share. Fixes the backlog's "Sphere minus a long crossing cylinder"; no grid cell (the grid's shapes are unit-sized). | 0 | — |

Then `b3e109e`: the spec, `notes/spec-decisions.md`, the grid report's tables
(regenerated with `grid_runner.py report`), the roadmap's order (decision 7),
backlog and coverage table 03.

### Before and after

| | base (`8be1603`) | after |
|---|---|---|
| grid cells passing | 5218 | 5794 (+576) |
| xfail lines | 3170 | 2594 |
| G-1 (open result) | 265 | 0 |
| G-2 (edge endpoints) | 99 | 0 |
| G-3 (cut pcurve off its domain) | 136 | 0 |
| G-4 (cone × cone export) | 2 | 0 |
| R3 | 73 | 8 |
| R2 | 35 | 30 |
| G-6 | 458 | 454 |
| G-5, G-7, gaps 1, 2, 4 | 24, 42, 564, 88, 1384 | unchanged |
| clear overlaps in the matrix | 526 of 1956 | 1028 of 1956 |
| … without the gap cells | 526 of 1052 (50.0%) | 1028 of 1052 (97.7%; the 24 are G-5) |
| other placements in the matrix | 1758 of 3498 (50.3%) | 1832 of 3498 (52.4%) |
| clear overlaps by transform (none, rotate, scale) | 259, 187, 80 | 452, 452, 124 |

The oblique rotation no longer breaks any pair: clear overlaps pass the same
452 cells rotated as untransformed.

No xfail line changed its reason: every G-1 to G-3 cell passes, so none was
left failing with another message. No new lines.

## What was learned

- **Most "open result" cells were missing pieces, not wrong pieces.** Sampling
  a section at a fixed step finds every piece longer than the step; the short
  ones sit in corners of the face pair, where a boundary edge crosses the other
  surface. Those crossings bound every piece, so they're the right seeds and
  sample points. This is the single largest fix (264 cells).
- **The polygon point-in-face test's sagitta is a recurring error source.** Any
  endpoint placed where the polygon test flips is off the curved boundary by up
  to the sagitta (~1e-4 on a cylinder's cap): refinement onto the exact edge,
  or snapping to an exact crossing, is needed wherever an end must weld.
- **Two near-misses that look like G-2 are tolerance bands.** The banded
  distance is right for *whether* an edge crosses and wrong for *where*.
- **A ray vote in point-in-solid was tried and dropped:** it fixed
  `box:cone:cross:rotate` in a build that also had the boundary crossings, but
  measured alone it changes no cell, and the crossings alone fix that cell. Not
  committed.
- **Scale from the union of two faces' boxes** is wrong whenever one face is
  much larger than the region where they meet. Five more functions in
  `boolean.rs` still take the union of the two faces' boxes as a scale
  (`plane_ellipse_wall_cuts`, `parallel_wall_rulings`, `parallel_ruled_cuts`,
  `parallel_cylinder_cuts`, `plane_cylinder_rulings`); not examined, and none
  showed up in the grid, whose shapes are unit-sized.
- The stall rule never triggered. The G-4 regression from the crossings (the
  apex wedge) took one investigation.
- **The grid doesn't see everything `pytest` does.** I ran the full `pytest`
  only at the end; both failures above started mid-run (`e6cf67e`,
  `b1fab76`). Running `pytest` alongside the grid at each commit would have
  caught them when they happened.

## Current state

- `cargo test --release`: see Test results.
- The grid: 5794 of 8388 pass; every failing cell is a strict xfail waiting on
  gap 1, 2 or 4, R2, R3, G-5, G-6 or G-7. The beta's 100% bar for clear
  overlaps now needs only G-5 and the gaps.
- Checks on the intermediate commits: the full grid ran at the state of
  every commit except `ad51a58` and `251e51d`, whose full-grid runs were in a
  build that still had the dropped ray vote. At their own state the groups
  they change were rerun (24 and 12 cells, all pass), and the final state's
  full grid (`7c144c3`, without the vote) has no regression.

## Next steps

- Order item 5 (R2's policy, with jef), then R3 (8 cells left, all
  equal-radius or contact), then the gaps (decision 7's order in
  `notes/remaining-work.md`).
- G-5 is placed later: OCP's sphere volumes, likely by writing pcurves into
  STEP.
- G-6 (454) and G-7 (42) once the gap goals land.
- Worth a look in passing: the five other union-box scales in `boolean.rs`
  (Learned, above); a model with one very long face against small ones is untested
  beyond the new regression test.

## Test results

Final state `7c144c3` (plus docs), extension rebuilt with
`maturin develop --release --features extension-module`.

| check | expect | result |
|---|---|---|
| `cargo test --release` | all pass, ≥ 248 plus new | 249 passed, 2 ignored (one new Rust test, cause 1) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings | clean |
| `cargo fmt --check` | clean | clean |
| `pytest` | 0 failed, < 10 min, skipped ≤ 32, xfailed ≤ 93 | **4 failed** (Decisions for jef), 2863 passed, 32 skipped, 75 xfailed, 7 xpassed, 6 min 30 s |
| `pytest -m grid` | 0 failed, ≥ 5218 passed, every base cell passes | 5794 passed, 2594 xfailed, 0 failed, 5 min 48 s; no base-passing cell regressed |
| regression tests | one per fixed cause | 10 in `tests/test_grid_kernel_causes.py` (eight causes) |
| `git diff 8be1603 -- tests/` | decision 5 only | xfail line deletions and section-header counts in `grid_xfail.toml`; one new test file |
| spec | every changed rule recorded | `spec/boolean-ops.md`, `spec/geometry.md`, `notes/spec-decisions.md` |

Six tests now XPASS (non-strict xfails, so not failures):
`test_curved_curved[ball-hole-z-tangent-to-seam]` and
`[cone-bore-beside-apex]`, at all three scales (base: 1 xpassed). Their
marks are in the test file's `KNOWN` dict. Removing them is a test change
the goal didn't allow, so it is left for jef. The first is an R3 tangency
case and the second the coverage tables' "within ~2% of the apex" case.
Both are probably fixed by `b1fab76` (the apex gap and the boundary
crossings), but I didn't confirm that per commit.

## Spend

Claude Code on jef's plan: no spend tracking (the goal omits `--spend`).
Wall clock: first commit 13:50 UTC, close at about 16:10 UTC; 10 of at most
30 commits.

## Wiki

I didn't consult `~/wiki`. This run's rules are recorded in `spec/` and
`notes/spec-decisions.md`.

## For the catalog

- jefscad's geometry grid, 2026-12-16: the kernel bugs G-1 to G-4 are fixed,
  in eight commits with a regression test each. 576 more cells pass (5218 →
  5794 of 8388), none regress. G-1 265 → 0, G-2 99 → 0, G-3 136 → 0, G-4
  2 → 0; on the way R3 73 → 8, R2 35 → 30, G-6 458 → 454.
- Cells per cause:
  - plane section square to an oblique axis: 132;
  - flat face among ruled walls: 24;
  - extrusion cut refined to the exact boundary: 116;
  - flat wall's own uv: 4;
  - boundary crossings plus the cone-apex gap: 264;
  - raw-distance edge crossing: 24;
  - curved-wall corner pieces: 12;
  - shared-box section scale: 0 (backlog case).
- Clear overlaps in the supported matrix: 1028 of 1052 pass without the gap
  cells (97.7%, from 50.0%). The other 24 are G-5, OCP's sphere volumes. The
  oblique rotation no longer breaks any pair.
- Open: `pytest` has 4 failures waiting on jef's test decisions:
  `cone-apex-clip` expects 1 solid where 2 is right, and the
  `d12-oblique-small` print mesh is below the π/9 target.
- Lesson: sampling finds a section's long pieces; its short pieces end where
  a face's boundary edge crosses the other surface, so seed and sample there.
