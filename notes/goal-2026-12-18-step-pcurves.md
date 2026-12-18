# Goal: jefscad's STEP pcurves (G-5)

## Approval

Approved by jef, 2026-12-18, in a control session
(`dispatch/jefscad/goal-2026-12-18-step-pcurves.md`). Approval covers
this exact text.

**Base branch:** `dev` at or after `e43ce26` (PR #28, gap 4 run 2), with
jef's `jef/add-gh` merged: `agentkit.toml` lists `"gh"` in `extras`, and
the container was rebuilt from it. Work on
`agent/2026-12-18-step-pcurves`, branched from `dev`, and push it there.
Never merge, and never push to `dev` or `main`. Stop at once and report
`blocked` (the base or the container is wrong) if any of these fails:

- `tests/test_gap4_cone_torus.py` exists;
- `python -c "import OCP"` works in the project's venv;
- `grep '"gh"' agentkit.toml` matches;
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
  everything left, stop.
- If a usage-limit message appears, stop new work, commit, and close.

## Context

Read `AGENTS.md`, `notes/remaining-work.md` ("Beta release", "Suggested
order"), `backlog.md` (G-5 under "From the intersection-curve export
run", the first entry of "From the gap-4 ellipsoid run", the slow reader
and decision 6's entry under "From the gap-4 cone and torus run"),
`notes/coverage/04-edges-pcurves.md`, `notes/spec-decisions.md` (the
`INTERSECTION_CURVE` fit, the declared uncertainty, the NURBS surface
kind), `spec/meshing-export.md` §6, `notes/step-validation.md`,
`notes/unsupervised-2026-12-15-intersection-curve-export.md` and
`notes/unsupervised-2026-12-18-gap4-cone-torus.md` (method and lessons),
`notes/tolerance-audit.md`, and `notes/grid-2026-12.md` first.

jefscad's STEP files carry no pcurves: every reader rebuilds each edge's
curve in each face's parameters by projection. OCP does that badly near
a sphere's pole. That is backlog G-5: 24 clear-overlap grid cells
(`sphere:sphere:*:overlap:none|rotate`, and with `rv-arc-on`) read back
up to 2.8e-5 off their closed-form volume, over the 1e-6 bar, though
every vertex is exact to 1e-16. On the B-spline form of a revolved
ellipsoid under a rotation then a scale, OCP's projected pcurves stray
8e-3 and its volume reads 5e-5 to 9e-5 off (gap 4 run 1). The kernel
already holds an exact pcurve for every edge on every face (`Curve2`, in
the kernel's uv); the file just doesn't write them.

The beta (control, 2026-12-18) needs 100% of the clear overlaps in the
matrix. 27 are left: G-5's 24 and G-8's 3. This is order item 10a; 10b
is G-8's mesher causes and 10c is G-6, to the ≥95% gate on other
placements (jef, 2026-12-18), both before R7.

**The `gh` extra (new for this run).** jef added `gh` to `agentkit.toml`'s
extras on `jef/add-gh` and merged it into `dev`, so this container has
`gh` through agent-kit's wrapper. The wrapper supplies the repo's PAT for
each call, and it refuses `gh auth` and `gh pr merge`. This run opens its
own PR (step 6). Before this, jef opened each PR by hand and pasted the
summary in.

## Decisions made in control (jef, 2026-12-18; don't reopen)

1. **Every edge carries a pcurve on each of its faces** (jef), planes
   included, as OCP's own writer does:
   - an edge is written as a `SURFACE_CURVE` with master representation
     `.CURVE_3D.`, its 3D curve as today, and one `PCURVE` per face;
   - a seam edge, used twice by one face, is a `SEAM_CURVE` with both
     sides' pcurves;
   - a numeric edge stays an `INTERSECTION_CURVE` with its fitted 3D
     B-spline, and its associated geometry becomes the two faces'
     `PCURVE`s in place of the bare surfaces;
   - degenerate edges (poles, apexes) stay as they are written today,
     unless a reader needs otherwise, which the summary must show.
2. **A pcurve's form.** It is written in the face surface's STEP
   parameters: ISO 10303-42's parameterization for each analytic surface
   (plane, cylinder, cone, sphere, torus, and how the extrusion walls are
   written), and the B-spline surface's own (s, t).
   - Where the kernel's pcurve maps to those parameters exactly as a
     line, circle, ellipse or one-span B-spline, write that, exactly.
   - Otherwise (a numeric pcurve, an ellipse section on a sphere, every
     pcurve on a B-spline surface, whose (s, t) are a nonlinear
     reparameterization of the kernel's uv), fit a 2D B-spline in the
     file only, as gap 5 fits 3D edges. The surface evaluated along the
     fitted pcurve must lie within half the declared uncertainty of the
     edge's 3D curve, checked by sampling at export. More than 1000
     control points is a named error, never a looser fit.
   - The kernel stores no approximate curve.
3. **Probe first, and the stop rule (jef).** Before writing the
   exporter, write pcurves for G-5's lens
   (`sphere:sphere:intersection:overlap:none`) by the smallest means that
   works, and read it back through OCP. If OCP's volume isn't within the
   1e-6 bar, find out whether OCP used the written pcurves (its edges'
   pcurves against those written, through its API). If OCP ignores or
   rebuilds them, stop: commit the probe and its measurements in
   `notes/`, close `blocked`, and say what was measured. Control decides
   G-5's route.
4. **The bar:**
   - G-5's 24 cells pass, and their lines leave `tests/grid_xfail.toml`;
   - run 1's revolved ellipsoid under rotate-then-scale, cut by the prism
     (the backlog's measured case), reads back within 1e-5 of the closed
     form;
   - every corpus part and grid cell that passed at the base still
     passes.
5. **The in-repo reader** (`step_reader.py`) reads the pcurves. For every
   edge on every face it checks that the surface along the pcurve lies
   within the declared uncertainty of the 3D curve, a check no weaker
   than its present projection. It uses the pcurves in place of
   projecting where that's faster. Measure the slow cases again (the
   torus alone took 4 s, a marched torus section 137 s).
6. **The three-way vertex placement is a stretch:** only after the bar
   is met and only if time is left. Solve a vertex where three surfaces
   meet (Newton on their implicit equations from the snapped point) so
   it lies on all three within the fit tolerance. The declared
   uncertainty stays `1e-6 × L`: tightening it is control's decision.
7. **Tolerances:** no change to a global tolerance. A new constant is
   relative to a size or dimensionless, and recorded in
   `notes/tolerance-audit.md`. A failure seen at one scale is swept
   across scales before it's believed isolated.
8. **No regressions, on both suites, at every code commit:**
   - record the base: `pytest`'s JUnit results, and the grid runner's
     per-cell results with the mesh check (7646 passing cells);
   - run both full suites at every code commit, and diff against the
     base with a script;
   - a change that breaks a test or cell that passed at the base is
     reverted or finished, never pinned;
   - after the last code change, run both full suites again. The docs
     commit holds no code or test changes.
9. **`tests/` is the contract.** Allowed changes to existing tests:
   - in `tests/grid_xfail.toml`, deleting G-5's lines when their cells
     pass;
   - `step_reader.py`: decision 5;
   - an assertion that names the STEP entity form of an edge (a bare
     curve under `EDGE_CURVE`, or an `INTERSECTION_CURVE`'s bare
     surfaces) may change to decision 1's form, and nothing else in it;
   - a test that ran the reader on only some cases for its speed
     (`test_gap4_cone_torus.py`) may run it on more;
   - removing an xfail mark from a test that now passes.

   New tests are required, each at 3 scales, reading back through OCP
   and `step_reader.py`:
   - a part per surface kind (plane, cylinder, cone, sphere, torus, the
     extrusion walls, and the B-spline surface from each source), with
     its pcurves checked;
   - a seam edge;
   - G-5's lens;
   - decision 4's revolved ellipsoid.

   Don't change any other assertion, tolerance, input, oracle or grid
   cell definition.
10. **Time:** `pytest` and `pytest -m grid` each under 15 minutes in the
    container, both measured. Every grid cell exports, so pcurves add to
    the grid's time. If either suite goes over 15 minutes, don't skip or
    shrink anything: record the times and close `partial` with them.
11. **The PR (new):** at the end, the run opens its PR with `gh`, from
    `agent/2026-12-18-step-pcurves` into `dev`:
    - the title is the run's one-line result;
    - the body is the run summary's opening and "Results" sections, with
      a link to the summary file;
    - it never merges (the wrapper refuses that anyway), and never runs
      `gh auth`.

    If `gh pr create` fails (for example, the PAT lacks *Pull requests:
    read and write*), don't retry in a loop. Record the error in the
    summary and in `notify-jef`'s message; jef opens the PR as before.
    The run's status doesn't depend on this.

## Goal

### Step 0: the base

Record decision 8's base and both suites' run times. List G-5's cells,
with OCP's volume error for each.

### Step 1: the probe

Decision 3's probe and its measurements, in `notes/`. If the stop rule
holds, stop there.

### Step 2: pcurves on the analytic surfaces

Decision 1's forms for planes, cylinders, cones, spheres, tori and the
extrusion walls, with decision 2's exact and fitted pcurves, seams
included. The corpus and G-5's cells through OCP. The spec gains the
form in `spec/meshing-export.md` §6 in the same commit, recorded in
`notes/spec-decisions.md`.

### Step 3: pcurves on the B-spline surfaces

Fitted pcurves in (s, t) for the ellipsoid, the elliptic cone and the
elliptic torus, and decision 4's revolved ellipsoid.

### Step 4: the reader

Decision 5, with the reader's times before and after.

### Step 5: the docs

- `notes/remaining-work.md`:
  - G-5 done; order item 10a done (or partial, with what's left);
  - the order after it as control set it (2026-12-18): 10b, G-8's
    mesher causes (its last cause, meshing crossing cylinders of
    different radii, two-face slivers, a torus cut near a tangent
    plane); 10c, G-6 to the ≥95% gate on other placements; then R7,
    R8a (with a fast/full test split for CI), R8b;
  - "Beta release" decision 4: "≥95% is reported from it" becomes
    "≥95% is reported from it, and gates the release (control, jef,
    2026-12-18)";
  - the grid's counts regenerated with `grid_runner.py report`.
- `notes/grid-2026-12.md`: tables regenerated, with a dated note.
- `notes/coverage/04-edges-pcurves.md`: the STEP form table.
- `notes/state-2026-12.md`, `notes/step-validation.md`: the rows the
  pcurves change.
- `backlog.md`: G-5 closed or updated; run 1's pcurve entry and the
  slow reader closed or updated; anything new.
- `AGENTS.md`, for the `gh` extra:
  - the `agentkit.toml` line names the extras;
  - "Git": work reaches `dev` by a PR that the run opens with `gh`
    (through the wrapper, with the repo's PAT, which needs *Pull
    requests: read and write*), and jef reviews and merges it. Agents
    never merge and never run `gh auth`.

  Then the Status, with the new counts. Fix anything else in the repo's
  docs that says jef opens the PR.

### Step 6: the PR

After `close-chunk`, and before `notify-jef`: decision 11.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test --release` | all pass (at least 273, plus the new ones) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings against the base |
| `cargo fmt --check` | clean |
| `maturin develop --release --features extension-module`, then `pytest` | 0 failed; under 15 minutes; every test passing at the base passes; skipped no higher than the base |
| `pytest -m grid` | 0 failed, with the mesh check; under 15 minutes; every cell passing at the base passes |
| G-5 | all 24 cells pass; no line names G-5 |
| the revolved ellipsoid | within 1e-5 of the closed form through OCP |
| STEP form | every edge with a pcurve on each face, as decision 1; fitted pcurves within half the declared uncertainty; the kernel stores no approximation |
| the reader | checks every pcurve; the slow cases' times before and after |
| regression tests | decision 9's, at 3 scales, through OCP and the reader |
| `git diff <base> -- tests/` | existing files change only by decision 9's kinds of change |
| spec | `spec/meshing-export.md` §6 and `notes/spec-decisions.md`; any new constant in `notes/tolerance-audit.md` |
| docs | step 5's, the beta order and the `gh` notes included |
| per-commit checks | both suites ran at every code commit and after the last code change; the summary says so, or names the commits where they didn't and why |
| the PR | opened by the run with `gh`, or the error recorded (decision 11) |

The run is `done` if every check in the table passes. It's `blocked` if
decision 3's stop rule holds. Otherwise it's `partial`, with each
remaining case, what was tried, and its cells in the summary and
`backlog.md`. Step 5 is required unless the run is `blocked`.

Also required:

- The end of the run follows `unsupervised-run`: a run summary in
  `notes/unsupervised-<date>-step-pcurves.md` with a "For the catalog"
  section (the pcurve forms per surface, exact and fitted counts, the
  probe's result, G-5's cells, before and after counts and percentages,
  run times, the reader's times, every STEP writer and reader change,
  whether `gh pr create` worked), then `close-chunk` (its changelog
  entry names this goal), then step 6, then `notify-jef` with the PR's
  URL.
- Delete any scratch worktrees the run creates, or name them in the
  summary.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml`, `pyproject.toml` or
  `uv.lock`.** No new dependencies.
- **Out of scope:** G-6, G-7, G-8, tightening the declared uncertainty,
  STEP import, new surface or curve kinds in the kernel, the mesher
  (except where a test shows a pcurve change broke it), R7, R8a.
- Don't change an expectation in the table above to make it pass:
  changing one counts as not done.
- Stage paths explicitly; no `git commit -am`.
- Snapshot text and wiki pages are background. Where `~/wiki` disagrees
  with `spec/` or the code, say so in the summary and don't edit either.

## Hand-off (jef, on the host)

First, the `gh` extra on `jef/add-gh` (once):

1. The PAT at `~/.config/jef/jefscad-pat` needs *Pull requests: read and
   write* on `jefwagner/jefscad`. Edit the token's permissions on GitHub
   if it lacks them.
2. On `jef/add-gh`: `extras = ["python-notebook", "rust", "gh"]` in
   `agentkit.toml`; `agentkit render`; commit the toml and
   `.devcontainer/`; merge into `dev`.
3. Bring `~/projects/jefscad` to that `dev`, then `agentkit up --rebuild
   ~/projects/jefscad`. In the container, `command -v gh` should print
   `/usr/local/bin/gh`, and `gh auth status` should be refused.

Then the run:

```sh
git -C ~/tools/control log --oneline -1   # the commit adding this goal
cp ~/tools/control/dispatch/jefscad/goal-2026-12-18-step-pcurves.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. After the run, review the PR it opened
(or open one from `agent/2026-12-18-step-pcurves` if it couldn't) in
`~/src/jefscad`, and merge it into `dev`.
