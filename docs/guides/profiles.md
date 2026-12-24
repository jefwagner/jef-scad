# Profiles

A `Path2D` is a flat outline, for `extrude`, `revolve` and `pyramid`. Start a contour, add segments,
and close it. Each call returns a new path, so keep the result.

## Lines and arcs

```{example}
:show: tab
:alt: A tab, square at the bottom and round at the top
import math

import jef_scad as js

tab = (
    js.Path2D()
    .start_contour(-5, 0)
    .line_to(5, 0)
    .line_to(5, 8)
    .arc_to(0, 8, 5, 0, math.pi)
    .close()
)
```

`arc_to(cx, cy, r, start, end)` takes the circle's center and radius, and two angles in radians,
measured from the x axis. It runs counterclockwise, so `end` is greater than `start`, by at most a
full turn. The arc has to start where the path is:

```{example}
:raises: ValueError
js.Path2D().start_contour(0, 0).arc_to(0, 8, 5, 0, math.pi)
```

There is also `ellipse_arc_to`.

## Bézier curves

`quad_to` takes one control point and the end, `cubic_to` two control points and the end.

```{example}
:show: leaf
:alt: A leaf shape with two curved sides
leaf = js.Path2D().start_contour(0, 0).quad_to(12, -2, 20, 10).cubic_to(12, 14, 2, 10, 0, 0).close()
```

These can be extruded but not yet revolved.

## Holes

Outlines run counterclockwise, and holes clockwise. `arc_to` only turns counterclockwise, so draw a
round hole that way and turn it round with `reverse`, which takes the contour's number, from 0.

```{example}
:show: washer
:alt: A ring
washer = (
    js.Path2D()
    .start_contour(10, 0)
    .arc_to(0, 0, 10, 0, 2 * math.pi)
    .close()
    .start_contour(5, 0)
    .arc_to(0, 0, 5, 0, 2 * math.pi)
    .close()
    .reverse(1)
)
```

A contour that runs the wrong way is an error, not a different shape:

```{example}
:raises: ValueError
clockwise = js.Path2D().start_contour(0, 0).line_to(0, 4).line_to(4, 0).close()
js.extrude(clockwise, 2).mesh()
```

It is often simpler to extrude the outline and take a cylinder away.

## Text

`font_text` and `font_glyph` give outlines from a TrueType font. Text has an outline for each letter,
and `extrude` takes one at a time: use `components()`, as in [the nameplate](../tutorials/nameplate.md).

The outlines of a path must be apart, or one inside another. Two that overlap are an error:

```{example}
:raises: ValueError
square = js.Path2D().start_contour(0, 0).line_to(4, 0).line_to(4, 4).line_to(0, 4).close().finish()
js.extrude(square.appended(square.translated(2, 2)), 1).mesh()
```

## Check a path

```{example}
:output:
print(washer.area(), washer.bounds())
```

`area` is negative where a path runs clockwise.

## Extrude or revolve

`extrude(path, height)` goes from z = 0 to z = `height`. `revolve(path)` turns the path about the z
axis: x becomes the distance from the axis, which can't be negative, and y the height. A second
argument turns it part of the way:

```{example}
:show: elbow
:alt: A quarter of a thick ring, with a round section
circle = js.Path2D().start_contour(12, 0).arc_to(10, 0, 2, 0, 2 * math.pi).close()
elbow = js.revolve(circle, math.pi / 2)
```

Every function is in the reference: [Profiles](../reference/profiles.md).
