# Goal: jefscad's grid meshes its cells

## Approval

Approved by jef, 2026-12-18, in a control session
(`dispatch/jefscad/goal-2026-12-18-grid-mesh-check.md`). Approval covers
this exact text.

**Base branch:** `dev` at or after `5374dd5` (PR #25, gap 2). Work on
`agent/2026-12-18-grid-mesh-check`, branched from `dev`, and push it
there. Never merge, and never push to `dev` or `main`. If
`tests/test_gap2_torus_plane.py` is missing or `python -c "import OCP"`
fails in the project's venv, stop at once and report `blocked`: the base
or the container is wrong.

**Agent: Claude Code (jef's plan). No spend tracking:** `spend.py` doesn't
measure it and doesn't apply. Omit `--spend` from `notify-jef`. The
countable limits are:

- **Steps:** the Goal's steps, in order. Each ends green (the checks
  below) and committed.
- **At most 30 commits** on the branch.
- **Wall clock: 10 hours** from the first commit. When the time is up,
  finish the commit in hand and close.
- **Stall rule** (from `AGENTS.md`): two failed attempts at one
  sub-problem means record it in `notes/` and move on. If it blocks
  everything left, stop.
- If a usage-limit message appears, stop new work, commit, and close.

## Context

Read `AGENTS.md`, `notes/grid-2026-12.md` ("How a cell is judged" and
"Reading and maintaining it"), `backlog.md` ("The grid doesn't mesh its
cells", "From the gap-1 extrusion run", "From the gap-2 torus-plane
run"), `notes/unsupervised-2026-12-17-gap2-torus-plane.md` (its mesh
check of the 88 cells and its mesher fixes),
`spec/meshing-export.md`, and `notes/tolerance-audit.md` first.

The grid judges a cell by its STEP file read back through OCP and the
volume against the oracle, but never calls `mesh()`. So a cell can pass
the grid and fail to mesh: `sphere:ex-cubic:a-b:cross:rotate` does since
gap 1, and the gap 2 run found 4 of its 88 cells that did. jefscad's
users print what it makes, so the beta's matrix should mean "meshes" as
well as "exports".

## Decisions made in control (jef, 2026-12-18; don't reopen)

1. **The new criterion:** for a non-empty result, `mesh()` with default
   settings returns a watertight, manifold mesh with outward orientation
   (positive signed volume). It's checked for every cell, in every
   class, after the existing checks, which don't change: the volume bar,
   OCP's read-back and the classes stay as they are. The mesh's volume
   against the oracle is recorded per cell in the runner's results and
   summarized in the report, but isn't gated.
2. **A mesh failure is its own kind** in the runner's results (next to
   `step`, `volume`, `crash` and `timeout`), with the mesher's message,
   so `propose` can group it by cause.
3. **Cells that newly fail are pinned, then fixed.** Step 1 pins them on
   a new backlog entry, G-8 ("doesn't mesh"), with one reason per cause.
   Step 2 fixes causes, largest first, clear overlaps before the others.
