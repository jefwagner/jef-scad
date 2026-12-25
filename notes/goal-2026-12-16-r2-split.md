# Goal: jefscad's R2, split non-manifold results

## Approval

Approved by jef, 2026-12-16, in a control session
(`dispatch/jefscad/goal-2026-12-16-r2-split.md`). Approval covers this
exact text.

**Base branch:** `dev` at or after `48915a7` (PR #21, R2's policy). Work
on `agent/2026-12-16-r2-split`, branched from `dev`, and push it there.
Never merge, and never push to `dev` or `main`. If
`notes/r2-non-manifold-options.md` is missing, `spec/boolean-ops.md` §7.5
doesn't state the split policy, or `python -c "import OCP"` fails in the
project's venv, stop at once and report `blocked`: the base or the
container is wrong.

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

Read `AGENTS.md`, `notes/r2-non-manifold-options.md` (the whole note:
it is this goal's design), `spec/boolean-ops.md` §7.5 and §7.1,
`notes/spec-decisions.md`'s R2 entry,
`notes/unsupervised-2026-12-16-grid-kernel-bugs.md`, and
`notes/grid-2026-12.md` ("Reading and maintaining it") first.

R2's policy was decided by jef on 2026-12-16 (PR #21): a result that
touches itself or another solid along a curve or at a point is returned
as manifold solids that share geometry but not topology. An edge used by
2k faces becomes k edges, paired by the faces' radial order about it.
Loops that touch at a point get coincident but distinct vertices. Where
the faces can't be paired unambiguously, the kernel fails with a named
"non-manifold result" error giving the contact's location, never "open
result".

The note's probes found that contact *between the operands* already
works. What fails is contact the operation's own cuts create, in four
kinds, each with a minimal example in the note:

1. **A difference leaves two pieces touching along a curve** ("edge has
   4 coedges", or 3 under rotation): 16 X-COCY grid cells, and the two
   sweep wedges `test_sweeps_cut_through_the_axis_at_other_angles[{cone,sphere}-x<0-1.83]`.
2. **A difference leaves one solid touching itself along a curve:** the
   same mechanism as kind 1.
3. **A tangent contact cuts the other operand's face:** 7 X-KISS grid
   cells, `union:touch` with `rv-arc-off`. Pairing may be ambiguous
   here (faces tangent along the contact).
4. **A face whose loops touch at a point** ("face loops 0 and 1
   intersect", from the mesher):
   `test_coincident[cylinder-in-cylinder-{difference,union}]` × 3 scales.

## Decisions made in control (jef, 2026-12-16; don't reopen)

1. **Scope is §7.5's split policy for kinds 1–4, and its fallback.**
   Also re-tag the 7 X-COPL-C cells pinned on R2: they are the curved
   coplanar merge, not R2 (the note). Out: R3, G-5, G-6, G-7, gaps 1,
   2 and 4, the developed-chart mesher walk, R8a, STEP changes.
2. **The policy is fixed.** The spec may gain detail the implementation
   needs (the pairing rule, a tie-break), in the same commit as the
   code and recorded in `notes/spec-decisions.md`. It may not change
   what §7.5 decides. A case the rule can't pair gets the fallback
   error, not a new rule.
3. **The order:** kinds 1 and 2 first (reassembly pairing by radial
   order, one mechanism), then kind 3 (the tangent cut: a second-order
   tie-break, or the fallback where it stays ambiguous), then kind 4
   (vertex insertion at the touch point and the mesher's loop check).
4. **No regressions, on both suites, at every commit.** Before the
   first change, record the base: `pytest`'s passing tests and `pytest
   -m grid`'s passing cells (5794). At every commit run **both** the
   full `pytest` and the full grid. Every test and every cell that
   passed at the base must still pass. A change that breaks one is
   reverted or finished, never pinned. (The kernel-bugs run checked
   `pytest` only at the end, and two failures slipped in mid-run.)
5. **The xfail file is the scoreboard,** as in the kernel-bugs goal:
   delete lines when their cells pass; use `propose` and edit lines,
   never `pin` over the whole grid. A kind 3 cell that ends on the
   fallback keeps its line with the reason "R2 fallback: ambiguous
   pairing" and is listed in the summary. The 7 X-COPL-C lines get a
   reason naming the curved coplanar merge (G-6 if it's that entry, or
   a new backlog entry). No new lines for cells that passed at the base.
6. **`tests/` is the contract.** Allowed changes to existing tests:
   - in `tests/grid_xfail.toml`, decision 5's edits;
   - removing a `strict=True` xfail mark from a test that now passes;
   - in the 8 xfail tests above, the expected solid count, set to the
     split's count, with a comment saying why. Their volume checks don't
     change;
   - in `test_boolean_errors`, the skipped "open result" case replaced
     by a test of the named "non-manifold result" error on an input the
     fallback refuses (with its location in the message). If no input
     reaches the fallback, say so and leave the case skipped with that
     reason.

   New tests are allowed: a regression test per kind, from the note's
   minimal examples, each checking the solid count, OCP's read-back
   (valid, solid count) and a closed-form volume. Don't change any
   other assertion, tolerance, input, oracle or grid cell definition.
7. **The mesher's loop check loosens only for kind 4:** loops may meet
   at coincident but distinct vertices. Nothing else in the mesher
   changes. The print-mesh tests (`BELOW_TARGET` included) and every
   mesh quality check stay as they are.

## Goal

### Step 0: the base

Record decision 4's base lists in `notes/` (counts in the summary; the
lists themselves in a file the checks can diff against, not committed
if large). Re-tag the 7 X-COPL-C lines (decision 5).

### Step 1: kinds 1 and 2, pairing at reassembly

From the note's kind 1 minimal example (two unit cubes left touching
along x = y = 1) and kind 2's plate: at reassembly, split an edge with
2k coedges into k edges, paired by the faces' radial order about it,
with its vertices duplicated per pair. Regression tests for both. Then
the 16 X-COCY cells and the two sweep wedges.

### Step 2: kind 3, the tangent cut

From `box:rv-arc-off:union:touch`. Pair by a second-order tie-break
where the faces are tangent along the contact. Where that's still
ambiguous, raise the fallback error (decision 5 for its cells). Then
the 7 X-KISS cells, and `test_boolean_errors` (decision 6).

### Step 3: kind 4, pinched loops

From `test_coincident[cylinder-in-cylinder-difference]`: insert the
touch point as a vertex on both loops (distinct objects, one position),
and let the mesher accept loops meeting there (decision 7). Then all
six cylinder-in-cylinder cases.

### Step 4: the docs

- `notes/remaining-work.md`: R2 to Completed (or partial, with what's
  left); item 5 done; the grid's counts regenerated with
  `grid_runner.py report`.
- `notes/grid-2026-12.md`: tables regenerated, with a dated note.
- `notes/state-2026-12.md`: the "Non-manifold contact" family closed or
  narrowed.
- `notes/coverage/`: the X-COCY, X-KISS and pinched-cap rows to match.
- `backlog.md`: anything new; the X-COPL-C re-tag.
- `AGENTS.md`: Status with the new counts.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test --release` | all pass (at least 249, plus the new ones) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings against the base |
| `cargo fmt --check` | clean |
| `maturin develop --release --features extension-module`, then `pytest` | 0 failed; under 10 minutes; every test passing at the base passes; skipped no higher than the base |
| `pytest -m grid` | 0 failed; every cell passing at the base passes; passed at least 5794 |
| R2's cells | the 16 X-COCY and 7 X-KISS cells pass, or (kind 3 only) end on the fallback, with their lines kept by decision 5 |
| R2's xfails | the 2 sweep wedges and 6 cylinder-in-cylinder cases pass |
| fallback | a named "non-manifold result" error with the contact's location; no input in the grid or `pytest` fails with "open result" for a non-manifold contact |
| regression tests | at least one per kind, with OCP read-back and a closed-form volume |
| `git diff 48915a7 -- tests/` | existing files change only by decision 6's kinds of change |
| spec | §7.5's added detail and `notes/spec-decisions.md` (decision 2) |
| per-commit checks | both suites ran at every commit; the summary says so, or names the commits where they didn't and why |

The run is `done` if kinds 1, 2 and 4 pass completely and kind 3's cells
pass or end on the fallback. Otherwise it's `partial`, with each
remaining case, what was tried, and its cells in the summary and
`backlog.md`. Step 4 is required either way.

Also required:

- The end of the run follows `unsupervised-run`: a run summary in
  `notes/unsupervised-<date>-r2-split.md` with a "For the catalog"
  section (cells and tests flipped per kind, the fallback cases, before
  and after counts), then `close-chunk` (its changelog entry names this
  goal), then `notify-jef`.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml`, `pyproject.toml` or
  `uv.lock`.**
- **Out of scope:** decision 1's list; a non-manifold b-rep (option C);
  STEP entity changes.
- Don't change an expectation in the table above to make it pass:
  changing one counts as not done.
- Stage paths explicitly; no `git commit -am`.
- Snapshot text and wiki pages are background. Where `~/wiki` disagrees
  with `spec/` or the code, say so in the summary and don't edit either.

## Hand-off (jef, on the host)

```sh
git -C ~/tools/control log --oneline -1   # the commit adding this goal
cp ~/tools/control/dispatch/jefscad/goal-2026-12-16-r2-split.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. After the run, review
`agent/2026-12-16-r2-split` in `~/src/jefscad` and merge it into `dev`
by PR.
