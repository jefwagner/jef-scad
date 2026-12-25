# Goal: jefscad's grid kernel bugs G-1 to G-3, on the clear overlaps

## Approval

Approved by jef, 2026-12-16, in a control session
(`dispatch/jefscad/goal-2026-12-16-grid-kernel-bugs.md`). Approval covers
this exact text.

**Base branch:** `dev` at or after `8be1603` (PR #19, the geometry grid).
Work on `agent/2026-12-16-grid-kernel-bugs`, branched from `dev`, and push
it there. Never merge, and never push to `dev` or `main`. If
`tests/grid_xfail.toml` or `tests/grid_runner.py` is missing, or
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

Read `AGENTS.md`, `notes/unsupervised-2026-12-15-geometry-grid.md`,
`notes/grid-2026-12.md`, `backlog.md` (G-1 to G-7), and
`notes/remaining-work.md` ("Beta release", "Supported matrix (R6)",
"Suggested order") first. Then `spec/index.md` and the spec sections on
tolerances, sections and pcurves before step 1.

The geometry grid measured the kernel: of 1956 clear overlaps inside
the supported matrix, 526 pass, 904 wait on gaps 1, 2 and 4, and 526
are kernel bugs no order item covered. The beta's bar for clear
overlaps is 100%. This goal takes the three largest bugs, which are
also the ones the gap goals would build on:

- **G-1, "open result"** (265 cells, mostly "edge has 1 coedges").
  Mostly only under the oblique rotation, in pairs that pass without
  it: box × sphere, box × cone, sphere × cylinder, cone × cone,
  cylinder × cone (`box:sphere:intersection:overlap:rotate`). Also,
  untransformed: quadratic or cubic extrusions across a plane or
  cylinder, cone × tube or puck, puck × puck crossing.
- **G-2, "edge endpoints do not match its vertices"** (99 cells):
  numeric curved × curved sections in simple placements (sphere ×
  cylinder, sphere × cone, cylinder × cone, frustum × frustum;
  `sphere:cylinder:intersection:overlap:none`), and a plane across a
  cone or a puck's rim. Coverage table 03 marked these ✅.
- **G-3, "cut pcurve leaves its face uv domain"** (136 cells): a
  cylinder or tube crossing a tube or frustum, quadratic or cubic
  extrusions against each other or a tube.

Baseline at `8be1603`: `cargo test --release` 248 passed / 2 ignored;
`pytest` 2845 passed, 32 skipped, 93 xfailed, 1 xpassed (~6 min);
`pytest -m grid` 5218 passed, 3170 xfailed (~5 min).

## Decisions made in control (jef, 2026-12-16; don't reopen)

1. **Scope is G-1, then G-2, then G-3,** on every cell their xfail
   lines name. G-4 (2 cells) is in scope only if it falls out of a G-2
   fix. G-5 (OCP's sphere faces), G-6, G-7, gaps 1, 2 and 4, R2, R3,
   R8a (CI, metadata, LICENSE) and writing pcurves into STEP are out.
2. **Root causes, not cases.** Each step starts from a minimal failing
   cell, finds why it fails, and fixes the cause, one commit per cause.
   A fix that special-cases a shape pair, a placement or a transform is
   not a fix: if the only fix found is one, record it in `notes/` and
   apply the stall rule. G-1 under rotation is expected to be one or a
   few frame-dependent assumptions (an axis-aligned test, an absolute
   tolerance, a coordinate compared without the transform); look for
   those first.
3. **No regressions, measured on the grid.** The set of passing cells
   in `pytest -m grid` must include every cell that passes at the base
   (5218). A fix that breaks a passing cell is reverted or finished,
   not pinned.
4. **The xfail file is the scoreboard.** Lines are deleted when their
   cells pass. A G-1, G-2 or G-3 cell that still fails, but now with a
   different message, keeps its line with the reason updated to the
   new message (and a backlog entry if it's a new cause), listed in
   the summary. No new lines for cells that passed at the base. Don't
   regenerate the file with `pin` over the whole grid: use `propose`
   and edit lines, so every change is visible in the diff. Cells
   outside G-1 to G-3 that start passing (G-6 shares G-3's message)
   have their lines deleted too, and the summary counts them.
5. **`tests/` is the contract.** In existing test files the allowed
   changes are deleting or re-reasoning lines in
   `tests/grid_xfail.toml` (decision 4) and removing a `strict=True`
   xfail mark from a test that now passes. New tests are allowed: each
   fixed cause gets a small focused regression test outside the grid
   (the minimal cell, in `tests/` or as a Rust test). Don't change any
   other assertion, tolerance, input, oracle or the grid's cell
   definitions.
6. **The spec moves with the code.** If a fix changes a rule the spec
   states (a tolerance, a classification rule), change `spec/` in the
   same commit and record it in `notes/spec-decisions.md`. A fix that
   loosens a tolerance needs that note to say why the old value was
   wrong, with the measured case.
7. **The beta order** (control's roadmap, 2026-12-16), into
   `notes/remaining-work.md`: item 4 is this goal (G-1 to G-3; G-4 if
   it falls out of G-2; G-5 a separate small goal, placed later);
   R2 → 5, R3 → 6, gap 1 → 7, gap 2 → 8, gap 4 runs → 9 and 10, R7
   → 11, **R8a → 12** (moved by jef: CI isn't needed until the release
   is close), R8b → 13. G-6 and G-7 are placed once the gap goals land.

## Goal

### Step 1: G-1, "open result"

Reproduce `box:sphere:intersection:overlap:rotate` with
`python tests/grid_runner.py run --groups box:sphere:overlap:rotate --out /tmp/g.json`.
Find why the rotation alone opens the result, fix the cause, add its
regression test, and run the G-1 cells (all transforms) plus the full
grid's regression check (decision 3). Repeat for the next G-1 cause
(the untransformed extrusion and revolve cells may be different
causes) until G-1's cells pass or the stall rule ends the step. Delete
the passing lines.

### Step 2: G-2, "edge endpoints do not match its vertices"

The same loop, from `sphere:cylinder:intersection:overlap:none`.
Check whether G-4's two cells fall out; if so, delete their lines too.

### Step 3: G-3, "cut pcurve leaves its face uv domain"

The same loop, from a minimal `cylinder:rv-par:a-b:cross:none` cell.
Also check "Sphere minus a long crossing cylinder" in `backlog.md`,
which has the same message.

### Step 4: the docs

- `notes/remaining-work.md`: decision 7's order; item 4 to Completed
  (or partial, with what's left); the grid's counts in each order item
  regenerated with `grid_runner.py report`.
- `notes/grid-2026-12.md`: the tables regenerated, with a dated note
  on what changed.
- `notes/coverage/`: table 03's rows corrected to match the grid.
- `backlog.md`: G-1 to G-3 ticked, or narrowed to what's left with
  its cells; any new cause found.
- `AGENTS.md`: Status with the new counts.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test --release` | all pass (at least 248, plus the new ones) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings against the base |
| `cargo fmt --check` | clean |
| `maturin develop --release --features extension-module`, then `pytest` | 0 failed; under 10 minutes; skipped no higher than 32; xfailed no higher than 93 |
| `pytest -m grid` | 0 failed; passed at least 5218, and every cell that passed at the base still passes (decision 3) |
| G-1 to G-3 | every cell passes, or its line remains with a reason by decision 4 |
| regression tests | one per fixed cause, outside the grid |
| `git diff 8be1603 -- tests/` | existing files change only by decision 5's kinds of change |
| spec | every changed rule in `spec/` and `notes/spec-decisions.md` (decision 6) |

The run is `done` if G-1, G-2 and G-3 all reach 0 cells left; otherwise
`partial`, with each remaining cause, its cells and what was tried in
the summary and `backlog.md`. Step 4 is required either way.

Also required:

- The end of the run follows `unsupervised-run`: a run summary in
  `notes/unsupervised-<date>-grid-kernel-bugs.md` with a "For the
  catalog" section (including cells fixed per cause and the before and
  after counts), then `close-chunk` (its changelog entry names this
  goal), then `notify-jef`.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml`, `pyproject.toml` or
  `uv.lock`.**
- **Out of scope:** decision 1's list; STEP export changes beyond what
  a G-2 fix needs; `Mesh` export; the three-way vertex placement.
- Don't change an expectation in the table above to make it pass:
  changing one counts as not done.
- Stage paths explicitly (the grid run's `git commit -am` slip swept an
  unrelated change into a commit).
- Snapshot text and wiki pages are background. Where `~/wiki` disagrees
  with `spec/` or the code, say so in the summary and don't edit either.

## Hand-off (jef, on the host)

```sh
cp ~/tools/control/dispatch/jefscad/goal-2026-12-16-grid-kernel-bugs.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. After the run, review
`agent/2026-12-16-grid-kernel-bugs` in `~/src/jefscad` and merge it into
`dev` by PR.
