# Goal: jefscad's geometry grid (R5), the pinned coincident cases (R4), and the STEP uncertainty

## Approval

Approved by jef, 2026-12-15, in a control session
(`dispatch/jefscad/goal-2026-12-15-geometry-grid.md`). Approval covers
this exact text.

**Base branch:** `dev` at or after `17ea14c` (PR #18, the
`INTERSECTION_CURVE` export). Work on `agent/2026-12-15-geometry-grid`,
branched from `dev`, and push it there. Never merge, and never push to
`dev` or `main`. If `tests/test_step_ocp_corpus.py` or `src/curvefit.rs`
is missing, or `python -c "import OCP"` fails in the project's venv, stop
at once and report `blocked`: the base or the container is wrong.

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

Read `AGENTS.md`, `notes/remaining-work.md` ("Beta release", "Supported
matrix (R6)", "Suggested order" item 3),
`notes/unsupervised-2026-12-15-intersection-curve-export.md`,
`backlog.md` ("From the intersection-curve export run") and
`notes/coverage/README.md` with its five tables first. Then read
`spec/index.md`, and the STEP part of `spec/meshing-export.md` before
step 1.

The beta (order item 3) needs a measurement before the gap work:
each later goal (R2, R3, gaps 1, 2 and 4) is done when its grid cells
flip from a named error or xfail to a pass. Today the evidence is
spread over hand-written tests; nothing enumerates shape × shape × op ×
placement × transform, and nothing reads every result back through a
real CAD kernel. The intersection-curve run added the pieces the grid
needs: `read_ocp` and the outline-area oracles in
`tests/test_step_ocp_corpus.py`, and STEP export of every edge the
kernel makes.

That run also found that kernel vertices are less accurate than the
STEP uncertainty the files declare: every file declares 1e-9 of the
result's diagonal, but the kernel snaps vertices at 1e-6 of the scene
(`backlog.md`, measured 3.2e-9 off against a declared 2.9e-9). The fit
works around it by ending its B-spline at the vertex's projection on
the curve. jef has chosen the immediate fix: declare the uncertainty
the kernel actually delivers. The proper fix, placing such vertices as
exact three-way intersections, goes to the backlog.

Baseline at `17ea14c`: `cargo test` 247 passed / 2 ignored; `pytest`
2677 passed, 32 skipped, 22 xfailed, 1 xpassed (~6 min).

## Decisions made in control (jef, 2026-12-15; don't reopen)

1. **Scope is the beta's order item 3 (R5, R4), plus the declared STEP
   uncertainty.** The grid measures; it doesn't fix. Kernel fixes are
   in scope only for R4's pinned cases (step 2) and for a failure that
   breaks the grid harness itself (a crash). Gaps 1, 2 and 4, R2, R3,
   CI, STEP import and the runtime-dependency cleanup are out.
2. **The declared uncertainty matches the kernel.** Every STEP file
   declares, in `UNCERTAINTY_MEASURE_WITH_UNIT`, the length the kernel
   snaps vertices at: its relative tolerance times the same reference
   length the kernel uses for that model, not the result's own
   diagonal. That also closes the backlog's "the fit's vertex bound
   uses the result's diagonal" item. If the export can't see the
   kernel's reference length, stop that sub-problem and report it.
3. **The fit stays as tight as it is.** The B-spline fit keeps its
   current target (half of 1e-9 of the diagonal), now stated as the
   fit's own tolerance, which must be at most half the declared
   uncertainty. The fitted curve gets no less accurate. Every check
   against a *vertex* (the fit's "vertex off the curve" error,
   `step_reader.py`'s vertex-on-curve and vertex-on-surface checks)
   uses the declared uncertainty. Whether the B-spline then ends at the
   vertex itself or at its projection is the run's choice: record it in
   `notes/spec-decisions.md`.
4. **The backlog keeps the proper fix.** The "Kernel vertices are less
   accurate" item is rewritten as the open task: place a vertex where
   three surfaces meet (such as a cut meeting a sphere's seam) at their
   exact three-way intersection, so it lies on all three within the fit
   tolerance; then the declared uncertainty can be tightened again. It
   keeps the measured example.
5. **The grid's shapes, ops and transforms** are R5's lists in
   `remaining-work.md`: solids (box, sphere, cylinder, cone, torus);
   extrusions of a closed profile per `Path2D` segment type (line, arc,
   quad, cubic); revolves (lines parallel, perpendicular and angled to
   the axis; an arc on the axis and off it; quad; cubic); union,
   difference and intersection on every pair, including self;
   transforms: none, an off-axis rotation, a non-uniform scale.
   Placements are per shape class, not a full cross product: overlap,
   touching or tangent, coincident faces, equal radii, contained, where
   they make sense for the pair. The run designs the placements and
   records them in `notes/`.
6. **The pass check for one cell:** compiles; the result is a valid
   closed solid or a clean empty result; its STEP file reads back
   through OCP as a valid shape with the expected solid count; the
   volume is within 1e-6 relative of the oracle (1e-5 where an edge is
   an `INTERSECTION_CURVE`, as in goal 2). A failure must be a readable
   jefscad error (`JefscadError` or a subclass, with a message), never
   a panic, a crash, a broken STEP file or a wrong volume.
7. **Oracles.** Never jefscad's own `volume()`. Each operand's volume is
   a closed form (for the transformed operand, times the transform's
   determinant). Each result's volume is OCP's volume of jefscad's STEP
   file, checked by inclusion–exclusion across the three ops on one
   pair and placement: vol(A∪B) + vol(A∩B) = vol A + vol B, and
   vol(A−B) = vol A − vol(A∩B). Self pairs: A∪A = A∩A = A, A−A empty.
   Where a cell has a closed form or OCP can build the same CSG, check
   it too; prefer the closed form (goal 2's lesson: OCP's own booleans
   are about 3e-6 off on crossing cylinders).
8. **Each cell is classed** from `notes/remaining-work.md`'s supported
   matrix and `notes/coverage/`:
   - **in-matrix, clear overlap:** must pass. Today's failures are
     `xfail(strict=True)` with a reason naming the order item expected
     to fix it (gap 1, 2 or 4) or a new `backlog.md` entry;
   - **in-matrix, other placements** (touching, tangent, coincident,
     contained, equal radii): pass, or `xfail(strict=True)` with a
     reason naming R2 (a non-manifold result), R3 (tangency or
     degeneracy), R4 or a backlog entry;
   - **outside the matrix** (gap 3's revolves, extrusion × torus, a
     torus against a non-coaxial curved surface): must raise a named
     error; the test checks that it does. A crash or a wrong result is
     a failure to fix or a strict xfail with a backlog entry.

   The xfail list lives in one data file the test reads (for example
   `tests/grid_xfail.toml`: cell id → reason), so jef reviews it as a
   list and later goals delete lines from it. Cell ids are stable and
   readable (shape, shape, op, placement, transform), and use the
   coverage tables' ids (`S-EX-CY` and so on) in the reasons.
9. **Runtime.** The default `pytest` run stays under 10 minutes in
   total: it runs a fixed, deterministic sample of the grid that covers
   every shape, op, placement and transform at least once, and every
   cell class. The full grid runs with a marker (`pytest -m grid`).
   Both are documented in `AGENTS.md`. A crash that kills the process
   (a segfault, an abort) is isolated (for example one subprocess per
   cell in the full grid), recorded, and is a failure of the cell, not
   of the run.
10. **R4 is pinned separately** from the grid, as its own test file,
    and must pass 100%: union and A−B of the planar cases (same size,
    contained, offset, flush) and the cylindrical cases (an
    equal-radius peg in a hole, a partial coaxial overlap), each also
    under an oblique rotation and a mirror, each with the
    coincident-face rules' expected result (decision 7 of the beta)
    and a volume oracle by decision 7 here.
11. **`tests/` is the contract.** Changes allowed to existing files in
    `tests/`:
    - an assertion of the declared uncertainty's value, changed to the
      new rule (step 1);
    - `tests/step_reader.py`: its vertex checks use the declared
      uncertainty (decision 3); no other check is weakened, and the
      `INTERSECTION_CURVE` checks keep the fit tolerance;
    - moving shared helpers (`read_ocp`, the oracles) into a module the
      grid imports, with no change to what they check;
    - removing a `strict=True` xfail mark from a test that now passes.

    New tests and new test files are allowed. Don't change any other
    assertion, tolerance, input or oracle in an existing test.

## Goal

### Step 1: the declared STEP uncertainty

Implement decisions 2–4. Record the rule in the STEP section of
`spec/meshing-export.md` and in `notes/spec-decisions.md`, in the same
commit as the code. Show with a test that the sphere-minus-crossing-
cylinder file declares an uncertainty larger than its seam vertex's
measured distance from the cylinder, and that every corpus and
intersection-curve file still reads back in OCP and `step_reader.py`
with unchanged volumes. Rewrite the backlog item (decision 4).

### Step 2: the pinned coincident cases (R4)

Write decision 10's test. Every case must pass. A failing case is a
kernel bug in scope: fix it, one commit per cause, as the
coincident-unions run did. If a fix stalls (the stall rule), the case
becomes a `strict=True` xfail with a backlog entry, and the run is
`partial`.

### Step 3: the grid harness

Build the generated, parametrized test (decisions 5–9): the shape
builders, the placements per shape class, the transforms, the cell
classes, the oracles, and the xfail data file. Start it with the
solids only, end to end through OCP, before adding extrusions and
revolves.

### Step 4: run the full grid and pin the results

Run `pytest -m grid` over the full grid. Each failing cell either gets
a strict xfail entry with its reason (decision 8) or, for a crash, a
broken STEP file or a wrong volume with no named error, a
`backlog.md` entry that the xfail reason cites. Don't fix kernel bugs
here except a crash that stops the harness (decision 1).

Write the report: `notes/grid-2026-12.md` with the grid's shape (cells
per class), pass counts and rates per class and per shape pair,
in-matrix clear overlaps (passing / total), the ≥95% figure for other
in-matrix placements (from the xfail list), the out-of-matrix cells
that don't give a named error, every crash, and the failing cells
grouped by the order item they wait on. A script or a pytest option
that regenerates the counts from the xfail file is part of the step.

### Step 5: the docs

- `notes/remaining-work.md`: R4 and R5 and order item 3 to Completed
  with their evidence (or R4 as partial); the grid's numbers in each
  later order item it measures; the next item is order item 4 (R8a).
- `notes/coverage/`: point at the grid as the measured source; fix any
  table the grid contradicts, citing the cell.
- `backlog.md`: the grid's findings (step 4) and the rewritten
  uncertainty item.
- `AGENTS.md`: Status with the new counts; how to run the full grid.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test` | all pass (at least 247, plus the new ones) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings against the base |
| `cargo fmt --check` | clean |
| `maturin develop --features extension-module`, then `pytest` | 0 failed; under 10 minutes; xfailed no higher than 22 plus the grid sample's entries from the xfail file; skipped no higher than 32 |
| `pytest -m grid` | 0 failed; every failing cell is a strict xfail in the data file with a reason; no crash leaves a cell unrecorded |
| declared uncertainty | the kernel's vertex tolerance, by decision 2; the fit at its current tolerance; corpus and intersection-curve volumes unchanged |
| R4's test | 100% pass, or `partial` with each failing case recorded |
| `notes/grid-2026-12.md` | written, with decision 8's classes and step 4's numbers |
| `git diff 17ea14c -- tests/` | existing files change only by decision 11's kinds of change |
| spec | the STEP section states the uncertainty rule and the fit tolerance; `notes/spec-decisions.md` records them |

If step 4 isn't finished, the run is `partial`: steps 1, 2, 3 and 5 are
still required, the grid runs over what it covers, and the summary says
which shapes are missing.

Also required:

- The end of the run follows `unsupervised-run`: a run summary in
  `notes/unsupervised-<date>-geometry-grid.md` with a "For the catalog"
  section, then `close-chunk` (its changelog entry names this goal),
  then `notify-jef`.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml` or `pyproject.toml`'s
  runtime dependencies.** A new dev dependency (for example a pytest
  plugin for subprocess isolation) is allowed only if `uv.lock` pins
  it; say why in the summary. Change `spec/` only as step 1 says, with
  the code that needs it.
- **Out of scope:** gaps 1, 2 and 4; the general `Revolution` surface;
  the non-manifold-edge policy (R2) and the tangency xfails (R3); the
  three-way vertex placement (backlog only); STEP import; CI; the
  runtime-dependency cleanup (R8a); `Mesh` export.
- Don't change an expectation in the table above to make it pass:
  changing one counts as not done.
- Snapshot text and wiki pages are background. Where `~/wiki` disagrees
  with `spec/` or the code, say so in the summary and don't edit either.

## Hand-off (jef, on the host)

```sh
cp ~/tools/control/dispatch/jefscad/goal-2026-12-15-geometry-grid.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. After the run, review
`agent/2026-12-15-geometry-grid` in `~/src/jefscad` and merge it into
`dev` by PR.
