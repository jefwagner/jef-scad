# Goal: jefscad's G-8 and the mesher's causes (order item 10b)

## Approval

Approved by jef, 2026-12-18, in a control session
(`dispatch/jefscad/goal-2026-12-18-mesher-causes.md`). Approval covers
this exact text.

**Base branch:** `dev` at or after `e4b10b1` (PR #30, STEP pcurves). Work
on `agent/2026-12-18-mesher-causes`, branched from `dev`, and push it
there. Never merge, and never push to `dev` or `main`. Stop at once and
report `blocked` (the base or the container is wrong) if any of these
fails:

- `tests/test_step_pcurves.py` exists;
- `python -c "import OCP"` works in the project's venv;
- `command -v gh` is `/usr/local/bin/gh` (the `gh` extra's wrapper).

**Agent: Claude Code (jef's plan). No spend tracking:** `spend.py` doesn't
measure it and doesn't apply. Omit `--spend` from `notify-jef`. The
countable limits are:

- **Steps:** the Goal's steps, in order. Each ends green (the checks
  below) and committed in its own commit or commits; two steps share a
  commit only if the summary says why.
- **At most 30 commits** on the branch.
- **Wall clock: 10 hours** from the first commit. When the time is up,
  finish the commit in hand and close.
- **Stall rule** (from `AGENTS.md`): two failed attempts at one
  sub-problem means record it in `notes/` and move on. If it blocks
  everything left, stop. Decision 3 says what happens when the local
  fixes for G-8's cause stall.
- If a usage-limit message appears, stop new work, commit, and close.

## Context

Read `AGENTS.md`, `notes/remaining-work.md` (order item 10b),
`backlog.md` (these entries: G-8, "Meshing crossing cylinders of
different radii fails", "Two-face slivers don't mesh", "A torus cut by a
plane near one of its tangent planes", and "From the STEP pcurves run"),
`notes/unsupervised-2026-12-18-grid-mesh-check.md` (G-8's causes, and
the three attempts at cause 4 that failed), `spec/meshing-export.md`,
`notes/tolerance-audit.md`, and `notes/grid-2026-12.md` first.

The beta needs 100% of the clear overlaps in the matrix. 1953 of 1956
pass. The three left are G-8's last cause:
`ex-line:rv-arc-on:b-a:cross:{none,rotate,scale}`, a sphere or
ellipsoid minus the pentagon prism, which fail "mesh edge has more than
two incident faces". The prism's corner line pierces the sphere at two
points. The straight b-rep edge between them is one mesh segment, of
the cap and the wall. The sphere face has one piercing point on its
outer loop and the other on a hole, and it bridges the hole along that
same segment.

Two other backlog entries outside the grid end in the same kind of
failure, and they're everyday inputs:

- crossing cylinders of different radii,
  `js.difference(cyl_z(1.0), cyl_x(0.6))`, fail on the bore's seam;
- two-face slivers: two faces triangulated from one boundary with the
  same diagonal.

The kernel has three more open findings:

- a torus cut by a plane near a tangent plane ("coedge pcurve is
  inconsistent with its 3D curve", the circular torus too);
- a closed path of one full-turn segment, cut through its centre, fails
  the boolean;
- `Node.faces()` fails on an extruded full circle.

This is order item 10b. Item 10c (G-6, to the ≥95% gate on other
placements) comes next, then R7.

## Decisions made in control (jef, 2026-12-18; don't reopen)

1. **Scope: six items, each with the minimal case from its backlog
   entry:**
   - (a) G-8's last cause: the 3 clear cells;
   - (b) meshing crossing cylinders of different radii;
   - (c) two-face slivers;
   - (d) a torus cut by a plane near a tangent plane;
   - (e) a closed path of one full-turn segment cut through its centre:
     the one-arc torus and the one-segment ellipse extrusion;
   - (f) `Node.faces()` on an extruded full circle.
2. **Root causes, not cases.** (a) to (c) are most likely one family: a
   face's triangulation uses a mesh segment that another face already
   owns. Look for the shared cause before fixing each one. One commit
   and one regression test per cause.
3. **The mesher's route for faces with holes (jef):**
   - First the backlog's local fixes for (a): split the neck between
     the hole and the outer loop with a vertex, or bridge the hole at a
     third point.
   - If those fail twice (the stall rule), replace bridging with a
     constrained Delaunay triangulation of faces with holes. It must be
     in jefscad's own code, with its own tests, and add no dependency.
     It keeps the face's boundary samples exactly as its neighbours
     have them, and adds points only inside the face.
   - Faces without holes keep the current mesher.
   - If the CDT stalls too, close `partial`. Say what was tried, and
     control decides.
4. **The mesher's other rules stand:**
   - the print-mesh tests, `BELOW_TARGET` and every mesh quality check
     stay as they are;
   - the grid's mesh check is unchanged;
   - the grid's per-cell mesh volume (`mesh_off`) is reported before
     and after (median, 95th percentile, maximum), but isn't gated.
5. **The kernel ((d), (e)):**
   - (d): find the root cause at the marched section's end. Sweep the
     plane's offset through the near-tangent band at 3 scales, for the
     circular torus and the elliptic one. Gap 2's exactly tangent
     planes stay passing.
   - (e): fix it in the boolean, or build a one-segment closed path as
     two half-turn edges, whichever is the root cause. The result is
     exact either way, and the summary says which and why.
6. **The API ((f)):** `Node.faces()` describes every face kind that a
   one-segment closed path makes: an extrusion wall and a revolve's
   face.
7. **Tolerances:** no change to a global tolerance. A new constant is
   relative to a size or dimensionless, and recorded in
   `notes/tolerance-audit.md`. A failure seen at one scale is swept
   across scales before it's believed isolated.
8. **No regressions, on both suites, at every code commit:**
   - record the base: `pytest`'s JUnit results, and the grid runner's
     per-cell results with the mesh check (7670 passing cells);
   - run both full suites at every code commit, and diff against the
     base with a script;
   - a change that breaks a test or cell that passed at the base is
     reverted or finished, never pinned;
   - after the last code change, run both full suites again. The docs
     commit holds no code or test changes.
9. **`tests/` is the contract.** Allowed changes to existing tests:
   - in `tests/grid_xfail.toml`, deleting G-8's lines when their cells
     pass; no new lines for cells that passed at the base;
   - `tests/test_step_intersection_curves.py` may pass mesh bounds to
     the reader for the crossing cylinders once (b) is fixed (it passes
     none today for that reason);
   - removing an xfail mark from a test that now passes.

   New tests are required, one per cause, at 3 scales, from the
   minimal case. Each checks the solid count, OCP's read-back (valid,
   solid count, volume), and `mesh()` (watertight, manifold, outward),
   with union and difference where both apply. The CDT, if built, gets
   its own unit tests. Don't change any other assertion, tolerance,
   input, oracle or grid cell definition.
10. **The bar:**
    - G-8's 3 cells pass, so all 1956 clear overlaps in the matrix
      pass, and no line names G-8;
    - (b) to (f) each pass their minimal case at 3 scales.
11. **Time:** `pytest` and `pytest -m grid` each under 15 minutes in the
    container, measured with nothing else running. If either goes over,
    don't skip or shrink anything: record the times and close `partial`.
12. **The PR:** at the end, the run opens its PR with `gh`, from
    `agent/2026-12-18-mesher-causes` into `dev`:
    - the title is the run's one-line result;
    - the body is the run summary's opening and "Results" sections, with
      a link to the summary file;
    - it never merges and never runs `gh auth`.

    If `gh pr create` fails, record the error in the summary and in
    `notify-jef`'s message; jef opens the PR.

## Goal

### Step 0: the base

Record decision 8's base, both suites' run times and the grid's
`mesh_off` summary. Reproduce each of (a) to (f) at 3 scales, with its
message.

### Step 1: the shared mesher cause

(a) to (c): find whether they share a cause. Fix (a) by decision 3's
route, then (b) and (c), by cause. The spec gains each mesher change in
`spec/meshing-export.md` in the same commit, recorded in
`notes/spec-decisions.md`.

### Step 2: the kernel

(d), then (e).

### Step 3: the API

(f).

### Step 4: the docs

- `notes/remaining-work.md`: item 10b done (or partial, with what's
  left); the clear overlaps at 100% if they are; the grid's counts
  regenerated with `grid_runner.py report`.
- `notes/grid-2026-12.md`: tables regenerated, with a dated note, and
  the `mesh_off` summary before and after.
- `notes/state-2026-12.md`, `notes/coverage/`: the rows the fixes
  change.
- `backlog.md`: G-8 and the five other entries closed, or updated with
  what's left; anything new.
- `AGENTS.md`: Status with the new counts.

### Step 5: the PR

After `close-chunk`, and before `notify-jef`: decision 12.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test --release` | all pass (at least 277, plus the new ones) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings against the base |
| `cargo fmt --check` | clean |
| `maturin develop --release --features extension-module`, then `pytest` | 0 failed; under 15 minutes; every test passing at the base passes; skipped no higher than the base |
| `pytest -m grid` | 0 failed, with the mesh check; under 15 minutes; every cell passing at the base passes |
| clear overlaps | 1956 of 1956 in the matrix; no line names G-8 |
| (b) to (f) | each minimal case passes at 3 scales |
| mesher | decision 3's route followed; print-mesh tests, `BELOW_TARGET` and quality checks unchanged; `mesh_off` reported before and after |
| regression tests | one per cause, at 3 scales, with OCP's read-back and `mesh()` |
| `git diff <base> -- tests/` | existing files change only by decision 9's kinds of change |
| spec | each mesher and kernel change in `spec/` and `notes/spec-decisions.md`; any new constant in `notes/tolerance-audit.md` |
| per-commit checks | both suites ran at every code commit and after the last code change; the summary says so, or names the commits where they didn't and why |
| the PR | opened by the run with `gh`, or the error recorded |

The run is `done` if every check in the table passes. Otherwise it's
`partial`, with each remaining item, what was tried, and its cells or
cases in the summary and `backlog.md`. Step 4 is required either way.

Also required:

- The end of the run follows `unsupervised-run`: a run summary in
  `notes/unsupervised-<date>-mesher-causes.md` with a "For the catalog"
  section (each item's cause and fix, whether (a) to (c) shared one,
  whether the CDT was built and why, before and after counts and
  percentages, the `mesh_off` summary, run times, every mesher, kernel
  and API change), then `close-chunk` (its changelog entry names this
  goal), then step 5, then `notify-jef` with the PR's URL.
- Delete every worktree the run creates at the close, its own checkout
  included, or name in the summary each one left and why.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml`, `pyproject.toml`,
  `uv.lock` or `Cargo.toml`'s dependencies.**
- **Out of scope:** G-6, G-7, the three-way vertex placement, the export
  time of fitted pcurves, the print-quality refinement items, the
  crossing tool touching a wall's apex, R7, R8a.
- Don't change an expectation in the table above to make it pass:
  changing one counts as not done.
- Stage paths explicitly; no `git commit -am`.
- Snapshot text and wiki pages are background. Where `~/wiki` disagrees
  with `spec/` or the code, say so in the summary and don't edit either.

## Hand-off (jef, on the host)

```sh
git -C ~/tools/control log --oneline -1   # the commit adding this goal
cp ~/tools/control/dispatch/jefscad/goal-2026-12-18-mesher-causes.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. After the run, review the PR it opened
(or open one from `agent/2026-12-18-mesher-causes` if it couldn't) in
`~/src/jefscad`, and merge it into `dev`.