4. **The base, twice.** Record the base before any change (`pytest`'s
   JUnit results, the grid's per-cell results; 6415 passing cells).
   After step 1, the grid's base is step 1's result under the new
   criterion. No regression against the current base, on both suites, at
   every code commit, as in the last four runs: a change that breaks a
   test or cell that passed is reverted or finished, never pinned.
5. **The mesher may change** where a G-8 cause needs it, by root cause,
   not by case, each change with a test. The print-mesh tests
   (`BELOW_TARGET` included) and every mesh quality check stay as they
   are. The kernel may change only where a cause is the b-rep, not the
   mesher; the STEP writer doesn't change.
6. **Tolerances:** no change to a global tolerance. A new constant is
   relative to a size or dimensionless, and recorded in
   `notes/tolerance-audit.md`. A failure seen at one scale is swept
   across scales before it's believed isolated.
7. **The xfail file is the scoreboard:** use `propose` and edit lines,
   never `pin` over the whole grid. Delete G-8 lines when their cells
   pass.
8. **`tests/` is the contract.** Allowed changes to existing tests:
   - the grid's judge (`tests/grid_cells.py`, `tests/grid_runner.py`,
     the grid's test): decisions 1 and 2's mesh check and its reporting,
     and nothing else in it;
   - in `tests/grid_xfail.toml`, decisions 3 and 7's edits;
   - `test_gap2_torus_plane::test_gap2_grid_cell_meshes` may be removed
     once the grid covers it.

   New tests are allowed: a regression test per G-8 cause fixed, from a
   minimal case, at 3 scales, checking the mesh as in decision 1. Don't
   change any other assertion, tolerance, input, oracle or grid cell
   definition.
9. **Time:** `pytest` under 15 minutes (was 10; jef, 2026-12-18) and
   `pytest -m grid` under 15 minutes, both measured in the container.
   If meshing every cell takes `pytest -m grid` over 15 minutes, don't
   mesh fewer cells: record the times, commit step 1 as it stands, and
   close `partial` with the measurements.

## Goal

### Step 0: the base

Record decision 4's first base, and the grid's and `pytest`'s run times.

### Step 1: the mesh check

Add decisions 1 and 2's check to the grid's judge, and update "How a
cell is judged" in `notes/grid-2026-12.md`. Run the full grid. Pin
every cell that newly fails on G-8, by cause (decision 3), with a
backlog entry listing the causes, their messages, a minimal case each,
and their counts by class. Commit with the suites green, and record the
second base.

### Step 2: the causes

Fix G-8's causes, largest first, clear overlaps first. The backlog's
two-face sliver (two faces triangulated from the same boundary with the
same diagonal) and the strip faces that can't avoid an earlier face's
chords are likely among them.

### Step 3: the docs

- `notes/grid-2026-12.md`: the criterion, the tables regenerated with a
  dated note, the mesh-volume summary, the new run times.
- `notes/remaining-work.md`: R5's criterion; item 8a done; the grid's
  counts.
- `notes/state-2026-12.md` and `notes/coverage/`: where the mesh check
  changes a row.
- `backlog.md`: G-8 with what's left; "The grid doesn't mesh its cells"
  closed.
- `AGENTS.md`: Status with the new counts, and decision 9's 15-minute
  bars wherever the 10-minute one is stated.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test --release` | all pass (at least 253, plus the new ones) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings against the base |
| `cargo fmt --check` | clean |
| `maturin develop --release --features extension-module`, then `pytest` | 0 failed; under 15 minutes; every test passing at the base passes; skipped no higher than the base |
| `pytest -m grid` | 0 failed, with the mesh check; under 15 minutes; every cell passing at the second base passes |
| clear overlaps | every clear-overlap cell that passed at the first base passes, mesh included: no clear cell pinned on G-8 |
| other placements | pass, or pinned on G-8 by cause |
| regression tests | one per G-8 cause fixed, at 3 scales |
| `git diff 5374dd5 -- tests/` | existing files change only by decision 8's kinds of change |
| spec | any mesher change in `spec/meshing-export.md` and `notes/spec-decisions.md`; any new constant in `notes/tolerance-audit.md` |
| per-commit checks | both suites ran at every code commit; the summary says so, or names the commits where they didn't and why |

The run is `done` if the grid meshes every cell and no clear-overlap
cell is pinned on G-8. Otherwise it's `partial`, with each remaining
cause, what was tried, and its cells in the summary and `backlog.md`.
Step 3 is required either way.

Also required:

- The end of the run follows `unsupervised-run`: a run summary in
  `notes/unsupervised-<date>-grid-mesh-check.md` with a "For the
  catalog" section (cells that newly failed by cause and class, causes
  fixed, cells left on G-8, before and after counts and percentages,
  the mesh-volume summary, run times, every mesher change), then
  `close-chunk` (its changelog entry names this goal), then
  `notify-jef`.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml`, `pyproject.toml` or
  `uv.lock`.**
- **Out of scope:** gap 4, G-5, G-6, G-7, the edge touching a wall's
  apex (gap 1's backlog), exact Villarceau circles in STEP, R8a, STEP
  writer changes.
- Don't change an expectation in the table above to make it pass:
  changing one counts as not done.
- Stage paths explicitly; no `git commit -am`.
- Snapshot text and wiki pages are background. Where `~/wiki` disagrees
  with `spec/` or the code, say so in the summary and don't edit either.

## Hand-off (jef, on the host)

```sh
git -C ~/tools/control log --oneline -1   # the commit adding this goal
cp ~/tools/control/dispatch/jefscad/goal-2026-12-18-grid-mesh-check.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. After the run, review
`agent/2026-12-18-grid-mesh-check` in `~/src/jefscad` and merge it into
`dev` by PR.
