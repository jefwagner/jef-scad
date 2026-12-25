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
passed also agrees with OCP's own boolean of the two operands. Most failures raise an error.
Four give a correct solid whose STEP file OCP misreads: a sphere minus a cone inscribed in it (both
orders, read inside out, volume -pi) and `cuboid(2, 2, 2)` minus a sphere or cone that just
fits in it (read as two solids). Two unions don't mesh. (The commit that added this note called
the sphere minus the cone a wrong solid. It isn't: its mesh has volume pi.)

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

## The sphere and the box

The goal named two suspects for `difference(sphere(1), cuboid(1, 1, 1))`: a box corner on the
sphere, and a box face tangent there. Neither fails alone (a corner at (2, 3, 6)/7; the face
x = 1 with its corners elsewhere). The causes were:

1. **Two vertices at one point.** (1, 0, 0) is a vertex of the sphere (its equator and seam) and
   of the box. A cut ending there joined only one of them, so the box's faces weren't split.
   `cuboid(1, 2, 3)` shows this one alone.
2. **A tangent end.** The arc ends tangent to the box's edge, a double root, found only to
   about 2e-7. `cuboid(0.6, 1, 0.8)`, with no tangent face, shows this one.
3. **The pole.** Latitude by `asin` is good to 1.5e-8 near a pole, and the test for "this is the
   pole" allows 1e-9, so some rotated copies failed.
4. **The sign of a shell's volume,** estimated from the world origin with one point per face. Found
   by a sweep of 300 random placements of the pair: 8 came back empty without an error.
   It wasn't specific to this pair: on the old code `sphere(1)` and `cuboid(2, 2, 2)`, both moved
   by (-10, -10, -10), have an empty intersection, and 32 of 60 random placements of
   the two fail, by this cause or the third. After the fix, 0 of 300 and 0 of 60.

## After the fix: 489 of 588 right, 99 wrong

71 results were fixed and none got worse. An early version broke two, `cylinder(1, 2)` with
`cuboid(1, 1, 1)` at (1, 0, 0), which only this comparison showed; the final one keeps them.
Fixed, all four operations each: `cuboid(1,1,1)` with `sphere(1)` in every position, and with
`cylinder(1,2)`; `cuboid(2,2,2)` with `sphere(2)`, and with `sphere(1)` at (1, 0, 0); `sphere(2)`
with `cuboid(1,1,1)` and both cylinders at (1, 0, 0), in either order; and `cylinder(1,1)` with
`cone(1,1)` at (1, 0, 0). Also three of the four of `cone(1,1)` with `cuboid(1,1,1)`.

What remains, by likely cause (smallest cases and what works nearby: `backlog.md`, "From the
first-use fixes"):

| Likely cause | Results |
|---|---|
| A flat base in the plane of a sphere's equator, off centre | 24 |
| A box edge along a cylinder's side, both ends flush | 16 |
| A cylinder standing on a sphere's equator, same radius | 16 |
| A cylinder or cone and a sphere at (1, 1, 1) | 16 |
| Two round solids on the same base circle | 10 |
| A box corner on a cone's apex | 9 |
| A round solid that just fits inside a box | 6 |
| A sphere minus an inscribed cone, read inside out by OCP | 2 |

Two of the nine at the apex are right by OCP's volume but count as wrong, since no other
operation of the pair succeeded to check them against. Moving or resizing one shape by 0.01
made all four operations work and mesh in the twelve cases tried, at least one of each kind that
raises an error or doesn't mesh. For the results OCP misreads, making the inner shape 0.99 as wide
works; lowering the inscribed cone by 0.01 doesn't.

## After the shared edges: 588 of 588 right

Run `agent/2026-12-24-shared-edges`, the same day, went after the causes above
(`notes/shared-edges-diagnosis.md`). None of the 588 results is wrong, and none got worse. A
second set, `--set turned`, repeats the round pairs with the second shape turned about its own axis
by 0.7 and by a quarter turn, and adds round-ended rods and stacked and equal walls: 483 of 764
before, 764 of 764 after. Random models of the same contacts: `notes/shared-edges-sweeps.md`.
