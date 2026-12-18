# Goal: jefscad's gap 4, run 2: the elliptic cone and the elliptic torus

## Approval

Approved by jef, 2026-12-18, in a control session
(`dispatch/jefscad/goal-2026-12-18-gap4-cone-torus.md`). Approval covers
this exact text.

**Base branch:** `dev` at or after `c01fd12` (PR #27, gap 4 run 1). Work
on `agent/2026-12-18-gap4-cone-torus`, branched from `dev`, and push it
there. Never merge, and never push to `dev` or `main`. If
`tests/test_gap4_ellipsoid.py` is missing or `python -c "import OCP"`
fails in the project's venv, stop at once and report `blocked`: the
base or the container is wrong.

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
  everything left, stop.
- If a usage-limit message appears, stop new work, commit, and close.

## Context

Read `AGENTS.md`, `notes/remaining-work.md` ("Supported matrix (R6)",
order item 10), `notes/unsupervised-2026-12-18-gap4-ellipsoid.md` (the
surface kind, how it was built, and its lessons),
`notes/gap4-ellipsoid-base.md`, `spec/geometry.md` §5,
`notes/coverage/03-surface-pairs.md` (S-PL-CO-*, S-PL-TO-*, S-REV-REV),
`notes/unsupervised-2026-12-17-gap2-torus-plane.md`, `backlog.md`
("From the gap-4 ellipsoid run"), `notes/tolerance-audit.md`, and
`notes/grid-2026-12.md` ("How a cell is judged", "Reading and
maintaining it") first.

Gap 4 is in the beta's supported matrix (R6): non-uniform scale of a
sphere, cone, torus or line/arc revolve, through a constrained rational
NURBS surface kind. Run 1 (PR #27) built `Surface::Nurbs` for the
ellipsoid: exact end to end, against planes and every curved surface but
the cone and torus. This run extends it to the cone and the torus. The
grid pins 708 cells on "gap 4 run 2", 216 of them clear overlaps: 522
wait on the elliptic cone (`cone`, `rv-angled`), 186 on the elliptic
torus (`torus`, `rv-arc-off`). All are under the `scale` transform (1,
1.3, 0.7).

## Decisions made in control (jef, 2026-12-18; don't reopen)

1. **The surface kind** stays run 1's: only the engine creates one, as
   the affine image of a circular surface; a fixed low-degree rational
   structure; no author-supplied knots, no knot insertion, no
   control-point or weight editing, no Python constructor. It carries the
   source surface's implicit equation, mapped. This run adds the cone
   (a `cone` or a revolve's cone face, such as `rv-angled`'s frustum) and
   the ring torus (a `torus` or a revolve's torus face, such as
   `rv-arc-off`), each with evaluation, derivatives, point inversion,
   control-point bounds, meshing and STEP export as a rational B-spline
   surface. Horn and spindle tori stay out.
2. **Maps:** any affine map, as in run 1: an axis-aligned non-uniform
   scale, a rotation then a non-uniform scale, and a shear, each tested
   for the cone and the torus. The named "oblique" error for cylinders
   and extrusions stays as it is.
3. **The elliptic cone's pairs:**
   - **Plane:** as for the circular cone. A closed section is an exact
     ellipse, a plane through the apex gives exact lines, and a parabola
     or hyperbola is marched.
   - **Curved surfaces:** through the existing marcher and the implicit
     equation, with no per-pair code, as run 1 did for the ellipsoid.
     The apex is handled as R3 handles a circular cone's.
4. **The elliptic torus's pairs:**
   - **Plane:** marched, as gap 2 does for a torus against a tilted
     plane, with its special cases where the map keeps them.
   - **Affinely coaxial pairs, exact (jef):** when two faces are images
     of coaxial revolved surfaces (cylinder, cone, sphere, torus) under
     one affine map, their section is the image of the circles the
     coaxial pair gives (`coaxial_revolved_circles`), tangent contacts
     included. This is a test on the two surfaces. It applies to every
     such pair, cones and ellipsoids included, not only to tori.
   - **Every other curved pair with an elliptic torus** stays a named
     error, as an unscaled torus against a non-coaxial quadric does.
5. **No shared-map shortcut** (run 1's decision 5): sections are
   computed on the mapped surfaces, never by doing the boolean before the
   map. Decision 4's affinely coaxial test is allowed: it decides one
   pair's section, not the whole boolean. Regression tests scale only one
   operand wherever the pair allows it. Using the map in an oracle is
   allowed.
6. **STEP and OCP's pcurves (jef):** the only new entity forms are the
   rational B-spline surfaces for the cone and torus, which
   `step_reader.py` checks as it checks the ellipsoid's. Build a
   primitive in its principal frame where that keeps degenerate rows
   (the cone's apex) on a principal axis, as run 1 did for the sphere.
   If OCP's read-back still fails a cell because of its own pcurves, pin
   the cell on a new backlog entry with the measurements (pcurve
   deviation, volume error, map, shape). Don't write `PCURVE`s: they are
   the next item after this run.
7. **Order and deferral (R6):** the cone first, then the torus.
   - If the elliptic cone stalls before it works end to end (alone and
     minus an unscaled box: compile, `mesh()`, STEP with OCP's
     read-back, volume), stop and close `partial`.
   - If the torus stalls, close `partial` with the cone done. Say exactly
     where it stalled and what was tried. Control decides whether the
     elliptic torus leaves the beta.
   - Per-pair special cases that keep multiplying count as a stall.
8. **Tolerances:** no change to a global tolerance. A new constant is
   relative to a size or dimensionless, and recorded in
   `notes/tolerance-audit.md`. A failure seen at one scale is swept
   across scales before it's believed isolated.
9. **No regressions, on both suites, at every code commit:**
   - Record the base: `pytest`'s JUnit results and the grid runner's
     per-cell results, with the mesh check; 7016 passing cells.
   - Run both full suites at every code commit, and diff against the
     base with a script.
   - A change that breaks a test or cell that passed at the base is
     reverted or finished, never pinned.
   - After the last code change, run both full suites again. The docs
     commit holds no code or test changes.
10. **`tests/` is the contract.** Allowed changes to existing tests:
    - in `tests/grid_xfail.toml`, deleting lines whose cells pass, and
      re-pinning run 2 lines (decision 11), using `propose` and editing
      lines, never `pin` over the whole grid; no new lines for cells
      that passed at the base;
    - in `tests/grid_runner.py`, `propose_reason`'s rules for this run:
      dropping the run 2 reasons and adding decision 6's pcurve reason,
      and nothing else in the judge;
    - a test whose input is a named error only because it scales a cone
      or a torus (`test_non_uniform_scale`'s `MUST_ERROR`,
      `test_revolve`'s non-uniform-scale case, `test_boolean_transform`'s
      stretch tests) gets an input that stays a named error through this
      run: an oblique map of a cylinder, a scaled quadratic revolve
      (gap 3), or an elliptic torus against a crossing cylinder. Its
      error message isn't loosened;
    - tests in `test_boolean_transform` whose oracle failed only on a
      scaled cone or torus may start to run;
    - removing an xfail mark from a test that now passes.

    New tests are required, each at 3 scales, checking the solid count,
    OCP's read-back (valid, solid count), `mesh()` (watertight,
    manifold, outward) and a closed-form or OCP-built volume:
    - an elliptic cone alone, and against an unscaled box and an
      unscaled prism (union, difference, intersection), under decision
      2's three maps;
    - an elliptic cone cut by a plane through its apex, and by planes
      giving a parabola and a hyperbola;
    - an elliptic torus alone, and against an unscaled box (decision 4's
      marched plane), under the three maps;
    - affinely coaxial pairs (torus with cylinder, cone, sphere and
      torus), including a tangent `touch` contact;
    - an elliptic torus against an unscaled crossing cylinder, which
      stays a named error.

    Don't change any other assertion, tolerance, input, oracle or grid
    cell definition.
11. **The bar.**
    - All 216 clear overlaps of the run 2 cells pass. A cell re-pinned
      on decision 6's pcurve entry counts as failing.
    - The 492 other placements pass, or are re-pinned off gap 4 (G-6,
      G-7, G-8, decision 6's entry, or a new backlog entry with a
      minimal case).
    - No line in `tests/grid_xfail.toml` names gap 4.
12. **Time:** `pytest` and `pytest -m grid` each under 15 minutes in the
    container. Never mesh or run fewer cells to fit.

## Goal

### Step 0: the base

Record decision 9's base and both suites' run times. Break the 708 run 2
cells down by shape pair, placement and class, marking which need the
cone, the torus, decision 4's affinely coaxial rule, or both. Put the
counts in the summary.

### Step 1: the elliptic cone

The surface kind for the cone, with Rust tests (round trips, the
implicit equation at evaluated points, the apex and the seam) at 3
scales and decision 2's maps. Then the cone end to end (decision 7's
check), then decision 3's pairs and the cone's grid cells that need
nothing else. The spec gains the cone in `spec/geometry.md` §5 in the
same commit, recorded in `notes/spec-decisions.md`.

### Step 2: affinely coaxial pairs

Decision 4's rule for every revolved pair (cylinder, cone, sphere,
torus), with its tests, and the cells it unlocks that don't need the
torus.

### Step 3: the elliptic torus

The surface kind for the ring torus, with Rust tests as in step 1. Then
the torus end to end, the marched plane, the affinely coaxial torus
pairs, and the rest of the torus cells. Then decision 11's re-pins.

### Step 4: the docs

- `notes/remaining-work.md`: item 10 done (or partial, with what's
  left), gap 4 done in R6; the grid's counts regenerated with
  `grid_runner.py report`.
- `notes/grid-2026-12.md`: tables regenerated, with a dated note; the
  clear-overlap and other-placement percentages, with and without the
  backlog entries.
- `notes/state-2026-12.md`, `notes/coverage/02-primitives-transforms.md`
  and `03-surface-pairs.md`: the rows the cone, the torus and the
  affinely coaxial rule change.
- `spec/`: the cone and torus forms, the pairs, their meshing and STEP
  forms; `notes/spec-decisions.md`.
- `backlog.md`: anything new, decision 6's entry with its measurements.
- `AGENTS.md`: Status with the new counts.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test --release` | all pass (at least 266, plus the new ones) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings against the base |
| `cargo fmt --check` | clean |
| `maturin develop --release --features extension-module`, then `pytest` | 0 failed; under 15 minutes; every test passing at the base passes; skipped no higher than the base |
| `pytest -m grid` | 0 failed, with the mesh check; under 15 minutes; every cell passing at the base passes |
| the cone and torus end to end | decision 7's cases pass for each |
| run 2's clear overlaps | all 216 pass |
| run 2's other placements | pass, or re-pinned off gap 4 |
| `tests/grid_xfail.toml` | no line names gap 4 |
| maps | decision 2's three maps tested for the cone and the torus; the oblique error for cylinders unchanged |
| regression tests | decision 10's, at 3 scales, with OCP's read-back, `mesh()` and a volume |
| STEP | rational B-spline surfaces the only new forms; `step_reader.py` checks them; no `PCURVE`s |
| `git diff c01fd12 -- tests/` | existing files change only by decision 10's kinds of change |
| spec | the cone, torus, affinely coaxial rule, meshing and STEP in `spec/`, and `notes/spec-decisions.md`; any new constant in `notes/tolerance-audit.md` |
| per-commit checks | both suites ran at every code commit and after the last code change; the summary says so, or names the commits where they didn't and why |

The run is `done` if every check in the table passes. Otherwise it's
`partial`, with each remaining case, what was tried, and its cells in
the summary and `backlog.md`. Step 4 is required either way.

Also required:

- The end of the run follows `unsupervised-run`: a run summary in
  `notes/unsupervised-<date>-gap4-cone-torus.md` with a "For the
  catalog" section (the cone and torus forms, cells flipped by shape
  and class, re-pinned cells and their reasons, decision 6's
  measurements, before and after counts and percentages, run times,
  every mesher and STEP writer change), then `close-chunk` (its
  changelog entry names this goal), then `notify-jef`.
- Delete any scratch worktrees the run creates, or name them in the
  summary.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml`, `pyproject.toml` or
  `uv.lock`.** No new dependencies.
- **Out of scope:** STEP `PCURVE`s, horn and spindle tori, an elliptic
  torus against a curved surface that isn't affinely coaxial, knot
  manipulation, general or author-built NURBS, STEP import, oblique maps
  of cylinders and extrusions, gap 3, G-5, G-6, G-7, G-8's last cause,
  R7, R8a.
- Don't change an expectation in the table above to make it pass:
  changing one counts as not done.
- Stage paths explicitly; no `git commit -am`.
- Snapshot text and wiki pages are background. Where `~/wiki` disagrees
  with `spec/` or the code, say so in the summary and don't edit either.

## Hand-off (jef, on the host)

```sh
git -C ~/tools/control log --oneline -1   # the commit adding this goal
cp ~/tools/control/dispatch/jefscad/goal-2026-12-18-gap4-cone-torus.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. After the run, review
`agent/2026-12-18-gap4-cone-torus` in `~/src/jefscad` and merge it into
`dev` by PR.
