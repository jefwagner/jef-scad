# Unsupervised run: the shared edges, 2026-12-24

**Round-ended rods work, and the STEP files of cavities that touch the outside read back right.**
The survey of first-try models has 588 of 588 results right (489 before), and its new set, with the
round shapes turned, 764 of 764 (483 before). Nothing got worse in either.

One STEP file is still misread without a word, and it isn't one of yours: a lens-shaped cavity made
from two equal balls, each exactly through the other's centre. It touches nothing, it was misread
before this run too, and at any other spacing it reads right. It is in the backlog and the README.

Goal: `goal-2026-12-24-shared-edges.md`. Branch: `agent/2026-12-24-shared-edges`, off `dev` at
`9a1d646`.

## What was wrong

The goal's guess, one cause, was half right: the failures share a subject, two shapes with an edge
in one place, but had nine causes in different places. The main one is that two faces which only touch
leave no cut, so nothing made their edges one. No fix tests for a shape, a size or a position, and
none moves an operand.

Random models then found over a dozen more, most of them older than this run. Three matter outside this
goal:

- **A cavity could vanish without an error:** a box cut from a ball, both turned, came back uncut in
  11 of 60 turns.
- **The section of a cylinder by a plane could come out as an ellipse pointing the wrong way,** when
  rounding fell badly.
- **A point beside a solid could count as inside it,** when a test ray passed just outside a rim.

All of them, with the smallest model for each: `shared-edges-diagnosis.md`.

## Results

Every check in the goal's definition of done passes. The final runs were on the last code change,
one after the other, with nothing else running.

| Check | Base | Now |
|---|---|---|
| `cargo test --release` | 281 passed, 2 ignored | 283 passed, 2 ignored |
| clippy, fmt | clean | clean |
| `pytest` | 3912 passed, 23 skipped | the same, and 91 new tests pass; 12 min 14 s |
| `pytest -m grid` | 8383 passed, 5 expected failures | 8387 passed, 1 expected failure; 7 min 22 s |
| the fast set | 0 failed | 0 failed; 1 min 26 s |

No existing test changed. The version, `Cargo.lock` and `uv.lock` are as they were.

| Survey | Before | After | Worse |
|---|---|---|---|
| plain shapes at default positions | 489 of 588 | 588 of 588 | 0 |
| the same with round shapes turned, rods, stacked walls | 483 of 764 | 764 of 764 | 0 |
| 1600 random models, eight kinds of contact | not run | 6397 of 6400 | |

The three random results left raise errors, from two models (`shared-edges-sweeps.md`).

All of steps 2 to 6 is done, including the leftovers: a ball at (1, 1, 1), a cylinder that just fits in
a box, and the cylinder and cone that took half a minute (now 0.2 s). Four of the five grid cells
that were expected to fail now pass, though the goal left them out; which change did it wasn't
traced. The kind isn't closed: the smallest model in the backlog's G-6 entry still raises an error.

## Things to know when reviewing

- **Decision 3's error exists but nothing is known to reach it.** Contact along a whole edge is now
  joined in the solid, so every touching cavity found has a form that reads back right. The error is
  tested on a solid built by hand in Rust, and that a failed export leaves files alone is tested
  from Python with an empty result.
- **The lens is outside decision 3 as written,** which is about touching cavities. Refusing it would
  need a rule for one spacing of two balls, which decision 1 rules out.
- **`tests/grid_xfail.toml` only loses lines:** four cells and their heading.
- **Meshes of cones and balls change:** cones have fewer triangles, balls slightly different ones.

## New tolerances (decision 5)

No existing constant changed.

| Value | Relative to | Why |
|---|---|---|
| `BOX_SAG_REL` 1e-2 | a face's box | the boxes of curved edges are of sample points |
| `RIM_HIT_REL` 1e-3 | the solid | two hits of a ray that may be one crossing at a rim |
| `CURVED_EDGE_BAND` 1e-4 | the face | the existing band of a curved outline, now named; a hit within twice it is doubtful |
| 1e-14 | the coordinates | a distance that is only rounding is zero |
| 1e-6 of the line's range, 1e-6 rad | the section | samples either side of a crossing |
| 1e-6 | the section line | an edge that crosses it |
| 1e-9 | the face or the ellipse | a vertex or corner on a section; a cone's tip |
| 1e-6 and 1e-4 | the parameter range | the angle at which a trace arrives at a pole |
| 1e-3 of the fit target; 0.05 rad | the pcurve; the ellipse | a trace's ends; a step to a tangent corner |
| 1e-9 | the traced edge | how straight a piece must be to be a line |
| 1e-9 | the edge's range | a cut that is a piece of a split edge |
| 1e-6; 1e-12 | uv; the segment | the two sides of a slit; points on one line |
| 1e-6 rad | half a turn | mesh edges whose ends are opposite |
| 1e-9 | the edge | a mesh edge that ends at a tip or a pole |

## Next

- **For jef:** review and merge the PR; run the full suites from the Actions tab if you want them on
  the other platforms; then the release (R8b).
- `backlog.md`, "From the shared edges": the lens, slivers thinner than the vertex snap, and rims
  nearer to an edge than the default mesh follows.

## For the catalog

- jef-scad: shapes that share edges, rims, corners or points of contact now combine correctly,
  round-ended rods among them. 588 of 588 plain first-try models are right, up from 489.
- Lesson: random models around each kind of contact found more bugs than the reported cases did, and
  showed that two fixes which looked right fixed nothing. They were taken out.
