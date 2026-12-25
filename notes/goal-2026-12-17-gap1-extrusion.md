# Goal: jefscad's gap 1, extrusion × cylinder, cone and sphere

## Approval

Approved by jef, 2026-12-17, in a control session
(`dispatch/jefscad/goal-2026-12-17-gap1-extrusion.md`). Approval covers
this exact text.

**Base branch:** `dev` at or after `e6a4546` (PR #23, R3). Work on
`agent/2026-12-17-gap1-extrusion`, branched from `dev`, and push it
there. Never merge, and never push to `dev` or `main`. If
`tests/test_r3_tangency.py` is missing or `python -c "import OCP"` fails
in the project's venv, stop at once and report `blocked`: the base or
the container is wrong.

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

Read `AGENTS.md`, `notes/remaining-work.md` ("Supported matrix (R6)" and
order item 7), `notes/coverage/03-surface-pairs.md` ("Everything with
Extrusion"), `notes/unsupervised-2026-12-17-r3-tangency.md` (its method
and lessons), `notes/unsupervised-2026-12-15-intersection-curve-export.md`
(how numeric sections export), `backlog.md` "From the R3 tangency run",
`notes/tolerance-audit.md`, and `notes/grid-2026-12.md` ("Reading and
maintaining it") first.

Gap 1 is in the beta's supported matrix (R6, decided 2026-12-15): curved
extrusion walls (arc, elliptical, quadratic and cubic Bézier profiles)
against cylinders, cones and spheres, and extrusions whose directions
cross. Today every one of these is "boolean: unsupported surface pair".
Extrusion × torus stays a named error. The grid pins 564 cells on gap 1:
348 clear overlaps and 216 other placements.

## Decisions made in control (jef, 2026-12-17; don't reopen)

1. **Scope:** gap 1 as R6 defines it, plus two loose ends from R3 (step
   0). Out: extrusion × torus (stays a named error), gaps 2, 3 and 4,
   G-5, G-6, G-7, R8a, new STEP entity types.
2. **The bar is the beta's:** every one of gap 1's 348 clear-overlap
   cells passes. Its 216 other-placement cells pass, or are re-pinned
   with a reason naming what they wait on (R2's fallback, G-6, G-7 or a
   new backlog entry), never gap 1. No cell may stay pinned on gap 1.
3. **The order:** arc walls first (an arc wall is a cylinder, so it
   reuses the quadric × quadric code), then elliptical walls (an
   elliptic cylinder), then quadratic and cubic Bézier walls, then
   crossing extrusions. Each kind is closed (its cells pass, its tests
   added) before the next starts.
4. **Exact where it's cheap, numeric otherwise:** an arc wall against a
   quadric uses the existing analytic or numeric quadric sections; the
   other kinds use the existing numeric section march and export as
   `INTERSECTION_CURVE` (gap 5). The spec gains each new pair in the
   same commit as its code, recorded in `notes/spec-decisions.md`.
5. **Tolerances:** no change to a global tolerance. A new constant is
   relative to a size or dimensionless (R3's lesson), and recorded in
   `notes/tolerance-audit.md`. A failure seen at one scale is swept
   across scales before it's believed isolated.
6. **The mesher and the STEP writer may change only where a new section
   needs it,** each change with a test and named in the summary. No new
   STEP entity types.
7. **No regressions, on both suites, at every code commit,** as in the
   R2 and R3 runs: record the base (`pytest`'s JUnit results, the grid
   runner's per-cell results; 5825 passing cells), run both full suites
   at every code commit, and diff against the base with a script. A
   change that breaks a test or cell that passed at the base is reverted
   or finished, never pinned.
8. **The xfail file is the scoreboard:** delete lines when their cells
   pass; use `propose` and edit lines, never `pin` over the whole grid.
   No new lines for cells that passed at the base.
9. **`tests/` is the contract.** Allowed changes to existing tests:
   - in `tests/grid_xfail.toml`, decision 8's edits and decision 2's
     re-pins;
   - removing an xfail mark from a test that now passes;
   - in `test_boolean_errors`, the two skipped operand-context tests
     (`test_classification_failure_names_operation_and_operands`,
     `test_uv_domain_failure_has_operand_context`) get a new input and
     its expected spans, and in `test_ellipse_pairs`,
     `test_unsupported_pair_is_a_clear_error` gets a new input when
     gap 1 makes its input work. Each new input is a pair that stays a
     named error through the beta: extrusion × torus, or a quadratic or
     cubic revolve (gap 3). If no such input produces a test's error,
     the test stays skipped with that reason, and the summary says so.

   New tests are allowed: a regression test per kind of wall, each
   checking the solid count, OCP's read-back (valid, solid count) and a
   closed-form or inclusion–exclusion volume at 3 scales. Don't change
   any other assertion, tolerance, input, oracle or grid cell definition.

## Goal

### Step 0: the base and R3's loose ends

Record decision 7's base. Break gap 1's 564 cells down by wall kind
(arc, elliptical, Bézier, crossing) and by surface (cylinder, cone,
sphere), with the counts in the summary. Then:
- the two `test_boolean_errors` tests (decision 9);
- `spec/boolean-ops.md` §3.2: the sentence calling a section tangent to
  a sphere's equator or seam meridian unsupported says instead what is
  tested (`test_curved_curved[ball-hole-x-tangent-to-equator]`,
  `[ball-hole-z-tangent-to-seam]`, 3 scales), and what isn't.

### Step 1: arc walls × cylinder, cone and sphere

### Step 2: elliptical walls × cylinder, cone and sphere

### Step 3: quadratic and cubic Bézier walls × cylinder, cone and sphere

### Step 4: extrusions whose directions cross

Every pair of wall kinds, including line-profile walls against curved
ones where that's still unsupported.

### Step 5: the docs

- `notes/remaining-work.md`: gap 1 to Completed (or partial, with what's
  left); item 7 done; the grid's counts regenerated with
  `grid_runner.py report`; both R3 backlog items closed.
- `notes/grid-2026-12.md`: tables regenerated, with a dated note; the
  clear-overlap and other-placement percentages.
- `notes/state-2026-12.md` §3 and `notes/coverage/03-surface-pairs.md`:
  S-EX-CY / CO / SP and S-EX-EX to match.
- `backlog.md`: anything new.
- `AGENTS.md`: Status with the new counts.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test --release` | all pass (at least 251, plus the new ones) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings against the base |
| `cargo fmt --check` | clean |
| `maturin develop --release --features extension-module`, then `pytest` | 0 failed; under 10 minutes; every test passing at the base passes; skipped no higher than the base, except as decision 9 allows |
| `pytest -m grid` | 0 failed; every cell passing at the base passes; passed at least 5825 + 348 |
| gap 1's cells | all 348 clear overlaps pass; no line names gap 1 |
| extrusion × torus | still a named error, with a test |
| regression tests | at least one per wall kind and for crossing extrusions, with OCP read-back and a volume at 3 scales |
| `git diff e6a4546 -- tests/` | existing files change only by decision 9's kinds of change |
| spec | each new pair, §3.2's sentence, and `notes/spec-decisions.md`; any new constant in `notes/tolerance-audit.md` |
| per-commit checks | both suites ran at every code commit; the summary says so, or names the commits where they didn't and why |

The run is `done` if all of gap 1's clear-overlap cells pass and none of
its cells stays pinned on gap 1. Otherwise it's `partial`, with each
remaining kind, what was tried, and its cells in the summary and
`backlog.md`. Step 5 is required either way.

Also required:

- The end of the run follows `unsupervised-run`: a run summary in
  `notes/unsupervised-<date>-gap1-extrusion.md` with a "For the catalog"
  section (cells flipped per wall kind and surface, re-pinned cells and
  their reasons, before and after counts, the clear-overlap and
  other-placement percentages, any mesher or STEP writer change), then
  `close-chunk` (its changelog entry names this goal), then
  `notify-jef`.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml`, `pyproject.toml` or
  `uv.lock`.**
- **Out of scope:** decision 1's list.
- Don't change an expectation in the table above to make it pass:
  changing one counts as not done.
- Stage paths explicitly; no `git commit -am`.
- Snapshot text and wiki pages are background. Where `~/wiki` disagrees
  with `spec/` or the code, say so in the summary and don't edit either.

## Hand-off (jef, on the host)

```sh
git -C ~/tools/control log --oneline -1   # the commit adding this goal
cp ~/tools/control/dispatch/jefscad/goal-2026-12-17-gap1-extrusion.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. After the run, review
`agent/2026-12-17-gap1-extrusion` in `~/src/jefscad` and merge it into
`dev` by PR.
