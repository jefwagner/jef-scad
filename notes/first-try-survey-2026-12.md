# A survey of first-try models, December 2026

Step 4 of `goal-2026-12-24-first-use-fixes.md`: what a new user types first, measured before
any kernel change. `tests/first_try_survey.py` runs every ordered pair of
`cuboid(1,1,1)`, `cuboid(2,2,2)`, `sphere(1)`, `sphere(2)`, `cylinder(1,1)`, `cylinder(1,2)`
and `cone(1,1)`, with the second shape at its default position, moved by (1, 0, 0) and moved
by (1, 1, 1), through `union`, `intersection` and both differences: 7 × 7 × 3 × 4 = 588
results. Each is judged as a grid cell is: no unexpected error, a STEP file OCP reads as
valid, a watertight, manifold, outward mesh, and inclusion–exclusion within the grid's
tolerance.

## Before the fix: 418 of 588 right, 170 wrong

By position: 68 default, 76 moved by (1, 0, 0), 26 moved by (1, 1, 1). Every result that
passed also agrees with OCP's own boolean of the two operands. 166 of the failures raise an
error or can't be meshed; **2 are wrong solids returned without an error**
(`difference(sphere(1), cone(1, 1))` and the same from the other side), and 2 more export a
STEP file that OCP reads as more than one solid.

The grid passes 8383 of 8388 cells because it places its shapes to overlap clearly or to
coincide by design. Round numbers at default positions do neither: they put corners, rims,
seams and points of tangency on each other.

A default-position pair is run in both orders, so it has 8 results; the order matters only
for which difference is which.

