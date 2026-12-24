# Mesh quality

A solid is exact until you ask for a mesh. `mesh()` then covers it with triangles, and two numbers
say how closely.

## How fine

`linear_deflection` is the farthest a triangle may be from the true surface, in the part's own length.
By default it is a thousandth of the diagonal of the part's bounding box.

`angular_deflection` is the most the surface may turn from one facet to the next, in radians. By
default it is π/12, 15°, so a circle has at least 24 sides.

A smaller number gives more triangles. The mesh has to meet both.

```{example}
:show: rough
:alt: A cone with a ball on its tip, made of a few large triangles
:edges: mesh
import math

import jef_scad as js

part = js.union(js.cone(10, 24), js.sphere(5).translate(0, 0, 20))
rough = part.mesh(linear_deflection=1, angular_deflection=math.pi / 4)
```

```{example}
:show: default
:alt: The same part with the default mesh, visibly round
:edges: mesh
default = part.mesh()
```

```{example}
:output:
fine = part.mesh(linear_deflection=0.005)
for mesh in (rough, default, fine):
    print(len(mesh.triangles), "triangles, volume", round(mesh.volume(), 1))
```

For a print, a `linear_deflection` of about a tenth of the layer height is plenty: 0.02 for 0.2 mm
layers.

## Better triangles

The mesh of a flat face with a detailed outline has long, thin triangles. They are correct, but some
slicers and simulation programs handle them badly. `dice.print_mesh` adds points until no triangle on a
flat face has an angle below 20°, except in corners of the part that are sharper themselves. It works
for any part, not only dice.

```{example}
:output:
from jef_scad import dice

star = [(6 if k % 2 else 3, k * math.pi / 5) for k in range(10)]
points = [(15 + r * math.cos(a), 10 + r * math.sin(a)) for r, a in star]
outline = js.Path2D().start_contour(*points[0])
for x, y in points[1:]:
    outline = outline.line_to(x, y)
plate = js.difference(js.cuboid(30, 20, 3), js.extrude(outline.close(), 9).translate(0, 0, -3))
for mesh in (plate.mesh(), dice.print_mesh(plate)):
    quality = mesh.quality()
    print(quality["triangle_count"], "triangles, smallest angle",
          round(math.degrees(quality["min_angle"]), 1), "degrees")
```

The long strips on a round wall stay as they are: more angular steps, or a finer deflection, only make
them thinner. `Mesh.refine` has all the options.

## Is it good to print?

```{example}
:output:
mesh = plate.mesh()
print(mesh.is_watertight(), mesh.is_manifold())
```

`is_watertight` is true when the triangles close without a gap, and `is_manifold` when they all face
the same way, out. Every mesh that `mesh()` returns should pass both. If one doesn't, that is a bug:
[please report it](https://github.com/jefwagner/jef-scad/issues).

## If meshing fails

If `mesh()` says that a loop is "self-intersecting" or that loops "intersect", an edge of the part lies very
close to a curved one, closer than the triangles can follow. Pass a smaller `linear_deflection`.

Every function is in the reference: [Output](../reference/output.md).
