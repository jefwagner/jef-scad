# jef-scad

<!-- docs:intro -->
jef-scad is a solid-modelling kernel written in Rust, with a Python API for building parts
in code. You describe a part from primitives, 2D profiles, extrusions, revolves and
booleans. jef-scad computes an exact boundary representation: a circle stays a circle,
and a cylinder stays a cylinder, through every boolean and transform. It writes AP242
STEP files with the exact surfaces, for CAD and CNC, and meshes only when you ask, at
the resolution you choose, for STL and 3D printing. Flush and coincident faces are
resolved exactly, without the thin slivers floating-point CSG leaves. Its first
application is engraved D&D dice.

**Status:** beta, version 0.1.0, not yet on PyPI. The API may still change before 1.0.
<!-- docs:end-intro -->

## Install

<!-- docs:install -->
From the beta release on:

```sh
pip install jef-scad
```

The package has no required dependencies. The notebook viewers, `jef_scad.viewers`, need
the `viewer` extra:

```sh
pip install "jef-scad[viewer]"
```

From source, with a Rust toolchain (1.85 or later) and Python 3.12 or later:

```sh
git clone https://github.com/jefwagner/jef-scad.git
cd jef-scad
pip install .                # or, for development, in a virtual environment:
pip install maturin
maturin develop --release --features extension-module
```
<!-- docs:end-install -->

## Quickstart

A plate with a round boss, a through hole and a slot. It is exported as STEP, then
meshed and exported as STL:

```python
import math

import jef_scad as js

# A 40 x 30 x 5 plate with a round boss, a through hole and a slot.
plate = js.cuboid(40, 30, 5)                     # spans (0, 0, 0) to (40, 30, 5)
boss = js.cylinder(8, 10).translate(20, 15, 0)   # radius 8, from z = 0 to 10
hole = js.cylinder(4, 20).translate(20, 15, -5)
slot = (
    js.Path2D()
    .start_contour(6, 21)
    .line_to(14, 21)
    .arc_to(14, 24, 3, -math.pi / 2, math.pi / 2)
    .line_to(6, 27)
    .arc_to(6, 24, 3, math.pi / 2, 3 * math.pi / 2)
    .close()
)
part = js.difference(js.union(plate, boss), hole, js.extrude(slot, 10).translate(0, 0, -2))

part.export_step("part.step")      # exact planes, cylinders and arcs
mesh = part.mesh()                 # triangulated only now
mesh.export_stl("part.stl")

print(part.num_solids(), len(part.faces()))       # 1 17
print(sorted({face["surface"] for face in part.faces()}))  # ['cylinder', 'extrusion', 'plane']
exact = 6000 + math.pi * 8**2 * 5 - math.pi * 4**2 * 10 - 5 * (8 * 6 + math.pi * 3**2)
assert abs(mesh.volume() - exact) < 1e-3 * exact and mesh.is_watertight()
```

A knob revolved from an `(r, z)` profile about the z axis, then stretched, tilted and
colored. Transforms apply in call order, and every call returns a new value, leaving
the old one unchanged:

```python
profile = (
    js.Path2D()
    .start_contour(0, 0)
    .line_to(6, 0)
    .line_to(6, 4)
    .arc_to(4, 4, 2, 0, math.pi / 2)
    .line_to(0, 6)
    .close()
)
knob = js.revolve(profile).scale(1, 1, 1.5).rotate((1, 1, 0), 0.4).translate(20, 15, 10)
knob.color(js.Color.from_hex("#d08030")).export_step("knob.step")
```

Angles are radians everywhere. Geometry the beta can't build exactly raises a
`ValueError` naming what's missing. For example, an arc whose circle reaches the
axis gives "a revolved arc whose circle reaches the axis (a horn or spindle torus) is
not supported". A boolean that can't be completed raises a `RuntimeError`.

## What's supported

