# Goal: jef-scad's flush unions and font letters: a sloped part on a flush union, and the letters "a" and "u"

## Approval

Approved by jef, 2026-12-24, in the session that drafted it. Approval covers
this exact text; a changed goal needs approving again.

**Base branch:** `dev` at or after `e6e5966` (PR #42, the docs site). Work on
`agent/<date>-flush-unions`, where `<date>` is the day the run starts, branched
from `dev`, and push it there. Never merge, and never push to `dev` or `main`.
Stop at once and report `blocked` if any of these fails:

- `python -c "import jef_scad, OCP, sphinx"` works in the worktree's own
  `.venv`, after `UV_PROJECT_ENVIRONMENT=$PWD/.venv uv sync --all-groups
  --all-extras`;
- `backlog.md` has the section "From the docs site (2026-12-24)", with five
  open entries;
- `command -v gh` is `/usr/local/bin/gh` (the `gh` extra's wrapper).

**Agent: Claude Code (jef's plan). No spend tracking:** `spend.py` doesn't
measure it and doesn't apply, so there is no dollar cap. Omit `--spend` from
`notify-jef`. The countable limits are:

- **Steps:** the Goal's steps, in order, each ending green and committed.
- **At most 14 commits** on the branch.
- **Wall clock: 8 hours** from the start of step 0. Keep the last hour for
  steps 5 and 6: at 7 hours, finish or revert the change in hand and go to
  step 5.
- **The flush unions (step 1): at most 4 hours.** Any other cause: at most 2
  hours. Within either, two failed attempts at one sub-problem end it: revert
  the attempt, record what was learned in `notes/` and `backlog.md`, and go on.
- If a usage-limit message appears, stop new work, commit, and close.

There is no one to ask during the run.

## Context

Read `AGENTS.md`, `backlog.md` ("From the docs site"), the limits in
`README.md`, `spec/boolean-ops.md`, `spec/meshing-export.md`, and
`notes/unsupervised-2026-12-24-shared-edges.md` first.

The next step for jef-scad is R8b, its first upload to PyPI. **jef has decided
that the release waits for the flush unions** (step 1). Writing the docs site's
examples found two ordinary models that fail. A look at them on 2026-12-24, on
`e6e5966`, found that the first is far wider than the backlog says.

### Flush unions

Unite two flat-sided parts that line up flush, then add a part with a sloped
face, and about half the time the union raises "open result: edge … has 1
coedges". The smallest case known:

```python
import jef_scad as js
floor = js.cuboid(6, 4, 1)
wall = js.cuboid(6, 1, 4).translate(0, 3, 0)
wedge = js.convex_hull([(x, y, z) for x in (2, 3) for y, z in ((1, 1), (2.5, 1), (2.5, 3))])
js.union(floor, wall, wedge)      # raises, though the wedge touches only the floor
js.union(wall, floor, wedge)      # works
```

For each base, 300 random wedges (150 with corners on a half-unit grid, 150
anywhere), each united and meshed in three orders:

| Base | wedge last fails | some order fails |
|---|---|---|
| one box | 0 | 0 |
| floor and wall, not flush: `cuboid(5, 2, 4).translate(.5, 3, -.5)` | 1 | 2 |
| floor and wall, flush (above) | 151 | 152 |
| two boxes stacked flush: `cuboid(6, 4, 1)`, and it at z = 1 | 2 | 15 |
| two boxes end to end: `cuboid(3, 4, 1)`, and it at x = 3 | 8 | 103 |

**The cause isn't known.** Measured, with the smallest case's wedge:

- **How the solid is stored matters, not its shape.** `union(floor, wall)` and
  `union(wall, floor)` have the same 16 vertices and 22 edges in STEP. The
  first fails with the wedge, the second works.
- **It isn't unmerged coplanar faces,** as `backlog.md` guesses.
  `union(floor, wall)` already has 8 faces, the same as an L extruded as one
  profile or cut from a box, and both of those work.
- The union does have 4 vertices those don't, in the middle of straight edges,
  where the operands' corners were: (0, 3, 0), (0, 4, 1), and both at x = 6.
  **They aren't enough to cause it:** an L extruded from a profile with those
  extra points fails for none of 150 random wedges, where the union fails for 77.
- An intersection of the failing solid with a big box around it still fails.
- `difference(union(floor, wall), wedge)` fails, and so does the union with the
  wall standing on the floor. A floor that ends at y = 3, where the wall starts,
  works.
- Turning each part by 0.3 about z makes the smallest case work, but of random
  models turned about a skew axis many still fail (221 of 600, against 290 of
  600 unturned, in a mix of one or two added parts).
- Some failures may be parts that really do touch only along an edge, which no
  manifold solid can represent. Not checked.
- Whether an earlier commit had this is unknown.

`tests/first_try_survey.py` and `tests/shared_edge_sweep.py` missed it.

### Letters

525 characters of `tests/data/DejaVuSans.ttf` (U+0021 to U+024F), at size 10,
each outline of `components()` extruded by 1 and meshed: 456 work and 69 fail.

| Characters | Error | Cause |
|---|---|---|
| "a", its accented forms, "ą", "ª": 17 | "mesh edge 493 is on an open boundary", at z = 0 | the mesher leaves a hole in the bottom face; at every size and deflection tried. The STEP file is right (OCP). Not traced |
| "u", "ı", accented "i" and "u", "š", "ż" and others: 38 | "contour 1 has zero area" | the font has a contour of one point (in "u" at (637, 1147)). `Path2D::finish` refuses the glyph |
| "Ç", "ç", "ę", "ş", "Ų", "ơ" and others: 14 | "face FaceId(0) loops 0 and 1 intersect" | the letter and its mark are contours that overlap |

In 18 other fonts of the DejaVu, STIX and Computer Modern families, "a" fails
in 4, and "g" and "q" in 1 (`cmss10`). Those fonts aren't in the repo.

Text needs `components()` before `extrude`: "multi-outer extrusion is not
implemented" is the documented limit, not a bug.

## Decisions (jef, 2026-12-24; don't reopen)

1. **Causes, not cases.** No fix may test for particular shapes, sizes,
   positions, orientations or characters. A rule stated in terms of the
   geometry is fine. Turning, nudging or reordering the operands behind the
   user's back is not, and neither is retrying in another order.
2. **`done` needs steps 1, 2 and 3:** the flush unions, "a" and "u".
3. **Changing what a boolean's result holds is the second choice.** First fix
   the cause with today's results kept: the same faces, edges and vertices.
   Only if it can't be fixed that way may a result be tidied, by merging
   coplanar faces that share an edge or dropping a vertex in the middle of a
   straight edge. That changes what `faces()` and STEP files hold, so the
   summary then opens with it and says why the first way failed, and the
   changelog and `spec/boolean-ops.md` say it too. Faces of different colors
   never merge. If an existing test would have to change, don't do it.
4. **A stray contour is skipped only when reading a font.** A contour from a
   font that has no area because it is a point, or runs back along itself, is
   dropped. `Path2D.finish()` still refuses one that a user draws.
5. **Overlapping letters aren't united.** They get a clear `ValueError` that
   says the outlines overlap, instead of an internal message. Uniting 2D
   outlines is a feature of its own: a `backlog.md` entry.
6. **No silently wrong result.** A fix that turns an error into a solid with
   the wrong volume is worse than the error.
7. **`tests/` is the contract.** Existing tests don't change. If one holds
   behaviour that a decision here changes, leave both alone, record it, and
   tell jef.
8. **No loosened tolerances.** No existing tolerance constant changes. A new
   one needs a stated reason, must be relative to the feature it measures, and
   is listed in the summary.
9. **No release work:** the version stays 0.1.0; no tag, no upload.

## Goal

### Step 0: base

Create the worktree, build, and record the base in `notes/flush-unions-base.md`:
`cargo test --release`, `pytest`, the fast set, `pytest -m grid`, and the
totals of `tests/first_try_survey.py` and `tests/shared_edge_sweep.py`.

Write `tests/flush_union_sweep.py`, a script like `shared_edge_sweep.py`, with
seeds, that runs in parallel and takes about a minute by default. It covers:

- the five bases of the table, and an L, a T and a box corner of three plates,
  each flush; both on round numbers and off them;
- one to three added parts with sloped faces: wedges, pyramids and hulls of
  random points, clear of the base, touching it, and sunk into it;
- union in several orders, difference both ways, and intersection;
- the whole model as it is, and turned by a random rotation.

**It checks volume, not only success:** against a result that doesn't come
from the same boolean, such as OCP's boolean of the same shapes, or
inclusion–exclusion over convex pieces clipped in the script. It also checks
that the mesh is closed, manifold and faces outward. It counts apart the models
whose true result isn't manifold (parts that meet only along an edge or at a
point): an error is right there. Commit the base's counts.

### Step 1: the flush unions

Trace the smallest case to its cause before changing anything, and write the
cause down in `notes/flush-unions.md`. Comparing the two orders, which differ
only in how the solid is stored, is the place to start. Then fix it, wherever
it is. Unit tests in Rust hold the rule; `tests/test_flush_unions.py` holds
named models: the rib of `backlog.md` in all six orders, the smallest case
above, the difference and the intersection, the T and the box corner, and the
same models turned.

Then run the sweep on 3000 models or more. Each failure left that isn't
"not manifold" is traced and fixed within the limits, or goes in `backlog.md`
with its smallest case and, if known, its cause. Include the failures of the
other bases in the table.

**The bar for step 1:** no wrong volume anywhere; every named model right; and
at least 99% right of the sweep's manifold models, on every base and for every
operation. Report the counts for each, whatever they are.

### Step 2: the letter "a"

Trace why the bottom face's mesh has a hole, and fix it in the mesher. The
smallest outline that shows it becomes a test, drawn as a `Path2D`, so that it
doesn't rest on the font.

### Step 3: stray contours and overlapping ones

- Decision 4, in the font reader. `font_glyph` and `font_text` both.
- Decision 5. Find where the check belongs: the error must come for
  `extrude`, `revolve`, `mesh`, `export_step` and a boolean, whichever first
  needs the solid, and must not refuse an outline that works today. Check
  whether a STEP file of such a letter is written today, and whether it is
  wrong; if so, say so in the summary.

### Step 4: every letter

`tests/test_font_letters.py`: every character of the 525 is read, extruded by
outline and meshed, with the volume equal to the outline's area times the
height within the mesh's deflection; or gives decision 5's error, for an exact
list of characters. Every ASCII letter and digit is engraved into a plate, and
the engraved volume checked. Mark `slow` what takes over about 2 s, with a few
letters, "a" and "u" among them, in the fast set. If other fonts are found in
the environment (matplotlib's, for instance), run them once by hand, and
report the counts.

### Step 5: the docs

- `README.md`, and the site (`docs/guides/booleans.md`, whose example of the
  failing rib will stop raising and so fail its test; the end of
  `docs/tutorials/nameplate.md`; `docs/limits.md` if it says more than the
  README): take out what is fixed, and say what remains in a user's words, with
  a way round it. Build the site with `-W`, and look at each changed picture.
- `spec/boolean-ops.md`, `spec/meshing-export.md` and the stub's docstrings:
  the new rules, where there are any.
- `backlog.md`: closed entries move, whole, to
  `notes/backlog-closed-2026-12.md`, with the rib's wrong guess about coplanar
  faces corrected. New ones for what is left, and for uniting 2D outlines.
- `AGENTS.md`'s Status and layout, and `notes/remaining-work.md` under R8b.
  Three lines in those two files still call `notes/ci/docs.yml` a draft for jef
  to install; it is now `.github/workflows/docs.yml`, installed. Correct them.

### Step 6: the PR

After `close-chunk` and before `notify-jef`, open a PR with `gh pr create`
from the branch into `dev`: a one-line title, and the summary's opening and
results as the body. Never merge it, and never run `gh auth`. If it fails,
record the error in the summary and in the notification. Wait for its CI, and
fix what fails; a job that failed for reasons outside the repo is reported, not
fixed.

## Definition of done

| Check | Expect |
|---|---|
| step 1's bar | met; the counts before and after are in the summary |
| "a" | meshes at sizes 1, 10 and 100, and at deflections 0.001, 0.05 and 1; the small outline is tested |
| "u" and the other stray contours | work; a user's own contour without area is still refused |
| the 525 characters | each right, or on the exact list with decision 5's error |
| both older survey scripts | recorded before and after; no result worse |
| `cargo test --release` | no fewer passing than the base; 0 failed |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | clean |
| `pytest` | every base test still collected, with the base's result; 0 failed; under 15 minutes |
| `pytest -m grid` | no cell worse than the base; under 15 minutes |
| `pytest -m "not slow and not grid"` | 0 failed; under 2 minutes |
| the docs site | builds with `-W`; its example tests pass |
| `git diff <base> -- tests/` | new files only; `tests/grid_xfail.toml` may lose lines |
| `mypy.stubtest` | passes; the allowlist is empty |
| the version, `Cargo.lock`, `uv.lock` | unchanged |
| the PR | opened, or the error recorded |

The base's `pytest` takes 13 of its 15 minutes, and the fast set 1.5 of 2. All
new tests together add at most 60 seconds to `pytest` and 10 to the fast set.
Don't make room by marking existing tests `slow`.

Run `cargo test` and both full suites on the last code change, one after the
other, with nothing else running, since a loaded machine breaks the time
checks. If only a time check fails, rerun it once alone. The machine has 12
cores and about 7 GB of memory, and the grid fills it.

The run is `done` if every check passes. Otherwise it is `partial`, with
what's left in the summary and `backlog.md` (`notify-jef` has no `partial`:
send `blocked` and say so in the subject). Keep the subject short.

The end of the run follows `unsupervised-run`, with the summary in
`notes/unsupervised-<date>-flush-unions.md`, a copy of this goal in
`notes/goal-<date>-flush-unions.md`, and a "For the catalog" section. The
summary opens with **whether the release can go ahead**: whether a sloped part
on a flush union now works, how often, and what still fails. Then the letters.
The changelog entry names this goal. Delete every worktree and scratch
directory the run creates, or name each one left and why.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml` or `.github/`.** The PAT
  can't push workflow changes, by design. If CI needs an edit, put the exact
  text at the top of the summary for jef.
- **Out of scope:** R8b (publishing, the version, tags); uniting 2D outlines;
  extruding several outlines at once; the other three entries of "From the docs
  site" (a torus off its axis, `faces()` on curved faces, `print_mesh`); G-6's
  last cell; every other kernel, mesher and STEP item in `backlog.md`.
- No new dependencies, in Rust or Python. No new font in the repo.
- Don't change an expectation in the table to make it pass.
- Never amend, force-push, or use a bare `git stash` (the stash is shared
  between worktrees).
- Stage paths explicitly; no `git commit -am`.

## Hand-off (jef)

- Review the PR, wait for its CI, and merge it.
- If the flush unions are fixed: the release, R8b. Merging `dev` into `main`
  publishes the docs site.
- If they aren't: decide from the summary's counts what the release waits for.
