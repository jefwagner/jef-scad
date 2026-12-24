# Shared edges: the diagnosis

Goal: `goal-2026-12-24-shared-edges.md`. Traced 2026-12-24 on `dev` at `9a1d646`.

The hypothesis in the goal, "one cause: a cut that lands on an edge that already exists", is
half right. The failures share that subject but have separate causes in separate places, and
three more that the survey didn't point at came out of tracing them.

| | Cause | Smallest model that has it alone | The fix, in terms of the geometry |
|---|---|---|---|
| A | An edge of one operand lies on an edge of the other and **no cut runs there** (the faces only touch, or are tangent), so nothing makes the two one edge. The result has two edges with one face each: "open result". | `union(cylinder(1,3), sphere(1))`; `union(cylinder(1,1), cylinder(1,2))` | When the kept faces are put together, two edges in one place that lack a partner are one edge. |
| B | Points where an edge of one operand **crosses an edge** of the other were looked for only between edges of coplanar plane faces. A rim in the plane of a ball's equator crosses the equator, and the ball's faces aren't planes. | `union(cylinder(1,2).translate(1,0,0), sphere(1))` | Look for edge–edge points between any two edges of which one is a circular or elliptical arc. |
| C | A cut along a rim that is already in pieces **used the whole old edge**, which is no longer part of any face, or built the whole arc again over the pieces: "cut pcurve leaves its face uv domain". | `union(cylinder(1,1), cylinder(1,1).rotate_z(0.7).translate(0,0,1))` | A cut may reuse only an edge a face still has, and a section along a rim is the rim's own pieces. |
| D | The check of an edge's length against its curve is relative to the edge. An edge of length zero (a ball's pole, a cone's tip) **exactly at the origin** has no size, so the bar was 1e-37. | `sphere(1).translate(0,0,1).export_step(...)`, no boolean at all | Measure a zero-length edge against its face. |
| E | A cone's **tip has no angle**. A cut to it couldn't be projected; and in the face's (angle, height) chart all the cuts that end there leave in one direction, so they couldn't be put in order. | `difference(cuboid(1,1,1), cone(1,1))` | A generator has one angle, its other end's. The tip is a row of the chart, as a ball's pole already was. |
| F | Whether a point is inside a solid was decided by **counting a ray's hits**, and a ray that leaves just inside a rim hits both the wall and the cap: an even count, "outside". | sweep `box-edge`, seed 11 | A ray with two hits closer than a face's own accuracy doesn't count if another ray is clear. |
| G | A cavity was given to an outer shell by **bounding boxes**, and a tilted ball's is that of sample points, a little too small. The cavity was dropped **without an error**: the solid came back uncut. | `difference(ball, box)`, both turned: 11 of 60 turns | A cavity belongs to the shell it is inside of, decided by a point. |
| H | Pairs of faces were skipped by the same boxes. A tilted ball's bulge reaches out of the box of its edges. | `difference(sphere(1).rotate_x(pi/4), slab above 0.9)` | The box of a ball's face is the ball's. |
| I | A curve that ends at a ball's pole took **an arbitrary angle there**, so its trace on the ball began with a jump. | `cylinder(1,1).translate(1,0,0)` and `sphere(1).rotate_z(pi/2)` | The angle is the one the curve arrives at. |

A, B and C explain every rod, equator plane, base circle, stacked and equal wall and box edge
of the goal's table. G and H are older than this run and have nothing to do with shared edges:
the random models found them. G was the only one that gave a wrong solid.

## The STEP files

The files were right. OCP decides whether an inner shell is a void or a second solid by
classifying the first vertices it finds on the shell, and a vertex that lies on the outside
surface is neither in nor out. Adding one vertex off the surface isn't enough by itself: it
also has to come first. Two causes:

- **A cavity that touches at points** (the ball and the cone in the box) starts at a contact.
  Written starting at a vertex off the outside, it reads back right. A cavity whose vertices
  are all on the outside gets one in the middle of an edge that isn't.
- **A cavity whose rim lies on the outside** (the cone's base circle on the ball) isn't a
  cavity: the solid is in two pieces that meet along the rim. This one is the kernel's, where
  the pieces are assembled: cause A again, between a cavity and the outside.

## The mesh of a cavity that touches a wall along a line

`difference(cylinder(2,3), cylinder(1,1).translate(1,0,1))` read back right but didn't mesh:
the contact leaves two straight edges between the same two vertices, which made one mesh edge
with four faces. The second one now gets a vertex of its own.
