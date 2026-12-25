# Goal: jefscad's gap 2, a torus against a tilted plane

## Approval

Approved by jef, 2026-12-17, in a control session
(`dispatch/jefscad/goal-2026-12-17-gap2-torus-plane.md`). Approval
covers this exact text.

**Base branch:** `dev` at or after `986a569` (PR #24, gap 1). Work on
`agent/2026-12-17-gap2-torus-plane`, branched from `dev`, and push it
there. Never merge, and never push to `dev` or `main`. If
`tests/test_gap1_extrusion.py` is missing or `python -c "import OCP"`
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

Read `AGENTS.md`, `notes/remaining-work.md` ("Supported matrix (R6)" and
order item 8), `notes/coverage/01-paths-to-surfaces.md` (P-AR-RV) and
`03-surface-pairs.md`, `notes/unsupervised-2026-12-17-gap1-extrusion.md`
and `notes/unsupervised-2026-12-17-r3-tangency.md` (their method and
lessons), `notes/tolerance-audit.md`, and `notes/grid-2026-12.md`
("Reading and maintaining it") first.

Gap 2 is in the beta's supported matrix (R6, decided 2026-12-15): a
torus (an arc revolved off its axis, convex or concave) against a plane
that is neither perpendicular to its axis nor through it. Today that's
the named error "a plane cuts a torus only when …". A torus against a
non-coaxial cylinder, cone, sphere or torus stays a named error. The
grid pins 88 cells on gap 2: 64 clear overlaps and 24 other placements.

The section is a quartic (a spiric section). Its special cases are the
ones R3 taught the kernel to handle: a plane tangent to the torus at a
point or along a circle, and the bitangent plane, whose section is two
Villarceau circles crossing at two points of tangency.

## Decisions made in control (jef, 2026-12-17; don't reopen)

1. **Scope:** gap 2 as R6 defines it. Out: a torus against a
   non-coaxial cylinder, cone, sphere or torus (stays a named error),
   extrusion × torus (stays a named error), gaps 3 and 4, G-5, G-6,
   G-7, the gap 1 run's backlog entries, R8a, new STEP entity types.
2. **The bar is the beta's:** all 64 clear-overlap cells pass. The 24
   other-placement cells pass, or are re-pinned with a reason naming
   what they wait on (R2's fallback, G-6, G-7 or a new backlog entry),
   never gap 2. No cell may stay pinned on gap 2.
3. **The section:** the existing numeric section march, exported as
   `INTERSECTION_CURVE` (gap 5). An exact form (e.g. Villarceau
   circles as circles) is allowed only where it's cheap and tested; it
   isn't required. The spec gains the pair in the same commit as its
   code, recorded in `notes/spec-decisions.md`.
4. **The special cases are tested, not left to luck:** the bitangent
   plane (Villarceau), a plane tangent along the outer and inner
   equators' parallels, and a plane tangent at a single point, each at
   3 scales. Each passes, or ends on a named error that is recorded in
   the summary and `backlog.md` with its minimal case. None may end
   on "open result".
5. **Tolerances:** no change to a global tolerance. A new constant is
   relative to a size or dimensionless, and recorded in
   `notes/tolerance-audit.md`. A failure seen at one scale is swept
   across scales before it's believed isolated.
6. **The mesher and the STEP writer may change only where the new
   section needs it,** each change with a test and named in the
   summary. No new STEP entity types.
7. **No regressions, on both suites, at every code commit,** as in the
   last three runs: record the base (`pytest`'s JUnit results, the grid
   runner's per-cell results; 6327 passing cells), run both full suites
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
   - `test_revolve::test_tilted_plane_through_a_torus_is_a_named_error`
     gets a new input once gap 2 makes its input work: a torus against
     a non-coaxial cylinder, which stays a named error through the
     beta;
   - in `test_boolean_errors.py`, `failure()` also catches
     `ValueError` (jef, 2026-12-17), and the two skipped
     operand-context tests get an extrusion × torus input and its
     expected spans.

   New tests are allowed: decision 4's cases, and a regression test per
   kind of torus (convex, concave), each checking the solid count, OCP's
   read-back (valid, solid count), `mesh()` succeeding, and a closed-form
   or inclusion–exclusion volume at 3 scales. Don't change any other
   assertion, tolerance, input, oracle or grid cell definition.

## Goal

### Step 0: the base

Record decision 7's base. Break gap 2's 88 cells down by tool, torus
kind and transform, with the counts in the summary.

### Step 1: the general tilted plane

A plane cutting the torus in one or two closed curves, away from
tangency. Then the cells that need nothing else.

### Step 2: the special cases

Decision 4's cases, each with its test. Then the rest of the 64 clear
overlaps, and the 24 other placements (decision 2).

### Step 3: the docs

- `notes/remaining-work.md`: gap 2 to Completed (or partial, with what's
  left); item 8 done; the grid's counts regenerated with
  `grid_runner.py report`.
- `notes/grid-2026-12.md`: tables regenerated, with a dated note; the
  clear-overlap and other-placement percentages.
- `notes/state-2026-12.md` and `notes/coverage/`: the torus rows to
  match.
- `backlog.md`: anything new.
- `AGENTS.md`: Status with the new counts.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test --release` | all pass (at least 252, plus the new ones) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings against the base |
| `cargo fmt --check` | clean |
| `maturin develop --release --features extension-module`, then `pytest` | 0 failed; under 10 minutes; every test passing at the base passes; skipped no higher than the base |
| `pytest -m grid` | 0 failed; every cell passing at the base passes; passed at least 6327 + 64 |
| gap 2's cells | all 64 clear overlaps pass; no line names gap 2 |
| special cases | decision 4's, each passing or on a recorded named error; none on "open result" |
| torus × non-coaxial quadric | still a named error, with a test |
| regression tests | per torus kind, with OCP read-back, `mesh()` and a volume at 3 scales |
| `git diff 986a569 -- tests/` | existing files change only by decision 9's kinds of change |
| spec | the new pair and `notes/spec-decisions.md`; any new constant in `notes/tolerance-audit.md` |
| per-commit checks | both suites ran at every code commit; the summary says so, or names the commits where they didn't and why |

The run is `done` if all of gap 2's clear-overlap cells pass, none of
its cells stays pinned on gap 2, and decision 4's cases are tested.
Otherwise it's `partial`, with each remaining case, what was tried, and
its cells in the summary and `backlog.md`. Step 3 is required either
way.

Also required:

- The end of the run follows `unsupervised-run`: a run summary in
  `notes/unsupervised-<date>-gap2-torus-plane.md` with a "For the
  catalog" section (cells flipped, re-pinned cells and their reasons,
  the special cases' outcomes, before and after counts, the
  clear-overlap and other-placement percentages, any mesher or STEP
  writer change), then `close-chunk` (its changelog entry names this
  goal), then `notify-jef`.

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
cp ~/tools/control/dispatch/jefscad/goal-2026-12-17-gap2-torus-plane.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. After the run, review
`agent/2026-12-17-gap2-torus-plane` in `~/src/jefscad` and merge it
into `dev` by PR.