<!-- docs:supported -->
| | |
|---|---|
| Solids | `cuboid`, `sphere`, `cylinder`, `cone`, a torus (a revolved circle), `convex_hull`, `pyramid` |
| Profiles (`Path2D`) | lines, circular and elliptical arcs, quadratic and cubic Béziers, holes; glyphs and text from a TTF font |
| Extrude, revolve | `extrude` of any profile; `revolve` of a profile of lines and circular arcs |
| Booleans | `union`, `intersection`, `difference`, on any number of solids |
| Transforms | translations, rotations, reflections, and non-uniform scale wherever the result is exact (a scaled sphere is an exact ellipsoid) |
| Output | STEP (AP242, exact surfaces), STL, OBJ; meshes on demand, with Delaunay refinement for printing |

The kernel is measured by a geometry grid: 16 shapes × 4 ops × 7 placements × 3
transforms, 8388 cells. Each result is checked against closed-form volumes, read back
through OpenCascade, and meshed watertight. In the beta's supported matrix, clear
overlaps pass 1956 of 1956 (100%). Other placements pass 3497 of 3498 (99.97%):
touching, flush, contained, coincident and equal-radius. The details are in
[the grid notes](https://github.com/jefwagner/jef-scad/blob/main/notes/grid-2026-12.md).
<!-- docs:end-supported -->

<!-- docs:limits -->
These raise a named error in the beta:

- revolves of quadratic or cubic Bézier profiles;
- a curved extrusion wall against a torus;
- a torus against another torus, or against a cylinder, a cone or a sphere that isn't on its
  axis (flat cuts work anywhere);
- an elliptic torus (a scaled torus) against a curved surface that isn't affinely
  coaxial with it;
- horn and spindle tori;
- a non-uniform scale after a rotation that shears a circle's frame (scale first, then
  rotate);
- STEP import (jef-scad writes STEP but doesn't read it);
- some booleans of two scaled revolves whose walls coincide (1 cell of the grid).

Shapes may touch, share edges and line up at round numbers: a ball on the end of a rod, a cylinder
that just fits in a box, a corner on a cone's tip. A few things still go wrong:

- two edges that nearly coincide but don't, a few millionths of the model apart (a ball on a
  rod's end, turned by a fraction of a degree), raise a `RuntimeError`. Line them up exactly, or
  move them clearly apart;
- an edge very close to a rim can make `mesh()` fail with "self-intersecting". Pass a smaller
  `linear_deflection`;
- a lens-shaped cavity made from two equal balls, each exactly through the other's centre, may be
  misread from its STEP file by other CAD programs (its mesh is right). Change the distance
  between the balls by a thousandth;
- two sloped parts cut from a box can fail when a corner or an edge of one just reaches the box's
  outside from within, or passes a few millionths from the other. Move it clearly through, or
  clearly short;
- a letter that a font draws as two overlapping outlines, such as "Ç" or "ş" in DejaVu Sans, raises
  a `ValueError`: outlines can't be united yet. Plain letters and digits work in every text font
  tried.
<!-- docs:end-limits -->

## Learn more

- [The documentation](https://jefwagner.github.io/jef-scad/): tutorials, guides and the API reference.
- [The specification](https://github.com/jefwagner/jef-scad/blob/main/spec/index.md),
  starting with [the Python API](https://github.com/jefwagner/jef-scad/blob/main/spec/python-api.md).
- [Examples](https://github.com/jefwagner/jef-scad/tree/main/examples), including the
  dice. `jef_scad.viewers` has notebook viewers for paths and meshes, for Jupyter and
  marimo.
- The package ships type stubs, so editors show every signature and docstring.

## License

jef-scad is under the [MIT license](https://github.com/jefwagner/jef-scad/blob/main/LICENSE).
The wheels also contain compiled Rust crates, whose notices are in
[`THIRD-PARTY-LICENSES`](https://github.com/jefwagner/jef-scad/blob/main/THIRD-PARTY-LICENSES).