| First | Second | Second's position | Wrong | Errors |
|---|---|---|---|---|
| cuboid(1,1,1) | sphere(1) | default | 8 of 8 | RuntimeError: boolean: DCEL cycle emitted a non-contiguous loop; RuntimeError: open result: edge # has 1 coedges |
| cuboid(1,1,1) | cylinder(1,1) | default | 8 of 8 | RuntimeError: open result: edge # has 1 coedges |
| cuboid(1,1,1) | cylinder(1,2) | default | 8 of 8 | RuntimeError: edge endpoints do not match its vertices |
| cone(1,1) | cuboid(1,1,1) | default | 8 of 8 | RuntimeError: open result: edge # has 1 coedges; RuntimeError: open result: edge # has 3 coedges; ValueError: boolean: cannot project onto face |
| cuboid(2,2,2) | sphere(2) | default | 8 of 8 | RuntimeError: boolean: DCEL cycle emitted a non-contiguous loop; RuntimeError: open result: edge # has 1 coedges |
| cylinder(1,1) | sphere(1) | default | 8 of 8 | RuntimeError: open result: edge # has 1 coedges |
| cylinder(1,2) | sphere(1) | default | 8 of 8 | RuntimeError: open result: edge # has 1 coedges |
| cone(1,1) | sphere(1) | default | 2 of 8 | wrong volume: disagrees with union, intersection, a-b by 1.5 of the operands (inclusion-exclusion); wrong volume: disagrees with union, intersection, b-a by 1.5 of the operands (inclusion-exclusion) |
| cylinder(1,1) | cylinder(1,2) | default | 2 of 8 | RuntimeError: open result: edge # has 1 coedges |
| cone(1,1) | cylinder(1,1) | default | 4 of 8 | RuntimeError: open result: edge # has 1 coedges |
| cone(1,1) | cylinder(1,2) | default | 4 of 8 | RuntimeError: open result: edge # has 1 coedges |
| cuboid(1,1,1) | sphere(1) | x+1 | 4 of 4 | RuntimeError: boolean: DCEL cycle emitted a non-contiguous loop; RuntimeError: open result: edge # has 1 coedges |
| cuboid(1,1,1) | cylinder(1,1) | x+1 | 4 of 4 | RuntimeError: open result: edge # has 1 coedges |
| cuboid(1,1,1) | cylinder(1,2) | x+1 | 4 of 4 | RuntimeError: edge endpoints do not match its vertices |
| cuboid(1,1,1) | cone(1,1) | x+1 | 4 of 4 | RuntimeError: open result: edge # has 3 coedges; ValueError: boolean: cannot project onto face |
| cuboid(2,2,2) | sphere(1) | x+1 | 4 of 4 | RuntimeError: open result: edge # has 1 coedges |
| cuboid(2,2,2) | cylinder(1,2) | x+1 | 4 of 4 | RuntimeError: open result: edge # has 1 coedges |
| sphere(1) | cylinder(1,1) | x+1 | 4 of 4 | RuntimeError: boolean: DCEL cycle emitted a non-contiguous loop; RuntimeError: open result: edge # has 1 coedges; RuntimeError: open result: edge # has 3 coedges |
| sphere(1) | cylinder(1,2) | x+1 | 4 of 4 | RuntimeError: open result: edge # has 1 coedges |
| sphere(1) | cone(1,1) | x+1 | 4 of 4 | RuntimeError: open result: edge # has 1 coedges |
| sphere(2) | cuboid(1,1,1) | x+1 | 4 of 4 | RuntimeError: open result: edge # has 1 coedges |
| sphere(2) | cylinder(1,1) | x+1 | 4 of 4 | RuntimeError: open result: edge # has 1 coedges; RuntimeError: open result: edge # has 3 coedges |
| sphere(2) | cylinder(1,2) | x+1 | 4 of 4 | RuntimeError: boolean: DCEL cycle emitted a non-contiguous loop; RuntimeError: open result: edge # has 1 coedges |
| cylinder(1,1) | sphere(1) | x+1 | 4 of 4 | RuntimeError: boolean: DCEL cycle emitted a non-contiguous loop; RuntimeError: open result: edge # has 1 coedges |
| cylinder(1,1) | sphere(2) | x+1 | 4 of 4 | RuntimeError: open result: edge # has 1 coedges; RuntimeError: open result: edge # has 3 coedges |
| cylinder(1,1) | cone(1,1) | x+1 | 4 of 4 | RuntimeError: open result: edge # has 1 coedges; RuntimeError: open result: edge # has 3 coedges |
| cylinder(1,2) | sphere(1) | x+1 | 4 of 4 | RuntimeError: open result: edge # has 1 coedges |
| cylinder(1,2) | sphere(2) | x+1 | 4 of 4 | RuntimeError: boolean: DCEL cycle emitted a non-contiguous loop; RuntimeError: open result: edge # has 1 coedges |
| cone(1,1) | sphere(1) | x+1 | 4 of 4 | RuntimeError: open result: edge # has 1 coedges |
| cone(1,1) | cylinder(1,1) | x+1 | 4 of 4 | RuntimeError: open result: edge # has 1 coedges; RuntimeError: open result: edge # has 3 coedges |
| cuboid(1,1,1) | sphere(1) | xyz+1 | 4 of 4 | RuntimeError: boolean: DCEL cycle emitted a non-contiguous loop; RuntimeError: open result: edge # has 1 coedges |
| cuboid(2,2,2) | sphere(1) | xyz+1 | 1 of 4 | OCP reads # solids, the kernel has 1 |
| cuboid(2,2,2) | cylinder(1,1) | xyz+1 | 3 of 4 | RuntimeError: open result: edge # has 1 coedges; mesh failed: RuntimeError: failed to triangulate face with holes |
| cuboid(2,2,2) | cylinder(1,2) | xyz+1 | 1 of 4 | mesh failed: RuntimeError: mesh vertex # is isolated |
| cuboid(2,2,2) | cone(1,1) | xyz+1 | 1 of 4 | OCP reads # solids, the kernel has 1 |
| cylinder(1,1) | sphere(1) | xyz+1 | 4 of 4 | RuntimeError: open result: edge # has 1 coedges |
| cylinder(1,1) | sphere(2) | xyz+1 | 4 of 4 | RuntimeError: open result: edge # has 1 coedges |
| cylinder(1,2) | sphere(2) | xyz+1 | 4 of 4 | RuntimeError: edge endpoints do not match its vertices |
| cone(1,1) | sphere(2) | xyz+1 | 4 of 4 | RuntimeError: edge endpoints do not match its vertices |
