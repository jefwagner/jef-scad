# Transforms and color

`translate`, `rotate_x`, `rotate_y`, `rotate_z`, `rotate` and `scale` return a new solid. Angles are in
radians; `math.radians(30)` converts from degrees.

## Order matters

The calls apply from left to right, always about the axes of the world, not the part's own.

```{example}
:show: js.union(js.cylinder(1, 3), turned_then_moved, moved_then_turned)
:alt: From above, a small post at the origin, a slanted bar to its right, and another slanted bar above it, swung round the origin
:view: -90, 75
import math

import jef_scad as js

bar = js.cuboid(8, 3, 2)
turned_then_moved = bar.rotate_z(math.radians(60)).translate(12, 0, 0)
moved_then_turned = bar.translate(12, 0, 0).rotate_z(math.radians(60))
```

The post marks the origin, seen from above with x to the right. The first bar was turned, then moved
12 to the right. The second was moved first, so the turn swung it round the origin.

To turn a part about its own middle, move the middle to the origin, turn it, and move it back.

`rotate(axis, angle)` turns about any line through the origin. Look along the axis toward the origin,
and a positive angle is counterclockwise.

## Copies

```{example}
:show: flange
:alt: A round flange with six holes around a larger one
hole = js.cylinder(1.5, 6).translate(12, 0, -1)
holes = [hole.rotate_z(k * 2 * math.pi / 6) for k in range(6)]
flange = js.difference(js.cylinder(16, 4), js.cylinder(6, 6).translate(0, 0, -1), *holes)
```

## Scale and mirror

`scale(2)` doubles a part, and `scale(1, 1, 1.5)` stretches it along z. Curved shapes stay exact: a
sphere becomes an ellipsoid. A negative factor mirrors: `scale(-1, 1, 1)` swaps left and right.

Stretch first, then rotate. The other way round can slant the part, which most shapes can't follow:

```{example}
:raises: ValueError
js.cylinder(3, 10).rotate_x(0.5).scale(1, 1, 2).mesh()
```

```{example}
:show: leaning
:alt: A tall cylinder leaning to one side
leaning = js.cylinder(3, 10).scale(1, 1, 2).rotate_x(0.5)
```

## Color

`color` colors every face of a solid. Colors last through booleans: a face keeps the color of the
solid it came from, so a hole takes the color of the tool that cut it.

```{example}
:show: painted
:alt: A green box with a round hole whose wall is orange
green, orange = js.Color.from_hex("#5a9e6f"), js.Color(224, 128, 48)
painted = js.difference(
    js.cuboid(12, 12, 6).color(green),
    js.cylinder(4, 10).translate(6, 6, -2).color(orange),
)
```

Coloring the result colors all of it again. STEP files keep colors; STL and OBJ files don't.

Every function is in the reference: [Transforms and color](../reference/transforms.md).
