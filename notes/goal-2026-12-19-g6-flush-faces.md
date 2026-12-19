# Goal: jefscad's G-6, flush and stacked faces, to the ≥95% gate (order item 10c)

## Approval

Approved by jef, 2026-12-19, in a control session
(`dispatch/jefscad/goal-2026-12-19-g6-flush-faces.md`). Approval covers
this exact text.

**Base branch:** `dev` at or after `84edca5` (PR #31, the mesher causes).
Work on `agent/2026-12-19-g6-flush-faces`, branched from `dev`, and push
it there. Never merge, and never push to `dev` or `main`. Stop at once
and report `blocked` (the base or the container is wrong) if any of
these fails:

- `tests/test_mesher_causes.py` exists;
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
  sub-problem (one cause) means record it in `notes/` and `backlog.md`
  and move on to the next cause. If it blocks everything left, stop.
- If a usage-limit message appears, stop new work, commit, and close.

## Context

Read `AGENTS.md`, `notes/remaining-work.md` (order item 10c),
`backlog.md` (G-6, G-7, and "The 48 + 18 gap-1 re-pins on G-6"),
`notes/grid-2026-12.md`, `notes/r2-non-manifold-options.md` (why the
X-COPL-C cells are G-6's, not R2's), `spec/boolean-ops.md`,
`notes/spec-decisions.md`, `notes/tolerance-audit.md`, and the summaries
of the gap 4 runs (`notes/unsupervised-2026-12-18-gap4-*.md`) first.

The beta's gate on other placements is ≥95%. They pass 2783 of 3498
(79.6%). The 715 failures are all backlog:

- **G-6, 673 cells:** flush or stacked faces with curved outlines, in
  the coincident and touch placements. Bottoms flush
  (`box:ex-cubic:a-b:coincident:none`, `cylinder:cylinder:*:coincident:none`)
  or one shape stacked on the other (`cylinder:ex-arc:union:touch:none`,
  `ex-line:ex-quad:*:touch:none`). Of the 458 counted when G-6 was found:
  "cut pcurve leaves its face uv domain" 356, "open result: edge has 1
  coedges" 90, and a few "classification sample lies on the other
  solid's boundary", "Difference had no effect", "coedge pcurve is
  inconsistent". The backlog has these clues:
  - the flush caps' curved-outline pass misses short arc and rim pieces
    inside a cone's base (the gap-1 re-pins);
  - an `extrude` of an annulus (radii 0.25, 0.5) united with itself
    moved up 0.3 fails "open result" (a revolved tube passes: its walls
    are cylinders);
  - the stepped revolve scaled (1, 1.3, 0.7) and united with itself
    moved up 0.3 fails "open result": plane cuts across the mapped
    cylinder walls come out as sampled SSI pieces, not one ellipse.
- **G-7, 42 cells:** coincident quadratic or cubic extrusion walls
  (`ex-quad:ex-quad:union:same:none`), a named error today, "coincident
  walls with curved profiles are not implemented". Arc walls work.

The gate needs at least 3324 of 3498. Without G-7 that is at least 541
of G-6's 673 (80%); all of G-6 would give 3456 (98.8%), and G-6 and G-7
together 100%. The clear overlaps pass 1956 of 1956 and must stay there.

This is order item 10c, the last kernel item before the beta's docs
(R7), CI wheels (R8a) and the release (R8b).

## Decisions made in control (jef, 2026-12-19; don't reopen)

1. **Scope:** G-6's 673 cells to the gate, then the rest of G-6, then
   G-7, as far as the limits allow. The bar (decision 9) is the gate;
   everything past it is a stretch.
2. **One run, causes first.** Step 1 groups all 673 cells by root cause,
   not by message: run each, read its failure, and reduce each group to
   a minimal case (the smallest shapes, unscaled where the twin fails
   too). Then fix the causes **largest group first**, one commit and one
   regression test per cause. Look for causes G-6 shares across its
   messages (the flush-cap outline pass, plane cuts across mapped walls,
   coincident-face classification) before fixing each message alone.
3. **Exact results.** A flush or stacked face's outline is built from
   the operands' exact curves (lines, circles, ellipses, the extrusion
   profiles' own curves), not from sampled SSI pieces. A plane across an
   affinely mapped cylinder or cone wall gives the exact conic. Where a
   face pair can't be made exact within the run, the cell stays failing
   with a named error, never an approximation.
4. **G-7 (stretch, after G-6):** coincident quadratic or cubic extrusion
   walls get the same treatment as arc walls (the aligned coincident-face
   rule), exactly, from the profiles' own curves. If that needs more than
   the remaining budget, record what was learned in `backlog.md` and
   stop there; G-7 stays a named error.
5. **Tolerances:** no change to a global tolerance. A new constant is
   relative to a size or dimensionless, and recorded in
   `notes/tolerance-audit.md`. A failure seen at one scale is swept
   across 1e-3, 1 and 1e3 before it's believed isolated.
6. **No regressions, on both suites, at every code commit:**
   - record the base: `pytest`'s JUnit results, and the grid runner's
     per-cell results with the mesh check (7673 passing cells);
   - run both full suites at every code commit, and diff against the
     base with a script (the last run's `compare.py` or its equal);
   - a change that breaks a test or cell that passed at the base is
     reverted or finished, never pinned;
   - after the last code change, run both full suites again. The docs
     commit holds no code or test changes.
7. **`tests/` is the contract.** Allowed changes to existing tests:
   - in `tests/grid_xfail.toml`, deleting G-6's and G-7's lines when
     their cells pass; changing the reason of a line whose cell still
     fails to a new backlog entry, when step 1 shows its cause isn't
     G-6's; no new lines for cells that passed at the base;
   - removing an xfail mark from a test that now passes;
   - the stale comment in `tests/test_step_pcurves.py` saying
     `Node.faces()` can't describe an extruded full circle's wall: fix
     the comment only.

   New tests are required, one per cause, at 3 scales, from the minimal
   case. Each checks the solid count, the volume against the oracle,
   OCP's read-back (valid, solid count, volume), and `mesh()`
   (watertight, manifold, outward), with union, difference and
   intersection where they apply. Keep them lean (decision 10). Don't
   change any other assertion, tolerance, input, oracle or grid cell
   definition.
8. **The mesher and STEP stand as they are:** the grid's mesh check,
   the print-mesh tests, `BELOW_TARGET`, the quality checks and the STEP
   writer's pcurve rules are unchanged. A cell passes only with its mesh
   and its OCP read-back. `mesh_off` is reported before and after
   (median, 95th percentile, maximum), not gated.
9. **The bar:**
   - other placements ≥95% in the matrix (at least 3324 of 3498);
   - clear overlaps still 1956 of 1956;
   - every G-6 cell still failing is in a group in `backlog.md`, with
     its cause (or the best evidence for it), a minimal case and its
     cell count;
   - stretch: all 673 G-6 cells; then G-7's 42.
10. **Time:** `pytest` and `pytest -m grid` each under 15 minutes in the
    container, measured with nothing else running. `pytest -m grid` is
    at 757 s, and cells that start passing may take longer than they
    took to fail, so record the grid's time at every code commit. If
    either goes over, don't skip or shrink anything: record the times
    and close `partial`.
11. **The PR:** at the end, the run opens its PR with `gh`, from
    `agent/2026-12-19-g6-flush-faces` into `dev`:
    - the title is the run's one-line result;
    - the body is the run summary's opening and "Results" sections, with
      a link to the summary file;
    - it never merges and never runs `gh auth`.

    If `gh pr create` fails, record the error in the summary and in
    `notify-jef`'s message; jef opens the PR.

## Goal

### Step 0: the base

Record decision 6's base, both suites' run times, the grid's `mesh_off`
summary, and the counts by class (clear, other, out) and by reason.

### Step 1: G-6's causes

Group the 673 cells by root cause (decision 2): for each group, its
cell count, its messages, a minimal case at 3 scales, and the cause or
the best evidence for it. Write it to `notes/g6-causes.md` and commit it
before any fix. Say which groups together reach the gate.

### Step 2: the fixes, largest group first

One cause per commit, with its regression test, its spec change in
`spec/boolean-ops.md` (or the spec it belongs in) and
`notes/spec-decisions.md` in the same commit, and the grid's counts
after it in the commit body. Continue past the gate while the limits
allow (decision 1).

### Step 3: G-7 (stretch)

Only once G-6 is done or every G-6 group left has hit the stall rule,
and the limits allow: decision 4.

### Step 4: the docs

- `notes/remaining-work.md`: item 10c done (or partial, with what's
  left); the other placements' percentage; the grid's counts regenerated
  with `grid_runner.py report`.
- `notes/grid-2026-12.md`: tables regenerated, with a dated note, and
  the `mesh_off` summary before and after.
- `notes/state-2026-12.md`, `notes/coverage/`: the rows the fixes
  change.
- `backlog.md`: G-6 (and G-7) closed, or split into the groups left
  (decision 9); "The 48 + 18 gap-1 re-pins on G-6" closed or folded in;
  anything new.
- `AGENTS.md`: Status with the new counts.

### Step 5: the PR

After `close-chunk`, and before `notify-jef`: decision 11.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test --release` | all pass (at least 281, plus the new ones) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings against the base |
| `cargo fmt --check` | clean |
| `maturin develop --release --features extension-module`, then `pytest` | 0 failed; under 15 minutes; every test passing at the base passes; skipped no higher than the base |
| `pytest -m grid` | 0 failed, with the mesh check; under 15 minutes; every cell passing at the base passes |
| other placements | ≥95% in the matrix (at least 3324 of 3498) |
| clear overlaps | 1956 of 1956 |
| G-6 cells left | each in a `backlog.md` group with its cause or evidence, minimal case and count |
| step 1 | `notes/g6-causes.md` committed before the first fix |
| exactness | flush and stacked outlines from exact curves (decision 3); no sampled approximation added |
| regression tests | one per cause, at 3 scales, with the oracle, OCP's read-back and `mesh()` |
| `git diff <base> -- tests/` | existing files change only by decision 7's kinds of change |
| spec | each kernel change in `spec/` and `notes/spec-decisions.md`; any new constant in `notes/tolerance-audit.md` |
| per-commit checks | both suites ran at every code commit and after the last code change; the summary says so, or names the commits where they didn't and why |
| the PR | opened by the run with `gh`, or the error recorded |

The run is `done` if every check in the table passes; the stretch
(all of G-6, G-7) doesn't decide it. Otherwise it's `partial`, with each
remaining group, what was tried, and its cells in the summary and
`backlog.md`. Step 4 is required either way.

Also required:

- The end of the run follows `unsupervised-run`: a run summary in
  `notes/unsupervised-<date>-g6-flush-faces.md` with a "For the catalog"
  section (each group's cause, fix and cell count; which messages shared
  a cause; how far the stretch got; before and after counts and
  percentages by class; the `mesh_off` summary; run times; every kernel
  and API change), then `close-chunk` (its changelog entry names this
  goal), then step 5, then `notify-jef` with the PR's URL.
- Delete every worktree the run creates at the close, its own checkout
  and scratch directories included, or name in the summary each one
  left and why. Say which were deleted in the past tense, after doing it.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml`, `pyproject.toml`,
  `uv.lock` or `Cargo.toml`'s dependencies.**
- **Out of scope:** gap 3 (the general `Revolution` surface), horn and
  spindle tori, the extrusion × torus cells out of the matrix, the
  three-way vertex placement, the export time of fitted pcurves, the
  print-quality refinement items, the crossing tool touching a wall's
  apex, R7, R8a.
- Don't change an expectation in the table above to make it pass:
  changing one counts as not done.
- Stage paths explicitly; no `git commit -am`.
- Snapshot text and wiki pages are background. Where `~/wiki` disagrees
  with `spec/` or the code, say so in the summary and don't edit either.

## Hand-off (jef, on the host)

```sh
git -C ~/tools/control log --oneline -1   # the commit adding this goal
cp ~/tools/control/dispatch/jefscad/goal-2026-12-19-g6-flush-faces.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. After the run, review the PR it opened
(or open one from `agent/2026-12-19-g6-flush-faces` if it couldn't) in
`~/src/jefscad`, and merge it into `dev`.
