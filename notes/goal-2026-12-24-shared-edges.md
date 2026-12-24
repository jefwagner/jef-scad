# Goal: jef-scad's shared edges: round-ended rods, touching cavities in STEP, and cuts that land on an existing edge

## Approval

Approved by jef, 2026-12-24, in the session that drafted it. Approval covers
this exact text; a changed goal needs approving again.

**Base branch:** `dev` at or after `9a1d646` (PR #40, the first-use fixes).
Work on `agent/<date>-shared-edges`, where `<date>` is the day the run starts,
branched from `dev`, and push it there. Never merge, and never push to `dev`
or `main`. Stop at once and report `blocked` if any of these fails:

- `python -c "import jef_scad, OCP"` works in the worktree's venv, after
  building the extension there;
- `backlog.md` has the section "From the first-use fixes (2026-12-24)", with
  nine open entries;
- `command -v gh` is `/usr/local/bin/gh` (the `gh` extra's wrapper).

**Agent: Claude Code (jef's plan). No spend tracking:** `spend.py` doesn't
measure it and doesn't apply, so there is no dollar cap. Omit `--spend` from
`notify-jef`. The countable limits are:

- **Steps:** the Goal's steps, in order, each ending green and committed.
- **At most 16 commits** on the branch.
- **Wall clock: 8 hours** from the start of step 0. Keep the last hour for
  step 7: at 7 hours, finish or revert the change in hand and go to step 7.
- **At most 2 hours, or two failed attempts, per cause.** Then revert the
  attempt, record what was learned in `notes/` and `backlog.md`, and go on to
  the next cause. If that blocks everything left, go to step 7.
- If a usage-limit message appears, stop new work, commit, and close.

## Context

Read `AGENTS.md`, `backlog.md` ("From the first-use fixes"),
`notes/first-try-survey-2026-12.md`,
`notes/unsupervised-2026-12-24-first-use-fixes.md`, `README.md` (the limits),
`spec/boolean-ops.md`, and `spec/meshing-export.md` (the STEP part) first.

The next step for jef-scad is R8b, its first upload to PyPI. The survey of
first-try models (`tests/first_try_survey.py`) runs 588 plain models with
round numbers. 489 are right and 99 are wrong; 16 of the 99 repeat another
with its shapes listed in the other order. Of the 99, 91 raise an error in the
boolean, 2 don't mesh, 2 have nothing to be checked against, and 4 write a
STEP file that OCP, the OpenCascade kernel, reads wrongly without any error.

This run fixes **causes, not cases**, in jef's order of priority.

### Round-ended rods

`union(cylinder(1, 3), sphere(1))` raises "open result", and so does the same
sphere at z = 3, both ends together, the sphere listed first, and radius 0.5.
Spheres of radius 0.99 and 1.01 work.

### The wrong STEP files

OCP calls all three files valid. The solids and their meshes are right.

| Model | True volume | OCP reads |
|---|---|---|
| `difference(cuboid(2,2,2), sphere(1).translate(1,1,1))` | 8 − 4π/3 = 3.811 | 12.189, as two solids |
| `difference(cuboid(2,2,2), cone(1,1).translate(1,1,1))` | 8 − π/3 = 6.953 | 9.047, as two solids |
| `difference(sphere(1), cone(1,1))` | π = 3.142 | −3.142, one solid |

Each is written as `BREP_WITH_VOIDS`, and in each the removed shape touches
the outside surface. In the first two it touches at separate points. In the third the
cone's whole base circle lies on the sphere, so the result is really two
pieces that meet along that circle. With the inner shape at radius 0.99, all
three read back exactly.

### What was probed before this goal (2026-12-24, at `9a1d646`)

| Models | Works | Fails |
|---|---|---|
| Rod: `cylinder(1,3)`, `sphere(1)` | sphere turned 0.7 rad about x; sphere at z = 0.3 (wall tangent, no shared rim); `sphere(1.25)` at z = −0.75 (rim shared, not tangent); `cone(1,2)` in place of the cylinder | as is; sphere turned 0.7 about z (all four operations); turned π/2 about x (union and cylinder minus sphere) |
| Flat base in a sphere's equator plane: `cylinder(1,2)` at (1,0,0), `sphere(1)` | sphere turned 0.7 about x; an off-centre box in place of the cylinder | as is; sphere turned 0.7 about z or π/2 about x; `cylinder(0.7,2)` at x = 0.8 |
| Same base circle | `union(cylinder(1,2), cylinder(1,1))` | the same union in the other order; every operation once the second is turned 0.7 about z |
| Stacked: `cylinder(1,1)` and another at z = 1 | as is | second turned 0.7 about z |
| Equal walls: `cylinder(1,2)`, `cylinder(1,1)` at z = 0.5 | as is | second turned 0.7 about z; turned π/2 (difference only: "3 coedges") |
| Box edge along a wall: `cuboid(1,1,1)`, `cylinder(1,1)` | cylinder turned 0.7 about z | as is |

Most of the turned failures raise "cut pcurve leaves its face uv domain", a
check that dates from 2026-10-24.

**A hypothesis, not a diagnosis:** these share a cause, which is a cut that
lands on an edge or seam that already exists, or an edge of one solid lying on
an edge of the other that is split at different points. Step 1 confirms or
rejects it. The last run's first diagnosis of its bug was wrong, so check
each cause with a model that has it alone.

## Decisions (jef, 2026-12-24; don't reopen)

1. **Causes, not cases.** No fix may test for particular shapes, sizes,
   positions or orientations. A rule stated in terms of the geometry (an edge
   on an edge, a tangent end) is fine. Turning or nudging an operand behind
   the user's back is not.
2. **`done` needs the rods and the STEP files** (steps 2 and 3). The causes in
   steps 4 to 6 are fixed, or recorded with their cause and smallest case.
3. **No silently wrong STEP file.** If a touching cavity has no form that OCP
   reads back as valid with the right volume, `export_step` raises an error
   that says the cavity touches the outside and suggests a slightly smaller
   or larger cut. It writes nothing, and leaves an existing file at that path
   untouched. `mesh()` still works. A cavity that doesn't touch still exports.
4. **`tests/` is the contract.** Existing tests don't change. If one holds
   behaviour that a decision here changes, leave both alone, record it, and
   tell jef. `tests/first_try_survey.py` is a script, not a test, and may be
   extended.
5. **No loosened tolerances.** No existing tolerance constant changes. A new
   one needs a stated reason, must be relative to the feature it measures,
   and is listed in the summary.
6. **No release work:** the version stays 0.1.0; no tag, no upload.

## Goal

### Step 0: the base, and a wider survey

- Record in `notes/`, on the unchanged code: the test ids collected by
  `pytest` and by `pytest -m grid`, each test's and cell's result, and the
  `cargo test` count. `notes/first-use-fixes-base.md` shows a method that
  works.
- Rerun the survey as it stands and keep its 588 results as the comparison.
- Add a second, separate set to the survey script, so the 588 stay comparable:
  the rods above, the stacked and equal-wall cylinders, and the survey's round
  pairs with the second solid turned about its own axis by 0.7 and by π/2.
  Record the results. Keep this set under about 3 minutes with 6 workers.
- Fix nothing here.

### Step 1: diagnose

Before any kernel change, trace these to the code that goes wrong: the rod,
the base in the equator plane, the same base circle, the turned walls, and
the box edge along a wall. Write in `notes/` which share a cause, the
smallest model that shows each cause alone, and what the fix should be in
terms of the geometry. Correct the hypothesis above if it is wrong. This step
counts against the 2 hours of the causes it studies, and takes at most 90
minutes. Whatever isn't traced by then is recorded as not traced.

### Step 2: round-ended rods

Fix the cause. New tests, for a rod with a dome at the base, at the top and
at both ends: all four operations of one dome and the rod; both orders of the
union; the sphere turned about z and about x; scales 1e-3, 1 and 1e3; the
whole model rotated and moved. The union of a rod of radius r and length h
with one dome has volume πr²h + 2πr³/3, and with two, πr²h + 4πr³/3.

### Step 3: the STEP files

- **A cut that leaves two pieces** is two solids, not a solid with a void.
  Fix this where the pieces are assembled, in the kernel or in the export,
  wherever the cause is, and say which.
- **A cavity that touches the outside:** find what OCP reads correctly, and
  write that. If nothing works, decision 3 applies. Look for the cavity's
  contact in general, at points or along curves, on flat and curved faces.
- New tests: the three models above; contact at one point only; contact along
  a curve; the same at scales 1e-3 and 1e3 and rotated; a cavity 0.01 from
  the wall, which exports as it does now; and, if decision 3 applies, no new
  file, an existing file unchanged, and a mesh that still works.

### Step 4: the other shared edges, in this order

1. a round solid's flat base in the plane of a sphere's equator, off centre
   (24 survey results);
2. two round solids on the same base circle, stacked and equal walls
   included, turned or not (10 results, and the turned ones from step 0);
3. a box edge along a cylinder's side with both ends flush (16 results).

Skip any that step 2's fix already covers, but still give it tests.

### Step 5: corners on surfaces

Start with a box corner on a cone's tip (9 results,
`difference(cuboid(1,1,1), cone(1,1))`: "cannot project onto face", because
the tip has no angle). Then a corner on a cone's wall and on a cylinder's
wall: probe them, and fix or record what fails.

### Step 6: whatever time and commits allow

In this order: a cylinder or cone with a sphere at (1, 1, 1) (16 results); a
round solid that just fits in a box, where it doesn't mesh or raises "open
result" (4); the half-minute cylinder and cone (`backlog.md`). Don't start
one with under 90 minutes left before the 7-hour mark.

### For every kernel or export change in steps 2 to 6

- **Test the property, not the numbers.** Turning a round solid about its own
  axis, or swapping the order of a union or intersection, doesn't change the
  volume. Each fix also gets a sweep of at least 200 random sizes, scales,
  rotations and positions that keep the contact it is about, run from a script
  and recorded in `notes/`, with about 20 of them, from a fixed seed, as a
  test. The last run found a silent wrong result only through such a sweep.
- Check each result as the survey does: no unexpected error; the volume
  against the closed form, or by inclusion–exclusion; a watertight, manifold,
  outward mesh; and OCP reading the STEP file back as valid with the right
  volume.
- **Before committing, run both full suites** and both survey sets, and
  compare them with the base, result by result. Any test, cell or survey
  result that got worse means the change doesn't go in. A model that used to
  raise an error and now gives a wrong solid counts as worse. An error from
  decision 3 in place of a wrong STEP file does not.
- **Time in the suites:** `pytest` takes about 12.5 of its 15 minutes, the
  grid 13.5 of 15, and the fast set 1.3 of 2. All the new tests together add
  at most 90 seconds to `pytest` and 15 seconds to the fast set, and nothing
  to the grid.
- Don't run a full suite beside anything else heavy: the machine has 12 cores
  and about 7 GB of memory, and the grid fills it.

### Step 7: the docs and the PR

- `spec/boolean-ops.md` and `spec/meshing-export.md`: the new rules. If
  decision 3's error exists, also `spec/python-api.md` and the stub's
  docstring.
- `README.md`: take the fixed cases out of the limits, and put in what
  remains, in a user's words, with a way around each. If the rods aren't
  fixed, name them there.
- `backlog.md`: move the closed entries, whole, to
  `notes/backlog-closed-2026-12.md`. Each cause left has an entry with its
  smallest case, and says whether it was traced.
- Update `notes/first-try-survey-2026-12.md`, `AGENTS.md`'s Status and
  `notes/remaining-work.md` under R8b.
- After `close-chunk` and before `notify-jef`, open a PR with `gh` from the
  branch into `dev`: a one-line title, and the summary's opening and results
  as the body. Never merge it, and never run `gh auth`. If `gh pr create`
  fails, record the error in the summary and in the notification.

## Definition of done

| Check | Expect |
|---|---|
| round-ended rods | every model in step 2 right, tested |
| the three STEP models | read back by OCP as valid with the right volume, or refused as decision 3 says; tested |
| steps 4 to 6 | each cause fixed and tested, or in `backlog.md` with its smallest case and in the README's limits |
| both survey sets | recorded before and after; no result worse |
| `cargo test --release` | no fewer passing than the base; 0 failed |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | clean |
| `pytest` | every base test still collected, with the base's result; 0 failed; under 15 minutes |
| `pytest -m grid` | no cell worse than the base; under 15 minutes |
| `pytest -m "not slow and not grid"` | 0 failed; under 2 minutes |
| `git diff <base> -- tests/` | no existing test changes; `tests/grid_xfail.toml` only loses lines |
| `mypy.stubtest` | passes; the allowlist is empty |
| the version, `Cargo.lock`, `uv.lock` | unchanged |
| the PR | opened, or the error recorded |

Run `cargo test` and both full suites on the last code change, one after the
other, with nothing else running, since a loaded machine breaks the time
checks. If only a time check fails, rerun it once alone.

The run is `done` if every check passes. Otherwise it is `partial`, with
what's left in the summary and `backlog.md` (`notify-jef` has no `partial`:
send `blocked` and say so in the subject). Keep the subject short: the last
run's first notification was refused with `SubjectTooLong`.

The end of the run follows `unsupervised-run`, with the summary in
`notes/unsupervised-<date>-shared-edges.md`, a copy of this goal in
`notes/goal-<date>-shared-edges.md`, and a "For the catalog" section. The
summary opens with whether the rods and the STEP files are fixed, then what
the survey finds now. The changelog entry names this goal. Delete every
worktree and scratch directory the run creates, or name each one left and
why.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml` or `.github/`.** The PAT
  can't push workflow changes, by design. If CI needs an edit, put the exact
  text at the top of the summary for jef.
- **Out of scope:** R8b (publishing, the version, tags); G-6's last 5 cells;
  every kernel, mesher and STEP item in `backlog.md` that isn't named here.
- No new dependencies, in Rust or Python.
- Don't change an expectation in the table to make it pass.
- Never amend, force-push, or use a bare `git stash` (the stash is shared
  between worktrees).
- Stage paths explicitly; no `git commit -am`.

## Hand-off (jef)

Run `/unsupervised-run`. Afterwards, review the PR and merge it once CI is
green. Then run the full suites in CI from the Actions tab ("wheels", "Run
workflow", branch `dev`): this is the code R8b will release.
