# Goal: jefscad's R3, tangency and degeneracy

## Approval

Approved by jef, 2026-12-17, in a control session
(`dispatch/jefscad/goal-2026-12-17-r3-tangency.md`). Approval covers this
exact text.

**Base branch:** `dev` at or after `72dc9bf` (PR #22, R2's split). Work
on `agent/2026-12-17-r3-tangency`, branched from `dev`, and push it there.
Never merge, and never push to `dev` or `main`. If `tests/test_r2_split.py`
is missing, `spec/boolean-ops.md` §7.5 lacks "The pairing rule", or
`python -c "import OCP"` fails in the project's venv, stop at once and
report `blocked`: the base or the container is wrong.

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

Read `AGENTS.md`, `notes/unsupervised-2026-12-16-r2-split.md` (the whole
summary: its pairing and its method), `spec/boolean-ops.md` §7.5,
`notes/state-2026-12.md` §1c, `notes/remaining-work.md` order item 6,
`backlog.md` "From the R2 split run", `notes/tolerance-audit.md`, and
`notes/grid-2026-12.md` ("Reading and maintaining it") first.

R3 is the beta's tangency and degeneracy requirement. Its cases today:

1. **Tangent contact** ("open result: edge has 1 coedges"):
   `test_plane_tool_on_elliptical_extrusion[ell-tangent-top-{1,1000}]`
   (a plane tangent to an elliptical wall along a line; the 0.001 scale
   passes by roundoff), `test_cone_through_a_torus_equator_circle`, and
   the R2 run's probe of two half-cylinders back to back (no test yet).
2. **R2's kind 4** (moved here by jef, 2026-12-17):
   `test_coincident[cylinder-in-cylinder-{difference,union}]` × 3 scales.
   Valid b-rep since the R2 split, but the cap is a crescent through the
   touch point, which the mesher can't triangulate. Splitting the two walls
   along their line of tangency turns it into R2's kind 2, whose
   figure-eight loop meshes.
3. **The grid's 8 R3 cells** (other placements at equal radii, or a point
   or circle of contact).
4. **A tool through a cone's apex:**
   `test_curved_curved[cone-bore-through-apex]` × 3 scales (open result
   near the apex; `beside-apex` passes since 2026-12-16).
5. **Extreme scale** (low priority):
   `test_rotate_then_stretch_a_boolean_result[revolve-with-a-cut-rz05-sx2-1000.0]`
   (a cap loop touches itself) and
   `test_curved_boolean_scale[steinmetz-trunc-1e-06]` (open result at the
   singular crossing).

## Decisions made in control (jef, 2026-12-17; don't reopen)

1. **Scope is the five groups above.** Out: G-5, G-6, G-7, gaps 1, 2 and
   4, the developed-chart mesher walk, R8a, STEP entity changes, and
   anything §7.5 decides.
2. **Kind 4 is fixed by splitting the walls along their tangent line**,
   not by a mesh weld. The mesher doesn't change: R2's loop-check
   exception stays exactly as it is. If the split can't be made to work,
   kind 4 stays xfail and is listed in the summary.
3. **Tangent sections are real edges.** Where two faces are tangent along
   a curve, or touch at a point inside both, the section finds that
   curve or point and the cut uses it like any other intersection edge.
   The pairing at reassembly is R2's, unchanged. The spec may gain the
   detail the implementation needs (how a tangent curve is found and
   represented) in the same commit as the code, recorded in
   `notes/spec-decisions.md`.
4. **Tolerances:** no change to a global tolerance (the vertex snap, the
   section tolerances in `notes/tolerance-audit.md`). A tolerance local
   to a tangent or apex test is allowed if it's derived from the faces'
   sizes, not tuned to a case, and recorded in `notes/tolerance-audit.md`.
5. **No regressions, on both suites, at every commit,** as in the R2 run:
   record the base (`pytest`'s JUnit results, the grid runner's per-cell
   results; 5817 passing cells), run both full suites at every code
   commit, and diff against the base with a script. A change that breaks
   a test or cell that passed at the base is reverted or finished, never
   pinned.
6. **The xfail file is the scoreboard:** delete lines when their cells
   pass; use `propose` and edit lines, never `pin` over the whole grid.
   No new lines for cells that passed at the base.
