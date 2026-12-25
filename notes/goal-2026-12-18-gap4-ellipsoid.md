# Goal: jefscad's gap 4, run 1: the NURBS surface kind and the ellipsoid

## Approval

Approved by jef, 2026-12-18, in a control session
(`dispatch/jefscad/goal-2026-12-18-gap4-ellipsoid.md`). Approval covers
this exact text.

**Base branch:** `dev` at or after `0d2e40c` (PR #26, the grid's mesh
check). Work on `agent/2026-12-18-gap4-ellipsoid`, branched from `dev`,
and push it there. Never merge, and never push to `dev` or `main`. If
`tests/test_grid_mesh_check.py` is missing or `python -c "import OCP"`
fails in the project's venv, stop at once and report `blocked`: the
base or the container is wrong.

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

Read `AGENTS.md`, `notes/remaining-work.md` ("Supported matrix (R6)",
order items 9 and 10), `notes/design-decisions.md` ("NURBS fallback:
scope"), `spec/geometry.md` §5, `notes/coverage/02-primitives-transforms.md`,
`notes/unsupervised-2026-11-26-non-uniform-scale.md`,
`notes/unsupervised-2026-12-18-grid-mesh-check.md` and
`notes/unsupervised-2026-12-17-gap2-torus-plane.md` (their method and
lessons), `notes/tolerance-audit.md`, and `notes/grid-2026-12.md`
("How a cell is judged", "Reading and maintaining it") first.

Gap 4 is in the beta's supported matrix (R6, decided 2026-12-15):
non-uniform scale of a sphere, cone, torus or line/arc revolve, through
a rational NURBS surface kind that is exact for these: evaluation,
derivatives, point inversion, control-point bounds, meshing, and STEP
export as a rational B-spline surface, with no knot manipulation (faces
are split in uv). It keeps the source surface's implicit equation. Two
runs: this one is the surface kind and the ellipsoid; run 2 is the
elliptic cone, curved × curved pairs, then the torus. Today a scaled
sphere, cone or revolve is a named error ("non-uniform scale of …"),
and the grid pins 1380 cells on gap 4, 488 of them clear overlaps, all
under the `scale` transform (1, 1.3, 0.7).

## Decisions made in control (jef, 2026-12-18; don't reopen)

1. **The surface kind** is the constrained rational NURBS of
   `notes/design-decisions.md`: only the engine creates one, as the
   image of a circular surface under an affine map; a fixed low-degree
   rational structure; no author-supplied knots, no knot insertion, no
   control-point or weight editing, and no Python constructor for it.
   It carries the source surface's implicit equation, mapped. This run
   builds it for spheres only (a `sphere` or a revolve whose face is a
   sphere, such as `rv-arc-on`), with evaluation, derivatives, point
   inversion, control-point bounds, meshing and STEP export.
2. **Maps:** any affine map of a sphere gives an ellipsoid: an
   axis-aligned non-uniform scale, a rotation then a non-uniform scale,
   and a shear, each tested. The named "oblique" error for cylinders and
   extrusions stays as it is.
3. **Scaled line revolves:** the cylinder face of a scaled tube
   (`rv-par`) or puck (`rv-perp`) becomes the existing elliptic
   extrusion wall, as a scaled `cylinder` does, with no NURBS. Its caps
   stay planes. An oblique map of one stays the named "oblique" error.
   `rv-angled` (a cone face) and `rv-arc-off` (a torus face) stay named
   errors for run 2.
4. **Pairs:**
   - **Required:** ellipsoid × plane. The section is an exact ellipse,
     not marched.
   - **Allowed:** ellipsoid × a curved surface (an elliptic or other
     extrusion wall, or another ellipsoid) may pass in this run if the
     existing numeric marcher handles it through the implicit equation,
     with no per-pair code. A pair that needs its own code is left for
     run 2.
   - **Out:** the elliptic cone, the elliptic torus, and every pair with
     either of them.
5. **No shared-map shortcut.** The grid scales both operands by the same
   map, so a boolean could be computed before the map and the result
   mapped afterwards. Don't do that: sections are computed on the
   mapped surfaces. The regression tests (decision 10) scale only one
   operand, so that the grid isn't the only judge. Using the map in an
   oracle (a plane cut of an ellipsoid has the volume of the sphere's
   cut times the map's determinant) is allowed.
6. **STEP:** an ellipsoid face is exported as a rational B-spline
   surface (`B_SPLINE_SURFACE_WITH_KNOTS` with
   `RATIONAL_B_SPLINE_SURFACE`, the complex entity), its edges as their
   exact curves. This is the only new entity type. OCP reads it back as
   a valid solid, with the expected solid count and volume. Add it to
   `step_reader.py` with checks no weaker than those for the other
   surfaces. STEP import stays out.
7. **The deferral rule (R6):** if the run stalls before the ellipsoid
   works end to end (an ellipsoid alone, and an ellipsoid minus an
   unscaled box: compile, `mesh()`, STEP with OCP's read-back, volume),
   stop. Close `partial`, say exactly where it stalled and what was
   tried, and control decides whether gap 4 is deferred.
8. **Tolerances:** no change to a global tolerance. A new constant is
   relative to a size or dimensionless, and recorded in
   `notes/tolerance-audit.md`. A failure seen at one scale is swept
   across scales before it's believed isolated.
9. **No regressions, on both suites, at every code commit,** as in the
   last five runs: record the base (`pytest`'s JUnit results, the grid
   runner's per-cell results, with the mesh check; 6413 passing cells),
   run both full suites at every code commit, and diff against the base
   with a script. A change that breaks a test or cell that passed at the
   base is reverted or finished, never pinned.
10. **`tests/` is the contract.** Allowed changes to existing tests:
    - in `tests/grid_xfail.toml`, deleting lines whose cells pass, and
      re-pinning gap 4 lines (decision 11), using `propose` and editing
      lines, never `pin` over the whole grid; no new lines for cells
      that passed at the base;
    - in `tests/grid_runner.py`, `propose_reason`'s gap 4 rule split
      into reasons naming run 2 and what the cell waits on (the elliptic
      cone, the elliptic torus, or ellipsoid × a curved surface), and
      nothing else in the judge;
    - a test whose input is a named error only because it scales a
      sphere, a tube or a puck (`test_non_uniform_scale`'s `MUST_ERROR`,
      `test_boolean_transform`'s ellipsoid cases) gets an input that
      stays a named error through this run: a scaled cone, or an
      oblique map of a cylinder. Its error message isn't loosened;
    - tests in `test_boolean_transform` whose oracle failed only on a
      scaled sphere may start to run;
    - removing an xfail mark from a test that now passes.

    New tests are allowed and required: an ellipsoid alone; an ellipsoid
    against an unscaled box and an unscaled extrusion (union, difference,
    intersection), with only one operand mapped; the ellipsoid from each
    map of decision 2; a scaled tube and puck against a box. Each at 3
    scales, checking the solid count, OCP's read-back (valid, solid
    count), `mesh()` (watertight, manifold, outward) and a closed-form
    volume. Don't change any other assertion, tolerance, input, oracle
    or grid cell definition.
11. **The bar.** Run 1's required set is every gap 4 cell that pairs an
    ellipsoid shape (`sphere`, `rv-arc-on`) with `box` or `ex-line`,
    and every gap 4 cell that pairs `rv-par` or `rv-perp` with `box`,
    `ex-line`, `cylinder`, `ex-arc`, `ex-quad`, `ex-cubic`, `rv-par` or
    `rv-perp`. All of its clear overlaps pass. Its other placements pass
    or are re-pinned off gap 4 (G-6, G-7, G-8 or a new backlog entry
    with a minimal case). Every other gap 4 cell passes, or keeps a line
    whose reason names run 2 and what it waits on.
12. **Time:** `pytest` and `pytest -m grid` each under 15 minutes in the
    container. Never mesh or run fewer cells to fit.

## Goal

### Step 0: the base

Record decision 9's base and both suites' run times. Break the 1380
gap 4 cells down into decision 11's required set, the allowed set
(ellipsoid × curved surfaces), and the rest, by shape pair and class,
with the counts in the summary.

### Step 1: the surface kind

The rational NURBS surface for a sphere under an affine map: its
construction, evaluation, derivatives, point inversion, control-point
bounds and implicit equation, with Rust tests (round trips, the
implicit equation at evaluated points, poles and seam) at 3 scales.
The spec gains it in `spec/geometry.md` §5 in the same commit, recorded
in `notes/spec-decisions.md`.

### Step 2: the ellipsoid end to end

An ellipsoid compiles from each map of decision 2, meshes, and exports
to STEP that OCP reads back. Then ellipsoid × plane with the exact
ellipse section, and the boolean of an ellipsoid with an unscaled box.
Decision 7's check runs at the end of this step.

### Step 3: line revolves and the grid

Decision 3's tube and puck. Then the required set's cells, then the
allowed set where the marcher handles it, then decision 11's re-pins.

### Step 4: the docs

- `notes/remaining-work.md`: item 9 done (or partial, with what's
  left), gap 4's line in R6 updated; the grid's counts regenerated with
  `grid_runner.py report`.
- `notes/grid-2026-12.md`: tables regenerated, with a dated note; the
  clear-overlap and other-placement percentages, with and without the
  gaps; the run 2 cells by what they wait on.
- `notes/state-2026-12.md`, `notes/coverage/02-primitives-transforms.md`
  and `03-surface-pairs.md`: the rows the ellipsoid and the scaled
  revolves change.
- `spec/`: the surface kind, the ellipsoid × plane section, its meshing
  and its STEP form; `notes/spec-decisions.md`.
- `backlog.md`: anything new.
- `AGENTS.md`: Status with the new counts.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test --release` | all pass (at least 254, plus the new ones) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings against the base |
| `cargo fmt --check` | clean |
| `maturin develop --release --features extension-module`, then `pytest` | 0 failed; under 15 minutes; every test passing at the base passes; skipped no higher than the base |
| `pytest -m grid` | 0 failed, with the mesh check; under 15 minutes; every cell passing at the base passes |
| the ellipsoid end to end | decision 7's cases pass |
| decision 11's required set | all clear overlaps pass; other placements pass or are re-pinned off gap 4 |
| the rest of gap 4 | passing, or a reason naming run 2 and what it waits on |
| maps | decision 2's three maps of a sphere tested; the oblique error for cylinders unchanged |
| regression tests | decision 10's, one operand mapped, at 3 scales, with OCP's read-back, `mesh()` and a closed-form volume |
| STEP | the rational B-spline surface the only new entity type; `step_reader.py` checks it |
| `git diff 0d2e40c -- tests/` | existing files change only by decision 10's kinds of change |
| spec | the surface kind, the section, meshing and STEP in `spec/`, and `notes/spec-decisions.md`; any new constant in `notes/tolerance-audit.md` |
| per-commit checks | both suites ran at every code commit; the summary says so, or names the commits where they didn't and why |

The run is `done` if decision 7's cases pass, all of the required set's
clear overlaps pass, and no gap 4 line is left without a run 2 reason.
Otherwise it's `partial`, with each remaining case, what was tried, and
its cells in the summary and `backlog.md`. Step 4 is required either
way.

Also required:

- The end of the run follows `unsupervised-run`: a run summary in
  `notes/unsupervised-<date>-gap4-ellipsoid.md` with a "For the
  catalog" section (the surface kind's form, cells flipped by set and
  class, re-pinned cells and their reasons, which allowed pairs passed,
  before and after counts and percentages, run times, every mesher and
  STEP writer change), then `close-chunk` (its changelog entry names
  this goal), then `notify-jef`.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml`, `pyproject.toml` or
  `uv.lock`.** No new dependencies.
- **Out of scope:** the elliptic cone, the elliptic torus, `rv-angled`
  and `rv-arc-off` under scale, knot manipulation, general or
  author-built NURBS, STEP import, oblique maps of cylinders and
  extrusions, gap 3, G-5, G-6, G-7, G-8's last cause, R7, R8a.
- Don't change an expectation in the table above to make it pass:
  changing one counts as not done.
- Stage paths explicitly; no `git commit -am`.
- Snapshot text and wiki pages are background. Where `~/wiki` disagrees
  with `spec/` or the code, say so in the summary and don't edit either.

## Hand-off (jef, on the host)

```sh
git -C ~/tools/control log --oneline -1   # the commit adding this goal
cp ~/tools/control/dispatch/jefscad/goal-2026-12-18-gap4-ellipsoid.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. After the run, review
`agent/2026-12-18-gap4-ellipsoid` in `~/src/jefscad` and merge it into
`dev` by PR.
