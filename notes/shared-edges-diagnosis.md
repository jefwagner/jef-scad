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

## What fixing them turned up

The random models of `shared-edges-sweeps.md` failed for reasons of their own once A to I were
out of the way. None is about one shape; most are older than this run.

**Curves and where they end** (`boolean.rs`)

- *Cancellation.* The section of a cylinder or cone by a plane nearly across its axis lost half
  its digits: `tr²/4 − det` for two nearly equal eigenvalues.
- *The ellipse pointed the wrong way.* Its major axis was taken from the eigenvector
  `(l1 − s22, s12)`, which is two rounding errors when the second base direction is nearly the
  axis: the section curve wasn't on the cylinder, and the cut was missing. Smallest:
  `corner-on-wall` 1017, placed.
- *Short pieces.* A section was sampled at even steps to see where it is on both faces, and a
  piece shorter than a step was missed. The points where the faces' edges cross the section, and
  their corners on it, are now samples too.
- *Traced ends.* A numerically traced curve ended where the tracing stopped, up to a step short
  of the face's edge, or ran on past a corner where it is tangent to the edge. It ends at the
  exact crossing.
- *Edges that start on the other surface*, and distances that are rounding noise where the two
  touch to a high order (a ball at (1,1,1) on a cylinder), gave crossings that aren't there or
  hid the one that is.
- *A cut along an edge that had been split since* kept the old edge.
- *The tip was a guess.* A line on a cone that started within a tenth of the model of the tip was
  taken to start at it.

**Putting the faces together** (`boolean.rs`, `pip2d.rs`, `pis.rs`, `raycast.rs`)

- *Slits.* A loop that goes along an edge and straight back is no boundary there. It is taken out.
- *Point in polygon counted along the wrong ray*, always the first axis, and skipped edges
  parallel to the ray it meant. A point level with a triangle's side was "inside".
- *A ray past a rim.* F again, from the other side: a ray that passes just outside a cylinder's
  end hits the cap, in the band a curved outline is given, and no wall: one hit, "inside". Such a
  ray doesn't count either if another is clear. Smallest: `same-wall` 1022, placed.

**The mesh** (`mesher.rs`, `refine.rs`)

- *Notches.* A face whose outline has a notch (a cone with a box's corner cut out at its tip) was
  meshed as a full grid; and clipping its triangles joined points across the tip or the notch.
- *Midpoints.* An edge is split over the middle of its chord. Between opposite seams of a
  cylinder that is on the axis, and lands anywhere; between two samples of a ball's great circle
  it is on that circle, at the sample between them, which got a second vertex there: "zero area".
  Smallest: `rod` 2007. Both now split in the middle of the face's own chart.
- *Edges with the same ends* sampled to the same two points, whatever they are, get a point each
  but one; and a flip may not make an edge that a face still to be meshed has.
- *A cone's length target* cut the straight lines to a slender cone's tip into thousands of
  pieces. A cone needs none: its deviation and angle are exact. One model's mesh went from 9 s to
  under 0.05 s.

**STEP** (`step.rs`)

- *Lined up is not touching.* The gap between a cavity and the outside is measured to the outer
  faces, not to their unbounded surfaces: a cavity in the planes of far notches touches nothing.
- **Not fixed: a lens of two equal balls, each through the other's centre**
  (`difference(cuboid(6,6,4), lens)`, unit balls 1 apart). OCP adds its volume. The file from
  before this run reads the same, the cavity needn't touch anything, and at 0.9998 or 1.0002
  apart it reads right. Changing the number of vertices or the order of the faces doesn't help;
  writing the void unreversed does, which would be wrong for every other reader. Likely
  (not traced inside OCP) it finds a shell's orientation along a normal of one face, and here
  every normal of a cap passes through the middle of the other cap, where its edges are.
