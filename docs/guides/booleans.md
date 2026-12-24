# Booleans

`union` joins solids, `difference` takes away from the first one all the others, and `intersection`
keeps what they share.

```{example}
:show: js.union(js.union(a, b), js.difference(a, b).translate(20, 0, 0), js.intersection(a, b).translate(38, 0, 0))
:alt: A box joined with a cylinder, the box with the cylinder taken away, and the part both share
import math

import jef_scad as js

a = js.cuboid(10, 10, 6)
b = js.cylinder(3, 10).translate(10, 5, -2)

joined = js.union(a, b)
cut = js.difference(a, b)
shared = js.intersection(a, b)
```

Each takes any number of solids: `js.difference(plate, *holes)`.

## Let tools stick out

A drill that ends exactly on the surface works, but one that goes past it is easier to read and
harder to get wrong. Make a hole's cylinder longer than the part is thick.

## Solids that touch

Solids may share a face, an edge or a rim. The faces where they meet disappear, and two flat faces
that end up level with each other are fine. No overlap is needed:

```{example}
:show: rod
:alt: A rod with a round end
:output:
rod = js.union(js.cylinder(3, 20), js.sphere(3).translate(0, 0, 20))
print(rod.num_solids())
```

Line shapes up exactly, or keep them clearly apart. Edges that almost meet, within a few millionths
of the part's size, can raise an error. Use `math.pi` and the like, not rounded numbers.

A rib that fits flush into the corner between two plates can fail with "open result" if the plates
are united first:

```{example}
:raises: RuntimeError
floor, wall = js.cuboid(6, 4, 1), js.cuboid(6, 1, 4).translate(0, 3, 0)
rib = js.convex_hull([(x, y, z) for x in (2, 3) for y, z in ((1, 1), (3, 1), (3, 3))])
js.union(floor, wall, rib).mesh()
```

Unite the rib with one plate, then with the other:

```{example}
:show: corner
:alt: Two plates that meet in a corner, with a triangular rib
corner = js.union(floor, rib, wall)
```

## Results in several pieces

A result can be several solids, or none. `num_solids` counts them, and three functions pick one:

```{example}
:output:
halves = js.difference(js.cuboid(20, 6, 6), js.cuboid(4, 10, 10).translate(6, -2, -2))
print(halves.num_solids(), js.select_largest(halves).num_solids())

nothing = js.intersection(js.sphere(1), js.sphere(1).translate(5, 0, 0))
print(nothing.num_solids())
```

`select_closest_to(node, point)` and `select_contains(node, point)` choose by a point. An empty result
has no mesh:

```{example}
:raises: RuntimeError
nothing.mesh()
```

## When does it run?

A boolean is only computed when something needs the result: `mesh`, `faces`, `num_solids` or an
export. So that is where its errors appear, not on the line with `union`. The result is kept, so
asking again costs nothing.

Every function is in the reference: [Booleans](../reference/booleans.md).
