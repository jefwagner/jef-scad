# The first-use fixes: run report

**The unit sphere minus the unit box is fixed,** with the other three operations, at scales 1e-3,
1 and 1e3, and rotated. **The survey of first-try models found many more failures than that one:** 170 of
588 results were wrong before the fix and 99 are now. They are mostly errors, not wrong
solids, but they are ordinary models: a radius-1, height-1 cylinder with a unit box, or a cylinder on a
sphere of the same radius. All six findings of the pre-release cleanup are closed.

**For jef to decide before R8b:** whether to upload with those 99 as documented limits. The README
lists them with a way around. The largest kinds are a flat base in the plane of a sphere's equator
(24 results), and a box edge along a cylinder and a cylinder on a sphere's equator (16 each).

Goal: `goal-2026-12-24-first-use-fixes.md`. Branch `agent/2026-12-24-first-use-fixes`, from `dev` at
`7855962`. Status: done.

## Results

| Check | Base | Now |
|---|---|---|
| `cargo test --release` | 281 passed, 2 ignored | the same |
| clippy, `cargo fmt --check` | clean | clean |
| `pytest` | 3781 passed, 23 skipped | 3912 passed, 23 skipped; every base test has its base result; 12 min 34 s |
| `pytest -m grid` | 8383 passed, 5 xfailed | identical, cell by cell; 13 min 19 s |
| the fast set | | 1445 passed, 1 skipped; 1 min 18 s |
| existing tests | | only `test_readme.py`, as decision 5 allows; `grid_xfail.toml` unchanged |
| `mypy.stubtest` | | passes, the allowlist is empty |
| version, `Cargo.lock`, `uv.lock` | | unchanged |
| the unpacked sdist's README tests | 1 failed | all 3 pass |
| the survey | 418 of 588 right | 489 right, none worse |

Both suites ran plainly, one after the other, on the last code change. Only docs and the
README test's exception were committed after it, and the exception was in the tree for the
run. The timed fast set is from that run too.

## What was done

- **Text without a size** (step 1): `font_glyph` and `font_text` normalize the winding either way.
  Bounds are unchanged, and sized paths are identical to the old build's over the test
  font's Latin and Greek glyphs.
- **File errors** (step 2) name the path in every exporter, reader and font function.
- **An empty result** (step 3): `export_step` raises `RuntimeError`, "the result is empty", before
  it opens the file.
- **The survey** (step 4): `tests/first_try_survey.py`, results in `first-try-survey-2026-12.md`.
- **The sphere and the box** (step 5), four causes. Neither suspect in the goal fails alone.
  1. The corner was two vertices, one per operand, and the cut joined only one.
  2. An arc ending tangent to the box's edge had its end off by about 2e-7.
  3. A sphere's latitude came from `asin`, too coarse to recognise the pole.
  4. A shell's volume sign was estimated from the world origin, and a small curved solid away
     from it could be dropped without an error.
- **The docs** (step 6): the specs, the README's limits, nine new backlog entries.

**The fourth cause was a silent wrong result in code about to be released:** `sphere(1)` and
`cuboid(2, 2, 2)`, both moved by (-10, -10, -10), had an empty intersection. No test or grid cell
had it. A sweep of 300 random placements found it, and 20 random placements are now a test.

**Tolerances** (decision 6): no constant changed and none was added. The corner rule reuses
the vertex snap and the existing 1e-9 of the section's size. The end search may now take 60 steps
instead of 8, and past the eighth stops when a step is below 1e-12.

## Notes

- **The survey's commit message is wrong on one point.** It calls a unit sphere minus a unit cone a
  wrong solid. The solid and its mesh are right; OCP reads its STEP file inside out.
- The base (step 0) was measured beside steps 1 to 4, in a second worktree on the unchanged commit,
  so its commit comes after theirs.
- An early version of the fix broke two survey results that had been right. Comparing the
  survey before and after showed it; the final version keeps both, and one is a test.
- The survey was run with OCP's own boolean as a second opinion: every result that passes agrees
  with it within 1e-5 of the larger shape.
- 8 commits; step 5 took under an hour. No test held the old behaviour of decisions 1 to 3.
- Both worktrees (this branch's and the base's) and the scratch files were deleted at the end.
  `/workspace/goal.md` is left where jef put it.

## Next

1. Review and merge the PR once CI is green, then run the full suites from the Actions tab.
2. Decide what of the survey, if anything, comes before R8b. Rerunning
   `python tests/first_try_survey.py --workers 9` takes about two and a half minutes.

## For the catalog

- jef-scad: a unit sphere minus a unit box works; text can be extruded without giving a size.
- A grid of placements chosen by design can pass at 99.9% while round-number models, the
  first thing a user types, fail at 29%. Test the defaults as well.
- `asin(z / r)` loses half its digits near a pole; use `atan2` of the axial and radial parts.
- A volume used for its sign should be measured from the body's own centre, not the origin.
- Random rotations and offsets of one fixed case found what fixed scales and rotations missed.
