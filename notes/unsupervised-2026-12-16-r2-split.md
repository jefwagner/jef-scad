# Unsupervised run: R2, split non-manifold results (2026-12-16)

Goal: `notes/goal-2026-12-16-r2-split.md` (approved by jef in control,
2026-12-16). Branch `agent/2026-12-16-r2-split` from `dev` at `48915a7`.
Agent: Claude Code (jef's plan; no spend tracking). First commit 23:01 UTC;
closed 00:15 UTC on 2026-12-17, well inside the 10 h limit; 6 commits of 30.

**Outcome: partial.** Kinds 1, 2 and 3 of `notes/r2-non-manifold-options.md`
pass completely, with every grid cell pinned on R2. Kind 4, a face whose loops
touch at a point, is done in the kernel (valid b-rep that OCP reads back as
one solid of exact volume) but doesn't mesh, and finishing it needs a decision
the goal doesn't give: see "What's left". Notified as `blocked` on that
decision.

## What was done

| Commit | Step | What |
|---|---|---|
| `f79dade` | 0 | The 7 X-COPL-C cells re-tagged from R2 to backlog G-6 (decision 5); the base recorded |
| `fa82947` | 1 | Kinds 1 and 2: at reassembly, an edge used by 2k faces is split into k edges, paired by radial order; vertices split per fan; the named fallback |
| `a34ecdd` | 2 | Kind 3: faces tangent along the contact ordered by a second-order step into each; the fallback's message tested in Rust |
| `399995a` | 3 | Kind 4 (partial) and kind 2's meshing: loops that touch get distinct vertices; the mesher's loop checks accept segments meeting at coincident vertices |
| (docs) | 4 | Grid report, roadmap, state report, coverage, backlog, `AGENTS.md` |
| (close) | — | This summary, the goal's copy, changelog, `todo.md` |

**The pairing** (`src/boolean.rs`, `split_non_manifold_edges`, called at the
start of `reassemble`). At the edge's midpoint each kept face's direction into
the face is `n × t_c`. Sorted by angle about the edge, a face's material lies
toward increasing angle exactly when its coedge is `Reverse`, so no material
test is needed: the orientations must alternate, and each `Reverse` pairs with
the next `Forward`. Extra pairs get copies of the edge. Then each end vertex is
split per fan (edges joined through a face's corner). Faces within 1e-6 rad of
each other are re-ordered by the angle of a point 1e-3 of the edge's reach into
each face; a tie surviving to 1e-7 rad is the fallback, "non-manifold result:
N faces meet along the edge from … to … and can't be paired into manifold
solids (why); used by …".

**Touching loops** (`insert_touch_vertices`): before the pairing, a face whose
loops come within 1e-9 of its size of each other inside an edge of each gets
both edges split there, each with its own vertex, in every face using them
(bounding boxes filter the edge pairs; `pytest` time is unchanged, 6.5 min).
**The mesher** (`src/mesher.rs`, decision 7): `validate_domain_loops` skips
segment pairs that meet only at coincident but distinct vertices, within one
loop or across two. Nothing else in the mesher changed.

**Spec** (decision 2): `boolean-ops.md` §7.5 gains "The pairing rule" and
"Loops that touch"; `meshing-export.md` §4.1 the loop-check exception;
`notes/spec-decisions.md` three entries. What §7.5 decides is unchanged.

## Results

| | Base (`48915a7`) | Now |
|---|---|---|
| `cargo test --release` | 249 passed, 2 ignored | 250 passed, 2 ignored |
| `pytest` | 2873 passed, 32 skipped, 75 xfailed, 1 xpassed | 2882 passed, 32 skipped, 73 xfailed, 1 xpassed, 0 failed (6.5 min) |
| `pytest -m grid` | 5794 passed, 2594 xfailed | 5817 passed, 2571 xfailed, 0 failed |
| R2 cells in the grid | 30 pinned | 0 pinned (23 pass, 7 re-tagged G-6) |

**Final checks** (00:12 UTC, the branch's last code, `maturin develop
--release` first): `cargo test --release` 250 passed / 2 ignored;
`cargo clippy --all-targets -- -D warnings` clean; `cargo fmt --check` clean;
`pytest` 2882 passed, 32 skipped, 73 xfailed, 1 xpassed, 0 failed in 6 min
31 s, skipped as at the base, every base test still passing; `pytest -m
grid` 5817 passed, 2571 xfailed, 0 failed in 5 min 48 s, every base cell still
passing. `git diff 48915a7 -- tests/` touches `grid_xfail.toml`,
`test_boolean_errors.py`'s skip reason and the new `test_r2_split.py` only.

**Per-commit checks (decision 4).** Before the first change the base was
recorded: `pytest`'s JUnit results and the grid runner's per-cell results (in
the gitignored `worktree/r2-split-run/`, too large to commit). At each of the
three code commits both full suites ran (`pytest`, and the whole grid through
`grid_runner.py run --all`), and a script compared every test and every cell
with the base and checked the xfail file the way `pytest -m grid` does: no
regression at any commit, no stale or missing xfail line. `pytest -m grid`
itself ran at the base and at the end. Step 0's commit changed only xfail
reasons (no verdict can change); the docs commits change no code and are
covered by the final run.

The one xpass is `ell-tangent-top-0.001`, roundoff-lucky and kept by jef's
verdict (state 1a), as at the base.

## Cells and tests flipped, by kind

- **Kind 1** (a difference leaves pieces touching along a curve): 8 X-COCY
  cells at Step 1 (`{cylinder,rv-par,rv-perp}:rv-angled:a-b:equal-radii:*`,
  `cylinder:cone:a-b:equal-radii:*`); the sweep wedges
  `test_sweeps_cut_through_the_axis_at_other_angles[{cone,sphere}-x<0-1.83]`
  (that test marks xfail only on failure and checks no solid count, so it
  needed no change); tests `test_kind1_two_cubes_left_touching_along_a_line`
  and `test_kind1_slab_and_ring_left_touching_along_a_circle`.
- **Kind 3** (tangent contact, second order): 7 X-KISS cells
  (`{box,cylinder,rv-par,rv-perp}:rv-arc-off:union:touch:*`) and the other 8
  X-COCY cells, which are tangent too (`*:rv-arc-off:a-b:equal-radii:*`, a
  sphere in a tube of its radius); test
  `test_kind3_half_torus_standing_on_a_box_touches_it_along_a_tangent_circle`.
- **Kind 2** (one solid touching itself): tests
  `test_kind2_plate_whose_two_square_holes_meet_at_a_corner_line` and
  `test_kind2_plate_whose_two_round_holes_are_tangent`. No grid cell is of
  this kind.
- **Kind 4** (loops touching at a point): tests
  `test_kind4_cylinder_inside_a_cylinder_gives_a_valid_solid[difference,union]`
  check the b-rep through OCP (one solid, 6π and 9π); the six
  `test_coincident[cylinder-in-cylinder-*]` cases stay xfail.
- **Fallback cases:** none. No grid cell and no test ends on it.

All new tests are in `tests/test_r2_split.py`, each with the solid count,
OCP's read-back (valid, solid count, volume) and a closed-form volume.

**`tests/` changes to existing files** (decision 6): `grid_xfail.toml`
(re-tag, 23 lines deleted, 15 reasons updated in between, the R2 section
removed); `test_boolean_errors.py`'s skip reason. The 8 xfail tests needed no
solid-count change: the sweep test checks none, and cylinder-in-cylinder
already expects 1.

## What was learned

- **The pairing needs no material test.** With `d = n × t_c`, the coedge's
  orientation alone says which side of each face the material is on.
- **Vertices split per fan, not per pair or per loop.** In the plate whose
  square holes meet at a corner, each material sector at the corner is bounded
  by one edge of each hole, so the hole loop must stay one figure eight whose
  two visits get distinct vertices. Splitting it per hole (tried first) joins
  edges across sectors and leaves a mesh edge with three faces.
- **Tangent contacts dominate R2's cells:** 15 of the 23 need the second-order
  tie-break (a torus or a sphere tangent to a plane or a tube along a circle).
- **The fallback seems unreachable for analytic shapes.** Faces that stay
  tangent to second order on opposite sides of the material would be locally
  coincident (dimension 2). Probes that tried to reach it: two equal holes
  tangent along a line (pairs correctly), a hole tangent to a pocket of equal
  radius (pairs correctly), two half-cylinders back to back ("edge has 1
  coedges": a tangent-cut bug, R3's, not a non-manifold contact).
- **Kind 4's mesh limit is geometric** (next section).

## What's left

**Kind 4 doesn't mesh** (backlog, "From the R2 split run"). The cap of an
internally tangent cylinder's difference is a crescent that passes the touch
point twice. With the distinct vertices §7.5 asks for, one per loop, its
boundary walk has a zero-length edge between them, and any triangulation needs
a zero-area triangle there, which the mesher drops (the debug dump shows the
cap's triangles and the missing edge). Without the vertices, the mesher reports
"loops intersect" (or "open boundary" where both circles sample the touch
point). Two ways forward, each outside this goal:

1. weld coincident vertices in the mesh: one mesh vertex at the touch has a
   manifold link (wall, cusp, wall, cusp). That's a mesher change beyond the
   loop check (decision 7);
2. split the two walls along their line of tangency, which turns it into kind
   2, whose figure-eight loop meshes. That's tangent surface intersection (R3,
   out of scope).

jef's call: allow (1) in a follow-up, or leave kind 4 to R3.

Nothing else is open in the goal. Step 4's docs are done.

## Next steps

- Decide kind 4's route (above), then a small goal for it.
- R3 (order item 6) next; its tangent-section work may also give route 2.
- The 7 X-COPL-C cells now wait on G-6 with its other flush-curved cells.

## For the catalog

- **R2 (non-manifold results) is implemented for contacts along a curve:**
  touching pieces become separate manifold solids, or one solid touching
  itself, sharing geometry but not topology; OCP reads all of them back as
  valid solids of exact volume. Pairing is by radial order with a
  second-order tie-break for tangent faces; vertices split per fan.
- **Grid:** 5794 → 5817 of 8388 cells pass; no cell is pinned on R2. Clear
  overlaps in the matrix 1028 of 1956 (unchanged), other placements 53.0%
  (was 52.4%).
- **Tests:** 9 new (`tests/test_r2_split.py`), 2 former xfails pass (sweep
  wedges); 6 xfails remain (cylinder-in-cylinder, kind 4).
- **Open:** a face whose loops touch at a point is valid b-rep but doesn't
  mesh; it needs a mesh weld or R3's tangent intersection.
- **Method:** per-commit runs of both full suites against a recorded base
  (JUnit plus the grid runner's per-cell JSON, diffed by a script) kept every
  commit free of regressions; the kernel-bugs run had let two failures slip in
  by checking `pytest` only at the end.
- The wiki (`~/wiki/projects/jefscad/`) was not consulted for this run; no
  disagreement with `spec/` was noted.
