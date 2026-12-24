# Goal: jef-scad's first-use fixes: text without a size, clear export errors, and a unit sphere minus a unit box

## Approval

Approved by jef, 2026-12-24, in a control session
(`dispatch/jef-scad/goal-2026-12-24-first-use-fixes.md`). Approval
covers this exact text; a changed goal needs approving again, in a new
commit.

**Base branch:** `dev` at or after `7855962` (PR #39, the pre-release
cleanup). Work on `agent/2026-12-24-first-use-fixes`, branched from
`dev`, and push it there. Never merge, and never push to `dev` or
`main`. Stop at once and report `blocked` if any of these fails:

- `python -c "import jef_scad, OCP"` works in the project's venv;
- `backlog.md` has the section "From the pre-release cleanup
  (2026-12-24)", with six open entries;
- `command -v gh` is `/usr/local/bin/gh` (the `gh` extra's wrapper).

**Agent: Claude Code (jef's plan). No spend tracking:** `spend.py`
doesn't measure it and doesn't apply. Omit `--spend` from `notify-jef`.
The countable limits are:

- **Steps:** the Goal's steps, in order, each ending green and committed.
- **At most 12 commits** on the branch.
- **Wall clock: 5 hours** from the first commit, of which step 5 (the
  kernel bug) gets **at most 2 hours**. When the time is up, finish the
  commit in hand and close.
- **Stall rule** (from `AGENTS.md`): two failed attempts at one
  sub-problem means record it in `notes/` and `backlog.md` and move on.
  If it blocks everything left, stop.
- If a usage-limit message appears, stop new work, commit, and close.

## Context

Read `AGENTS.md`, `backlog.md` ("From the pre-release cleanup"),
`README.md`, `spec/python-api.md` §3, `spec/boolean-ops.md` §3.2, and
`notes/unsupervised-2026-12-17-r3-tangency.md` first.

The next step for jef-scad is R8b, its first upload to PyPI. The
pre-release cleanup left six findings. Two of them would meet a new user
in the first few minutes: text can't be extruded unless it is given a
size, and a sphere of radius 1 minus a 1 × 1 × 1 box fails. This run
closes the six, or documents what it can't fix.

**About the sphere and the box:** `cuboid(1, 1, 1)` spans (0, 0, 0) to
(1, 1, 1), so three of its corners, (1, 0, 0), (0, 1, 0) and (0, 0, 1),
lie on the unit sphere. The planes x = 1, y = 1 and z = 1 also touch the
sphere at exactly those points. So the corner on the surface and the
tangent plane come together, and either may be the cause. This is
control's reading of the geometry, not a diagnosis: check it.

## Decisions made in control (jef, 2026-12-24; don't reopen)

1. **Winding:** `font_glyph` and `font_text` always return outer contours
   counterclockwise and holes clockwise, as the spec says, with or
   without `target_size`. Nothing else about the path changes: without
   `target_size` it keeps its present size and position. Results with
   `target_size` don't change at all.
2. **File errors name the path:** `export_stl`, `export_obj`, `read_stl`,
   `read_obj` and the font functions, for a missing or unreadable file,
   as `export_step` does. The exception types don't change.
3. **`export_step` of an empty result raises**, with the exception type
   `mesh()` uses for one and a message that says the result is empty. It
   writes nothing, and leaves an existing file at that path untouched.
4. **The kernel bug has a time limit.** If step 5 runs out of time or
   attempts, the bug becomes a documented limit, and the run can still be
   `done`.
5. **`tests/` is the contract.** Existing tests don't change, with one
   exception: `test_readme_links_name_files_in_the_repo` may skip links
   into `notes/` where that folder is absent, as in an unpacked sdist. In
   the repo it still checks every link. If an existing test holds
   today's behaviour for decisions 1–3, leave both alone, record it, and
   tell jef.
6. **No loosened tolerances.** No existing tolerance constant changes. A
   new one needs a stated reason, must be relative to the feature it
   measures, and is listed in the summary.
7. **No release work:** the version stays 0.1.0; no tag, no upload.

## Goal

### Step 0: the base

Record in `notes/`, on the unchanged code: the test ids collected by
`pytest` and by `pytest -m grid`, each test's and cell's result, and the
`cargo test` count. `notes/pre-release-cleanup-base.md` shows a method
that works.

### Step 1: the winding of text

Decision 1. New tests, for `font_glyph` and `font_text` without
`target_size`: a glyph with no hole, one with a hole ("O") and one with
two ("8") extrude into watertight solids; the volume agrees with the same
glyph made with `target_size`, once scaled; the bounds are what they were
before.

### Step 2: errors that name the file

Decision 2, with a test for each function: a missing file or folder gives
the same exception type as before, and the message contains the path.

### Step 3: exporting an empty result

Decision 3. Tests: an empty intersection and an empty difference; no new
file; an existing file unchanged. Update the stub's docstring and
`spec/python-api.md`.

### Step 4: a survey of first-try models

The grid places its shapes by design; nobody has tried what a new user
types first. In a script under `tests/` or in `notes/`, run every pair of
these at their default positions, with `union`, `intersection` and both
differences:

- `cuboid(1, 1, 1)`, `cuboid(2, 2, 2)`, `sphere(1)`, `sphere(2)`,
  `cylinder(1, 1)`, `cylinder(1, 2)`, and a cone of radius 1 and height 1;
- the same pairs with the second shape moved by 1 along x, and by
  (1, 1, 1).

Check each result: no unexpected exception, a watertight mesh unless it's
empty, and volumes that satisfy inclusion–exclusion within the grid's
tolerance. An empty result where the shapes don't overlap is correct.
Record a table of the failures in `notes/`, grouped by likely cause.
**This step only measures:** fix nothing here. If it takes over 45
minutes, record what ran and go on.

### Step 5: the sphere and the box (at most 2 hours)

- Find the cause of `difference(sphere(1), cuboid(1, 1, 1))`. Separate
  the two suspects with a box that has a corner on the sphere and no face
  tangent there, and with a tangent face whose corners are elsewhere.
- Fix the cause, not the case. The fix covers all four operations of the
  pair, at scales 1e-3, 1 and 1e3, and rotated, each with a regression
  test: the volume against the closed form, a watertight mesh, and OCP
  reading the STEP file back as valid. The sphere minus the box has
  volume 4π/3 − π/6.
- After the fix, rerun step 4's survey and record which failures it also
  fixed. Don't start on another cause: each one left gets a `backlog.md`
  entry with its smallest case.
- **Before committing any kernel change, run both full suites** and
  compare them with the base, result by result. Any test or cell that
  got worse means the change doesn't go in.
- If it isn't fixed in time: revert the attempts, record what was learned
  in `notes/`, and pin the case as a strict xfail.

### Step 6: the docs and the last two findings

- `spec/geometry.md` §5, "What still has no exact form": correct the
  stale sentence.
- The README test: decision 5's exception. Show that the unpacked sdist's
  README tests pass or skip, with none failing.
- `README.md`: if step 5 didn't fix the bug, or the survey found other
  failures that remain, add them to the known limits, in a user's words,
  with a way around each where there is one.
- Close the entries this run finishes, moving them whole to
  `notes/backlog-closed-2026-12.md`. Update `AGENTS.md`'s Status and
  `notes/remaining-work.md` under R8b.

### Step 7: the PR

After `close-chunk` and before `notify-jef`, open a PR with `gh` from
`agent/2026-12-24-first-use-fixes` into `dev`: a one-line title, and the
summary's opening and results as the body. Never merge it, and never run
`gh auth`. If `gh pr create` fails, record the error in the summary and
in the notification.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test --release` | no fewer passing than the base; 0 failed |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | clean |
| `pytest` | every base test still collected, with the base's result; 0 failed; under 15 minutes |
| `pytest -m grid` | no cell worse than the base; under 15 minutes |
| `pytest -m "not slow and not grid"` | 0 failed; under 2 minutes |
| `git diff <base> -- tests/` | existing tests change only as decision 5 allows; `tests/grid_xfail.toml` only loses lines |
| text without `target_size` | extrudes, tested; with it, unchanged |
| file errors, empty `export_step` | decisions 2 and 3 hold, tested |
| the survey | recorded, with every failure in `backlog.md` or fixed |
| the sphere and the box | fixed as step 5 says, or pinned, in `backlog.md` and in the README's limits |
| `mypy.stubtest` | passes; the allowlist is empty |
| the version, `Cargo.lock`, `uv.lock` | unchanged |
| the PR | opened, or the error recorded |

Run both full suites on the last code change, one after the other, with
nothing else running, since a loaded machine breaks the time checks. If
only a time check fails, rerun it once alone. Steps 1–4 need only the
fast set and the tests they touch.

The run is `done` if every check passes. Otherwise it is `partial`, with
what's left in the summary and `backlog.md` (`notify-jef` has no
`partial`: send `blocked` and say so in the subject).

Also required: the end of the run follows `unsupervised-run`, with the
summary in `notes/unsupervised-2026-12-24-first-use-fixes.md` and its
"For the catalog" section. The summary opens with whether the sphere and
the box are fixed, and what the survey found. The changelog entry names
this goal. Delete every worktree and scratch directory the run creates,
or name each one left and why.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml` or `.github/`.** The
  PAT can't push workflow changes, by design. If CI needs an edit, put
  the exact text at the top of the summary for jef.
- **Out of scope:** R8b (publishing, the version, tags); G-6's last 5
  cells; a tool edge touching a curved wall's apex; every other kernel,
  mesher and STEP item already in `backlog.md`.
- No new dependencies, in Rust or Python.
- Don't change an expectation in the table to make it pass.
- Stage paths explicitly; no `git commit -am`.

## Hand-off (jef, on the host)

```sh
cp ~/tools/control/dispatch/jef-scad/goal-2026-12-24-first-use-fixes.md ~/projects/jef-scad/goal.md
agentkit up ~/projects/jef-scad
tmux new-window -n jef-scad -c ~/projects/jef-scad "agentkit shell ~/projects/jef-scad -- claude"
```

Then run `/unsupervised-run`. Afterwards, review the PR and merge it once
CI is green. Then run the full suites in CI from the Actions tab
("wheels", "Run workflow", branch `dev`): they haven't run there yet, and
this is the code R8b will release.