7. **`tests/` is the contract.** Allowed changes to existing tests:
   - in `tests/grid_xfail.toml`, decision 6's edits;
   - removing an xfail mark from a test that now passes, including
     `ell-tangent-top-0.001`'s once all three scales pass;
   - in `test_r2_split.py`, the kind 4 tests may also check `mesh()`
     once it succeeds.

   New tests are allowed: a regression test per group fixed, from its
   minimal case (the half-cylinders probe among them), each checking the
   solid count, OCP's read-back (valid, solid count) and a closed-form
   volume. Don't change any other assertion, tolerance, input, oracle or
   grid cell definition.
8. **The bar:** R3 is done when its cases pass. The "≥95% of other
   placements" figure is reported from the xfail file, not gated on:
   most of what it waits on is G-6 and the gaps, outside this goal.

## Goal

### Step 0: the base

Record decision 5's base. List the 8 R3 grid cells and the 14 xfail
tests above with their current errors under `--runxfail`, and add a
regression test for the half-cylinders probe as a strict xfail (it is a
new test, so it doesn't count as a changed one).

### Step 1: tangent sections

From the smallest case (the half-cylinders, then `ell-tangent-top`):
find a tangent contact as a real section edge (decision 3). Then
`test_cone_through_a_torus_equator_circle` and the 8 R3 cells.

### Step 2: kind 4

With step 1's tangent sections, split the two walls of
`cylinder-in-cylinder` along their line of tangency (decision 2). Then
all six cases: valid b-rep, a mesh, OCP's read-back.

### Step 3: the cone apex

`cone-bore-through-apex` × 3 scales.

### Step 4: extreme scale

The two cases, if time allows. Either may end recorded in the backlog
under the stall rule without making the run partial.

### Step 5: the docs

- `notes/remaining-work.md`: R3 to Completed (or partial, with what's
  left), and R2's kind 4 closed; item 6 done; the grid's counts
  regenerated with `grid_runner.py report`.
- `notes/grid-2026-12.md`: tables regenerated, with a dated note, and the
  other-placements percentage (decision 8).
- `notes/state-2026-12.md`: §1c's tangent, apex, extreme-scale and
  non-manifold families closed or narrowed.
- `notes/coverage/`: the rows to match.
- `backlog.md`: anything new; "From the R2 split run" closed or updated.
- `AGENTS.md`: Status with the new counts.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test --release` | all pass (at least 250, plus the new ones) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings against the base |
| `cargo fmt --check` | clean |
| `maturin develop --release --features extension-module`, then `pytest` | 0 failed; under 10 minutes; every test passing at the base passes; skipped no higher than the base |
| `pytest -m grid` | 0 failed; every cell passing at the base passes; passed at least 5817 |
| tangent contact | `ell-tangent-top` at all 3 scales, the torus equator, the half-cylinders pass |
| kind 4 | the 6 cylinder-in-cylinder cases pass, mesh included |
| R3's cells | the 8 pass; their lines are deleted |
| cone apex | `cone-bore-through-apex` × 3 pass |
| regression tests | at least one per group fixed, with OCP read-back and a closed-form volume |
| `git diff 72dc9bf -- tests/` | existing files change only by decision 7's kinds of change |
| spec | the added detail and `notes/spec-decisions.md` (decision 3); any local tolerance in `notes/tolerance-audit.md` (decision 4) |
| per-commit checks | both suites ran at every code commit; the summary says so, or names the commits where they didn't and why |

The run is `done` if tangent contact, kind 4, the 8 R3 cells and the cone
apex all pass. Step 4 doesn't count. Otherwise it's `partial`, with each
remaining case, what was tried, and its tests or cells in the summary and
`backlog.md`. Step 5 is required either way.

Also required:

- The end of the run follows `unsupervised-run`: a run summary in
  `notes/unsupervised-<date>-r3-tangency.md` with a "For the catalog"
  section (cases and cells flipped per group, before and after counts,
  the other-placements percentage), then `close-chunk` (its changelog
  entry names this goal), then `notify-jef`.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml`, `pyproject.toml` or
  `uv.lock`.**
- **Out of scope:** decision 1's list; a mesh weld (decision 2).
- Don't change an expectation in the table above to make it pass:
  changing one counts as not done.
- Stage paths explicitly; no `git commit -am`.
- Snapshot text and wiki pages are background. Where `~/wiki` disagrees
  with `spec/` or the code, say so in the summary and don't edit either.

## Hand-off (jef, on the host)

```sh
git -C ~/tools/control log --oneline -1   # the commit adding this goal
cp ~/tools/control/dispatch/jefscad/goal-2026-12-17-r3-tangency.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. After the run, review
`agent/2026-12-17-r3-tangency` in `~/src/jefscad` and merge it into `dev`
by PR.
